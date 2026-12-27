//! The desert pass family (M5-DESERT-structures): `Full Desert` and the
//! `Dunes` surface carver — the vanilla underground desert and the dune
//! shapes, ported under the golden rule.
//!
//! Call graph of the family (the C# `genRand` stream is the port's per-pass
//! [`Rng`]; the hive's own `FastRandom` is the exact LCG port):
//!
//! ```text
//! Full Desert (WorldGen.cs:12543-12591) — the retry loop over DesertBiome.Place
//!   └── DesertBiome.Place (DesertBiome.cs:13-46)
//!         ├── DesertDescription.CreateFromPlacement (:40-76)  [invalid → retry]
//!         ├── SandMound.Place (:9-46)  — the sand dome + PlaceSandColumn
//!         ├── one entrance of four (desert_entrances.rs; :25-40)
//!         ├── DesertHive.Place (:200-204)
//!         │     ├── ClusterGroup.FromDescription → Generate (:34-190)
//!         │     └── PlaceClustersArea (:224-381)  — the density ladder
//!         └── AddTileVariance (:383-469)  — the exposed-sand + props pass
//! Dunes (WorldGen.cs:11551) — desert_dunes.rs, the dune carver
//! ```
//!
//! Deviations (documented per the golden rule): the `remixWorldGen` and
//! `surfaceIsDesert`/`noSurface` seed arms ARE modelled where the C# gates a
//! draw or a tile write (`AddTileVariance`'s prop gate, A3-4; `PlaceSandColumn`'s
//! liquid gate, A3-6); `notTheBees`, `dualDungeons` and `skyblock` have no port
//! model and are skipped, so their branches and extra draws never run; the
//! entrance gate's `tenthAnniversaryWorld` +
//! `extraLiquid` halves ARE modelled (W4-g40 P2, `DesertBiome.cs:23` — the
//! anniversary seed skips the entrance fraction draw entirely, extraLiquid
//! draws it then skips); the C#'s per-tile `Tile.SmoothSlope` effect map (the
//! `PostPlacementEffect.Smooth` flags) IS carried since the W4-g40 hive-smooth
//! slice (`DesertHive.cs:210-221` — the post-carve walk on the
//! `biomes::tile_smooth_slope_one` seam, RNG-free); `CleanupArea`'s
//! `SquareWallFrame`/`TileFrame` pair runs over the C# hive rectangle through
//! [`crate::framing::reframe_rect_cross`] (the one-cell `frameNeighbors` ring,
//! a01-s39-3) under `WorldGen.generatingWorld = true`, so the wall reset rolls
//! ride the pass [`Rng`] (`WorldGen.genRand` IS `Main.rand`, `WorldGen.cs:4349`,
//! pass state swapped into `world.frame_rng` by [`frame_on_pass_rng`]) while
//! the tile half skips `TileFrameCosmetic` (`WorldGen.cs:82889`, A06-0007);
//! `PlaceSandColumn`'s per-cell `SquareWallFrame` does the same; the
//! `Main.tileSolid[484] = false` prologue poke (`WorldGen.cs:12548`) rides
//! the live `World::tile_solid_484` slot, cleared at `full_desert` entry.

use crate::framing::{reframe_rect_cross, reframe_walls_area};
use crate::seeds::{MicroSeedFlags, SeedFlags};
use crate::tile::{FLAG_ACTIVE, FLAG_HALF_BRICK, FLAG_LIQUID_HONEY, FLAG_LIQUID_LAVA, FLAG_LIQUID_SHIMMER};
use crate::tile_light::FastRandom;
use crate::world::World;
use super::noise::Rng;
use super::pipeline::GenVars;
use super::{TILE_HARDENED_SAND, TILE_SAND, TILE_SANDSTONE, TILE_STONE, WALL_SANDSTONE};

// --- the ids the desert paints (TileID.cs / WallID.cs) ----------------------

/// `TileID.DesertFossil` (`TileID.cs:1437`) — the hive core's 1-in-15 pocket.
const TILE_DESERT_FOSSIL: u16 = 404;
/// `TileID.AntlionLarva` (`TileID.cs:1599`) — the exposed-sandstone prop.
const TILE_ANTLION: u16 = 485;
/// `TileID.PalworldDigtoiseSleeping` (`TileID.cs:2131`) — the 1-in-30
/// exposed-sandstone variant (`AddTileVariance`'s `type = 751, style = 0`,
/// `DesertHive.cs:448-452`). No separate sheet is needed here: the pass only
/// writes the ids/frames; the renderer draws whatever the atlas carries.
const TILE_PALWORLD_DIGTOISE_SLEEPING: u16 = 751;
/// `TileID.RollingCactus` (`TileID.cs:1597`).
const TILE_ROLLING_CACTUS: u16 = 484;
/// The desert pile tile the variance pass plants on exposed sandstone
/// (`AddTileVariance`'s `WorldGen.PlaceTile(..., 187, style 29 + Next(6))` —
/// `TileID.LargePiles2`, `TileID.cs:1003`).
const TILE_PILE: u16 = 187;
/// `WallID.HardenedSand` (`WallID.cs:537`) — the hive's outer shell wall.
const WALL_HARDENED_SAND: u16 = 216;
/// `TileID.Sets.Clouds` (`TileID.cs:505`) — the surface scan skips these.
const CLOUD_KINDS: [u16; 6] = [189, 196, 460, 717, 718, 719];
/// The `DesertHive` FastRandom modifier (`DesertHive.cs:226`).
const HIVE_MODIFIER: u64 = 57005;

/// One rectangle — the `Microsoft.Xna.Framework.Rectangle` every C# shape
/// carries: `Right = X + Width`, `Bottom = Y + Height`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Rect {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) w: i32,
    pub(crate) h: i32,
}

impl Rect {
    pub(crate) fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }
    pub(crate) fn left(&self) -> i32 {
        self.x
    }
    pub(crate) fn right(&self) -> i32 {
        self.x + self.w
    }
    pub(crate) fn top(&self) -> i32 {
        self.y
    }
    pub(crate) fn bottom(&self) -> i32 {
        self.y + self.h
    }
    pub(crate) fn center_x(&self) -> i32 {
        self.x + self.w / 2
    }
    /// `Rectangle.Inflate` (`DesertBiome.cs:50-51`): grows both axes.
    pub(crate) fn inflate(&mut self, dx: i32, dy: i32) {
        self.x -= dx;
        self.y -= dy;
        self.w += dx * 2;
        self.h += dy * 2;
    }
}

/// The `Main.worldSurface` cap the surface line clamps its `Bottom` to —
/// set by the driver before the desert pass runs (the pass runs after the
/// terrain fill, so the field is already on the world; the copy keeps the
/// port's passes free of the whole-world read).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct DesertEnv {
    pub(crate) world_surface: f64,
}

/// `SurfaceMap` (`Desert/SurfaceMap.cs:6-74`): the per-column surface row the
/// desert's geometry and its entrances follow.
#[derive(Clone)]
pub(crate) struct SurfaceLine {
    heights: Vec<i32>,
    x: i32,
}

impl SurfaceLine {
    /// `SurfaceMap.FromArea` (`SurfaceMap.cs:44-74`): the first non-cloud
    /// active tile per column, scanning y = 50 … 50 + maxTilesY/2; a column
    /// that finds none ends at `maxTilesY/2 + 50`.
    pub(crate) fn from_area(world: &World, start_x: i32, width: i32) -> Self {
        let scan = world.height / 2;
        let mut heights = Vec::with_capacity(width.max(0) as usize);
        for i in start_x..start_x + width {
            let mut found = false;
            let mut num2 = 0i32;
            let mut j = 50;
            while j < 50 + scan {
                if let Some(t) = world.tile(i, j) {
                    if t.active() {
                        if CLOUD_KINDS.contains(&t.kind) {
                            found = false;
                        } else if !found {
                            num2 = j;
                            found = true;
                        }
                    }
                }
                if !found {
                    num2 = scan + 50;
                }
                j += 1;
            }
            heights.push(num2);
        }
        Self {
            heights,
            x: start_x,
        }
    }

    /// `this[absoluteX]` (`SurfaceMap.cs:19`).
    pub(crate) fn height(&self, x: i32) -> i32 {
        let idx = (x - self.x) as usize;
        if idx < self.heights.len() {
            self.heights[idx]
        } else {
            *self.heights.last().unwrap_or(&0)
        }
    }

    /// `Bottom` (`SurfaceMap.cs:34-38`): the deepest row, clamped to
    /// `Main.worldSurface - 10`.
    pub(crate) fn bottom(&self, world_surface: f64) -> i32 {
        let max = *self.heights.iter().max().unwrap_or(&0);
        max.min((world_surface - 10.0) as i32)
    }

    /// `Top` (`SurfaceMap.cs:39`): the shallowest row.
    pub(crate) fn top(&self) -> i32 {
        *self.heights.iter().min().unwrap_or(&0)
    }

    /// `Width` (`SurfaceMap.cs:17`): the line's column count.
    pub(crate) fn width(&self) -> i32 {
        self.heights.len() as i32
    }

    /// `Average` (`SurfaceMap.cs:40`): the mean row as a double.
    pub(crate) fn average(&self) -> f64 {
        let sum: i64 = self.heights.iter().map(|h| *h as i64).sum();
        sum as f64 / self.heights.len() as f64
    }
}

/// `DesertDescription` (`Desert/DesertDescription.cs:7-106`): the desert's
/// geometry — the combined band, the sand `Desert` half and the underground
/// `Hive`, plus the block grid the cluster walker fills.
#[derive(Clone)]
pub(crate) struct DesertGeom {
    pub(crate) combined: Rect,
    pub(crate) desert: Rect,
    pub(crate) hive: Rect,
    pub(crate) block_columns: i32,
    pub(crate) block_rows: i32,
    /// The surface line the geometry was placed against; re-scanned after the
    /// mound carves (`UpdateSurfaceMap`, `:35-38`).
    pub(crate) surface: SurfaceLine,
    pub(crate) valid: bool,
}

