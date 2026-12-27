//! W4-g30 — TileDrawing pass 3: the `Draw` loop's per-cell classification
//! switch (`TileDrawing.cs:539-728`) and the deferred special-point registry
//! it feeds (`TileCounterType` `:21-35`, `_specialsCount`/`_specialPositions`
//! `:78-80`, `AddSpecialPoint` `:183-186`, `ClearSpecialBlockCounts`
//! `:393-407`). Research/09 pass row 4: the port inlines grass/vines/trees and
//! loses C#'s "collect first, draw after" order — this module ports the
//! MISSING collect half.
//!
//! C# `Draw(solidLayer)` walks the screen area row-major (`:509-511`), gates
//! each cell on `active()` + `IsTileDrawLayerSolid` (`:522`, `:4509-4516`),
//! then classifies (`:539-728`): most special families register a point and
//! `continue` (the cell never draws through `DrawSingleTile`); the vine
//! threads crawl to the strip root first (`:750-788`); 491/597/617 register
//! AND fall through to `DrawSingleTile` (`break` arms); 530/705 fall through
//! only outside their multi-tile frame range; the default arm defers
//! `ShouldSwayInWind` tiles (`:7855-7870`) as WindyGrass. `PostDrawTiles`
//! (`:419-447`) later drains the buckets in its own pass order.
//!
//! UNWIRED (the S1-G-1e pattern): the `draw_tiles` seam is contested by the
//! in-flight pass siblings (g28/g29 passes 1-2, g31/g32 passes 4-5). Intended
//! call sites at the family merge:
//! * `render/tiles.rs:586-640` — the inline vine-root collection becomes
//!   `collect_special_points`' Vine bucket (same crawl, same dedup);
//! * `render/pylons.rs::special_kind` (`:172-180`) — its 491/597/617 gates
//!   duplicate `:700-717`; the passes consume the registry buckets instead;
//! * `render/tiles.rs:915+` — the inline sunflower draw becomes the
//!   MultiTileGrass bucket drain (`DrawMultiTileGrass`, pass 5);
//! * `render/tiles.rs:882-896` — the inline sway gate becomes
//!   `should_sway_in_wind` (the port currently applies the type-227 frame
//!   exceptions to EVERY kind; C# `:7865` gates them on `type == 227`).
//!
//! Deviations: `EmitLiquidDrops` (`:698`, `:7741+`) is the particle battery
//! (W4-d60) — the driver records the cells, rolls no RNG (the determinism
//! rule). The C# null-tile arm (`:514-519`, lazy `new Tile()` + `mapTime +=
//! 60`) has no port counterpart (the tile array is dense). The fixed 9000
//! slots per bucket (`:68`, `:194`) grow here instead of throwing
//! `IndexOutOfRangeException`: the Vec never drops a point, matching C# for
//! every draw area that does not overflow the fixed array.
#![allow(dead_code)] // UNWIRED — see the module doc; the wiring is the pass-family merge step.

use crate::render::tile_draw_pass::LegacyCaches;
use crate::render::vines;
use std::collections::HashSet;
use tr_core::tiledata as td;
use tr_core::World;

/// `TileDrawing.MAX_SPECIALS` (`TileDrawing.cs:68`): the per-bucket slot
/// count of the ctor's `new Point[9000]` arrays (`:194`).
pub(crate) const MAX_SPECIALS: usize = 9000;

/// `TileCounterType` (`TileDrawing.cs:21-35`) — the discriminants ARE the
/// `_specialsCount`/`_specialPositions` indices (`:185`), so the order is
/// load-bearing. `BiomeGrass` (5) is never registered by any C# call site
/// and is the one bucket `ClearSpecialBlockCounts` skips (`:393-407`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub(crate) enum TileCounterType {
    Tree = 0,
    WindyGrass = 1,
    MultiTileGrass = 2,
    MultiTileVine = 3,
    Vine = 4,
    BiomeGrass = 5,
    VoidLens = 6,
    ReverseVine = 7,
    TeleportationPylon = 8,
    MasterTrophy = 9,
    AnyDirectionalGrass = 10,
}

/// The classification switch's outcome for one cell (`TileDrawing.cs:539-728`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CellClass {
    /// `DrawSingleTile` (`:729`) — the switch fell through (`break`/default).
    SingleTile,
    /// `AddSpecialPoint` + `continue`: the cell never draws inline.
    Deferred(TileCounterType),
    /// `AddSpecialPoint` + `break`: the special registers AND the cell draws
    /// through `DrawSingleTile` (the 491/597/617 arms, `:700-717`).
    DeferredAndSingle(TileCounterType),
    /// `continue` with NO registration — a gated multi-tile cell whose frame
    /// is not the object's anchor (e.g. tile 34 off the `% 54` grid).
    Skip,
    /// `CrawlToTopOfVineAndAddSpecialPoint` + `continue` (`:549`).
    VineCrawl,
    /// `CrawlToBottomOfReverseVineAndAddSpecialPoint` + `continue` (`:552`).
    ReverseVineCrawl,
    /// `EmitLiquidDrops` + `continue` (`:698`) — the drip particles
    /// (373/374/375/461/709); the driver records the cell for W4-d60.
    LiquidDrops,
}

/// `_specialsCount`/`_specialPositions` (`TileDrawing.cs:78-80`) plus the two
/// crawl dedup lists `_vineRootsPositions`/`_reverseVineRootsPositions`
/// (`:120-122`, cleared at `:395-396`). C# clears the counts only in the
/// NON-solid `Draw` pass (`ClearCachedTileDraws(false)` at `:483` ->
/// `ClearSpecialBlockCounts`, `:6711-6722`); `PostDrawTiles(false)`
/// (`:419-439`) drains the buckets between the non-solid and solid passes
/// (`Main.cs:58570-58601`). Tree trunks (tile 5) are non-solid
/// (`tileSolid[5] = false`, `Main.cs:8156`), so the Tree points are
/// registered in the non-solid pass and drained by `PostDrawTiles(false)`
/// before the solid pass. The port drives both layers through the same
/// instance and clears once per frame, before the non-solid walk (the
/// `Draw(solid:false)` call site).
pub(crate) struct SpecialPoints {
    /// The 11 buckets, indexed by `TileCounterType as usize` (`:185`).
    pub buckets: [Vec<(i32, i32)>; 11],
    /// `_vineRootsPositions` — the forward-crawl dedup (`:763-765`).
    pub vine_roots_seen: HashSet<(i32, i32)>,
    /// `_reverseVineRootsPositions` — the reverse-crawl dedup (`:783-785`).
    pub reverse_vine_roots_seen: HashSet<(i32, i32)>,
    /// Port-side record of the `EmitLiquidDrops` cells (`:698`) — the
    /// particle battery (W4-d60) consumes `(x, y, kind)`; no C# counterpart
    /// (C# emits immediately).
    pub liquid_drop_cells: Vec<(i32, i32, u16)>,
    /// Port-side count of the cells that reached `DrawSingleTile` (`:729`) —
    /// a wiring witness, no C# counterpart.
    pub single_tiles: u32,
}