impl DesertGeom {
    /// `CreateFromPlacement` (`DesertDescription.cs:40-76`): the band's width
    /// `80 * maxTilesX/4200`, the height `(NextDouble()*0.5 + 1.5) * 170 * n`
    /// (replaced by the fixed `340 * n` on a remix world, `:46-49`), the block
    /// scale (4, 2), the `RowHasInvalidTiles` rejection and the hive top
    /// `(Average + Bottom)/2 + Next(40,60)`.
    pub(crate) fn create_from_placement(
        world: &World,
        origin_x: i32,
        world_surface: f64,
        skip_check: bool,
        rng: &mut Rng,
    ) -> Self {
        let num = world.width as f64 / 4200.0;
        let columns = (80.0 * num) as i32;
        let mut rows = ((rng.next_f64() * 0.5 + 1.5) * 170.0 * num) as i32;
        // `DesertDescription.cs:46-49`: the draw above is still consumed, then
        // a remix world replaces the height with the fixed `340 * n` band.
        if world.seeds.contains(SeedFlags::REMIX) {
            rows = (340.0 * num) as i32;
        }
        // `DefaultBlockScale = (4.0, 2.0)` (`:105`).
        let num4 = (4.0 * columns as f64) as i32;
        let num5 = (2.0 * rows as f64) as i32;
        let origin_x = origin_x - num4 / 2;
        let surface = SurfaceLine::from_area(world, origin_x - 5, num4 + 10);
        if Self::row_has_invalid_tiles(world, origin_x, surface.bottom(world_surface), num4, skip_check)
        {
            return Self::invalid(surface);
        }
        let num6 = (surface.average() + surface.bottom(world_surface) as f64) as i32 / 2;
        let origin_y = num6 + rng.range(40, 60);
        // `DesertDescription.cs:60-64`: the anniversary hive-top offset.
        let num7 = if world.seeds.contains(SeedFlags::TENTH_ANNIVERSARY) {
            (20.0 * num) as i32
        } else {
            0
        };
        Self {
            combined: Rect::new(origin_x, num6, num4, origin_y + num5 - num6),
            hive: Rect::new(origin_x, origin_y + num7, num4, num5 - num7),
            desert: Rect::new(origin_x, num6, num4, origin_y + num5 / 2 - num6 + num7),
            block_columns: columns,
            block_rows: rows,
            surface,
            valid: true,
        }
    }

    fn invalid(surface: SurfaceLine) -> Self {
        Self {
            combined: Rect::new(0, 0, 0, 0),
            desert: Rect::new(0, 0, 0, 0),
            hive: Rect::new(0, 0, 0, 0),
            block_columns: 0,
            block_rows: 0,
            surface,
            valid: false,
        }
    }

    /// `RowHasInvalidTiles` (`DesertDescription.cs:78-97`): a candidate row over
    /// mud/jungle grass/ice/snow is rejected (the `skipDesertTileCheck` escape
    /// after two failed sides, `:80-83`).
    fn row_has_invalid_tiles(
        world: &World,
        start_x: i32,
        start_y: i32,
        width: i32,
        skip_check: bool,
    ) -> bool {
        if skip_check {
            return false;
        }
        for i in start_x..start_x + width {
            let kind = match world.tile(i, start_y) {
                Some(t) => t.kind,
                _ => continue,
            };
            // `:86-95`: the type is read regardless of `active`; the mud/
            // jungle-grass pair only rejects when `!notTheBees || remix`.
            let mud_ok = !world.seeds.contains(SeedFlags::NOT_THE_BEES)
                || world.seeds.contains(SeedFlags::REMIX);
            if mud_ok && (kind == 59 || kind == 60) {
                return true;
            }
            if kind == 161 || kind == 147 {
                return true;
            }
        }
        false
    }

    /// `UpdateSurfaceMap` (`DesertDescription.cs:35-38`).
    pub(crate) fn update_surface(&mut self, world: &World) {
        self.surface = SurfaceLine::from_area(world, self.combined.x - 5, self.combined.w + 10);
    }
}

// --- SandMound ---------------------------------------------------------------

/// `SandMound` (`Desert/SandMound.cs:9-46`): the sand dome above the hive —
/// clears the mound's interior, then drops a sand column per column with the
/// quartic falloff and the ±10 random walk.
fn sand_mound_place(world: &mut World, desc: &DesertGeom, rng: &mut Rng) {
    let mut desert = desc.desert;
    desert.h = desert.h.min(desc.hive.h / 2);
    let mut desert2 = desc.desert;
    desert2.y = desert.bottom();
    desert2.h = (desc.desert.bottom() - desert.bottom()).max(0);
    let surface = &desc.surface;
    // `SandMound.cs:59-62` liquid gate: `!remixWorldGen && (!surfaceIsDesert ||
    // !noSurface)`. The gate is constant for the pass, so hoist it out of the
    // per-cell write (`A3-6`).
    let clear_liquid = !world.seeds.contains(SeedFlags::REMIX)
        && (!world.micro_seeds.contains(MicroSeedFlags::SURFACE_IS_DESERT)
            || !world.micro_seeds.contains(MicroSeedFlags::NO_SURFACE));
    let mut num = 0i32;
    let mut num2 = 0i32;
    for i in -5..desert.w + 5 {
        let num4 = (((i + 5) as f64 / (desert.w + 10) as f64) * 2.0 - 1.0)
            .abs()
            .clamp(-1.0, 1.0);
        if i % 3 == 0 {
            num = (num + rng.range(-1, 2)).clamp(-10, 10);
        }
        num2 = (num2 + rng.range(-1, 2)).clamp(-10, 10);
        let num5 = (1.0 - num4 * num4 * num4 * num4).max(0.0).sqrt();
        let num6 = desert.bottom() - (num5 * desert.h as f64) as i32 + num;
        if num4.abs() < 1.0 {
            // `Utils.UnclampedSmoothStep(0.5, 0.8, |num4|)` (`Utils.cs:141-144`): the
            // vanilla helper is linear (`(x - min) / (max - min)`), not a clamped
            // smoothstep or a cubic.
            let num7 = (num4.abs() - 0.5) / (0.8 - 0.5);
            let num8 = (10 + (desert.top() as f64 - num7 * num7 * num7 * 20.0) as i32 + num2)
                .min(num6);
            let x = i + desert.x;
            let mut j = surface.height(x) - 1;
            while j < num8 {
                if let Some(t) = world.tile_mut(x, j) {
                    t.flags &= !FLAG_ACTIVE;
                    t.wall = 0;
                }
                j += 1;
            }
        }
        place_sand_column(
            world,
            rng,
            i + desert.x,
            num6,
            desert2.bottom() - num6,
            clear_liquid,
        );
    }
}

/// Runs a framing helper on the pass [`Rng`] stream. `WorldGen.genRand` IS
/// `Main.rand` (`WorldGen.cs:4349`), re-seeded at every pass, so
/// `Framing.WallFrame`'s / `Framing.TileFrame`'s reset rolls (`Framing.cs:319`,
/// `:390-391`) come from the same stream as the pass's own draws. The port's
/// framing helpers consume `world.frame_rng`, so swap the pass state in for the
/// call, copy the advanced state back into `rng`, and restore `frame_rng`
/// untouched (same seam as `meteor.rs::frame_on_gen_rng`).
fn frame_on_pass_rng(world: &mut World, rng: &mut Rng, run: impl FnOnce(&mut World)) {
    let saved = std::mem::replace(&mut world.frame_rng, rng.0.clone());
    run(world);
    rng.0 = world.frame_rng.clone();
    world.frame_rng = saved;
}

/// `PlaceSandColumn` (`SandMound.cs:53-75`): sand from the column's top down to
/// its bottom, the liquid zeroed on the non-remix arm, and `WorldGen.SquareWallFrame`
/// re-framing the wall of every cell (`:73`). `clear_liquid` carries the
/// `!remix && (!surfaceIsDesert || !noSurface)` gate (`:59`, A3-6).
fn place_sand_column(
    world: &mut World,
    rng: &mut Rng,
    start_x: i32,
    start_y: i32,
    height: i32,
    clear_liquid: bool,
) {
    let mut num = start_y + height - 1;
    while num >= start_y {
        if let Some(t) = world.tile_mut(start_x, num) {
            if clear_liquid {
                t.liquid = 0;
            }
            t.kind = TILE_SAND;
            t.set_slope(0);
            t.flags &= !FLAG_HALF_BRICK;
            t.flags |= FLAG_ACTIVE;
        }
        // `WorldGen.SquareWallFrame(startX, num2)` (`SandMound.cs:73`): the
        // 3×3 `Framing.WallFrame` ring — `reframe_walls_area(.., radius 1,
        // reset)` is exactly that ring (the centre re-rolls its variant, the
        // eight neighbours reuse the stored one, `WorldGen.cs:81707-81717`).
        frame_on_pass_rng(world, rng, |w| {
            reframe_walls_area(w, start_x, num, 1, true);
        });
        num -= 1;
    }
}

// --- DesertHive: the cluster walker ------------------------------------------

/// `DesertHive.Block` (`DesertHive.cs:12-15`): one cluster cell, the jittered
/// position in block space.
#[derive(Clone, Copy)]
struct Block {
    x: f64,
    y: f64,
}

/// `DesertHive.ClusterGroup` (`DesertHive.cs:21-191`): the ellipse mask, the
/// flood clusters, the border claiming and the ±0.25 jitter — the density
/// field the hive carves from.
pub(crate) struct ClusterGroup {
    width: i32,
    height: i32,
    clusters: Vec<Vec<Block>>,
}

impl ClusterGroup {
    /// `FromDescription` (`:34-37`): the block grid is the description's
    /// column/row counts.
    fn from_description(desc: &DesertGeom, rng: &mut Rng) -> Self {
        Self::new(desc.block_columns, desc.block_rows, rng)
    }

    fn new(width: i32, height: i32, rng: &mut Rng) -> Self {
        Self {
            width,
            height,
            clusters: generate_clusters(width, height, rng),
        }
    }

    fn len(&self) -> usize {
        self.clusters.len()
    }
}

/// `ClusterGroup.Generate` (`DesertHive.cs:79-190`): the whole
/// mask/cluster pipeline on one `genRand` stream.
fn generate_clusters(width: i32, height: i32, rng: &mut Rng) -> Vec<Vec<Block>> {
    let cells = (width.max(0) * height.max(0)) as usize;
    // The ellipse mask (`:87-95`): one `Next(2)` per in-ellipse cell.
    let mut mask = vec![false; cells];
    let num = width / 2 - 1;
    let num2 = height / 2 - 1;
    let num3 = (num + 1) * (num + 1);
    let cx = num;
    let cy = num2;
    let mut i = cy - num2;
    while i <= cy + num2 {
        let num4 = num as f64 / num2 as f64 * (i - cy) as f64;
        let root = (num3 as f64 - num4 * num4).sqrt() as i32;
        let num5 = root.min(num);
        let mut j = cx - num5;
        while j <= cx + num5 {
            if j >= 0 && j < width && i >= 0 && i < height {
                mask[(j + i * width) as usize] = rng.chance(2);
            }
            j += 1;
        }
        i += 1;
    }
    // Cluster seeds (`:97-111`): a second `Next(2)` per cell gates the flood.
    let mut point_clusters: Vec<Vec<(i32, i32)>> = Vec::new();
    let mut k = 0;
    while k < width {
        let mut l = 0;
        while l < height {
            let idx = (k + l * width) as usize;
            if mask[idx] && rng.chance(2) {
                let mut cluster = Vec::new();
                search_for_cluster(&mut mask, width, height, &mut cluster, k, l, 2);
                if cluster.len() > 2 {
                    point_clusters.push(cluster);
                }
            }
            l += 1;
        }
        k += 1;
    }
    // The index map and the border claims (`:112-155`).
    let mut index_map = vec![-1i32; cells];
    for (n, cluster) in point_clusters.iter().enumerate() {
        for &(x, y) in cluster {
            index_map[(x + y * width) as usize] = n as i32;
        }
    }
    for n in 0..point_clusters.len() {
        for &(x, y) in &point_clusters[n] {
            if index_map[(x + y * width) as usize] == -1 {
                break;
            }
            let index = index_map[(x + y * width) as usize];
            if x > 0 {
                attempt_claim(&mut index_map, &point_clusters, width, height, x - 1, y, index, rng);
            }
            if x < width - 1 {
                attempt_claim(&mut index_map, &point_clusters, width, height, x + 1, y, index, rng);
            }
            if y > 0 {
                attempt_claim(&mut index_map, &point_clusters, width, height, x, y - 1, index, rng);
            }
            if y < height - 1 {
                attempt_claim(&mut index_map, &point_clusters, width, height, x, y + 1, index, rng);
            }
        }
    }
    // Rebuild (`:156-176`): the claimed cells regroup, clusters under 4 blocks
    // drop.
    for cluster in &mut point_clusters {
        cluster.clear();
    }
    for x in 0..width {
        for y in 0..height {
            let idx = (x + y * width) as usize;
            if index_map[idx] != -1 {
                let n = index_map[idx] as usize;
                point_clusters[n].push((x, y));
            }
        }
    }
    for cluster in &mut point_clusters {
        if cluster.len() < 4 {
            cluster.clear();
        }
    }
    // Jittered blocks (`:177-189`).
    let mut clusters = Vec::new();
    for cluster in &point_clusters {
        if cluster.is_empty() {
            continue;
        }
        let mut blocks = Vec::with_capacity(cluster.len());
        for &(x, y) in cluster {
            blocks.push(Block {
                x: x as f64 + (rng.next_f64() - 0.5) * 0.5,
                y: y as f64 + (rng.next_f64() - 0.5) * 0.5,
            });
        }
        clusters.push(blocks);
    }
    clusters
}

/// `SearchForCluster` (`DesertHive.cs:39-63`): the recursive flood with the
/// two-level depth cap.
fn search_for_cluster(
    mask: &mut [bool],
    width: i32,
    height: i32,
    out: &mut Vec<(i32, i32)>,
    x: i32,
    y: i32,
    level: i32,
) {
    if x < 0 || y < 0 || x >= width || y >= height {
        return;
    }
    let idx = (x + y * width) as usize;
    if !mask[idx] {
        return;
    }
    out.push((x, y));
    mask[idx] = false;
    let level = level - 1;
    if level != -1 {
        search_for_cluster(mask, width, height, out, x - 1, y, level);
        search_for_cluster(mask, width, height, out, x + 1, y, level);
        search_for_cluster(mask, width, height, out, x, y - 1, level);
        search_for_cluster(mask, width, height, out, x, y + 1, level);
    }
}

/// `AttemptClaim` (`DesertHive.cs:65-77`): a border cell steals its
/// neighbour's cluster on a `Next(2)` coin.
fn attempt_claim(
    index_map: &mut [i32],
    clusters: &[Vec<(i32, i32)>],
    width: i32,
    height: i32,
    x: i32,
    y: i32,
    index: i32,
    rng: &mut Rng,
) {
    if x < 0 || y < 0 || x >= width || y >= height {
        return;
    }
    let num = index_map[(x + y * width) as usize];
    if num == -1 || num == index {
        return;
    }
    let num2 = if rng.chance(2) { -1 } else { index };
    for &(px, py) in &clusters[num as usize] {
        index_map[(px + py * width) as usize] = num2;
    }
}

/// `SecretSeed.Variations.surfaceIsDesertSwapDesertAndSnowBiomes`
/// (`WorldGen.cs:293-303`): `surfaceIsDesert.Enabled ? noSurface.Enabled :
/// false` — BOTH micro-seed bits, not `surfaceIsDesert` alone.
fn surface_is_desert_swap(micro: MicroSeedFlags) -> bool {
    micro.contains(MicroSeedFlags::SURFACE_IS_DESERT)
        && micro.contains(MicroSeedFlags::NO_SURFACE)
}