impl SpecialPoints {
    /// The ctor's 11 empty buckets (`TileDrawing.cs:192-195`).
    pub fn new() -> Self {
        Self {
            buckets: std::array::from_fn(|_| Vec::new()),
            vine_roots_seen: HashSet::new(),
            reverse_vine_roots_seen: HashSet::new(),
            liquid_drop_cells: Vec::new(),
            single_tiles: 0,
        }
    }

    /// `AddSpecialPoint` (`TileDrawing.cs:183-186`): append, no dedup (only
    /// the crawls dedup). The bucket Vec grows: C# indexes a fixed
    /// `Point[9000]` and throws past the cap; the port never drops a point
    /// (see the module doc).
    pub fn add_special_point(&mut self, x: i32, y: i32, kind: TileCounterType) {
        let bucket = &mut self.buckets[kind as usize];
        bucket.push((x, y));
    }

    /// `ClearSpecialBlockCounts` (`TileDrawing.cs:393-407`): the two root
    /// lists first (`:395-396`), then the counts in the C#'s exact order
    /// 3,2,6,4,1,10,0,7,8,9 — index 5 (`BiomeGrass`) is NOT cleared (it is
    /// never written either, so the bucket stays empty in practice). The
    /// port-side records reset with the draw.
    pub fn clear_special_block_counts(&mut self) {
        self.vine_roots_seen.clear();
        self.reverse_vine_roots_seen.clear();
        for idx in [3usize, 2, 6, 4, 1, 10, 0, 7, 8, 9] {
            self.buckets[idx].clear();
        }
        self.liquid_drop_cells.clear();
        self.single_tiles = 0;
    }
}

/// `IsTileDrawLayerSolid` (`TileDrawing.cs:4509-4516`): the nullable
/// `TileID.Sets.DrawTileInSolidLayer` override wins, else `Main.tileSolid`
/// (`_tileSolid`, `:175`). The generated table encodes the five explicit
/// `true` ids (11/78/470/475/579, `TileID.cs:219-231`) as 1 and the `null`
/// default as 0 — the C# set carries no `false` entries, so nonzero ⇔
/// `HasValue`. An out-of-table kind falls to the solid set (`TileSet::has`
/// bounds-checks).
pub(crate) fn is_tile_draw_layer_solid(kind: u16) -> bool {
    let idx = kind as usize;
    if idx < td::TILE_COUNT && td::SET_DRAW_TILE_IN_SOLID_LAYER[idx] != 0 {
        return td::SET_DRAW_TILE_IN_SOLID_LAYER[idx] == 1;
    }
    td::TILE_SOLID.has(kind)
}

/// `ShouldSwayInWind` (`TileDrawing.cs:7855-7870`): the settings gate, the
/// `SwaysInWindBasic` set, and the type-227 dye-plant frame exceptions —
/// the exceptions are gated on `type == 227` in C# (the inline port at
/// `tiles.rs:882-883` applies them to every kind; this is the faithful gate).
pub(crate) fn should_sway_in_wind(kind: u16, frame_x: i16, sway_enabled: bool) -> bool {
    // `Main.SettingsEnabled_TilesSwayInWind` (`:7857`) — the port's
    // `Wind::sway_enabled` rides the same setting.
    if !sway_enabled {
        return false;
    }
    if !tr_core::wind::SWAYS_IN_WIND_BASIC.has(kind) {
        return false;
    }
    if kind == 227 && matches!(frame_x, 204 | 238 | 408 | 442 | 476) {
        return false;
    }
    true
}