/// `DesertHive.PlaceClustersArea` (`DesertHive.cs:224-381`): the metaball carve
/// — the summed inverse-square cluster density decides the concentric shells.
/// Returns the carved bounds (`UpdateDesertHiveBounds`, `WorldGen.cs:11015-11024`)
/// and fills `smooth_map` — the `PostPlacementEffect[,]` grid (`:210`,
/// hive-local `[i - area.Left, j - area.Top]`, `Point.Zero` offset): `true`
/// where the C# sets `PostPlacementEffect.Smooth` (`:284` core clear, `:315`
/// sandstone band, `:331` outer band, `:358` speckle hit). The caller runs the
/// post-carve `Tile.SmoothSlope` walk (`PlaceClusters`, `:212-221`).
fn place_clusters_area_gen(
    world: &mut World,
    desc: &DesertGeom,
    clusters: &ClusterGroup,
    area: Rect,
    world_surface: f64,
    fast: &mut FastRandom,
    rng: &mut Rng,
    smooth_map: &mut [bool],
) -> (i32, i32, i32, i32) {
    let hive_w = desc.hive.w as f64;
    let hive_h = desc.hive.h as f64;
    let cluster_w = clusters.width as f64;
    let cluster_h = clusters.height as f64;
    // `description.BlockScale / 2.0` (`:229`) — (2.0, 1.0).
    let mut bounds = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    // The per-cell remix gate (`:286`/`:297`/`:320`/`:340`):
    // `!remix || !(j > rockLayer + genRand.Next(-1, 2)) || swap`. The draw
    // happens once per evaluated cell on a remix world (operator
    // short-circuit), and `swap` is
    // `surfaceIsDesertSwapDesertAndSnowBiomes` (`:286`, `WorldGen.cs:293-303`:
    // `surfaceIsDesert && noSurface`).
    let remix = world.seeds.contains(SeedFlags::REMIX);
    let swap = surface_is_desert_swap(world.micro_seeds);
    let rock_layer = world.rock_layer;
    let remix_gate = |j: i32, rng: &mut Rng| -> bool {
        !remix || !((j as f64) > rock_layer + rng.range(-1, 2) as f64) || swap
    };
    for i in area.left()..area.right() {
        for j in area.top()..area.bottom() {
            if i <= 0 || j <= 0 || i >= world.width - 1 || j >= world.height - 1 {
                continue;
            }
            let saved_liquid = world.tile(i, j).map(|t| t.liquid).unwrap_or(0);
            let mut num = 0.0;
            let mut best_index: i32 = -1;
            let mut num3 = 0.0;
            let mut tile_type: u16 = TILE_SAND;
            if fast.next(3) == 0 {
                tile_type = TILE_HARDENED_SAND;
            }
            let num4 = i - desc.hive.x;
            let num5 = j - desc.hive.y;
            let value_x = (num4 as f64 - 2.0) / hive_w * cluster_w;
            let value_y = (num5 as f64 - 1.0) / hive_h * cluster_h;
            for (k, cluster) in clusters.clusters.iter().enumerate() {
                let Some(first) = cluster.first() else { continue };
                if (first.x - value_x).abs() > 10.0 || (first.y - value_y).abs() > 10.0 {
                    continue;
                }
                let mut num6 = 0.0;
                for block in cluster {
                    let dx = block.x - value_x;
                    let dy = block.y - value_y;
                    num6 += 1.0 / (dx * dx + dy * dy);
                }
                if num6 > num {
                    if num > num3 {
                        num3 = num;
                    }
                    num = num6;
                    best_index = k as i32;
                } else if num6 > num3 {
                    num3 = num6;
                }
            }
            let num7 = num + num3;
            // The ellipse-boundary test (`:279`): `length(uv * 2 - 1) >= 0.8`.
            let ex = (num4 as f64 - 2.0) / hive_w * 2.0 - 1.0;
            let ey = (num5 as f64 - 1.0) / hive_h * 2.0 - 1.0;
            let flag = (ex * ex + ey * ey).sqrt() >= 0.8;
            let mut flag2 = true;
            let mut write_tile: Option<u16> = None;
            let mut wall: Option<u16> = None;
            // `PostPlacementEffect postPlacementEffect = None` (`:280`) —
            // recorded into the hive-local map at `:370` on EVERY visited
            // cell (the `InWorld` continue at `:235` skips the write, the
            // map cell keeps its `false` default).
            let mut smooth = false;
            if num7 > 3.5 {
                // `:284`: the core clear carries Smooth unconditionally.
                smooth = true;
                // `tile.ClearEverything()` (`Tile.cs:110-121`): the tile
                // fields, the wall paint/coatings (`extras`) and the four
                // wires all clear (shared helper, desert_entrances.rs).
                super::desert_entrances::clear_everything(world, i, j);
                if remix_gate(j, rng) {
                    if let Some(t) = world.tile_mut(i, j) {
                        t.wall = WALL_SANDSTONE;
                    }
                    if best_index % 15 == 2 {
                        write_tile = Some(TILE_DESERT_FOSSIL);
                    }
                }
            } else if num7 > 1.8 {
                if remix_gate(j, rng) {
                    wall = Some(WALL_SANDSTONE);
                }
                if !swap {
                    if (j as f64) < world_surface {
                        if let Some(t) = world.tile_mut(i, j) {
                            t.liquid = 0;
                        }
                    } else if !remix {
                        if let Some(t) = world.tile_mut(i, j) {
                            // `tile.lava(true)` (`Tile.cs:350-360`) flips the
                            // liquid TYPE bits only — the amount is untouched.
                            t.flags &= !(FLAG_LIQUID_HONEY | FLAG_LIQUID_SHIMMER);
                            t.flags |= FLAG_LIQUID_LAVA;
                        }
                    }
                }
                if !flag || world.tile(i, j).is_some_and(|t| t.active()) {
                    write_tile = Some(TILE_SANDSTONE);
                    // `:315` — the sandstone-band ResetToType carries Smooth.
                    smooth = true;
                }
            } else if num7 > 0.7 || !flag {
                if remix_gate(j, rng) {
                    wall = Some(WALL_HARDENED_SAND);
                    if !swap {
                        if let Some(t) = world.tile_mut(i, j) {
                            t.liquid = 0;
                        }
                    }
                }
                if !flag || world.tile(i, j).is_some_and(|t| t.active()) {
                    write_tile = Some(tile_type);
                    // `:331` — the outer-band ResetToType carries Smooth.
                    smooth = true;
                }
            } else if num7 > 0.25 {
                let mut derived = fast.with_modifier(num4, num5);
                let num8 = (num7 - 0.25) / 0.45;
                if derived.next_double() < num8 {
                    if remix_gate(j, rng) {
                        wall = Some(WALL_SANDSTONE);
                    }
                    if !swap {
                        if (j as f64) < world_surface {
                            if let Some(t) = world.tile_mut(i, j) {
                                t.liquid = 0;
                            }
                        } else if !remix {
                            if let Some(t) = world.tile_mut(i, j) {
                                // `tile.lava(true)` — the liquid amount stays.
                                t.flags &= !(FLAG_LIQUID_HONEY | FLAG_LIQUID_SHIMMER);
                                t.flags |= FLAG_LIQUID_LAVA;
                            }
                        }
                    }
                    if world.tile(i, j).is_some_and(|t| t.active()) {
                        write_tile = Some(tile_type);
                        // `:358` — the speckle hit's ResetToType carries
                        // Smooth (a speckle MISS leaves None).
                        smooth = true;
                    }
                }
            } else {
                flag2 = false;
            }
            if let Some(kind) = write_tile {
                // `tile.ResetToType(kind)` (`Tile.cs:249-259`): liquid 0,
                // `sTileHeader = 32` (active alone), `bTileHeader`/`2`/`3` 0
                // (paint/coating, frame/wall-frame numbers, wall frame),
                // frames 0, the wall kept. The world-side paint/coatings
                // (`extras`), the four wires and the frame numbers live
                // outside `Tile` in the port.
                if world.in_bounds(i, j) {
                    let idx = world.index(i, j);
                    {
                        let t = &mut world.tiles[idx];
                        super::ocean::reset_to_type(t, kind);
                    }
                    world.set_extras_at(idx, 0);
                    world.set_frame_number(idx, 0);
                    world.set_wall_frame_number(idx, 0);
                    for color in [
                        crate::wiring::WireColor::Red,
                        crate::wiring::WireColor::Blue,
                        crate::wiring::WireColor::Green,
                        crate::wiring::WireColor::Yellow,
                    ] {
                        world.wires.set(i, j, color, false);
                    }
                }
            }
            if let Some(wall_kind) = wall {
                if let Some(t) = world.tile_mut(i, j) {
                    t.wall = wall_kind;
                }
            }
            if flag2 {
                bounds.0 = bounds.0.min(i);
                bounds.1 = bounds.1.min(j);
                bounds.2 = bounds.2.max(i);
                bounds.3 = bounds.3.max(j);
            }
            // `postEffectMap[i - area.X + offset.X, j - area.Y + offset.Y]`
            // (`:370`) — the offset is `Point.Zero` (`:211`), row-major
            // `[Width, Height]` flattened as `x * height + y`.
            let mx = i - area.left();
            let my = j - area.top();
            if mx >= 0 && my >= 0 && mx < area.w && my < area.h {
                smooth_map[(mx * area.h + my) as usize] = smooth;
            }
            // `:371-378` — restore the cell's pre-carve liquid on a remix or
            // `surfaceIsDesert` world (the wall/lava writes above changed it).
            if remix || swap {
                if let Some(t) = world.tile_mut(i, j) {
                    t.liquid = saved_liquid;
                }
            }
        }
    }
    if bounds.0 == i32::MAX {
        (0, 0, 0, 0)
    } else {
        bounds
    }
}

/// Test-only compatibility wrapper for the pre-rng call sites
/// (`#[cfg(test)]`); the pass RNG is never drawn on the non-remix worlds the
/// unit fixtures build, so the dummy stream is inert.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
fn place_clusters_area(
    world: &mut World,
    desc: &DesertGeom,
    clusters: &ClusterGroup,
    area: Rect,
    world_surface: f64,
    fast: &mut FastRandom,
    smooth_map: &mut [bool],
) -> (i32, i32, i32, i32) {
    let mut rng = super::noise::Rng(0);
    place_clusters_area_gen(
        world, desc, clusters, area, world_surface, fast, &mut rng, smooth_map,
    )
}

/// `AddTileVariance` (`DesertHive.cs:383-469`): the exposed sand hardens and
/// the exposed sandstone grows props.
fn add_tile_variance(
    world: &mut World,
    desc: &DesertGeom,
    rng: &mut Rng,
    rock_layer: f64,
) {
    let remix = world.seeds.contains(SeedFlags::REMIX);
    // The first sweep (`:385-402`): sand with a non-solid tile below hardens.
    // `WorldGen.SolidTile` (active + `tileSolid` − `tileSolidTop` − half-brick −
    // slope, `WorldGen.cs:69957-69971` / `70111-70131`), not the bare
    // `active()` (A3-5).
    for i in -20..desc.hive.w + 20 {
        for j in -20..desc.hive.h + 20 {
            let (x, y) = (i + desc.hive.x, j + desc.hive.y);
            // `InWorld(x, y, 1)` (`:409`).
            if x < 1 || y < 1 || x >= world.width - 1 || y >= world.height - 1 {
                continue;
            }
            let Some(t) = world.tile(x, y) else { continue };
            if t.kind != TILE_SAND {
                continue;
            }
            let below1 = super::biome_detail::solid_tile(world, x, y + 1);
            let below2 = super::biome_detail::solid_tile(world, x, y + 2);
            if !below1 || !below2 {
                if let Some(t) = world.tile_mut(x, y) {
                    t.kind = TILE_HARDENED_SAND;
                }
            }
        }
    }
    // The second sweep (`:403-465`): props on exposed sandstone.
    for i in -20..desc.hive.w + 20 {
        for j in -20..desc.hive.h + 20 {
            let (x, y) = (i + desc.hive.x, j + desc.hive.y);
            // `InWorld(x, y, 5)` (`:409`).
            if x < 5 || y < 5 || x >= world.width - 5 || y >= world.height - 5 {
                continue;
            }
            let Some(t) = world.tile(x, y) else { continue };
            if !t.active() || t.kind != TILE_SANDSTONE {
                continue;
            }
            let mut flag = true;
            for num5 in -3..0 {
                for dx in [0, 1] {
                    if world.tile(x + dx, y + num5).is_some_and(|t| t.active()) {
                        flag = false;
                    }
                }
            }
            let mut flag2 = true;
            for m in 1..=3 {
                for dx in [0, 1] {
                    if world.tile(x + dx, y + m).is_some_and(|t| t.active()) {
                        flag2 = false;
                    }
                }
            }
            // `if (remixWorldGen && (double)num4 > Main.rockLayer) continue;`
            // (`:440-443`, A3-4): a remix world grows no props below the rock
            // layer. `num4` is the world row (`l + Hive.Y`).
            if remix && (y as f64) > rock_layer {
                continue;
            }
            if flag && rng.chance(20) {
                // `type = 485; style = Next(4); if (Next(30) == 0) { type =
                // 751; style = 0; }` (`:444-453`, A3-4) — the `Next(30)` fires
                // on every exposed-sandstone hit, so its seat in the stream
                // matters even when it misses.
                let mut kind = TILE_ANTLION;
                let mut style = rng.range(0, 4);
                if rng.chance(30) {
                    kind = TILE_PALWORLD_DIGTOISE_SLEEPING;
                    style = 0;
                }
                place_tile(world, rng, x, y - 1, kind, style);
            } else if flag && rng.chance(5) {
                place_tile(world, rng, x, y - 1, TILE_ROLLING_CACTUS, 0);
            } else if (flag ^ flag2) && rng.chance(5) {
                // `WorldGen.PlaceTile(..., 165, mute: true, forced: true)`
                // dispatches to `PlaceTight` (`WorldGen.cs:60525-60529`): the
                // two `genRand` draws (`Next(2)`/`Next(3)`, `:38754`) and the
                // 1-or-2-cell frame pair (`:38762-38882`) belong to the pass
                // stream (a01-s38-2). Routed through `place_tile` so the
                // `:60070-60073` head Clear, the 165 arm's `SquareTileFrame`
                // (`:60528`) and the `:60852-60859` common tail all run
                // (A06-0105).
                place_tile(world, rng, x, y + if flag { -1 } else { 1 }, 165, 0);
            } else if flag && rng.chance(5) {
                let style = 29 + rng.range(0, 6);
                place_tile(world, rng, x, y - 1, TILE_PILE, style);
            }
        }
    }
}

/// `WorldGen.PlaceTile`'s per-type dispatch for `AddTileVariance`'s props
/// (`DesertHive.cs:474-496`), wrapped in the `:60070-60073` head Clear on the
/// inactive target and the `:60852-60859` common tail (A06-0105):
/// 485 → `PlaceObject` (the `Style2x2` antlion-larva object,
/// `WorldGen.cs:60319-60322`), 484/751 → `Place2x2` (`:60335-60338`,
/// `:60792-60794`), 187 → `Place3x2` (`:60592-60600`), 165 → `PlaceTight`
/// (`:60525-60529`). The existing 2x2/3x2 helpers carry the C# emptiness/floor
/// gates, the 5-tile edge clamp and the multi-cell frames (a01-s39-1/-2); the
/// 165 stalactite arm rides [`super::spider_gem_moss::place_tight`]
/// (a01-s38-2).
pub(crate) fn place_tile(world: &mut World, rng: &mut Rng, x: i32, y: i32, kind: u16, style: i32) {
    // `WorldGen.cs:60070-60073` — `if (!tile.active()) tile.Clear(Tile |
    // TilePaint | Slope)` (`Tile.cs:744-790`, `ClearBlockPaintAndCoating`
    // `:904-909`). Every AddTileVariance caller is `forced: true` and its
    // flag/flag2 gate guarantees the target cell is inactive.
    if world.tile(x, y).is_some_and(|t| !t.active()) {
        if let Some(t) = world.tile_mut(x, y) {
            t.kind = 0;
            t.flags &= !(FLAG_ACTIVE | FLAG_HALF_BRICK | crate::tile::FLAG_FULLBRIGHT);
            t.frame_x = 0;
            t.frame_y = 0;
            t.set_paint(0);
            t.set_slope(0);
        }
        world.set_invisible_block(x, y, false);
    }
    match kind {
        484 => super::place_helpers::place_2x2(world, x, y, 484, 0),
        751 => super::place_helpers::place_2x2(world, x, y, 751, 0),
        187 => {
            super::place_helpers::place_3x2(world, x, y, 187, style);
            // `:60598-60599` — the 187 `Place3x2` arm's own `SquareTileFrame`
            // (unconditional, even when `Place3x2` refuses).
            crate::edit::square_tile_frame_gen_worldgen(world, x, y, &mut rng.0);
        }
        165 => {
            super::spider_gem_moss::place_tight(world, rng, x, y, false);
            // `:60527-60528` — `PlaceTight(i, j); SquareTileFrame(i, j);`.
            crate::edit::square_tile_frame_gen_worldgen(world, x, y, &mut rng.0);
        }
        485 => {
            // `PlaceObject` -> `CanPlace` spends `Main.rand.Next(4)`
            // (`RandomStyleRange = 4`, `TileObject.cs:791-792`); in worldgen
            // `Main.rand` is the pass stream, not `world.place_rng`.
            let _ = crate::edit::place_object_with_landed_rng(
                world, x, y, 485, style, -1, -1, &mut rng.0,
            );
        }
        _ => {}
    }
    // `:60852-60859` — the common tail: an active anchor takes the 3×3
    // `SquareTileFrame(i, j)` (none of these kinds `TruncatesWalls`,
    // `TileID.cs:365`); a refused placement leaves the cell inactive and the
    // tail does not run.
    if world.tile(x, y).is_some_and(|t| t.active()) {
        crate::edit::square_tile_frame_gen_worldgen(world, x, y, &mut rng.0);
    }
}

/// `CleanupArea` (`DesertBiome.cs:55-71`): the hive ±20 wall/tile reframe.
fn cleanup_area(world: &mut World, hive: Rect, rng: &mut Rng) {
    // `DesertBiome.cs:58-70`: `i in [Left-20, Right+20)`, `j in [Top-20,
    // Bottom+20)`, each cell gated to `0 < i/j < max-1`, then
    // `SquareWallFrame(i, j)` + `WorldUtils.TileFrame(i, j, true)` — the cross
    // helper walks the x-outer rectangle with the one-cell `frameNeighbors`
    // ring (a01-s39-3). The pass runs with `WorldGen.generatingWorld` true
    // (`WorldGen.cs:11099`), so `TileFrame` skips `TileFrameCosmetic`
    // (`:82889`): `WorldUtils.TileFrame` draws NO tile-variant rolls and
    // leaves generic tile frames alone; only `SquareWallFrame`'s reset rolls
    // ride the pass `genRand` stream (`WorldGen.genRand` IS `Main.rand`,
    // `WorldGen.cs:4349`) (A06-0007).
    crate::framing::with_generating_world(|| {
        frame_on_pass_rng(world, rng, |w| {
            reframe_rect_cross(
                w,
                hive.left() - 20,
                hive.top() - 20,
                hive.right() + 19,
                hive.bottom() + 19,
            );
        });
    });
}