/// The `Draw` classification switch (`TileDrawing.cs:539-728`) for one
/// active, layer-matched cell. `frame_x`/`frame_y` are the raw `tile.frameX/
/// frameY` (`:533-534`); C# `%`/`/` truncate toward zero, which Rust's i16
/// operators reproduce. `sway_enabled` feeds the default arm's
/// `ShouldSwayInWind` (`:722`).
pub(crate) fn classify_tile(
    kind: u16,
    frame_x: i16,
    frame_y: i16,
    sway_enabled: bool,
) -> CellClass {
    use CellClass::*;
    use TileCounterType::*;
    let fx = frame_x as i32;
    let fy = frame_y as i32;
    match kind {
        // `:541-553` — the VineThreads crawl (the set order differs from
        // `TileID.Sets.IsVine`; the switch lists them explicitly).
        52 | 62 | 115 | 205 | 382 | 528 | 636 | 638 => VineCrawl,
        // `:551-553`.
        549 => ReverseVineCrawl,
        // `:554-559` — hanging planter boxes (3×3). The `continue` sits
        // OUTSIDE the gate (`:559`): an off-anchor cell skips, never sways.
        34 if fx % 54 == 0 && fy % 54 == 0 => Deferred(MultiTileVine),
        34 => Skip,
        // `:560-565` — the 698 hanging pot (1-wide anchor row).
        698 if fx % 18 == 0 && fy == 0 => Deferred(MultiTileVine),
        698 => Skip,
        // `:566-571` — the 454 hanging chain lantern (4×3).
        454 if fx % 72 == 0 && fy % 54 == 0 => Deferred(MultiTileVine),
        454 => Skip,
        // `:572-582` — the 1×2 hanging family.
        42 | 270 | 271 | 572 | 581 | 660 if fx % 18 == 0 && fy % 36 == 0 => {
            Deferred(MultiTileVine)
        }
        42 | 270 | 271 | 572 | 581 | 660 => Skip,
        // `:583-588` — the 91 hanging bottle (1×3).
        91 if fx % 18 == 0 && fy % 54 == 0 => Deferred(MultiTileVine),
        91 => Skip,
        // `:589-596` — the 2×2 hanging family.
        95 | 126 | 444 if fx % 36 == 0 && fy % 36 == 0 => Deferred(MultiTileVine),
        95 | 126 | 444 => Skip,
        // `:597-604` — the 2×3 hanging family.
        465 | 591 | 592 if fx % 36 == 0 && fy % 54 == 0 => Deferred(MultiTileVine),
        465 | 591 | 592 => Skip,
        // `:605-610` — the sunflower (2×4, anchor row 0).
        27 if fx % 36 == 0 && fy == 0 => Deferred(MultiTileGrass),
        27 => Skip,
        // `:611-618` — the 2×2 potted plants.
        236 | 238 | 702 if fx % 36 == 0 && fy == 0 => Deferred(MultiTileGrass),
        236 | 238 | 702 => Skip,
        // `:619-628` — the 233 jungle plant: TWO independent anchors (the
        // 3×2 top at frameY 0, the 2×2 bulb at frameY 36).
        233 => {
            if fy == 0 && fx % 54 == 0 {
                return Deferred(MultiTileGrass);
            }
            if fy == 36 && fx % 36 == 0 {
                return Deferred(MultiTileGrass);
            }
            Skip
        }
        // `:629-634` / `:635-640` — the 652/651 tall grasses (no row gate).
        652 if fx % 36 == 0 => Deferred(MultiTileGrass),
        652 => Skip,
        651 if fx % 54 == 0 => Deferred(MultiTileGrass),
        651 => Skip,
        // `:641-650` — 530 OasisPlants: the multi-tile half lives below
        // frameX 270; the rest of the sheet `break`s straight to
        // DrawSingleTile (`:650`) — NO default-arm sway check.
        530 if fx < 270 => {
            if fx % 54 == 0 && fy == 0 {
                return Deferred(MultiTileGrass);
            }
            Skip
        }
        530 => SingleTile,
        // `:651-660` — 705 SeaOats: the same split modulo the 486 style block.
        705 if fx % 486 < 270 => {
            if fx % 54 == 0 && fy % 36 == 0 {
                return Deferred(MultiTileGrass);
            }
            Skip
        }
        705 => SingleTile,
        // `:661-668` — the 485/489/490 2×1 wind toys.
        485 | 489 | 490 if fy == 0 && fx % 36 == 0 => Deferred(MultiTileGrass),
        485 | 489 | 490 => Skip,
        // `:669-680` — the 521-527 2×1 crystal shards.
        521..=527 if fy == 0 && fx % 36 == 0 => Deferred(MultiTileGrass),
        521..=527 => Skip,
        // `:681-686` — the 493 golf flag (1-wide, row 0).
        493 if fy == 0 && fx % 18 == 0 => Deferred(MultiTileGrass),
        493 => Skip,
        // `:687-692` — the 519 campfire: columns 0-4 register; the
        // `continue` (`:692`) is outside the gate, so the high columns skip.
        519 => {
            if fx / 18 <= 4 {
                return Deferred(MultiTileGrass);
            }
            Skip
        }
        // `:693-699` — the drip tiles: EmitLiquidDrops, then continue.
        373 | 374 | 375 | 461 | 709 => LiquidDrops,
        // `:700-705` — the void lens: the 18/18 sub-cell registers AND draws.
        491 => {
            if fx == 18 && fy == 18 {
                return DeferredAndSingle(VoidLens);
            }
            SingleTile
        }
        // `:706-711` — the pylon anchor (3-wide, row 0), register AND draw.
        597 => {
            if fx % 54 == 0 && fy == 0 {
                return DeferredAndSingle(TeleportationPylon);
            }
            SingleTile
        }
        // `:712-717` — the master trophy anchor (3×4), register AND draw.
        617 => {
            if fx % 54 == 0 && fy % 72 == 0 {
                return DeferredAndSingle(MasterTrophy);
            }
            SingleTile
        }
        // `:718-720` — every 184 cell is an AnyDirectionalGrass point.
        184 => Deferred(AnyDirectionalGrass),
        // `:721-727` — the default arm: sway candidates defer as WindyGrass.
        _ => {
            if should_sway_in_wind(kind, frame_x, sway_enabled) {
                Deferred(WindyGrass)
            } else {
                SingleTile
            }
        }
    }
}

/// `CrawlToBottomOfReverseVineAndAddSpecialPoint` (`TileDrawing.cs:770-788`):
/// crawl DOWN from the reverse-vine cell until a tile whose TOP edge accepts
/// an attachment (or an inactive cell) is found; the root is the row ABOVE it
/// (`y = k - 1`, `:778`). Unlike the forward crawl the loop starts AT `j`
/// (`:773`) and runs to `Main.maxTilesY` exclusive. Dedup on
/// `_reverseVineRootsPositions` (`:783-786`).
pub(crate) fn collect_reverse_vine_root(
    world: &World,
    x: i32,
    j: i32,
    reg: &mut SpecialPoints,
) {
    let mut y = j;
    // `for (int k = j; k < Main.maxTilesY; k++)` (`:773`).
    for k in j..world.height {
        // `WorldGen.TopEdgeCanBeAttachedTo(i, k) || !tile.active()` (`:776`).
        let attach = tr_core::torch::top_edge_can_be_attached_to(world, x, k);
        let active = world.tile(x, k).is_some_and(|t| t.active());
        if attach || !active {
            y = k - 1;
            break;
        }
    }
    if reg.reverse_vine_roots_seen.insert((x, y)) {
        reg.add_special_point(x, y, TileCounterType::ReverseVine);
    }
}