/// `Full Desert` (`WorldGen.cs:12543-12591` + `DesertBiome.Place`): one
/// underground desert, placed opposite the dungeon with the vanilla retry
/// loop. Writes `GenVars.UndergroundDesertLocation`/`HiveLocation` and the
/// hive bounds through `gv`. `chance_of_entrance` is the config-populated
/// `DesertBiome.ChanceOfEntrance` (`DesertBiome.cs:10-11`, the embedded JSON
/// `Biomes.DesertBiome` 0.5 — `CreateBiome<T>`, `WorldGenConfiguration.cs:27-34`).
pub(crate) fn full_desert(
    world: &mut World,
    gv: &mut GenVars,
    dungeon_side: i32,
    world_surface: f64,
    chance_of_entrance: f64,
    rng: &mut Rng,
) -> bool {
    // `WorldGen.cs:12548` — the DesertBiome pass prologue clears
    // RollingCactus 484's solidity (`Main.tileSolid[484] = false`, the live
    // `World::tile_solid_484` slot mirror; boot value is solid, `Main.cs:7750`).
    world.tile_solid_484 = false;
    let mut num = 0;
    let mut num2 = dungeon_side;
    let num3 = world.width / 2;
    // `Main.rockLayer` (the `AddTileVariance` remix prop gate, `:440`). Read
    // it off the World, not `gv.layers()` — the terrain step publishes
    // `world.rock_layer` (`pipeline.rs:2438`) and the unit fixtures build a
    // bare `GenVars` without the layer anchors.
    let rock_layer = world.rock_layer;
    let mut x = num3 + (rng.range(0, num3) / 8 + num3 / 8) * -num2;
    let mut num4 = 0;
    let mut skip_check = false;
    let mut placed = false;
    loop {
        let mut desc = DesertGeom::create_from_placement(
            world,
            x,
            world_surface,
            skip_check,
            rng,
        );
        if desc.valid {
            // `ExportDescriptionToEngine` (`:48-53`).
            let mut underground = desc.combined;
            underground.inflate(10, 10);
            gv.underground_desert = Some(underground);
            gv.desert_hive = Some(desc.hive);
            // `SandMound.Place` (`:21`).
            sand_mound_place(world, &desc, rng);
            // `UpdateSurfaceMap` (`:22`).
            desc.update_surface(world);
            // The entrance roll (`DesertBiome.cs:23-40`): the C# gate is
            // `!Main.tenthAnniversaryWorld && GenBase._random.NextDouble()
            // <= this.ChanceOfEntrance && !WorldGen.SecretSeed.extraLiquid
            // .Enabled` — the anniversary seed short-circuits BEFORE the
            // fraction draw (no entrance, no Next(4)); the extraLiquid seed
            // still draws the fraction (the && order), then skips. The
            // JSON `Biomes.DesertBiome.ChanceOfEntrance` is 0.5 (the C#
            // field default 0.3333 only applies when the entry is absent).
            if !world.seeds.contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY)
                && rng.next_f64() <= chance_of_entrance
                && !world
                    .micro_seeds
                    .contains(crate::seeds::MicroSeedFlags::EXTRA_LIQUID)
            {
                let kind = rng.range(0, 4);
                super::desert_entrances::place_entrance(
                    world,
                    kind,
                    &desc,
                    world_surface,
                    rng,
                );
            }
            // `DesertHive.Place` (`:41`).
            let clusters = ClusterGroup::from_description(&desc, rng);
            let mut hive = desc.hive;
            hive.inflate(20, 20);
            let mut fast = FastRandom::new(world.seed as i32 as u64).with_modifier_u64(HIVE_MODIFIER);
            // `PostPlacementEffect[,] array` (`DesertHive.cs:210`) — the
            // hive-inflated grid the carve marks, walked after the carve.
            let mut smooth_map = vec![false; (hive.w * hive.h).max(0) as usize];
            let (left, top, right, bottom) = place_clusters_area_gen(
                world, &desc, &clusters, hive, world_surface, &mut fast, rng, &mut smooth_map,
            );
            // `PlaceClusters`' post-carve walk (`DesertHive.cs:212-221`):
            // x-major over the inflated hive, `Tile.SmoothSlope(i, j,
            // applyToNeighbors: false)` on every Smooth-marked cell — the
            // g40-P1 single-cell seam, RNG-free (the slope map only). Runs
            // BEFORE `AddTileVariance` (the C# `Place` order `:202-203`).
            for i in hive.left()..hive.right() {
                for j in hive.top()..hive.bottom() {
                    let mx = i - hive.left();
                    let my = j - hive.top();
                    if mx >= 0 && my >= 0 && mx < hive.w && my < hive.h
                        && smooth_map[(mx * hive.h + my) as usize]
                    {
                        super::biomes::tile_smooth_slope_one(world, i, j);
                    }
                }
            }
            // `UpdateDesertHiveBounds` (`WorldGen.cs:11015-11024`) runs for
            // EVERY `flag2` cell (`DesertHive.cs:366-369`), not only when the
            // cluster list is non-empty (A3-10). `place_clusters_area` returns
            // `(0,0,0,0)` only when no cell was marked (the accumulator's
            // `i32::MAX` sentinel), so that quadruple — and nothing else — is
            // the "no carve" case.
            if (left, top, right, bottom) != (0, 0, 0, 0) {
                gv.desert_hive_bounds = Some((left, top, right, bottom));
                // The carve's extent tightens the Reset High/Low pair (the
                // buried-chest desert arm's flag20 reads them, W4-d103
                // pass 24). The port publishes the area's bounds once —
                // the same min/max the per-cell walk accumulates.
                gv.desert_hive_high = gv.desert_hive_high.min(top);
                gv.desert_hive_low = gv.desert_hive_low.max(bottom);
                // Publish the same pair on the world (`UpdateDesertHiveBounds`,
                // `WorldGen.cs:11017-11024`): the buried-chest `flag20` split
                // (`:36041`) reads it at gen-time stocking, after the desert
                // pass has returned (B7/F4 — the reset values only are wrong).
                world.desert_hive_high = gv.desert_hive_high;
                world.desert_hive_low = gv.desert_hive_low;
            }
            // `AddTileVariance` (`:44` via `DesertHive.Place`).
            add_tile_variance(world, &desc, rng, rock_layer);
            cleanup_area(world, desc.hive, rng);
            // `DesertBiome.cs:43-44` — `Rectangle area = new Rectangle(
            // CombinedArea.X, 50, CombinedArea.Width, CombinedArea.Bottom - 20);
            // structures.AddStructure(area, 10);`. `StructureMap.AddStructure`
            // (`StructureMap.cs:72-79`) inflates by 10 and appends to the
            // NON-protected `_structures` list (`gv.structures`; `CanPlace`
            // reads only `_protectedStructures`, `:33-39`) (A06-0106).
            let combined = desc.combined;
            let mut structure = Rect::new(combined.x, 50, combined.w, combined.bottom() - 20);
            structure.inflate(10, 10);
            gv.structures
                .push((structure.x, structure.y, structure.w, structure.h));
            // `WorldGen.cs:12574-12589`: on a remix world (unless
            // `surfaceIsDesertSwapDesertAndSnowBiomes` — surfaceIsDesert &&
            // noSurface, `WorldGen.cs:293-303`), re-sand exposed 396/397/53
            // runs upward.
            let swap = surface_is_desert_swap(world.micro_seeds);
            if world.seeds.contains(SeedFlags::REMIX) && !swap {
                for i in 50..world.width - 50 {
                    let start = world.rock_layer as i32 + rng.range(-1, 2);
                    for j in start..world.height - 50 {
                        let Some(t) = world.tile(i, j) else { continue };
                        if !t.active()
                            || !matches!(t.kind, TILE_SANDSTONE | TILE_HARDENED_SAND | TILE_SAND)
                            || super::biome_detail::solid_tile(world, i, j - 1)
                        {
                            continue;
                        }
                        // `Next(4, 7)` sits in the loop *condition* and is
                        // re-drawn on every iteration (including the
                        // terminating check), not hoisted once per cell
                        // (`WorldGen.cs:12582`). Keep the draw inline so the
                        // worldgen stream stays 1:1.
                        let mut k = j;
                        while k < j + rng.range(4, 7)
                            && world.tile(i, k + 1).is_some_and(|t| t.active())
                            && world.tile(i, k).is_some_and(|t| {
                                matches!(t.kind, TILE_SANDSTONE | TILE_HARDENED_SAND)
                            })
                        {
                            if let Some(t) = world.tile_mut(i, k) {
                                t.kind = TILE_SAND;
                            }
                            k += 1;
                        }
                    }
                }
            }
            placed = true;
            break;
        }
        x = num3 + (rng.range(0, num3) / 2 + num3 / 8 + rng.range(0, num4 / 12)) * -num2;
        num4 += 1;
        if num4 > world.width / 4 {
            num2 *= -1;
            num4 = 0;
            num += 1;
            if num >= 2 {
                skip_check = true;
            }
        }
    }
    placed
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A flat stone world with a sand top — the desert pass's fixture.
    fn flat(w: i32, h: i32) -> World {
        let mut world = World::new("desert".into(), w, h);
        for x in 0..w {
            for y in 40..h {
                let i = world.index(x, y);
                world.tiles[i].kind = TILE_STONE;
                world.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        world
    }

    #[test]
    fn surface_line_finds_the_first_solid_row() {
        let world = flat(200, 300);
        let line = SurfaceLine::from_area(&world, 10, 50);
        // The scan starts at y = 50 (`SurfaceMap.cs:51`), so a column filled
        // from row 40 down still reports 50.
        assert_eq!(line.height(10), 50);
        assert_eq!(line.average(), 50.0);
        assert_eq!(line.top(), 50);
        assert_eq!(line.bottom(world.world_surface), 50);
    }

    #[test]
    fn desert_geometry_uses_the_block_scale_quartet() {
        // The 4200-wide world: columns = 80, rows ∈ [1.5, 2.0) * 170, the band
        // is 4×80 wide and 2×rows tall (`DesertDescription.cs:43-70`).
        let world = flat(4200, 1200);
        let mut rng = Rng(0x5EED);
        let desc = DesertGeom::create_from_placement(&world, 2100, world.world_surface, false, &mut rng);
        assert!(desc.valid);
        assert_eq!(desc.block_columns, 80);
        assert!((151..=340).contains(&desc.block_rows));
        assert_eq!(desc.combined.w, 320);
        assert_eq!(desc.hive.w, 320);
        assert_eq!(desc.hive.h, desc.block_rows * 2);
        // The `Desert` half is NOT clamped here — the C# builds it
        // `origin.Y + num5/2 - num6` tall (`:69`), which overshoots
        // `Hive.Height / 2` by the 40-60 hive-top offset; `SandMound.Place`
        // clamps it (`SandMound.cs:12`).
        assert_eq!(desc.desert.h, desc.hive.h / 2 + (desc.hive.y - desc.combined.y));
        // The hive top sits 40-60 rows under the band top.
        assert!((40..=60).contains(&(desc.hive.y - desc.combined.y)));
    }

    #[test]
    fn sand_mound_drops_sand_columns_under_the_cleared_dome() {
        let mut world = flat(4200, 1200);
        let mut rng = Rng(0x5EED);
        let mut desc =
            DesertGeom::create_from_placement(&world, 2100, world.world_surface, false, &mut rng);
        desc.update_surface(&mut world);
        let before = world
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == TILE_SAND)
            .count();
        sand_mound_place(&mut world, &desc, &mut rng);
        let after = world
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == TILE_SAND)
            .count();
        assert!(after > before, "the mound drops sand ({before} -> {after})");
    }

    #[test]
    fn the_hive_ladder_lays_the_concentric_shells() {
        let mut world = flat(4200, 1200);
        world.world_surface = 400.0;
        let mut rng = Rng(0x5EED);
        let desc =
            DesertGeom::create_from_placement(&world, 2100, world.world_surface, false, &mut rng);
        let clusters = ClusterGroup::new(desc.block_columns, desc.block_rows, &mut rng);
        assert!(clusters.len() > 0, "the ellipse seeds clusters");
        let mut hive = desc.hive;
        hive.inflate(20, 20);
        let mut fast = FastRandom::new(world.seed as i32 as u64).with_modifier_u64(HIVE_MODIFIER);
        let surface_cap = world.world_surface;
        let mut smooth_map = vec![false; (hive.w * hive.h).max(0) as usize];
        let (left, top, right, bottom) = place_clusters_area(
            &mut world, &desc, &clusters, hive, surface_cap, &mut fast, &mut smooth_map,
        );
        let count = |kind: u16| {
            world
                .tiles
                .iter()
                .filter(|t| t.active() && t.kind == kind)
                .count()
        };
        let walls = |wall: u16| world.tiles.iter().filter(|t| t.wall == wall).count();
        // The shells: the hollow core (sand/fossil), the sandstone mid band and
        // the hardened-sand outer band with their walls.
        assert!(count(TILE_SANDSTONE) > 0, "no sandstone band");
        assert!(walls(WALL_SANDSTONE) > 0, "no sandstone walls");
        assert!(walls(WALL_HARDENED_SAND) > 0, "no hardened-sand walls");
        assert!(right >= left && bottom >= top, "empty bounds");
        // The core cavity carved air inside the hive.
        let air = world
            .tiles
            .iter()
            .enumerate()
            .filter(|(_, t)| !t.active())
            .count();
        assert!(air > 0, "the hive carves air");
    }

    #[test]
    fn cluster_group_is_deterministic_for_a_seed() {
        let mut a = Rng(0xBEEF);
        let mut b = Rng(0xBEEF);
        let ga = ClusterGroup::new(20, 10, &mut a);
        let gb = ClusterGroup::new(20, 10, &mut b);
        assert_eq!(ga.len(), gb.len());
        for (ca, cb) in ga.clusters.iter().zip(gb.clusters.iter()) {
            assert_eq!(ca.len(), cb.len());
            for (ba, bb) in ca.iter().zip(cb.iter()) {
                assert_eq!(ba.x.to_bits(), bb.x.to_bits());
                assert_eq!(ba.y.to_bits(), bb.y.to_bits());
            }
        }
    }

    /// W4-g40 P2: the embedded config's `Biomes.DesertBiome.ChanceOfEntrance`
    /// is 0.5 (`CreateBiome<DesertBiome>` populates the field; the C# 0.3333
    /// default only applies when the entry is absent —
    /// `WorldGenConfiguration.cs:27-34`).
    #[test]
    fn w4_g40_desert_entrance_chance_reads_the_json_half() {
        let config = super::super::config::WorldGenConfig::parse();
        let biome = config.biome("DesertBiome").expect("the JSON entry exists");
        assert_eq!(biome.get_f64("ChanceOfEntrance"), Some(0.5));
    }

    /// W4-g40 P2: the anniversary seed short-circuits the entrance gate
    /// BEFORE the fraction draw (`DesertBiome.cs:23` — `!tenthAnniversary &&
    /// NextDouble() <= chance && !extraLiquid`): a celebrationmk10 world
    /// consumes NO entrance draws, so the hive's stream position differs
    /// from a classic world's by exactly the entrance ledger.
    #[test]
    fn w4_g40_anniversary_skips_the_entrance_draws() {
        // Two identical worlds; one carries the anniversary bit. The
        // entrance gate is the ONLY seed-sensitive arm in full_desert's
        // classic path, so the post-pass stream states must differ (the
        // classic world drew the fraction + maybe the entrance).
        let mut classic = flat(4200, 1200);
        classic.world_surface = 400.0;
        let mut anniv = flat(4200, 1200);
        anniv.world_surface = 400.0;
        anniv.seeds = crate::seeds::SeedFlags::from(crate::seeds::SeedFlags::TENTH_ANNIVERSARY);
        let mut gv_a = super::super::pipeline::GenVars::default();
        let mut gv_b = super::super::pipeline::GenVars::default();
        let mut ra = Rng(0x5EED);
        let mut rb = Rng(0x5EED);
        full_desert(&mut classic, &mut gv_a, -1, 400.0, 0.5, &mut ra);
        full_desert(&mut anniv, &mut gv_b, -1, 400.0, 0.5, &mut rb);
        // The anniversary world never draws the entrance fraction; the
        // classic one always does — the streams diverge at that draw.
        assert_ne!(ra.0, rb.0, "the entrance fraction draw separates the streams");
        // The anniversary world has no entrance carve: its hive bounds
        // still land (the hive runs unconditionally).
        assert!(gv_b.desert_hive.is_some());
    }

    /// `WorldGen.cs:12548` — the DesertBiome pass prologue clears
    /// `Main.tileSolid[484]`; the live slot mirror is false after the pass
    /// (and booted true, `Main.cs:7750`).
    #[test]
    fn full_desert_clears_rolling_cactus_solidity() {
        let mut world = flat(4200, 1200);
        world.world_surface = 400.0;
        assert!(world.tile_solid_484, "boot tileSolid[484] is solid");
        let mut gv = super::super::pipeline::GenVars::default();
        let mut rng = Rng(0x5EED);
        full_desert(&mut world, &mut gv, -1, 400.0, 0.5, &mut rng);
        assert!(!world.tile_solid_484, "the pass prologue clears tileSolid[484]");
    }

    /// W4-g40 hive-smooth witness 1: the `PostPlacementEffect` map marks the
    /// four C# arms (`DesertHive.cs:284/:315/:331/:358`) and nothing else —
    /// the core clear marks Smooth even where the cell was inactive, the
    /// band arms mark only where the `!flag || active` ResetToType fires,
    /// and a speckle MISS (`NextDouble >= num8`) leaves the cell unmarked.
    #[test]
    fn w4_g40_hive_smooth_map_marks_exactly_the_reset_arms() {
        let mut world = flat(4200, 1200);
        world.world_surface = 400.0;
        let mut rng = Rng(0x5EED);
        let desc =
            DesertGeom::create_from_placement(&world, 2100, world.world_surface, false, &mut rng);
        let clusters = ClusterGroup::new(desc.block_columns, desc.block_rows, &mut rng);
        let mut hive = desc.hive;
        hive.inflate(20, 20);
        let mut fast = FastRandom::new(world.seed as i32 as u64).with_modifier_u64(HIVE_MODIFIER);
        let mut map = vec![false; (hive.w * hive.h).max(0) as usize];
        let surface = world.world_surface;
        place_clusters_area(
            &mut world, &desc, &clusters, hive, surface, &mut fast, &mut map,
        );
        // The carve fired (the shells exist) and the map carries marks.
        assert!(map.iter().any(|&m| m), "the carve marks Smooth cells");
        // Every marked cell is either a carved shell tile (sand/hardened/
        // sandstone/fossil active), a Smooth-marked core clear (inactive
        // with the sandstone wall), or the un-walled outer band edge —
        // never an untouched stone cell deep outside the density field.
        for i in hive.left()..hive.right() {
            for j in hive.top()..hive.bottom() {
                let (mx, my) = (i - hive.left(), j - hive.top());
                if mx < 0 || my < 0 || mx >= hive.w || my >= hive.h {
                    continue;
                }
                if !map[(mx * hive.h + my) as usize] {
                    continue;
                }
                let Some(t) = world.tile(i, j) else { continue };
                let carved = t.active()
                    && matches!(t.kind, TILE_SAND | TILE_HARDENED_SAND | TILE_SANDSTONE | TILE_DESERT_FOSSIL);
                let cleared_core = !t.active() && t.wall == WALL_SANDSTONE;
                assert!(
                    carved || cleared_core,
                    "marked cell ({i},{j}) kind {} active {} wall {} is not a Smooth arm's write",
                    t.kind, t.active(), t.wall
                );
            }
        }
    }

    /// W4-g40 hive-smooth witness 2: the post-carve walk slopes the hive —
    /// the flat-stone fixture starts with ZERO slopes/half-bricks, and after
    /// `full_desert` the Smooth-marked shell edges carry the mask-map's
    /// slope/half-brick states (`Tile.SmoothSlope`, `Tile.cs:814-846`).
    #[test]
    fn w4_g40_hive_smooth_walk_slopes_the_shell_edges() {
        let mut world = flat(4200, 1200);
        world.world_surface = 400.0;
        let sloped_before = world
            .tiles
            .iter()
            .filter(|t| t.slope() != 0 || t.half_brick())
            .count();
        assert_eq!(sloped_before, 0, "the fixture is unsloped");
        let mut gv = super::super::pipeline::GenVars::default();
        let mut rng = Rng(0x5EED);
        assert!(full_desert(&mut world, &mut gv, -1, 400.0, 0.5, &mut rng));
        let hive = gv.desert_hive.expect("the hive placed");
        let mut sloped_in_hive = 0;
        for i in (hive.x - 20)..(hive.x + hive.w + 20) {
            for j in (hive.y - 20)..(hive.y + hive.h + 20) {
                if world
                    .tile(i, j)
                    .is_some_and(|t| t.active() && (t.slope() != 0 || t.half_brick()))
                {
                    sloped_in_hive += 1;
                }
            }
        }
        assert!(
            sloped_in_hive > 0,
            "the Smooth walk slopes the shell edges (was 0 pre-slice)"
        );
    }

    /// W4-g40 hive-smooth witness 3: the walk is RNG-free — two same-seed
    /// `full_desert` runs end on the SAME `Rng` state and byte-identical
    /// tiles (a==b), and the stream state equals a run whose Smooth walk is
    /// suppressed (the walk takes no `Rng`/`FastRandom` argument — the
    /// carve's ledger is untouched by the slice).
    #[test]
    fn w4_g40_hive_smooth_walk_is_rng_neutral_and_deterministic() {
        let mut a = flat(4200, 1200);
        a.world_surface = 400.0;
        let mut b = flat(4200, 1200);
        b.world_surface = 400.0;
        let mut gv_a = super::super::pipeline::GenVars::default();
        let mut gv_b = super::super::pipeline::GenVars::default();
        let mut ra = Rng(0xC0FFEE);
        let mut rb = Rng(0xC0FFEE);
        full_desert(&mut a, &mut gv_a, -1, 400.0, 0.5, &mut ra);
        full_desert(&mut b, &mut gv_b, -1, 400.0, 0.5, &mut rb);
        assert_eq!(ra.0, rb.0, "same seed, same stream end");
        assert_eq!(a.tiles.len(), b.tiles.len());
        for (ta, tb) in a.tiles.iter().zip(b.tiles.iter()) {
            assert_eq!(ta.kind, tb.kind);
            assert_eq!(ta.flags, tb.flags);
            assert_eq!(ta.wall, tb.wall);
            assert_eq!(ta.liquid, tb.liquid);
        }
        // The carve alone (no walk) draws the identical ledger: replay
        // place_clusters_area on a fresh twin with the same fast seed and
        // compare the FastRandom-derived outcomes through the map — the
        // walk never touches `fast`, so the maps must be identical.
        let w0 = flat(4200, 1200);
        let mut rng = Rng(0x5EED);
        let desc =
            DesertGeom::create_from_placement(&w0, 2100, 400.0, false, &mut rng);
        assert!(desc.valid, "the fixture placement is valid");
        let clusters = ClusterGroup::new(desc.block_columns, desc.block_rows, &mut rng);
        let mut hive = desc.hive;
        hive.inflate(20, 20);
        let mut m1 = vec![false; (hive.w * hive.h).max(0) as usize];
        let mut m2 = vec![false; (hive.w * hive.h).max(0) as usize];
        let mut w1 = flat(4200, 1200);
        w1.world_surface = 400.0;
        let mut w2 = flat(4200, 1200);
        w2.world_surface = 400.0;
        let mut f1 = FastRandom::new(w1.seed as i32 as u64).with_modifier_u64(HIVE_MODIFIER);
        let mut f2 = FastRandom::new(w2.seed as i32 as u64).with_modifier_u64(HIVE_MODIFIER);
        place_clusters_area(&mut w1, &desc, &clusters, hive, 400.0, &mut f1, &mut m1);
        place_clusters_area(&mut w2, &desc, &clusters, hive, 400.0, &mut f2, &mut m2);
        assert_eq!(m1, m2, "the effect map is a pure function of the carve");
        // The walk on w1 leaves every FastRandom-untouched field equal to
        // w2's except the slope/half-brick bits (the ONLY delta the slice
        // introduces).
        for i in hive.left()..hive.right() {
            for j in hive.top()..hive.bottom() {
                let (mx, my) = (i - hive.left(), j - hive.top());
                if mx >= 0 && my >= 0 && mx < hive.w && my < hive.h && m1[(mx * hive.h + my) as usize] {
                    super::super::biomes::tile_smooth_slope_one(&mut w1, i, j);
                }
            }
        }
        for (ta, tb) in w1.tiles.iter().zip(w2.tiles.iter()) {
            assert_eq!(ta.kind, tb.kind, "the walk retypes nothing");
            assert_eq!(ta.wall, tb.wall, "the walk repaints no wall");
            assert_eq!(ta.liquid, tb.liquid, "the walk moves no liquid");
        }
    }

    /// c3242/c3243: `surfaceIsDesertSwapDesertAndSnowBiomes`
    /// (`WorldGen.cs:293-303`) requires BOTH micro-seed bits —
    /// `surfaceIsDesert` alone must not open the swap gate
    /// (`DesertHive.cs:316` / `WorldGen.cs:12574`).
    #[test]
    fn surface_is_desert_swap_requires_both_micro_flags() {
        use crate::seeds::MicroSeedFlags as M;
        let both = M::from_sum(M::SURFACE_IS_DESERT | M::NO_SURFACE);
        let desert = M::from_sum(M::SURFACE_IS_DESERT);
        let no_surface = M::from_sum(M::NO_SURFACE);
        assert!(surface_is_desert_swap(both), "surfaceIsDesert && noSurface");
        assert!(!surface_is_desert_swap(desert), "surfaceIsDesert alone");
        assert!(!surface_is_desert_swap(no_surface), "noSurface alone");
        assert!(!surface_is_desert_swap(M::none()), "classic");
    }

    /// A06-0007 (`WorldGen.cs:82889`): `CleanupArea` runs inside the Full
    /// Desert pass (`generatingWorld == true`), where `WorldUtils.TileFrame`
    /// skips `TileFrameCosmetic` — no `Next(0, 3)` tile-variant roll and no
    /// generic frame rewrite — while `SquareWallFrame` still draws its
    /// per-cell reset roll from the pass `genRand` (`Framing.cs:390`).
    #[test]
    fn a06_0007_cleanup_area_skips_tile_cosmetic_under_generating_world() {
        let mut world = World::new("a06_0007".into(), 64, 64);
        for y in 0..64 {
            for x in 0..64 {
                let idx = world.index(x, y);
                world.tiles[idx].kind = TILE_STONE;
                world.tiles[idx].flags |= FLAG_ACTIVE;
                world.tiles[idx].wall = 2;
                world.tiles[idx].frame_x = 234;
                world.tiles[idx].frame_y = 234;
                world.set_frame_number(idx, 2);
                world.set_wall_frame_number(idx, 1);
            }
        }
        let hive = Rect::new(28, 28, 4, 4);
        let (x0, y0, x1, y1) = (
            hive.left() - 20,
            hive.top() - 20,
            hive.right() + 19,
            hive.bottom() + 19,
        );
        // The ONLY pass-stream draws are the per-visited-cell wall reset
        // rolls (`reframe_rect_cross` x-outer / y-inner; `WorldGen.cs:82889`
        // skips every tile roll while generating).
        let mut expected_wall = vec![0u8; 64 * 64];
        let mut mirror = Rng(0xA06_0007);
        for x in x0..=x1 {
            for y in y0..=y1 {
                expected_wall[y as usize * 64 + x as usize] =
                    mirror.0.next_range(0, 3) as u8;
            }
        }
        let mut rng = Rng(0xA06_0007);
        cleanup_area(&mut world, hive, &mut rng);
        assert_eq!(
            rng.0, mirror.0,
            "the pass stream drew only the wall reset rolls while generating"
        );
        for y in 0..64 {
            for x in 0..64 {
                let idx = world.index(x, y);
                let t = world.tiles[idx];
                assert_eq!(
                    (t.frame_x, t.frame_y, world.frame_number(idx)),
                    (234, 234, 2),
                    "generic tile ({x},{y}) must not be cosmetically re-framed during worldgen"
                );
            }
        }
        for x in x0..=x1 {
            for y in y0..=y1 {
                let idx = world.index(x, y);
                assert_eq!(
                    world.wall_frame_number(idx),
                    expected_wall[y as usize * 64 + x as usize],
                    "wall reset roll at ({x},{y})"
                );
            }
        }
    }

    /// A06-0105 (`WorldGen.cs:60070-60073`, `:60525-60529`, `:60598-60599`,
    /// `:60852-60859`): `place_tile` runs PlaceTile's head Clear on the
    /// inactive target before the type arm (stale kind/paint/coating/frames/
    /// slope wiped even when the arm refuses), the 187/165 arms run their
    /// unconditional `SquareTileFrame` (visible as the ring's inactive-cell
    /// cleanup, `:82847-82852`) and the common tail `SquareTileFrame` runs
    /// only after a successful place.
    #[test]
    fn a06_0105_place_tile_head_clear_and_tail_square_frame() {
        // Refused 3x2 pile: stale inactive metadata on the target and a
        // stale inactive ring neighbour one cell to the right.
        let mut world = World::new("a06_0105_refuse".into(), 32, 32);
        let (x, y) = (16, 16);
        let idx = world.index(x, y);
        world.tiles[idx].kind = 17;
        world.tiles[idx].flags |= FLAG_HALF_BRICK | crate::tile::FLAG_FULLBRIGHT;
        world.tiles[idx].frame_x = 54;
        world.tiles[idx].frame_y = 72;
        world.tiles[idx].set_paint(5);
        world.tiles[idx].set_slope(1);
        world.set_invisible_block(x, y, true);
        let nidx = world.index(x + 1, y);
        world.tiles[nidx].kind = 17;
        world.tiles[nidx].set_paint(6);
        let mut rng = Rng(0xA06_0105);
        place_tile(&mut world, &mut rng, x, y, TILE_PILE, 29);
        let t = world.tiles[idx];
        assert!(!t.active(), "the refused Place3x2 leaves the cell inactive");
        assert_eq!(t.kind, 0, "head Clear wiped the stale type");
        assert_eq!((t.frame_x, t.frame_y), (0, 0), "head Clear wiped the frames");
        assert_eq!(t.paint(), 0, "head Clear wiped the paint");
        assert_eq!(t.slope(), 0, "head Clear wiped the slope");
        assert!(!t.half_brick(), "head Clear wiped the half brick");
        assert_eq!(t.flags & crate::tile::FLAG_FULLBRIGHT, 0, "Glow coating cleared");
        assert!(!world.invisible_block(x, y), "Echo coating cleared");
        assert_eq!(
            world.tiles[nidx].paint(),
            0,
            "the 187 arm's unconditional SquareTileFrame cleaned the ring cell"
        );

        // Successful 2x2 rolling cactus: target metadata cleared by the head
        // Clear, the 2x2 written, and the common tail SquareTileFrame cleans
        // the inactive ring neighbour at (px+1, py).
        let mut world = World::new("a06_0105_place".into(), 32, 32);
        for xx in 0..32 {
            for yy in 20..32 {
                let i = world.index(xx, yy);
                world.tiles[i].kind = TILE_STONE;
                world.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        let (px, py) = (10, 19);
        let pidx = world.index(px, py);
        world.tiles[pidx].kind = 17;
        world.tiles[pidx].set_paint(7);
        world.tiles[pidx].set_slope(2);
        world.set_invisible_block(px, py, true);
        let ridx = world.index(px + 1, py);
        world.tiles[ridx].kind = 17;
        world.tiles[ridx].set_paint(6);
        let before = rng.0.clone();
        place_tile(&mut world, &mut rng, px, py, TILE_ROLLING_CACTUS, 0);
        let t = world.tiles[pidx];
        assert!(
            t.active() && t.kind == TILE_ROLLING_CACTUS,
            "the 2x2 placed"
        );
        assert_eq!((t.frame_x, t.frame_y), (18, 18), "bottom-right 2x2 frames");
        assert_eq!(t.paint(), 0, "target paint cleared before the 2x2 write");
        assert_eq!(t.slope(), 0);
        assert!(!world.invisible_block(px, py), "target Echo coating cleared");
        assert_eq!(
            world.tiles[ridx].paint(),
            0,
            "the common tail SquareTileFrame ran after the successful place"
        );
        assert_eq!(rng.0, before, "generic ring cells draw no pass rng while generating");
    }

    /// A06-0106 (`DesertBiome.cs:43-44`, `StructureMap.cs:72-79`):
    /// `DesertBiome.Place` registers `CombinedArea` via `AddStructure(area, 10)`
    /// in the NON-protected `gv.structures` list, never in `protected_structures`
    /// (`CanPlace` reads only the protected list, `StructureMap.cs:33-39`).
    #[test]
    fn a06_0106_full_desert_registers_non_protected_structure() {
        let mut world = flat(4200, 1200);
        world.world_surface = 400.0;
        let mut gv = super::super::pipeline::GenVars::default();
        let mut rng = Rng(0x5EED);
        assert!(full_desert(&mut world, &mut gv, -1, 400.0, 0.5, &mut rng));
        let underground = gv.underground_desert.expect("combined area recorded");
        // CombinedArea = underground deflated by 10; area = (X, 50, Width,
        // Bottom - 20) inflated by 10 -> (X - 10, 40, Width + 20, Bottom).
        assert_eq!(
            gv.structures,
            vec![(
                underground.x,
                40,
                underground.w,
                underground.bottom() - 10
            )],
            "AddStructure(area, 10) lands its inflated rect in gv.structures"
        );
        assert!(
            gv.protected_structures.is_empty(),
            "AddStructure is not protected: CanPlace must not see the desert"
        );
    }
}