/// Apply one cell's `CellClass` to the registry — the switch body's side
/// effects (`TileDrawing.cs:549-727`). Returns whether `DrawSingleTile`
/// runs for the cell (`:729`). The forward crawl delegates to the ported
/// `vines::collect_vine_root` (S1-G-1a, the same `:750-768` port) and copies
/// its new roots into the Vine bucket so both views stay in sync.
pub(crate) fn apply_cell_class(
    world: &World,
    x: i32,
    y: i32,
    kind: u16,
    class: CellClass,
    reg: &mut SpecialPoints,
) -> bool {
    match class {
        CellClass::SingleTile => true,
        CellClass::Deferred(t) => {
            reg.add_special_point(x, y, t);
            false
        }
        CellClass::DeferredAndSingle(t) => {
            reg.add_special_point(x, y, t);
            true
        }
        CellClass::Skip => false,
        CellClass::VineCrawl => {
            // The S1-G-1a crawl keeps its own Vec/HashSet shape; feed it the
            // registry's dedup set and mirror new roots into bucket 4.
            let mut roots = Vec::new();
            vines::collect_vine_root(world, x, y, &mut reg.vine_roots_seen, &mut roots);
            for root in roots {
                reg.add_special_point(root.0, root.1, TileCounterType::Vine);
            }
            false
        }
        CellClass::ReverseVineCrawl => {
            collect_reverse_vine_root(world, x, y, reg);
            false
        }
        CellClass::LiquidDrops => {
            // `EmitLiquidDrops(i, j, tile, type)` (`:698`): the particle
            // battery owns the rolls; the driver records the cell only.
            reg.liquid_drop_cells.push((x, y, kind));
            false
        }
    }
}

/// `CacheSpecialDraws_Part1`'s two TE-FREE legacy arms (`TileDrawing.cs:4280-4287`,
/// inside `CacheSpecialDraws_Part1` which starts at `:4184`):
/// the 620 Empress-butterfly jar registers at draw frame (0, 0) and the 237
/// `SunOrb` at (18, 0). Both are pure frame tests — no `TileEntityType<T>.Find`
/// — and both sit ABOVE the `skipDraw` early-out (`:4288-4291`), so they
/// register even for a cell that will not draw. `DrawSpecialTilesLegacy` then
/// draws `TextureAssets.SunOrb` for the 237 (`:8063-8066`) and the butterfly
/// cage for the 620 (`:8158`), hence [`LegacyCaches`] and not a
/// `TileCounterType` bucket.
pub(crate) fn cache_legacy_point(
    x: i32,
    y: i32,
    kind: u16,
    draw_frame_x: i16,
    draw_frame_y: i16,
    legacy: &mut LegacyCaches,
) {
    if legacy_point(kind, draw_frame_x, draw_frame_y) {
        legacy.add_special_legacy_point(x, y);
    }
}

/// The pure frame test behind [`cache_legacy_point`] (`TileDrawing.cs:4280-
/// 4287`): `tileType == 620 && frameX == 0 && frameY == 0` (the butterfly
/// jar) or `tileType == 237 && frameX == 18 && frameY == 0` (the sun orb).
/// Shared with the fused draw pass, which registers the same points into its
/// per-pass list.
pub(crate) fn legacy_point(kind: u16, draw_frame_x: i16, draw_frame_y: i16) -> bool {
    (kind == 620 && draw_frame_x == 0 && draw_frame_y == 0)
        || (kind == 237 && draw_frame_x == 18 && draw_frame_y == 0)
}

/// `CacheSpecialDraws_Part1`'s Tree tail (`TileDrawing.cs:4292-4316`), called
/// from `DrawSingleTile` (`:1001`) with the `GetTileDrawData`-corrected
/// `tileFrameX/tileFrameY` (the overrides included — the port's caller passes
/// `frame_x_override.unwrap_or(tile.frame_x)`) and `skip_draw = !flag`
/// (`:1001`; `flag` is the `IsVisible`-driven draw flag of `:979-996`). The
/// 323 palm fronds (`88 <= frameX <= 132`) and the trunk-branch cells of the
/// tree family (`frameY >= 198 && frameX >= 22`) register a Tree point so
/// `DrawTrees` (`:8211`) draws the canopy/branches there. The `skipDraw`
/// early-out (`:4288-4291`) precedes the switch, so a hidden cell registers
/// NO Tree point. Of the six legacy arms above that gate (`:4186-4279` —
/// 395/698/520/471/470/475) every one calls `TileEntityType<T>.Find`, so
/// they still need the TileEntity store (research/09 row
/// "Tile-entity-bearing furniture"); the two arms that are pure frame tests
/// live in [`cache_legacy_point`].
pub(crate) fn cache_tree_point(
    x: i32,
    y: i32,
    kind: u16,
    draw_frame_x: i16,
    draw_frame_y: i16,
    skip_draw: bool,
    reg: &mut SpecialPoints,
) {
    let fx = draw_frame_x as i32;
    let fy = draw_frame_y as i32;
    if skip_draw {
        return;
    }
    let tree = match kind {
        // `case 323` (`:4294-4298`).
        323 => fx <= 132 && fx >= 88,
        // `case 5/583-589/596/616/634` (`:4300-4315`).
        5 | 583 | 584 | 585 | 586 | 587 | 588 | 589 | 596 | 616 | 634 => fy >= 198 && fx >= 22,
        _ => false,
    };
    if tree {
        reg.add_special_point(x, y, TileCounterType::Tree);
    }
}

/// The `Draw` loop's classification walk (`TileDrawing.cs:509-732`) over the
/// half-open screen area `[x0..x1) × [y0..y1)` for ONE layer. Row-major, y
/// outer / x inner (`:509-511`: `i < lastTileY + 4`, `j < lastTileX + 2`).
/// Per cell: inactive or layer-mismatched cells skip
/// (`:522`), then the switch classifies and the registry collects. The
/// `solid_layer` flag selects the layer gate — C# calls `Draw` twice per
/// frame (`Main.cs:58570-58601`), and the registry is cleared at the start of
/// the non-solid `Draw` (`ClearCachedTileDraws`, `:483`, `:6711-6722`).
///
/// The C# screen-area margins (`+4` rows below, `-2/+2` columns) are applied
/// inside `Draw` (`:509-511`); `GetScreenDrawArea` (`:6672-6696`) outputs
/// unpadded bounds. `tile_pass::draw_loop_bounds` applies the same padding
/// and returns `(x0, x1_exclusive, y0, y1_exclusive)`, so the caller passes
/// that loop rect directly and this driver walks exactly it (A07-0227).
pub(crate) fn collect_special_points(
    world: &World,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    solid_layer: bool,
    sway_enabled: bool,
    reg: &mut SpecialPoints,
) {
    for y in y0..y1 {
        for x in x0..x1 {
            // `Main.tile[j, i]` (`:513`); the null-tile arm (`:514-519`)
            // lazily allocates + bumps mapTime — the dense port array has no
            // null cells, an out-of-bounds read is simply skipped.
            let Some(tile) = world.tile(x, y) else {
                continue;
            };
            // `!tile.active() || IsTileDrawLayerSolid(type) != solidLayer`
            // (`:522`). The `ShowUnbreakableWall` debug arm (`tile.wall ==
            // 350`) has no port toggle — skipped like the other DebugOptions.
            if !tile.active() || is_tile_draw_layer_solid(tile.kind) != solid_layer {
                continue;
            }
            let class = classify_tile(tile.kind, tile.frame_x, tile.frame_y, sway_enabled);
            if apply_cell_class(world, x, y, tile.kind, class, reg) {
                reg.single_tiles += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::tile::FLAG_ACTIVE;

    fn world(w: i32, h: i32) -> World {
        let mut world = World::new("t".into(), w, h);
        world.compute_column_surface();
        world.compute_chunks();
        world
    }

    fn put(w: &mut World, x: i32, y: i32, kind: u16, fx: i16, fy: i16) {
        let i = w.index(x, y);
        w.tiles[i].kind = kind;
        w.tiles[i].flags = FLAG_ACTIVE;
        w.tiles[i].frame_x = fx;
        w.tiles[i].frame_y = fy;
    }

    /// Witness: the enum discriminants ARE the C# bucket indices
    /// (`TileDrawing.cs:21-35` vs `:185`'s `(int)type` index).
    #[test]
    fn w4_g30_the_counter_discriminants_are_the_bucket_indices() {
        assert_eq!(TileCounterType::Tree as usize, 0);
        assert_eq!(TileCounterType::WindyGrass as usize, 1);
        assert_eq!(TileCounterType::MultiTileGrass as usize, 2);
        assert_eq!(TileCounterType::MultiTileVine as usize, 3);
        assert_eq!(TileCounterType::Vine as usize, 4);
        assert_eq!(TileCounterType::BiomeGrass as usize, 5);
        assert_eq!(TileCounterType::VoidLens as usize, 6);
        assert_eq!(TileCounterType::ReverseVine as usize, 7);
        assert_eq!(TileCounterType::TeleportationPylon as usize, 8);
        assert_eq!(TileCounterType::MasterTrophy as usize, 9);
        assert_eq!(TileCounterType::AnyDirectionalGrass as usize, 10);
    }

    /// Witness: `AddSpecialPoint` (`:183-186`) appends without dedup and
    /// never drops a point — the bucket Vec grows past the C# `Point[9000]`
    /// fixed slot count (`:68`, `:194`).
    #[test]
    fn w4_g30_add_special_point_appends_and_caps_at_9000() {
        let mut reg = SpecialPoints::new();
        reg.add_special_point(1, 2, TileCounterType::WindyGrass);
        reg.add_special_point(1, 2, TileCounterType::WindyGrass);
        assert_eq!(reg.buckets[1], vec![(1, 2), (1, 2)]);
        for i in 0..(MAX_SPECIALS + 5) {
            reg.add_special_point(i as i32, 0, TileCounterType::MultiTileGrass);
        }
        assert_eq!(reg.buckets[2].len(), MAX_SPECIALS + 5);
        assert_eq!(reg.buckets[2][0], (0, 0));
        assert_eq!(reg.buckets[2][MAX_SPECIALS], (MAX_SPECIALS as i32, 0));
    }

    /// Witness: `ClearSpecialBlockCounts` (`:393-407`) clears the two root
    /// lists and the ten buckets in the C# order — index 5 (BiomeGrass) is
    /// the one bucket the method never touches.
    #[test]
    fn w4_g30_clear_skips_the_biome_grass_bucket() {
        let mut reg = SpecialPoints::new();
        for idx in 0..11 {
            reg.buckets[idx].push((idx as i32, 0));
        }
        reg.vine_roots_seen.insert((1, 1));
        reg.reverse_vine_roots_seen.insert((2, 2));
        reg.liquid_drop_cells.push((3, 3, 373));
        reg.single_tiles = 7;
        reg.clear_special_block_counts();
        for idx in [0usize, 1, 2, 3, 4, 6, 7, 8, 9, 10] {
            assert!(reg.buckets[idx].is_empty(), "bucket {idx}");
        }
        assert_eq!(reg.buckets[5], vec![(5, 0)]);
        assert!(reg.vine_roots_seen.is_empty());
        assert!(reg.reverse_vine_roots_seen.is_empty());
        assert!(reg.liquid_drop_cells.is_empty());
        assert_eq!(reg.single_tiles, 0);
    }

    /// Witness: `IsTileDrawLayerSolid` (`:4509-4516`) — the five explicit
    /// `DrawTileInSolidLayer` overrides (`TileID.cs:219-231`: 11/78/470/475/
    /// 579 all `true`) win over `Main.tileSolid`; everything else falls to
    /// the solid set. 11 (open door) and 470/475 (display doll/hat rack) are
    /// NOT in `tileSolid`, so the override is observable.
    #[test]
    fn w4_g30_the_solid_layer_override_beats_tile_solid() {
        for kind in [11u16, 78, 470, 475, 579] {
            assert!(is_tile_draw_layer_solid(kind), "override kind {kind}");
        }
        // Dirt (0) is solid, grass-covered dirt included; a vine (52) and a
        // torch (4) are not — no override, so the solid set decides.
        assert!(is_tile_draw_layer_solid(0));
        assert!(!is_tile_draw_layer_solid(52));
        assert!(!is_tile_draw_layer_solid(4));
        // Out-of-table kinds fall through without panicking.
        assert!(!is_tile_draw_layer_solid(700));
        assert!(!is_tile_draw_layer_solid(u16::MAX));
    }

    /// Witness: `ShouldSwayInWind` (`:7855-7870`) — the settings gate, the
    /// `SwaysInWindBasic` membership, and the frame exceptions gated on
    /// `type == 227` ONLY (the inline port's every-kind exception is the
    /// deviation this gate fixes).
    #[test]
    fn w4_g30_sway_gate_is_settings_set_and_227_only() {
        // 83 is a SwaysInWindBasic herb; 227 is the dye plant.
        assert!(should_sway_in_wind(83, 0, true));
        assert!(!should_sway_in_wind(83, 0, false));
        assert!(!should_sway_in_wind(0, 0, true)); // dirt never sways
        // The five exception frames kill the sway on 227 only.
        for fx in [204i16, 238, 408, 442, 476] {
            assert!(!should_sway_in_wind(227, fx, true), "227 frame {fx}");
            // 83 at the same frameX still sways — C# gates on type == 227.
            assert!(should_sway_in_wind(83, fx, true), "83 frame {fx}");
        }
        assert!(should_sway_in_wind(227, 0, true));
        assert!(should_sway_in_wind(227, 18, true));
    }

    /// Witness: the vine arms (`:541-553`) — all eight VineThreads ids crawl
    /// forward, 549 crawls reverse, regardless of frame.
    #[test]
    fn w4_g30_vine_threads_crawl_and_549_reverses() {
        for kind in [52u16, 62, 115, 205, 382, 528, 636, 638] {
            assert_eq!(classify_tile(kind, 0, 0, true), CellClass::VineCrawl);
            assert_eq!(classify_tile(kind, 17, 35, true), CellClass::VineCrawl);
        }
        assert_eq!(classify_tile(549, 0, 0, true), CellClass::ReverseVineCrawl);
    }

    /// Witness: the MultiTileVine anchor gates (`:554-604`) — each family's
    /// `%` grid, and the `continue` OUTSIDE the gate: an off-anchor cell
    /// skips, it never falls to the default sway arm.
    #[test]
    fn w4_g30_multi_tile_vine_anchors_and_off_grid_skips() {
        use CellClass::*;
        use TileCounterType::MultiTileVine as V;
        // 34: 54×54 grid; 698: 18-wide row 0; 454: 72×54.
        assert_eq!(classify_tile(34, 0, 0, true), Deferred(V));
        assert_eq!(classify_tile(34, 54, 108, true), Deferred(V));
        assert_eq!(classify_tile(34, 18, 0, true), Skip);
        assert_eq!(classify_tile(698, 18, 0, true), Deferred(V));
        assert_eq!(classify_tile(698, 0, 18, true), Skip);
        assert_eq!(classify_tile(454, 72, 54, true), Deferred(V));
        assert_eq!(classify_tile(454, 36, 0, true), Skip);
        // The 1×2 family: 18×36; 91: 18×54; 95/126/444: 36×36; 465/591/592: 36×54.
        for kind in [42u16, 270, 271, 572, 581, 660] {
            assert_eq!(classify_tile(kind, 18, 36, true), Deferred(V));
            assert_eq!(classify_tile(kind, 0, 18, true), Skip);
        }
        assert_eq!(classify_tile(91, 18, 54, true), Deferred(V));
        assert_eq!(classify_tile(91, 18, 36, true), Skip);
        for kind in [95u16, 126, 444] {
            assert_eq!(classify_tile(kind, 36, 36, true), Deferred(V));
            assert_eq!(classify_tile(kind, 18, 36, true), Skip);
        }
        for kind in [465u16, 591, 592] {
            assert_eq!(classify_tile(kind, 36, 54, true), Deferred(V));
            assert_eq!(classify_tile(kind, 36, 36, true), Skip);
        }
    }

    /// Witness: the MultiTileGrass anchors (`:605-692`) — the sunflower 27
    /// (36×row0), the potted plants, the 233 TWO-anchor jungle plant, the
    /// no-row-gate 652/651, the wind toys, the shards, the golf flag and the
    /// campfire column split.
    #[test]
    fn w4_g30_multi_tile_grass_anchors() {
        use CellClass::*;
        use TileCounterType::MultiTileGrass as G;
        assert_eq!(classify_tile(27, 36, 0, true), Deferred(G));
        assert_eq!(classify_tile(27, 0, 18, true), Skip);
        for kind in [236u16, 238, 702] {
            assert_eq!(classify_tile(kind, 36, 0, true), Deferred(G));
            assert_eq!(classify_tile(kind, 36, 18, true), Skip);
        }
        // 233: the 54-wide top at row 0 AND the 36-wide bulb at row 36.
        assert_eq!(classify_tile(233, 54, 0, true), Deferred(G));
        assert_eq!(classify_tile(233, 36, 36, true), Deferred(G));
        assert_eq!(classify_tile(233, 36, 0, true), Skip);
        assert_eq!(classify_tile(233, 54, 36, true), Skip);
        // 652/651: column gates only, no row gate.
        assert_eq!(classify_tile(652, 36, 54, true), Deferred(G));
        assert_eq!(classify_tile(652, 18, 0, true), Skip);
        assert_eq!(classify_tile(651, 54, 18, true), Deferred(G));
        assert_eq!(classify_tile(651, 36, 0, true), Skip);
        for kind in [485u16, 489, 490] {
            assert_eq!(classify_tile(kind, 36, 0, true), Deferred(G));
            assert_eq!(classify_tile(kind, 36, 18, true), Skip);
        }
        for kind in 521u16..=527 {
            assert_eq!(classify_tile(kind, 36, 0, true), Deferred(G));
            assert_eq!(classify_tile(kind, 0, 18, true), Skip);
        }
        assert_eq!(classify_tile(493, 18, 0, true), Deferred(G));
        assert_eq!(classify_tile(493, 18, 18, true), Skip);
        // 519: columns 0-4 register (frameX/18 <= 4), the rest skip.
        assert_eq!(classify_tile(519, 72, 0, true), Deferred(G)); // col 4
        assert_eq!(classify_tile(519, 90, 0, true), Skip); // col 5
    }

    /// Witness: the 530/705 frame-range split (`:641-660`) — below the cut
    /// the multi-tile gate applies (off-anchor skips); at/above the cut the
    /// `break` goes STRAIGHT to DrawSingleTile (`:650`/`:660`), never through
    /// the default arm.
    #[test]
    fn w4_g30_oasis_and_sea_oats_split_at_the_frame_cut() {
        use CellClass::*;
        use TileCounterType::MultiTileGrass as G;
        assert_eq!(classify_tile(530, 54, 0, true), Deferred(G));
        assert_eq!(classify_tile(530, 18, 0, true), Skip);
        assert_eq!(classify_tile(530, 270, 0, true), SingleTile);
        assert_eq!(classify_tile(530, 288, 18, true), SingleTile);
        // 705: the cut is modulo the 486 style block.
        assert_eq!(classify_tile(705, 54, 36, true), Deferred(G));
        assert_eq!(classify_tile(705, 18, 36, true), Skip);
        assert_eq!(classify_tile(705, 270, 0, true), SingleTile);
        assert_eq!(classify_tile(705, 486, 0, true), Deferred(G)); // 486%486=0
        assert_eq!(classify_tile(705, 486 + 270, 0, true), SingleTile);
    }

    /// Witness: the `break` arms (`:700-717`) — 491/597/617 register AND
    /// draw when on-anchor, draw alone otherwise; the drip tiles (`:693-699`)
    /// emit and skip; 184 (`:718-720`) defers unconditionally.
    #[test]
    fn w4_g30_break_arms_register_and_draw_drips_record() {
        use CellClass::*;
        assert_eq!(
            classify_tile(491, 18, 18, true),
            DeferredAndSingle(TileCounterType::VoidLens)
        );
        assert_eq!(classify_tile(491, 0, 0, true), SingleTile);
        assert_eq!(classify_tile(491, 18, 0, true), SingleTile);
        assert_eq!(
            classify_tile(597, 54, 0, true),
            DeferredAndSingle(TileCounterType::TeleportationPylon)
        );
        assert_eq!(classify_tile(597, 0, 18, true), SingleTile);
        assert_eq!(
            classify_tile(617, 54, 72, true),
            DeferredAndSingle(TileCounterType::MasterTrophy)
        );
        assert_eq!(classify_tile(617, 54, 36, true), SingleTile);
        for kind in [373u16, 374, 375, 461, 709] {
            assert_eq!(classify_tile(kind, 0, 0, true), LiquidDrops);
        }
        assert_eq!(
            classify_tile(184, 17, 35, true),
            Deferred(TileCounterType::AnyDirectionalGrass)
        );
    }

    /// Witness: the default arm (`:721-727`) — sway candidates defer as
    /// WindyGrass, everything else reaches DrawSingleTile; the settings gate
    /// flips the whole arm.
    #[test]
    fn w4_g30_the_default_arm_defers_sway_candidates() {
        assert_eq!(
            classify_tile(83, 0, 0, true),
            CellClass::Deferred(TileCounterType::WindyGrass)
        );
        assert_eq!(classify_tile(83, 0, 0, false), CellClass::SingleTile);
        assert_eq!(classify_tile(0, 0, 0, true), CellClass::SingleTile);
        // 227's exception frames fall through the default arm to SingleTile.
        assert_eq!(classify_tile(227, 204, 0, true), CellClass::SingleTile);
    }

    /// Witness: `CacheSpecialDraws_Part1`'s Tree tail (`:4292-4316`) — the
    /// 323 frond column band and the trunk family's branch rows; the gates
    /// read the DRAW-DATA frames (the caller passes the overrides). The
    /// `skipDraw` early-out (`:4288-4291`) precedes the switch, so a hidden
    /// cell registers nothing here.
    #[test]
    fn w4_g30_the_tree_tail_registers_canopy_cells() {
        let mut reg = SpecialPoints::new();
        // 323 palm: 88 <= frameX <= 132 inclusive, any row.
        cache_tree_point(1, 1, 323, 88, 0, false, &mut reg);
        cache_tree_point(2, 1, 323, 132, 54, false, &mut reg);
        cache_tree_point(3, 1, 323, 87, 0, false, &mut reg);
        cache_tree_point(4, 1, 323, 133, 0, false, &mut reg);
        // The trunk family: frameY >= 198 AND frameX >= 22.
        cache_tree_point(5, 1, 5, 22, 198, false, &mut reg);
        cache_tree_point(6, 1, 589, 44, 220, false, &mut reg);
        cache_tree_point(7, 1, 5, 22, 197, false, &mut reg);
        cache_tree_point(8, 1, 5, 21, 198, false, &mut reg);
        // Non-tree kinds never register.
        cache_tree_point(9, 1, 0, 22, 198, false, &mut reg);
        assert_eq!(reg.buckets[0], vec![(1, 1), (2, 1), (5, 1), (6, 1)]);
        // `skipDraw` (`:4288`): the same canopy cell registers nothing.
        cache_tree_point(10, 1, 5, 22, 198, true, &mut reg);
        assert_eq!(reg.buckets[0], vec![(1, 1), (2, 1), (5, 1), (6, 1)]);
    }

    /// Witness: `CacheSpecialDraws_Part1`'s two TE-free legacy arms
    /// (`:4280-4287`) — the 620 jar at draw frame (0, 0) and the 237 SunOrb
    /// at (18, 0) register in the LEGACY list, and they do so ABOVE the
    /// `skipDraw` gate (the arm has no `skip_draw` argument, matching C#'s
    /// registration before the `:4288` early-out).
    #[test]
    fn w4_g30_the_frame_tested_legacy_arms_register() {
        let mut legacy = LegacyCaches::default();
        // 620: only the (0, 0) draw frame is the jar's anchor.
        cache_legacy_point(1, 2, 620, 0, 0, &mut legacy);
        cache_legacy_point(3, 2, 620, 18, 0, &mut legacy);
        cache_legacy_point(4, 2, 620, 0, 18, &mut legacy);
        // 237: only the (18, 0) draw frame is the SunOrb's anchor.
        cache_legacy_point(5, 2, 237, 18, 0, &mut legacy);
        cache_legacy_point(6, 2, 237, 0, 0, &mut legacy);
        cache_legacy_point(7, 2, 237, 18, 18, &mut legacy);
        // Every other kind stays out of the legacy list.
        cache_legacy_point(8, 2, 395, 0, 0, &mut legacy);
        cache_legacy_point(9, 2, 0, 0, 0, &mut legacy);
        assert_eq!(legacy.legacy_points, vec![(1, 2), (5, 2)]);
    }

    /// A 40x60 world with a reverse-vine (549) column at x=10, rows 20-22,
    /// standing on dirt at (10, 23).
    fn reverse_vine_world() -> World {
        let mut w = world(40, 60);
        put(&mut w, 10, 23, 0, 0, 0); // dirt — the ground attachment
        for y in 20..=22 {
            put(&mut w, 10, y, 549, 0, 0);
        }
        w
    }

    /// Witness: `CrawlToBottomOfReverseVineAndAddSpecialPoint` (`:770-788`)
    /// — every cell of one column resolves the SAME root (the row above the
    /// attachable dirt), deduped once; the loop starts AT j (`:773`), so an
    /// attachable cell at j itself roots at j-1 (the forward crawl starts
    /// at j-1 and would never test j).
    #[test]
    fn w4_g30_the_reverse_crawl_roots_above_the_attachment() {
        let w = reverse_vine_world();
        let mut reg = SpecialPoints::new();
        for y in 20..=22 {
            collect_reverse_vine_root(&w, 10, y, &mut reg);
        }
        assert_eq!(reg.buckets[TileCounterType::ReverseVine as usize], vec![(10, 22)]);
        // The k = j start: a solid cell at j roots immediately at j - 1.
        let mut w2 = world(40, 60);
        put(&mut w2, 10, 20, 0, 0, 0);
        let mut reg2 = SpecialPoints::new();
        collect_reverse_vine_root(&w2, 10, 20, &mut reg2);
        assert_eq!(reg2.buckets[TileCounterType::ReverseVine as usize], vec![(10, 19)]);
        // A lone vine cell with empty ground below: k = j + 1 is inactive,
        // so the root is the cell's own row (y = k - 1 = j).
        let mut w3 = world(40, 60);
        put(&mut w3, 10, 20, 549, 0, 0);
        let mut reg3 = SpecialPoints::new();
        collect_reverse_vine_root(&w3, 10, 20, &mut reg3);
        assert_eq!(reg3.buckets[TileCounterType::ReverseVine as usize], vec![(10, 20)]);
    }

    /// Witness: the driver (`:509-732`) — row-major order, the layer gate
    /// (`:522`), the vine crawl feeding bucket 4 with the S1-G-1a dedup, and
    /// the single-tile count. Fixture: dirt (solid) at (5,5), a torch
    /// (non-solid) at (6,5), a sunflower anchor + sub-cell at (7,5)/(8,5),
    /// and a vine strip hanging from dirt at (12,4).
    #[test]
    fn w4_g30_the_driver_walks_layers_and_collects_in_order() {
        let mut w = world(40, 40);
        put(&mut w, 5, 5, 0, 0, 0); // dirt — solid layer
        put(&mut w, 6, 5, 4, 0, 0); // torch — non-solid
        put(&mut w, 7, 5, 27, 0, 0); // sunflower anchor
        put(&mut w, 8, 5, 27, 18, 18); // sunflower sub-cell
        put(&mut w, 12, 4, 0, 0, 0); // vine attachment
        for y in 5..=7 {
            put(&mut w, 12, y, 52, 0, 0);
        }
        let mut reg = SpecialPoints::new();
        collect_special_points(&w, 0, 0, 40, 40, false, true, &mut reg);
        assert_eq!(reg.single_tiles, 1); // the torch only
        assert_eq!(reg.buckets[2], vec![(7, 5)]); // the sunflower anchor
        assert_eq!(reg.buckets[4], vec![(12, 5)]); // one deduped vine root
        // The solid pass adds BOTH dirt cells to the single count; the
        // registry keeps the non-solid points (C# clears at the start of the
        // non-solid Draw and drains via PostDrawTiles(false) before the
        // solid pass; the port clears once per frame before the non-solid
        // walk).
        collect_special_points(&w, 0, 0, 40, 40, true, true, &mut reg);
        assert_eq!(reg.single_tiles, 3);
        assert_eq!(reg.buckets[2], vec![(7, 5)]);
        // Row-major order: two anchors on one row collect left-to-right.
        let mut w2 = world(40, 40);
        put(&mut w2, 9, 5, 27, 0, 0);
        put(&mut w2, 3, 5, 27, 0, 0);
        put(&mut w2, 6, 4, 27, 0, 0);
        let mut reg2 = SpecialPoints::new();
        collect_special_points(&w2, 0, 0, 40, 40, false, true, &mut reg2);
        assert_eq!(reg2.buckets[2], vec![(6, 4), (3, 5), (9, 5)]);
    }

    /// Witness: `collect_special_points` walks the half-open rect
    /// `[x0..x1) × [y0..y1)` — `TileDrawing.cs:509-511` uses
    /// `i < lastTileY + 4` / `j < lastTileX + 2` and
    /// `tile_pass::draw_loop_bounds` returns exclusive ends (A07-0227).
    /// A cell on the trailing upper edge must not be visited.
    #[test]
    fn a07_0227_collect_special_points_upper_bounds_are_exclusive() {
        let mut w = world(40, 40);
        put(&mut w, 10, 10, 4, 0, 0); // torch — non-solid, counts as single tile
        let mut reg = SpecialPoints::new();
        collect_special_points(&w, 0, 0, 10, 10, false, true, &mut reg);
        assert_eq!(reg.single_tiles, 0, "x1/y1 are exclusive");
        collect_special_points(&w, 0, 0, 11, 11, false, true, &mut reg);
        assert_eq!(reg.single_tiles, 1);
        // The lower corner (0, 0) is inside `[x0..x1) × [y0..y1)`.
        let mut w2 = world(40, 40);
        put(&mut w2, 0, 0, 4, 0, 0);
        let mut reg2 = SpecialPoints::new();
        collect_special_points(&w2, 0, 0, 1, 1, false, true, &mut reg2);
        assert_eq!(reg2.single_tiles, 1);
    }
}
