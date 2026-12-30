//! The row-major tile pass (`Main.DrawTiles`-shaped): wall layer, the per-row
//! black strips, slope/half/sliced block variants and the per-frame draw
//! statistics.
use crate::assets;
use crate::item::ItemDrop;
use crate::net;
use crate::npc::Npc;
use crate::player::{self, Player};
use crate::render::entities::{
    draw_npcs, draw_player, flip_uv, ArmorKinds, NpcAssets, PlayerAssets,
};
use crate::render::foliage::draw_tree_foliage;
use crate::render::liquids::{draw_tile_liquid_behind, draw_waters, LiquidPass};
use glam::Vec2;
use std::time::Instant;
use tr_core::lighting::{LightMap, LightParams, LightStyle};
use tr_core::tile::Tile;
use tr_core::tiledata as td;
use tr_core::{tree, World, TILE_PX};
use tr_render::{Atlas, SpriteRenderer};

#[derive(Default, Clone, Copy, Debug)]
pub(crate) struct TileDrawStats {
    pub(crate) visible: u32,
    pub(crate) walls: u32,
    pub(crate) walls_culled: u32,
    pub(crate) dark_cells: u32,
    pub(crate) dark_rects: u32,
    pub(crate) chunks_skipped: u32,
    pub(crate) lit_tiles: u32,
    pub(crate) quads: u32,
    pub(crate) foliage: u32,
    pub(crate) liquids: u32,
    pub(crate) waterfalls: u32,
    pub(crate) items: u32,
    pub(crate) light_ms: f32,
    pub(crate) draw_ms: f32,
    pub(crate) instances: u32,
    pub(crate) world_reused: bool,
}

pub(crate) struct DrawScratch {
    /// The waterfall `AddLight` sources of the previous frame
    /// (`WaterfallManager.AddLight`): vanilla's light engine consumes the
    /// previous frame's light list when `LightTiles` runs, so the lights are
    /// swapped here after each world pass and consumed by the next compute.
    pub(crate) waterfall_lights: Vec<tr_core::lighting::DynamicLight>,
    /// The `waterfall_lights` + `entity_lights` union the light compute reads
    /// (`LightingEngine.cs:215-225` walks one list; the port concatenates the
    /// two already-swapped source lists here). Rebuilt each world pass.
    pub(crate) all_lights: Vec<tr_core::lighting::DynamicLight>,
    /// J7-1: the `DrawTrees` `Lighting.AddLight` sources (glowing-mushroom
    /// treeStyle 14, `TileDrawing.cs:8122-8133` / `:8167-8178` / `:8215-8226`).
    /// DrawTrees runs after `LightTiles`, so — exactly like the waterfall
    /// list — the previous frame's sources feed the next light compute.
    pub(crate) tree_lights: Vec<tr_core::lighting::DynamicLight>,
    /// The waterfall quads walked this frame (`WaterfallManager.draw`), consumed
    /// by the tile pass below.
    pub(crate) waterfall_quads: Vec<tr_core::waterfall::WaterfallDraw>,
    /// The liquid rects of the last world-pass build (world pixels) — the
    /// WaterDistortion mask input. It is refreshed exactly when the G6-cached
    /// world range is rebuilt, so it always matches the liquid sprites the
    /// cached range still holds.
    pub(crate) water_rects: Vec<[f32; 4]>,
    /// S1-G-13 consumers: the vine roots the `tile2` callback's crawl
    /// collected (`TileDrawing._vineRootsPositions`, `TileDrawing.cs:120`)
    /// — the `PostDrawTiles(solidLayer: false)` screen-batch `DrawVines`
    /// (`:429`) consumes them AFTER the tile2 composite, so the split path
    /// parks them here between the two callbacks. The fused default never
    /// reads it.
    pub(crate) vine_roots: Vec<(i32, i32)>,
    /// a16-mv1-1: the multi-tile-vine cells the fused walk recorded for the
    /// deferred `DrawMultiTileVines` replay (`TileDrawing.cs:426`, the FIRST
    /// pass of `PostDrawTiles(solidLayer: false)`, before `DrawTrees`). The
    /// split `NonSolid` callback parks them here for the `ScreenExtras`
    /// block — the direct-screen `PostDrawTiles` half — exactly like
    /// [`Self::vine_roots`]; the fused default drains them at its own seam.
    pub(crate) multi_tile_vines: Vec<VineCellDeferred>,
    /// c20994-c20996: the MultiTileGrass / sunflower cells the walk recorded
    /// for the deferred `DrawMultiTileGrass` replay (`TileDrawing.cs:427`, the
    /// second pass of `PostDrawTiles(false)`), parked like
    /// [`Self::multi_tile_vines`] for the split `ScreenExtras` half.
    pub(crate) multi_tile_grass: Vec<MultiGrassCellDeferred>,
    /// c20994-c20996: the `DrawGrass` SwaysInWind cells recorded for the
    /// deferred `DrawGrass` replay (`TileDrawing.cs:431`, after
    /// `DrawMultiTileGrass` and before `DrawTrees`).
    pub(crate) windy_grass: Vec<WindyGrassCellDeferred>,
    /// W4-g83 / c20948-c20953: the reverse-vine (549) roots the split
    /// `NonSolid` callback crawled — parked here like [`Self::vine_roots`]
    /// and drained by the `ScreenExtras` half's `DrawReverseVines`
    /// (`TileDrawing.cs:435`), the tail of the same `PostDrawTiles(false)`
    /// batch the fused seam draws.
    pub(crate) reverse_vine_roots: Vec<(i32, i32)>,
    /// C0473: reusable per-call tile-walk work collections (`Clear` +
    /// reuse, like the C# `_vineRootsPositions` / `_chestPositions` /
    /// `_specialTileX/Y` fields). Separate from the split-path parking
    /// fields above so the `ScreenExtras` callback can still consume what
    /// `NonSolid` parked.
    pub(crate) walk_vine_roots: Vec<(i32, i32)>,
    pub(crate) walk_vine_roots_seen: std::collections::HashSet<(i32, i32)>,
    pub(crate) walk_reverse_vine_roots: Vec<(i32, i32)>,
    pub(crate) walk_reverse_vine_roots_seen: std::collections::HashSet<(i32, i32)>,
    pub(crate) walk_deferred_vines: Vec<VineCellDeferred>,
    pub(crate) walk_deferred_grass: Vec<MultiGrassCellDeferred>,
    pub(crate) walk_deferred_windy: Vec<WindyGrassCellDeferred>,
    pub(crate) walk_deferred_any_directional: Vec<AnyDirectionalGrassCellDeferred>,
    pub(crate) walk_chest_positions: std::collections::HashMap<(i32, i32), Option<i32>>,
    pub(crate) walk_legacy_specials: Vec<(i32, i32)>,
    /// C0477: the `AnyDirectionalGrass` (184) cells the split `NonSolid`
    /// callback recorded for the `ScreenExtras` `PostDrawTiles(false)`
    /// replay (after `DrawGrass`, before `DrawTrees`).
    pub(crate) any_directional_grass: Vec<AnyDirectionalGrassCellDeferred>,
    /// W4-d127 — `Main.wofDrawFrameIndex` (`Main.cs:844`): the WoF body's
    /// 18-tick mouth clock (`DrawWOFBody`, `:39464-39467`). Advances once
    /// per frame unless paused; feeds `WorldFrameKey.wof_key` so the
    /// cached world range rebuilds while a wall lives.
    pub(crate) wof_draw_frame_index: i32,
    /// `Main.DoUpdate_AnimateWalls` (`Main.cs:17424`, body `:19611-19823`):
    /// the count of fixed 60 Hz updates the wall animator has ticked (C#
    /// `wallFrame`/`wallFrameCounter` are pure functions of that count).
    /// Advanced once per `App::animate_tiles_phase` call — the post-
    /// focus-pause/capture `DoUpdate` slot right before `AnimateTiles`
    /// (`:17424`/`:17425`); the wall pass reads it instead of deriving ticks
    /// from `anim_time` (c20962/c20963).
    pub(crate) wall_anim_ticks: i32,
    /// `Main.gfxQuality` for the sliced-block tier thresholds
    /// (`TileDrawing.cs:484-491`) and the wall blend thresholds
    /// (`WallDrawing.cs:62-73`). `Main.gfxQuality` defaults to `1f`
    /// (`Main.cs:1036`); the fused path overwrites this from the live adaptive
    /// value per frame and the split-layer/capture callers pass it live; only
    /// the `draw_wall_layer` wrapper keeps the C# default (`1.0`, c2235).
    pub(crate) gfx_quality: f32,
    /// `Main.sunCircle` (`Main.cs:560`): the sun orb's persistent rotation
    /// clock, advanced `+= 0.01f` per drawn frame and wrapped
    /// `if ((double)sunCircle > 6.285) sunCircle -= 6.285f;`
    /// (`Main.cs:63538-63542`, c2247). Independent of `timeForVisualEffects`,
    /// which resets at 216000 (`Main.cs:17437-17440`).
    pub(crate) sun_circle: f32,
    /// `Main.shimmerShine` (`Main.cs:2475`): the static vector the Color
    /// `Main.shine` blends with, initialised `(1, 0.5, 1)` and set to
    /// `(1.2, 1, 1.6)` by the Vector3 `Main.shine(ref Vector3)` whenever
    /// `shimmerAlpha > 0` (`:22153-22158`, c20976).
    pub(crate) shimmer_shine: [f32; 3],
}

impl Default for DrawScratch {
    fn default() -> Self {
        Self {
            waterfall_lights: Vec::new(),
            all_lights: Vec::new(),
            tree_lights: Vec::new(),
            waterfall_quads: Vec::new(),
            water_rects: Vec::new(),
            vine_roots: Vec::new(),
            multi_tile_vines: Vec::new(),
            multi_tile_grass: Vec::new(),
            windy_grass: Vec::new(),
            reverse_vine_roots: Vec::new(),
            walk_vine_roots: Vec::new(),
            walk_vine_roots_seen: std::collections::HashSet::new(),
            walk_reverse_vine_roots: Vec::new(),
            walk_reverse_vine_roots_seen: std::collections::HashSet::new(),
            walk_deferred_vines: Vec::new(),
            walk_deferred_grass: Vec::new(),
            walk_deferred_windy: Vec::new(),
            walk_deferred_any_directional: Vec::new(),
            walk_chest_positions: std::collections::HashMap::new(),
            walk_legacy_specials: Vec::new(),
            any_directional_grass: Vec::new(),
            wof_draw_frame_index: 0,
            wall_anim_ticks: 0,
            // `public static float gfxQuality = 1f;` (`Main.cs:1036`): the
            // default is the highest quality tier, not the 0.0 lowest tier a
            // derived `Default` produced for the split-layer/capture callers.
            gfx_quality: 1.0,
            // `public static float sunCircle;` (`Main.cs:560`): zero-seeded.
            sun_circle: 0.0,
            // `private static Vector3 shimmerShine = new Vector3(1f, 0.5f, 1f);`
            // (`Main.cs:2475`).
            shimmer_shine: [1.0, 0.5, 1.0],
        }
    }
}

/// `WallID.EchoWall` (`WallID.cs:741`). `WallDrawing.DrawWalls` skips it
/// unless `Main.ShouldShowInvisibleBlocksAndWalls()` grants sight
/// (`WallDrawing.cs:91`'s `_shouldShowInvisibleWalls`, W4-g78 wired) —
/// hidden, it contributes neither a sprite nor a black quad.
pub(crate) const WALL_ECHO: u16 = 318;

/// Bits of `World.extras` (`crates/tr-core/src/world.rs:3106-3170`) that mirror
/// the C# `Tile` header bits (`Tile.cs:528-548`, `:718-721`): low 5 bits wall
/// paint, `0x20` invisibleBlock, `0x40` invisibleWall, `0x80` fullbrightWall.
/// C0096: the draw passes read the byte once per cell instead of one
/// `World.extras` HashMap probe per gate.
const EXTRAS_WALL_PAINT_MASK: u8 = 0x1f;
const EXTRAS_INVISIBLE_BLOCK: u8 = 0x20;
const EXTRAS_INVISIBLE_WALL: u8 = 0x40;
const EXTRAS_FULLBRIGHT_WALL: u8 = 0x80;

/// `WallDrawing.DrawWalls` draw test (`WallDrawing.cs:91`), verbatim:
/// `wall <= 0 || (wall == 318 && !sight) || (tile.invisibleWall() && !sight)`.
/// The `FullTile` cull is the caller's separate gate (`tile_hides_wall`).
/// W4-g78: `show_invisible` is `Main.ShouldShowInvisibleBlocksAndWalls()`
/// (`Main.cs:58023-58030`) — the Echo Monolith / Spectre Goggles grants;
/// before this wave it was hardwired false.
#[inline]
pub(crate) fn wall_visible(wall: u16, invisible_wall: bool, show_invisible: bool) -> bool {
    wall != 0
        && (wall != WALL_ECHO || show_invisible)
        && (!invisible_wall || show_invisible)
}

/// `WallID.Sets.Transparent` (`WallID.cs:44`:
/// `CreateBoolSet(0, 88, 89, 90, 91, 92, 241, 93)`): these walls never block
/// the backdrop, so the C# wall-black run (`Main.cs:58007` `flag4`, the
/// `DrawOwnBlacks`/`WallDrawing` gate pair) never paints them black.
#[inline]
pub(crate) fn wall_transparent(wall: u16) -> bool {
    matches!(wall, 0 | 88 | 89 | 90 | 91 | 92 | 93 | 241)
}

/// Vanilla stores light as `Lighting.GetColor` bytes: `(int)(raw * GlobalBrightness
/// * 255)` (`Lighting.cs:230`, `GlobalBrightness` 1.2 — 1.0 while blind,
/// `:111-114`). A cell is zero only when all three of those bytes are 0 —
/// `WallDrawing.cs:106` tests `tileLight.R == 0 && G == 0 && B == 0` — and the
/// tile `!flag` gate is `tileLight.R >= 1 || G >= 1 || B >= 1`
/// (`TileDrawing.cs:984`). Such a cell is guaranteed to rasterise to black
/// whatever the texture colour, so it can be replaced by one opaque black quad
/// without changing a single pixel.
#[inline]
fn light_is_zero(l: [f32; 3], brightness: f32) -> bool {
    let b = tr_render::quality_light::tile_light_bytes(l, brightness);
    b[0] == 0 && b[1] == 0 && b[2] == 0
}

/// The pre-`GetFinalLight` `tileLight` bytes (`drawData.tileLight`) as the
/// raw-space float `style.shade` consumes (which applies `GlobalBrightness`
/// once). Used by the arms whose C# path passes the override-only `tileLight`
/// straight to the draw without `GetFinalLight` (c2241/c2243).
#[inline]
fn tile_light_floats(bytes: [u8; 4]) -> [f32; 3] {
    [
        bytes[0] as f32 / 255.0,
        bytes[1] as f32 / 255.0,
        bytes[2] as f32 / 255.0,
    ]
}

/// `cell_light`'s brightness-applied `tileLight` bytes as the raw-space float
/// `style.shade` multiplies by `brightness` once (the C# draws those bytes
/// verbatim, so divide `brightness` back out in float space: no integer
/// `/br` round-trip, c20971-c20975).
#[inline]
fn tile_light_floats_bright(bytes: [u8; 4], brightness: f32) -> [f32; 3] {
    let br = if brightness > 0.0 { brightness } else { 1.0 };
    [
        bytes[0] as f32 / (255.0 * br),
        bytes[1] as f32 / (255.0 * br),
        bytes[2] as f32 / (255.0 * br),
    ]
}

/// `TileDrawing.ShouldSwayInWind` (`TileDrawing.cs:7855-7870`), the gate
/// `Draw` uses at `:722` to register a `WindyGrass` special point:
/// `if (!Main.SettingsEnabled_TilesSwayInWind) return false;` FIRST
/// (`:7857-7860`), then the `TileID.Sets.SwaysInWindBasic` table (`:7861`),
/// then the five type-227 frame exceptions (`:7865-7868`). A disabled setting
/// makes the cell fall through to `DrawSingleTile`, consuming no
/// `DrawGrass` `_rand.Next(4)` (`:8527`) (c2242).
#[inline]
pub(crate) fn should_sway_in_wind(sway_enabled: bool, kind: u16, frame_x: i16) -> bool {
    sway_enabled
        && tr_core::wind::SWAYS_IN_WIND_BASIC.has(kind)
        && !(kind == 227 && matches!(frame_x, 204 | 238 | 408 | 442 | 476))
}

/// `Main.DoDraw`'s sun-orb clock (`Main.cs:63538-63542`), verbatim:
/// `sunCircle += 0.01f; if ((double)sunCircle > 6.285) sunCircle -= 6.285f;`.
/// The comparison widens the f32 to double before the `6.285` check, exactly
/// like the C# (c2247).
#[inline]
pub(crate) fn advance_sun_circle(sun_circle: &mut f32) {
    *sun_circle += 0.01;
    if (*sun_circle) as f64 > 6.285 {
        *sun_circle -= 6.285;
    }
}

/// `DrawBlackHelper.EndStrip` (`DrawBlackHelper.cs:30-38`): emit one row's
/// dark run inline, before the next cell's sprite — never after the row.
fn emit_dark_run(
    r: &mut SpriteRenderer,
    white: [f32; 4],
    start: i32,
    end: i32,
    y: i32,
    stats: &mut TileDrawStats,
    // `DrawBlackHelper.EndStrip`'s gate:
    // `if (startX != endX && Main.shimmerAlpha != 1f)` (`DrawBlackHelper.cs:32`);
    // `Main.DrawBlack` also bails on the same value (`Main.cs:59569`). One
    // shimmer-alpha-1 frame paints no black coverage.
    suppress: bool,
    // `DrawBlackHelper`'s owner-picked layer (`DrawBlackHelper.cs:35`
    // `Main.tileBatch.SetLayer(layer, 0)`): `Layer_Tiles` from `TileDrawing`
    // (`TileDrawing.cs:502`), `0u` from `WallDrawing` (`WallDrawing.cs:78`,
    // A07-0123 — wall black sorts under every wall layer).
    layer: u32,
) {
    if suppress || start < 0 || end < start {
        return;
    }
    // `DrawBlackHelper.EndStrip` (`DrawBlackHelper.cs:35`):
    // `Main.tileBatch.SetLayer(layer, 0)` (A07-0123: the layer is the pass's,
    // not hardwired to `Layer_Tiles`).
    r.set_tile_layer(layer, 0);
    r.push_sprite(
        [start as f32 * TILE_PX, y as f32 * TILE_PX],
        [(end - start + 1) as f32 * TILE_PX, TILE_PX],
        white,
        [0.0, 0.0, 0.0, 1.0],
    );
    stats.dark_rects += 1;
}

/// C0098/C0099 — the split `Solid`/`NonSolid` tile passes paint the same
/// `!flag` tile black as the fused `All` walk (`TileDrawing.cs:997-1000` runs
/// inside `DrawSingleTile` for every pass that owns the cell); only the
/// wall-target callback paints no tile black (c21004).
#[inline]
fn tile_black_joins_run(filter: TileFilter) -> bool {
    matches!(
        filter,
        TileFilter::All | TileFilter::Solid | TileFilter::NonSolid
    )
}

/// C0478 — `Main.tileGlowMask[type]` (`Main.cs:10310-10354`) as an O(1)
/// dense table, built once from `TILE_GLOW_RECORDS`. The linear 37-entry
/// scan in `tile_glow_mask` was paid for every active tile (twice: the
/// `tile_draw_gate` input and the glow-mask block).
fn tile_glow_mask_o1(kind: u16) -> i16 {
    use std::sync::OnceLock;
    static TABLE: OnceLock<Box<[i16; 65536]>> = OnceLock::new();
    let table = TABLE.get_or_init(|| {
        let mut table = Box::new([-1i16; 65536]);
        for &(k, mask) in tr_core::glowmask::TILE_GLOW_RECORDS {
            table[k as usize] = mask;
        }
        table
    });
    table[kind as usize]
}

/// C0471 — `CageTop_{style}` sheet names without a per-tile `format!`.
const CAGE_TOP_NAMES: [&str; 5] = [
    "CageTop_0",
    "CageTop_1",
    "CageTop_2",
    "CageTop_3",
    "CageTop_4",
];

/// C0471 — `Glow_{mask}` as a `&'static str` from the static numeric table
/// when known, else formatted into the caller's 16-byte stack buffer
/// (`u16` is at most 5 digits + `Glow_` = 10 bytes) — never a heap `String`.
fn glow_sheet_key<'a>(mask: u16, buf: &'a mut [u8; 16]) -> &'a str {
    if let Some(name) = crate::render::tile_glow::glow_sheet_name(mask) {
        return name;
    }
    buf[..5].copy_from_slice(b"Glow_");
    let mut digits = [0u8; 5];
    let mut n = mask;
    let mut len = 0usize;
    loop {
        digits[len] = b'0' + (n % 10) as u8;
        len += 1;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    for i in 0..len {
        buf[5 + i] = digits[len - 1 - i];
    }
    std::str::from_utf8(&buf[..5 + len]).unwrap_or("")
}

/// C0472 — the per-frame liquid cache key (`LiquidRenderer.PrepareDraw`,
/// `Main.cs:59100-59105`): world identity + draw area + the frame's
/// `timeForVisualEffects` tick.
#[derive(Clone, Copy, PartialEq, Eq)]
struct LiquidPrepareKey {
    world: usize,
    width: i32,
    height: i32,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    tick: u64,
}

fn liquid_prepare_key(
    world: &World,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    tick: f64,
) -> LiquidPrepareKey {
    LiquidPrepareKey {
        world: world as *const World as usize,
        width: world.width,
        height: world.height,
        x0,
        y0,
        x1,
        y1,
        tick: tick.to_bits(),
    }
}

/// C0472 — `draw_tiles` (the fused `All` walk) parks its single liquid build
/// here; `draw_foreground_water` takes it instead of rebuilding, still
/// running the bubble drain on the cached bubble-cell list.
struct PreparedLiquid {
    key: LiquidPrepareKey,
    draws: Vec<tr_core::liquid_draw::LiquidDraw>,
    bubbles: Vec<(i32, i32)>,
}

std::thread_local! {
    static PREPARED_LIQUID: std::cell::RefCell<Option<PreparedLiquid>> =
        const { std::cell::RefCell::new(None) };
}

fn store_prepared_liquid(
    key: LiquidPrepareKey,
    draws: Vec<tr_core::liquid_draw::LiquidDraw>,
    bubbles: Vec<(i32, i32)>,
) {
    PREPARED_LIQUID.with(|slot| {
        *slot.borrow_mut() = Some(PreparedLiquid {
            key,
            draws,
            bubbles,
        });
    });
}

fn take_prepared_liquid(
    key: LiquidPrepareKey,
) -> Option<(Vec<tr_core::liquid_draw::LiquidDraw>, Vec<(i32, i32)>)> {
    PREPARED_LIQUID.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.as_ref().is_some_and(|c| c.key == key) {
            slot.take().map(|c| (c.draws, c.bubbles))
        } else {
            *slot = None;
            None
        }
    })
}

/// The height-raised one-row plant family of `GetTileDrawData` (NOT the 23-id
/// `TileID.Sets.SwaysInWindBasic`, `TileID.cs:273`): the `tileHeight = 20`
/// cases 3/24/61/71/110/201/637/703 (`TileDrawing.cs:4935-4943`), 82-84
/// (h 20, `tileTop -2`, `:5063-5067`) and 73/74/113 (h 32, `tileTop -12`,
/// `:5112-5116`) on the single-row plant sheet. Every one of these is
/// **frame-important** in C# (`Main.cs:7380/7633/7660/7675-7687/7710-7711`),
/// so its stored `frameY` is always 0 on the one-row sheet — the same family
/// `DrawGrass` draws (`TileDrawing.cs:8507-8563`).
#[inline]
fn is_draw_grass_plant(kind: u16) -> bool {
    matches!(
        kind,
        3 | 24 | 61 | 71 | 73 | 74 | 82 | 83 | 84 | 110 | 113 | 201 | 637 | 703
    )
}

/// BUG-27 recovery: a save written while the plant kinds were missing their
/// `Main.tileFrameImportant` boot bits (`worldgen::pipeline::boot_statics`)
/// carries block-autotile frames in a plant cell — `frameY` 54/72/90 reads
/// past the one-row sheet into the atlas (the black/white glitched sprites),
/// and a wide `frameX` can overrun the narrow sheets (113/637). C# never
/// produces such a frame; snap it back onto the sheet: row 0 (the only row)
/// and the last whole 18 px column. A valid C# frame passes through
/// unchanged, so normal scenes keep their exact source rects.
#[inline]
fn fit_plant_frame(
    fx: i16,
    fy: i16,
    w: u32,
    h: u32,
    sheet_w: u32,
    sheet_h: u32,
) -> (i16, i16) {
    let fy = if fy < 0 || (fy as u32).saturating_add(h) > sheet_h {
        0
    } else {
        fy
    };
    let fx = if fx < 0 || (fx as u32).saturating_add(w) > sheet_w {
        if sheet_w >= w {
            (((sheet_w - w) / 18) * 18) as i16
        } else {
            0
        }
    } else {
        fx
    };
    (fx, fy)
}

/// The drawn frame of one world cell — `TileDrawing`'s source-rect resolution
/// (`TileDrawing.cs:1016`): `GetTileDrawData`'s sizes/strides feed the sheet
/// lookup, tree trunks ride the 20x20 trunk grid, and plain 16x16 cells hit the
/// 18 px frame table. A cell whose frames were never written
/// (`frameX/frameY = -1` — the state `WorldGen.PlaceTile` leaves between the
/// tile write and `SquareTileFrame`; the old seed bug wrote it permanently,
/// `PlaceAlch` fixes it) draws nothing instead of sampling sheet-corner
/// garbage: vanilla never draws one, because framing runs before the draw.
pub(crate) fn resolve_tile_frame(
    lookups: &mut assets::Lookups,
    atlas: Option<&Atlas>,
    is_tree: bool,
    trunk_offset: i16,
    kind: u16,
    frame_x: i16,
    frame_y: i16,
    dd: &tr_core::drawdata::TileDrawData,
) -> Option<assets::FrameTex> {
    // a07-0009 / `Minecart.cs:1503-1549`: tile 314 (MinecartTrack) stores FRAME
    // IDS (`frameX` = front track, `frameY` = back track or -1 for a
    // single-layer rail; `Minecart.PlaceTrack`), not pixel offsets.
    // `DrawTile_MinecartTrack` (`TileDrawing.cs:3818-3854`) samples them via
    // `Minecart.GetSourceRect`; frame_y == -1 is a valid rail with no back
    // layer, so it must not be dropped as unframed. Return a placeholder sheet
    // frame (the 314 arm ignores `tf`) so the cell reaches the visibility
    // gates and the track arm, and keep the missing-sheet repack request.
    if kind == 314 {
        if lookups
            .tiles
            .get(kind as usize)
            .and_then(|t| t.as_ref())
            .is_none()
        {
            lookups.missing_tiles.insert(kind);
            return None;
        }
        return atlas.and_then(|a| lookups.rect_uv(a, kind, 0, 0, 16, 16));
    }
    if frame_x < 0 || frame_y < 0 {
        return None;
    }
    // l8-assets L8-3: the type was placed after the atlas build, so its
    // `Tiles_<kind>` sheet is not packed. Record it and let the next frame's
    // safe-point repack add it (`TileDrawing.cs:531-533`).
    if lookups
        .tiles
        .get(kind as usize)
        .and_then(|t| t.as_ref())
        .is_none()
    {
        lookups.missing_tiles.insert(kind);
        return None;
    }
    if is_tree {
        // Tree trunks are 20x20 sprites on a 22 px grid.
        return atlas.and_then(|a| {
            lookups.rect_uv(
                a,
                kind,
                frame_x + trunk_offset,
                frame_y,
                tree::TRUNK_SIZE as u32,
                tree::TRUNK_SIZE as u32,
            )
        });
    }
    // Cases that rewrite C#'s `ref tileFrameX/Y` hand the final frame to us;
    // the source rectangle is built from it (`TileDrawing.cs:1016`).
    let fx = dd.frame_x_override.unwrap_or(frame_x);
    let fy = dd.frame_y_override.unwrap_or(frame_y);
    let mut src_fx = fx + dd.add_fr_x;
    let mut src_fy = fy + dd.add_fr_y;
    // BUG-27: keep the one-row plant family inside its sheet (see
    // `fit_plant_frame`; the stored frame can be a block-autotile one when a
    // save predates the frame-important boot bits).
    if is_draw_grass_plant(kind) {
        // C0957 — the sheet dimensions come from the pre-resolved `tile_rects`
        // cache built once at `Lookups::build` (C0226), not a per-cell
        // `Atlas::sheet(&tt.sheet)` String hash.
        let sheet = lookups
            .tile_rects
            .get(kind as usize)
            .and_then(|r| r.as_ref())
            .map(|r| (r.width, r.height));
        if let Some((sheet_w, sheet_h)) = sheet {
            let (nfx, nfy) = fit_plant_frame(
                src_fx,
                src_fy,
                dd.width as u32,
                dd.height as u32,
                sheet_w,
                sheet_h,
            );
            src_fx = nfx;
            src_fy = nfy;
        }
    }
    let frame = atlas.and_then(|a| {
        if dd.width != 16 || dd.height != 16 || dd.add_fr_x != 0 || dd.add_fr_y != 0 {
            lookups.rect_uv(
                a,
                kind,
                src_fx,
                src_fy,
                dd.width as u32,
                dd.height as u32,
            )
        } else {
            lookups.frame_tex(a, kind, src_fx, src_fy)
        }
    });
    frame.or_else(|| lookups.plain_tex(kind))
}

/// The shroom-cap frame column (`TileDrawing.cs:1003-1015`): only a
/// type-72 trunk-top cell at `tileFrameX >= 36` carries a cap;
/// `num4 = 0`, lifted to 1 at `tileFrameY == 18` and 2 at `== 36`
/// (exact equality — every other row keeps 0). The source rect is
/// `(num4 * 62, 0, 60, 42)` on `TextureAssets.ShroomCap`
/// (`Images/Shroom_Tops`, `AssetInitializer.cs:532`).
pub(crate) fn shroom_cap_frame(frame_x: i16, frame_y: i16) -> Option<i32> {
    if frame_x < 36 {
        return None;
    }
    Some(if frame_y == 18 {
        1
    } else if frame_y == 36 {
        2
    } else {
        0
    })
}

/// `TileDrawing.cs:1003-1015`: the glowing-mushroom cap quad, drawn BEFORE the
/// `if (!flag) return` (`:1023`) — so it also runs for a fully-dark cell, and
/// even when `IsVisible` is false (the C# `flag2` only affects `flag`). The
/// tint is the raw `Lighting.GetColor(x, y)` and the cell's flip.
fn push_shroom_cap(
    r: &mut SpriteRenderer,
    dd: &tr_core::drawdata::TileDrawData,
    tile: &Tile,
    raw_l: [f32; 3],
    style: &LightStyle,
    anim_time: f32,
    tx: i32,
    ty: i32,
) -> u32 {
    if tile.kind != 72 {
        return 0;
    }
    let Some(col) = shroom_cap_frame(tile.frame_x, tile.frame_y) else {
        return 0;
    };
    let Some(uv) = r.uv("Shroom_Tops", col as f32 * 62.0, 0.0, 60.0, 42.0) else {
        return 0;
    };
    let c = style.shade(raw_l, tx, ty, anim_time);
    r.push_sprite(
        [tx as f32 * TILE_PX - 22.0, ty as f32 * TILE_PX - 26.0],
        [60.0, 42.0],
        flip_uv(uv, dd.flip),
        [c[0], c[1], c[2], 1.0],
    );
    1
}

/// `Minecart.GetSourceRect` (`Minecart.cs:1536-1549`): the 16x16 source cell
/// of a track frame id in `Tiles_314`. Frame ids 0..39 index
/// `_texturePosition` (18 px grid); booster frames (0..36, `_trackType == 2`)
/// add `18 * animationFrame` (`Main.tileFrame[314]`). `None` is the C#
/// `Rectangle(0, 0, 0, 0)` for an out-of-range id (nothing drawn).
fn minecart_source_rect(frame_id: i16, animation_frame: i32) -> Option<(i16, i16)> {
    if !(0..40).contains(&frame_id) {
        return None;
    }
    let idx = frame_id as usize;
    let (x, y) = crate::minecart::TEXTURE_POSITION[idx];
    let mut y = y as i32;
    if idx < 36 && tr_core::minecart::TRACK_TYPE[idx] == 2 {
        y += 18 * animation_frame;
    }
    Some((x as i16, y as i16))
}

/// `Minecart.DrawLeftDecoration` (`Minecart.cs:1459-1466`): the track frame
/// carries the left-side (`_leftSideConnection == 2`) ramp decoration.
fn minecart_draw_left_decoration(frame_id: i16) -> bool {
    (0..36).contains(&frame_id)
        && tr_core::minecart::LEFT_SIDE_CONNECTION[frame_id as usize] == 2
}

/// `Minecart.DrawRightDecoration` (`Minecart.cs:1468-1475`): the right-side
/// (`_rightSideConnection == 2`) ramp decoration.
fn minecart_draw_right_decoration(frame_id: i16) -> bool {
    (0..36).contains(&frame_id)
        && tr_core::minecart::RIGHT_SIDE_CONNECTION[frame_id as usize] == 2
}

/// `Minecart.DrawBumper` (`Minecart.cs:1477-1488`): a regular bumper frame
/// (`_tileHeight[frame][0] == -1`, else the right edge `[7] == -1`).
fn minecart_draw_bumper(frame_id: i16) -> bool {
    if !(0..36).contains(&frame_id) {
        return false;
    }
    let h = crate::minecart::TRACK_FRAMES[frame_id as usize].tile_height;
    if h[0] != -1 {
        h[7] == -1
    } else {
        true
    }
}

/// `Minecart.DrawBouncyBumper` (`Minecart.cs:1490-1501`): a bouncy bumper
/// frame (`_tileHeight[frame][0] == -2`, else the right edge `[7] == -2`).
fn minecart_draw_bouncy_bumper(frame_id: i16) -> bool {
    if !(0..36).contains(&frame_id) {
        return false;
    }
    let h = crate::minecart::TRACK_FRAMES[frame_id as usize].tile_height;
    if h[0] != -2 {
        h[7] == -2
    } else {
        true
    }
}

/// `Minecart.TrackColors` (`Minecart.cs:1338-1457`): the front and back
/// painted sheets of a track cell. Both start at the cell's own paint; a
/// single-layer track (`frameY == -1`) keeps them equal. Otherwise the four
/// side neighbours named by the front/back frames' connection tables
/// (`_leftSideConnection`/`_rightSideConnection` at `frameX` and `frameY`)
/// tint the piece that visually continues into each neighbour. Non-314
/// tiles yield `(0, 0)`.
fn minecart_track_colors(world: &World, tx: i32, ty: i32, tile: &Tile) -> (u8, u8) {
    if tile.kind != 314 {
        return (0, 0);
    }
    let mut front_color = tile.paint();
    let mut back_color = front_color;
    if tile.frame_y == -1 {
        return (front_color, back_color);
    }
    if tile.frame_x < 0 || tile.frame_y < 0 {
        return (front_color, back_color);
    }
    let Some(&num) = tr_core::minecart::LEFT_SIDE_CONNECTION.get(tile.frame_x as usize) else {
        return (front_color, back_color);
    };
    let Some(&num2) = tr_core::minecart::RIGHT_SIDE_CONNECTION.get(tile.frame_x as usize) else {
        return (front_color, back_color);
    };
    let Some(&num3) = tr_core::minecart::LEFT_SIDE_CONNECTION.get(tile.frame_y as usize) else {
        return (front_color, back_color);
    };
    let Some(&num4) = tr_core::minecart::RIGHT_SIDE_CONNECTION.get(tile.frame_y as usize) else {
        return (front_color, back_color);
    };
    let mut num5 = 0u8;
    let mut num6 = 0u8;
    let mut num7 = 0u8;
    let mut num8 = 0u8;
    let conns = [num, num2, num3, num4];
    for (k, &conn) in conns.iter().enumerate() {
        let num9 = match conn {
            0 => -1,
            1 => 0,
            2 => 1,
            _ => 0,
        };
        let nx = if k % 2 != 0 { tx + 1 } else { tx - 1 };
        let num10 = match world.tile(nx, ty + num9) {
            Some(t) if t.active() && t.kind == 314 => t.paint(),
            _ => 0,
        };
        match k {
            1 => num6 = num10,
            2 => num7 = num10,
            3 => num8 = num10,
            _ => num5 = num10,
        }
    }
    if num == num3 {
        if num6 != 0 {
            front_color = num6;
        } else if num5 != 0 {
            front_color = num5;
        }
        if num8 != 0 {
            back_color = num8;
        } else if num7 != 0 {
            back_color = num7;
        }
        return (front_color, back_color);
    }
    if num2 == num4 {
        if num5 != 0 {
            front_color = num5;
        } else if num6 != 0 {
            front_color = num6;
        }
        if num7 != 0 {
            back_color = num7;
        } else if num8 != 0 {
            back_color = num8;
        }
        return (front_color, back_color);
    }
    if num6 == 0 {
        if num5 != 0 {
            front_color = num5;
        }
    } else if num5 != 0 {
        front_color = if num2 <= num { num6 } else { num5 };
    }
    if num8 == 0 {
        if num7 != 0 {
            back_color = num7;
        }
    } else if num7 != 0 {
        back_color = if num4 <= num3 { num8 } else { num7 };
    }
    (front_color, back_color)
}

/// `TileDrawing.DrawTile_MinecartTrack` (`TileDrawing.cs:3818-3854`): the
/// track cell's back layer (`frameY != -1`), front layer, left/right
/// decorations one cell down (frame ids 36/37) and the regular/bouncy bumper
/// one cell up (39/38), each painted with its `TrackColors` sheet and tinted
/// with `light` (= `GetFinalLight`, `:3820`). The back rope (`:3824`) already
/// drew before this arm. Returns the quad count.
#[allow(clippy::too_many_arguments)]
fn push_minecart_track(
    r: &mut SpriteRenderer,
    world: &World,
    lookups: &assets::Lookups,
    atlas: Option<&Atlas>,
    tile: &Tile,
    light: [f32; 3],
    style: &LightStyle,
    tx: i32,
    ty: i32,
    anim_time: f32,
    anim_frame: i32,
) -> u32 {
    let (front_color, back_color) = minecart_track_colors(world, tx, ty, tile);
    let c = style.shade(light, tx, ty, anim_time);
    let color = [c[0], c[1], c[2], 1.0];
    let cell = [tx as f32 * TILE_PX, ty as f32 * TILE_PX];
    let push =
        |r: &mut SpriteRenderer, dx: i32, dy: i32, frame_id: i16, anim: i32, paint: u8| -> u32 {
            let Some((sx, sy)) = minecart_source_rect(frame_id, anim) else {
                return 0;
            };
            let Some(a) = atlas else {
                return 0;
            };
            let Some(tex) = lookups.rect_uv(a, 314, sx, sy, 16, 16) else {
                return 0;
            };
            r.push_sprite_paint(
                [
                    cell[0] + dx as f32 * TILE_PX,
                    cell[1] + dy as f32 * TILE_PX,
                ],
                [16.0, 16.0],
                tex.uv,
                color,
                0.0,
                paint,
            );
            1
        };
    let fx = tile.frame_x;
    let fy = tile.frame_y;
    let mut quads = 0u32;
    if fy != -1 {
        quads += push(r, 0, 0, fy, anim_frame, back_color);
    }
    quads += push(r, 0, 0, fx, anim_frame, front_color);
    if minecart_draw_left_decoration(fy) {
        quads += push(r, 0, 1, 36, 0, back_color);
    }
    if minecart_draw_left_decoration(fx) {
        quads += push(r, 0, 1, 36, 0, front_color);
    }
    if minecart_draw_right_decoration(fy) {
        quads += push(r, 0, 1, 37, 0, back_color);
    }
    if minecart_draw_right_decoration(fx) {
        quads += push(r, 0, 1, 37, 0, front_color);
    }
    if minecart_draw_bumper(fx) {
        quads += push(r, 0, -1, 39, 0, front_color);
    } else if minecart_draw_bouncy_bumper(fx) {
        quads += push(r, 0, -1, 38, 0, front_color);
    }
    quads
}

/// One cell of the sunflower's special-pass sway
/// (`TileDrawing.DrawMultiTileGrassInWind`, `TileDrawing.cs:9107-9223`).
#[derive(Clone, Copy, Debug, PartialEq)]
struct SunflowerSway {
    /// `vector3.Y` — the draw position's vertical offset
    /// `|windCycle| * 2 * num3` (`TileDrawing.cs:9189`); the horizontal offset
    /// comes from the rotation about the flower's bottom-center anchor.
    dy: f32,
    /// `windCycle * num * num3` with the type-27 factor `num = 0.07`
    /// (`TileDrawing.cs:9111`, `:9215`).
    rot: f32,
    /// `origin = vector - vector2` (`TileDrawing.cs:9190`) — the rotation pivot
    /// relative to the cell sprite's top-left, i.e. the flower's bottom-center
    /// anchor at `(topLeftX*16 + sizeX*8, topLeftY*16 + 16*sizeY)` with the
    /// special pass's `sizeX = 2, sizeY = 5` (`TileDrawing.cs:8943-8946`).
    pivot: [f32; 2],
}

/// The sway state of the sunflower cell at `(tx, ty)` whose flower's top-left
/// is reconstructed from the frame grid: `frameX = 36*style + 18*col`,
/// `frameY = 18*row` (`StyleHorizontal`, `RandomStyleRange = 3`,
/// `TileObjectData.cs:4851-4864`).
fn sunflower_sway(
    wind: &tr_core::wind::Wind,
    world: &World,
    tx: i32,
    ty: i32,
    frame_x: i16,
    frame_y: i16,
    sunflower_wind_counter: f64,
) -> SunflowerSway {
    let col = (frame_x.rem_euclid(36) / 18) as i32;
    let row = (frame_y / 18) as i32;
    let top_left_x = tx - col;
    let top_left_y = ty - row;
    // `GetWindCycle(topLeftX, topLeftY, _sunflowerWindCounter)` (`:9109`); the
    // surface-band and |wind| 0.08..0.18 gates live inside `Wind::cycle`.
    let cycle = wind.cycle(top_left_x, top_left_y, sunflower_wind_counter);
    // `flag = InAPlaceWithWind(topLeftX, topLeftY, sizeX, sizeY)` (`:9115`)
    // with the special pass's `sizeY = 5` — the probe reaches one row into the
    // flower's anchor ground.
    let in_wind = wind.in_a_place_with_wind(world, top_left_x, top_left_y, 2, 5);
    // `num3 = 1 - (j - topLeftY + 1) / sizeY` per row (`:9155`), the 0-row
    // guard `num3 == 0 -> 0.1` (`:9156-9158`), and `!flag -> 0` (`:9160-9162`).
    let mut num3 = 1.0 - (row + 1) as f32 / 5.0;
    if num3 == 0.0 {
        num3 = 0.1;
    }
    if !in_wind {
        num3 = 0.0;
    }
    SunflowerSway {
        dy: cycle.abs() * 2.0 * num3,
        rot: cycle * 0.07 * num3,
        pivot: [
            (top_left_x * 16 + 16 - tx * 16) as f32,
            (top_left_y * 16 + 80 - ty * 16) as f32,
        ],
    }
}

/// S1-G-13 consumers: which cells the tile pass draws — the fused default
/// (`All`, every cell, the frozen path) or one `solidLayer` half of
/// `Main.DrawTiles` (`Main.cs:21820`): `RenderTiles` draws the solid layer
/// (`Main.cs:57329-57348`), `RenderTiles2` the non-solid one (`:57340-57348`).
/// The C# split is `TileDrawing.Draw(solidLayer)`'s per-cell
/// `tileSolid[type]` test; the port's `td::TILE_SOLID` is that set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TileFilter {
    /// The fused pass: solid and non-solid cells, one row-major walk.
    All,
    /// `solidLayer: true` — only `TILE_SOLID` cells.
    Solid,
    /// `solidLayer: false` — only the non-solid cells.
    NonSolid,
    /// S1-G-13 consumers: the wallTarget callback's black half —
    /// `RenderBlacks` (`Main.cs:58069-58075`, `DrawBlack(intoRenderTargets:
    /// true)`): c21004 — C# returns immediately while `DrawOwnBlacks` is true
    /// (`Main.cs:59569-59572`), so this pass draws NO cells (no tile black in
    /// the wall target); the wall sprites + wall black ride
    /// [`draw_wall_layer`] beside it.
    Wall,
    /// S1-G-13 consumers: the gated frame path's DIRECT-SCREEN extras —
    /// the cluster `Main.DoDraw_WallsTilesNPCs` draws between the tile2
    /// composite (`Main.cs:63367`) and the tile composite (`:63333`):
    /// `DoDraw_Waterfalls` (`:63306-63320`), the behind-tiles NPCs
    /// (`DoDraw_DrawNPCsBehindTiles`, `:63293/63298`) and `PostDrawTiles
    /// (solidLayer: false)`'s foliage/vines (`TileDrawing.cs:414-432`).
    /// NO tile cells, NO liquids, NO entity tail.
    ScreenExtras,
    /// a13-layer-01-2: the behind-non-solid NPC pass alone
    /// (`DrawCachedNPCs(DrawCacheNPCsBehindNonSolidTiles, behindTiles: true)`,
    /// `Main.cs:64997`), joined by `MoonlordDeathDrama.DrawPieces` +
    /// `DrawExplosions` (`:64994-64995`), which sit between `DrawBackGore`
    /// (`:64993`) and the NPC snapshot. (`DrawWoF` `:64992` and `DrawBackGore`
    /// `:64993` are the `layer_targets.rs` `draw_direct_wof_back_gore` batch
    /// right before this block.) The C# runs the NPC pass BEFORE the
    /// non-solid tile composite (`:64998`), so the gated frame path emits it
    /// as its own direct-screen block above `SceneLayer::Tile2` instead of
    /// inside `ScreenExtras`. NO tile cells, NO liquids, NO other entity
    /// passes.
    ScreenBehindNonSolid,
    /// S1-G-13 consumers: the gated frame path's DIRECT-SCREEN entity tail
    /// — the passes after the tile composite: NPCs over tiles
    /// (`Main.cs:63301`), the players (`:62256`), the dropped items
    /// (`:62278`) and the edit cursor. NO tile cells (the tile targets own
    /// them), NO liquid passes (the water/backWater targets own them).
    Screen,
}

/// `TileDrawing.IsTileDrawLayerSolid` (`TileDrawing.cs:4509-4516`): the
/// `TileID.Sets.DrawTileInSolidLayer` override first (the generated
/// `SET_DRAW_TILE_IN_SOLID_LAYER` table — 1 = forced solid, 0 = unset, the
/// `bool?` null; `TileID.cs:219-231` sets 11/78/470/475/579 true), else the
/// `_tileSolid` table — the port's `td::TILE_SOLID`.
pub(crate) fn tile_draw_layer_solid(kind: u16) -> bool {
    let forced = td::SET_DRAW_TILE_IN_SOLID_LAYER
        .get(kind as usize)
        .copied()
        .unwrap_or(0);
    if forced != 0 {
        return forced > 0;
    }
    td::TILE_SOLID.has(kind)
}

/// `TileDrawing.Draw`'s pre-`DrawSingleTile` switch `continue` set
/// (`TileDrawing.cs:539-728`): a cell of one of these kinds (or a
/// `ShouldSwayInWind` cell) registers its special point and NEVER reaches
/// `DrawSingleTile`, so it runs none of that function's chain (vision-changer
/// dust rolls, `DrawTiles_EmitParticles`, the `flag`/`DrawBlack` gate).
/// `windy_grass` is the caller's `ShouldSwayInWind` result (`:722`).
pub(crate) fn draw_skips_single_tile(kind: u16, frame_x: i16, windy_grass: bool) -> bool {
    if windy_grass
        || crate::render::vines::is_vine_thread(kind)
        || crate::render::vines::is_reverse_vine_thread(kind)
        || crate::render::multi_tile_vines::is_multi_tile_vine(kind)
    {
        return true;
    }
    match kind {
        27 | 184 | 233 | 236 | 238 | 485 | 489 | 490 | 493 | 519 | 521..=527 | 651 | 652 | 702 => {
            true
        }
        530 | 705 => crate::render::multi_tile_grass::in_multi_tile_grass_window(kind, frame_x),
        _ => false,
    }
}

impl TileFilter {
    /// Does this cell draw under the filter? `TileDrawing.Draw`'s per-cell
    /// test (`TileDrawing.cs:522`): `!tile.active() ||
    /// IsTileDrawLayerSolid(type) != solidLayer → continue`. An actuated
    /// cell is still `active()` in the C# (the inactive bit only ghosts the
    /// tint, `GetFinalLight` `:4380-4397`), so it keeps its solidity half.
    pub(crate) fn keeps(self, kind: u16, active: bool) -> bool {
        self.keeps_layer(tile_draw_layer_solid(kind), active)
    }

    /// C0955 — the same layer test with `IsTileDrawLayerSolid(kind)` hoisted:
    /// `draw_tiles` evaluates it once per cell per pass (C# evaluates it once
    /// at `TileDrawing.cs:522`) and feeds both the guard and the liquid-behind
    /// probe from that one value.
    #[inline]
    fn keeps_layer(self, layer_solid: bool, active: bool) -> bool {
        match self {
            Self::All => true,
            Self::Solid => active && layer_solid,
            Self::NonSolid => active && !layer_solid,
            // `DrawBlack`'s own walk keeps every cell (the wall pass runs
            // before the per-cell filter arm ever asks); never reached.
            Self::Wall => true,
            // The direct-screen blocks draw no tile cells — the cell loop
            // skips before ever asking.
            Self::ScreenExtras | Self::Screen | Self::ScreenBehindNonSolid => false,
        }
    }
}

/// `TileDrawing.Draw(solidLayer)`'s per-cell layer test (`TileDrawing.cs:522`):
/// `!tile.active() || IsTileDrawLayerSolid(type) != solidLayer → continue`.
/// The fused `All` walk (`split_solid`) runs both `solidLayer` passes and tests
/// the cell's active layer against the current pass; the split halves keep only
/// their own active layer (`TileFilter::keeps`). The `Wall` callback draws no
/// tile cells at all (its own no-op arm sits before `DrawSingleTile`).
/// C0094/C0095: this guard runs before any per-cell work (light/vision/
/// cell_light/tier/gate), so air costs nothing.
#[cfg(test)]
#[inline]
fn cell_skipped_by_layer(filter: TileFilter, kind: u16, active: bool, pass_solid: bool) -> bool {
    cell_skipped_by_layer_solid(filter, tile_draw_layer_solid(kind), active, pass_solid)
}

/// C0955 — [`cell_skipped_by_layer`] taking the cell's already-computed
/// `tile_draw_layer_solid(kind)` so the hot cell loop looks the layer up once.
#[inline]
fn cell_skipped_by_layer_solid(
    filter: TileFilter,
    layer_solid: bool,
    active: bool,
    pass_solid: bool,
) -> bool {
    match filter {
        TileFilter::Wall => false,
        TileFilter::All => !active || layer_solid != pass_solid,
        _ => !filter.keeps_layer(layer_solid, active),
    }
}

/// a16-mv1-1: one recorded cell of the deferred `DrawMultiTileVines` bucket.
/// C# never draws the hanging objects inside the tile walk — the draw-area
/// switch only REGISTERS the object at its origin cell (`TileDrawing.cs:549-604`)
/// and `PostDrawTiles(solidLayer: false)` runs `DrawMultiTileVines()` first
/// (`:426`), before `DrawMultiTileGrass` (`:427`) and `DrawTrees` (`:433`).
/// `DrawMultiTileVinesInWind` draws every visible same-kind cell of the
/// object's bounding box (`:9657-9711`), so a16-008: every such cell the walk
/// visits records its own entry here. The fused row-major walk rolls the
/// cell's RNG inline (unchanged stream) and records the per-cell transform
/// here; the `PostDrawTiles(false)` seam — `if split_solid && !pass_solid` —
/// replays it, and the gated `NonSolid` callback parks it in
/// [`DrawScratch::multi_tile_vines`] for the `ScreenExtras` half, like
/// [`DrawScratch::vine_roots`].
#[derive(Clone, Copy, Debug)]
pub(crate) struct VineCellDeferred {
    /// The cell (copied out of the walk's `&Tile`: `Tile` is `Copy`).
    tile: tr_core::Tile,
    /// `GetTileDrawData`'s record for the cell.
    dd: tr_core::drawdata::TileDrawData,
    /// The resolved sheet frame.
    tf: crate::assets::FrameTex,
    /// `DrawMultiTileVinesInWind`'s wind transform (`:9493-9512`).
    sw: crate::render::multi_tile_vines::VineSway,
    /// The object's reconstructed top-left + size (`vine_top_left`).
    tlx: i32,
    tly: i32,
    tx: i32,
    ty: i32,
    /// The cell's tint (the post-vision / post-override light + `style.shade`).
    tint: [f32; 3],
    /// The shared flame seed (`:9457`/`:9590-9594`).
    shared_seed: u64,
}

/// c20994-c20996: one recorded cell of the deferred `DrawMultiTileGrass`
/// bucket (`TileDrawing.cs:427`, after `DrawMultiTileVines` `:426` and before
/// `DrawGrass` `:431`/`DrawTrees` `:433`). C# never draws this family inside
/// the row walk — the `Draw` switch only registers it and
/// `PostDrawTiles(false)` replays it after the non-solid tiles; the port keeps
/// the `_rand` roll / vision / emit chain in the walk (`special_chain`) and
/// records the per-cell sprite transform here for the same seam.
#[derive(Clone, Copy, Debug)]
pub(crate) struct MultiGrassCellDeferred {
    tile: tr_core::Tile,
    dd: tr_core::drawdata::TileDrawData,
    tf: crate::assets::FrameTex,
    /// Sprite top-left in world pixels (includes the 493 `dx`/`dd.top`/`dy`).
    pos: [f32; 2],
    rot: f32,
    pivot: [f32; 2],
    flip_xor: bool,
    tint: [f32; 3],
}

/// c20994-c20996: one recorded cell of the deferred `DrawGrass` bucket
/// (`TileDrawing.cs:431`, after `DrawMultiTileGrass` `:427` and before
/// `DrawTrees` `:433`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct WindyGrassCellDeferred {
    tile: tr_core::Tile,
    dd: tr_core::drawdata::TileDrawData,
    tf: crate::assets::FrameTex,
    swayed: [f32; 2],
    origin: [f32; 2],
    rotation: f32,
    flip: bool,
    tint: [f32; 3],
    glow: Option<crate::drawdata_cases_a::GlowData>,
}

/// C0477: one recorded cell of the deferred `DrawAnyDirectionalGrass` bucket
/// (`TileDrawing.cs:426-435`, `:8565-8662` — after `DrawGrass` `:431` and
/// before `DrawTrees` `:433`). The walk runs the per-cell RNG / vision /
/// emission chain inline and records the final quads here.
#[derive(Clone, Copy, Debug)]
pub(crate) struct AnyDirectionalGrassCellDeferred {
    tile: tr_core::Tile,
    pos: [f32; 2],
    size: [f32; 2],
    uv: [f32; 4],
    tint: [f32; 3],
    rot: f32,
    origin: [f32; 2],
    /// Optional `(uv, size, tint)` of the `DrawNatureGlowmask` overlay.
    glow: Option<([f32; 4], [f32; 2], [f32; 4])>,
}

/// Replay one deferred `DrawAnyDirectionalGrass` cell (`TileDrawing.cs:8565-
/// 8662`): the `DrawNature` sprite and its `DrawNatureGlowmask` under the
/// same position/origin/rotation/effects (`:8655`/`:8658`).
fn draw_any_directional_grass_cell(
    r: &mut SpriteRenderer,
    c: &AnyDirectionalGrassCellDeferred,
) -> u32 {
    r.push_sprite_origin_rot_paint(
        c.pos,
        c.size,
        c.uv,
        [c.tint[0], c.tint[1], c.tint[2], 1.0],
        c.rot,
        c.origin,
        c.tile.paint(),
    );
    let mut quads = 1;
    if let Some((guv, gsize, gtint)) = c.glow {
        r.push_sprite_origin_rot_paint(
            c.pos, gsize, guv, gtint, c.rot, c.origin, c.tile.paint(),
        );
        quads += 1;
    }
    quads
}

/// Replay one deferred `DrawMultiTileGrass` cell (`TileDrawing.cs:9191-9218`):
/// the painted `DrawNature` sprite and, for the type-27 sunflower, the
/// 74-px-lower face glow under the same transform.
fn draw_multi_grass_cell(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    atlas: Option<&Atlas>,
    c: &MultiGrassCellDeferred,
) -> u32 {
    let (dw, dh) = (c.dd.width as f32, c.dd.height as f32);
    // A07-0252 / `TileDrawing.cs:9215`: `DrawMultiTileGrass`'s `DrawNature`
    // source rect is `(…, tileWidth, tileHeight - halfBrickHeight)` — a
    // half-bricked cell shows only the top 8 px of the frame.
    let hb = if c.tile.half_brick() { 8.0 } else { 0.0 };
    let src_h = dh - hb;
    let src_uv = sub_uv_frac(c.tf.uv, 0.0, 0.0, dw, src_h, dw, dh);
    let mut quads = 0;
    r.push_sprite_origin_rot_paint(
        c.pos,
        [dw, src_h],
        flip_uv(src_uv, c.dd.flip ^ c.flip_xor),
        [c.tint[0], c.tint[1], c.tint[2], 1.0],
        c.rot,
        c.pivot,
        c.tile.paint(),
    );
    quads += 1;
    if c.tile.kind == 27 {
        if let Some(a) = atlas {
            if let Some(glow) = lookups.rect_uv(
                a,
                c.tile.kind,
                c.dd.frame_x_override.unwrap_or(c.tile.frame_x) + c.dd.add_fr_x,
                c.dd.frame_y_override.unwrap_or(c.tile.frame_y) + c.dd.add_fr_y + 74,
                c.dd.width as u32,
                (c.dd.height as f32 - hb) as u32,
            ) {
                r.push_sprite_origin_rot_paint(
                    c.pos,
                    [dw, src_h],
                    glow.uv,
                    [1.0, 1.0, 1.0, 1.0],
                    c.rot,
                    c.pivot,
                    c.tile.paint(),
                );
                quads += 1;
            }
        }
    }
    quads
}

/// Replay one deferred `DrawGrass` cell (`TileDrawing.cs:8556-8560`): the
/// swaying sprite and its `DrawNatureGlowmask` glow under the same transform.
fn draw_windy_grass_cell(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    atlas: Option<&Atlas>,
    c: &WindyGrassCellDeferred,
) -> u32 {
    let (dw, dh) = (c.dd.width as f32, c.dd.height as f32);
    // c20929: `DrawGrass`'s source rect is `(…, tileWidth, tileHeight -
    // halfBrickHeight)` (`TileDrawing.cs:1016`, `:8556`): a half brick shows
    // only the top 8 px of the frame.
    let hb = if c.tile.half_brick() { 8.0 } else { 0.0 };
    let src_h = dh - hb;
    let src_uv = sub_uv_frac(c.tf.uv, 0.0, 0.0, dw, src_h, dw, dh);
    let mut quads = 0;
    // c20931: `GetTileDrawTexture(tile, x, y)` (`TileDrawing.cs:8553`) is the
    // painted sheet when `tile.color() != 0`.
    r.push_sprite_origin_rot_paint(
        c.swayed,
        [dw, src_h],
        flip_uv(src_uv, c.flip),
        [c.tint[0], c.tint[1], c.tint[2], 1.0],
        c.rotation,
        c.origin,
        c.tile.paint(),
    );
    quads += 1;
    if let Some(g) = c.glow {
        let [sx, sy, sw, sh] = g.src;
        if sw > 0 && sh > 0 {
            let glow_uv = if g.mask == 0 {
                atlas.and_then(|a| {
                    lookups
                        .rect_uv(a, c.tile.kind, sx, sy, sw as u32, sh as u32)
                        .map(|f| f.uv)
                })
            } else {
                crate::render::tile_glow::glow_mask_uv(
                    lookups,
                    g.mask,
                    sx as i32,
                    sy as i32,
                    sw as u32,
                    sh as u32,
                )
            };
            if let Some(guv) = glow_uv {
                let glow_tint = [
                    g.color[0] as f32 / 255.0,
                    g.color[1] as f32 / 255.0,
                    g.color[2] as f32 / 255.0,
                    g.color[3] as f32 / 255.0,
                ];
                // 637's `GetTileDrawTexture(tileCache, x, y)` glow sheet is
                // the painted tile sheet (`TileDrawing.cs:6186-6190`).
                let glow_paint = if g.mask == 0 && c.tile.kind == 637 {
                    c.tile.paint()
                } else {
                    0
                };
                r.push_sprite_origin_rot_paint(
                    c.swayed,
                    [sw as f32, sh as f32],
                    flip_uv(guv, c.flip),
                    glow_tint,
                    c.rotation,
                    c.origin,
                    glow_paint,
                );
                quads += 1;
            }
        }
    }
    quads
}

/// A07-0122 / `TileDrawing.DrawXmasTree` (`TileDrawing.cs:3696-3796`): the
/// anchor-cell resolution. `tileTop` starts 0 (`GetTileDrawData`'s default for
/// 171); when `frameY == 7` and the cell 7 rows up exists, vanilla re-reads
/// that cell's frame and drops `tileTop` by `16 * 7` (`:3699-3704`). Returns
/// `None` when `frameX < 10` (every non-anchor cell of the 4x8 tree, `:3705`).
fn xmas_tree_anchor(
    ty: i32,
    frame_x: i16,
    frame_y: i16,
    above: Option<(i16, i16)>,
) -> Option<(i32, i16, i16)> {
    let mut top = 0i32;
    let (mut fx, mut fy) = (frame_x, frame_y);
    if ty - fy as i32 > 0 && fy == 7 {
        if let Some((ax, ay)) = above {
            top -= 16 * fy as i32;
            fx = ax;
            fy = ay;
        }
    }
    if fx < 10 {
        return None;
    }
    Some((top, fx, fy))
}

/// `DrawXmasTree`'s ornament bitfields (`TileDrawing.cs:3709-3768`): frameY
/// packs four little-endian bit groups — `num2` bits 0..2 (Xmas_3), `num3`
/// bits 3..5 (Xmas_1), `num4` bits 6..9 (Xmas_2), `num5` bits 10..13 (Xmas_4).
fn xmas_tree_bits(frame_y: i16) -> (u8, u8, u8, u8) {
    let f = frame_y as u16;
    (
        (f & 7) as u8,
        ((f >> 3) & 7) as u8,
        ((f >> 6) & 15) as u8,
        ((f >> 10) & 15) as u8,
    )
}

/// The `DrawXmasTree` part list after the anchor gate (`TileDrawing.cs:3709-3795`):
/// `(sheet, src_x, src_y, use_tree_light)` in draw order — Xmas_0 base, then
/// Xmas_3 (`num2`: only index 3 keeps the tree light, `:3774-3778`), Xmas_1
/// (`num3`), Xmas_2 (`num4`) and Xmas_4 (`num5`, row `130 * tileFrame[171]`);
/// every other part draws `Color.White`.
fn xmas_tree_quads(frame_y: i16, tile_frame: i32) -> Vec<(&'static str, i32, i32, bool)> {
    let (num2, num3, num4, num5) = xmas_tree_bits(frame_y);
    let mut parts = vec![("Xmas_0", 0, 0, true)];
    if num2 > 0 {
        let n = num2 - 1;
        parts.push(("Xmas_3", 66 * n as i32, 0, n == 3));
    }
    if num3 > 0 {
        let n = num3 - 1;
        parts.push(("Xmas_1", 66 * n as i32, 0, true));
    }
    if num4 > 0 {
        let n = num4 - 1;
        parts.push(("Xmas_2", 66 * n as i32, 0, true));
    }
    if num5 > 0 {
        let n = num5 - 1;
        parts.push(("Xmas_4", 66 * n as i32, 130 * tile_frame, false));
    }
    parts
}

/// A07-0122 — the kind-171 arm of `DrawSingleTile`'s dispatch
/// (`TileDrawing.cs:1188-1191`): `DrawXmasTree` replaces `DrawBasicTile`, so
/// the cell does not draw its 16x16 Tiles_171 frame. Each `Xmas_0..4` quad is
/// 64x128 at `(tileX * 16 - (tileWidth - 16) / 2, tileY * 16 + tileTop + 2)`
/// (`:3698`, `:3770`), riding the cell's already-armed tile batch layer.
#[allow(clippy::too_many_arguments)]
fn push_xmas_tree(
    r: &mut SpriteRenderer,
    world: &World,
    lookups: &assets::Lookups,
    light: &LightMap,
    style: &LightStyle,
    tx: i32,
    ty: i32,
    frame_x: i16,
    frame_y: i16,
    anim_time: f32,
    tile_frame: i32,
) -> u32 {
    // `Main.tile[tileX, tileY - drawData.tileFrameY] != null` (`:3699`), read
    // only on the `frameY == 7` path (`tileY - 7 > 0`).
    let above = if frame_y == 7 && ty - 7 > 0 {
        world.tile(tx, ty - 7).map(|t| (t.frame_x, t.frame_y))
    } else {
        None
    };
    let Some((top, _fx, fy)) = xmas_tree_anchor(ty, frame_x, frame_y, above) else {
        return 0;
    };
    // `Color color = Lighting.GetColor(tileX + 1, tileY - 3);` (`:3769`).
    let c = style.shade(light.get(tx + 1, ty - 3), tx + 1, ty - 3, anim_time);
    let color = [c[0], c[1], c[2], 1.0];
    let white = [1.0, 1.0, 1.0, 1.0];
    // `num = 2`, `tileWidth = 16` → `num5 = 0`; local `tileTop` is the anchor
    // shift (`:3698`, `:3770`).
    let pos = [tx as f32 * TILE_PX, ty as f32 * TILE_PX + top as f32 + 2.0];
    let mut quads = 0;
    for (sheet, sx, sy, use_light) in xmas_tree_quads(fy, tile_frame) {
        if let Some(uv) = lookups.glow_uv(sheet, sx, sy, 64, 128) {
            let col = if use_light { color } else { white };
            r.push_sprite(pos, [64.0, 128.0], uv, col);
            quads += 1;
        }
    }
    quads
}

/// A07-0249 / `TileBatch.cs:49,675` + `:513-521`: the waterfall pass's
/// `(LayerStack, Texture)` flush order. Rain layer first, then falls; within a
/// layer the quads group by texture in first-use order across the whole pass
/// (rain + falls pushes share `_passTextureCount`), push order kept inside a
/// bucket (stable sort). Pure so the ordering is test-pinned without a GPU.
fn order_waterfall_quads(
    quads: Vec<tr_core::waterfall::WaterfallDraw>,
) -> Vec<tr_core::waterfall::WaterfallDraw> {
    let mut ordinals: Vec<u8> = Vec::new();
    for d in &quads {
        if !ordinals.contains(&d.texture) {
            ordinals.push(d.texture);
        }
    }
    let ordinal = |t: u8| ordinals.iter().position(|&x| x == t).unwrap_or(usize::MAX);
    let (rain, falls): (Vec<_>, Vec<_>) = quads
        .into_iter()
        .partition(|d| d.layer == tr_core::waterfall::WATERFALL_LAYER_RAIN);
    let sort_layer = |mut v: Vec<tr_core::waterfall::WaterfallDraw>| {
        v.sort_by_key(|d| ordinal(d.texture));
        v
    };
    let mut ordered = sort_layer(rain);
    ordered.extend(sort_layer(falls));
    ordered
}

/// `Main.DoDraw_Waterfalls`'s quad pass (`Main.cs:63306-63320`): the buffered
/// `WaterfallDraw` list into `r`. Shared by the fused `All` path's
/// non-solid→falls→solid split and the gated `ScreenExtras` direct-screen
/// block (E6-10).
pub(crate) fn emit_waterfall_quads(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    time_for_visuals: f64,
    stats: &mut TileDrawStats,
    quads: Vec<tr_core::waterfall::WaterfallDraw>,
) {
    // `DoDraw_Waterfalls` wraps the whole manager in ONE `tileBatch`
    // (`Main.cs:65033-65035`) that sorts by `(LayerStack, Texture)`
    // (`TileBatch.cs:49`, `:675`): every type-11/22/26 `Layer_Rain` quad
    // composites BEFORE every `Layer_Waterfall` geometry quad, wherever the
    // fall sits in the walk (`WaterfallManager.cs:70-72`, `:457`, `:734`);
    // inside a layer the batches sort by the texture's first-use ordinal, so
    // interleaved waterfall styles re-order by texture (A07-0249).
    for d in order_waterfall_quads(quads) {
        // `WaterfallManager.DrawWaterfall(int, ...)`'s type-25 arm
        // (`WaterfallManager.cs:972-980`): the shimmer fall replaces the tint
        // with the self-luminous base + sparkle pair.
        if d.texture == 25 {
            stats.waterfalls +=
                crate::render::liquids::draw_shimmer_fall(r, lookups, time_for_visuals, &d);
            continue;
        }
        let Some(uv) = lookups.waterfall_uv(d.texture as usize, d.source) else {
            continue;
        };
        r.push_sprite(
            d.pos,
            [d.source[2] as f32, d.source[3] as f32],
            flip_uv(uv, d.flip),
            d.color,
        );
        stats.waterfalls += 1;
    }
}

#[allow(clippy::too_many_arguments)]
/// Records one draw phase for the order-pinning test (`S1-B-7`) — the
/// `Main.DoDraw` sequence (`Main.cs:62249-62326`) made assertable.
#[inline]
fn draw_phase(name: &'static str) {
    #[cfg(test)]
    crate::app::frame::draw_phase_trace::record(name);
}

/// a13-frame-02-4 — one local player's entity draw, shared by the two C#
/// player slots: `DrawPlayers_BehindNPCs` (`Main.cs:65018`) for a
/// `isLockedToATile` player and `DrawPlayers_AfterProjectiles` (`:63961`) for
/// everyone else. The dodge afterimages draw BEFORE the main copy
/// (`LegacyPlayerRenderer.cs:433-475`); A07-0055: their `Main.rand` rolls
/// consume the shared `main_rand` stream (`rngs.global()` / `draw_tiles`'s
/// `main_rand`), not a per-frame pin.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_local_player(
    r: &mut SpriteRenderer,
    player_assets: &PlayerAssets,
    lookups: &assets::Lookups,
    p: &Player,
    held: Option<(u16, f32, u16)>,
    armor: ArmorKinds,
    light: &LightMap,
    style: &LightStyle,
    anim_time: f32,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    rng: &mut tr_core::unified_random::UnifiedRandom,
    mouse_text_color: u8,
    world: &World,
    // A07-0214 — `Colors.CurrentLiquidColor` (`Mount.cs:5853`).
    liquid_color: [u8; 4],
    // A07-0274 — `Main.netMode` for the Team Dye (1969) team-colour arm.
    net_mode: u8,
) -> u32 {
    // W4-d115 wiring round - `LegacyPlayerRenderer.cs:433-467`: the dodge
    // afterimages (the shadow pair + the brain ring) draw BEFORE the main
    // copy (`:468-475`). A07-0055: the alpha rolls consume the shared
    // `Main.rand` stream (`rng`); the counter step already ran in
    // `App::draw_region`.
    let mut quads = crate::render::entities::draw_dodge_afterimages(
        r,
        player_assets,
        lookups,
        p,
        held,
        armor,
        light,
        style,
        anim_time,
        camera,
        zoom,
        screen,
        rng,
        world,
        mouse_text_color,
        liquid_color,
        net_mode,
    );
    quads += draw_player(
        r,
        player_assets,
        lookups,
        p,
        held,
        armor,
        light,
        style,
        anim_time,
        camera,
        zoom,
        screen,
        p.misc_counter,
        mouse_text_color,
        world,
        liquid_color,
        net_mode,
    );
    quads
}

/// `Main.DrawWaters`' prepare rect (`Main.cs:59102-59104`):
/// `TileDrawing.GetScreenDrawArea(!drawToScreen, out _, out firstTileX, out
/// lastTileX, out firstTileY, out lastTileY)` then
/// `drawArea = new Rectangle(firstTileX, firstTileY, lastTileX - firstTileX,
/// lastTileY - firstTileY)`. In inclusive tile indices that is
/// `first..=last-1` on both axes — the C# `PrepareDraw(drawArea)` cells.
/// `LiquidRenderer.InternalPrepareDraw` adds its own `CACHE_PADDING` ±2 on
/// top (`LiquidRenderer.cs:161-164`), so feeding it the Draw loop's padded
/// bounds (`tile_pass::draw_loop_bounds`: X `first-2 ..< last+2`, Y
/// `first ..< last+4`) inflated the cache/bubble rectangle by 2 columns each
/// side and 4 rows at the bottom (a16-175).
fn liquid_draw_area(area: &crate::render::tile_pass::ScreenDrawArea) -> (i32, i32, i32, i32) {
    (
        area.first_tile_x,
        area.first_tile_y,
        area.last_tile_x - 1,
        area.last_tile_y - 1,
    )
}

/// A05-0020 — the remote-player snapshot `draw_post_projectile_players_and_npcs`
/// draws: the synced `PlayerNet` fields plus the decaying `netOffset`
/// (`drawPlayer.position + drawPlayer.netOffset`, `LegacyPlayerRenderer.cs:305`),
/// the `4 PlayerInfo` appearance and `5 PlayerInventory` armour/dye/held rows.
/// Split out so the Leinfors Shampoo dust feed (`app/frame/draw.rs`) runs for
/// the exact same drawn remote snapshots, in the same slot order, that this
/// pass draws (`DrawPlayer_07_LeinforsHairShampoo`, `PlayerDrawLayers.cs:398`).
pub(crate) fn remote_draw_player(
    rp: &net::PlayerNet,
    world: &World,
) -> (Player, Option<(u16, f32, u16)>, ArmorKinds) {
    // The `netOffset` accumulator (the C#'s `LegacyPlayerRenderer.cs:304`:
    // `drawPlayer.position + drawPlayer.netOffset`): the snapshot position
    // plus the decaying visual lag. In single-player/hosting the offsets
    // are zero, so the drawn pixels are unchanged.
    let mut p = Player::spawn(world);
    let rx = rp.x + rp.off_x;
    let ry = rp.y + rp.off_y;
    p.x = rx;
    p.y = ry;
    p.prev_x = rx;
    p.prev_y = ry;
    p.vx = rp.vx;
    p.vy = rp.vy;
    p.facing = rp.facing;
    p.on_ground = rp.on_ground;
    p.leg_frame = rp.leg_frame;
    p.body_frame = rp.body_frame;
    p.gfx_off_y = 0.0;
    // a14-g19-8: the `135 DeadPlayer` ghost alpha (`immuneAlpha`,
    // `MessageBuffer.cs:4301-4309`) rides the peer snapshot; the local
    // draw path's `GetImmuneAlpha` consumer reads it.
    p.immune_alpha = rp.immune_alpha;
    // c20959: `Main.player[id]` is the synced peer, whose `inventory`,
    // `armor[]` (functional + vanity) and `selectedItem` are read by
    // `PlayerDrawLayers` (heldItem `:3158-3176`, armor/vanity layers).
    // `PlayerItemSlotID`: Inventory0 = 0..57, Armor0 = 59..78, Dye0 = 79..88.
    // `4 PlayerInfo` appearance (`MessageBuffer.cs:322-347`).
    p.team = rp.team;
    p.dead = rp.dead;
    p.voice_variant = rp.voice_variant as i32;
    p.skin_variant = rp.skin_variant;
    p.hair = rp.hair as i32;
    p.hair_dye = rp.hair_dye;
    p.hair_color = [rp.hair_color.0, rp.hair_color.1, rp.hair_color.2];
    p.skin_color = [rp.skin_color.0, rp.skin_color.1, rp.skin_color.2];
    p.eye_color = [rp.eye_color.0, rp.eye_color.1, rp.eye_color.2, 255];
    p.shirt_color = [rp.shirt_color.0, rp.shirt_color.1, rp.shirt_color.2];
    p.under_shirt_color = [
        rp.under_shirt_color.0,
        rp.under_shirt_color.1,
        rp.under_shirt_color.2,
        255,
    ];
    p.pants_color = [rp.pants_color.0, rp.pants_color.1, rp.pants_color.2];
    p.shoe_color = [rp.shoe_color.0, rp.shoe_color.1, rp.shoe_color.2];
    for (i, hide) in p.hide_visible_accessory.iter_mut().enumerate() {
        *hide = (rp.hide_visible_accessory >> i) & 1 != 0;
    }
    p.hide_misc = std::array::from_fn(|i| (rp.hide_misc >> i) & 1 != 0);
    let slot_kind = |slot: i16| -> u16 {
        rp.inventory
            .get(&slot)
            .filter(|it| it.kind != 0 && it.stack != 0)
            .map_or(0, |it| it.kind as u16)
    };
    for i in 0..20usize {
        p.equipped[i] = slot_kind(59 + i as i16);
        p.equipped_prefix[i] = rp
            .inventory
            .get(&(59 + i as i16))
            .map_or(0, |it| it.prefix as u16);
    }
    for i in 0..10usize {
        p.dye_slots[i] = slot_kind(79 + i as i16);
    }
    let armor_kinds = [p.equipped[0], p.equipped[1], p.equipped[2]];
    let held = rp
        .inventory
        .get(&(rp.selected.min(58) as i16))
        .filter(|it| {
            it.kind != 0
                && it.stack != 0
                && crate::item::hold_style(it.kind as u16) != 0
        })
        .map(|it| (it.kind as u16, 0.0, it.prefix as u16));
    p.held_item_kind = held.map_or(0, |(kind, _, _)| kind);
    p.c_head = crate::dye::shader_id_for(p.dye_slots[0]);
    p.c_body = crate::dye::shader_id_for(p.dye_slots[1]);
    p.c_legs = crate::dye::shader_id_for(p.dye_slots[2]);
    // `Player.cs:38401` / `:18895-18898`: the peer's Brain of Confusion
    // dodge animation counter drives the same afterimage pass as the
    // local player (`LegacyPlayerRenderer.cs:461-464`).
    p.brain_of_confusion_dodge_animation_counter =
        rp.brain_of_confusion_dodge_animation_counter;
    (p, held, armor_kinds)
}

/// `Main.DrawPlayers_AfterProjectiles` (`Main.cs:63961`) followed by the
/// cached over-player NPCs (`DrawCachedNPCs(DrawCacheNPCsOverPlayers, ...)`,
/// `:63968`). The fused `frame/draw.rs` draw region calls this AFTER the
/// projectile pass (`:63956`) so the projectiles composite under the players
/// and the over-player NPCs, as in the C# `DoDraw`; the split tile filters
/// (`Screen` / `ScreenExtras` / `ScreenBehindNonSolid`) still reach it from
/// `draw_tiles`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_post_projectile_players_and_npcs(
    r: &mut SpriteRenderer,
    world: &World,
    lookups: &assets::Lookups,
    player_assets: &PlayerAssets,
    player: Option<&Player>,
    held: Option<(u16, f32, u16)>,
    armor: ArmorKinds,
    light: &LightMap,
    style: &LightStyle,
    anim_time: f32,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    // A07-0055 — the shared `Main.rand` stream (`rngs.global()` live /
    // `main_rand` capture): the dodge-afterimage rolls and the Pumpking's 18
    // face-copy jitter rolls consume it in C# draw order.
    rng: &mut tr_core::unified_random::UnifiedRandom,
    remote: &[net::PlayerNet],
    npc_assets: &NpcAssets,
    npcs: &[Npc],
    latest_filter_strength: f32,
    mouse_text_color: u8,
    // A07-0158 — the `Ghost` sheet atlas for `draw_ghost`; the local player
    // slot draws the ghost in place of the body when `p.ghost`
    // (`LegacyPlayerRenderer.cs:274-283`).
    atlas: Option<&Atlas>,
    // A07-0214 — `Colors.CurrentLiquidColor` (`Mount.cs:5853`).
    liquid_color: [u8; 4],
    // A07-0274 — `Main.netMode` for the Team Dye (1969) team-colour arm.
    net_mode: u8,
) -> u32 {
    let mut quads = 0;
    let local_player_locked = player.is_some_and(|p| p.sitting || p.sleeping);
    // `RefreshPlayerDrawOrder` (`Main.cs:22687-22710`): the remote slots
    // (0..254) are appended first and `LocalPlayer` LAST, so peers draw
    // before (under) the local player.
    for rp in remote {
        let (p, held, armor_kinds) = remote_draw_player(rp, world);
        if p.brain_of_confusion_dodge_animation_counter > 0 {
            quads += crate::render::entities::draw_dodge_afterimages(
                r,
                player_assets,
                lookups,
                &p,
                held,
                armor_kinds,
                light,
                style,
                anim_time,
                camera,
                zoom,
                screen,
                rng,
                world,
                mouse_text_color,
                liquid_color,
                net_mode,
            );
        }
        quads += draw_player(
            r,
            player_assets,
            lookups,
            &p,
            held,
            armor_kinds,
            light,
            style,
            anim_time,
            camera,
            zoom,
            screen,
            player.map_or(0, |pl| pl.misc_counter),
            mouse_text_color,
            world,
            liquid_color,
            net_mode,
        );
    }
    // `LocalPlayer` is appended last in `RefreshPlayerDrawOrder`
    // (`Main.cs:22687-22710`), so it draws over the remote slots.
    if !local_player_locked {
        if let Some(p) = player {
            if p.ghost {
                // A07-0158 / `LegacyPlayerRenderer.cs:274-283`: the hardcore
                // ghost draws the Ghost sheet's trail + body INSTEAD of the
                // body in the LocalPlayer slot of
                // `DrawPlayers_AfterProjectiles` (`Main.cs:63961`) — after the
                // projectiles and before the over-player NPCs.
                if let Some(a) = atlas {
                    quads += crate::render::entities::draw_ghost(
                        r,
                        a,
                        p,
                        light,
                        style,
                        anim_time,
                        camera,
                        zoom,
                        screen,
                        mouse_text_color,
                    );
                }
            } else {
            quads += draw_local_player(
                r,
                player_assets,
                lookups,
                p,
                held,
                armor,
                light,
                style,
                anim_time,
                camera,
                zoom,
                screen,
                rng,
                mouse_text_color,
                world,
                liquid_color,
                net_mode,
            );
            }
        }
    }
    // `Main.cs:62263` - `DrawCachedNPCs(this.DrawCacheNPCsOverPlayers,
    // behindTiles: false)` draws the attached nebula brain suckler after
    // the players (`DrawPlayers_AfterProjectiles`), before the items.
    let empress_ctx = Some(crate::render::entities::EmpressDrawCtx {
        day_time: world.day_time,
        remix_world: world.seeds.contains(tr_core::seeds::SeedFlags::REMIX),
        good_world: world
            .seeds
            .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY),
        empress_rage_mode: world.empress_rage_mode,
        world_surface: world.world_surface,
        expert: player.is_some_and(|p| p.buffs.expert_mode),
        // `NPC.CanApplyHunterPotionEffects` = `PerspectivePlayer.detectCreature`
        // (`NPC.cs:92277-92280`): the Hunter-potion tint floor
        // (`:92370-92399`) needs the local player's buff-17 flag.
        hunter_active: player.is_some_and(|p| p.detect_creature),
    });
    quads += draw_npcs(
        r,
        npc_assets,
        npcs,
        light,
        style,
        anim_time,
        camera,
        zoom,
        screen,
        crate::render::entities::NpcDrawPass::OverPlayers,
        empress_ctx,
        None,
        latest_filter_strength,
        Some(lookups),
        rng,
    );
    quads
}

/// A07-0118 / `Lighting.cs:77-87`, `Main.cs:2784-2794`, `Main.cs:63436-63443`:
/// `Main.drawToScreen = Lighting.UpdateEveryFrame = !Main.RenderTargetsRequired
/// && !Lighting.NotRetro`. `RenderTargetsRequired` is true at zoom > 1
/// (`GameZoomTarget > 1f` / `GameViewMatrix.M11 > 1f`), so Retro/Trippy draw
/// straight to the screen ONLY at zoom <= 1; above it the 192 px target pad
/// stays on and `UpdateEveryFrame` is false. `zoom` is the world view zoom
/// (the ``Main.cs:63703-63704`` snapped product the callers pass as `zoom`).
pub(crate) fn draw_to_screen_for(mode: tr_core::lighting::LightMode, zoom: f32) -> bool {
    zoom <= 1.0
        && matches!(
            mode,
            tr_core::lighting::LightMode::Retro | tr_core::lighting::LightMode::Trippy
        )
}

/// `Main.DrawWaters()`' foreground pass (`Main.cs:64005`): drawn after
/// `DrawDust` (`:63998`) and before `DrawWires` (`:64008`). The fused draw
/// region calls this from its per-frame range (`frame/draw.rs`); the world
/// pass no longer emits it. The liquid draw list is rebuilt here, and since
/// A07-0250 the `InternalPrepareDraw` lava-bubble drain rides this per-frame
/// pass too (`Main.cs:59099-59105`, independent of the G6 cached world range).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_foreground_water(
    r: &mut SpriteRenderer,
    world: &World,
    lookups: &assets::Lookups,
    atlas: Option<&Atlas>,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    light: &LightMap,
    style: &LightStyle,
    anim_time: f32,
    liquid_frames: (i32, i32),
    liquid_alpha: &[f32; 15],
    metrics: &tr_core::scene::SceneMetrics,
    bg_style: i32,
    player: Option<&Player>,
    // `Main.timeForVisualEffects` (`Main.cs:1280`) — the exact tick counter.
    time_for_visuals: f64,
    // `Main.instance.waterfallManager` for the behind-mask spout refusal.
    waterfall: &tr_core::waterfall::WaterfallManager,
    // A07-0250 / `Main.cs:59099-59105`: the per-frame `PrepareDraw`
    // bubble-drain inputs (`LiquidRenderer._random`, `Main.rand`, the dust
    // pool + spawn ctx, `FocusHelper.AllowMiscDustEffects`).
    liquid_rand: &mut tr_core::UnifiedRandom,
    main_rand: &mut tr_core::UnifiedRandom,
    dust: &mut tr_core::particles::DustPool,
    allow_misc_dust: bool,
    spawn_ctx: &tr_core::particles::SpawnCtx,
) -> u32 {
    // A07-0118 / `Lighting.cs:77-87`: `drawToScreen = UpdateEveryFrame` is
    // Retro/Trippy AND `!RenderTargetsRequired` (zoom <= 1); above zoom 1 the
    // target family stays bound and the offscreen pad is on.
    let draw_to_screen = draw_to_screen_for(style.mode, zoom);
    let area = crate::render::tile_pass::get_screen_draw_area(
        !draw_to_screen,
        crate::render::tile_pass::screen_draw_origin(
            [camera.x, camera.y],
            zoom,
            [screen.x, screen.y],
        ),
        [screen.x / zoom, screen.y / zoom],
        // A07-0245 / Main.cs:59802-59806: `Main.DrawWaters` reads the live
        // `Main.offScreenRange` through `GetScreenDrawArea(!drawToScreen)`,
        // i.e. the InitTargets-clamped pad (0 while `drawToScreen`).
        crate::render::bg::live_offscreen_range(screen, draw_to_screen) as i32,
        world.width as i32,
        world.height as i32,
        false,
        false,
    );
    let (liquid_x0, liquid_y0, liquid_x1, liquid_y1) = liquid_draw_area(&area);
    // A07-0250 / `Main.cs:59099-59105`: `DrawWaters` runs
    // `LiquidRenderer.Instance.PrepareDraw(drawArea)` once per frame (when
    // `!drawToScreen && !isBackground`). The bubble drain rides this
    // per-frame pass instead of `draw_tiles`, which the G6 cache skips on
    // reused frames; `hideWater` short-circuits `DrawWaters` before the
    // prepare (`:59076-59079`).
    let emit_bubbles = !crate::debug_options::hide_water() && !draw_to_screen;
    // C0472 — reuse the fused `draw_tiles` (`TileFilter::All`) build when it
    // ran this frame (the single `LiquidRenderer.PrepareDraw`, `Main.cs:
    // 59100-59105`); on G6 cache-hit frames where `draw_tiles` is skipped this
    // build is the one scan. The bubble drain below still runs every frame.
    let prepared_key = liquid_prepare_key(
        world,
        liquid_x0,
        liquid_y0,
        liquid_x1,
        liquid_y1,
        time_for_visuals,
    );
    let (liquid_draws, bubble_cells) = if let Some((draws, bubbles)) = take_prepared_liquid(prepared_key) {
        (draws, bubbles)
    } else if emit_bubbles {
        tr_core::liquid_draw::build_with_bubbles(
            world,
            liquid_x0,
            liquid_y0,
            liquid_x1,
            liquid_y1,
        )
    } else {
        (
            tr_core::liquid_draw::build(world, liquid_x0, liquid_y0, liquid_x1, liquid_y1),
            Vec::new(),
        )
    };
    if emit_bubbles {
        for cell in bubble_cells {
            // `LiquidRenderer.cs:564` gates BOTH rolls on
            // `FocusHelper.AllowMiscDustEffects`.
            crate::world_dust::lava_bubbles_gated(
                cell,
                dust.lava_bubbles,
                allow_misc_dust,
                liquid_rand,
                main_rand,
                dust,
                spawn_ctx,
                world,
            );
        }
    }
    if crate::env::no_liqfront() {
        return 0;
    }
    let lava_opacity = player.map(|p| p.frame_state.lava_opacity).unwrap_or(1.0);
    let mut water_style = crate::biome::calculate_water_style_with_fountain(
        world,
        metrics,
        bg_style,
        metrics.active_fountain_color,
    );
    if let Some(n) = crate::env::water_style() {
        water_style = n.min(14);
    }
    draw_waters(
        r,
        world,
        lookups,
        atlas,
        light,
        style,
        anim_time,
        liquid_frames,
        &liquid_draws,
        LiquidPass::Foreground,
        water_style,
        liquid_alpha,
        lava_opacity,
        time_for_visuals,
        waterfall,
        None,
    )
}

/// `Main.GetAreaToLight` (`Main.cs:65645-65658`): `Camera.ScaledPosition` /
/// `Camera.ScaledSize` in tiles, floored, one tile of leading slack and +2 on
/// the trailing edge, clamped to the world. Returns the INCLUSIVE bounds
/// `[x0, x1]` / `[y0, y1]` the light compute takes. Shared with
/// `app/frame/draw.rs` so the A06-0091 Scan snapshot carries the same area
/// the Blur compute would ask for.
pub(crate) fn light_area_rect(
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    world_w: i32,
    world_h: i32,
) -> (i32, i32, i32, i32) {
    let half = [screen.x * 0.5, screen.y * 0.5];
    let view_translation = [
        (half[0] - half[0] / zoom).round_ties_even(),
        (half[1] - half[1] / zoom).round_ties_even(),
    ];
    let scaled_pos = crate::render::tile_pass::screen_draw_origin(
        [camera.x, camera.y],
        zoom,
        [screen.x, screen.y],
    );
    let scaled_pos = [
        scaled_pos[0].round_ties_even(),
        scaled_pos[1].round_ties_even(),
    ];
    let scaled_size = [
        screen.x - view_translation[0] * 2.0,
        screen.y - view_translation[1] * 2.0,
    ];
    let light_x0 = (((scaled_pos[0] / 16.0).floor() as i32) - 1).clamp(0, world_w - 1);
    let light_y0 = (((scaled_pos[1] / 16.0).floor() as i32) - 1).clamp(0, world_h - 1);
    // `num2 = floor((pos + size) / 16) + 2` is the exclusive `Rectangle.Right`;
    // `compute_into_with_lights` takes the INCLUSIVE last tile (`Right - 1`).
    let light_x1 = ((((scaled_pos[0] + scaled_size[0]) / 16.0).floor() as i32) + 1)
        .clamp(0, world_w - 1);
    let light_y1 = ((((scaled_pos[1] + scaled_size[1]) / 16.0).floor() as i32) + 1)
        .clamp(0, world_h - 1);
    (light_x0, light_y0, light_x1, light_y1)
}

pub(crate) fn draw_tiles(
    r: &mut SpriteRenderer,
    world: &World,
    lookups: &mut assets::Lookups,
    atlas: Option<&Atlas>,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    // `LightingEngine.ProcessArea`'s Blur/Present state (`LightingEngine.cs:
    // 103-107`, `:131-142`): the visible map is only recomputed/presented on
    // the Blur call, once per 4 `LightTiles` calls. `false` keeps the previous
    // (active) map, matching the C# `_activeLightMap` between presents.
    compute_light: bool,
    params: &LightParams,
    // `Main.essScale` (`ItemSlot.GetItemWorldLight`/`GetItemLight` pulse arms,
    // `ItemSlot.cs:3782-3799`): read by the world-drop draw (G1-5), NOT part
    // of the light cache key (it changes every frame).
    ess_scale: &mut f32,
    // `Main.essDir` (`Main.cs:545`): the `essScale` drift direction, stepped
    // at the `Main.cs:63969-63982` position (between the cached over-player
    // NPC pass and `DrawItems`).
    ess_dir: &mut i32,
    light: &mut LightMap,
    scratch: &mut DrawScratch,
    style: &LightStyle,
    entity_lights: &crate::entity_lights::EntityLights,
    anim_time: f32,
    // `LiquidRenderer.Update`'s two integer frames (the wind-driven liquid
    // texture clock, `LiquidRenderer.cs:844-845`) — ticked by the app frame
    // head, consumed by both liquid passes.
    liquid_frames: (i32, i32),
    waterfall: &mut tr_core::waterfall::WaterfallManager,
    player: Option<&Player>,
    player_assets: &PlayerAssets,
    // `DrawPlayer_27_HeldItem`'s input: the selected item kind, the
    // remaining use fraction (`PlayerDrawLayers.cs:3077`) and the item's
    // prefix (S1-P-i05 — the prefixed `GetAdjustedItemScale`); `None` =
    // empty hand.
    held: Option<(u16, f32, u16)>,
    // `Player.armor[0..3]` item kinds (head/body/legs) — the armor layers.
    armor: ArmorKinds,
    npcs: &[Npc],
    npc_assets: &NpcAssets,
    items: &[ItemDrop],
    remote: &[net::PlayerNet],
    edit_target: Option<(i32, i32)>,
    // `Main.liquidAlpha` (`Main.cs:1103`): the per-water-style cross-fade alphas
    // the `DrawWaters` ramp drives; the liquid and waterfall passes consume it.
    liquid_alpha: &[f32; 15],
    // `Main.SceneMetrics` (`SceneMetrics.cs`) — the `CalculateWaterStyle`
    // bgStyle/zone inputs (`Main.cs:57388-57454`), not a camera tile probe.
    metrics: &tr_core::scene::SceneMetrics,
    // The live `Main.bgStyle` the water-sheet switch reads (`:57398`).
    bg_style: i32,
    // The frame's deterministic seed for the `TrySparkling` draws.
    sparkle_seed: u64,
    // The wind state and the sway counters (`TileDrawing.DrawGrass`/`DrawTrees`;
    // the sunflower's own counter rides its special pass,
    // `TileDrawing.DrawMultiTileGrassInWind`).
    wind: &tr_core::wind::Wind,
    grass_wind_counter: f64,
    tree_wind_counter: f64,
    sunflower_wind_counter: f64,
    // `EmitTreeLeaves` spawns now go straight into the gore pool (W4-g68):
    // this is the pool (`Main.gore`) and the `Main.rand` stream the
    // `NewGore*` internals roll on. The gate draws stay on `tile_draw_rand`
    // (the `TileDrawing._rand` stream).
    gore: &mut tr_core::gore::GorePool,
    main_rand: &mut tr_core::UnifiedRandom,
    // `TileDrawing._isActiveAndNotPaused` (`TileDrawing.cs:469`,
    // `FocusHelper.AllowTileDrawingToEmitEffects`) — the particle-emission
    // gate (`!WorldUpdateStepper.DrawnThisUpdate`, `FocusHelper.cs:27`).
    emit_effects: bool,
    // `FocusHelper.AllowMiscDustEffects` (`FocusHelper.cs:39`) — the
    // bone-arm tip puff gate (`Main.cs:23170`/`:23253`), a DIFFERENT flag
    // from `emit_effects` (a18-mb1-1).
    allow_misc_dust: bool,
    // `TileDrawing._vineWindCounter` (`TileDrawing.cs:112`): the vine
    // strips' own sway counter (S1-G-1).
    vine_wind_counter: f64,
    // S1-F-9 slice B: the `GetTileDrawData` engine-driven case arm's extra
    // inputs — `PressurePlateHelper.PressurePlatesPressed` (case 428),
    // `BirthdayParty.PartyIsUp` (case 455) and
    // `TileDrawing._shouldShowInvisibleBlocks` (case 541). W4-g80:
    // `rain_cloud_alpha` (`Main.cloudAlpha`) feeds the 83 herb-maturity sheet
    // swap's waterleaf gate (`WorldGen.IsAlchemyPlantHarvestable`,
    // `TileDrawing.cs:1450-1455`); the probe's day/night/moon inputs read
    // `world.*` internally.
    wiring: &tr_core::wiring::Wiring,
    party_is_up: bool,
    show_invisible_blocks: bool,
    rain_cloud_alpha: f32,
    // S1-G-1f: the wired tile animator (`Main.tileFrame`/`tileFrameCounter`,
    // `Main.cs:1596-1597`) — `GetTileDrawData`'s `Main.tileFrame[typeCache]`
    // row (`TileDrawing.cs:4533`), slice B's per-type counter and the
    // weather-vane bob (`Main.cs:2237`). Ticked once per client update by
    // `App::animate_tiles_phase` (`Main.cs:17150`).
    tile_anim: &tr_core::drawdata_anim::TileAnimator,
    // The 92-cage-id `addFrY` rewrite (`TileDrawing.cs:5737-6012`, W4-g34's
    // `critter_cage_anim` tables + W4-f14's wire) is served by the ONE
    // `cage_anim` param below: f14's animator carries the same `frame_of`
    // table walk plus `Main.critterCage`'s live flag. The duplicate g34
    // immutable param was dropped at the union; its module/surface stay live.
    critter_cage: &mut bool,
    // W4-d58: `Main.chest[]` (`Main.cs:66994`) — the chest rewrite
    // (`CacheSpecialDraws_Part2`, `TileDrawing.cs:4289-4330`) reads each
    // chest's lid `frame` (the S1-P-i43 animator's `Chest.frame`, advanced
    // on the world step). Read-only: the draw side rolls no RNG.
    chests: &[crate::chest::WorldChest],
    // S1-G-13 consumers: `Main.DrawTiles`' `solidLayer` split
    // (`Main.cs:21820`, the `RenderTiles`/`RenderTiles2` callbacks at
    // `:57329-57348`). The fused default passes `None` — every cell draws
    // here exactly as before; the layer callbacks pass the two halves.
    tile_filter: TileFilter,
    // W4-f14: the critter-cage animator (`Main.critterCage` + the
    // `Main.*CageFrame` tables, `Main.cs:1445`/`:66902-66972`). The draw
    // CLEARS the flag at the non-solid layer start (`TileDrawing.cs:474`)
    // and SETS it while a cage cell draws (`:5780` etc.); the cage arms'
    // `frame_of` reads the tables. Ticked at the `AnimateTiles` tail
    // (`Main.cs:19303`) by `App::animate_tiles_phase`.
    cage_anim: &mut tr_core::drawdata_cages::CritterCageAnimator,
    // W4-f6 wiring — the lava-bubble drain (`LiquidRenderer.cs:552-577`,
    // sites 560/564): the renderer's PRIVATE `_random` stream
    // (`LiquidRenderer.cs:132`, NOT a swap key), the dust pool + spawn ctx.
    liquid_rand: &mut tr_core::UnifiedRandom,
    dust: &mut tr_core::particles::DustPool,
    spawn_ctx: &tr_core::particles::SpawnCtx,
    // W4-g12 doc-sweep: `Main.martianLight` (`Main.cs:1231`, the
    // `DoUpdate_AnimateTileGlows` ±0.015 bounce `:18251-18261`) — the
    // `_martianGlow` feed (`TileDrawing.cs:498-499`). Ticks EVERY frame in
    // C#, no event gate; the glow record rides unused until the glow pass
    // binds it (TILE-DRAW-2), but the value is now the live one.
    martian_light: f32,
    // W4-g12 doc-sweep: `DrawGoreBehind` (`Main.cs:21842-21871`) reads the
    // SAME `gore` pool above — the drip rows outside frames 7..=9 draw in
    // the behind-tiles slot of this pass (the `:56934-56940` site). The
    // union's second `gore_pool` alias was a duplicate borrow and is folded.
    // W4-g85: the orb-family emit slice's inputs (`DrawTiles_EmitParticles`,
    // `TileDrawing.cs:7335-7347`/`:7413-7529`, entry gate `:965-968`).
    // The pool is the SAME `dust` above (`Main.dust`) — the union's second
    // `dust` param was an aliasing duplicate and cannot be inhabited by
    // two simultaneous `&mut`; the body reads `dust`. A07-0004 / `Main.cs:1391`:
    // the orb-family `NewDust` internals roll on the SAME `main_rand` stream
    // above (the bare `Main.rand` stand-in), not a separate snapshot. `orb_ctx`
    // carries the `Dust.NewDust` cull inputs (`App::spawn_ctx`). The `_rand`
    // gate stream is `tile_draw_rand` (C# `TileDrawing._rand`).
    orb_ctx: &tr_core::particles::SpawnCtx,
    // W4-d127 — `Main.gamePaused` for the WoF mouth clock's advance gate
    // (`DrawWOFBody`, `Main.cs:39465`).
    game_paused: bool,
    // W4-d70: `MoonLordScreenShaderData.LatestFilterStrength` — the
    // `GetMoonLordColoring` input threaded to the NPC pass.
    latest_filter_strength: f32,
    // `draw_3204`: `MoonlordDeathDrama`'s live pieces/blasts
    // (`Main.cs:64994-64995`) — the fused `All` walk emits them at the
    // behind-gore seam below, under both tile layers (`:64998`/`:65013`);
    // the split path emits them once in the `ScreenBehindNonSolid`
    // direct-screen block (after the Wall composite, before the Tile2
    // composite). `None` = this caller owns that seam elsewhere (the capture
    // path draws the drama in `capture_entities`, `Main.cs:56944-56945`).
    scene_state: Option<&tr_core::scene::SceneState>,
    // `DrawTiles(..., waterStyleOverride)` (`Main.cs:58567`, `TileDrawing.cs:
    // 4048-4051`): `DrawTile_LiquidBehindTile` overwrites `Main.waterStyle`
    // before picking the liquid sheet. `None` = the C# `-1` (no override).
    water_style_override: Option<usize>,
    // `Main.player[Main.myPlayer].lavaOpacity` (`TileDrawing.cs:4118-4120`)
    // for a caller with no `Player` reference (the capture); `None` reads it
    // from the passed `player` (or 1.0).
    lava_opacity_override: Option<f32>,
    // `Main.offScreenRange` (`TileDrawing.cs:6676`): 192 for the live frame,
    // 0 when the caller zeroes it (`DrawCapture`, `Main.cs:58291-58292`).
    off_screen_range: i32,
    // `Animation._temporaryAnimations` (`App.temporary_animations`): the live
    // registry the 349/441/468/593/594 cases probe via `GetTemporaryFrame`.
    temporary_animations: &crate::drawdata_cases_b::TemporaryAnimations,
    // `TileDrawing.Draw`'s `_perspectivePlayer = Main.SceneMetrics.PerspectivePlayer`
    // (`TileDrawing.cs:475`): the live player whose Spelunker/Danger Sense/
    // Biome Sight/ice-skates/fire-walk/luck flags the tile visuals read.
    // `None` = use `player` (the live callers pass `None`). The capture
    // passes its live player here while keeping the entity `player` arg
    // `None` (`Main.DrawCapture`'s `DrawTiles` draws no entities).
    perspective_player: Option<&Player>,
    // `TileDrawing._rand` (`TileDrawing.cs:104/:191`): the App's persistent
    // `UnifiedRandom` stand-in (`tile_draw_rand`, seeded once at session
    // start). EVERY `_rand` consumer steps this one stream: the vision dust
    // gates, the emit battery, the special-arm Next(4) rolls (a07-0008),
    // the back-rope/foliage leaf/light gates (`draw_tree_foliage`), the dry
    // drip gate (`emit_liquid_drops_area`), vines and the pylon gates.
    tile_draw_rand: &mut tr_core::UnifiedRandom,
    // `Filters.Scene["Noir"].Opacity` (`Filter.Opacity` / `GameEffect.Opacity`,
    // `GameEffect.cs:7`; read by the 725 monolith overlay, `TileDrawing.cs:
    // 1297-1298`). Callers feed the live `FilterBoard::state_opacity(Noir)`
    // (c20814); `0.0` when no filter board is in reach.
    noir_opacity: f32,
    // `Main.netMode` / `Main.myPlayer` (`PortalHelper.cs:383-391`): the 209
    // glow-mask portal colour forks on `Main.netMode == 0` and otherwise uses
    // `(0.5 + player*0.16 + portal*0.08) % 1`.
    net_mode: u8,
    my_player: i32,
    // `Main.LocalPlayer.Center.X` — the case 579 eye-row compare
    // (`TileDrawing.cs:5194`) from the UNFILTERED local player: C# reads
    // `Main.LocalPlayer.Center.X` even while the player is dead, whereas
    // the entity `player` arg above is filtered `!dead` (c5263). `None` only
    // when no local player exists (menu frames / capture).
    local_player_center_x: Option<f32>,
) -> TileDrawStats {
    let t_total = Instant::now();
    // The tile visuals read the perspective player; the entity tail below
    // keeps the caller's entity `player` argument.
    let entity_player = player;
    let player = perspective_player.or(player);
    // A07-0214 — `Colors.CurrentLiquidColor` from the live `Main.liquidAlpha`
    // for the mount 12 `drawType 0` glow (`Mount.cs:5853`).
    let liquid_color = crate::render::player_layers::current_liquid_color(liquid_alpha);
    // `Main.wofDrawFrameIndex` is read from the PRE-increment value and the
    // tick runs only after the body actually draws (`Main.cs:39464-39467`);
    // it is applied at the WoF seam below.
    // `TileDrawing._rand` (`TileDrawing.cs:104,191`): ONE persistent
    // `UnifiedRandom` lives across every `Draw`/`PostDrawTiles` call — the
    // `tile_draw_rand` argument (a07-0008). Every `_rand` gate in this pass
    // (vision dust, the emit battery, special-arm rolls, foliage/vines)
    // draws from that single stream; no per-call `FastRandom` copy.
    // R-6/J7-11: `TileDrawing.GetScreenDrawArea` (`TileDrawing.cs:6672-6709`)
    // then the `Draw` loop's own padding (`:504-506`): X `first-2 ..< last+2`,
    // Y `first ..< last+4`, with the 4-cell world-edge clamps. The old
    // min/max/ceil ±1 scan was tighter and dropped overhanging sprites at the
    // screen edge.
    // `Main.drawToScreen = Lighting.UpdateEveryFrame` (`Main.cs:63436-63443`):
    // `!Main.RenderTargetsRequired && !Main.NotRetro` (`Lighting.cs:77-87`,
    // `NotRetro` at `:63-73`). A07-0118: `RenderTargetsRequired` is true at
    // zoom > 1 (`Main.cs:2784-2794`), so Retro/Trippy select the
    // direct-screen draw only while the view zoom is <= 1 (`zoom` is the
    // world view zoom; `app/frame/draw.rs` folds the same zoom<=1 term). This
    // is the `GetScreenDrawArea(!Main.drawToScreen, …)` argument
    // (`TileDrawing.cs:501`, `:453`, `:202`): the 192 px offscreen pad is on
    // exactly when the world is NOT drawn straight to the screen.
    let draw_to_screen = draw_to_screen_for(style.mode, zoom);
    let area = crate::render::tile_pass::get_screen_draw_area(
        !draw_to_screen,
        // B01: `GetScreenDrawArea` reads `Main.Camera.ScaledPosition` = the
        // view top-left, not the view centre.
        crate::render::tile_pass::screen_draw_origin(
            [camera.x, camera.y],
            zoom,
            [screen.x, screen.y],
        ),
        [screen.x / zoom, screen.y / zoom],
        off_screen_range,
        world.width as i32,
        world.height as i32,
        false,
        false,
    );
    let (lx0, lx1, ly0, ly1) = crate::render::tile_pass::draw_loop_bounds(&area);
    let x0 = lx0.clamp(0, world.width - 1);
    let x1 = (lx1 - 1).clamp(0, world.width - 1);
    let y0 = ly0.clamp(0, world.height - 1);
    let y1 = (ly1 - 1).clamp(0, world.height - 1);

    // a16-t02-1: the C# clear sits inside `if (!solidLayer)` (`TileDrawing.cs:
    // 477-480`), i.e. the non-solid pass ONLY. In the port the `All` walk's
    // head is that pass and the split `NonSolid` callback is its other half;
    // `Wall`/`ScreenExtras`/`Screen` never clear it (WallDrawing and
    // PostDrawTiles do not touch `Main.critterCage`).
    let clears_cage = matches!(tile_filter, TileFilter::All | TileFilter::NonSolid);
    // W4-f14: `Main.critterCage = false` at the non-solid layer's start
    // (`TileDrawing.Draw`, TileDrawing.cs:472-475). The port draws both
    // layers in ONE walk (no solidLayer split), so the clear rides the
    // walk's start — the cage arms below re-set it per in-view cage cell
    // exactly like the C# non-solid pass; the flag then gates the NEXT
    // `animate_tiles_phase` tick (Main.cs:19303).
    if clears_cage {
        cage_anim.critter_cage = false;
    }

    // S1-F-9 slice B: the engine-driven `GetTileDrawData` cases' per-frame
    // environment (`drawdata_cases_b.rs`). S1-G-1f: the animator is WIRED —
    // the weather-vane bob rides `TileAnimator::weather_vane_bobframe`
    // (`Main.weatherVaneBobframe`, `Main.cs:2237`); the clock is
    // `Main.GlobalTimeWrappedHourly = TotalGameTime.TotalSeconds % 3600`
    // (`Main.cs:16836`).
    let case_env = crate::drawdata_cases_b::CaseEnv {
        world,
        wind,
        wiring,
        inputs: crate::drawdata_cases_b::CaseInputs {
            weather_vane_bobframe: tile_anim.weather_vane_bobframe,
            player_center_x: local_player_center_x,
            show_invisible_blocks,
            party_is_up,
            global_time_wrapped_hourly: anim_time % 3600.0,
        },
    };

    // `Main.waterStyle` is a single value for the whole frame
    // (`Main.DrawWaters`, `Main.cs:57475`: `CalculateWaterStyle()`) — the
    // fountain head arm (`:57390-57393`) first, then the bgStyle switch and
    // the scene bands. The caller passes the live `Main.bgStyle` + scan.
    let mut water_style = crate::biome::calculate_water_style_with_fountain(
        world,
        metrics,
        bg_style,
        metrics.active_fountain_color,
    );
    // `TR_WATER_STYLE=<n>`: pin the water style so the per-style passes, the
    // `liquidAlpha` cross-fade and the biome liquid sheets stay screenshotable.
    if let Some(n) = crate::env::water_style() {
        water_style = n.min(14);
    }
    // `DrawTile_LiquidBehindTile`'s `waterStyleOverride` (`TileDrawing.cs:
    // 4048-4051`; the capture's `bloodMoon ? 9 : biome.WaterStyle`).
    if let Some(n) = water_style_override {
        water_style = n.min(14);
    }
    let t_light = Instant::now();
    // The `AddLight` list is filled before the light pass and swapped/cleared at
    // `EntityLights::end_frame` (the C# `_perFrameLights` normal case,
    // `LightingEngine.cs:211-236`); `scratch` carries the waterfall sources and
    // `entity_lights` the entity ones, both already swapped this same update.
    scratch.all_lights.clear();
    scratch.all_lights.extend_from_slice(&scratch.waterfall_lights);
    scratch.all_lights.extend_from_slice(entity_lights.visible());
    // J7-1: the tree-canopy sources `DrawTrees` emitted last frame
    // (`TileDrawing.cs:8122-8133`).
    scratch.all_lights.extend_from_slice(&scratch.tree_lights);
    // S1-E-19: in the legacy modes the frame pass already ran the legacy
    // engine's `ProcessArea` and published its presented colours into this
    // map (`Lighting.LightTiles`, `Main.cs:62145`); the modern blur compute
    // stays untouched and is skipped — the legacy engine owns the light.
    // c6392: `Lighting.LightTiles(GetAreaToLight())` (`Main.cs:63549-63550`,
    // `Lighting.cs:100-107`) — the light engine's area is `Main.GetAreaToLight`
    // (`Main.cs:65645-65658`): `Camera.ScaledPosition`/`Camera.ScaledSize` in
    // tiles, floored, one tile of leading slack and +2 on the trailing edge.
    // `ProcessScan` inflates it by 28 (`LightingEngine.cs:115-117`) and
    // `ExportToMiniMap` shrinks it by 28 (`:252`), so the minimap export window
    // is exactly this rect. The port's `LightMap::visible_*` reports the rect
    // handed to `compute_into_with_lights`, so it must NOT be the tile-draw
    // loop bounds (which carry the 192 px offscreen pad + Draw-loop margins
    // and exported a ~1.7x oversized minimap window). `Camera.ScaledSize` is
    // `screen - translation * 2` (`Graphics/Camera.cs:12-14`) and
    // `ScaledPosition` is `draw_cam - (screen/2) / zoom` (the integer
    // `screenPosition + translation`; c0127's `draw_cam_for` inverted).
    let (light_x0, light_y0, light_x1, light_y1) =
        light_area_rect(camera, zoom, screen, world.width, world.height);
    if style.mode == tr_core::lighting::LightMode::Color && compute_light {
        light.compute_into_with_lights(
            world,
            light_x0,
            light_y0,
            light_x1,
            light_y1,
            params,
            &scratch.all_lights,
            waterfall.lights_key()
                ^ entity_lights.key().rotate_left(17)
                ^ crate::entity_lights::lights_key(&scratch.tree_lights).rotate_left(31),
        );
    }
    let light_ms = t_light.elapsed().as_secs_f32() * 1000.0;

    if let Some((lx, ly)) = crate::env::light_at() {
        use std::sync::atomic::{AtomicBool, Ordering};
        static ONCE: AtomicBool = AtomicBool::new(false);
        if !ONCE.swap(true, Ordering::Relaxed) {
            let c = light.get(lx, ly);
            let tile = world.tile(lx, ly).copied().unwrap_or_default();
            log::info!(
                "light at {lx},{ly} = {:.3},{:.3},{:.3} (tile {} wall {} liquid {})",
                c[0],
                c[1],
                c[2],
                tile.kind,
                tile.wall,
                tile.liquid
            );
        }
    }

    let width = world.width as usize;
    let white = r.white_uv();
    // `bool detectCreature = player[myPlayer].detectCreature` (`Main.cs:65008`):
    // the Hunter Potion flips the `DoDraw_DrawNPCsBehindTiles` slot from
    // BEFORE `DoDraw_Tiles_Solid` to AFTER it (`:65009-65017`). One read per
    // pass; the in-tree `Player` is the local player (`Main.myPlayer`).
    let detect_creature = player.is_some_and(|p| p.detect_creature);
    // `TileDrawing.Draw`'s non-solid-pass head clears `Main.critterCage`
    // (`TileDrawing.cs:477-480`); the port's single row-major pass clears it
    // here (the `All` walk's head IS the non-solid pass) and the cage cells
    // below re-raise it (W4-g34). a16-t02-1: the clear is gated on
    // `clears_cage`, so the screen/extras halves leave the flag alone.
    if clears_cage {
        *critter_cage = false;
    }
    // a16-t01-1: `DrawBlackHelper.EndStrip`'s `Main.shimmerAlpha != 1f` gate
    // (`DrawBlackHelper.cs:32`; `Main.DrawBlack` bails on the same value at
    // `Main.cs:59569`). `SceneState::shimmer_alpha` is the only live source;
    // the split/capture callers pass no scene state and keep painting.
    let black_off = scene_state.is_some_and(|s| s.shimmer_alpha == 1.0);
    // `Main.shimmerAlpha` (`SceneState::shimmer_alpha`, the shimmer ramp):
    // `GetFinalLight`/`ShouldTileShine` (`TileDrawing.cs:4444`), `Main.shine`'s
    // blend and the draw-particle shimmer arm (`:7674`) read THIS, not
    // `LightParams::shimmer_alpha` (which is `Main.liquidAlpha[13]`, the
    // deep-water scanner blue boost).
    let shimmer_alpha = scene_state.map_or(0.0, |s| s.shimmer_alpha);
    let mut stats = TileDrawStats {
        lit_tiles: light.lit_tiles,
        light_ms,
        ..Default::default()
    };
    let chunk = tr_core::world::CHUNK;
    // Vanilla's quality thresholds (`TileDrawing.Draw`, `:484-491`): three
    // per-channel byte requirements from `Main.gfxQuality`, not fixed floats.
    let quality_tiers =
        tr_render::quality_light::quality_light_tiers(scratch.gfx_quality, false);
    // `Main.DoDraw` advances the sun orb's rotation clock once per drawn frame
    // (`Main.cs:63538-63542`), independent of the 216000-tick
    // `timeForVisualEffects` reset (`Main.cs:17437-17440`). The fused `All`
    // walk and the split path's `Solid` target each run once per frame; the
    // other split callbacks reuse the parked angle (c2247).
    if matches!(tile_filter, TileFilter::All | TileFilter::Solid) {
        advance_sun_circle(&mut scratch.sun_circle);
    }

    // `LiquidRenderer.InternalPrepareDraw` runs once per frame; both the opaque
    // background pass and the translucent foreground pass consume this record.
    // W4-f6 wiring: the bubble cells drain `world_dust::lava_bubbles` on the
    // renderer's private `_random` (the `Dust.lavaBubbles < 200` gate + the
    // two independent `Next` rolls live in the emitter). A07-0250: the fused
    // `All` walk no longer owns the per-frame drain — `draw_foreground_water`
    // (the per-frame `DrawWaters` stand-in) runs it so G6 cached frames that
    // skip `draw_tiles` still drain, per `Main.cs:59099-59105`. The split
    // layer path (`TileFilter::Solid`, also the capture's solid pass) keeps
    // its single drain here; no filter drains twice.
    // `build` itself is RNG-free.
    // `Main.DrawWaters` returns before `PrepareDraw` while
    // `DebugOptions.hideWater` is set (`Main.cs:59076-59079`), so the drain is
    // off too.
    // a16-063: the C# prepare is `if (!drawToScreen && !isBackground)`
    // (`Main.cs:59100-59105`) — Retro/Trippy (`drawToScreen`) never runs
    // `InternalPrepareDraw`, so the bubble drain is off there as well.
    let emit_bubbles = !crate::debug_options::hide_water()
        && !draw_to_screen
        && matches!(tile_filter, TileFilter::Solid);
    // a16-175: the cache/bubble area is `Main.DrawWaters`' `drawArea`
    // (`Main.cs:59102-59104`), not the Draw loop's padded bounds.
    let (liquid_x0, liquid_y0, liquid_x1, liquid_y1) = liquid_draw_area(&area);
    let (liquid_draws, bubble_cells) = if emit_bubbles || tile_filter == TileFilter::All {
        tr_core::liquid_draw::build_with_bubbles(
            world,
            liquid_x0,
            liquid_y0,
            liquid_x1,
            liquid_y1,
        )
    } else {
        (
            tr_core::liquid_draw::build(world, liquid_x0, liquid_y0, liquid_x1, liquid_y1),
            Vec::new(),
        )
    };
    if emit_bubbles {
        for &cell in &bubble_cells {
            // a18-wd1-2: `LiquidRenderer.cs:564` gates BOTH rolls on
            // `FocusHelper.AllowMiscDustEffects`; thread the already-plumbed
            // `allow_misc_dust` bit (the `!DrawnThisUpdate` stand-in).
            crate::world_dust::lava_bubbles_gated(
                cell,
                dust.lava_bubbles,
                allow_misc_dust,
                liquid_rand,
                main_rand,
                dust,
                spawn_ctx,
                world,
            );
        }
    }
    // M1.4-BG-18 phase 4: the same records feed the WaterDistortion mask.
    scratch.water_rects = crate::render::liquids::water_mask_rects(&liquid_draws);
    if crate::env::dump_liquid() {
        let cam_x = camera.x as i32 / 16;
        let cam_y = camera.y as i32 / 16;
        let mut n_vis = 0;
        let mut n_tot = 0;
        for d in &liquid_draws {
            if (d.x - cam_x).abs() < 40 && (d.y - cam_y).abs() < 40 {
                n_tot += 1;
                if d.visible {
                    n_vis += 1;
                }
            }
        }
        log::info!(
            "LIQDUMP near cam {},{}: total={} visible={}",
            cam_x,
            cam_y,
            n_tot,
            n_vis
        );
        for d in &liquid_draws {
            if d.visible && (d.x - cam_x).abs() < 40 && (d.y - cam_y).abs() < 40 {
                log::info!(
                    "  vis tile {},{} type{} lvl{} sw{} sh{} fy{} fx{} sx{} sy{}",
                    d.x,
                    d.y,
                    d.liquid_type,
                    d.src_w,
                    d.src_h,
                    d.is_surface as i32,
                    d.src_y,
                    d.src_x,
                    d.offset_x,
                    d.offset_y
                );
            }
        }
    }
    // `Main.DrawLiquid(bg: true, ...)`: water is drawn before walls and tiles at
    // `Opacity` (usually 1.0), so the parallax background never shows through it.
    // S1-G-13 consumers: only the fused default draws it here — under the
    // gated path the backWaterTarget callback owns this pass
    // (`Main.RenderBackgroundWater`, `Main.cs:55183-55198` drives
    // `DrawWaters(isBackground: true)`), and the direct-screen block draws
    // no liquids at all (the composites carry them).
    // `Main.player[Main.myPlayer].lavaOpacity` (`LiquidRenderer.cs:651-653`).
    let lava_opacity = lava_opacity_override
        .unwrap_or_else(|| player.map(|p| p.frame_state.lava_opacity).unwrap_or(1.0));
    if tile_filter == TileFilter::All && !crate::env::no_liqback() {
        stats.liquids += draw_waters(
            r,
            world,
            lookups,
            atlas,
            light,
            style,
            anim_time,
            liquid_frames,
            &liquid_draws,
            LiquidPass::Background,
            water_style,
            liquid_alpha,
            lava_opacity,
            params.time_for_visuals,
            &*waterfall,
            Some(&area),
        );
    }
    // C0472 — park the single fused-frame liquid build for the later
    // per-frame `draw_foreground_water` call (`LiquidRenderer.PrepareDraw`
    // runs once per frame, `Main.cs:59100-59105`). The foreground call takes
    // it when the world/area/tick key matches and still drains the bubbles.
    if tile_filter == TileFilter::All {
        store_prepared_liquid(
            liquid_prepare_key(
                world,
                liquid_x0,
                liquid_y0,
                liquid_x1,
                liquid_y1,
                params.time_for_visuals,
            ),
            liquid_draws,
            bubble_cells,
        );
    }

    // `Main.DoDraw_Waterfalls`: vanilla draws falls after the non-solid tile pass
    // and before solid tiles. E6-10: the fused `All` path emits them between
    // the cell loops below; the gated DIRECT-SCREEN extras half emits them in
    // its tail AFTER `PostDrawTiles(false)` (foliage/vines) and BEFORE its
    // behind-tiles NPCs (c20875: C# `DoDraw_Tiles_NonSolid` `Main.cs:64998` →
    // `DoDraw_Waterfalls` `:64999` → `DoDraw_DrawNPCsBehindTiles` `:65011`).
    // Under a split tile half the falls stay in the scratch for that extras
    // push.

    // `DrawCachedNPCs(this.DrawCacheNPCsMoonMoon, behindTiles: true)`
    // (`Main.cs:64989`) - the Moon Lord core (398), its two hands (397) and
    // the head (396) are `hide = true` (`NPC.cs:14098/14116/14138`) and are
    // drawn here, BEFORE `DoDraw_WallsAndBlacks` (`:64990`), so the walls
    // and tiles cover them. The 401 leech blob is hidden but has no draw arm
    // and is absent from every cache (`Main.cs:38080-38146`).
    // a16-061: the fused `All` walk emits it here, before `draw_wall_layer_
    // with_sight`; the split-layer path's `ScreenExtras` block runs AFTER
    // the Wall/Tile2 composites, so `ScreenExtras` must NOT emit it — the
    // split path owns the once-per-frame emission in `layer_targets.rs`'s
    // `draw_direct_moon_moon` right before the Wall composite
    // (`Main.cs:64989-64990`, a13-090).
    if tile_filter == TileFilter::All {
        draw_phase("npcs_moon_moon");
        stats.quads += draw_npcs(
            r,
            npc_assets,
            npcs,
            light,
            style,
            anim_time,
            camera,
            zoom,
            screen,
            crate::render::entities::NpcDrawPass::MoonMoon,
            None,
            None,
            latest_filter_strength,
            Some(&*lookups),
            main_rand,
        );
    }

    // NPCs never ride this pass, so the party-hat context is None here.
    // The `npcs_behind_tiles` phase is emitted ONCE, at the C#
    // `DoDraw_DrawNPCsBehindTiles` site below (`Main.cs:63293/63298`,
    // `All | ScreenExtras`, between the tile composites); a second emission
    // here drew every behind-tiles NPC twice.
    // W4-d125: the HallowBoss draw's enrage/expert inputs (the world
    // statics + the player-buff expert mirror, the npc.rs convention).
    let empress_ctx = Some(crate::render::entities::EmpressDrawCtx {
        day_time: world.day_time,
        remix_world: world.seeds.contains(tr_core::seeds::SeedFlags::REMIX),
        good_world: world
            .seeds
            .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY),
        empress_rage_mode: world.empress_rage_mode,
        world_surface: world.world_surface,
        expert: player.map_or(false, |p| p.buffs.expert_mode),
        // `NPC.CanApplyHunterPotionEffects` = `PerspectivePlayer.detectCreature`
        // (`NPC.cs:92277-92280`): the Hunter-potion tint floor
        // (`:92370-92399`) needs the local player's buff-17 flag.
        hunter_active: player.is_some_and(|p| p.detect_creature),
    });
    // `Main.DrawWalls`: the whole wall layer is drawn before the tile layer.
    // Each frame is a 32x32 sprite placed 8 px up/left of the cell, so
    // neighbouring walls join without seams; drawing it interleaved with
    // tiles would let the overhang cut into tiles drawn earlier in the row.
    //
    // R-1 (fix/r1-walls): the loop body lives ONLY in `draw_wall_layer`. An
    // earlier merge re-inlined a second copy of the pass here, so the fused
    // path drew every wall twice (the inline copy AND this call); the panel
    // was also emitted in every split half. The `c5ec87f19` extraction had
    // exactly one dispatch — restore that shape.
    //
    // S1-G-13 consumers: the wallTarget callback (`Main.RenderWalls`,
    // `Main.cs:58081-58091`) drives the SAME pass; under a split tile half
    // it owns the pass, so the fused dispatch is gated to `All`.
    if tile_filter == TileFilter::All {
        draw_wall_layer_with_sight(
            r,
            world,
            lookups,
            atlas,
            light,
            style,
            anim_time,
            params.time_for_visuals,
            scratch.gfx_quality,
            area.first_tile_x,
            area.first_tile_y,
            area.last_tile_x,
            area.last_tile_y,
            show_invisible_blocks,
            params.disco,
            &mut stats,
            black_off,
            scratch.wall_anim_ticks,
            // A07-0259 / `DebugOptions.ShowUnbreakableWall` (`DebugOptions.cs:38`):
            // the debug chat toggle is unported; the shipped default is false.
            false,
        );
    }

    // W4-d127 — `Main.DrawWoF` (`Main.cs:39411-39436`): the wall's body
    // sweep + the Hungry rope leashes + the tongue chains. C# calls it ONCE
    // per frame — `DoDraw_WallsTilesNPCs` (`Main.cs:64992`), AFTER
    // `DoDraw_WallsAndBlacks` (`:64990`) and BEFORE `DrawBackGore` (`:64993`)
    // and the behind-non-solid NPC pass (`:64997`); the layer-target
    // callbacks (`RenderTiles`/`RenderTiles2`, `Main.cs:58938-58978`;
    // `RenderWallsAndBlacks`, `:59683-59694`) draw no WoF. The fused `All`
    // walk owns the seam inline; the split path's single emission lives in
    // `layer_targets.rs`'s `draw_direct_wof_back_gore` (after the Wall
    // composite, before the `ScreenBehindNonSolid` block), so the tile/wall
    // target passes never reach this block.
    if tile_filter == TileFilter::All {
        let sheets = crate::render::wof::WofSheets {
            body: npc_assets.wof_body,
            chain12: npc_assets.wof_chain12,
            chain4: npc_assets.wof_chain4,
        };
        let wof_ctx = crate::render::wof::WofDrawCtx {
            world,
            npcs,
            player,
            remote,
            frame_index: scratch.wof_draw_frame_index,
        };
        let (drew, body_drew) = crate::render::wof::draw_wof(
            r, &sheets, &wof_ctx, light, style, anim_time, camera, zoom, screen,
        );
        stats.quads += drew;
        // R-32: `Main.cs:39465` advances the mouth clock INSIDE
        // `DrawWOFBody`, after the `num4 > 12` early-out — so the tick rides
        // the body's early-out flag, never the summed tongue/rope quads.
        if body_drew {
            crate::render::wof::tick_wof_frame_index(
                &mut scratch.wof_draw_frame_index,
                game_paused,
            );
        }
    }
        let _ = latest_filter_strength;

    // W4-g12 doc-sweep: `Main.DrawGoreBehind` (`Main.cs:21842-21871`,
    // capture site `:56934-56940`) — the drip rows outside frames 7..=9
    // draw after the walls and BEFORE the behind-tiles NPCs, under the
    // tile layer. `Main.DrawBackGore` (`Main.cs:65133-65152`) is called once
    // per frame at `Main.cs:64993` inside `DoDraw_WallsTilesNPCs`; the layer
    // callbacks never call it, so the fused `All` walk owns the inline seam
    // and the split path's single emission lives in `layer_targets.rs`'s
    // `draw_direct_wof_back_gore`. The C# gate is the
    // `Main.drawBackGore` latch the front `DrawGore` walk sets (`:21885`);
    // `draw_behind`'s own walk gate is the same pool predicate, so the latch
    // needs no port state. These quads ride the G6-CACHED world range, so the
    // drip state rides the key (`WorldFrameKey::back_gore`, the waterfall
    // convention: 0 while no drip slot draws — ANALYSIS "The back gore pass
    // (W4-g12)").
    if tile_filter == TileFilter::All {
        stats.quads += crate::render::gore::draw_behind(
            gore, r, lookups, light, style, anim_time,
        );
    }

    // `Main.cs:64994-64995` (`DoDraw_WallsTilesNPCs`): `MoonlordDeathDrama.
    // DrawPieces` + `DrawExplosions` sit between `DrawBackGore` (`:64993`) and
    // `DrawCachedNPCs(DrawCacheNPCsBehindNonSolidTiles)` (`:64997`) — UNDER
    // both tile layers (`:64998` non-solid, `:65013` solid, `draw_3204`). The
    // fused `All` walk emits them inline; the split path emits them once in
    // the `ScreenBehindNonSolid` direct-screen block (after the Wall
    // composite and `layer_targets.rs`'s `draw_direct_wof_back_gore`, before
    // the behind-non-solid NPC pass and the Tile2 composite), matching the C#
    // order (`:64992-64997`). The capture path emits the drama at its own
    // seam (`capture_entities`, `Main.cs:56944-56945`).
    if let Some(state) = scene_state.filter(|_| {
        matches!(tile_filter, TileFilter::All | TileFilter::ScreenBehindNonSolid)
    }) {
        crate::render::screen_fx::draw_moonlord_pieces(
            r, lookups, light, style, anim_time, camera, zoom, screen, state,
        );
        crate::render::screen_fx::draw_moonlord_explosions(
            r, lookups, camera, zoom, screen, state,
        );
    }

    // `DrawCachedNPCs(this.DrawCacheNPCsBehindNonSolidTiles, behindTiles:
    // true)` (`Main.cs:63279`) - the Eternia Crystal (548, `hide = true`
    // `NPC.cs:16010`) is drawn after the walls and before the non-solid
    // tiles. The C# draw arg is `behindTiles: true`, so the black-out scan
    // applies. a13-layer-01-2: the direct-screen half is the dedicated
    // `ScreenBehindNonSolid` block, which `app/layer_targets.rs` pushes
    // ABOVE the Tile2 composite (the C# order, `Main.cs:64997` before
    // `:64998`); `ScreenExtras` no longer emits it. That same block owns the
    // `MoonlordDeathDrama` seam above (`:64994-64995`); `DrawWoF`/`DrawBackGore`
    // are the `layer_targets.rs` `draw_direct_wof_back_gore` batch before it.
    if matches!(
        tile_filter,
        TileFilter::All | TileFilter::ScreenBehindNonSolid
    ) {
        draw_phase("npcs_behind_non_solid");
        stats.quads += draw_npcs(
            r,
            npc_assets,
            npcs,
            light,
            style,
            anim_time,
            camera,
            zoom,
            screen,
            crate::render::entities::NpcDrawPass::BehindNonSolid,
            None,
            None,
            latest_filter_strength,
            Some(&*lookups),
            main_rand,
        );
    }
    // The split `ScreenBehindNonSolid` direct-screen block owns ONLY the
    // Moonlord drama + the behind-non-solid NPC pass above; it must stop
    // here — falling through would run the entity tail (`spawn_bone_arm_dust`
    // at :3848, `draw_npcs` Front, players, items) a second time in the same
    // frame (the `Screen` pass at `app/layer_targets.rs:316` owns it). C#
    // calls DrawNPCDirect once per matching NPC per frame (`Main.cs:22748-
    // 22869`), so a double tail would double-spawn bone-arm dust and
    // double-consume `Main.rand`.
    if tile_filter == TileFilter::ScreenBehindNonSolid {
        stats.instances = stats.quads;
        stats.draw_ms = t_total.elapsed().as_secs_f32() * 1000.0;
        return stats;
    }

    // S1-G-13 consumers: the direct-screen extras block (`ScreenExtras`)
    // owns the behind-tiles NPC pass at its `DoDraw_DrawNPCsBehindTiles`
    // site (`Main.cs:63293/63298` / `:65011`) — AFTER `DoDraw_Waterfalls`
    // (`:64999`) and AFTER `PostDrawTiles(false)`, so both are emitted in the
    // extras tail below (c20875); the fused `All` path runs the same pass
    // between its two solid-layer passes (below); the tile halves never draw
    // entities.
    // a13-draw-03-1: the Hunter Potion flips that slot to AFTER the solid
    // composite (`Main.cs:65014-65017`), which is the `Screen` entity-tail
    // pass below, so the extras half emits it only with `!detect_creature`.

    // `TileDrawing._vineRootsPositions` / the `TileCounterType.Vine` special
    // points (`TileDrawing.cs:120`, `:744-762`): rebuilt per draw in
    // row-major draw-area order, cleared like `ClearSpecialBlockCounts`
    // (`:390-395`).
    // C0473 — the per-call collections are taken from `DrawScratch` and
    // cleared (`Clear` + reuse, like the C# `_vineRootsPositions` /
    // `_reverseVineRootsPositions` / `_chestPositions` / `_specialTileX/Y`
    // fields) instead of allocating fresh containers on every draw_tiles
    // call; they are returned to the scratch at each exit below.
    let mut vine_roots: Vec<(i32, i32)> = std::mem::take(&mut scratch.walk_vine_roots);
    vine_roots.clear();
    let mut vine_roots_seen: std::collections::HashSet<(i32, i32)> =
        std::mem::take(&mut scratch.walk_vine_roots_seen);
    vine_roots_seen.clear();
    // a16-mv1-1: the deferred `DrawMultiTileVines` cells (`TileDrawing.cs:426`)
    // the hanging-object arm records here instead of drawing inline.
    let mut deferred_vines: Vec<VineCellDeferred> = std::mem::take(&mut scratch.walk_deferred_vines);
    deferred_vines.clear();
    // c20994-c20996: the deferred `DrawMultiTileGrass` (`:427`) and
    // `DrawGrass` (`:431`) buckets replayed at the same `PostDrawTiles(false)`
    // seam, after `DrawMultiTileVines`.
    let mut deferred_grass: Vec<MultiGrassCellDeferred> =
        std::mem::take(&mut scratch.walk_deferred_grass);
    deferred_grass.clear();
    let mut deferred_windy: Vec<WindyGrassCellDeferred> =
        std::mem::take(&mut scratch.walk_deferred_windy);
    deferred_windy.clear();
    // C0477: the deferred `DrawAnyDirectionalGrass` (`:432`) bucket.
    let mut deferred_any_directional: Vec<AnyDirectionalGrassCellDeferred> =
        std::mem::take(&mut scratch.walk_deferred_any_directional);
    deferred_any_directional.clear();
    // W4-g83: `TileDrawing._reverseVineRootsPositions` / the
    // `TileCounterType.ReverseVine` special points (`TileDrawing.cs:121`,
    // `:764-782`): the seaweed (549) roots, same per-draw rebuild + dedup as
    // the hanging vines (`ClearSpecialBlockCounts`, `:391`). The g31 union
    // folds this list into `SpecialPoints.buckets[ReverseVine]` at the
    // tile-pass wiring (docs/research/123-vine-wire-contract.md §1).
    let mut reverse_vine_roots: Vec<(i32, i32)> =
        std::mem::take(&mut scratch.walk_reverse_vine_roots);
    reverse_vine_roots.clear();
    let mut reverse_vine_roots_seen: std::collections::HashSet<(i32, i32)> =
        std::mem::take(&mut scratch.walk_reverse_vine_roots_seen);
    reverse_vine_roots_seen.clear();
    // W4-d58: `TileDrawing._chestPositions` (`TileDrawing.cs:96`,
    // `:4332-4334`) — the anchor → `Chest.FindChest` result cache, cleared
    // each draw (`ClearLegacyCachedDraws`, `:6736-6745`). The cached value is
    // the chest's lid frame (`None` = the `-1` miss), read through
    // `chest::chest_draw_frame`.
    let mut chest_positions: std::collections::HashMap<(i32, i32), Option<i32>> =
        std::mem::take(&mut scratch.walk_chest_positions);
    chest_positions.clear();
    // S1-G-13 consumers: the direct-screen blocks draw NO tile cells — the
    // tile targets own them, and re-walking the cells here would re-roll the
    // leaf RNG (`EmitTreeLeaves`) the tile halves already rolled. The cell
    // loop runs only for the fused default and the tile-target callbacks.
    let skip_cells = matches!(
        tile_filter,
        TileFilter::ScreenExtras | TileFilter::Screen | TileFilter::ScreenBehindNonSolid
    );
    // E6-10: the fused `All` path replays the C# order
    // `DoDraw_Tiles_NonSolid` → `DoDraw_Waterfalls` → `DoDraw_Tiles_Solid`
    // (`Main.cs:63280-63295`). The split halves already run in that order
    // through their own callbacks, so they keep a single pass. Each cell
    // body still executes exactly once; only the two half-passes' row
    // order changes to match the C#.
    let split_solid = tile_filter == TileFilter::All;
    let solid_passes: &[bool] = if split_solid { &[false, true] } else { &[false] };
    // `_specialTileX/_specialTileY[.._specialTilesCount]` (`TileDrawing.cs:98-
    // 102`): the legacy points `CacheSpecialDraws_Part1` registers while the
    // pass walks (`:4280-4287`). `ClearLegacyCachedDraws` zeroes the count at
    // every pass head (`:6621`); each `Draw(solidLayer)` tail drains it
    // (`DrawSpecialTilesLegacy`, `:741`).
    let mut legacy_specials: Vec<(i32, i32)> = std::mem::take(&mut scratch.walk_legacy_specials);
    legacy_specials.clear();
    // `Main.shimmerShine` (`Main.cs:2475`): persistent across frames and
    // rewritten to `(1.2, 1, 1.6)` by the Vector3 `Main.shine` when
    // `shimmerAlpha > 0` (`:22153-22158`, c20976).
    let mut shimmer_shine = scratch.shimmer_shine;
    for &pass_solid in solid_passes {
    // `TileDrawing.Draw` (`TileDrawing.cs:470-748`): a fresh `TileBatch`
    // pass — the C# guard counts only this pass's tile pushes, not the
    // world sprites the fused port queued before the tile walk.
    r.begin_tile_batch();
    legacy_specials.clear();
    for ty in y0..=y1 {
        if skip_cells {
            break;
        }
        let mut run_start = -1i32;
        let cy = ty / chunk;
        let row_base = ty as usize * width;
        for cx in (x0 / chunk)..=(x1 / chunk) {
            if !world.chunk_has(cx, cy) {
                stats.chunks_skipped += 1;
                if run_start >= 0 {
                    let sx = (cx * chunk).max(x0);
                    emit_dark_run(r, white, run_start, sx - 1, ty, &mut stats, black_off, tr_render::batch::LAYER_TILES);
                    run_start = -1;
                }
                continue;
            }
            let sx = (cx * chunk).max(x0);
            let ex = ((cx + 1) * chunk - 1).min(x1);
            for tx in sx..=ex {
                let tile = &world.tiles[row_base + tx as usize];
                let inactive = tile.flags & tr_core::tile::FLAG_INACTIVE != 0;
                let active = tile.active();
                // C0094/C0095 — `TileDrawing.Draw(solidLayer)`'s per-cell layer
                // test (`TileDrawing.cs:522-525`: `!tile.active() ||
                // IsTileDrawLayerSolid(type) != solidLayer → continue`) runs
                // before ANY per-cell work (light/vision/cell_light/tier/gate):
                // air costs nothing, and the fused `All` walk keeps each active
                // cell only in its own `solidLayer` pass. A skipped cell ends an
                // open dark run (`DrawBlackHelper.DrawBlack` restarts the strip
                // on any non-adjacent x, `DrawBlackHelper.cs:19-27`).
                let layer_solid = tile_draw_layer_solid(tile.kind);
                if cell_skipped_by_layer_solid(tile_filter, layer_solid, active, pass_solid) {
                    if run_start >= 0 {
                        emit_dark_run(r, white, run_start, tx - 1, ty, &mut stats, black_off, tr_render::batch::LAYER_TILES);
                        run_start = -1;
                    }
                    continue;
                }
                let raw_l = light.get(tx, ty);
                // J1-4 — `DrawSingleTile`'s Spelunker arm (`TileDrawing.cs:
                // 920-937`). The C# admits EVERY `Main.IsTileSpelunkable`
                // type (the 49-id `tileSpelunker` table, `Main.cs:9420-9467`,
                // plus the 185/186 frame windows, `:21783-21798`), not just
                // the orb family: ores/chests lift R→200 / G→170 (B
                // untouched) and consume `_rand.Next(60)` once per admitted
                // cell per unpaused frame. c20886: the lift is the byte-space
                // floor inside `vision_changer_light`, fed with the
                // brightness-applied `Lighting.GetColor` bytes
                // (`tile_light_bytes`), and lands BEFORE the actuation ghost
                // (`GetFinalLight :4380` applies `actColor` after) and the
                // emit battery (`:967`). The narrow W4-g85 `spelunker_family`
                // (12/639) is deliberately NOT used here — it dropped the
                // other 47 ids' highlight and their RNG draw.
                let spelunk = active
                    && player.is_some_and(|p| p.find_treasure)
                    && tr_render::animated_tiles::is_tile_spelunkable(
                        tile.kind,
                        tile.frame_x,
                        tile.frame_y,
                    );
                // `Tile.actColor` (`Tile.cs:272-290`) via
                // `TileDrawing.GetFinalLight` (`TileDrawing.cs:4380-4397`):
                // an actuated (inactive) tile draws ghosted — RGB × 0.4.
                // This is `drawData.finalColor` (`:1019`); the sliced arm
                // re-derives its own per-slice colour from the RAW
                // `drawData.tileLight` (`:3528`) instead. The ghost rides
                // `final_light` (`cell_light` below), never a pre-pass copy.
                // `CacheSpecialDraws_Part1`'s two TE-free legacy arms
                // (`TileDrawing.cs:4280-4287`): the 620 butterfly jar
                // (`frameX == 0 && frameY == 0`) and the 237 sun orb
                // (`frameX == 18 && frameY == 0`) register a
                // `_specialTileX/Y` point that `DrawSpecialTilesLegacy`
                // (`:8047`, the pass tail below) drains. Both sit ABOVE the
                // `skipDraw` early-out (`:4288-4291`), so an inactive cell
                // never reaches this point while a not-visible one still
                // registers — matching the C# order.
                if active
                    && tile_filter != TileFilter::Wall
                    // c20887/c20888: C# skips a wrong-layer cell at
                    // `TileDrawing.cs:522` BEFORE `DrawSingleTile` →
                    // `CacheSpecialDraws_Part1` (`:1001`), so the legacy point
                    // registers only in the pass its `IsTileDrawLayerSolid`
                    // half owns (a split Solid/NonSolid pass must not drain
                    // the 237/620 point twice).
                    && tile_filter.keeps_layer(layer_solid, active)
                    && crate::render::special_points::legacy_point(
                        tile.kind,
                        tile.frame_x,
                        tile.frame_y,
                    )
                    && legacy_specials.len() < crate::render::tile_draw_pass::MAX_SPECIALS_LEGACY
                {
                    legacy_specials.push((tx, ty));
                }
                // S1-G-13 consumers: the wallTarget callback's black half
                // (`TileFilter::Wall`, `RenderWallsAndBlacks` `Main.cs:58056-
                // 58067`) is a NO-OP in C#: `RenderBlacks` → `DrawBlack(
                // intoRenderTargets: true)` returns immediately while
                // `TileDrawingBase.DrawOwnBlacks` is true (`Main.cs:59569-
                // 59572`), and `DrawWalls` draws walls only (their own black,
                // `WallDrawing.cs:104-115`). c21004: the tile black is NOT
                // written into the wall target — `DrawSingleTile` emits it in
                // the tile target (`TileDrawing.cs:997-1000`, the per-cell
                // `tile_draw_gate` of the Solid/NonSolid halves), so this
                // pass draws no tile cells at all.
                if tile_filter == TileFilter::Wall {
                    continue;
                }
                // C0096 — read the cell's extras byte once (`World.extras_at`),
                // like the C# `Tile` bit fields (`Tile.cs:528-548`, `:718-721`),
                // instead of one `World.extras` HashMap probe per gate
                // (`fullbright_wall` / `invisible_block`).
                let extras = world.extras_at(row_base + tx as usize);
                let fullbright_wall = extras & EXTRAS_FULLBRIGHT_WALL != 0;
                let invisible_block = extras & EXTRAS_INVISIBLE_BLOCK != 0;
                // `DrawSingleTile`'s first gate (`TileDrawing.cs:872-875`):
                // a WET lily pad (active 518, liquid > 0) never draws in the
                // tile pass — `LiquidRenderer` redraws it under the water
                // quad via `Main.DrawTileInWater` (liquids.rs, W4-g12
                // render-sweep-2). Before GetTileDrawData, so no frame
                // data, no black quad, no dust either. Dry pads (liquid 0)
                // keep the normal path — the case-518 dry-float arm.
                if active && tile.kind == 518 && tile.liquid > 0 {
                    // The C# return precedes DrawBlack (`:988-990`): the
                    // cell emits NO tile black, so an open dark run must
                    // break here (a merged rect would paint over the pad
                    // the liquid pass draws). B02: the WALL black is the
                    // independent `DrawWalls` walk now, so nothing is pushed
                    // here.
                    if run_start >= 0 {
                        emit_dark_run(r, white, run_start, tx - 1, ty, &mut stats, black_off, tr_render::batch::LAYER_TILES);
                        run_start = -1;
                    }
                    continue;
                }
                // `TileDrawing.Draw`'s vine arm (`TileDrawing.cs:536-545`):
                // a `VineThreads` cell never draws through `DrawSingleTile`
                // — the crawl registers the strip's root as a special point
                // and `PostDrawTiles` draws the whole strip after the trees
                // (`DrawVines`, `:429`, S1-G-1). The root list is rebuilt in
                // draw-area row-major order, deduplicated like
                // `_vineRootsPositions` (`:757-760`). The crawl runs for
                // every active vine cell regardless of light (the C#
                // switch precedes any draw/black test); the dark-cell merge
                // below still covers unlit vine cells exactly as before.
                let vine_cell = active && crate::render::vines::is_vine_thread(tile.kind);
                if vine_cell {
                    crate::render::vines::collect_vine_root(
                        world,
                        tx,
                        ty,
                        &mut vine_roots_seen,
                        &mut vine_roots,
                    );
                }
                // W4-g83: the switch's `case 549` arm (`TileDrawing.cs:546-
                // 548`) — `CrawlToBottomOfReverseVineAndAddSpecialPoint`
                // registers the rising strip's root and `continue`s, exactly
                // like the vine arm above. Same position: before any
                // light/draw gate, regardless of cell light.
                let reverse_vine_cell =
                    active && crate::render::vines::is_reverse_vine_thread(tile.kind);
                if reverse_vine_cell {
                    crate::render::vines::collect_reverse_vine_root(
                        world,
                        tx,
                        ty,
                        &mut reverse_vine_roots_seen,
                        &mut reverse_vine_roots,
                    );
                }
                // c20894: the C# switch `continue`s the vine threads and the
                // 549 seaweed (`TileDrawing.cs:541-553`) BEFORE `DrawSingleTile`
                // — the cell never runs the drawdata dispatch, the vision dust
                // / `DrawTiles_EmitParticles` chain or `DrawBlack` (no tile
                // black is registered for a vine cell). Flush an open dark
                // strip and skip; `DrawVines`/`DrawReverseVines` draw the
                // strip in `PostDrawTiles`.
                if vine_cell || reverse_vine_cell {
                    if run_start >= 0 {
                        emit_dark_run(r, white, run_start, tx - 1, ty, &mut stats, black_off, tr_render::batch::LAYER_TILES);
                        run_start = -1;
                    }
                    continue;
                }
                let is_tree = active && tree::is_tree(tile.kind);
                let marker = if is_tree {
                    tree::TreePart::marker(tile.frame_x, tile.frame_y)
                } else {
                    None
                };
                // a16-t03-1: `Main.remixWorld` (`Main.cs:1234`) — the REMIX
                // seed bit (`tr_core::seeds::SeedFlags::REMIX`). Hoisted above
                // the `GetTileDrawData` probe because the 83 herb sheet swap
                // reads it (`WorldGen.cs:66800`: `if (Main.remixWorld) ...
                // flag = y < num;` inside `IsAlchemyPlantHarvestable`), not
                // only the vision/emit arms below.
                let remix_world = world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);

                // `GetTileDrawData`: per-type sprite size/top/flip/frame data
                // (torches 20x20 with `tileTop 4`, plants 20 px, herbs,
                // candles, palms, frame strides...). `tile_frame` is
                // `Main.tileFrame[kind]` (`TileDrawing.cs:4533`), fed from
                // the wired animator (S1-G-1f, `drawdata_anim.rs`).
                let (dd, glow) = if active && marker.is_none() && !is_tree {
                    // J2-3: case 4's probe is the FULL `WorldGen.SolidTile(x,
                    // y - 1)` (`WorldGen.cs:70111-70132`) — active + solid +
                    // not-solid-top + not-half-brick + slope 0 + not-inactive,
                    // null-true. The previous three-clause subset lifted a
                    // torch under a half-brick/slope/actuated block.
                    // C0956 — C# probes `WorldGen.SolidTile(x, y - 1)` only
                    // inside `GetTileDrawData`'s `case 4` (`TileDrawing.cs:
                    // 4729-4736`); every other kind ignores the argument, so
                    // skip the world probe for them.
                    let solid_above = tile.kind == 4
                        && crate::drawdata_cases_a::solid_tile(world, tx, ty - 1);
                    // The animator arrays are `[TileID.Count]`
                    // (`Main.cs:66976-66977`); an out-of-range kind keeps the
                    // vanilla t=0 row (the `solid` probe below bounds-checks
                    // the same way).
                    let anim_row = if (tile.kind as usize) < td::TILE_COUNT {
                        tile_anim.animation_row(tile.kind)
                    } else {
                        0
                    };
                    let anim_counter = if (tile.kind as usize) < td::TILE_COUNT {
                        tile_anim.tile_frame_counter[tile.kind as usize]
                    } else {
                        0
                    };
                    let mut dd = tr_core::drawdata::draw_data(
                        tile.kind,
                        tx,
                        ty,
                        tile.frame_x,
                        tile.frame_y,
                        anim_row,
                        solid_above,
                    );
                    // The world-probing frame corrections C# applies in
                    // `GetTileDrawData` (palm biome row 323, dye plants 227)
                    // and `DrawSingleTile` (cactus 80, cog 272).
                    // The 83 herb-maturity probe reads `world.day_time`/
                    // `world.time`/`world.blood_moon`/`world.moon_phase`
                    // internally (`IsAlchemyPlantHarvestable`); the WeatherCtx
                    // carries the live rain/clouds and the REMIX seed bit
                    // (`Main.remixWorld`, hoisted above as `remix_world`).
                    let herb_wx = tr_core::growth::WeatherCtx {
                        raining: params.raining,
                        cloud_alpha: rain_cloud_alpha,
                        remix_world,
                    };
                    dd.apply_world_corrections(
                        world,
                        tile.kind,
                        tx,
                        ty,
                        tile.frame_x,
                        tile.frame_y,
                        anim_row,
                        &herb_wx,
                    );
                    // S1-F-9 slice B: the engine-driven special-tile cases
                    // (wind, the player, the party, pressed plates, echo
                    // sight, the clock) applied onto the static table's
                    // output — the delegated dispatch arm of
                    // `GetTileDrawData` (`drawdata_cases_b.rs`). The C#
                    // FIRST switch runs before the second (glow) switch;
                    // slice A's 518/529/530/441/468 ids are deduped out of
                    // slice B (A owns them), so the two passes are disjoint.
                    if let Some(cased) =
                        crate::drawdata_cases_b::case_draw_data_with_temporary_animations(
                            tile.kind,
                            tx,
                            ty,
                            tile.frame_x,
                            tile.frame_y,
                            anim_row,
                            anim_counter,
                            dd,
                            &case_env,
                            Some(temporary_animations),
                        )
                    {
                        dd = cased;
                    }
                    // S1-F-9d slice A: the delegated static-case pass —
                    // LilyPad's liquid float (518), the oasis/sea-oats
                    // biome rows (530/529) and the SECOND GetTileDrawData
                    // switch's frame/top maths + glow pick
                    // (TileDrawing.cs:6049-6507), applied after the main
                    // switch like the C#. TILE-DRAW-2 (W4-f15): the glow
                    // record is BOUND — `render/tile_glow.rs` draws it at
                    // the C# glow-bind site (:1343-1403) after the cell
                    // sprite + flames. The cell light converts to XNA
                    // bytes (alpha 255, the `Lighting.GetColor` colour has
                    // no alpha); the UI text pulse and disco colours ride
                    // `LightParams`. martianLight is the LIVE bounce
                    // (W4-g12 doc-sweep: `Main.cs:17145` ticks it
                    // unconditionally; the old "0 outside the event"
                    // reading was wrong).
                    // c20895: C# `GetTileDrawData`'s `color` is
                    // `Lighting.GetColor(x, y)` (`TileDrawing.cs:4579`) —
                    // `raw × GlobalBrightness × 255` truncated
                    // (`Lighting.cs:230-233`), which the 637/638 glow tints
                    // lerp against. Build the XNA bytes in that brightness-
                    // applied space (`tile_light_bytes`), not from the raw map.
                    let cell = tr_render::quality_light::tile_light_bytes(raw_l, style.brightness);
                    let cell_bytes = [cell[0], cell[1], cell[2], 255];
                    // W4-f14: the census furniture post-pass — the C#
                    // FIRST GetTileDrawData switch's four cage case groups
                    // (TileDrawing.cs:5737-6012: big 5737-5863, small
                    // 5864-5945, water/jellyfish 5946-6012), at the FIRST
                    // switch's tail position: AFTER the static table + slice
                    // B's delegated first-switch cases, and BEFORE slice A's
                    // SECOND switch (`:6049-6507`) — the 568/569/570/580
                    // glow rects read `tileFrameY + addFrY` POST-cage
                    // (`:6196-6214`), so the rewrite must land before
                    // `apply_cases_a` builds them, and before the source-rect
                    // resolve (`:1016`'s rectangle reads addFrX/addFrY). The
                    // cage half REPLACES the static cage arms (top 2 + the
                    // `Main.*CageFrame[row, idx] * stride` rewrite); the
                    // `Main.critterCage = true` side effect (`:5780`/`:5889`/
                    // `:5946-6012`) gates the animator tick. This is the ONLY
                    // cage rewrite site: `furniture_post_pass` calls
                    // `cage_draw_data` once (a16-183). The chest rewrite
                    // lives once at the `CacheSpecialDraws_Part2` position
                    // (`:1002`, W4-d58's block below).
                    if tr_core::drawdata_furniture::is_cage_kind(tile.kind) {
                        cage_anim.critter_cage = true; // TileDrawing.cs:5780 etc.
                        tr_core::drawdata_furniture::furniture_post_pass(
                            tile.kind,
                            tx,
                            ty,
                            tile.frame_x,
                            tile.frame_y,
                            tr_core::drawdata_furniture::CAGE_FRAMES,
                            |table, row, idx| cage_anim.frame_of(table, row, idx),
                            &mut dd,
                        );
                    }
                    let mut glow = crate::drawdata_cases_a::apply_cases_a(
                        &mut dd,
                        world,
                        tile,
                        tx,
                        ty,
                        cell_bytes,
                        params.mouse_text_color,
                        martian_light,
                        params.disco,
                        anim_row,
                    );
                    // W4-d58: `CacheSpecialDraws_Part2`'s BasicChest block
                    // (`TileDrawing.cs:4289-4330`), which `DrawSingleTile`
                    // runs AFTER `GetTileDrawData` + both switches (`:993`)
                    // and BEFORE the source rectangle (`:1016`). The lid
                    // frame comes from the store through the per-draw
                    // `_chestPositions` cache; `tr_render::chest_frame_adjust`
                    // owns the +0/38/76 row maths + the bottom-row 18 px
                    // clamp. The golden-style glow rect (`:4326-4329`) is
                    // applied onto the second switch's glow record after the
                    // clamp (the `:4361` overwrite over the `case 21/467`
                    // arm's pre-clamp rect). Read-only — no sim RNG on the
                    // draw side.
                    if tr_core::drawdata_furniture::is_basic_chest(tile.kind) {
                        let lid = crate::chest::chest_draw_frame(
                            chests,
                            &mut chest_positions,
                            tx,
                            ty,
                            tile.frame_x,
                            tile.frame_y,
                        );
                        let adj = tr_render::chest_frame_adjust(
                            tile.kind,
                            tile.frame_x,
                            tile.frame_y,
                            dd.width as i16,
                            dd.height as i16,
                            lid,
                        );
                        dd.add_fr_x = adj.add_fr_x;
                        dd.add_fr_y = adj.add_fr_y;
                        if let Some(h) = adj.height_override {
                            dd.height = h as u16;
                        }
                        // `TileDrawing.cs:4361`: the chest block OVERWRITES the
                        // `case 21/467` glow rect (`:6276-6293`, built before
                        // this block) with the 18-clamped one — the height
                        // AFTER the clamp above. 467 sets no rect (`:4359`
                        // gates on `typeCache == 21`), so `glow_src` is None
                        // and the second switch's rect stays.
                        if let Some(src) = adj.glow_src {
                            if let Some(g) = glow.as_mut() {
                                g.src = [
                                    src[0] as i16,
                                    src[1] as i16,
                                    src[2] as i16,
                                    src[3] as i16,
                                ];
                            }
                        }
                    }
                    // c32162/c32163: `CacheSpecialDraws_Part2`'s
                    // `typeCache == 378` training-dummy branch
                    // (`TileDrawing.cs:4364-4391`): anchor the dummy cell,
                    // resolve its TETrainingDummy there, and when it is tied
                    // to an NPC (`npc != -1`) set
                    // `addFrY = (frame.Y / 55) * 54` — the port's `Npc::frame`
                    // is that NPC sheet row. Read-only — no RNG on the draw
                    // side.
                    if tile.kind == 378 {
                        let key = tr_render::training_dummy_anchor(
                            tx,
                            ty,
                            tile.frame_x,
                            tile.frame_y,
                        );
                        let npc_row = world
                            .tile_entities
                            .get_at(key.0 as i16, key.1 as i16)
                            .and_then(|e| match (&e.kind, &e.data) {
                                (
                                    tr_core::tile_entities::TeKind::TrainingDummy,
                                    tr_core::tile_entities::TeData::Dummy(npc),
                                ) if *npc != -1 => {
                                    npcs.get(*npc as usize).map(|n| n.frame as i32)
                                }
                                _ => None,
                            });
                        dd.add_fr_y = tr_render::training_dummy_adjust(tile.frame_y, npc_row);
                    }
                    (dd, glow)
                } else if is_tree && marker.is_none() {
                    // c5243: C# runs `GetTileDrawData` for EVERY active cell,
                    // tree kinds included - the `Draw` switch has no tree
                    // `continue` (`TileDrawing.cs:539-729`), the first
                    // switch's tree arm sets 20x20 (`:4696-4716`) and the
                    // second switch gives ash-tree 634 its `GlowMask[315]`
                    // (`:6181-6185`). The dedicated trunk arm below still
                    // draws the 20x20 sprite; this restores the 20x20 metrics
                    // and the glow record the `!is_tree` gate dropped.
                    let anim_row = if (tile.kind as usize) < td::TILE_COUNT {
                        tile_anim.animation_row(tile.kind)
                    } else {
                        0
                    };
                    let cell = tr_render::quality_light::tile_light_bytes(raw_l, style.brightness);
                    let cell_bytes = [cell[0], cell[1], cell[2], 255];
                    let pass = crate::drawdata_cases_a::glow_switch(
                        tile.kind,
                        tile.frame_x as i32,
                        tile.frame_y as i32,
                        0,
                        anim_row * 38,
                        20,
                        20,
                        0,
                        cell_bytes,
                        params.mouse_text_color,
                        martian_light,
                        params.disco,
                        anim_row * 36,
                    );
                    let glow = pass.glow;
                    let mut dd = tr_core::drawdata::TileDrawData::default();
                    dd.width = 20;
                    dd.height = 20;
                    pass.apply(&mut dd);
                    (dd, glow)
                } else {
                    (tr_core::drawdata::TileDrawData::default(), None)
                };

                // `Main.critterCage = true` (`TileDrawing.cs:5780`/`:5889`/
                // `:5946-6012`): every drawn cage cell raises the proximity
                // flag that gates `AnimateTiles_CritterCages`. The port's
                // single row-major pass raises it here for ANY cage kind;
                // the caller reads it back after the pass and the animator
                // consumes it on the next tick (the C# clears it at the
                // non-solid pass head, `:474`).
                if active && tr_core::drawdata_furniture::is_cage_kind(tile.kind) {
                    *critter_cage = true;
                }

                // B19 — `TileDrawing.cs:688-694`: the five liquid-drip kinds
                // (`373/374/375/461/709`) `EmitLiquidDrops` then `continue`:
                // they never draw a sprite. The emission runs in
                // `foliage::emit_liquid_drops_area` at the shared draw site.
                if active && matches!(tile.kind, 373 | 374 | 375 | 461 | 709) {
                    // The C# switch `continue` (`TileDrawing.cs:693-699`)
                    // precedes DrawSingleTile/DrawBlack, so an open dark run
                    // ends at the drip cell (never merged across it).
                    if run_start >= 0 {
                        emit_dark_run(r, white, run_start, tx - 1, ty, &mut stats, black_off, tr_render::batch::LAYER_TILES);
                        run_start = -1;
                    }
                    continue;
                }

                // Resolve the drawn tile frame once; reused for opacity and drawing.
                let mut tile_frame = None;
                if active && marker.is_none() {
                    let trunk_offset = if is_tree && tile.frame_x >= 0 && tile.frame_y >= 0 {
                        // `GetTileDrawData` case 5's biome sheet section
                        // (TileDrawing.cs:4645-4649) via the GetTreeBiome
                        // probe; variant trunks keep their own sheets.
                        tree::trunk_sheet_offset_at(
                            world,
                            tx,
                            ty,
                            tile.kind,
                            tile.frame_x,
                            tile.frame_y,
                        ) as i16
                    } else {
                        0
                    };
                    tile_frame = resolve_tile_frame(
                        lookups,
                        atlas,
                        is_tree,
                        trunk_offset,
                        // `case 83`'s `GetTileDrawTexture` re-pick
                        // (TileDrawing.cs:1149-1151 → :1450-1455): the
                        // harvestable herb draws the mature sheet 84.
                        dd.sheet_kind_override.unwrap_or(tile.kind),
                        tile.frame_x,
                        tile.frame_y,
                        &dd,
                    );
                }
                // J1-4 — `DrawSingleTile`'s vision-changer chain
                // (`TileDrawing.cs:897-963`): Danger Sense (buff 111) lifts a
                // dangerous cell to R>=255 / G,B>=50 + the `Next(30)` dust 60;
                // Biome Sight (buff 343) lifts the sight colour + `Next(480)`
                // dust 267. The Spelunker leg above is the third arm of the
                // same chain and uses the SAME canonical `IsTileSpelunkable`
                // set (`:920-937`), so its floor and its `Next(60)` draw both
                // land on the full 49-id table. The floors are per-channel
                // maxima, so the earlier pre-lift composes exactly with
                // `vision_changer_light`; the dust rolls run in C# order
                // (danger :911 → spelunker :930 → biome :955) on the one
                // persistent `tile_draw_rand` (`TileDrawing._rand`, a07-0008).
                // a16-t03-1: `remix_world` is the hoisted seed bit above.
                // c20896: `TileDrawing.Draw`'s switch (`:539-728`) `continue`s
                // a special-point kind (vine threads, MultiTileVine/Grass, 27,
                // 184 and the ShouldSwayInWind grass) BEFORE `DrawSingleTile`,
                // so none of the DrawSingleTile-only chain below (vision dust
                // rolls, EmitParticles battery, `flag`/DrawBlack gate) runs for
                // it — only its own special branch's `_rand.Next(4)`.
                let windy_grass =
                    should_sway_in_wind(wind.sway_enabled, tile.kind, tile.frame_x);
                let skip_single =
                    active && draw_skips_single_tile(tile.kind, tile.frame_x, windy_grass);
                let danger = !skip_single
                    && active
                    && player.is_some_and(|p| p.danger_sense)
                    && tr_render::animated_tiles::is_tile_dangerous(
                        tile.kind,
                        tile.frame_x,
                        tile.slope(),
                        inactive,
                        player.is_some_and(|p| p.ice_skates()),
                        player.is_some_and(|p| p.fire_walk),
                        world.seeds.contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY),
                        world.seeds.contains(tr_core::seeds::SeedFlags::DONT_STARVE),
                    );
                let sight_color = if !skip_single && active && player.is_some_and(|p| p.biome_sight) {
                    tr_render::animated_tiles::is_tile_biome_sightable(tile.kind, remix_world)
                } else {
                    None
                };
                // a16-t02-2: `_isActiveAndNotPaused = FocusHelper.
                // AllowTileDrawingToEmitEffects` (`TileDrawing.cs:474`) =
                // `!WorldUpdateStepper.DrawnThisUpdate` (`FocusHelper.cs:27`);
                // it rides the `emit_effects` input, not `Main.gamePaused`
                // (pausing flips it, but so does a second draw in one update).
                let active_and_not_paused = emit_effects;
                let danger_hit = danger
                    && active_and_not_paused
                    && tile_draw_rand.next_max(tr_render::animated_tiles::DANGER_DUST_GATE) == 0;
                let spelunker_hit = spelunk
                    && !skip_single
                    && active_and_not_paused
                    && tile_draw_rand.next_max(tr_render::animated_tiles::SPELUNKER_DUST_GATE) == 0;
                let biome_hit = sight_color.is_some()
                    && active_and_not_paused
                    && tile_draw_rand.next_max(tr_render::animated_tiles::BIOME_DUST_GATE) == 0;
                let vision = if skip_single {
                    // c20896: the cell never enters DrawSingleTile — no vision
                    // chain (and no `_rand` roll); its special branch draws
                    // from the plain cell light.
                    tr_render::animated_tiles::VisionLight {
                        light: [
                            (raw_l[0] * 255.0).min(255.0) as u8,
                            (raw_l[1] * 255.0).min(255.0) as u8,
                            (raw_l[2] * 255.0).min(255.0) as u8,
                            255,
                        ],
                        dust: [None, None, None],
                    }
                } else {
                    // c20886: C# quantises `Lighting.GetColor` (raw ×
                    // GlobalBrightness × 255, truncated — `Lighting.cs:230-233`)
                    // BEFORE the vision floors (`TileDrawing.cs:879` →
                    // `:897-963`), and `GetFinalLight` multiplies only the
                    // white tint so the floored bytes draw verbatim. Feed the
                    // brightness-applied bytes here; `cell_in` below converts
                    // back to the raw space `cell_light` expects (its
                    // `style.shade` re-applies the single ×brightness).
                    let vision_in =
                        tr_render::quality_light::tile_light_bytes(raw_l, style.brightness);
                    tr_render::animated_tiles::vision_changer_light(
                        [vision_in[0], vision_in[1], vision_in[2], 255],
                        danger,
                        spelunk,
                        sight_color,
                        active_and_not_paused,
                        true,
                        danger_hit,
                        spelunker_hit,
                        biome_hit,
                    )
                };
                // The `Dust.NewDust` requests (`:913`/`:932`/`:957`), in the
                // chain's source order, on `Main.rand` (`main_rand`).
                for d in vision.dust.into_iter().flatten() {
                    let pos = Vec2::new((tx * 16) as f32, (ty * 16) as f32);
                    let color = match d.color {
                        Some(c) => tr_core::particles::Color::new(c[0], c[1], c[2], 255),
                        None => tr_core::particles::Color::default(),
                    };
                    let n = dust.new_dust(
                        main_rand,
                        orb_ctx,
                        world,
                        pos,
                        16,
                        16,
                        d.dust_type,
                        0.0,
                        0.0,
                        d.alpha,
                        color,
                        d.scale,
                    );
                    let slot = dust.slot_mut(n);
                    slot.fade_in = if d.fade_in { 1.0 } else { 0.0 };
                    slot.velocity *= d.velocity_scale;
                    slot.no_light = d.no_light;
                    slot.no_gravity = d.no_gravity;
                    slot.no_light_emittance = d.no_light_emittance;
                }
                // J1-3 — `DrawTiles_GetLightOverride` (`TileDrawing.cs:969`,
                // `:6747-6812`): the type rewrites AFTER the vision floors and
                // BEFORE the `flag` test. `fullbrightBlock()` (Illuminant
                // coating) / 541 / 631 / the 19 row-48 platform draw White;
                // the herb and cracked-brick pulses ride the UI text clock.
                let eff_frame_x = dd.frame_x_override.unwrap_or(tile.frame_x);
                let eff_frame_y = dd.frame_y_override.unwrap_or(tile.frame_y);
                let herb_harvestable = tile.kind == 83
                    && tr_core::growth::is_alchemy_plant_harvestable(
                        world,
                        eff_frame_x as i32 / 18,
                        ty,
                        &tr_core::growth::WeatherCtx {
                            raining: params.raining,
                            cloud_alpha: rain_cloud_alpha,
                            remix_world,
                        },
                    );
                // FIX c20971-c20975: `cell_light` takes the C#
                // `Lighting.GetColor` brightness-applied byte Colour (the
                // vision-floored `vision.light`, or the plain GetColor bytes
                // for a `skip_single` cell) and evaluates every
                // `DrawTiles_GetLightOverride`/`GetFinalLight` arm in that
                // byte space, exactly like `TileDrawing.cs:978`/`:1028`.
                let br = if style.brightness > 0.0 { style.brightness } else { 1.0 };
                let cell_in = if skip_single {
                    let c = tr_render::quality_light::tile_light_bytes(raw_l, style.brightness);
                    [c[0], c[1], c[2], 255]
                } else {
                    vision.light
                };
                let (override_bytes, raw_light_bytes, l) = cell_light(
                    tile.kind,
                    eff_frame_x,
                    eff_frame_y,
                    tile.fullbright_block(),
                    cell_in,
                    params.mouse_text_color,
                    params.global_time,
                    herb_harvestable,
                    inactive,
                    shimmer_alpha,
                    style.brightness,
                    shimmer_shine,
                );
                // C0475 — `tile_light_tier_bytes` is consumed only by the
                // sliced-block arm (`push_sliced`); it is computed lazily
                // there instead of for every active cell.
                // tile_draw_particles_498 — `DrawSingleTile`'s
                // `DrawTiles_EmitParticles` entry (`TileDrawing.cs:965-968`),
                // now for EVERY drawn tile, not the orb-family subset. The C#
                // gate is `_isActiveAndNotPaused && (!Lighting.UpdateEveryFrame
                // || new FastRandom(Main.TileFrameSeed).WithModifier(x,y)
                // .Next(4) == 0)` — it is KIND-FREE, so the whole battery
                // (`:6688-7547`) rolls its `_rand` gates once per drawn tile.
                // The C# slot is BEFORE the visibility/black gates (`:975-991`):
                // a fully dark cell still runs the battery (the ambient arm has
                // no light test; the shine arm's dark return is inside the
                // body). The entry quarter-roll is a fresh per-tile FastRandom
                // derivation (no stream state); the arm gates ride
                // `tile_draw_rand` (C# `_rand`, a07-0008) and the
                // NewDust/NewGore internals ride `main_rand` (Main.rand).
                if !skip_single
                    && active
                    && crate::render::orb_draw::emit_entry_gate(
                        // a16-t02-2: `FocusHelper.AllowTileDrawingToEmitEffects`
                        // (`TileDrawing.cs:474`), not `Main.gamePaused`.
                        emit_effects,
                        // `Lighting.UpdateEveryFrame` (`Lighting.cs:77-87`):
                        // `!RenderTargetsRequired && !NotRetro` — the same
                        // `draw_to_screen` predicate as the draw-area gate
                        // above (A07-0118: Retro/Trippy at zoom <= 1 only;
                        // zoom > 1 keeps the targets so the entry gate is
                        // false and every tile emits).
                        draw_to_screen,
                        tr_core::flame::tile_frame_seed_at(anim_time),
                        tx,
                        ty,
                    )
                {
                    // The battery receives `drawData.tileLight` (`:967`) —
                    // the vision-adjust / override byte colour (`vision.light`,
                    // brightness-applied, c20886), NOT the raw map colour.
                    let light_bytes = tr_core::particles::Color::new(
                        vision.light[0],
                        vision.light[1],
                        vision.light[2],
                        255,
                    );
                    // The `Main` statics the body reads (`EmitCtx`). Per-tile
                    // because `tile_frame_anim` is `Main.tileFrame[type]`; the
                    // `shop`-style record falls back to 0 luck with no player
                    // (the C# `Main.player[Main.myPlayer]` always exists).
                    let emit_ctx = crate::tile_draw_particles::EmitCtx {
                        wind: wind.speed_current,
                        time_for_visual_effects: params.time_for_visuals,
                        leaf_frequency: tr_core::wind::leaf_frequency(wind.speed_current),
                        luck: player.map_or(0.0, |p| p.luck()),
                        shimmer_alpha,
                        // c20904: `Main.tileFrame[type]` is a `[TileID.Count]`
                        // array; an out-of-range kind keeps 0 like the guarded
                        // `anim_row` above.
                        tile_frame_anim: if (tile.kind as usize) < td::TILE_COUNT {
                            tile_anim.animation_row(tile.kind)
                        } else {
                            0
                        },
                        disco: params.disco,
                        should_show_invisible_blocks: show_invisible_blocks,
                        weather: tr_core::growth::WeatherCtx {
                            raining: params.raining,
                            cloud_alpha: rain_cloud_alpha,
                            remix_world,
                        },
                    };
                    let mut emit_out = crate::tile_draw_particles::EmitOut::default();
                    crate::tile_draw_particles::draw_tiles_emit_particles(
                        world,
                        tx,
                        ty,
                        tile,
                        eff_frame_x as i32,
                        eff_frame_y as i32,
                        light_bytes,
                        &emit_ctx,
                        tile_draw_rand,
                        main_rand,
                        dust,
                        orb_ctx,
                        gore,
                        &wind.wind_grid,
                        &mut emit_out,
                    );
                    // Drain `EmitOut` (`ParticleOrchestrator.RequestParticleSpawn`
                    // → `SpawnParticlesDirect`, SYNCHRONOUS — ParticleOrchestrator.cs
                    // :52-59, so the emitter internals roll the pass stream at
                    // request time). The four kinds the draw path emits —
                    // PooFly (31), RainbowBoulder2 (48), RainbowBoulder3 (49)
                    // and NatureFly (53) — each have a ported body in the
                    // router (`orch_dust` / `orch_dust_boulder`, c20905); the
                    // renderer-only particle requests consume their C# draws.
                    // The draw path emits only PooFly 31 / RainbowBoulder2 48 /
                    // RainbowBoulder3 49 / NatureFly 53; none of those bodies
                    // reads `WorldGen.genRand`, so the `gen_rng` slot stays a
                    // throwaway clone (C# `WorldGen.genRand == Main.rand`,
                    // `WorldGen.cs:4349`; the shared stream is `main_rand`).
                    let players = [player];
                    for req in emit_out.particles.drain(..) {
                        let settings = crate::orchestrator_dust::OrchestraSettings {
                            position: req.position,
                            movement: req.movement,
                            info: 0,
                            invoker: 0,
                        };
                        crate::orchestrator_dust::spawn_orchestra(
                            req.kind,
                            &settings,
                            main_rand,
                            params.disco,
                            dust,
                            gore,
                            orb_ctx,
                            world,
                            &players[..],
                            // The draw path emits only PooFly 31 / RainbowBoulder2
                            // 48 / RainbowBoulder3 49 / NatureFly 53 — never
                            // StormLightning (61), the sole `Main.NewLightning`
                            // consumer; `Main.FlashyEffectsWorld` defaults true
                            // (`Main.cs:66576`).
                            true,
                            shimmer_alpha,
                            None,
                        );
                    }
                    // `emit_out.rubble_dust` is the deferred
                    // `WorldGen.KillTile_MakeTileDust` body (`TileDrawing.cs:
                    // 7073-7083`): the gate's `_rand` draws already landed
                    // inside the battery, so this replay is the `count` spawn
                    // bodies IN ORDER, each with the post-spawn
                    // `position.Y += 8` / `velocity *= 0.1` and the surface
                    // `scale -= 0.3` cut. The body's own `Main.rand` /
                    // `genRand` draws ride the same seam the orb requests
                    // above use; the pool's sentinel slot (`Main.dust[6000]`,
                    // `Main.cs:1716` `new Dust[6001]`) absorbs the writes the
                    // C# also makes when the pool is full.
                    if let Some(plan) = emit_out.rubble_dust {
                        for _ in 0..plan.count {
                            // `WorldGen.KillTile_MakeTileDust` draws the SHARED
                            // `WorldGen.genRand` == `Main.rand` stream
                            // (`WorldGen.cs:4349`): route both the genRand
                            // ladder draws and the dust spawns through the one
                            // `main_rand` stream (A07-0004) instead of a
                            // throwaway clone.
                            let idx =
                                tr_core::worldgen_dust_tile::kill_tile_make_tile_dust_shared(
                                    tx,
                                    ty,
                                    tile,
                                    (params.disco[0], params.disco[1], params.disco[2]),
                                    main_rand,
                                    dust,
                                    orb_ctx,
                                    world,
                                );
                            let d = dust.slot_mut(idx);
                            d.position.y += 8.0;
                            d.velocity *= 0.1;
                            if plan.small {
                                d.scale -= 0.3;
                            }
                        }
                    }
                }
                // `DrawTile_LiquidBehindTile` (`TileDrawing.cs:526-530`): C#
                // runs it right after the active/layer test in the solid-layer
                // pass — BEFORE the classification switch (`:539-727`) and
                // `DrawSingleTile`'s `!flag`/black return (`:1023-1026`) — so
                // every active solid-draw-layer cell standing in liquid gets
                // the water mask behind its open half regardless of light
                // (dark cells, echo-hidden cells). The helper's own gates
                // (`:3890`, `liquids.rs` `liquid_behind_refused`) own the
                // no-ops: non-solid kinds (518 wet, drip 373-375/461/709, vine
                // threads) reject themselves there, so the 518/drip/vine
                // early-continues above have no extra effect.
                if active && layer_solid {
                    // `Main.tileBatch.SetLayer(Layer_LiquidBehindTiles, 0)`
                    // (`TileDrawing.cs:528`).
                    r.set_tile_layer(tr_render::batch::LAYER_LIQUID_BEHIND_TILES, 0);
                    stats.quads += draw_tile_liquid_behind(
                        r,
                        world,
                        lookups,
                        light,
                        style,
                        anim_time,
                        params.time_for_visuals,
                        tx,
                        ty,
                        tile,
                        water_style,
                        waterfall,
                        liquid_alpha,
                        lava_opacity,
                        true,
                    );
                }
                // A3/A4: fully black cell -> greedy merged rectangle.
                // Vanilla paints black coverage from two places, both under
                // `TileDrawingBase.DrawOwnBlacks`:
                //  * `TileDrawing.DrawSingleTile`: every *active* tile whose light is
                //    exactly zero emits a black quad behind its sprite (`DrawBlack`).
                //  * `WallDrawing.DrawWalls`: every cell with a wall that is not a
                //    `FullTile` (block already covering it) emits a black quad.
                // That coverage is what hides the parallax background inside unlit
                // caves. A 32x32 wall sheet frame is mostly transparent outside its
                // 16x16 core, so `frame.opaque` is false; a wall has to count as
                // covering on its own. A fully dark tile renders identically whether
                // its sprite is drawn or skipped (both are solid black), so the cell
                // is folded into one merged rectangle — except flame/glow tiles:
                // `DrawSingleTile_Flames` draws their self-lit overlay over the
                // black sprite (`TileDrawing.cs:979-1000` sets `flag` for
                // `Main.tileFlame`/glow types regardless of light), so their cells
                // must keep their own quad. W4-g80: 692 (RainbowMossBlock)
                // carries GlowMask 341 (`Main.cs:10043`), so the C# `flag`
                // (`TileDrawing.cs:980`) lifts it out of the dark merge even
                // before the glow bind lands (TILE-DRAW-2 / W4-f15) — its
                // positional-switch disco `finalColor` (`:1078-1088`) draws
                // over the black. 160 (RainbowBrick) has NO mask/flame row:
                // the C# `!flag` return (`:1023-1026`) precedes the switch,
                // so a dark 160 cell draws black in the C# too — the port's
                // merge is faithful there.
                // J1-1: the gate is the SHARED `tile_draw_gate` predicate
                // (`tr-render::animated_tiles`, the verbatim `DrawSingleTile`
                // flag test `TileDrawing.cs:979-1000` + `IsVisible`). It lifts
                // the flame types, the `glowTexture` records, every
                // `Main.tileGlowMask[type] != -1` row (37 kinds), the
                // `TileID.Sets.IgnoreDrawLightConditions` set
                // {144,300,303,306} and a cell on the echo (318) or a
                // fullbright wall. The old hand-rolled test missed all four
                // sets (and the dead `keep_quad` above it was never read).
                let glow_mask_id = tile_glow_mask_o1(tile.kind);
                let gate = if skip_single {
                    // c20896: the C# switch (`TileDrawing.cs:539-728`)
                    // continued before `DrawSingleTile` — no `flag`/DrawBlack
                    // gate ran for a special-point kind; its branch draws.
                    tr_render::animated_tiles::DrawGate {
                        draw: true,
                        draw_black: false,
                    }
                } else {
                tr_render::animated_tiles::tile_draw_gate(
                    tile.kind,
                    tile.frame_y,
                    tile.wall,
                    // c20900: C#'s `flag` test (`TileDrawing.cs:979-987`)
                    // reads `tileLight` AFTER `DrawTiles_GetLightOverride`
                    // (`:978`) and BEFORE `GetFinalLight` (`:1028`) — the
                    // pre-final override bytes, not the ghosted/shined final
                    // colour (`override_bytes`).
                    raw_light_bytes,
                    glow.is_some(),
                    glow_mask_id,
                    fullbright_wall,
                    invisible_block,
                    show_invisible_blocks,
                    true,
                )
                };
                // `TileDrawing.DrawSingleTile` (`:997-1000`) paints the tile's
                // `!flag` black. B02: the WALL black is the independent
                // `WallDrawing.DrawWalls` strip now (`:104-115`, emitted by
                // `draw_wall_layer_with_sight`), so it no longer rides this
                // gate and an AIR cell with a wall still blacks.
                // `TileDrawing.cs:1003-1015`: the shroom cap draws before the
                // `if (!flag) return` (`:1023`), so a fully-dark (or
                // `IsVisible`-false) type-72 cell still emits its 60x42 cap.
                let tile_black = gate.draw_black && active;
                // C0476 — flush an open dark run BEFORE this cell arms its own
                // batch layer. `emit_dark_run` arms `LAYER_TILES` and pushes
                // the black quad; arming the lit cell first let that push
                // consume the armed layer, so the lit sprite auto-incremented
                // to `Layer_OverTiles` (`BatchCursor::take_layer`). The lit
                // cell now re-arms `cell_layer` after the flush.
                if !gate.draw {
                    if tile_black {
                        // C0098/C0099: the split `Solid`/`NonSolid` tile passes
                        // paint the same `!flag` tile black as the fused `All`
                        // walk (`DrawSingleTile`, `TileDrawing.cs:997-1000`,
                        // runs for every pass that owns the cell; `:1023-1026`
                        // drops only the sprite). `TileFilter::Wall` paints no
                        // tile black (c21004).
                        if tile_black_joins_run(tile_filter) {
                            if run_start < 0 {
                                run_start = tx;
                            }
                            stats.dark_cells += 1;
                        }
                    } else if run_start >= 0 {
                        // The cell's sprite is vetoed (`IsVisible`); break the run
                        // so the next black cell does not merge across it. The
                        // per-cell visibility gate below drops it.
                        emit_dark_run(r, white, run_start, tx - 1, ty, &mut stats, black_off, tr_render::batch::LAYER_TILES);
                        run_start = -1;
                    }
                } else if run_start >= 0 {
                    // The tile keeps its own quad, so this cell cannot join the
                    // merged rectangle; flush before this cell's layer arm so
                    // the black quad does not steal the armed layer (C0476).
                    emit_dark_run(r, white, run_start, tx - 1, ty, &mut stats, black_off, tr_render::batch::LAYER_TILES);
                    run_start = -1;
                }
                if active {
                    // `DrawSingleTile`'s batch-layer pick
                    // (`TileDrawing.cs:885-896`): arm the cell's layer before
                    // any of its draws (shroom cap, tile sprite, flames, glow
                    // mask, glow) - over tiles when the sprite rises above
                    // the cell, tiles when it fits the row, behind otherwise.
                    // A special-point kind skipped the switch on `:531`'s
                    // `SetLayer(Layer_Tiles, 0)` without reaching
                    // `DrawSingleTile`.
                    let cell_layer = if skip_single {
                        tr_render::batch::LAYER_TILES
                    } else {
                        crate::render::tile_draw_pass::single_tile_layer(
                            dd.top as i32,
                            dd.height as i32,
                        )
                    };
                    r.set_tile_layer(cell_layer, 0);
                    stats.quads += push_shroom_cap(r, &dd, tile, raw_l, style, anim_time, tx, ty);
                }
                if !gate.draw && tile_black {
                    continue;
                }

                // `DrawSingleTile`'s `vector` (`TileDrawing.cs:1016-1022`) plus
                // the switch's per-type nudges (`:1029+`, `dd.draw_dx/dy`);
                // the width centring stays per-arm (`:1016`'s `num5`).
                let pos = [
                    tx as f32 * TILE_PX + dd.draw_dx as f32,
                    ty as f32 * TILE_PX + dd.draw_dy as f32,
                ];
                // W4-g80: `case 160/692` (`TileDrawing.cs:1078-1088`) —
                // `finalColor = new Color(Main.DiscoR, Main.DiscoG,
                // Main.DiscoB, 255)`, then `inActive → Tile.actColor`
                // (`Tile.cs:272-280`, the double 0.4 truncation). The
                // override REPLACES `GetFinalLight`'s light colour, so the
                // arms that draw `finalColor` (flat/sized/slope/half) take
                // these bytes; the sliced arm draws its own per-slice
                // `tileLight` (`:3578-3601`) and never reads `finalColor`.
                let disco_final: Option<[f32; 4]> = if dd.disco_override {
                    Some(disco_final_color(params.disco, inactive))
                } else {
                    None
                };
                // J2-1: `case 129`'s `finalColor` is fixed white with the
                // shard alpha, or `Color.Transparent` (0, 0, 0, 0) for
                // `frameX >= 324` (`TileDrawing.cs:1101-1118`, A07-0127),
                // independent of the cell light. It replaces the shaded colour
                // like the disco arm.
                let color_override = disco_final
                    .or_else(|| {
                        dd.fixed_rgb.map(|rgb| {
                            [
                                rgb[0] as f32 / 255.0,
                                rgb[1] as f32 / 255.0,
                                rgb[2] as f32 / 255.0,
                                dd.src_alpha,
                            ]
                        })
                    })
                    // A07-0260: cobwebs 51/697 `finalColor = tileLight * 0.5f`
                    // (`TileDrawing.cs:1086-1088`) — byte-truncated RGBA
                    // (alpha 127), drawn verbatim without the float ×0.5.
                    .or_else(|| cobweb_final_override(tile.kind, override_bytes));
                // W4-g12: the shroom cap is emitted above, before the
                // `!flag`/black gate (`TileDrawing.cs:1003-1015` precedes
                // `:1023`); it must not be drawn a second time here.
                // The switch's early `return` arms (751/752 off their (0,0)
                // frame, the palm's frond columns 323): no sprite at all.
                if dd.skip_draw {
                    continue;
                }
                let Some(tf) = tile_frame else {
                    continue;
                };
                // `TileDrawing.IsVisible` (`TileDrawing.cs:1431-1452`),
                // W4-g78: the shared verbatim port — the Echo-coating bit
                // hides unless sight is granted (Echo Monolith / Spectre
                // Goggles / vanity 5345), and the platform row 48 + the
                // always-invisible kinds 541/631 ride the flag regardless
                // of the coating bit (the pre-wave port missed all three).
                if !tr_core::scene::tile_is_visible(
                    tile.kind,
                    tile.frame_y,
                    invisible_block,
                    show_invisible_blocks,
                ) {
                    continue;
                }
                stats.visible += 1;
                // A07-0253 / `TileDrawing.cs:1604`, `:1648`, `:1653`: the
                // slope, half-brick-join and sliced arms of `DrawBasicTile`
                // `return` before `DrawSingleTile_Flames` (`:1743`), so the
                // inline flame/glow overlay below is skipped for those cells.
                let mut skip_flames = false;
                // R-9 / `TileDrawing.cs:718-720`: 184 is an
                // `AnyDirectionalGrass` special — the normal pass never draws
                // it. `DrawAnyDirectionalGrass` (`TileDrawing.cs:8565-8662`)
                // draws one cell about a direction-dependent origin with the
                // 2-axis gust push.
                if tile.kind == 184 {
                    // `DrawAnyDirectionalGrass`'s chain (`:8584-8592`):
                    // `bool flag = _rand.Next(4) == 0` (`:8585`) is the FIRST
                    // roll; it gates the vision-changer dust (`:8587`,
                    // `canDoDust = flag`), the light override (`:8588`) and
                    // the flag-gated `DrawTiles_EmitParticles` (`:8589-8592`).
                    let hit = tile_draw_rand.next_max(4) == 0;
                    let danger_184 = player.is_some_and(|p| p.danger_sense)
                        && tr_render::animated_tiles::is_tile_dangerous(
                            tile.kind,
                            tile.frame_x,
                            tile.slope(),
                            inactive,
                            player.is_some_and(|p| p.ice_skates()),
                            player.is_some_and(|p| p.fire_walk),
                            world.seeds.contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY),
                            world.seeds.contains(tr_core::seeds::SeedFlags::DONT_STARVE),
                        );
                    let sight_184 = if player.is_some_and(|p| p.biome_sight) {
                        tr_render::animated_tiles::is_tile_biome_sightable(tile.kind, remix_world)
                    } else {
                        None
                    };
                    let dust_ok_184 = emit_effects && hit;
                    let danger_hit_184 = danger_184
                        && dust_ok_184
                        && tile_draw_rand.next_max(tr_render::animated_tiles::DANGER_DUST_GATE) == 0;
                    let spelunker_hit_184 = spelunk
                        && emit_effects
                        && tile_draw_rand.next_max(tr_render::animated_tiles::SPELUNKER_DUST_GATE) == 0;
                    let biome_hit_184 = sight_184.is_some()
                        && dust_ok_184
                        && tile_draw_rand.next_max(tr_render::animated_tiles::BIOME_DUST_GATE) == 0;
                    let vision_in_184 =
                        tr_render::quality_light::tile_light_bytes(raw_l, style.brightness);
                    let vision_184 = tr_render::animated_tiles::vision_changer_light(
                        [vision_in_184[0], vision_in_184[1], vision_in_184[2], 255],
                        danger_184,
                        spelunk,
                        sight_184,
                        emit_effects,
                        hit,
                        danger_hit_184,
                        spelunker_hit_184,
                        biome_hit_184,
                    );
                    for d in vision_184.dust.into_iter().flatten() {
                        let dpos = Vec2::new((tx * 16) as f32, (ty * 16) as f32);
                        let dcolor = match d.color {
                            Some(c) => tr_core::particles::Color::new(c[0], c[1], c[2], 255),
                            None => tr_core::particles::Color::default(),
                        };
                        let n = dust.new_dust(
                            main_rand,
                            orb_ctx,
                            world,
                            dpos,
                            16,
                            16,
                            d.dust_type,
                            0.0,
                            0.0,
                            d.alpha,
                            dcolor,
                            d.scale,
                        );
                        let slot = dust.slot_mut(n);
                        slot.fade_in = if d.fade_in { 1.0 } else { 0.0 };
                        slot.velocity *= d.velocity_scale;
                        slot.no_light = d.no_light;
                        slot.no_gravity = d.no_gravity;
                        slot.no_light_emittance = d.no_light_emittance;
                    }
                    let back_184 = |v: u8| (v as f32 / br).round().min(255.0) as u8;
                    let lit_184 = [
                        back_184(vision_184.light[0]),
                        back_184(vision_184.light[1]),
                        back_184(vision_184.light[2]),
                        255,
                    ];
                    let override_184 = tr_render::animated_tiles::light_override(
                        tile.kind,
                        eff_frame_x,
                        eff_frame_y,
                        tile.fullbright_block(),
                        lit_184,
                        params.mouse_text_color,
                        params.global_time,
                        herb_harvestable,
                    );
                    // `:8589-8592`: `_isActiveAndNotPaused & flag` ->
                    // `DrawTiles_EmitParticles(..., tileLight)` with the
                    // post-override light (no `:974-977` entry gate — that
                    // lives in `DrawSingleTile` only). c20899: that `tileLight`
                    // is the brightness-applied byte colour (C# `GetColor` ->
                    // floors -> `GetLightOverride`), so re-run the override on
                    // the brightness-applied floored bytes for the battery.
                    let override_184_br = tr_render::animated_tiles::light_override(
                        tile.kind,
                        eff_frame_x,
                        eff_frame_y,
                        tile.fullbright_block(),
                        [
                            vision_184.light[0],
                            vision_184.light[1],
                            vision_184.light[2],
                            255,
                        ],
                        params.mouse_text_color,
                        params.global_time,
                        herb_harvestable,
                    );
                    if emit_effects && hit {
                        let emit_ctx = crate::tile_draw_particles::EmitCtx {
                            wind: wind.speed_current,
                            time_for_visual_effects: params.time_for_visuals,
                            leaf_frequency: tr_core::wind::leaf_frequency(wind.speed_current),
                            luck: player.map_or(0.0, |p| p.luck()),
                            shimmer_alpha,
                            // c20904: out-of-range kind keeps the t=0 row (0),
                            // as in the guarded `anim_row` above.
                            tile_frame_anim: if (tile.kind as usize) < td::TILE_COUNT {
                                tile_anim.animation_row(tile.kind)
                            } else {
                                0
                            },
                            disco: params.disco,
                            should_show_invisible_blocks: show_invisible_blocks,
                            weather: tr_core::growth::WeatherCtx {
                                raining: params.raining,
                                cloud_alpha: rain_cloud_alpha,
                                remix_world,
                            },
                        };
                        let mut emit_out = crate::tile_draw_particles::EmitOut::default();
                        crate::tile_draw_particles::draw_tiles_emit_particles(
                            world,
                            tx,
                            ty,
                            tile,
                            eff_frame_x as i32,
                            eff_frame_y as i32,
                            tr_core::particles::Color::new(
                                override_184_br[0],
                                override_184_br[1],
                                override_184_br[2],
                                255,
                            ),
                            &emit_ctx,
                            tile_draw_rand,
                            main_rand,
                            dust,
                            orb_ctx,
                            gore,
                            &wind.wind_grid,
                            &mut emit_out,
                        );
                        let players = [player];
                        for req in emit_out.particles.drain(..) {
                            let settings = crate::orchestrator_dust::OrchestraSettings {
                                position: req.position,
                                movement: req.movement,
                                info: 0,
                                invoker: 0,
                            };
                            crate::orchestrator_dust::spawn_orchestra(
                                req.kind,
                                &settings,
                                main_rand,
                                params.disco,
                                dust,
                                gore,
                                orb_ctx,
                                world,
                                &players[..],
                                true,
                                shimmer_alpha,
                                None,
                            );
                        }
                        if let Some(plan) = emit_out.rubble_dust {
                            for _ in 0..plan.count {
                                let idx = tr_core::worldgen_dust_tile::kill_tile_make_tile_dust_shared(
                                    tx,
                                    ty,
                                    tile,
                                    (params.disco[0], params.disco[1], params.disco[2]),
                                    main_rand,
                                    dust,
                                    orb_ctx,
                                    world,
                                );
                                let d = dust.slot_mut(idx);
                                d.position.y += 8.0;
                                d.velocity *= 0.1;
                                if plan.small {
                                    d.scale -= 0.3;
                                }
                            }
                        }
                    }
                    let (dw, dh) = (dd.width as f32, dd.height as f32);
                    let mut cycle = if wind.sway_enabled {
                        wind.cycle(tx, ty, grass_wind_counter)
                    } else {
                        0.0
                    };
                    if !tr_core::wind::wall_allows_wind(tile.wall) {
                        cycle = 0.0;
                    }
                    if !wind.in_a_place_with_wind(world, tx, ty, 1, 1) {
                        cycle = 0.0;
                    }
                    let (push_x, push_y) = wind.get_wind_grid_push_2axis(tx, ty, 20, 0.35);
                    let mut p = [tx as f32 * TILE_PX, ty as f32 * TILE_PX];
                    let half = if tile.half_brick() { 8.0 } else { 0.0 };
                    let (dir_x, dir_y, origin) = match tile.frame_y / 54 {
                        0 => {
                            p[0] += 8.0 + cycle;
                            p[1] += 16.0 + cycle.abs();
                            (1.0, 0.0, [dw * 0.5, 16.0 - half - dd.top as f32])
                        }
                        1 => {
                            cycle *= -1.0;
                            p[0] += 8.0 - cycle;
                            p[1] -= cycle.abs();
                            (-1.0, 0.0, [dw * 0.5, -dd.top as f32])
                        }
                        2 => {
                            p[1] += 8.0 + cycle;
                            p[0] -= cycle.abs();
                            (0.0, 1.0, [2.0, (16.0 - half - dd.top as f32) * 0.5])
                        }
                        3 => {
                            cycle *= -1.0;
                            p[0] += 16.0 + cycle.abs();
                            p[1] += 8.0 - cycle;
                            (0.0, -1.0, [14.0, (16.0 - half - dd.top as f32) * 0.5])
                        }
                        _ => (1.0, 0.0, [dw * 0.5, 16.0 - half - dd.top as f32]),
                    };
                    cycle += push_x * dir_x + push_y * dir_y;
                    // `DrawNature(..., tileLight, ...)` (`:8655`): the
                    // post-`GetLightOverride` light, no `GetFinalLight`.
                    let c = style.shade(tile_light_floats(override_184), tx, ty, anim_time);
                    // c20918: `push_sprite_origin_rot_paint` takes the
                    // pre-rotation TOP-LEFT; XNA `DrawNature(..., position,
                    // ..., origin, ...)` (`:8655`/`:8658`) draws about
                    // `position` = `p`, so the top-left is `p - origin`.
                    let tl_184 = [p[0] - origin[0], p[1] - origin[1]];
                    // A07-0252 / `TileDrawing.cs:8655`: `DrawNature`'s source
                    // rect is `(…, tileWidth, tileHeight - halfBrickHeight)` —
                    // a half-bricked cell shows only the top 8 px of the frame.
                    let src_h = dh - half;
                    let src_uv = sub_uv_frac(tf.uv, 0.0, 0.0, dw, src_h, dw, dh);
                    // `DrawAnyDirectionalGrass`'s `DrawNatureGlowmask`
                    // (`TileDrawing.cs:8658`): the same position/origin/
                    // rotation/effects as the sprite, tinted by the column's
                    // moss colour (110/132/154/176/198/220). Without this the
                    // `continue` skips the generic glow bind below.
                    let mut glow_deferred = None;
                    if let Some(g) = glow {
                        if g.mask != 0 {
                            if let Some(guv) = crate::render::tile_glow::glow_mask_uv(
                                lookups,
                                g.mask,
                                g.src[0] as i32,
                                g.src[1] as i32,
                                g.src[2].max(1) as u32,
                                g.src[3].max(1) as u32,
                            ) {
                                let tint = [
                                    g.color[0] as f32 / 255.0,
                                    g.color[1] as f32 / 255.0,
                                    g.color[2] as f32 / 255.0,
                                    g.color[3] as f32 / 255.0,
                                ];
                                // A07-0252 / `TileDrawing.cs:8658`: the glow
                                // mask uses the same `tileHeight -
                                // halfBrickHeight` crop as the body sprite.
                                let gw = g.src[2].max(1) as f32;
                                let gh_full = g.src[3].max(1) as f32;
                                let gh = gh_full - half;
                                let guv = sub_uv_frac(guv, 0.0, 0.0, gw, gh, gw, gh_full);
                                glow_deferred = Some((flip_uv(guv, dd.flip), [gw, gh], tint));
                            }
                        }
                    }
                    // C0477 — `DrawAnyDirectionalGrass` is a
                    // `PostDrawTiles(false)` pass (`TileDrawing.cs:426-435`),
                    // after `DrawGrass` and before `DrawTrees`: record the
                    // resolved quads for the seam instead of drawing inline.
                    deferred_any_directional.push(AnyDirectionalGrassCellDeferred {
                        tile: *tile,
                        pos: tl_184,
                        size: [dw, src_h],
                        uv: src_uv,
                        tint: [c[0], c[1], c[2]],
                        rot: cycle * 0.1,
                        origin,
                        glow: glow_deferred,
                    });
                    continue;
                }
                // c20917/c20926/c20928: C# registers 27 / MultiTileGrass /
                // MultiTileVines / WindyGrass cells as special points and
                // `continue`s before `DrawSingleTile`; the special passes each
                // run their own per-cell chain (`TileDrawing.cs:8527-8534`,
                // `:9165-9172`, `:9684-9691`): `flag = _rand.Next(4) == 0`
                // FIRST, then `Lighting.GetColor` -> vision changers with
                // `canDoDust = flag` (`:8680`/`:8699`/`:8726`) ->
                // `DrawTiles_GetLightOverride` -> `DrawTiles_EmitParticles`
                // only when `_isActiveAndNotPaused & flag`. The cell still
                // draws inline below (documented z-order approximation), but
                // this owns the roll order, the vision dust and the battery so
                // the DrawSingleTile `emit_entry_gate`/vision chain (already
                // skipped via `skip_single`) is replaced 1:1.
                let special_chain: Option<[u8; 4]> = if tile.kind == 27
                    || (matches!(
                        tile.kind,
                        238 | 236 | 702 | 485 | 490 | 652 | 521..=527 | 530 | 651 | 705
                            | 489 | 493 | 233 | 519
                    ) && crate::render::multi_tile_grass::in_multi_tile_grass_window(
                        tile.kind,
                        tile.frame_x,
                    ))
                    || crate::render::multi_tile_vines::is_multi_tile_vine(tile.kind)
                    || windy_grass
                {
                    if tile.kind == 519
                        && !crate::render::multi_tile_grass::cattail_should_draw(world, tx, ty)
                    {
                        // No registered object -> no `_rand.Next(4)` roll.
                        None
                    } else if tile.kind != 519
                        && crate::render::multi_tile_grass::is_multi_tile_grass_kind(tile.kind)
                        && !crate::render::multi_tile_grass::multi_tile_grass_registered(
                            world,
                            tile.kind,
                            tx,
                            ty,
                            tile.frame_x,
                            tile.frame_y,
                        )
                    {
                        // c20101/c20102: unregistered/orphan MultiTileGrass cell
                        // (C# `continue`s it with no special point,
                        // `TileDrawing.cs:611-692`) -> no roll.
                        None
                    } else {
                        let hit_s = tile_draw_rand.next_max(4) == 0;
                        let danger_s = player.is_some_and(|p| p.danger_sense)
                            && tr_render::animated_tiles::is_tile_dangerous(
                                tile.kind,
                                tile.frame_x,
                                tile.slope(),
                                inactive,
                                player.is_some_and(|p| p.ice_skates()),
                                player.is_some_and(|p| p.fire_walk),
                                world.seeds.contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY),
                                world.seeds.contains(tr_core::seeds::SeedFlags::DONT_STARVE),
                            );
                        let sight_s = if player.is_some_and(|p| p.biome_sight) {
                            tr_render::animated_tiles::is_tile_biome_sightable(
                                tile.kind,
                                remix_world,
                            )
                        } else {
                            None
                        };
                        let danger_hit_s = danger_s
                            && emit_effects
                            && hit_s
                            && tile_draw_rand.next_max(tr_render::animated_tiles::DANGER_DUST_GATE) == 0;
                        // `:8699`: the spelunker roll runs whenever active; the
                        // spawn is gated by `canDoDust = flag_s`.
                        let spelunker_hit_s = spelunk
                            && emit_effects
                            && tile_draw_rand.next_max(tr_render::animated_tiles::SPELUNKER_DUST_GATE) == 0;
                        let biome_hit_s = sight_s.is_some()
                            && emit_effects
                            && hit_s
                            && tile_draw_rand.next_max(tr_render::animated_tiles::BIOME_DUST_GATE) == 0;
                        let vision_in_s =
                            tr_render::quality_light::tile_light_bytes(raw_l, style.brightness);
                        let vision_s = tr_render::animated_tiles::vision_changer_light(
                            [vision_in_s[0], vision_in_s[1], vision_in_s[2], 255],
                            danger_s,
                            spelunk,
                            sight_s,
                            emit_effects,
                            hit_s,
                            danger_hit_s,
                            spelunker_hit_s,
                            biome_hit_s,
                        );
                        for d in vision_s.dust.into_iter().flatten() {
                            let dpos = Vec2::new((tx * 16) as f32, (ty * 16) as f32);
                            let dcolor = match d.color {
                                Some(c) => tr_core::particles::Color::new(c[0], c[1], c[2], 255),
                                None => tr_core::particles::Color::default(),
                            };
                            let n = dust.new_dust(
                                main_rand,
                                orb_ctx,
                                world,
                                dpos,
                                16,
                                16,
                                d.dust_type,
                                0.0,
                                0.0,
                                d.alpha,
                                dcolor,
                                d.scale,
                            );
                            let slot = dust.slot_mut(n);
                            slot.fade_in = if d.fade_in { 1.0 } else { 0.0 };
                            slot.velocity *= d.velocity_scale;
                            slot.no_light = d.no_light;
                            slot.no_gravity = d.no_gravity;
                            slot.no_light_emittance = d.no_light_emittance;
                        }
                        let cell_in_s = vision_s.light;
                        let (_, raw_s, _) = cell_light(
                            tile.kind,
                            eff_frame_x,
                            eff_frame_y,
                            tile.fullbright_block(),
                            cell_in_s,
                            params.mouse_text_color,
                            params.global_time,
                            herb_harvestable,
                            inactive,
                            shimmer_alpha,
                            style.brightness,
                            shimmer_shine,
                        );
                        // `DrawTiles_EmitParticles` receives `tileLight` AFTER
                        // the vision floors and `DrawTiles_GetLightOverride`
                        // (`TileDrawing.cs:8528-8534`, `:9166-9172`,
                        // `:9685-9691`) — the BRIGHTNESS-APPLIED override bytes,
                        // not the raw-space `raw_s` the inline draw shades
                        // (c20992).
                        let emit_light_s = tr_render::animated_tiles::light_override(
                            tile.kind,
                            eff_frame_x,
                            eff_frame_y,
                            tile.fullbright_block(),
                            vision_s.light,
                            params.mouse_text_color,
                            params.global_time,
                            herb_harvestable,
                        );
                        if emit_effects && hit_s {
                            let emit_ctx = crate::tile_draw_particles::EmitCtx {
                                wind: wind.speed_current,
                                time_for_visual_effects: params.time_for_visuals,
                                leaf_frequency: tr_core::wind::leaf_frequency(wind.speed_current),
                                luck: player.map_or(0.0, |p| p.luck()),
                                shimmer_alpha,
                                tile_frame_anim: if (tile.kind as usize) < td::TILE_COUNT {
                                    tile_anim.animation_row(tile.kind)
                                } else {
                                    0
                                },
                                disco: params.disco,
                                should_show_invisible_blocks: show_invisible_blocks,
                                weather: tr_core::growth::WeatherCtx {
                                    raining: params.raining,
                                    cloud_alpha: rain_cloud_alpha,
                                    remix_world,
                                },
                            };
                            let mut emit_out = crate::tile_draw_particles::EmitOut::default();
                            crate::tile_draw_particles::draw_tiles_emit_particles(
                                world,
                                tx,
                                ty,
                                tile,
                                eff_frame_x as i32,
                                eff_frame_y as i32,
                                tr_core::particles::Color::new(
                                    emit_light_s[0],
                                    emit_light_s[1],
                                    emit_light_s[2],
                                    255,
                                ),
                                &emit_ctx,
                                tile_draw_rand,
                                main_rand,
                                dust,
                                orb_ctx,
                                gore,
                                &wind.wind_grid,
                                &mut emit_out,
                            );
                            let players = [player];
                            for req in emit_out.particles.drain(..) {
                                let settings = crate::orchestrator_dust::OrchestraSettings {
                                    position: req.position,
                                    movement: req.movement,
                                    info: 0,
                                    invoker: 0,
                                };
                                crate::orchestrator_dust::spawn_orchestra(
                                    req.kind,
                                    &settings,
                                    main_rand,
                                    params.disco,
                                    dust,
                                    gore,
                                    orb_ctx,
                                    world,
                                    &players[..],
                                    true,
                                    shimmer_alpha,
                                    None,
                                );
                            }
                            if let Some(plan) = emit_out.rubble_dust {
                                for _ in 0..plan.count {
                                    let idx =
                                        tr_core::worldgen_dust_tile::kill_tile_make_tile_dust_shared(
                                            tx,
                                            ty,
                                            tile,
                                            (params.disco[0], params.disco[1], params.disco[2]),
                                            main_rand,
                                            dust,
                                            orb_ctx,
                                            world,
                                        );
                                    let d = dust.slot_mut(idx);
                                    d.position.y += 8.0;
                                    d.velocity *= 0.1;
                                    if plan.small {
                                        d.scale -= 0.3;
                                    }
                                }
                            }
                        }
                        Some(raw_s)
                    }
                } else {
                    None
                };
                // S1-G-1f: `DrawTile_BackRope` (`TileDrawing.cs:3798-3816`),
                // wired at the two C# dispatch sites: `DrawBasicTile`'s
                // planter/platform gate (`:1531-1534`, BEFORE the cell's own
                // sprite) and `DrawTile_MinecartTrack` (`:3824`, before the
                // track sprites). Both run after `DrawSingleTile`'s `!flag`
                // return (`:1023-1026`) and the switch's early-return arms —
                // the dark-cell merge, `skip_draw`, unframed and echo-hidden
                // `continue`s above are those gates. The sheet/paint come from
                // the rope tile at the column's top end (`:3808-3812`).
                //
                // F7-4 — the TINT differs by site. `DrawSingleTile` assigns
                // `drawData.tileLight = DrawTiles_GetLightOverride(...)`
                // (`TileDrawing.cs:978`) BEFORE the `DrawBasicTile` gate
                // (`:1531-1534`), and `DrawTile_BackRope` tints with that
                // overridden `tileLight` (`:3813`) — the pre-`GetFinalLight`
                // override bytes (`raw_light_bytes`, brightness applied once
                // by `style.shade`), never the pre-override `raw_l` (c2241).
                // Only the minecart track (314) replaces `tileLight` with
                // `GetFinalLight` before its back-rope call (`:3820` → `:3824`),
                // so it keeps the final `l`.
                if crate::render::ropes::wants_back_rope(tile.kind) {
                    let back_l = if tile.kind == 314 {
                        l
                    } else {
                        tile_light_floats_bright(raw_light_bytes, style.brightness)
                    };
                    stats.quads += crate::render::ropes::draw_back_rope(
                        r, world, lookups, atlas, back_l, style, anim_time, tx, ty, dd.flip,
                    );
                }
                // `TileDrawing.DrawGrass` (`TileDrawing.cs:8507-8563`): the
                // `SwaysInWindBasic` tiles draw with the grass wind counter —
                // position shifted by `(cycle, |cycle|)` and rotated
                // `cycle * 0.1` about `(tileWidth / 2, 16 - halfBrickHeight -
                // tileTop)`. The row-major loop draws them inline instead of
                // deferring them to a special pass (documented z-order
                // approximation); the `WindGrid` gust push is folded in below.
                // `ShouldSwayInWind` (`TileDrawing.cs:7855-7870`) tests the
                // `SettingsEnabled_TilesSwayInWind` switch FIRST (`:7857-7860`),
                // then the table, then the five type-227 frame exceptions: with
                // the setting off the cell takes `DrawSingleTile` and consumes
                // no `DrawGrass` `_rand.Next(4)` (`:8527`) (c2242). The
                // `windy_grass` predicate is hoisted above the vision chain
                // (c20896: a windy-grass cell is a special point and never
                // enters DrawSingleTile).
                let sway = if windy_grass {
                    let mut num3 = wind.cycle(tx, ty, grass_wind_counter);
                    if !tr_core::wind::wall_allows_wind(tile.wall) {
                        num3 = 0.0;
                    }
                    if !wind.in_a_place_with_wind(world, tx, ty, 1, 1) {
                        num3 = 0.0;
                    }
                    // `DrawGrass` (`TileDrawing.cs:8550`): the 1-axis gust
                    // push joins the cycle before the transform.
                    num3 += wind.get_wind_grid_push(tx, ty, 20, 0.35);
                    num3
                } else {
                    0.0
                };
                if tile.kind == 314 {
                    // a07-0009 / `DrawTile_MinecartTrack` (`TileDrawing.cs:3818-3854`,
                    // the `DrawBasicTile` sibling dispatch at `:1184-1187`). The
                    // back rope (`:3824`) already drew above; now the back layer
                    // (`frameY != -1`), the front layer, the side decorations
                    // (`y + 1`) and the bumper (`y - 1`) — all on `GetFinalLight`
                    // (`:3820`) and the `TrackColors` sheets.
                    stats.quads += push_minecart_track(
                        r,
                        world,
                        lookups,
                        atlas,
                        tile,
                        l,
                        style,
                        tx,
                        ty,
                        anim_time,
                        tile_anim.animation_row(314),
                    );
                } else if tile.kind == 171 {
                    // A07-0122 / `TileDrawing.cs:1188-1191, 3696-3796`:
                    // `DrawXmasTree` replaces `DrawBasicTile` for kind 171 —
                    // the tree's anchor cell draws the five 64x128 Xmas_0..4
                    // parts (base, Garland/ornaments/tinsel/lights with the
                    // `Main.tileFrame[171]` animation row) instead of the
                    // 16x16 Tiles_171 frame. Offset decorations are not
                    // painted in C# (they sample `TextureAssets.XmasTree`
                    // directly), so no `tile.paint()`.
                    stats.quads += push_xmas_tree(
                        r,
                        world,
                        lookups,
                        light,
                        style,
                        tx,
                        ty,
                        tile.frame_x,
                        tile.frame_y,
                        anim_time,
                        tile_anim.animation_row(171),
                    );
                } else if is_tree {
                    // 20x20 trunk sprite, drawn like `TileDrawing` does: the 20 px
                    // sprite is centred on the 16 px cell (position shifted by -2),
                    // which is what makes branches meet the trunk exactly.
                    push_lit(
                        r,
                        [pos[0] - 2.0, pos[1]],
                        [tree::TRUNK_SIZE, tree::TRUNK_SIZE],
                        tf.uv,
                        l,
                        style,
                        tx,
                        ty,
                        anim_time,
                        tile.paint(),
                        &dd,
                        None,
                    );
                    stats.quads += 1;
                } else if tile.kind == 27 {
                    // The sunflower never draws through `DrawSingleTile` — C#
                    // registers the flower's top-left cell as a MultiTileGrass
                    // special (`TileDrawing.cs:605-610`) and
                    // `DrawMultiTileGrass`/`DrawMultiTileGrassInWind`
                    // (`TileDrawing.cs:8925-8992`, `:9107-9222`) draw the 2x4
                    // from `_sunflowerWindCounter` (the cadence
                    // `1/420 + num*5/420`, `:374`) about the flower's
                    // bottom-center. The row-major loop draws each cell inline
                    // with the same per-cell transform (the documented z-order
                    // approximation, as for the grass sway); `windCycle = 0`
                    // degenerates to the static draw, exactly like the special
                    // pass with no wind.
                    // DrawMultiTileGrass' `_rand.Next(4)` (`:9165`) and its
                    // vision/override/emit chain ran in `special_chain` above.
                    let sw = sunflower_sway(
                        wind,
                        world,
                        tx,
                        ty,
                        tile.frame_x,
                        tile.frame_y,
                        sunflower_wind_counter,
                    );
                    // `DrawMultiTileGrassInWind`'s light chain
                    // (`TileDrawing.cs:9166-9168`) is `Lighting.GetColor` ->
                    // vision changers -> `DrawTiles_GetLightOverride`, passed
                    // straight to `DrawNature` (`:9215`): the actuation ghost /
                    // `Main.shine` of `GetFinalLight` never runs on the special
                    // pass, so tint with the pre-final override bytes rather
                    // than the ghosted `l` (c2243).
                    let tint = style.shade(
                        tile_light_floats_bright(special_chain.unwrap_or(raw_light_bytes), style.brightness),
                        tx,
                        ty,
                        anim_time,
                    );
                    // `vector2 + (0, vector3.Y)` in world pixels — the XNA call
                    // places the pivot `origin` at `vector + (0, vector3.Y)`
                    // (`:9173-9190`), so the sprite's top-left lands at
                    // `(i*16, j*16 + tileTop + dy)`; type 27 has `tileTop = 0`.
                    // c20994-c20996: record the cell for the deferred
                    // `DrawMultiTileGrass` replay (`TileDrawing.cs:427`, after
                    // `DrawMultiTileVines` and before `DrawGrass`/`DrawTrees`).
                    // The draw used to run inline during the non-solid walk,
                    // which let later non-solid tiles and the deferred vines
                    // overdraw the grass; the C# `Draw` switch `continue`s the
                    // cell and `PostDrawTiles(false)` draws the whole family
                    // after the tile pass. The `_rand`/vision/emit chain stays
                    // in the walk (`special_chain`).
                    // c20924: `GetTileDrawTexture(tile2, i, j)` (`:9191`) is the
                    // PAINTED sheet when `PaintColor != 0` and `DrawNature`
                    // (`:9215`) uses it; the replay helper routes `tile.paint()`.
                    deferred_grass.push(MultiGrassCellDeferred {
                        tile: *tile,
                        dd,
                        tf,
                        pos: [pos[0], pos[1] + sw.dy],
                        rot: sw.rot,
                        pivot: sw.pivot,
                        flip_xor: false,
                        tint,
                    });
                    continue;
                } else if matches!(
                    tile.kind,
                    236 | 238 | 702 | 485 | 490 | 652 | 521 | 522 | 523 | 524 | 525 | 526
                        | 527 | 530 | 651 | 705 | 489 | 493 | 233 | 519
                ) && crate::render::multi_tile_grass::in_multi_tile_grass_window(
                    tile.kind,
                    tile.frame_x,
                ) {
                    // F557 c2141: C# `Draw` skips `DrawSingleTile` for EVERY
                    // 519 cell (`TileDrawing.cs:687-692` `continue`) and
                    // registers the MultiTileGrass special only at a base cell
                    // (`frameX / 18 <= 4`); `DrawMultiTileGrass` draws the
                    // climbed stem (`:8983-8987` `ClimbCatTail`; a zero height
                    // makes the `:9144` loop draw nothing). The port draws each
                    // cell inline, so it skips every 519 cell with no registered
                    // base / zero climb — including the `_rand.Next(4)` roll
                    // (no object, no roll).
                    if tile.kind == 519
                        && !crate::render::multi_tile_grass::cattail_should_draw(world, tx, ty)
                    {
                        continue;
                    }
                    // c20101/c20102: every other MultiTileGrass kind registers
                    // only when its frame satisfies the `TileDrawing.cs:611-692`
                    // tuple and the reconstructed top-left is an active
                    // registered origin; the switch `continue`s an
                    // unregistered/orphan cell before `DrawSingleTile`, so it
                    // draws nothing.
                    if tile.kind != 519
                        && !crate::render::multi_tile_grass::multi_tile_grass_registered(
                            world,
                            tile.kind,
                            tx,
                            ty,
                            tile.frame_x,
                            tile.frame_y,
                        )
                    {
                        continue;
                    }
                    // W4-g84: the MultiTileGrass 2×2 / 3×2 family does not draw
                    // through `DrawSingleTile` — C# registers the object's
                    // top-left as a MultiTileGrass special
                    // (`TileDrawing.cs:611-692`) and
                    // `DrawMultiTileGrass`/`DrawMultiTileGrassInWind`
                    // (`:8947-8982`, `:9107-9222`) draw it about the
                    // bottom-centre anchor. The row-major loop draws each
                    // cell inline with the same per-cell transform (the
                    // sunflower's documented z-order approximation);
                    // `windCycle = 0` (underground / calm) degenerates to
                    // the static draw. The 2×2 default-arm family
                    // (236/238/702 bulb + Life Fruit, 485 antlion larva,
                    // 490 weather vane, 652 echo detritus) takes `num = 0.15`;
                    // the dragonfly jars 521-527 freeze (`num = 0`,
                    // `flag = false`, `:9131-9140`); the 3×2 oasis/echo plants
                    // 530/651/705 use the wider anchor (`:8956-8961`) — but
                    // only inside their registration window, so a 530/705
                    // cell past it (`in_multi_tile_grass_window`, `:641-660`)
                    // falls through to `DrawSingleTile` (`:729`) here; the
                    // 489 pinwheel is 2×3 (`:8975-8978`) and the 493 golf flag
                    // 1×2 with a wind-sign flip + ∓6 px shift (`:8979-8982`,
                    // `:9174-9188`); the 233 detritus splits 3×2 / 2×2 by frame
                    // row (`:8952-8955`) and the 519 cattail climbs its stem
                    // (`:8983-8987`, `ClimbCatTail :8994-9014`). Only 238
                    // animates a row (`:5548-5551`); 485/490/489/493's
                    // animation rides the landed `drawdata_cases_b` arms.
                    // DrawMultiTileGrass' `_rand.Next(4)` (`:9165`) and its
                    // vision/override/emit chain ran in `special_chain` above.
                    let (sw, flip_xor, dx) = if matches!(tile.kind, 530 | 651 | 705) {
                        (
                            crate::render::multi_tile_grass::grass_sway_3x2(
                                wind, world, tx, ty, tile.frame_x, tile.frame_y, dd.top,
                                sunflower_wind_counter,
                            ),
                            false,
                            0.0,
                        )
                    } else if tile.kind == 489 {
                        (
                            crate::render::multi_tile_grass::grass_sway_2x3(
                                wind, world, tx, ty, tile.frame_x, tile.frame_y, dd.top,
                                sunflower_wind_counter,
                            ),
                            false,
                            0.0,
                        )
                    } else if tile.kind == 493 {
                        crate::render::multi_tile_grass::golf_flag_sway(
                            wind, world, tx, ty, tile.frame_x, tile.frame_y, dd.top,
                            sunflower_wind_counter, dd.flip,
                        )
                    } else if tile.kind == 233 {
                        (
                            crate::render::multi_tile_grass::detritus_sway(
                                wind, world, tx, ty, tile.frame_x, tile.frame_y, dd.top,
                                sunflower_wind_counter,
                            ),
                            false,
                            0.0,
                        )
                    } else if tile.kind == 519 {
                        (
                            crate::render::multi_tile_grass::cattail_sway(
                                wind, world, tx, ty, dd.top, sunflower_wind_counter,
                            ),
                            false,
                            0.0,
                        )
                    } else {
                        let freeze = matches!(tile.kind, 521..=527);
                        (
                            crate::render::multi_tile_grass::grass_sway_2x2(
                                wind, world, tx, ty, tile.frame_x, tile.frame_y, dd.top,
                                sunflower_wind_counter, 0.15, freeze,
                            ),
                            false,
                            0.0,
                        )
                    };
                    // `tileLight = Lighting.GetColor(i, j)` (`:9166`) — the
                    // special pass runs its own
                    // `DrawAnimatedTile_AdjustForVisionChangers` (`:9167`) +
                    // `DrawTiles_GetLightOverride` (`:9168`) chain, gated by
                    // `canDoDust = _rand.Next(4) == 0` (`:9165`), and applies
                    // NO `GetFinalLight` actuation ghost (F537 c2243 follow-up:
                    // the bulb family shares the sunflower's chain, so it takes
                    // the pre-final override bytes, never the ghosted
                    // `override_bytes`). c20926: `special_chain` above runs
                    // that per-cell chain (roll -> vision -> override -> emit)
                    // and hands the override bytes here; the draw itself is
                    // still inline (documented z-order approximation).
                    let bulb_l = tile_light_floats_bright(special_chain.unwrap_or(raw_light_bytes), style.brightness);
                    let tint = style.shade(bulb_l, tx, ty, anim_time);
                    // `DrawNature(vector + (0, vector3.Y), …, tileLight,
                    // windCycle * num * num3, origin, …)` (`:9215`) — the
                    // painted texture (`GetTileDrawTexture`, `:9191`), the
                    // cell's `vector2 = (i*16, j*16 + tileTop)` (`:9173`);
                    // the 493 golf flag's ∓6 px shift rides `vector2.X`
                    // (`:9180-9187`) and its flip toggles `tileSpriteEffect`.
                    // c20994-c20996: deferred to `DrawMultiTileGrass()`
                    // (`TileDrawing.cs:427`) at the `PostDrawTiles(false)` seam.
                    deferred_grass.push(MultiGrassCellDeferred {
                        tile: *tile,
                        dd,
                        tf,
                        pos: [pos[0] + dx, pos[1] + dd.top as f32 + sw.dy],
                        rot: sw.rot,
                        pivot: sw.pivot,
                        flip_xor,
                        tint,
                    });
                    continue;
                } else if crate::render::multi_tile_vines::is_multi_tile_vine(tile.kind) {
                    // W4-g84 follow-up: the hanging-object bucket never draws
                    // through `DrawSingleTile` — C# registers the object's
                    // top-left as a MultiTileVine special
                    // (`TileDrawing.cs:554-604`) and
                    // `DrawMultiTileVines`/`DrawMultiTileVinesInWind`
                    // (`:9016-9075`, `:9434-9807`) draw it about the
                    // TOP-centre anchor with the platform lift, the style
                    // tables, the jar glow / lid / item-icon specials and the
                    // shared-seed flame tail. a16-mv1-1: C# defers the whole
                    // bucket to `PostDrawTiles(solidLayer: false)`
                    // (`TileDrawing.cs:426`), so the row-major loop only
                    // records the cell's transform (the RNG rolls above stay
                    // in the walk, stream order unchanged) and the seam below
                    // replays it after the non-solid pass, before `DrawTrees`.
                    let (tlx, tly, sx, sy) = crate::render::multi_tile_vines::vine_top_left(
                        tile.kind, tx, ty, tile.frame_x, tile.frame_y,
                    );
                    let sw = crate::render::multi_tile_vines::vine_sway(
                        wind, world, tx, ty, tlx, tly, sx, sy, dd.top,
                        sunflower_wind_counter,
                    );
                    // `tileLight = Lighting.GetColor(i, j)` (`:9685`) — the
                    // special pass runs its own vision-changer chain (`:9686`)
                    // + `DrawTiles_GetLightOverride` (`:9687`), gated by
                    // `canDoDust = _rand.Next(4) == 0` (`:9684`), and applies
                    // no `GetFinalLight` actuation ghost (F537 c2243 follow-up:
                    // the same pre-final chain as the sunflower/bulb arms, so
                    // never the ghosted `override_bytes`). c20926: the roll,
                    // vision dust and emit battery ran in `special_chain`.
                    // a16-008: C# registers ONE `MultiTileVine` special point
                    // per object at its origin cell (`TileDrawing.cs:549-604`,
                    // before any visibility test) and `DrawMultiTileVinesInWind`
                    // (`:9657-9666`) then loops the object's FULL bounding box,
                    // drawing EVERY cell whose kind equals the anchor's and that
                    // passes `IsVisible`: a hidden origin does not suppress the
                    // other visible cells. The port records each visible cell
                    // the walk visits with its own per-cell dd/tf/sway/tint; the
                    // origin cell gates the OBJECT (an active origin frame of
                    // the same kind inside the walked draw area), never the
                    // cell's own draw. The `special_chain` roll stays burned per
                    // cell (the recorded d60 deviation), so the
                    // `tile_draw_rand` stream is unchanged.
                    let anchor_ok = tlx >= x0
                        && tlx <= x1
                        && tly >= y0
                        && tly <= y1
                        && world.tile(tlx, tly).is_some_and(|a| {
                            a.active()
                                && a.kind == tile.kind
                                && crate::render::multi_tile_vines::multi_tile_vine_origin(
                                    a.kind, a.frame_x, a.frame_y,
                                )
                        });
                    if !anchor_ok {
                        continue;
                    }
                    let vine_l = tile_light_floats_bright(special_chain.unwrap_or(raw_light_bytes), style.brightness);
                    let tint = style.shade(vine_l, tx, ty, anim_time);
                    // J7-8: the shared flame seed (`:9457`, latch at
                    // `:9793-9798`) is the first VISIBLE cell with a non-zero
                    // seed in the C# x-outer / y-inner walk, not always the
                    // top-left (an Echo-hidden/zero-seed corner differs); a16-126:
                    // the latch skips wrong-kind cells (`:9663` `type2 != type`).
                    let seed_base = tr_core::flame::tile_frame_seed_at(anim_time);
                    let mut shared_seed = 0u64;
                    'seed: for sx_i in tlx..tlx + sx {
                        for sy_i in tly..tly + sy {
                            let Some(st) = world.tile(sx_i, sy_i) else {
                                continue;
                            };
                            if st.kind != tile.kind {
                                continue;
                            }
                            if !tr_core::scene::tile_is_visible(
                                st.kind,
                                st.frame_y,
                                world.invisible_block(sx_i, sy_i),
                                show_invisible_blocks,
                            ) {
                                continue;
                            }
                            let s = tr_core::flame::frame_seed_for(seed_base, sx_i, sy_i);
                            if s != 0 {
                                shared_seed = s;
                                break 'seed;
                            }
                        }
                    }
                    deferred_vines.push(VineCellDeferred {
                        tile: *tile,
                        dd,
                        tf,
                        sw,
                        tlx,
                        tly,
                        tx,
                        ty,
                        tint,
                        shared_seed,
                    });
                } else if windy_grass {
                    // DrawGrass' `_rand.Next(4)` (`TileDrawing.cs:8527`) and
                    // its vision/override/emit chain (`:8528-8534`) ran in
                    // `special_chain` above.
                    // `DrawGrass`'s swaying sprite (`TileDrawing.cs:8556`):
                    // shifted by `(cycle, |cycle|)` and rotated `cycle * 0.1`
                    // about `(tileWidth / 2, 16 - halfBrickHeight - tileTop)`
                    // (`:8540-8556`).
                    let (dw, dh) = (dd.width as f32, dd.height as f32);
                    // c20929: `halfBrickHeight = 8` (`TileDrawing.cs:6156-6159`)
                    // enters the origin `16 - halfBrickHeight - tileTop` and the
                    // top-left `position - origin = y*16 + halfBrickHeight +
                    // tileTop` (`:8540-8556`).
                    let hb = if tile.half_brick() { 8.0 } else { 0.0 };
                    let sprite_pos =
                        [pos[0] - (dw - 16.0) * 0.5, pos[1] + dd.top as f32 + hb];
                    let origin = [dw * 0.5, 16.0 - hb - dd.top as f32];
                    // `DrawGrass`'s light chain (`TileDrawing.cs:8527-8530`) is
                    // the same override-only `tileLight` passed to `DrawNature`
                    // (`:8556`), with no `GetFinalLight` ghost (c2243).
                    let tint = style.shade(
                        tile_light_floats_bright(special_chain.unwrap_or(raw_light_bytes), style.brightness),
                        tx,
                        ty,
                        anim_time,
                    );
                    let swayed = [sprite_pos[0] + sway, sprite_pos[1] + sway.abs()];
                    // c20994-c20996: record the cell for the deferred
                    // `DrawGrass()` replay (`TileDrawing.cs:431`, after
                    // `DrawMultiTileGrass` `:427` and before `DrawTrees` `:433`)
                    // instead of drawing it inline ahead of the deferred
                    // MultiTileVines/MultiTileGrass buckets. a16-065: the glow
                    // record draws under the same swayed transform in
                    // `draw_windy_grass_cell` (637 mask 0 painted sheet, 656/701
                    // GlowMask 329).
                    deferred_windy.push(WindyGrassCellDeferred {
                        tile: *tile,
                        dd,
                        tf,
                        swayed,
                        origin,
                        rotation: sway * 0.1,
                        flip: dd.flip,
                        tint,
                        glow,
                    });
                    continue;
                } else if tile.slope() != 0 && !td::SET_DONT_DRAW_TILE_SLOPES.has(tile.kind) {
                    // `DrawBasicTile`'s slope family (`TileDrawing.cs:1527-1744`).
                    // `flag2 = !DontDrawTileSlopes` (`:1510`): gated kinds skip
                    // every slope arm and fall through to the sliced/plain
                    // draws below, exactly like the C# `if` chain.
                    // A07-0253 / `TileDrawing.cs:1604` (also `:1564`/`:1569`):
                    // every slope sub-arm `return`s before
                    // `DrawSingleTile_Flames` (`:1743`).
                    skip_flames = true;
                    if td::SET_PLATFORMS.has(tile.kind) {
                        // The platform-slope arm (`TileDrawing.cs:1535-1565`):
                        // the FULL normal rect draws flat (`:1523`, never the
                        // column path), plus one behind-tiles side-fill quad
                        // when the cell below-left/right joins a solid block.
                        // The C# returns early (`:1544`) — no slope columns.
                        push_lit(
                            r,
                            pos,
                            [TILE_PX, TILE_PX],
                            flip_uv(flat_src_uv(&dd, tile, tf, atlas, lookups), dd.flip),
                            l,
                            style,
                            tx,
                            ty,
                            anim_time,
                            tile.paint(),
                            &dd,
                            color_override,
                        );
                        stats.quads += 1;
                        stats.quads += draw_platform_side_fill(
                            r, world, lookups, atlas, tile, &dd, pos, l, style, tx, ty,
                            anim_time, show_invisible_blocks,
                        );
                    } else if td::SET_HAS_SLOPE_FRAMES.has(tile.kind) {
                        // `HasSlopeFrames` (`TileDrawing.cs:1546-1550`): the
                        // kind's sheet carries pre-sloped frames — one flat
                        // 16x16 draw from `tileFrameX/Y + addFrX/addFrY`.
                        push_lit(
                            r,
                            pos,
                            [TILE_PX, TILE_PX],
                            flip_uv(tf.uv, dd.flip),
                            l,
                            style,
                            tx,
                            ty,
                            anim_time,
                            tile.paint(),
                            &dd,
                            None,
                        );
                        stats.quads += 1;
                    } else {
                        stats.quads +=
                            push_slope(r, pos, tf.uv, l, style, tx, ty, anim_time, tile.slope(), color_override, dd.top as f32, tile.paint());
                    }
                } else if let Some(join) = half_brick_join(world, tile, tx, ty) {
                    // The half-brick neighbour joins (`TileDrawing.cs:1586-1647`):
                    // a full solid block beside half bricks rebuilds its top
                    // strip from the sheet's join columns (126/90/144/148/156),
                    // every quad carrying `drawData.finalColor` — so the
                    // 160/692 disco (and 129 fixed) `color_override` threads
                    // through like `push_lit`/`push_slope` (c2252).
                    // A07-0253 / `TileDrawing.cs:1648`: the join arm `return`s
                    // before `DrawSingleTile_Flames` (`:1743`).
                    skip_flames = true;
                    stats.quads += push_half_brick_join(
                        r, lookups, atlas, tile, &dd, pos, l, style, tx, ty, anim_time, &join,
                        color_override,
                    );
                } else if tile.half_brick() {
                    // `TileDrawing.cs:1655-1666`: a half brick over an open,
                    // non-solid or half-brick cell draws the top
                    // `tileHeight - 12` px of the normal rect plus the 4-px
                    // join strip from `(144 + addFrX, 66 + addFrY, tileWidth, 4)`;
                    // otherwise it falls through to the plain `normalTileRect`
                    // (`tileWidth x (tileHeight - 8)`) draw.
                    let below_ok = world.tile(tx, ty + 1).is_none_or(|b| {
                        !b.active() || !td::TILE_SOLID.has(b.kind) || b.half_brick()
                    });
                    // A07-0261 / `TileDrawing.cs:1016-1022`: `num5` centres a
                    // non-16-px frame (kind 726 is 20x20) inside the cell.
                    let num5 = if dd.no_width_adjust {
                        0.0
                    } else {
                        (dd.width as f32 - 16.0) * 0.5
                    };
                    // `TileDrawing.cs:1657-1660`: a half-brick PLATFORM draws
                    // the plain `normalTileRect` with no join strip
                    // (`SET_PLATFORMS` is excluded from the join column), so
                    // `join_uv` stays `None` for platforms (c20982).
                    let join_uv = if below_ok && !td::SET_PLATFORMS.has(tile.kind) {
                        atlas.and_then(|a| {
                            lookups
                                .rect_uv(
                                    a,
                                    tile.kind,
                                    (144 + dd.add_fr_x as i32) as i16,
                                    (66 + dd.add_fr_y as i32) as i16,
                                    // A07-0261: join width is `tileWidth`
                                    // (`TileDrawing.cs:1664`), 20 for kind 726.
                                    dd.width as u32,
                                    4,
                                )
                                .map(|t| t.uv)
                        })
                    } else {
                        None
                    };
                    push_half(
                        r,
                        pos,
                        // a16-t07-2: `normalTileRect` (`TileDrawing.cs:1016`)
                        // carries case 80's biome-row shift (`rectangle.Y +=
                        // 54/108/162`, `:1150-1164`), and the half-brick arm
                        // draws `normalTileRect`/its top 4-8 px — not the
                        // shifted-free `tileFrameY + addFrY` rect.
                        flat_src_uv(&dd, tile, tf, atlas, lookups),
                        l,
                        style,
                        tx,
                        ty,
                        anim_time,
                        color_override,
                        join_uv,
                        num5,
                        dd.width as f32,
                        dd.height as f32,
                        dd.top as f32,
                        tile.paint(),
                    );
                    stats.quads += 1;
                } else if td::SET_CRITTER_CAGE_LID_STYLE
                    .get(tile.kind as usize)
                    .copied()
                    .unwrap_or(-1)
                    >= 0
                {
                    // `DrawBasicTile`'s cage-lid arm (`TileDrawing.cs:1647-1678`):
                    // on a lid row it draws the lower body strip at +8 and the
                    // `TextureAssets.CageTop[style]` cap at -2; every other row
                    // falls through to the plain `normalTileRect` draw.
                    // c20935: bounds-checked (the table is `[i32; TILE_COUNT]`
                    // and out-of-range kinds reach this arm).
                    let lid_style = td::SET_CRITTER_CAGE_LID_STYLE
                        .get(tile.kind as usize)
                        .copied()
                        .unwrap_or(-1);
                    let rect_x = dd.frame_x_override.unwrap_or(tile.frame_x) + dd.add_fr_x;
                    let rect_y = dd.frame_y_override.unwrap_or(tile.frame_y) + dd.add_fr_y;
                    let cw = dd.width as f32;
                    let ch = dd.height as f32;
                    if (lid_style < 3 && rect_y % 54 == 0)
                        || (lid_style >= 3 && rect_y % 36 == 0)
                    {
                        // `sourceRectangle4.Y += 8; Height -= 8`; `position.Y += 8`.
                        // tiles_2489: `pos` is `DrawSingleTile`'s `vector` minus
                        // `tileTop` (`:1013`), so the cage's `drawData.tileTop = 2`
                        // is added here, exactly as the `:1721` arm above does.
                        let body_uv = sub_uv_frac(tf.uv, 0.0, 8.0, cw, ch - 8.0, cw, ch);
                        push_lit(
                            r,
                            [pos[0], pos[1] + dd.top as f32 + 8.0],
                            [cw, ch - 8.0],
                            body_uv,
                            l,
                            style,
                            tx,
                            ty,
                            anim_time,
                            tile.paint(),
                            &dd,
                            color_override,
                        );
                        stats.quads += 1;
                        // `LookupCageTopDrawTexture` (`TileDrawing.cs:1667-1672`):
                        // `CageTop[style]`, source Y 0 / height 10; style 0 folds
                        // the source X modulo 108. `position.Y -= 2`.
                        let lid_x = if lid_style == 0 { rect_x % 108 } else { rect_x };
                        if let Some(name) = CAGE_TOP_NAMES.get(lid_style as usize).copied() {
                            if let Some(lid_uv) = lookups.glow_uv(
                                name,
                                lid_x as i32,
                                0,
                                dd.width.max(1) as u32,
                                10,
                            ) {
                            push_lit(
                                r,
                                [pos[0], pos[1] + dd.top as f32 - 2.0],
                                [cw, 10.0],
                                lid_uv,
                                l,
                                style,
                                tx,
                                ty,
                                anim_time,
                                tile.paint(),
                                &dd,
                                color_override,
                            );
                            stats.quads += 1;
                        }
                        }
                    } else {
                        push_lit(
                            r,
                            [pos[0], pos[1] + dd.top as f32],
                            [TILE_PX, TILE_PX],
                            flat_src_uv(&dd, tile, tf, atlas, lookups),
                            l,
                            style,
                            tx,
                            ty,
                            anim_time,
                            tile.paint(),
                            &dd,
                            color_override,
                        );
                        stats.quads += 1;
                    }
                } else if style.sliced_blocks
                    && td::TILE_SOLID.has(tile.kind)
                    // W4-g80: `flag = !TileID.Sets.DontDrawTileSliced`
                    // (`TileDrawing.cs:1509`, the `:1630` sliced gate) —
                    // the set (TileID.cs:482) includes 160, so the
                    // RainbowBrick's disco `finalColor` always reaches the
                    // flat draw; the set's other kinds take the flat path
                    // exactly like the C#.
                    && !td::SET_DONT_DRAW_TILE_SLICED.has(tile.kind)
                    // c20936: `TileDrawing.cs:1650-1653` gates this arm on
                    // `flag && Lighting.NotRetro && _tileSolid && !halfBrick`
                    // only — no light test; `DrawSingleTile_SlicedBlock` picks
                    // 9 / 4 / 1 slices internally (`:3549`/`:3632`/`:3690`).
                {
                    // A07-0253 / `TileDrawing.cs:1653`: the sliced arm
                    // `return`s before `DrawSingleTile_Flames` (`:1743`).
                    skip_flames = true;
                    // C0475 — `drawData.tileLight` at the sliced-block tier
                    // test (`TileDrawing.cs:3524`/`:3553`) is `Lighting.GetColor`'s
                    // single truncating byte cast on the CONTINUOUS LightMap
                    // float (`Lighting.cs:229-238`), then the vision floors
                    // (`:897-963`) and `DrawTiles_GetLightOverride` (`:978`) in
                    // byte space — not `cell_light`'s post-`GetFinalLight`
                    // `override_bytes` (a ghosted block would shift a tier down).
                    // Compute it lazily here (the only consumer) from the raw
                    // float (c2239).
                    let tier_light = tile_light_tier_bytes(
                        raw_l,
                        style.brightness,
                        danger,
                        spelunk,
                        sight_color,
                        tile.kind,
                        eff_frame_x,
                        eff_frame_y,
                        tile.fullbright_block(),
                        params.mouse_text_color,
                        params.global_time,
                        herb_harvestable,
                    );
                    stats.quads += push_sliced(
                        r,
                        pos,
                        tf.uv,
                        light,
                        // c20989-c20991: `push_sliced` derives `own` from
                        // `tier_light` (`drawData.tileLight`, the brightness-
                        // applied byte Colour `:3553`) and scales the raw
                        // slices by `GlobalBrightness`, exactly as the C#
                        // `GetColor9Slice`/`GetColor4Slice` (`Lighting.cs:286,
                        // :560`); no pre-brightness `raw_light_bytes` is
                        // threaded (the sliced arm never uses the brightness-
                        // compensated `cell_light` byte arms).
                        tile.kind,
                        eff_frame_x,
                        eff_frame_y,
                        params.mouse_text_color,
                        shimmer_alpha,
                        style,
                        tx,
                        ty,
                        anim_time,
                        quality_tiers,
                        // `drawData.tileLight`'s brightness-applied byte
                        // Colour (`TileDrawing.cs:879`, `:978`, `:3524`);
                        // already quantised once from the raw float (c2239).
                        tier_light,
                        inactive,
                        tile.fullbright_block(),
                        tile.paint(),
                        &mut shimmer_shine,
                        dd.top as f32,
                    );
                } else if tile.kind == 711 {
                    // a16-t05-1 / a16-t04-1: `DrawBasicTile`'s RainbowBoulder arm
                    // (`TileDrawing.cs:1699-1738`). The boulder's top-left cell
                    // (`normalTileRect.X == 0 && normalTileRect.Y == 0`) draws
                    // the three-phase `Main.hslToRgb` aura first: a 2x2 of
                    // widened copies sampled 38 px right of the frame, alpha 0
                    // (an additive term) at 0.3 brightness, each phase nudged
                    // 4 px along the time hue's direction; then the full
                    // `rectangle` (tileWidth x tileHeight) sprite (`:1737`).
                    // 711 is in `DontDrawTileSliced` (`TileID.cs:151`), so the
                    // sliced arm above never owns it. The arm sits AFTER the
                    // slope/half-brick/cage arms in the C# `if` chain
                    // (`:1699`), never in an early sized/flip arm (a16-009).
                    let src_x = dd.frame_x_override.unwrap_or(tile.frame_x) + dd.add_fr_x;
                    let src_y = dd.frame_y_override.unwrap_or(tile.frame_y) + dd.add_fr_y;
                    // `normalTilePosition` (`:1017-1022`): the `num5` centring is
                    // skipped for 711 (`DoNotAdjustDrawPositionBasedOnTileWidth`,
                    // `:1018-1021`), but compute it the same way for clarity.
                    let (dw, dh) = (dd.width as f32, dd.height as f32);
                    let num5 = if dd.no_width_adjust {
                        0.0
                    } else {
                        (dw - 16.0) * 0.5
                    };
                    let boulder_pos = [pos[0] - num5, pos[1] + dd.top as f32];
                    if src_x == 0 && src_y == 0 {
                        if let Some(a) = atlas {
                            // `num12 = Main.GlobalTimeWrappedHourly % 2f / 2f`
                            // (`:1708`).
                            let num12 = (anim_time % 2.0) / 2.0;
                            let (bw, bh) = (dd.width as u32, dd.height as u32);
                            // `for (num11 = 0f; num11 < 1f; num11 += 1f / 3f)`
                            // (`:1706`): three phases in f32 accumulation.
                            let mut num11 = 0.0f32;
                            while num11 < 1.0 {
                                let hue = (num12 + num11) % 1.0;
                                let rgb = tr_core::tile_light::hsl_to_rgb(hue, 1.0, 0.5);
                                // `color.A = 0; color *= 0.3f` (`:1710-1711`):
                                // the alpha-0 additive term (`a16-067`).
                                let col = boulder_aura_color(rgb);
                                let ang = (num12 + num11) * std::f32::consts::TAU;
                                let (ox, oy) = (ang.cos() * 4.0, ang.sin() * 4.0);
                                for j in 0..2i16 {
                                    for k in 0..2i16 {
                                        let w = bw + (j == 1) as u32 * 2;
                                        let h = bh + (k == 1) as u32 * 2;
                                        // `(rectangle2.X + j * 18,
                                        // rectangle2.Y + k * 18)` with
                                        // `rectangle2.X = rect.X + 38`
                                        // (`:1704-1705`, `:1716-1732`).
                                        let Some(q) = lookups.rect_uv(
                                            a,
                                            tile.kind,
                                            src_x + 38 + j * 18,
                                            src_y + k * 18,
                                            w,
                                            h,
                                        ) else {
                                            continue;
                                        };
                                        // c20937-c20939: the aura samples the same
                                        // painted `drawData.drawTexture` and
                                        // `tileSpriteEffect` as the body (`:1732`).
                                        r.push_sprite_paint(
                                            [
                                                (boulder_pos[0] + j as f32 * 16.0 + ox).floor(),
                                                (boulder_pos[1] + k as f32 * 16.0 + oy).floor(),
                                            ],
                                            [w as f32, h as f32],
                                            flip_uv(q.uv, dd.flip),
                                            col,
                                            0.0,
                                            tile.paint(),
                                        );
                                        stats.quads += 1;
                                    }
                                }
                                num11 += 1.0 / 3.0;
                            }
                        }
                    }
                    push_lit(
                        r,
                        boulder_pos,
                        [dw, dh],
                        flip_uv(tf.uv, dd.flip),
                        l,
                        style,
                        tx,
                        ty,
                        anim_time,
                        tile.paint(),
                        &dd,
                        color_override,
                    );
                    stats.quads += 1;
                } else {
                    // `DrawBasicTile`'s final else (`TileDrawing.cs:1739-1742`):
                    // the generic `normalTileRect` draw at `normalTilePosition`
                    // — `dd.width x dd.height`, `dd.top` shift, `num5`
                    // no-width-adjust centring and `tileSpriteEffect` flip.
                    // It sits after the slope/join/half-brick/cage/711 arms
                    // (a16-009: the old early sized/flip arm bypassed them).
                    let (dw, dh) = (dd.width as f32, dd.height as f32);
                    let num5 = if dd.no_width_adjust {
                        0.0
                    } else {
                        (dw - 16.0) * 0.5
                    };
                    let flat_uv = flat_src_uv(&dd, tile, tf, atlas, lookups);
                    let flat_uv = flip_uv(flat_uv, dd.flip);
                    push_lit(
                        r,
                        [pos[0] - num5, pos[1] + dd.top as f32],
                        [dw, dh],
                        flat_uv,
                        l,
                        style,
                        tx,
                        ty,
                        anim_time,
                        tile.paint(),
                        &dd,
                        color_override,
                    );
                    stats.quads += 1;
                    // tile_draw_particles_498: the inline 192/384 leaf arm that
                    // used to live here is deleted — the entry battery above
                    // (`DrawSingleTile` `:965-968` → `:6848-6855`/`:7549-7592`)
                    // now owns the leaf shed for every tile, so keeping this copy
                    // would roll the quarter/leaf gates twice and shed twins.
                }
                // `TileDrawing.DrawSingleTile` closes with `DrawSingleTile_Flames`
                // (`TileDrawing.cs:1723`): the flame/glow overlays draw right
                // after the tile sprite, in the same row-major order, with their
                // own self-lit colours (the light map does not tint them).
                // The MultiTileVine bucket draws its OWN flame tail + glow in
                // `draw_vine_cell` (`:9585-9600`) — C# never calls
                // `DrawSingleTile_Flames` for a special-pass tile, so the
                // inline overlay is skipped for those kinds (no double-draw).
                // A07-0253: the slope / half-brick-join / sliced arms returned
                // before `DrawSingleTile_Flames` (`:1604`, `:1648`, `:1653`).
                if !crate::render::multi_tile_vines::is_multi_tile_vine(tile.kind) {
                    if !skip_flames {
                        stats.quads +=
                            draw_tile_flames(r, lookups, world, tile, &dd, tx, ty, params, anim_time);
                    }
                }
                // J1-2 — the `Main.tileGlowMask` draw block
                // (`TileDrawing.cs:1196-1360`): the 37-row mask table's
                // self-lit overlay draws AFTER `DrawBasicTile` (whose tail is
                // the flames hook, `:1723`) and BEFORE the second switch's
                // `glowTexture` bind (`:1361`). The mask's pixels are NOT
                // light-tinted (the arms pass `color2` directly).
                let glow_anchor = {
                    let num5 = if dd.no_width_adjust {
                        0.0
                    } else {
                        (dd.width as f32 - 16.0) * 0.5
                    };
                    let half = if tile.half_brick() { 8.0 } else { 0.0 };
                    [pos[0] - num5, pos[1] + dd.top as f32 + half]
                };
                if active && glow_mask_id != -1 {
                    let (eff_frame_x, eff_frame_y) =
                        crate::render::tile_glow_mask::effective_frame(&dd, tile);
                    // c20944: `Main.shimmerAlpha` (`SceneState::shimmer_alpha`,
                    // `:4406`) is threaded through the tile pass's `shimmer_alpha`
                    // (`cell_light` → `GetFinalLight`/`ShouldTileShine`), so the
                    // 633 arm's `final_color` already carries the shimmer-shine
                    // tint and `final_color_for` only lerps it from white
                    // (`:1217-1218`). `LightParams::shimmer_alpha` stays
                    // `Main.liquidAlpha[13]` for the scanner's deep-water boost.
                    let final_color = crate::render::tile_glow_mask::final_color_for(
                        tile.kind,
                        eff_frame_x,
                        eff_frame_y,
                        override_bytes,
                        tile.fullbright_block(),
                        inactive,
                        params.mouse_text_color,
                        shimmer_alpha,
                    );
                    // `WorldGen.SolidTile(tileX, tileY - 1)` — the 717 arm
                    // (the canonical probe: solid, not solid-top, flat, not
                    // half-brick, not actuated; a null cell counts solid).
                    let solid_above = crate::drawdata_cases_a::solid_tile(world, tx, ty - 1);
                    let plan = crate::render::tile_glow_mask::glow_mask_plan_with_noir(
                        &crate::render::tile_glow_mask::GlowMaskInput {
                            kind: tile.kind,
                            tile_x: tx,
                            tile_y: ty,
                            frame_x: eff_frame_x,
                            frame_y: eff_frame_y,
                            // `TileDrawing.cs:1269` reads `tileCache.frameX`
                            // (the RAW frame), not the overridden one — only
                            // the 209 portal pick consumes it.
                            raw_frame_x: tile.frame_x,
                            width: dd.width,
                            height: dd.height,
                            add_fr_x: dd.add_fr_x,
                            add_fr_y: dd.add_fr_y,
                            slope: tile.slope(),
                            half_brick: tile.half_brick(),
                            flip: dd.flip,
                            final_color,
                            disco: params.disco,
                            // `Main.timeForVisualEffects` is a double
                            // (`Main.cs:1280`): keep the f64 tick.
                            time_for_visual_effects: params.time_for_visuals,
                            global_time: params.global_time,
                            solid_above,
                            net_mode,
                            my_player,
                        },
                        // `Filters.Scene["Noir"].Opacity` (`TileDrawing.cs:1297`).
                        noir_opacity,
                    );
                    stats.quads += crate::render::tile_glow_mask::draw_glow_mask(
                        r,
                        lookups,
                        atlas,
                        tile.kind,
                        &plan,
                        glow_anchor,
                        tile.paint(),
                    );
                }
                // TILE-DRAW-2 glow bind (`TileDrawing.cs:1361-1421`): the
                // second switch's glow record draws AFTER `DrawBasicTile`
                // (whose tail is the flames hook, `:1723`) and BEFORE the
                // highlight (`:1404`). The platform arm reuses the C#
                // `vector` (`:1363`, built at `:1008-1013`: centring +
                // tileTop + halfBrickHeight), every other kind re-derives
                // the plain centred anchor (`:1360`). The windy-grass arm
                // already drew its glow with the plant's sway (a16-065).
                // a16-066: the MultiTileVine kinds never reach this bind in
                // C# — `Draw()` `continue`s the type before `DrawSingleTile`
                // (`TileDrawing.cs:572-604`) and `DrawMultiTileVinesInWind`
                // discards `GetTileDrawData`'s glow outputs (`out var _,
                // out var _, out var _`, `:9683`), drawing only the sprite /
                // flame tail (`:9711`, `:9793-9804`). Skip the generic bind
                // for them (the 34/42 martial/meteor GlowMask rows).
                if !windy_grass && !crate::render::multi_tile_vines::is_multi_tile_vine(tile.kind) {
                    if let Some(g) = glow {
                        // c20942: `TileDrawing.cs:1378-1384` — the generic glow
                        // anchor is `(x*16 - num5, y*16 + tileTop)` with NO
                        // halfBrickHeight and no switch nudges; only a platform
                        // substitutes `vector` (`glow_anchor`, which carries the
                        // nudges + halfBrickHeight).
                        let vector = if td::SET_PLATFORMS.has(tile.kind) {
                            glow_anchor
                        } else {
                            let num5 = if dd.no_width_adjust {
                                0.0
                            } else {
                                (dd.width as f32 - 16.0) * 0.5
                            };
                            [
                                tx as f32 * TILE_PX - num5,
                                ty as f32 * TILE_PX + dd.top as f32,
                            ]
                        };
                        stats.quads += crate::render::tile_glow::draw_tile_glow(
                            r,
                            lookups,
                            atlas,
                            world,
                            tile.kind,
                            tx,
                            ty,
                            &dd,
                            &g,
                            vector,
                            tile_anim.animation_row(412),
                            show_invisible_blocks,
                        );
                    }
                }
            }
        }
        if run_start >= 0 {
            emit_dark_run(r, white, run_start, x1, ty, &mut stats, black_off, tr_render::batch::LAYER_TILES);
        }
    }
    // `RestartLayeredBatch` (`TileDrawing.cs:734`) = `Main.tileBatch.Restart()`
    // (`TileDrawingBase.cs:35-38`): close this `Draw(solidLayer)`'s tile
    // batch — disarm the cursor, bump the pass epoch — before the legacy
    // specials (their own restarted batch, `:8053`) and the next pass.
    r.end_tile_batch();
    // `DrawSpecialTilesLegacy(unscaledPosition, drawOffSet)` (`TileDrawing.cs:
    // 741`, the tail of every `Draw(solidLayer)`): drain the points this pass
    // registered (`:4280-4287`) and draw the 237 sun orb / 620 butterfly jar.
    // `_specialTilesCount == 0` returns immediately (`:8049-8052`). The
    // renderer carries the camera transform, so the C# `(int)screenPosition`/
    // `offSet` terms fold to zero here.
    if !legacy_specials.is_empty() {
        crate::render::special_tiles::draw_legacy_specials(
            r,
            world,
            atlas,
            lookups,
            &*light,
            // A07-0230: `Lighting.GetColor` = raw sample × GlobalBrightness.
            style,
            anim_time,
            &legacy_specials,
            params.mouse_text_color,
            // `Main.sunCircle` (`Main.cs:560`, `:63538-63542`): the persistent
            // `+= 0.01f` / `> 6.285 -> -= 6.285f` clock advanced once per
            // drawn frame above, independent of `timeForVisualEffects`'s
            // 216000-tick reset (`Main.cs:17437-17440`) that made the old
            // wrapped derivation snap back to 0 (c2247).
            scratch.sun_circle,
            params.global_time,
            // `Main.butterflyCageFrame[8, waterAnimalCageFrame]` (`:8165`).
            |row, idx| cage_anim.frame_of(tr_core::drawdata_cages::CageAnim::Butterfly, row, idx),
        );
    }
    // E6-10: between the two fused passes — after the non-solid tiles' sprites
    // and black coverage, before the solid cells
    // (`Main.cs:65076-65092` → `:64999` → `:65061`).
    if split_solid && !pass_solid {
        // `DoDraw_Tiles_NonSolid` → `DrawTileEntities(solidLayer: false)`
        // (`Main.cs:65092`, helper `:22177-22180`) = `PostDrawTiles(solidLayer: false)`
        // (`TileDrawing.cs:419-447`): DrawTrees → DrawVines → DrawReverseVines
        // run AFTER the non-solid composite and BEFORE the waterfalls
        // (`Main.cs:64999`), the behind-tiles NPCs (`:65011`) and the solid
        // composite (`:65061`). The old tail site put them after the solid
        // pass, so trunks/canopies and vine strips painted over solid tiles.
        // a16-mv1-1: `DrawMultiTileVines()` is the FIRST pass of the C#
        // `PostDrawTiles(false)` batch (`TileDrawing.cs:426`), before
        // `DrawMultiTileGrass` (`:427`) and `DrawTrees` (`:433`) — replay the
        // cells the walk recorded above.
        let jar_ctx = crate::render::multi_tile_vines::JarIconCtx {
            ess_scale: *ess_scale,
            misc_counter: player.map_or(0, |p| p.misc_counter),
            player_colors: crate::ui::PlayerColors::from_player(player),
        };
        for v in deferred_vines.drain(..) {
            stats.quads += crate::render::multi_tile_vines::draw_vine_cell(
                r, lookups, atlas, world, &v.tile, &v.dd, v.tf, &v.sw, v.tlx, v.tly,
                v.tx, v.ty, v.tint, anim_time, params, v.shared_seed, &jar_ctx,
            );
        }
        // c20994-c20996: `PostDrawTiles(false)` runs `DrawMultiTileGrass()`
        // (`TileDrawing.cs:427`) right after `DrawMultiTileVines()` (`:426`),
        // before `DrawGrass()` (`:431`) and `DrawTrees()` (`:433`). The
        // MultiTileGrass/sunflower cells the walk recorded replay here.
        for g in deferred_grass.drain(..) {
            stats.quads += draw_multi_grass_cell(r, lookups, atlas, &g);
        }
        // `DrawGrass()` (`TileDrawing.cs:431`): the SwaysInWind grass cells,
        // after the MultiTileGrass family and before `DrawTrees`.
        for g in deferred_windy.drain(..) {
            stats.quads += draw_windy_grass_cell(r, lookups, atlas, &g);
        }
        // C0477 / `TileDrawing.cs:432`: `DrawAnyDirectionalGrass` runs after
        // `DrawGrass` (`:431`) and before `DrawTrees` (`:433`).
        for g in deferred_any_directional.drain(..) {
            stats.quads += draw_any_directional_grass_cell(r, &g);
        }
        if !crate::env::no_foliage() {
            stats.foliage = draw_tree_foliage(
                r,
                world,
                lookups,
                light,
                style,
                anim_time,
                wind,
                tree_wind_counter,
                tile_draw_rand,
                main_rand,
                gore,
                emit_effects,
                params.mouse_text_color,
                &mut scratch.tree_lights,
                show_invisible_blocks,
                x0,
                y0,
                x1,
                y1,
            );
        }
        if !vine_roots.is_empty() {
            stats.quads += crate::render::vines::draw_vines(
                r,
                world,
                lookups,
                atlas,
                light,
                style,
                anim_time,
                wind,
                vine_wind_counter,
                &vine_roots,
                show_invisible_blocks,
                player.is_some_and(|p| p.biome_sight),
                world.seeds.contains(tr_core::seeds::SeedFlags::REMIX),
                emit_effects,
                tile_draw_rand,
                dust,
                main_rand,
                orb_ctx,
            );
        }
        if !reverse_vine_roots.is_empty() {
            stats.quads += crate::render::vines::draw_reverse_vines(
                r,
                world,
                lookups,
                atlas,
                light,
                style,
                anim_time,
                wind,
                vine_wind_counter,
                &reverse_vine_roots,
                show_invisible_blocks,
            );
        }
        emit_waterfall_quads(
            r,
            lookups,
            params.time_for_visuals,
            &mut stats,
            std::mem::take(&mut scratch.waterfall_quads),
        );
        // `Main.cs:65076/65092` → `:64999` → `:65011` → `:65061`: the behind-tiles
        // NPCs composite OVER the non-solid tiles and waterfalls and UNDER
        // the solid cells (the C# `DoDraw_DrawNPCsBehindTiles` after the
        // waterfall `spriteBatch.End`, before `DoDraw_Tiles_Solid`).
        // a13-draw-03-1: only while `!detectCreature` (`Main.cs:65009-65012`);
        // with the Hunter Potion the slot flips to the solid tail below.
        if !detect_creature {
            draw_phase("npcs_behind_tiles");
            stats.quads += draw_npcs(
                r,
                npc_assets,
                npcs,
                light,
                style,
                anim_time,
                camera,
                zoom,
                screen,
                crate::render::entities::NpcDrawPass::BehindTiles,
                empress_ctx,
                None,
                latest_filter_strength,
                Some(&*lookups),
                main_rand,
            );
        }
    }
    // `Main.cs:65014-65017`: with `detectCreature` the behind-tiles NPC pass
    // runs AFTER `DoDraw_Tiles_Solid` (the fused solid half's tail).
    if split_solid && pass_solid && detect_creature {
        draw_phase("npcs_behind_tiles");
        stats.quads += draw_npcs(
            r,
            npc_assets,
            npcs,
            light,
            style,
            anim_time,
            camera,
            zoom,
            screen,
            crate::render::entities::NpcDrawPass::BehindTiles,
            empress_ctx,
            None,
            latest_filter_strength,
            Some(&*lookups),
            main_rand,
        );
    }
    }

    // S1-G-13 consumers: the layer callbacks (solid/nonSolid halves, the
    // wall blacks) stop here — `PostDrawTiles(solidLayer: false)`
    // (`TileDrawing.cs:419-447`) draws the foliage/vines into the SCREEN
    // batch after the tile2 composite (`Main.cs:65076-65099`); the
    // direct-screen extras block (`TileFilter::ScreenExtras`) re-runs them
    // there. The tile2 callback's crawl parks its roots for that block
    // (`_vineRootsPositions` survives the callback, `:120`). The entity
    // tail (`TileFilter::Screen`) skips the foliage/vines and continues.
    if matches!(
        tile_filter,
        TileFilter::Solid | TileFilter::NonSolid | TileFilter::Wall
    ) {
        if tile_filter == TileFilter::NonSolid {
            scratch.vine_roots = std::mem::take(&mut vine_roots);
            scratch.multi_tile_vines = std::mem::take(&mut deferred_vines);
            scratch.multi_tile_grass = std::mem::take(&mut deferred_grass);
            scratch.windy_grass = std::mem::take(&mut deferred_windy);
            scratch.any_directional_grass = std::mem::take(&mut deferred_any_directional);
            scratch.reverse_vine_roots = std::mem::take(&mut reverse_vine_roots);
        }
        // C0473 — return the reusable walk collections to the scratch.
        scratch.walk_vine_roots = vine_roots;
        scratch.walk_vine_roots_seen = vine_roots_seen;
        scratch.walk_reverse_vine_roots = reverse_vine_roots;
        scratch.walk_reverse_vine_roots_seen = reverse_vine_roots_seen;
        scratch.walk_deferred_vines = deferred_vines;
        scratch.walk_deferred_grass = deferred_grass;
        scratch.walk_deferred_windy = deferred_windy;
        scratch.walk_deferred_any_directional = deferred_any_directional;
        scratch.walk_chest_positions = chest_positions;
        scratch.walk_legacy_specials = legacy_specials;
        stats.instances = stats.quads;
        stats.draw_ms = t_total.elapsed().as_secs_f32() * 1000.0;
        // A07-0254 / `Main.cs:22153-22158`: `Main.shimmerShine` is a static
        // field (set by the sliced Vector3 path when `shimmerAlpha > 0`), so
        // `DrawScratch::shimmer_shine` must survive the split-layer returns.
        scratch.shimmer_shine = shimmer_shine;
        return stats;
    }

    // a16-mv1-1: the split `NonSolid` callback parked the hanging-object
    // cells; the C# `PostDrawTiles(false)` batch opens with
    // `DrawMultiTileVines()` (`TileDrawing.cs:426`), before its own
    // `DrawTrees`/`DrawVines` (`:433-435`).
    if tile_filter == TileFilter::ScreenExtras && !scratch.multi_tile_vines.is_empty() {
        let jar_ctx = crate::render::multi_tile_vines::JarIconCtx {
            ess_scale: *ess_scale,
            misc_counter: player.map_or(0, |p| p.misc_counter),
            player_colors: crate::ui::PlayerColors::from_player(player),
        };
        for v in std::mem::take(&mut scratch.multi_tile_vines) {
            stats.quads += crate::render::multi_tile_vines::draw_vine_cell(
                r, lookups, atlas, world, &v.tile, &v.dd, v.tf, &v.sw, v.tlx, v.tly,
                v.tx, v.ty, v.tint, anim_time, params, v.shared_seed, &jar_ctx,
            );
        }
    }
    // c20994-c20996: the `ScreenExtras` half replays the same
    // `PostDrawTiles(false)` bucket order: `DrawMultiTileVines` → `:427`
    // `DrawMultiTileGrass` → `:431` `DrawGrass` → trees below.
    if tile_filter == TileFilter::ScreenExtras && !scratch.multi_tile_grass.is_empty() {
        for g in std::mem::take(&mut scratch.multi_tile_grass) {
            stats.quads += draw_multi_grass_cell(r, lookups, atlas, &g);
        }
    }
    if tile_filter == TileFilter::ScreenExtras && !scratch.windy_grass.is_empty() {
        for g in std::mem::take(&mut scratch.windy_grass) {
            stats.quads += draw_windy_grass_cell(r, lookups, atlas, &g);
        }
    }
    // C0477: `DrawAnyDirectionalGrass` (`TileDrawing.cs:432`) replays after
    // `DrawGrass` and before `DrawTrees` on the split `ScreenExtras` half too.
    if tile_filter == TileFilter::ScreenExtras && !scratch.any_directional_grass.is_empty() {
        for g in std::mem::take(&mut scratch.any_directional_grass) {
            stats.quads += draw_any_directional_grass_cell(r, &g);
        }
    }
    // Direct-screen extras only: the fused `All` path already emitted these at
    // the `PostDrawTiles(false)` seam above (after the non-solid composite);
    // this tail site is the `TR_LAYER_TARGETS` `ScreenExtras` half.
    if tile_filter == TileFilter::ScreenExtras && !crate::env::no_foliage() {
        stats.foliage = draw_tree_foliage(
            r,
            world,
            lookups,
            light,
            style,
            anim_time,
            wind,
            tree_wind_counter,
            tile_draw_rand,
            main_rand,
            gore,
            emit_effects,
            // J7-1: `Main.mouseTextColor` feeds the treeStyle-14 light pulse
            // (`TileDrawing.cs:8124`), and the sources ride the scratch list
            // the next light compute consumes.
            params.mouse_text_color,
            &mut scratch.tree_lights,
            show_invisible_blocks,
            x0,
            y0,
            x1,
            y1,
        );
    }
    // `TileDrawing.PostDrawTiles`' `DrawTrees` → `DrawVines` →
    // `DrawReverseVines` order (`TileDrawing.cs:428-430`) runs at the
    // `PostDrawTiles(false)` seam above for the fused path; this tail site is
    // only the opt-in `ScreenExtras` half, which reads the roots the tile2
    // callback parked. The multi-tile-vine pass (`:421`) is the furniture lane
    // (d57 / g31 drains).
    if tile_filter == TileFilter::ScreenExtras {
        vine_roots = std::mem::take(&mut scratch.vine_roots);
        reverse_vine_roots = std::mem::take(&mut scratch.reverse_vine_roots);
    }
    if tile_filter == TileFilter::ScreenExtras && !vine_roots.is_empty() {
        stats.quads += crate::render::vines::draw_vines(
            r,
            world,
            lookups,
            atlas,
            light,
            style,
            anim_time,
            wind,
            vine_wind_counter,
            &vine_roots,
            show_invisible_blocks,
            player.is_some_and(|p| p.biome_sight),
            world.seeds.contains(tr_core::seeds::SeedFlags::REMIX),
            emit_effects,
            tile_draw_rand,
            dust,
            main_rand,
            orb_ctx,
        );
    }
    // `DrawVines(); DrawReverseVines();` (`TileDrawing.cs:434-435`): the
    // rising-vine (549) strips replay right after the hanging vines in the
    // same `PostDrawTiles(false)` batch, matching the fused seam.
    if tile_filter == TileFilter::ScreenExtras && !reverse_vine_roots.is_empty() {
        stats.quads += crate::render::vines::draw_reverse_vines(
            r,
            world,
            lookups,
            atlas,
            light,
            style,
            anim_time,
            wind,
            vine_wind_counter,
            &reverse_vine_roots,
            show_invisible_blocks,
        );
    }
    // c20875: the split `ScreenExtras` block replays the C# order
    // `DoDraw_Tiles_NonSolid` (`Main.cs:64998`, whose `DrawTileEntities(false)`
    // is `PostDrawTiles(false)`: the multi-tile vines / foliage / vines above)
    // → `DoDraw_Waterfalls` (`:64999`) → `DoDraw_DrawNPCsBehindTiles`
    // (`:65011`, only without the Hunter Potion — with `detectCreature` the
    // pass rides the `Screen` tail, `:65014-65017`). The fused `All` path runs
    // the same order at its own seam above.
    if tile_filter == TileFilter::ScreenExtras {
        emit_waterfall_quads(
            r,
            lookups,
            params.time_for_visuals,
            &mut stats,
            std::mem::take(&mut scratch.waterfall_quads),
        );
        if !detect_creature {
            draw_phase("npcs_behind_tiles");
            stats.quads += draw_npcs(
                r,
                npc_assets,
                npcs,
                light,
                style,
                anim_time,
                camera,
                zoom,
                screen,
                crate::render::entities::NpcDrawPass::BehindTiles,
                empress_ctx,
                None,
                latest_filter_strength,
                Some(&*lookups),
                main_rand,
            );
        }
        stats.instances = stats.quads;
        stats.draw_ms = t_total.elapsed().as_secs_f32() * 1000.0;
        // A07-0254 / `Main.cs:22153-22158`: persist `Main.shimmerShine`
        // across the ScreenExtras early return too.
        scratch.shimmer_shine = shimmer_shine;
        // C0473 — return the reusable walk collections to the scratch.
        scratch.walk_vine_roots = vine_roots;
        scratch.walk_vine_roots_seen = vine_roots_seen;
        scratch.walk_reverse_vine_roots = reverse_vine_roots;
        scratch.walk_reverse_vine_roots_seen = reverse_vine_roots_seen;
        scratch.walk_deferred_vines = deferred_vines;
        scratch.walk_deferred_grass = deferred_grass;
        scratch.walk_deferred_windy = deferred_windy;
        scratch.walk_deferred_any_directional = deferred_any_directional;
        scratch.walk_chest_positions = chest_positions;
        scratch.walk_legacy_specials = legacy_specials;
        return stats;
    }
    // W4-g31 attach phase (UNION-CONTRACT-tilepass §8): the TR_TILEPASS
    // SHADOW attach — the union's draw_layer/post_draw_tiles drivers run
    // at the C# PostDrawTiles position (after the fused walk + the inline
    // foliage/vine passes, before the NPC pass) over the same camera
    // rect, PLAN-ONLY: no sprites pushed, a separate _rand stream (the
    // fused pass's roll stream is never passed in), no shared state
    // mutated, the G6 key untouched. Default
    // OFF — unset the pin and zero union code runs here. The pixel
    // binding (the fused loop split into the two draw_layer calls) is
    // §8's merge script.
    if crate::env::tilepass_shadow() {
        let shadow_inputs = crate::render::tile_attach::ShadowInputs {
            camera,
            zoom,
            screen,
            // The fused pass's pinned-default convention (the
            // HIGH_LIGHT/MEDIUM_LIGHT constants at :425): the adaptive
            // App.gfx_quality.quality threads in at the pixel merge (§8).
            gfx_quality: 0.5,
            grass_counter: grass_wind_counter,
            sunflower_counter: sunflower_wind_counter,
            vine_counter: vine_wind_counter,
            anim_time,
            sparkle_seed,
            disco: params.disco,
            // `TileDrawing.cs:498-499` / `:474` — the live martian bounce and
            // the stepper-based emit gate (a16-ta1-1); `masterColor` has no
            // `draw_tiles` argument yet (only the preview plan reads it), so
            // the shadow keeps 0.0 there until the parameter is threaded.
            martian_light,
            allow_emit_effects: emit_effects,
            master_color: 0.0,
            show_invisible: show_invisible_blocks,
            // `Main.drawToScreen = Lighting.UpdateEveryFrame` (`Main.cs:
            // 63436-63443`, `Lighting.cs:77-87`): the fused pass's own
            // Retro/Trippy predicate (`line 1454` above).
            draw_to_screen,
            // `_perspectivePlayer.biomeSight` (`TileDrawing.cs:9281`) —
            // the same live flag the fused `draw_vines` call threads.
            biome_sight: player.is_some_and(|p| p.biome_sight),
            // `Main.timeForVisualEffects` (`Main.cs:1280`) — the exact tick
            // clock for the 660 fairy-jar hue (`TileDrawing.cs:9715`, A07-0246).
            time_for_visuals: params.time_for_visuals,
            // `_perspectivePlayer` vision-changer flags (`TileDrawing.cs:
            // 8666`/`:8689`, A07-0115): the same live player flags the fused
            // `DrawSingleTile` chain reads.
            danger_sense: player.is_some_and(|p| p.danger_sense),
            find_treasure: player.is_some_and(|p| p.find_treasure),
            ice_skates: player.is_some_and(|p| p.ice_skates()),
            fire_walk: player.is_some_and(|p| p.fire_walk),
        };
        let shadow = crate::render::tile_attach::run_shadow(
            world, wind, light, &shadow_inputs,
        );
        log::info!("TILEPASS shadow: {}", shadow.summary());
    }
    // a13-draw-03-1: the direct-screen entity tail replays
    // `DoDraw_DrawNPCsBehindTiles` at its post-solid slot when the Hunter
    // Potion sets `detectCreature` (`Main.cs:65014-65017`) — the
    // `ScreenExtras` half above skips it in that case.
    if tile_filter == TileFilter::Screen && detect_creature {
        draw_phase("npcs_behind_tiles");
        stats.quads += draw_npcs(
            r,
            npc_assets,
            npcs,
            light,
            style,
            anim_time,
            camera,
            zoom,
            screen,
            crate::render::entities::NpcDrawPass::BehindTiles,
            empress_ctx,
            None,
            latest_filter_strength,
            Some(&*lookups),
            main_rand,
        );
    }
    // a13-frame-02-4 — `Main.DrawPlayers_BehindNPCs()` (`Main.cs:65018`; the
    // cache path's twin is `:58604-58608`): a player whose
    // `Player.isLockedToATile` (sitting or sleeping, `Player.cs:4007-4015`)
    // draws BEFORE `DrawNPCs()`, so the NPC layers occlude the seat. Everyone
    // else draws after the projectiles (`DrawPlayers_AfterProjectiles`,
    // `:63961`). The split is `RefreshPlayerDrawOrder`
    // (`Main.cs:22692-22710`). The port's remote snapshots carry no seat
    // state, so only the local player splits.
    let local_player_locked = entity_player.is_some_and(|p| p.sitting || p.sleeping);
    if local_player_locked {
        if let Some(p) = entity_player {
            draw_phase("players_behind_npcs");
            stats.quads += draw_local_player(
                r,
                player_assets,
                lookups,
                p,
                held,
                armor,
                light,
                style,
                anim_time,
                camera,
                zoom,
                screen,
                main_rand,
                params.mouse_text_color,
                world,
                liquid_color,
                net_mode,
            );
        }
    }
    // Main.cs:65108 - normal NPC pass (non-behind-tiles).
    // PP4: the `DrawNPCDirect` bone-arm tip puffs (`Main.cs:23171-23176` /
    // `:23254-23259`) are draw-path spawns. They ride the frame's
    // `main_rand` (the `Main.rand` stand-in) and the C#
    // `FocusHelper.AllowMiscDustEffects` gate (`!DrawnThisUpdate`,
    // `FocusHelper.cs:39` — `Main.cs:23170`/`:23253`), NOT the
    // `_isActiveAndNotPaused` `emit_effects` (a18-mb1-1).
    crate::main_dust_b::spawn_bone_arm_dust(
        npcs,
        main_rand,
        dust,
        spawn_ctx,
        world,
        allow_misc_dust,
    );
    // Main.cs:65108 - normal NPC pass (non-behind-tiles). The party
    // hats ride it (`Main.DrawNPCExtras`, W4-c39): the colour hash reads the
    // moon phase + day flag, the strip rides the lookups.
    draw_phase("npcs");
    stats.quads += draw_npcs(
        r,
        npc_assets,
        npcs,
        light,
        style,
        anim_time,
        camera,
        zoom,
        screen,
        crate::render::entities::NpcDrawPass::Front,
        empress_ctx,
        Some((party_is_up, world.moon_phase, world.day_time, &*lookups)),
        latest_filter_strength,
        Some(&*lookups),
        main_rand,
    );
    // `Main.cs:65109` — `DrawCachedNPCs(this.DrawCacheNPCProjectiles,
    // behindTiles: false)` runs immediately after the normal NPC pass: the
    // solar pillar's flare (516) and goop (519).
    draw_phase("npcs_projectiles");
    stats.quads += draw_npcs(
        r,
        npc_assets,
        npcs,
        light,
        style,
        anim_time,
        camera,
        zoom,
        screen,
        crate::render::entities::NpcDrawPass::NPCProjectiles,
        empress_ctx,
        None,
        latest_filter_strength,
        Some(&*lookups),
        main_rand,
    );
    // The fused `All` walk stops its world pass at `npcs_projectiles`: the
    // C# `DoDraw` draws the after-projectile tail — `DrawPlayers_AfterProjectiles`
    // (`Main.cs:63961`), the cached over-player NPCs (`:63968`), the
    // `essScale` drift (`:63969-63982`), `DrawItems` (`:63983`) and the
    // foreground `DrawWaters` (`:64005`) — AFTER `DrawProjectiles` (`:63956`)
    // and around `DrawRain`/`DrawGore`/`DrawDust` (`:63984-63998`). Those
    // run from `frame/draw.rs`'s per-frame range now (c1443-c1447), before
    // the rain and wires passes. The split tile filters (`Screen` /
    // `ScreenExtras` / `ScreenBehindNonSolid`, the layer-targets
    // direct-screen blocks) keep the entity tail here; the foreground water
    // is drawn by those paths' own water composite.
    if tile_filter != TileFilter::All {
        stats.quads += draw_post_projectile_players_and_npcs(
            r,
            world,
            lookups,
            player_assets,
            entity_player,
            held,
            armor,
            light,
            style,
            anim_time,
            camera,
            zoom,
            screen,
            main_rand,
            remote,
            npc_assets,
            npcs,
            latest_filter_strength,
            params.mouse_text_color,
            atlas,
            liquid_color,
            net_mode,
        );
        // A07-0172 / `Main.cs:63969-63982`: the `Main.essScale` drift runs
        // AFTER `DrawPlayers_AfterProjectiles` (`:63961`) + the cached
        // over-player NPCs (`:63968`) and BEFORE `DrawItems` (`:63983`),
        // behind `!Main.gamePaused`. The fused `All` walk steps the field in
        // `frame/draw.rs`'s per-frame tail; the split `Screen` block (the
        // only filter that reaches this tail) steps it here.
        if !game_paused {
            crate::item_lights::update_ess_scale(ess_scale, ess_dir);
        }
        // `Main.DrawItems` (`Main.cs:62278`) - the dropped items are drawn
        // AFTER the players and the NPCs.
        for it in items {
            // W4-g15 lane 5 — the mana-crystal pulse reads `Main.mouseTextColor`
            // (`Main.cs:38724-38725`); it rides `params` (the same value the
            // torch/lava light pulses read, already in the G6 `light_params`).
            stats.items += it.draw(
                r,
                lookups,
                light,
                style,
                anim_time,
                params.mouse_text_color,
                *ess_scale,
                params.disco,
                player.map_or(0, |pl| pl.misc_counter),
                crate::ui::PlayerColors::from_player(player),
            );
        }
    }
    if let Some((tx, ty)) = edit_target {
        let white = r.white_uv();
        let pos = [tx as f32 * TILE_PX, ty as f32 * TILE_PX];
        let c = [1.0, 1.0, 1.0, 0.55];
        for (dx, dy, w, h) in [
            (0.0, 0.0, 16.0, 1.0),
            (0.0, 15.0, 16.0, 1.0),
            (0.0, 0.0, 1.0, 16.0),
            (15.0, 0.0, 1.0, 16.0),
        ] {
            r.push_sprite([pos[0] + dx, pos[1] + dy], [w, h], white, c);
        }
    }
    stats.instances = stats.quads
        + stats.dark_rects
        + stats.foliage
        + stats.liquids
        + stats.waterfalls
        + stats.items;
    stats.draw_ms = t_total.elapsed().as_secs_f32() * 1000.0;
    scratch.shimmer_shine = shimmer_shine;
    // C0473 — return the reusable walk collections to the scratch.
    scratch.walk_vine_roots = vine_roots;
    scratch.walk_vine_roots_seen = vine_roots_seen;
    scratch.walk_reverse_vine_roots = reverse_vine_roots;
    scratch.walk_reverse_vine_roots_seen = reverse_vine_roots_seen;
    scratch.walk_deferred_vines = deferred_vines;
    scratch.walk_deferred_grass = deferred_grass;
    scratch.walk_deferred_windy = deferred_windy;
    scratch.walk_deferred_any_directional = deferred_any_directional;
    scratch.walk_chest_positions = chest_positions;
    scratch.walk_legacy_specials = legacy_specials;
    stats
}

/// `WallDrawing.DrawWalls` (`Main.DrawWalls`, the wall half of
/// `Main.RenderWallsAndBlacks`, `Main.cs:58056-58091`): the whole wall layer,
/// drawn before the tile layer. Each frame is a 32x32 sprite placed 8 px
/// up/left of the cell so neighbouring walls join without seams. S1-G-13
/// consumers: extracted verbatim from the fused `draw_tiles` loop so the
/// wallTarget callback drives the SAME pass; the fused default calls the
/// sighted twin at the identical site (the draw order is unchanged).
///
/// R-1 (fix/r1-walls): this is the ONE wall dispatch. The fused path used to
/// carry a re-inlined copy of the loop beside this call, drawing every wall
/// twice, and that copy also ran in every split half; the duplicate is gone.
///
/// The layer callbacks (`app/layer_targets.rs`) and the capture wall pass
/// (`app/capture_render.rs`, A07-0142) call [`draw_wall_layer_with_sight`]
/// directly with their live sight/gfxQuality values. This wrapper is only the
/// default-1.0 fallback for callers that carry no live adaptive value (the
/// `LayerFrame::show_invisible_blocks` gap noted in R-1; kept for tests that
/// pin its C# default).
#[allow(dead_code)]
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_wall_layer(
    r: &mut SpriteRenderer,
    world: &World,
    lookups: &mut assets::Lookups,
    atlas: Option<&Atlas>,
    light: &LightMap,
    style: &LightStyle,
    anim_time: f32,
    // c20901/p01971: `Main.timeForVisualEffects` (see `draw_wall_layer_with_sight`).
    time_for_visuals: f64,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    show_invisible_blocks: bool,
    disco: [u8; 3],
    stats: &mut TileDrawStats,
    // `Main.shimmerAlpha == 1` suppresses the wall black (`Main.cs:59569`):
    // the capture threads its live shimmer alpha here.
    black_off: bool,
    // c20962/c20963: `Main.DoUpdate_AnimateWalls` tick count (see
    // `DrawScratch::wall_anim_ticks`), replacing the `anim_time * 60`
    // frame-clock derivation.
    wall_anim_ticks: i32,
    // A07-0259: `DebugOptions.ShowUnbreakableWall` (`DebugOptions.cs:38`,
    // `WallDrawing.cs:265`; default false).
    show_unbreakable_wall: bool,
) {
    draw_wall_layer_with_sight(
        r,
        world,
        lookups,
        atlas,
        light,
        style,
        anim_time,
        time_for_visuals,
        // `Main.gfxQuality` defaults to `1f` (`Main.cs:1036`); this wrapper
        // carries no live adaptive value, so pass the C# default (the old
        // hardcoded 0.0 was the lowest tier, not the default; c2235).
        1.0,
        x0,
        y0,
        x1,
        y1,
        show_invisible_blocks,
        disco,
        stats,
        // `Main.shimmerAlpha == 1` suppresses the wall black (`Main.cs:59569`).
        black_off,
        wall_anim_ticks,
        show_unbreakable_wall,
    );
}

/// A07-0255: the wall ids whose source row `wall_anim_frame` animates
/// (`Main.DoUpdate_AnimateWalls`, `Main.cs:19611-19823`); the cached
/// world-range key gates its `wall_anim_ticks` contribution on one being in
/// the draw-loop rect (`app/frame/draw.rs`).
pub(crate) fn wall_is_animated(wall: u16) -> bool {
    matches!(
        wall,
        136 | 137 | 144 | 168 | 169 | 172 | 225 | 226 | 227 | 242 | 243 | 347 | 357 | 365
    )
}

/// `Main.DoUpdate_AnimateWalls` (`Main.cs:19611-19823`): the source-row frame
/// for an animated wall. `ticks` is the integer count of fixed 60 Hz updates
/// (`DrawScratch::wall_anim_ticks`), frozen on focus-pause/capture like the
/// C# animator (c20962/c20963).
fn wall_anim_frame(wall: u16, ticks: i32, x: i32, y: i32) -> i32 {
    let t = ticks.max(0);
    let simple = |period: i32, wrap: i32| (t / period) % wrap;
    match wall {
        357 => simple(5, 8),
        365 => simple(8, 8),
        136 | 227 | 168 | 169 => simple(5, 8),
        137 | 226 | 172 | 347 => simple(10, 8),
        225 => simple(5, 2),
        // `:121-126`: the disco walls use their counter plus the cell offsets.
        242 | 243 => ((t + x * 11 + y * 27).rem_euclid(160)) / 20,
        // `:144`'s replay ladder (`Main.cs:19735-19822`): the counter is
        // incremented BEFORE the checks, so the k-th update tests
        // `counter(k) = ((k - 1) mod 181) + 1` (the reset `> 5 * (16 + 10*2)`
        // at `:19819-19822` keeps c = 181 in the frame-0 tail, then the next
        // update restarts at c = 1). `1 + (t - 1).rem_euclid(181)` yields
        // c = 181 (frame 0) at t = 0, c = 1 at t = 1, c = 5 (frame 2) at
        // t = 5; 61 of the 181 ticks are frame 0 (c = 1..4 via the `c/5 == 0`
        // head, and 125..181 via the `_ => 0` tail).
        144 => {
            let c = 1 + (t - 1).rem_euclid(181);
            match c / 5 {
                0 => 0,
                1 => 2,
                2 => 3,
                3 => 4,
                4 => 5,
                5 => 6,
                6 => 7,
                7..=17 => 8,
                18 => 7,
                19 => 6,
                20 => 5,
                21 => 4,
                22 => 3,
                23 => 2,
                24 => 1,
                _ => 0,
            }
        }
        _ => 0,
    }
}

/// The wall pass with the frame's sight value (`Main.ShouldShowInvisibleBlocks
/// AndWalls`, `Main.cs:58023-58030`). Split out only so the fused path can
/// pass `draw_tiles`' live `show_invisible_blocks` without touching the
/// layer-callback signatures (R-1). `gfx_quality` is `Main.gfxQuality` for the
/// outline thresholds (`WallDrawing.cs:62-73`); the fused, split-layer and
/// capture paths pass the live adaptive value, only the `draw_wall_layer`
/// wrapper passes the C# default `1f` (`Main.cs:1036`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_wall_layer_with_sight(
    r: &mut SpriteRenderer,
    world: &World,
    lookups: &mut assets::Lookups,
    atlas: Option<&Atlas>,
    light: &LightMap,
    style: &LightStyle,
    anim_time: f32,
    // c20901/p01971: `Main.timeForVisualEffects` for the 347 wall-shimmer
    // glitter (`GlowMask[361]`); threaded from `LightParams::time_for_visuals`.
    time_for_visuals: f64,
    gfx_quality: f32,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    show_invisible: bool,
    disco: [u8; 3],
    stats: &mut TileDrawStats,
    // a16-t01-1: `Main.shimmerAlpha == 1` suppresses the wall black
    // (`DrawBlackHelper.EndStrip`, `DrawBlackHelper.cs:32`).
    black_off: bool,
    // c20962/c20963: integer count of `Main.DoUpdate_AnimateWalls` calls
    // (`DrawScratch::wall_anim_ticks`).
    wall_anim_ticks: i32,
    // A07-0259: `DebugOptions.ShowUnbreakableWall` (`DebugOptions.cs:38`):
    // when set, a wall-350 cell is not hidden by `FullTile`
    // (`WallDrawing.cs:265-268`). Default false (the debug toggle is unported).
    show_unbreakable_wall: bool,
) {
    if !crate::env::walls_enabled() {
        return;
    }
    // `Main.DrawWalls` runs on `Main.tileBatch` as its own batch (`SetLayer`/
    // `Draw` per cell, `WallDrawing.cs:108-176`), closed by the
    // `RestartLayeredBatch` (`:205`). In the port's fused world range the
    // pre-wall passes (background water / Moon Moon NPCs) already pushed
    // unlayered sprites, so the wall pass opens its own TileBatch pass here �?"
    // without it the first dark strip's `SetLayer` (`emit_dark_run`) trips
    // the first-layer-after-sprites guard (`TileBatch.cs:246-250`).
    r.begin_tile_batch();
    // c20962/c20963: `Main.DoUpdate_AnimateWalls` (`Main.cs:19611-19823`)
    // ticks once per fixed 60 Hz update (frozen on focus-pause/capture), so
    // the wall phase reads the update counter, never `anim_time`.
    let ticks = wall_anim_ticks;
    let width = world.width as usize;
    // B02: the wall pass owns its own black strip (`WallDrawing.cs:104-115`'s
    // `DrawOwnBlacks` arm -> `drawBlackHelper.DrawBlack`); it no longer rides
    // the tile pass, so an AIR cell with a wall (which the tile walk drops via
    // `active()`) still paints the wall black.
    let white = r.white_uv();
    // A07-0124 / `WallDrawing.cs:49-52` + `TileDrawingBase.cs:28-30`: the
    // blend outlines go to `Main.spriteBatch`, which `TileDrawingBase.End`
    // flushes AFTER `Main.tileBatch.End()` — every outline quad draws over
    // the whole wall pass, never inline under the next cell's 32x32 wall.
    // Collected here in cell order and pushed after `r.end_tile_batch()`.
    let mut outline_quads: Vec<([f32; 2], [f32; 2], [f32; 4], [f32; 4])> = Vec::new();
    // `WallDrawing.DrawWalls`'s loop is exclusive (`WallDrawing.cs:80-82`:
    // `i < lastTileY`, `j < lastTileX`); the old `..=` drew one extra row/col.
    for ty in y0..y1 {
        let mut run_start = -1i32;
        for tx in x0..x1 {
            if tx < 0 || ty < 0 || tx >= world.width || ty >= world.height {
                // A gap (the world edge) ends the row's strip.
                if run_start >= 0 {
                    emit_dark_run(r, white, run_start, tx - 1, ty, stats, black_off, 0);
                    run_start = -1;
                }
                continue;
            }
            let tile = &world.tiles[ty as usize * width + tx as usize];
            // C0096: one `World.extras_at` read per wall cell feeds every
            // wall gate below (`invisible_wall`, `invisible_block`,
            // `fullbright_wall`, `wall_paint`), like C#'s `Tile` bit fields.
            let extras = world.extras_at(ty as usize * width + tx as usize);
            if !wall_visible(
                tile.wall,
                extras & EXTRAS_INVISIBLE_WALL != 0,
                show_invisible,
            ) {
                if run_start >= 0 {
                    emit_dark_run(r, white, run_start, tx - 1, ty, stats, black_off, 0);
                    run_start = -1;
                }
                continue;
            }
            // `WallDrawing.cs:91` evaluates `FullTile` BEFORE the echo gates,
            // and before the colour/black test; a covered wall paints nothing.
            if tile_hides_wall(world, tx, ty, extras, show_invisible, show_unbreakable_wall) {
                stats.walls_culled += 1;
                if run_start >= 0 {
                    emit_dark_run(r, white, run_start, tx - 1, ty, stats, black_off, 0);
                    run_start = -1;
                }
                continue;
            }
            // `WallDrawing.cs:96-103`: a Glow-coated wall and the Echo wall
            // 318 both repaint white BEFORE the black test (`:104-115`), so
            // they draw even in an unlit cell (J1-5).
            let wall_white = extras & EXTRAS_FULLBRIGHT_WALL != 0 || tile.wall == WALL_ECHO;
            if light_is_zero(light.get(tx, ty), style.brightness) && !wall_white {
                // B02 + a16-t06-3: `DrawOwnBlacks` paints EVERY zero-light
                // wall black, independent of the tile's active flag AND of
                // `WallID.Sets.Transparent` — `WallDrawing.cs:106-110` has no
                // transparency test (that set only gates the corner-colour
                // sprite path, `:129`). Only contiguous dark cells merge into
                // one strip per row.
                if run_start < 0 {
                    run_start = tx;
                }
                stats.dark_cells += 1;
                continue;
            }
            // A lit/white wall ends the dark run.
            if run_start >= 0 {
                emit_dark_run(r, white, run_start, tx - 1, ty, stats, black_off, 0);
                run_start = -1;
            }
            // l8-assets L8-3: a wall type placed after the atlas build has no
            // packed `Wall_<wall>` sheet; request it for the safe-point repack
            // (`WallDrawing.cs:118`). The C# black arm runs before LoadWall,
            // so a dark cell was already handled above.
            if lookups
                .walls
                .get(tile.wall as usize)
                .and_then(|w| w.as_ref())
                .is_none()
            {
                lookups.missing_walls.insert(tile.wall);
                continue;
            }
            let frame = wall_anim_frame(tile.wall, ticks, tx, ty);
            let Some(wf) = lookups.wall_tex(tile.wall, tile.wall_col(), tile.wall_row(), frame)
            else {
                continue;
            };
            // The 32 px sprite is centred on the 16 px cell (`x*16 - 8`), like
            // `new Vector2(j * 16 - 8, i * 16 - 8)` in the original.
            // `WallDrawing.cs:127-175`: the corner-colour path only for
            // NotRetro, non-`wallLight` walls (except 241 and the transparent
            // 88..=93 band) on a non-solid cell; everything else is flat.
            let solid_cell = crate::drawdata_cases_a::solid_tile(world, tx, ty);
            // `WallDrawing.cs:129`: `tile.wall != 241 && (tile.wall < 88 ||
            // tile.wall > 93)` — the `WallID.Sets.Transparent` band (a16-t06-3
            // keeps `wall_transparent` live as that predicate).
            let flat = !(style.sliced_blocks
                && !td::WALL_LIGHT[tile.wall as usize]
                && !wall_transparent(tile.wall)
                && !solid_cell);
            // A07-0001 / `WallDrawing.cs:119`: every drawn wall arms its own
            // batch layer `(solid << 21) | (paint << 16) | wall` BEFORE the
            // quad push. Without it the first lit wall after the pass opened
            // leaves the batch cursor unarmed and the next dark run's
            // `SetLayer` trips the first-layer guard; the 347 glitter then
            // rides the texture-change auto-increment (no second SetLayer).
            let wall_paint = extras & EXTRAS_WALL_PAINT_MASK;
            r.set_tile_layer(
                ((solid_cell as u32) << 21) | ((wall_paint as u32) << 16) | (tile.wall as u32),
                0,
            );
            stats.quads += push_wall_lit(
                r,
                [tx as f32 * TILE_PX - 8.0, ty as f32 * TILE_PX - 8.0],
                wf.uv,
                light,
                style,
                tx,
                ty,
                anim_time,
                wall_paint,
                wall_white,
                tile.wall,
                disco,
                flat,
            );
            // `WallDrawing.cs:153-158` / `:172-177`: GlowMask[361] glitter over
            // the 347 wall. Non-flat cells use the per-corner
            // `SetShimmerVertexColors_Sparkle(…, 0.7f, j, i, top: true)`; the
            // flat arm uses the single `GetShimmerGlitterColor(top, j, i) *
            // 0.7f`. Both carry alpha 0 (`LiquidRenderer.cs:770`), a pure
            // additive term under XNA's premultiplied AlphaBlend (`One,
            // OneMinusSrcAlpha`): the port's shader returns the straight tint
            // with `alpha = tex.a * color.a` (`sprite.wgsl:352/368`), so a
            // zero-alpha tint adds `tex.rgb * rgb` and leaves the wall under
            // it untouched (`a16-067`). Do NOT renormalise the rgb to
            // alpha 1 (the old `premultiply_glitter` brightened the glitter
            // by 1/max and dimmed the wall by 1-max).
            if tile.wall == 347 {
                if let Some(guv) = lookups.glow_uv(
                    "Glow_361",
                    tile.wall_col() as i32 * 36,
                    tile.wall_row() as i32 * 36 + frame * 180,
                    32,
                    32,
                ) {
                    // A07-0256: keep `Main.timeForVisualEffects` as f64.
                    let tve = time_for_visuals;
                    let pos = [tx as f32 * TILE_PX - 8.0, ty as f32 * TILE_PX - 8.0];
                    if flat {
                        let col = wall_shimmer_glitter_rgba(tx, ty, tve);
                        r.push_sprite(pos, [32.0, 32.0], guv, col);
                    } else {
                        let corners = [
                            wall_shimmer_glitter_rgba(tx, ty, tve),
                            wall_shimmer_glitter_rgba(tx + 1, ty, tve),
                            wall_shimmer_glitter_rgba(tx, ty + 1, tve),
                            wall_shimmer_glitter_rgba(tx + 1, ty + 1, tve),
                        ];
                        r.push_sprite_paint_corners(pos, [32.0, 32.0], guv, corners, 0.0, 0);
                    }
                    stats.quads += 1;
                }
            }
            // `WallDrawing.cs:62-73,176-198`: the blend-outline gate uses the
            // same White-lifted `color` the sprite was tinted with (`:95-103`),
            // against the per-channel `num2/num3/num4` thresholds — not a flat
            // 40 on the raw cell light (outlines must not vanish in a dim cell
            // or on Glow/Echo walls).
            let base = style.shade(light.get(tx, ty), tx, ty, anim_time);
            let color = if wall_white { [1.0, 1.0, 1.0] } else { base };
            // `num = (int)(120 * (1 - gfxQuality) + 40 * gfxQuality)`
            // (`WallDrawing.cs:66`); the three channel cuts (`:71-73`).
            let num = (120.0 * (1.0 - gfx_quality) + 40.0 * gfx_quality) as i32;
            let num2 = (num as f32 * 0.4) as i32;
            let num3 = (num as f32 * 0.35) as i32;
            let num4 = (num as f32 * 0.3) as i32;
            let chan = |c: f32| (c * 255.0) as i32;
            if chan(color[0]) > num2 || chan(color[1]) > num3 || chan(color[2]) > num4 {
                let here = wall_blend(tile.wall);
                let other = |x: i32, y: i32| {
                    world.tile(x, y).filter(|t| t.wall > 0).map(|t| wall_blend(t.wall))
                };
                let left = other(tx - 1, ty).is_some_and(|b| b != here);
                let right = other(tx + 1, ty).is_some_and(|b| b != here);
                let up = other(tx, ty - 1).is_some_and(|b| b != here);
                let down = other(tx, ty + 1).is_some_and(|b| b != here);
                let col = [color[0], color[1], color[2], 1.0];
                let mut edge = |sx: f32, sy: f32, w: f32, h: f32, dx: f32, dy: f32| {
                    if let Some(uv) = r.uv("Wall_Outline", sx, sy, w, h) {
                        outline_quads.push((
                            [tx as f32 * TILE_PX + dx, ty as f32 * TILE_PX + dy],
                            [w, h],
                            uv,
                            col,
                        ));
                        stats.quads += 1;
                    }
                };
                if left {
                    edge(0.0, 0.0, 2.0, 16.0, 0.0, 0.0);
                }
                if right {
                    edge(14.0, 0.0, 2.0, 16.0, 14.0, 0.0);
                }
                if up {
                    edge(0.0, 0.0, 16.0, 2.0, 0.0, 0.0);
                }
                if down {
                    edge(0.0, 14.0, 16.0, 2.0, 0.0, 14.0);
                }
            }
            stats.walls += 1;
        }
        // B02: flush the row's trailing dark strip.
        if run_start >= 0 {
            emit_dark_run(r, white, run_start, x1 - 1, ty, stats, black_off, 0);
        }
    }
    // `RestartLayeredBatch` (`WallDrawing.cs:205`) = `Main.tileBatch.Restart()`
    // (`End`): close the wall pass so the tile passes that follow keep their
    // own TileBatch state and epoch (C# `TileDrawing.Draw`'s fresh batch).
    r.end_tile_batch();
    // A07-0124: the deferred wall outlines — pushed after the wall batch
    // closed, so the cursor is disarmed and they land on the next epoch's
    // `epoch << 48` boundary: after every wall quad of this pass and before
    // any layered pass that follows (the C# `spriteBatch.End()` flush order).
    for (pos, size, uv, col) in outline_quads {
        r.push_sprite(pos, size, uv, col);
    }
}

/// `WallDrawing.DrawWalls`: a 32x32 wall sprite lit by the cell's four corner
/// colours (`Lighting.GetCornerColors`). J5-11 feeds them as PER-VERTEX colours
/// on one quad (`push_sprite_paint_corners`) instead of the old 2x2 flat split.
#[allow(clippy::too_many_arguments)]
fn push_wall_lit(
    r: &mut SpriteRenderer,
    pos: [f32; 2],
    uv: [f32; 4],
    light: &LightMap,
    style: &LightStyle,
    tx: i32,
    ty: i32,
    time: f32,
    paint: u8,
    fullbright: bool,
    wall: u16,
    disco: [u8; 3],
    flat: bool,
) -> u32 {
    let mut corners = light.corner4(tx, ty);
    if flat {
        // `WallDrawing.cs:157-168`: the flat arm draws `color`, which already
        // carries the `:96-103` White override for a Glow coating and the Echo
        // wall 318 - it must NOT fall back to the raw cell light, or those
        // walls draw black in an unlit cell (F1/B2).
        let lit = if fullbright {
            [1.0; 3]
        } else {
            light.get(tx, ty)
        };
        corners = [lit; 4];
    }
    // J5-11: the C# draws ONE 32x32 wall sprite per cell with four corner
    // vertex colours (`WallDrawing.cs:141` `Lighting.GetCornerColors`, then
    // `Main.tileBatch.Draw(..., vertices, ...)`). The quad's four vertices
    // land exactly on the 16 px cell's corners (the sprite is centred:
    // `j*16 - 8`), so per-vertex interpolation reproduces the original's
    // bilinear-ish field exactly. The old 2x2 flat-quad split approximated it
    // with `bilerp_corners`; one per-vertex quad is both faithful and cheaper.
    let colors = wall_quad_colors(corners, style, tx, ty, time, wall, fullbright, disco);
    r.push_sprite_paint_corners(pos, [32.0, 32.0], uv, colors, 0.0, paint);
    1
}

/// The wall quad's four vertex colours (`WallDrawing.cs:129-150`, `:160-170`):
/// the corner samples (`Lighting.GetCornerColors`, `:141`) — or the Glow
/// wall's `_glowPaintColors` white (`:96-99` / `:147-150`) — run through the
/// light style; then the disco walls 44/346 (`:133`/`:137`/`:165`) and the
/// 341..=345 50% white lerp (`:143-146`/`:167-169`) replace them wholesale.
/// Pure so the colour geometry is test-pinned without a GPU.
fn wall_quad_colors(
    corners: [[f32; 3]; 4],
    style: &LightStyle,
    tx: i32,
    ty: i32,
    time: f32,
    wall: u16,
    fullbright: bool,
    disco: [u8; 3],
) -> [[f32; 4]; 4] {
    // `WallDrawing.cs:147-150`: `vertices = _glowPaintColors` (pure white)
    // after the lerp; a fullbright wall is white whatever its corners were.
    let corners = if fullbright { [[1.0; 3]; 4] } else { corners };
    let mut colors = wall_vertex_colors(corners, style, tx, ty, time);
    if wall == 44 || wall == 346 {
        let c = [
            disco[0] as f32 / 255.0,
            disco[1] as f32 / 255.0,
            disco[2] as f32 / 255.0,
            1.0,
        ];
        colors = [c; 4];
    } else if (341..=345).contains(&wall) {
        // A07-0258 / `WallDrawing.cs:30-33`: `Color.Lerp(byte, White, 0.5f)`
        // works on the truncated bytes: `(byte)(b + (255 - b) * 0.5f)`.
        for c in &mut colors {
            for i in 0..3 {
                let b = (c[i] * 255.0).round() as i32;
                c[i] = ((b + 255) / 2) as f32 / 255.0;
            }
        }
    }
    colors
}

/// `LiquidRenderer.GetShimmerGlitterColor(top: true, x, y) * 0.7f`
/// (`LiquidRenderer.cs:767-772`, consumed at `WallDrawing.cs:156`/`:175`): the
/// HSL rainbow (`hslToRgb(hue, 1, 0.5)`) at the `top` opacity 0.5, alpha 0 (an
/// additive term), times the wall's 0.7. The hue is
/// `(float)(((double)(x + y/6f) + tve/30) / 6.0) % 1f`.
fn wall_shimmer_glitter(x: i32, y: i32, tve: f64) -> [f32; 3] {
    // A07-0256 / `LiquidRenderer.cs:769`: `x + y / 6f` is f32; the
    // `+ Main.timeForVisualEffects / 30.0` and `/ 6.0` widen to f64 (the
    // clock is a double, `Main.cs:1280`), then narrow to f32 for `% 1f`.
    let pos = x as f32 + y as f32 / 6.0;
    let hue = (((pos as f64 + tve / 30.0) / 6.0) as f32) % 1.0;
    let c = crate::ui::color::hsl_to_rgb(hue as f64, 1.0, 0.5, 0);
    // A07-0257 / `LiquidRenderer.cs:771` + `WallDrawing.cs:156`/`:175`: the
    // x0.5 opacity (`new Color(ToVector4() * 0.5f)`) truncates to bytes, then
    // `Color * 0.7f` truncates again.
    let half = crate::render::special_tiles::xna_scale_color(c, 0.5);
    let scaled = crate::render::special_tiles::xna_scale_color(half, 0.7);
    [
        scaled[0] as f32 / 255.0,
        scaled[1] as f32 / 255.0,
        scaled[2] as f32 / 255.0,
    ]
}

/// The 347-wall Glow_361 glitter tint with its alpha-0 additive channel
/// (`GetShimmerGlitterColor` sets `color.A = 0`, `LiquidRenderer.cs:770`).
/// Kept as raw rgb + alpha 0: the premultiplied `(One, OneMinusSrcAlpha)`
/// pipeline turns it into `dst + tex.rgb * rgb` without dimming the wall.
fn wall_shimmer_glitter_rgba(x: i32, y: i32, tve: f64) -> [f32; 4] {
    let c = wall_shimmer_glitter(x, y, tve);
    [c[0], c[1], c[2], 0.0]
}

/// `TileDrawing.cs:1709-1711` — the Rainbow Boulder (711) aura colour:
/// `Main.hslToRgb(...)`, then `color.A = 0; color *= 0.3f;`. Raw rgb (×0.3)
/// with alpha 0 is the pure additive term under the port's premultiplied
/// pipeline (same convention as the wall glitter above, `a16-067`).
fn boulder_aura_color(rgb: [f32; 3]) -> [f32; 4] {
    // C0958 — `Main.hslToRgb` already byte-quantised the channels
    // (`TileDrawing.cs:1709`); `color.A = 0; color *= 0.3f` then truncates
    // each channel to a byte, `(int)(b * 0.3f)`, before it is read back as
    // `b / 255`. Recover the source byte and apply the same truncation.
    let q = |v: f32| {
        let b = (v * 255.0).round().clamp(0.0, 255.0) as u8;
        ((b as f32 * 0.3) as u8) as f32 / 255.0
    };
    [q(rgb[0]), q(rgb[1]), q(rgb[2]), 0.0]
}

/// The four wall vertex tints (`WallDrawing.cs:141`): each `corner4` sample
/// runs through the light style (`GlobalBrightness`) and clamps, with alpha 1
/// (the wall sprite is opaque). Returned in `VertexColors` order (TL, TR, BL,
/// BR) for [`SpriteRenderer::push_sprite_paint_corners`]. Pure so the colour
/// geometry is test-pinned without a GPU.
fn wall_vertex_colors(
    corners: [[f32; 3]; 4],
    style: &LightStyle,
    tx: i32,
    ty: i32,
    time: f32,
) -> [[f32; 4]; 4] {
    let tint = |c: [f32; 3]| {
        let c = style.shade(c, tx, ty, time);
        // A07-0258 / `Lighting.cs:230-248` (`GetColor`) and `:309-327`
        // (`GetCornerColors`): the C# truncates every channel to a byte
        // `(int)(v * 255)` before the quad is pushed; the vertex colour is
        // that byte / 255, not the raw f32 light.
        let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
        [q(c[0]) as f32 / 255.0, q(c[1]) as f32 / 255.0, q(c[2]) as f32 / 255.0, 1.0]
    };
    [
        tint(corners[0]),
        tint(corners[1]),
        tint(corners[2]),
        tint(corners[3]),
    ]
}

/// `Tile.blockType()` (`Tile.cs:202-214`): 0 = flat, 1 = half-brick,
/// 2/3 = the down-slopes.
#[inline]
fn tile_block_type(t: &tr_core::Tile) -> i32 {
    if t.half_brick() {
        1
    } else {
        let slope = t.slope() as i32;
        if slope > 0 {
            slope + 1
        } else {
            0
        }
    }
}

/// `Main.wallBlend` (`Main.cs:8612-8623`, fed by `WallID.Sets.BlendType`,
/// `WallID.cs:64`): `WallID.Sets.BlendType[id]` when valid, else the wall id
/// itself. The wall-outline pass compares these.
fn wall_blend(wall: u16) -> u16 {
    match wall {
        66 | 68 | 65 => 63,
        16 | 59 | 261 => 2,
        284 => 196,
        285 => 197,
        286 => 198,
        287 => 199,
        256 => 54,
        257 => 55,
        258 => 56,
        259 => 57,
        260 => 58,
        262 => 61,
        274 => 185,
        300 => 212,
        301 => 213,
        302 => 214,
        303 => 215,
        296 => 208,
        297 => 209,
        298 => 210,
        299 => 211,
        48 | 49 | 50 | 51 | 52 | 53 | 250 | 251 | 252 | 253 | 254 | 255 | 349 => 1,
        69 => 264,
        3 => 246,
        217 => 305,
        220 => 308,
        188 => 276,
        189 => 277,
        190 => 278,
        191 => 279,
        81 | 268 => 77,
        83 => 269,
        218 => 306,
        221 => 309,
        192 => 280,
        193 => 281,
        194 => 282,
        195 => 283,
        70 => 265,
        28 => 248,
        219 => 307,
        222 => 310,
        200 => 288,
        201 => 289,
        202 => 290,
        203 => 291,
        15 => 247,
        64 => 67,
        204 => 292,
        205 => 293,
        206 => 294,
        207 => 295,
        86 => 108,
        87 => 112,
        40 => 249,
        71 => 266,
        216 => 304,
        187 => 275,
        62 => 263,
        80 => 74,
        180 => 184,
        178 => 183,
        79 => 267,
        20 => 14,
        7 | 94 | 95 => 17,
        8 | 98 | 99 => 18,
        9 | 96 | 97 => 19,
        244 => 78,
        _ => wall,
    }
}

/// `WallDrawing.FullTile` (`WallDrawing.cs:244-445`): the frame-table cull
/// that decides whether a block completely covers its wall. The old port used
/// "the frame texture is opaque", which is a different set.
fn tile_hides_wall(
    world: &World,
    x: i32,
    y: i32,
    extras: u8,
    show_invisible: bool,
    show_unbreakable_wall: bool,
) -> bool {
    // `:246`: both horizontal neighbours must exist and be flat (blockType 0).
    let Some(left) = world.tile(x - 1, y) else {
        return false;
    };
    let Some(right) = world.tile(x + 1, y) else {
        return false;
    };
    if tile_block_type(left) != 0 || tile_block_type(right) != 0 {
        return false;
    }
    let Some(tile) = world.tile(x, y) else {
        return false;
    };
    if !tile.active() {
        return false;
    }
    if world
        .frame_important
        .get(tile.kind as usize)
        .copied()
        .unwrap_or(false)
        || td::SET_DRAWS_WALLS.has(tile.kind)
    {
        return false; // `:257`.
    }
    if extras & EXTRAS_INVISIBLE_BLOCK != 0 && !show_invisible {
        return false; // `:261`.
    }
    // A07-0259 / `:265-268`: `DebugOptions.ShowUnbreakableWall && tile.wall == 350`
    // disables the FullTile cull so the unbreakable wall stays visible.
    if show_unbreakable_wall && tile.wall == 350 {
        return false;
    }
    // `:269-281`: the 740 sprawl frames never cover.
    if tile.kind == 740 {
        let (fx, fy) = (tile.frame_x, tile.frame_y);
        if (fx == 180 || fx == 198) && (0..=36).contains(&fy) {
            return false;
        }
        if (108..=144).contains(&fx) && (fy == 18 || fy == 36) {
            return false;
        }
    }
    if !(td::TILE_SOLID.has(tile.kind) && !td::TILE_SOLID_TOP.has(tile.kind)) {
        return false; // `:282`.
    }
    let (fx, fy) = (tile.frame_x, tile.frame_y);
    if td::LARGE_FRAMES[tile.kind as usize] > 0 {
        // `:286-298`.
        if fy == 18 || fy == 108 {
            if (18..=54).contains(&fx) || (108..=144).contains(&fx) {
                return true;
            }
        }
        return false;
    }
    match fy {
        0 => (180..=198).contains(&fx),
        18 => {
            (18..=54).contains(&fx) || (108..=144).contains(&fx) || (180..=198).contains(&fx)
        }
        36 => (108..=144).contains(&fx) || (180..=198).contains(&fx),
        // `:334-433`: the long 90..=180 strip.
        90..=180 => fx <= 54 || (144..=216).contains(&fx),
        198 => (108..=144).contains(&fx),
        _ => false,
    }
}

/// Bilinear sample of `LightMap::corner4` (TL, TR, BL, BR).
#[inline]
pub(crate) fn bilerp_corners(c: [[f32; 3]; 4], u: f32, v: f32) -> [f32; 3] {
    let mut out = [0.0f32; 3];
    for k in 0..3 {
        let top = c[0][k] + (c[1][k] - c[0][k]) * u;
        let bottom = c[2][k] + (c[3][k] - c[2][k]) * u;
        out[k] = top + (bottom - top) * v;
    }
    out
}

/// Tint and push one flat-lit sprite.
#[allow(clippy::too_many_arguments)]
#[inline]
/// The plain flat arm's source rect: C#'s `normalTileRect`, the ONE rectangle
/// `TileDrawing.DrawSingleTile`'s switch mutates (`TileDrawing.cs:1016`); the
/// plain arm (`:1739-1742`) and the half-brick arm (`:1663`, a16-t07-2) are
/// its two draw sites. That is why case 80's biome-cactus row shift (`src_y_shift`,
/// `:1132-1147`) applies here and to no other arm — the slice, slope and edge
/// arms rebuild their rects from `tileFrameX/Y + addFrX/addFrY` and stay
/// unshifted.
fn flat_src_uv(
    dd: &tr_core::drawdata::TileDrawData,
    tile: &tr_core::tile::Tile,
    tf: assets::FrameTex,
    atlas: Option<&Atlas>,
    lookups: &assets::Lookups,
) -> [f32; 4] {
    if dd.src_y_shift == 0 {
        return tf.uv;
    }
    atlas
        .and_then(|a| {
            lookups.rect_uv(
                a,
                tile.kind,
                dd.frame_x_override.unwrap_or(tile.frame_x) + dd.add_fr_x,
                dd.frame_y_override.unwrap_or(tile.frame_y) + dd.add_fr_y + dd.src_y_shift,
                dd.width.max(16) as u32,
                dd.height.max(16) as u32,
            )
        })
        .unwrap_or(tf)
        .uv
}

/// W4-g80: the `case 160/692` final colour (`TileDrawing.cs:1090-1100`):
/// `Color color = new Color(Main.DiscoR, Main.DiscoG, Main.DiscoB, 255)`
/// (the 3-byte ctor sets alpha 255), then `if (tileCache.inActive()) color =
/// tileCache.actColor(color)` — the `Color` overload's double 0.4 truncating
/// multiply (`Tile.cs:272-280`), alpha preserved. Returned as the instance
/// tint (the WGSL multiplies the sRGB bytes in gamma space, S1-G-4).
fn disco_final_color(disco: [u8; 3], inactive: bool) -> [f32; 4] {
    let mut c = [disco[0], disco[1], disco[2], 255u8];
    if inactive {
        c = tr_core::drawdata::act_color_bytes(c);
    }
    [
        c[0] as f32 / 255.0,
        c[1] as f32 / 255.0,
        c[2] as f32 / 255.0,
        c[3] as f32 / 255.0,
    ]
}

/// A07-0260 / `TileDrawing.cs:1086-1088`: cobwebs (`51`/`697`) replace
/// `finalColor` with XNA `tileLight * 0.5f` — per-channel byte truncation
/// including alpha (`(int)(255 * 0.5f) = 127`). [`cell_light`] already stores
/// those bytes; they are drawn verbatim so `dd.light_scale = 0.5` (kept for
/// the other drawdata consumers) is not applied a second time in float.
fn cobweb_final_override(kind: u16, final_bytes: [u8; 4]) -> Option<[f32; 4]> {
    matches!(kind, 51 | 697).then(|| {
        [
            final_bytes[0] as f32 / 255.0,
            final_bytes[1] as f32 / 255.0,
            final_bytes[2] as f32 / 255.0,
            final_bytes[3] as f32 / 255.0,
        ]
    })
}

/// `DrawSingleTile_SlicedBlock`'s `drawData.tileLight` tier input
/// (`TileDrawing.cs:879` → `:897-963` → `:978`, compared at `:3524`/`:3605`).
/// `Lighting.GetColor` (`Lighting.cs:222-238`) truncates the CONTINUOUS
/// `LightMap` float to bytes ONCE: `(int)(raw * GlobalBrightness * 255)`.
/// Feeding the pre-quantised `u8` map bytes (raw × 255 floored) back through
/// [`tr_render::quality_light::tile_light_bytes`] multiplied the rounding
/// error by `GlobalBrightness` (raw 0.5 @ 1.2 → C# 153, pre-quantised 127 ×
/// 1.2 = 152; c2239). The vision floors and `DrawTiles_GetLightOverride`
/// rewrites then run in byte space, exactly like the C# chain.
#[allow(clippy::too_many_arguments)]
fn tile_light_tier_bytes(
    raw: [f32; 3],
    brightness: f32,
    danger: bool,
    spelunkable: bool,
    sight_color: Option<[u8; 3]>,
    kind: u16,
    frame_x: i16,
    frame_y: i16,
    fullbright_block: bool,
    mouse_text_color: u8,
    global_time: f32,
    herb_harvestable: bool,
) -> [u8; 3] {
    // `Lighting.GetColor` (`Lighting.cs:229-238`).
    let mut b = tr_render::quality_light::tile_light_bytes(raw, brightness);
    // `DrawAnimatedTile_AdjustForVisionChangers` (`TileDrawing.cs:8664-8736`):
    // danger → R 255 / G,B 50; spelunker → R 200 / G 170; biome sight → the
    // sight colour's bytes. Byte `max` order is immaterial.
    if danger {
        b[0] = u8::MAX;
        b[1] = b[1].max(50);
        b[2] = b[2].max(50);
    }
    if spelunkable {
        b[0] = b[0].max(200);
        b[1] = b[1].max(170);
    }
    if let Some(sc) = sight_color {
        for ch in 0..3 {
            b[ch] = b[ch].max(sc[ch]);
        }
    }
    // `DrawTiles_GetLightOverride` (`TileDrawing.cs:6747-6812`) on the byte
    // Colour: fullbright/541/631/19-row-48 white, 83/84 pixel pulses, 61/703
    // repaint and the 481-483 breathe multiply.
    let out = tr_render::animated_tiles::light_override(
        kind,
        frame_x,
        frame_y,
        fullbright_block,
        [b[0], b[1], b[2], 255],
        mouse_text_color,
        global_time,
        herb_harvestable,
    );
    [out[0], out[1], out[2]]
}

/// The per-cell draw light: `DrawTiles_GetLightOverride`
/// (`TileDrawing.cs:6747-6812`, called at `:978`) on the vision-floored
/// bytes, then `GetFinalLight`'s actuation ghost (`:4394-4427`, `actColor`
/// `:4420`, `Tile.actColor` 0.4). Every
/// `DrawBasicTile` arm (plain / slope / half / platform) tints from this
/// `[f32;3]`, so the Illuminant-coated / 541 / 631 / 19-row-48 white rewrite
/// and the herb / cracked-brick pulses reach all of them.
///
/// Returns `(final, tile_light, tint)`: `final` is the per-cell
/// `drawData.finalColor` bytes, `tile_light` the PRE-`GetFinalLight` bytes —
/// the C# `drawData.tileLight` (`:978`, `Lighting.GetColor` plus the
/// override) that `DrawSingleTile_SlicedBlock` averages (`:3553`) before the
/// single ghost inside its own `GetFinalLight` (`:4434`). a16-t07-1: feeding
/// the sliced arm `final` would apply the 0.4 twice.
///
/// `light` is the caller's brightness-applied `Lighting.GetColor` byte Colour
/// (after the vision floors): the C# `drawData.tileLight` at `:978`. Every
/// byte arm of `DrawTiles_GetLightOverride` — the 61/703 + 83 writes, the 84
/// pulse blend, the 481-483 cracked-brick breathe — and `GetFinalLight`'s
/// `Main.shine` +100 run in that same byte space, so the returned bytes are
/// the exact C# `tileLight`/`finalColor` bytes (c20971-c20975). `brightness`
/// only converts the returned `tint` floats back to raw space for
/// `style.shade`'s single ×`brightness` multiply (in float, no `/br`
/// round-trip: c20972).
#[allow(clippy::too_many_arguments)]
pub(crate) fn cell_light(
    kind: u16,
    frame_x: i16,
    frame_y: i16,
    fullbright_block: bool,
    light: [u8; 4],
    mouse_text_color: u8,
    global_time: f32,
    herb_harvestable: bool,
    inactive: bool,
    shimmer_alpha: f32,
    // `Lighting.GlobalBrightness` (`Lighting.cs:111`, 1.2 / 1.0 blind):
    // `style.shade` multiplies the returned `tint` by it once, so `tint` is
    // the C# byte divided by `255 * brightness` in float space (a16-t07-4 /
    // a16-068 / c21016, exact since c20971-c20975).
    brightness: f32,
    // `Main.shimmerShine` (`Main.cs:2475`, `DrawScratch::shimmer_shine`): the
    // vector `Main.shine(Color)` blends with at the Color-path `GetFinalLight`.
    shimmer_shine: [f32; 3],
) -> ([u8; 4], [u8; 4], [f32; 3]) {
    let br = if brightness > 0.0 { brightness } else { 1.0 };
    // C# `DrawTiles_GetLightOverride` (`TileDrawing.cs:6747-6812`, called at
    // `:978`) runs on the brightness-applied `Lighting.GetColor` byte Colour
    // (`:978`; the vision floors are already applied by the caller).
    // c20971-c20975: evaluating every arm (83/84 pulse, 61/703 repaint,
    // 481-483 breathe) on that byte Colour reproduces the C# byte exactly —
    // no raw-space `/br` round-trip.
    let lit = tr_render::animated_tiles::light_override(
        kind,
        frame_x,
        frame_y,
        fullbright_block,
        light,
        mouse_text_color,
        global_time,
        herb_harvestable,
    );
    let tile_solid = (kind as usize) < td::TILE_COUNT && td::TILE_SOLID.has(kind);
    // `GetFinalLight` (`TileDrawing.cs:4394-4427`, `actColor` `:4420`): the
    // tint multiply, fullbright white, actuation ghost (`actColor` 0.4) and
    // `Main.shine`/tileShine2 (+100 for 262..=268, `Main.cs:22043-22045`) all
    // in the same brightness-applied byte space (`:1028`, c20974). The
    // minecart path's non-white tint is the only caller-side variant and is
    // not used by the tile arms.
    let mut bytes = tr_render::animated_tiles::final_light(
        kind,
        frame_x,
        frame_y,
        lit,
        [255, 255, 255, 255],
        fullbright_block,
        inactive,
        tile_solid,
        mouse_text_color,
        shimmer_alpha,
        shimmer_shine,
    );
    // A07-0260 / `TileDrawing.cs:1086-1088`: `case 51: case 697: finalColor =
    // tileLight * 0.5f;` REPLACES the `GetFinalLight` result with the
    // PRE-final-light `tileLight` bytes (no ghost / fullbright-White /
    // `Main.shine`) through XNA `Color * float`, which truncates each channel
    // (alpha included: `(int)(255 * 0.5f) = 127`) to a byte. The caller draws
    // these bytes verbatim (`cobweb_final_override`), so `dd.light_scale = 0.5`
    // is not applied a second time in float.
    if matches!(kind, 51 | 697) {
        bytes = crate::render::special_tiles::xna_scale_color(lit, 0.5);
    }
    // Raw-space floats whose single `style.shade` ×`br` restores the C#
    // brightness-applied byte exactly (float division, no integer `/br`
    // round-trip: c20972).
    let l = [
        bytes[0] as f32 / (255.0 * br),
        bytes[1] as f32 / (255.0 * br),
        bytes[2] as f32 / (255.0 * br),
    ];
    (bytes, lit, l)
}

#[allow(clippy::too_many_arguments)]
fn push_lit(
    r: &mut SpriteRenderer,
    pos: [f32; 2],
    size: [f32; 2],
    uv: [f32; 4],
    light: [f32; 3],
    style: &LightStyle,
    tx: i32,
    ty: i32,
    time: f32,
    paint: u8,
    dd: &tr_core::drawdata::TileDrawData,
    final_override: Option<[f32; 4]>,
) {
    // `finalColor = tileLight * 0.5f` for the cobwebs (`TileDrawing.cs:1088`)
    // and the shard alpha (`:1101-1103`) ride the shaded light. W4-g80: the
    // 160/692 disco arm's `finalColor` override (`:1090-1100`) replaces the
    // whole colour - the C# draws `drawData.finalColor` verbatim, no light
    // scale or shard alpha rides on it (those arms are other types').
    let color = push_lit_color(light, style, tx, ty, time, dd, final_override);
    r.push_sprite_paint(pos, size, uv, color, 0.0, paint);
}

/// The flat arm's sprite colour (`TileDrawing.cs:1076-1096`): the W4-g80
/// 160/692 disco `finalColor` override is drawn VERBATIM (no light shade,
/// no `light_scale`, no shard alpha); otherwise the `style.shade` light ×
/// `dd.light_scale`, alpha `dd.src_alpha` × `dd.light_scale` (J2-2: XNA
/// `Color * float` scales alpha too; J2-1: the 129 shard alpha). Pure so
/// the override precedence is test-pinned without a renderer (c21008).
fn push_lit_color(
    light: [f32; 3],
    style: &LightStyle,
    tx: i32,
    ty: i32,
    time: f32,
    dd: &tr_core::drawdata::TileDrawData,
    final_override: Option<[f32; 4]>,
) -> [f32; 4] {
    if let Some(c) = final_override {
        return c;
    }
    let c = style.shade(light, tx, ty, time);
    let k = dd.light_scale;
    [c[0] * k, c[1] * k, c[2] * k, dd.src_alpha * k]
}

/// Sub-rectangle of a 16x16 frame's UV rect, in tile pixels.
#[inline]
fn sub_uv(uv: [f32; 4], x: f32, y: f32, w: f32, h: f32) -> [f32; 4] {
    sub_uv_frac(uv, x, y, w, h, 16.0, 16.0)
}

/// `sub_uv` over a destination rect that is not 16x16.
#[inline]
pub(crate) fn sub_uv_frac(
    uv: [f32; 4],
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    full_w: f32,
    full_h: f32,
) -> [f32; 4] {
    let du = (uv[2] - uv[0]) / full_w;
    let dv = (uv[3] - uv[1]) / full_h;
    [
        uv[0] + du * x,
        uv[1] + dv * y,
        uv[0] + du * (x + w),
        uv[1] + dv * (y + h),
    ]
}

/// `DrawBasicTile` slope path: eight 2 px columns plus a 2 px strip, sampling the
/// tile's own 16x16 frame. Slopes 1/2 are ground slopes, 3/4 ceiling slopes.
/// Every quad draws `drawData.finalColor` (`TileDrawing.cs:1580-1583`), so the
/// W4-g80 disco override replaces the shaded light on all of them.
#[allow(clippy::too_many_arguments)]
fn push_slope(
    r: &mut SpriteRenderer,
    pos: [f32; 2],
    uv: [f32; 4],
    light: [f32; 3],
    style: &LightStyle,
    tx: i32,
    ty: i32,
    time: f32,
    slope: u8,
    final_override: Option<[f32; 4]>,
    // `normalTilePosition.Y` includes `drawData.tileTop` (`TileDrawing.cs:1022`).
    top: f32,
    paint: u8,
) -> u32 {
    let color = match final_override {
        Some(c) => c,
        None => {
            let c = style.shade(light, tx, ty, time);
            [c[0], c[1], c[2], 1.0]
        }
    };
    let mut quads = 0;
    for i in 0..8u8 {
        let f = i as f32 * 2.0;
        let (dx, dy, sx, sy, w, h) = match slope {
            1 => (f, f, f, 0.0, 2.0, 14.0 - f),
            2 => (14.0 - f, f, 14.0 - f, 0.0, 2.0, 14.0 - f),
            3 => (f, 0.0, f, f, 2.0, 16.0 - f),
            _ => (14.0 - f, 0.0, 14.0 - f, f, 2.0, 16.0 - f),
        };
        if h <= 0.0 {
            continue;
        }
        r.push_sprite_paint(
            [pos[0] + dx, pos[1] + dy + top],
            [w, h],
            sub_uv(uv, sx, sy, w, h),
            color,
            0.0,
            paint,
        );
        quads += 1;
    }
    let strip_y = if slope <= 2 { 14.0 } else { 0.0 };
    r.push_sprite_paint(
        [pos[0], pos[1] + strip_y + top],
        [16.0, 2.0],
        sub_uv(uv, 0.0, strip_y, 16.0, 2.0),
        color,
        0.0,
        paint,
    );
    quads + 1
}

/// A07-0261 / `TileDrawing.cs:1655-1666`, `:1016-1022`: the half-brick arm's
/// geometry in `pos`-relative tile pixels — the top quad `(dx, dy, w, h)` and,
/// with a join strip, the join quad's `(dx, dy)` (same `tile_w x 4` size).
/// `num5 = (tileWidth - 16) / 2` (`0` when `dd.no_width_adjust`);
/// `normalTilePosition = (x*16 - num5, y*16 + tileTop + halfBrickHeight)`;
/// C#'s `normalTileRect` is `tile_w x (tile_h - 8)` and its
/// `Modified(0, 0, 0, -4)` top is `tile_h - 12` tall.
fn half_brick_layout(
    num5: f32,
    tile_w: f32,
    tile_h: f32,
    has_join: bool,
) -> ([f32; 4], Option<[f32; 2]>) {
    let x = -num5;
    let normal_h = tile_h - 8.0;
    let top_h = if has_join { normal_h - 4.0 } else { normal_h };
    ([x, 8.0, tile_w, top_h], has_join.then_some([x, 12.0]))
}

/// Half bricks keep the top half of the art and sit on the bottom 8 px of the cell.
/// The draw colour is `drawData.finalColor` (`TileDrawing.cs:1643-1644`), so the
/// W4-g80 disco override rides here too.
///
/// `uv` is `normalTileRect` (a16-t07-2): the C# half-brick arm (`:1663`) draws
/// `normalTileRect.Modified(0, 0, 0, -4)` — case 80's cactus biome row shift
/// (`rectangle.Y += 54/108/162`, `:1150-1164`) moves the source row while the
/// draw box stays the top 4/8 px of the cell. The caller passes
/// [`flat_src_uv`], not the raw `tileFrameY + addFrY` rect.
#[allow(clippy::too_many_arguments)]
fn push_half(
    r: &mut SpriteRenderer,
    pos: [f32; 2],
    uv: [f32; 4],
    light: [f32; 3],
    style: &LightStyle,
    tx: i32,
    ty: i32,
    time: f32,
    final_override: Option<[f32; 4]>,
    join_uv: Option<[f32; 4]>,
    // `normalTilePosition` sizing (`TileDrawing.cs:1016-1022`): `num5` centres
    // a non-16-px frame (kind 726 is 20x20) and both rect heights derive from
    // `tile_h` (`normalTileRect.Height = tileHeight - halfBrickHeight`).
    num5: f32,
    tile_w: f32,
    tile_h: f32,
    // `normalTilePosition.Y` includes `drawData.tileTop` (`TileDrawing.cs:1022`).
    top: f32,
    paint: u8,
) {
    let color = match final_override {
        Some(c) => c,
        None => {
            let c = style.shade(light, tx, ty, time);
            [c[0], c[1], c[2], 1.0]
        }
    };
    // A07-0261: `normalTileRect.Modified(0, 0, 0, -4)` with a join strip (width
    // `tileWidth`, height `tileHeight - 12`), else the full `normalTileRect`
    // (`tileHeight - 8`), both at `normalTilePosition` (`:1663-1664`, `:1741`).
    let (top_rect, join_pos) = half_brick_layout(num5, tile_w, tile_h, join_uv.is_some());
    r.push_sprite_paint(
        [pos[0] + top_rect[0], pos[1] + top_rect[1] + top],
        [top_rect[2], top_rect[3]],
        sub_uv_frac(uv, 0.0, 0.0, top_rect[2], top_rect[3], tile_w, tile_h),
        color,
        0.0,
        paint,
    );
    if let (Some(join), Some([jx, jy])) = (join_uv, join_pos) {
        r.push_sprite_paint(
            [pos[0] + jx, pos[1] + jy + top],
            [tile_w, 4.0],
            join,
            color,
            0.0,
            paint,
        );
    }
}

/// The platform-slope side-fill draw hook (`DrawBasicTile`,
/// `TileDrawing.cs:1535-1565`): the cell's normal rect already drew flat
/// (`:1739-1742`); this pushes the ONE behind-tiles fill quad one cell below when
/// the below-left/right neighbour joins a solid block. The neighbour facts
/// carry the real Echo bit (`FillNeighbor::from_world`); the source rect's Y
/// is `drawData.tileFrameY` (`:1527`/`:1537`) and the sheet is the platform's
/// own painted `drawTexture` (`:1532`/`:1542`). The tint is
/// `drawData.finalColor` — the shaded light with `light_scale`/`src_alpha`,
/// exactly the `push_lit` colour. The behind-tiles LAYER decision rides
/// `PlatformSideFill.behind_tiles` until S1-G-13 lands (the quad draws into
/// the world range meanwhile); the glow arm's twin fill (`:1367-1401`) rides
/// the still-unwired glow pass (TILE-DRAW-2). Returns the quad count (0/1).
#[allow(clippy::too_many_arguments)]
fn draw_platform_side_fill(
    r: &mut SpriteRenderer,
    world: &World,
    lookups: &assets::Lookups,
    atlas: Option<&Atlas>,
    tile: &tr_core::tile::Tile,
    dd: &tr_core::drawdata::TileDrawData,
    pos: [f32; 2],
    light: [f32; 3],
    style: &LightStyle,
    tx: i32,
    ty: i32,
    time: f32,
    show_invisible_blocks: bool,
) -> u32 {
    use crate::render::special_tiles::{
        platform_side_fill, push_platform_side_fill, FillNeighbor,
    };
    // `Main.tile[tileX, tileY+1]` / `[tileX-1, tileY+1]` / `[tileX+1, tileY+1]`
    // (`TileDrawing.cs:1539-1541`).
    let below = FillNeighbor::from_world(world, tx, ty + 1);
    let left_below = FillNeighbor::from_world(world, tx - 1, ty + 1);
    let right_below = FillNeighbor::from_world(world, tx + 1, ty + 1);
    let frame_y = dd.frame_y_override.unwrap_or(tile.frame_y);
    let Some(fill) = platform_side_fill(
        tile.slope(),
        frame_y,
        &below,
        &left_below,
        &right_below,
        show_invisible_blocks,
    ) else {
        return 0;
    };
    let c = style.shade(light, tx, ty, time);
    let k = dd.light_scale;
    let color = [c[0] * k, c[1] * k, c[2] * k, dd.src_alpha];
    let sheet_uv = |sx: f32, sy: f32, sw: f32, sh: f32| {
        atlas
            .and_then(|a| {
                lookups.rect_uv(a, tile.kind, sx as i16, sy as i16, sw as u32, sh as u32)
            })
            .map(|t| t.uv)
    };
    push_platform_side_fill(r, sheet_uv, pos, &fill, color, dd.flip, tile.paint())
}

/// The half-brick neighbour-join decision (`TileDrawing.cs:1606`): a FULL
/// solid block with a half-brick neighbour on either side rebuilds its top
/// strip from the sheet's join columns. `None` when any gate fails — the
/// `flag2` (`!DontDrawTileSlopes`), `!Platforms`,
/// `!IgnoresNearbyHalfbricksWhenDrawn`, `tileSolid`, `!NotReallySolid` and
/// `!halfBrick` chain, then the left/right half-brick probe (the C# reads the
/// neighbours' `halfBrick()` bit WITHOUT an active test).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct HalfBrickJoin {
    left: bool,
    right: bool,
    /// `AllBlocksWithSmoothBordersToResolveHalfBlockIssue` (`:1621`/`:1636`):
    /// the corner strip shrinks from 4 px to 2 px.
    smooth: bool,
    /// The both-sides arm's column pick (`:1612-1615`): an active same-kind
    /// tile above that is NOT a bottom slope swaps join column 126 → 90.
    same_above: bool,
}

fn half_brick_join(
    world: &World,
    tile: &tr_core::tile::Tile,
    tx: i32,
    ty: i32,
) -> Option<HalfBrickJoin> {
    let kind = tile.kind;
    // TileDrawing.cs:1606 — the gate chain, in the C# order.
    if td::SET_DONT_DRAW_TILE_SLOPES.has(kind)
        || td::SET_PLATFORMS.has(kind)
        || td::SET_IGNORES_NEARBY_HALFBRICKS_WHEN_DRAWN.has(kind)
        || !td::TILE_SOLID.has(kind)
        || td::SET_NOT_REALLY_SOLID.has(kind)
        || tile.half_brick()
    {
        return None;
    }
    let left = world.tile(tx - 1, ty).is_some_and(|t| t.half_brick());
    let right = world.tile(tx + 1, ty).is_some_and(|t| t.half_brick());
    if !left && !right {
        return None;
    }
    Some(HalfBrickJoin {
        left,
        right,
        smooth: td::SET_ALL_BLOCKS_WITH_SMOOTH_BORDERS_TO_RESOLVE_HALF_BLOCK_ISSUE.has(kind),
        same_above: world
            .tile(tx, ty - 1)
            .is_some_and(|t| t.active() && !t.bottom_slope() && t.kind == kind),
    })
}

/// The half-brick join's draw rects (`TileDrawing.cs:1608-1647`), as
/// `(dx, dy, srcX, srcY, w, h)` in draw order: the bottom 8 px of the cell's
/// own frame, then the join-column top strip(s). Every rect rides
/// `tileFrameX/Y + addFrX/addFrY` EXCEPT the right arm's corner strips,
/// which read the sheet's fixed (144+16-n, 0) / (156, 0) columns with NO
/// addFr (`:1642`/`:1645`).
fn half_brick_join_rects(
    tile: &tr_core::tile::Tile,
    dd: &tr_core::drawdata::TileDrawData,
    join: &HalfBrickJoin,
) -> Vec<(f32, f32, i32, i32, i32, i32)> {
    let fx = dd.frame_x_override.unwrap_or(tile.frame_x) as i32;
    let fy = dd.frame_y_override.unwrap_or(tile.frame_y) as i32;
    let (afx, afy) = (dd.add_fr_x as i32, dd.add_fr_y as i32);
    let (tw, th) = (dd.width as i32, dd.height as i32);
    let mut rects = Vec::with_capacity(4);
    // The bottom half of the cell's own frame (`:1610`/`:1625`/`:1640`).
    rects.push((0.0, 8.0, fx + afx, fy + afy + 8, tw, 8));
    if join.left && join.right {
        // `:1611-1616` — the 16x8 top strip from join column 126 (90 under a
        // same-kind non-bottom-slope block above); the row is addFrY only.
        let col = if join.same_above { 90 } else { 126 };
        rects.push((0.0, 0.0, col + afx, afy, 16, 8));
    } else if join.left {
        // `:1618-1631` — the left neighbour's half brick: the body shifts
        // right by n, the corner strip fills the top-left n x 8.
        let n = if join.smooth { 2 } else { 4 };
        rects.push((n as f32, 0.0, fx + n + afx, afy + fy, tw - n, th));
        rects.push((0.0, 0.0, 144 + afx, afy, n, 8));
        if n == 2 {
            rects.push((0.0, 0.0, 148 + afx, afy, 2, 2));
        }
    } else {
        // `:1633-1646` — the mirror arm: the body keeps its left edge and
        // loses n px on the right; the corner strips read FIXED sheet
        // columns (no addFrX/addFrY).
        let n = if join.smooth { 2 } else { 4 };
        rects.push((0.0, 0.0, fx + afx, afy + fy, tw - n, th));
        rects.push(((16 - n) as f32, 0.0, 144 + (16 - n), 0, n, 8));
        if n == 2 {
            rects.push((14.0, 0.0, 156, 0, 2, 2));
        }
    }
    rects
}

/// Push the half-brick join rects: all draws carry `drawData.finalColor`
/// (`TileDrawing.cs:1610`, `:1616`, `:1625-1631`, `:1640-1645`) — the 160/692
/// disco / 129 fixed `final_override` verbatim when set, else the shaded light
/// with `light_scale`/`src_alpha` — the painted `drawTexture` and
/// `tileSpriteEffect`. Returns the quad count (c2252).
#[allow(clippy::too_many_arguments)]
fn push_half_brick_join(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    atlas: Option<&Atlas>,
    tile: &tr_core::tile::Tile,
    dd: &tr_core::drawdata::TileDrawData,
    pos: [f32; 2],
    light: [f32; 3],
    style: &LightStyle,
    tx: i32,
    ty: i32,
    time: f32,
    join: &HalfBrickJoin,
    final_override: Option<[f32; 4]>,
) -> u32 {
    let Some(a) = atlas else {
        return 0;
    };
    // `drawData.finalColor` override (160/692 `TileDrawing.cs:1090-1100`,
    // 129 `:1101-1103`): the C# draws the colour verbatim, no light scale or
    // shard alpha (the `push_lit` / `push_slope` pattern).
    let color = match final_override {
        Some(c) => c,
        None => {
            let c = style.shade(light, tx, ty, time);
            let k = dd.light_scale;
            [c[0] * k, c[1] * k, c[2] * k, dd.src_alpha]
        }
    };
    let paint = tile.paint();
    let mut quads = 0u32;
    for (dx, dy, sx, sy, w, h) in half_brick_join_rects(tile, dd, join) {
        if w <= 0 || h <= 0 {
            continue;
        }
        let Some(t) =
            lookups.rect_uv(a, tile.kind, sx as i16, sy as i16, w as u32, h as u32)
        else {
            continue;
        };
        r.push_sprite_paint(
            [pos[0] + dx, pos[1] + dy + dd.top as f32],
            [w as f32, h as f32],
            flip_uv(t.uv, dd.flip),
            color,
            0.0,
            paint,
        );
        quads += 1;
    }
    quads
}

/// `DrawSingleTile_SlicedBlock`'s per-slice light average
/// (`TileDrawing.cs:3603-3606` high arm, `:3661-3664` medium arm): the slice
/// averages the neighbourhood colour with the tile's own RAW light. The
/// following `GetFinalLight` (`:4429-4440`) runs in [`shine_vec3`] (shine)
/// and here (actuation ghost, `Tile.actColor(ref Vector3)`, `Tile.cs:282-288`);
/// the tint is `Color.White` everywhere but the minecart path (`:3788`), so
/// it is not threaded here.
#[inline]
fn sliced_light(slice: [f32; 3], own: [f32; 3], ghost: bool) -> [f32; 3] {
    let avg = [
        (slice[0] + own[0]) * 0.5,
        (slice[1] + own[1]) * 0.5,
        (slice[2] + own[2]) * 0.5,
    ];
    if ghost {
        [avg[0] * 0.4, avg[1] * 0.4, avg[2] * 0.4]
    } else {
        avg
    }
}

/// `DrawSingleTile_SlicedBlock`'s per-slice source colour
/// (`TileDrawing.cs:3555-3558` high arm, `:3638-3641` medium arm): a
/// Glow-coated block (`fullbrightBlock`) replaces every `GetColor9Slice`/
/// `GetColor4Slice` sample with `_glowPaintColorSlices` (`Vector3.One`);
/// otherwise the raw sample is scaled by `GlobalBrightness`
/// (`Lighting.cs:286-294` / `:560-589`). c21006: the substitution lives here
/// so the callers' path is test-pinned.
#[inline]
fn sliced_block_slice(fullbright: bool, raw: [f32; 3], br: f32) -> [f32; 3] {
    if fullbright {
        [1.0; 3]
    } else {
        [raw[0] * br, raw[1] * br, raw[2] * br]
    }
}

/// `Main.shine(ref Vector3, int)` (`Main.cs:22081-22175`): the Vector3
/// overload `GetFinalLight(Tile, ushort, ref Vector3, ref Vector3)`
/// (`TileDrawing.cs:4429-4440`) applies when `ShouldTileShine(type,
/// frameX)` holds — the sliced-block 9/4-slice arms
/// (`TileDrawing.cs:3606`, `:3664`). The shimmer blend uses the hard-coded
/// `(1.2, 1.0, 1.6)` factors and the `> 1f` clamp of the Vector3 path.
fn shine_vec3(
    mut c: [f32; 3],
    kind: u16,
    frame_x: i16,
    frame_y: i16,
    mouse_text_color: u8,
    shimmer_alpha: f32,
) -> [f32; 3] {
    let mut num = 0.6f32;
    match kind {
        25 => {
            c[0] *= 0.95;
            c[1] *= 0.85;
            c[2] *= 1.1;
        }
        117 => {
            c[0] *= 1.1;
            c[2] *= 1.2;
        }
        204 => {
            num = 0.3 + mouse_text_color as f32 / 300.0;
            c[0] *= 1.3 * num;
        }
        211 => {
            num = 0.3 + mouse_text_color as f32 / 300.0;
            c[1] *= 1.5 * num;
            c[2] *= 1.1 * num;
        }
        147 | 161 => {
            c[0] *= 1.1;
            c[1] *= 1.12;
            c[2] *= 1.15;
        }
        163 => {
            c[0] *= 1.05;
            c[1] *= 1.1;
            c[2] *= 1.15;
        }
        164 => {
            c[0] *= 1.1;
            c[1] *= 1.1;
            c[2] *= 1.2;
        }
        178 => {
            num = 0.5;
            c[0] *= 1.0 + num;
            c[1] *= 1.0 + num;
            c[2] *= 1.0 + num;
        }
        185 | 186 => {
            num = 0.3;
            c[0] *= 1.0 + num;
            c[1] *= 1.0 + num;
            c[2] *= 1.0 + num;
        }
        262..=268 => {
            c[0] += 0.39;
            c[1] += 0.39;
            c[2] += 0.39;
        }
        _ => {
            if tr_render::animated_tiles::tile_shine2(kind, frame_x, frame_y) {
                c[0] *= 1.0 + num;
                c[1] *= 1.0 + num;
                c[2] *= 1.0 + num;
            }
        }
    }
    if shimmer_alpha > 0.0 {
        let shine = [1.2f32, 1.0, 1.6];
        for k in 0..3 {
            c[k] = c[k] * (1.0 - shimmer_alpha) + c[k] * shine[k] * shimmer_alpha;
            c[k] = c[k].min(1.0);
        }
    }
    c
}

/// The `GetFinalLight(ref Vector3 tileLight, ref Vector3 tint)`
/// (`TileDrawing.cs:4429-4440`) tail of one sliced-block slice: the tint is
/// `Color.White` (identity multiply), then actuated → `actColor` (already
/// inside [`sliced_light`]), else `ShouldTileShine` → [`shine_vec3`].
#[inline]
#[allow(clippy::too_many_arguments)]
fn sliced_final_light(
    slice: [f32; 3],
    own: [f32; 3],
    ghost: bool,
    shine: bool,
    kind: u16,
    frame_x: i16,
    frame_y: i16,
    mouse_text_color: u8,
    shimmer_alpha: f32,
) -> [f32; 3] {
    let v = sliced_light(slice, own, ghost);
    if !ghost && shine {
        shine_vec3(v, kind, frame_x, frame_y, mouse_text_color, shimmer_alpha)
    } else {
        v
    }
}

/// A07-0262 / `TileDrawing.cs:3611-3628` (9-slice) and `:3669-3686`
/// (4-slice): C# truncates the final `tileLight` vector to bytes
/// (`(int)(tileLight.X * 255f)`, clamped `> 255`, alpha 255) before the
/// `TileBatch.Draw`. The slice's shaded float light is quantised to the same
/// bytes/255 (the flat arm already does this via `final_light`/255).
#[inline]
fn quantise_slice_color(c: [f32; 3]) -> [f32; 4] {
    let q = |v: f32| ((v * 255.0) as i32).clamp(0, 255) as u8 as f32 / 255.0;
    [q(c[0]), q(c[1]), q(c[2]), 1.0]
}

/// `DrawSingleTile_SlicedBlock` (`TileDrawing.cs:3542-3694`): the block
/// becomes a 4/8/4 grid whose outer slices take light from the adjacent tile,
/// smoothing the seams between blocks. c20989-c20991: the C# averages
/// `GetColor9Slice/4Slice` (raw engine sample × `GlobalBrightness`) with
/// `drawData.tileLight.ToVector3()` (the brightness-applied byte Colour,
/// `:3553`), runs `GetFinalLight(ref Vector3)` (`actColor` or `Main.shine`)
/// in that brightness-applied space and never multiplies by
/// `GlobalBrightness` afterwards; the flat arm draws `drawData.finalColor`
/// (`:3692`) computed from the same brightness-applied byte Colour. `own` is
/// therefore `tier_light / 255` and the slices are scaled by `br` here; the
/// final shade is the brightness-free [`LightStyle::shade_plain`].
#[allow(clippy::too_many_arguments)]
fn push_sliced(
    r: &mut SpriteRenderer,
    pos: [f32; 2],
    uv: [f32; 4],
    light: &LightMap,
    kind: u16,
    frame_x: i16,
    frame_y: i16,
    mouse_text_color: u8,
    shimmer_alpha: f32,
    style: &LightStyle,
    tx: i32,
    ty: i32,
    time: f32,
    tiers: tr_render::quality_light::QualityLightTiers,
    // `drawData.tileLight`'s C# byte Colour (`Lighting.GetColor` on the raw
    // float + vision floors + `DrawTiles_GetLightOverride`), computed once by
    // `tile_light_tier_bytes` (c2239).
    tier_light: [u8; 3],
    ghost: bool,
    fullbright: bool,
    paint: u8,
    // `Main.shimmerShine` (`Main.cs:2475`, `DrawScratch::shimmer_shine`): the
    // Vector3 `Main.shine` rewrites it to `(1.2, 1, 1.6)` when
    // `shimmerAlpha > 0` (`:22153-22158`); mutated here like the C# static.
    shimmer_shine: &mut [f32; 3],
    // `normalTilePosition.Y` includes `drawData.tileTop` (`TileDrawing.cs:1022`).
    top: f32,
) -> u32 {
    const SLICE_POS: [(f32, f32, f32, f32); 9] = [
        (0.0, 0.0, 4.0, 4.0),
        (4.0, 0.0, 8.0, 4.0),
        (12.0, 0.0, 4.0, 4.0),
        (0.0, 4.0, 4.0, 8.0),
        (4.0, 4.0, 8.0, 8.0),
        (12.0, 4.0, 4.0, 8.0),
        (0.0, 12.0, 4.0, 4.0),
        (4.0, 12.0, 8.0, 4.0),
        (12.0, 12.0, 4.0, 4.0),
    ];
    // `Lighting.GlobalBrightness` (`Lighting.cs:111`, 1.2 / 1.0 blind):
    // `GetColor9Slice/4Slice` multiply their raw samples by it and
    // `drawData.tileLight` is already brightness-applied (`tier_light`), so
    // both average inputs live in brightness-applied space (c20989-c20991).
    let br = if style.brightness > 0.0 { style.brightness } else { 1.0 };
    let own = [
        tier_light[0] as f32 / 255.0,
        tier_light[1] as f32 / 255.0,
        tier_light[2] as f32 / 255.0,
    ];
    let tile_solid = (kind as usize) < td::TILE_COUNT && td::TILE_SOLID.has(kind);
    // `ShouldTileShine(typeCache, tileCache.frameX)` (`TileDrawing.cs:4436`,
    // `:4442-4470`) gates the `Main.shine(ref Vector3)` arm.
    let shine = tr_render::animated_tiles::should_tile_shine(
        kind, frame_x, frame_y, shimmer_alpha, tile_solid,
    );
    // `TileDrawing.cs:3553`: `vector = drawData.tileLight.ToVector3()` — the
    // POST-`GetLightOverride` light (`:978`), pre-actColor. The 9/4 neighbour
    // slices alone come from the raw `Lighting.GetColor*Slice` (`:3603`).
    // `:1028`'s `GetFinalLight` assigns `finalColor` and never touches
    // `tileLight`, so the ghost must not be applied here twice.
    let mut quads = 0;
    // `drawData.tileLight` is `Lighting.GetColor`'s brightness-scaled byte
    // (`Lighting.cs:222-238`); the tier comparison runs on the precomputed
    // C# byte Colour (`tier_light`, quantised once from the raw float, c2239).
    if tier_light[0] > tiers.high[0]
        || tier_light[1] > tiers.high[1]
        || tier_light[2] > tiers.high[2]
    {
        // F1/B1: `GetColor9Slice` returns the RAW neighbour samples
        // (`Lighting.cs:274-284`); the single `(slice + own) * 0.5`
        // (`TileDrawing.cs:3603-3605`) + `GetFinalLight` (`:3606`) is applied
        // by `sliced_final_light` below — `light.slice9` already folds the
        // centre and must not be used here.
        let mut slices = light.slice9_raw(tx, ty);
        // `TileDrawing.cs:3555-3558`: a Glow-coated block replaces every slice
        // with `_glowPaintColorSlices` (`:160-...`, all `Vector3.One`); else
        // `Lighting.cs:286-294`: `_activeEngine.GetColor(...) * GlobalBrightness`.
        for s in &mut slices {
            *s = sliced_block_slice(fullbright, *s, br);
        }
        // `Main.shine(ref Vector3)` sets the static `Main.shimmerShine` when
        // `shimmerAlpha > 0` (`Main.cs:22153-22158`, c20976).
        if !ghost && shine && shimmer_alpha > 0.0 {
            *shimmer_shine = [1.2, 1.0, 1.6];
        }
        for (i, &(x, y, w, h)) in SLICE_POS.iter().enumerate() {
            // c20989/c20990: brightness-applied space; C# never multiplies
            // GlobalBrightness again after `GetFinalLight(ref Vector3)`.
            let c = style.shade_plain(
                sliced_final_light(
                    slices[i], own, ghost, shine, kind, frame_x, frame_y,
                    mouse_text_color, shimmer_alpha,
                ),
                tx,
                ty,
                time,
            );
            r.push_sprite_paint(
                [pos[0] + x, pos[1] + y + top],
                [w, h],
                sub_uv(uv, x, y, w, h),
                quantise_slice_color(c),
                0.0,
                paint,
            );
            quads += 1;
        }
    } else if tier_light[0] > tiers.medium[0]
        || tier_light[1] > tiers.medium[1]
        || tier_light[2] > tiers.medium[2]
    {
        // Same as the 9-slice arm: RAW darker-neighbour samples
        // (`Lighting.cs:548-590`), averaged once by `sliced_final_light`
        // (`TileDrawing.cs:3661-3664`).
        let mut slices = light.quad4_raw(tx, ty);
        const QUAD_POS: [(f32, f32); 4] = [(0.0, 0.0), (8.0, 0.0), (0.0, 8.0), (8.0, 8.0)];
        // `TileDrawing.cs:3638-3641`: the same Glow slice replacement;
        // `Lighting.cs:560-589`: every quadrant sample × GlobalBrightness.
        for s in &mut slices {
            *s = sliced_block_slice(fullbright, *s, br);
        }
        if !ghost && shine && shimmer_alpha > 0.0 {
            *shimmer_shine = [1.2, 1.0, 1.6];
        }
        for (i, &(x, y)) in QUAD_POS.iter().enumerate() {
            let c = style.shade_plain(
                sliced_final_light(
                    slices[i], own, ghost, shine, kind, frame_x, frame_y,
                    mouse_text_color, shimmer_alpha,
                ),
                tx,
                ty,
                time,
            );
            r.push_sprite_paint(
                [pos[0] + x, pos[1] + y + top],
                [8.0, 8.0],
                sub_uv(uv, x, y, 8.0, 8.0),
                quantise_slice_color(c),
                0.0,
                paint,
            );
            quads += 1;
        }
    } else {
        // `TileDrawing.cs:3690-3693`: below the medium tier the block draws
        // ONE `drawData.finalColor` quad — the Color `GetFinalLight` result
        // (`:1028` → `:4394-4427`: fullbright white, actuation ghost, else
        // `Main.shine(Color, type)`) computed from the BRIGHTNESS-APPLIED
        // `drawData.tileLight` bytes (`tier_light`), drawn verbatim with no
        // further GlobalBrightness multiply (c20991).
        let tile_light_bytes = [tier_light[0], tier_light[1], tier_light[2], 255];
        let final_bytes = tr_render::animated_tiles::final_light(
            kind,
            frame_x,
            frame_y,
            tile_light_bytes,
            [255, 255, 255, 255],
            fullbright,
            ghost,
            tile_solid,
            mouse_text_color,
            shimmer_alpha,
            *shimmer_shine,
        );
        let c = [
            final_bytes[0] as f32 / 255.0,
            final_bytes[1] as f32 / 255.0,
            final_bytes[2] as f32 / 255.0,
        ];
        r.push_sprite_paint(
            [pos[0], pos[1] + top],
            [16.0, 16.0],
            uv,
            [c[0], c[1], c[2], 1.0],
            0.0,
            paint,
        );
        quads += 1;
    }
    quads
}

/// XNA's `SpriteBatch`/`TileBatch` blends premultiplied (`TileBatch.Begin`
/// passes a null blend state → `BlendState.AlphaBlend`: rgb source factor
/// `One`, destination factor `OneMinusSrcAlpha`). The renderer's sprite
/// pipeline uses the same factors (`sprite.rs` `BlendMode::AlphaBlend`;
/// `sprite.wgsl` returns straight-alpha texels without premultiplying rgb),
/// so the flame tints are pushed with the alpha they carry (`g.color` /
/// `q.color`, `tr_core::flame::col` keeps `a / 255`): an alpha-zero tint
/// (`Color(200, 200, 200, 0)`) is a pure rgb add, and a partial-alpha tint
/// blends `tex.rgb * tint + dst * (1 - a)` like XNA's `color * intensity`
/// (`TileDrawing.cs:2707-2847`) — not dimmed, no alpha lift to 1 needed
/// (`tile_glow.rs` module doc).
#[inline]
/// `DrawSingleTile_Flames` (`TileDrawing.cs:2684-3491`): the tile-flame
/// spread (`Main.tileFlame` types — torches, candles, chandeliers...) and the
/// per-type glow overlays, drawn right after the tile sprite with self-lit
/// colours. The glow branches precede the flame block in the C# `if` chain,
/// but no tile type matches both, so the two vecs can push in either order.
#[allow(clippy::too_many_arguments)]
fn draw_tile_flames(
    r: &mut SpriteRenderer,
    lookups: &mut assets::Lookups,
    world: &World,
    tile: &tr_core::Tile,
    dd: &tr_core::drawdata::TileDrawData,
    tx: i32,
    ty: i32,
    params: &LightParams,
    anim_time: f32,
) -> u32 {
    use tr_core::flame::{self, FlameEnv, GlowSheet};
    let kind = tile.kind;
    if !flame::tile_flame(kind) && !flame::has_glow_branch(kind) {
        return 0;
    }
    let env = FlameEnv {
        tile_frame_seed: flame::tile_frame_seed_at(anim_time),
        global_time: params.global_time,
        disco: params.disco,
        mouse_text_color: params.mouse_text_color,
        moon_phase: world.moon_phase,
        sundial_cooldown: params.sundial_cooldown,
        moondial_cooldown: params.moondial_cooldown,
    };
    let anchor = [
        tx as f32 * TILE_PX - (dd.width as f32 - 16.0) * 0.5,
        ty as f32 * TILE_PX + dd.top as f32,
    ];
    let mut quads = 0u32;

    // The glow branches (`TileDrawing.cs:2684-2825`, `:3463-3491`).
    for g in flame::glow_quads(kind, tx, ty, tile.frame_x, tile.frame_y, dd, &env) {
        let (uv, size) = match g.sheet {
            GlowSheet::Flames(sheet) => (
                lookups.flame_uv(
                    sheet,
                    g.src[0],
                    g.src[1],
                    g.src[2].max(1) as u32,
                    g.src[3].max(1) as u32,
                ),
                [g.src[2] as f32, g.src[3] as f32],
            ),
            GlowSheet::GlowMask(id) if g.src[2] == 0 => {
                // `value3.Frame()`: the whole sheet at its own pixel size.
                let mut buf = [0u8; 16];
                let name = glow_sheet_key(id, &mut buf);
                match lookups.glow_frame_uv(name) {
                    Some((uv, w, h)) => (Some(uv), [w, h]),
                    None => (None, [0.0; 2]),
                }
            }
            GlowSheet::GlowMask(id) => (
                crate::render::tile_glow::glow_mask_uv(
                    lookups,
                    id,
                    g.src[0] as i32,
                    g.src[1] as i32,
                    g.src[2] as u32,
                    g.src[3] as u32,
                ),
                [g.src[2] as f32, g.src[3] as f32],
            ),
            GlowSheet::Named(name) if g.src[2] == 0 => match lookups.glow_frame_uv(name) {
                Some((uv, w, h)) => (Some(uv), [w, h]),
                None => (None, [0.0; 2]),
            },
            GlowSheet::Named(name) => (
                lookups.glow_uv(name, g.src[0], g.src[1], g.src[2] as u32, g.src[3] as u32),
                [g.src[2] as f32, g.src[3] as f32],
            ),
        };
        let Some(uv) = uv else { continue };
        // `TileDrawing.cs:2686-2692`/`:3463-3491`: every flame/glow draw
        // passes `drawData.tileSpriteEffect`, so a flipped frame mirrors the
        // source rect here too.
        r.push_sprite(
            [anchor[0] + g.dx, anchor[1] + g.dy],
            size,
            flip_uv(uv, dd.flip),
            g.color,
        );
        quads += 1;
    }

    // The `Main.tileFlame` spread (`TileDrawing.cs:2826-3462`).
    if flame::tile_flame(kind) {
        let sheet = flame::flame_sheet(kind);
        for q in flame::flame_quads(
            kind,
            tx,
            ty,
            tile.frame_x,
            tile.frame_y,
            dd.add_fr_x,
            dd.add_fr_y,
            env.tile_frame_seed,
            env.global_time,
            env.disco,
        ) {
            let Some(uv) = lookups.flame_uv(
                sheet,
                q.src_x as i32,
                q.src_y as i32,
                dd.width as u32,
                dd.height as u32,
            ) else {
                continue;
            };
            r.push_sprite(
                [anchor[0] + q.dx, anchor[1] + q.dy],
                [dd.width as f32, dd.height as f32],
                flip_uv(uv, dd.flip),
                q.color,
            );
            quads += 1;
        }
    }
    quads
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::wind::Wind;

    /// B02 — `WallID.Sets.Transparent` (`WallID.cs:44`): the wall black run
    /// must never paint these glass/structural walls (they never block the
    /// backdrop). The set is `CreateBoolSet(0, 88, 89, 90, 91, 92, 241, 93)`.
    #[test]
    fn b02_transparent_walls_are_the_wallid_set() {
        for w in [0u16, 88, 89, 90, 91, 92, 93, 241] {
            assert!(wall_transparent(w), "wall {w} is in WallID.Sets.Transparent");
        }
        for w in [1u16, 2, 4, 87, 94, 240, 242, 318] {
            assert!(!wall_transparent(w), "wall {w} is opaque");
        }
    }

    /// l8-assets L8-3 — a tile type whose sheet was not packed at build time
    /// records itself for the next world-half repack instead of silently
    /// vanishing. The C# loads the one image inline at first draw
    /// (`TileDrawing.cs:535-538`, `WallDrawing.cs:116`); the port's single
    /// atlas needs a safe-point repack, which `App::ensure_world_sheets`
    /// performs before the next frame.
    #[test]
    fn l8_3_a_missing_tile_sheet_is_recorded_for_the_next_repack() {
        let mut lookups = assets::Lookups::default();
        let dd = tr_core::drawdata::TileDrawData::default();
        assert!(
            resolve_tile_frame(&mut lookups, None, false, 0, 321, 0, 0, &dd).is_none(),
            "no packed sheet means no frame"
        );
        assert!(
            lookups.missing_tiles.contains(&321),
            "the draw must request the missing type"
        );
    }

    /// BUG-27 witness — the `DrawGrass` plant family is frame-important in
    /// C#, so its stored frame is always row 0 on a one-row sheet. A save
    /// written before those boot bits landed stores block-autotile frames
    /// instead: (162,54)/(108,72) on Tiles_61 (414x22) sampled past the sheet
    /// and drew the black/white glitch; 113 (144x34) can also overrun in X.
    /// `fit_plant_frame` snaps them onto the only valid row / last whole
    /// column while a valid frame passes through unchanged.
    #[test]
    fn bug27_plant_frames_recover_from_block_autotile_frames() {
        // Tiles_61 = 414x22, 16x20 source: the block-autotile rows snap to 0.
        assert_eq!(fit_plant_frame(162, 54, 16, 20, 414, 22), (162, 0));
        assert_eq!(fit_plant_frame(108, 72, 16, 20, 414, 22), (108, 0));
        assert_eq!(fit_plant_frame(0, 72, 16, 20, 414, 22), (0, 0));
        // A real C# frame (frameY 0, in range) passes through unchanged.
        assert_eq!(fit_plant_frame(0, 0, 16, 20, 810, 22), (0, 0));
        assert_eq!(fit_plant_frame(162, 0, 16, 20, 414, 22), (162, 0));
        assert_eq!(fit_plant_frame(396, 0, 16, 20, 414, 22), (396, 0));
        // Tiles_113 is 144x34: frameX 162/180 is past the sheet, so the
        // last whole 18 px column is 126 (126 + 16 <= 144).
        assert_eq!(fit_plant_frame(162, 0, 16, 32, 144, 34), (126, 0));
        assert_eq!(fit_plant_frame(180, 54, 16, 32, 144, 34), (126, 0));
        // A 32 px plant's second 18 px row would run off the 34 px sheet.
        assert_eq!(fit_plant_frame(0, 18, 16, 32, 810, 34), (0, 0));
        // The guard is scoped to the one-row plant family only.
        for kind in [3u16, 24, 61, 71, 73, 74, 82, 83, 84, 110, 113, 201, 637, 703] {
            assert!(is_draw_grass_plant(kind), "plant kind {kind}");
        }
        for kind in [5u16, 27, 233, 236, 238, 702] {
            assert!(!is_draw_grass_plant(kind), "non-DrawGrass kind {kind}");
        }
    }

    /// tile_draw_particles_498: EVERY drawn tile runs the whole
    /// `DrawTiles_EmitParticles` battery (`TileDrawing.cs:974-977` →
    /// `:6814-7695`), NOT an orb-only subset — the C# entry gate is
    /// kind-free, so the `_rand` gates roll once per drawn tile. The old
    /// inline 192/384 leaf arm is deleted: the battery owns the leaf shed
    /// (one `_rand.Next(_leafFrequency/4)` roll, not two).
    #[test]
    fn every_drawn_tile_runs_the_emit_battery() {
        let src = include_str!("tiles.rs");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        // The full-battery seam is invoked...
        assert!(
            body.contains("crate::tile_draw_particles::draw_tiles_emit_particles("),
            "the DrawTiles_EmitParticles battery is wired"
        );
        // ...inside the C# `:974-977` gate (`emit_entry_gate` ports it, with
        // the THROWAWAY quarter-roll in `orb_draw.rs`)...
        let gate = &body[body.find("emit_entry_gate(").unwrap()..];
        let gate = &gate[..gate.find("draw_tiles_emit_particles(").unwrap()];
        assert!(
            gate.contains("tile_frame_seed_at(anim_time)"),
            "the throwaway TileFrameSeed quarter-roll feeds the gate"
        );
        // ...and the gate is KIND-FREE: no orb-family `matches!` filter.
        assert!(
            !gate.contains("matches!(tile.kind"),
            "the entry gate is kind-free (`TileDrawing.cs:974-977`)"
        );
        // c20992: the DrawSingleTile battery is skipped for the kinds the C#
        // Draw switch `continue`s to its special passes (skip_single), and
        // those families run the battery inside `special_chain` behind the
        // consumed `_rand.Next(4) == 0` roll (`:8527-8534`, `:9165-9172`,
        // `:9684-9691`), fed the brightness-applied post-override tileLight.
        assert!(
            body.contains(
                "if !skip_single\n                    && active\n                    && crate::render::orb_draw::emit_entry_gate("
            ),
            "special-family cells never reach the DrawSingleTile battery"
        );
        let hit = body
            .find("let hit_s = tile_draw_rand.next_max(4) == 0;")
            .expect("special-family consumed _rand.Next(4) roll");
        let emit = body
            .find("if emit_effects && hit_s {")
            .expect("special-family emit battery gate");
        assert!(hit < emit, "the consumed roll gates the family battery");
        assert!(body.contains("let emit_light_s = tr_render::animated_tiles::light_override("));
        // The duplicate inline leaf arm is gone (it would double-shed).
        assert!(
            !body.contains("matches!(tile.kind, 192 | 384)"),
            "the inline 192/384 leaf arm is deleted"
        );
        // The rate census: the battery's `:6817-6818` frequency/4 gate at calm.
        assert_eq!(tr_core::wind::leaf_frequency(0.0) / 4, 3500);
        // The 5-draw seed cycle: the port's schedule advances the seed 12
        // times per second (60 fps / 5), the flame pass's convention.
        // C# advances TileFrameSeed BEFORE the first non-splash DoDraw
        // (_drawCycleCounter starts at 0, Main.cs:427, 63404-63408), so its
        // first drawn seed is one LCG step past the initial value, and the
        // cadence follows rendered frames. The port reproduces the
        // pre-first-draw step (`1 + floor(t*12)`), while the cadence stays a
        // wall-clock 12 Hz (recorded in docs/ANALYSIS.md, "The per-rebuild
        // emission cadence").
        let s0 = tr_core::flame::tile_frame_seed_at(0.0);
        let s1 = tr_core::flame::tile_frame_seed_at(1.0 / 12.0);
        assert_eq!(s1, tr_core::flame::random_next_seed(s0));
        assert_eq!(tr_core::flame::tile_frame_seed_at(4.9 / 60.0), s0);
    }
    /// W4-g12 doc-sweep: the shroom-cap frame pick
    /// (`TileDrawing.cs:1003-1014`) — the `frameX >= 36` gate and the two
    /// EXACT `frameY` equalities (18 → 1, 36 → 2, everything else 0).
    #[test]
    fn w4_g12_shroom_cap_frame_matches_the_two_equality_arms() {
        // Below 36: no cap at all (the trunk-body columns).
        assert_eq!(shroom_cap_frame(0, 0), None);
        assert_eq!(shroom_cap_frame(18, 18), None);
        assert_eq!(shroom_cap_frame(34, 36), None);
        // The gate is >=, so 36 itself carries a cap.
        assert_eq!(shroom_cap_frame(36, 0), Some(0));
        assert_eq!(shroom_cap_frame(36, 18), Some(1));
        assert_eq!(shroom_cap_frame(54, 36), Some(2));
        // Exact equality, not a band: 19/37/54 keep column 0.
        assert_eq!(shroom_cap_frame(36, 19), Some(0));
        assert_eq!(shroom_cap_frame(36, 37), Some(0));
        assert_eq!(shroom_cap_frame(36, 54), Some(0));
    }

    /// W4-g12 doc-sweep: the cap draw sits BEFORE the skip/vine `continue`s
    /// and the cell sprite (`TileDrawing.cs:1003` precedes the `!flag` return
    /// `:1023`), uses the raw cell light and the `(-22, -26)` anchor with the
    /// 60x42 rect at `num4 * 62`. The body lives in `push_shroom_cap` (f3b9be22c
    /// extracted it); the call order and draw args are unchanged.
    #[test]
    fn w4_g12_shroom_cap_draws_before_the_skip_arms_with_the_raw_light() {
        let src = include_str!("tiles.rs");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        let cap = body.find("push_shroom_cap(").expect("the cap hook");
        let skip = body.find("if dd.skip_draw").expect("the skip arm");
        assert!(cap < skip, "the cap draws before the switch's return arms");
        // The call threads the RAW cell light (`:1014` `Lighting.GetColor`).
        let call_end = cap + body[cap..].find(')').unwrap();
        assert!(
            body[cap..=call_end].contains("raw_l"),
            "the raw cell light, not the ghosted light"
        );
        // The helper carries the C# draw args.
        let helper = &src[src.find("fn push_shroom_cap(").unwrap()..];
        let helper = &helper[..helper.find("/// One cell of the sunflower").unwrap()];
        assert!(helper.contains("- 22.0"), "the -22 x anchor (:1014)");
        assert!(helper.contains("- 26.0"), "the -26 y anchor (:1014)");
        assert!(helper.contains("60.0, 42.0"), "the 60x42 rect (:1014)");
        assert!(helper.contains("raw_l"), "Lighting.GetColor, not the ghosted l");
        assert!(helper.contains("dd.flip"), "tileSpriteEffect rides the case flip");
    }

    /// S1-G-1f draw-order witness: the back-rope hook sits at the C#
    /// dispatch position — AFTER `DrawSingleTile`'s visibility gates
    /// (`!flag` return `:1023-1026`, `IsVisible` `:992`, the dark-cell
    /// merge) and BEFORE the cell's own sprite (`DrawBasicTile` draws it
    /// first, `TileDrawing.cs:1531-1534`; `DrawTile_MinecartTrack` before
    /// the track sprites, `:3824`). Both sites tint with `drawData.tileLight`
    /// as set at `:978` (`DrawTiles_GetLightOverride`): the pre-`GetFinalLight`
    /// override bytes (`raw_light_bytes`); only the 314 track replaces it with
    /// `GetFinalLight` before `:3824` (`:3820`), keeping `l` (c2241).
    #[test]
    fn back_rope_draws_after_the_gates_before_the_cell_sprite() {
        let src = include_str!("tiles.rs");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        // Cut before the test module — its own literals must not count.
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        let visible = body.find("stats.visible += 1;").expect("the visibility gate");
        let hook = body.find("ropes::wants_back_rope").expect("the back-rope hook");
        let cell_sprite = body[hook..].find("if is_tree {").expect("the cell sprite arms");
        assert!(
            visible < hook,
            "the back rope must draw after the visibility gates (the C# !flag return)"
        );
        assert!(
            cell_sprite > 0,
            "the back rope must draw before the cell's own sprite"
        );
        // The hook call: `DrawSingleTile` sets
        // `tileDrawInfo.tileLight = DrawTiles_GetLightOverride(...)`
        // (`TileDrawing.cs:978`) BEFORE the `DrawBasicTile` platform/planter
        // gate (`:1531-1534`), so `DrawTile_BackRope` (`:3813`) tints with the
        // overridden pre-`GetFinalLight` bytes (`raw_light_bytes`). The
        // minecart track (314) replaces `tileLight` with `GetFinalLight`
        // (`:3820`) before its back-rope call (`:3824`), so it keeps `l`.
        // C# quote: `tileDrawInfo.tileLight = DrawTiles_GetLightOverride(...)`
        // (`TileDrawing.cs:978`); `Main.tileBatch.Draw(..., drawData.tileLight,
        // ...)` (`:3813`).
        let open = hook
            + body[hook..]
                .find("draw_back_rope(")
                .expect("the back-rope call");
        let close = open + body[open..].find(");").expect("the back-rope call end") + 2;
        let chosen = &body[hook..open];
        let call = &body[hook..close];
        assert!(
            chosen.contains("if tile.kind == 314 {")
                && chosen.contains("tile_light_floats_bright(raw_light_bytes, style.brightness)"),
            "the 314 connector uses GetFinalLight, the platforms the override tileLight"
        );
        assert!(
            !chosen.contains("else { raw_l }"),
            "the platform/planter back rope no longer uses the pre-override light"
        );
        assert!(
            call.contains("back_l, style"),
            "the chosen light is what draw_back_rope receives"
        );
        // Exactly one dispatch site — the gate covers both C# call sites
        // (380/platforms :1533 and the track :3824) via wants_back_rope.
        assert_eq!(
            body.matches("ropes::draw_back_rope").count(),
            1,
            "one hook, gated by wants_back_rope for both C# sites"
        );
    }

    /// W4-g84 draw-order witness: the bulb arm sits BEFORE the generic
    /// normalTileRect arm (the case-238 top 2 would otherwise route the cell
    /// into the generic sized draw) and AFTER the sunflower arm — the
    /// `DrawMultiTileGrass` roster order (`TileDrawing.cs:8947-8951`, 27
    /// first `:8943-8946`, 236/238/702 next). The transform rides the sunflower counter
    /// (`_sunflowerWindCounter`, `:9109`) and the cell's post-vision /
    /// post-`DrawTiles_GetLightOverride` light (`raw_light_bytes`,
    /// `:9166-9168`, pre-`GetFinalLight`), never the ghosted `l`. The follow-up
    /// folds the Life Fruit siblings 236/702 into the same arm (the shared
    /// `236/238/702` registration `:611-618` and size arm `:8947-8951`).
    #[test]
    fn w4_g84_the_bulb_arm_draws_before_the_generic_raised_arm() {
        let src = include_str!("tiles.rs");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        let sunflower = body.find("} else if tile.kind == 27 {").expect("sunflower arm");
        let bulb = body
            .find("236 | 238 | 702 | 485 | 490 | 652")
            .expect("MultiTileGrass family arm");
        // a16-009: the early sized/flip arm is gone, so the generic fallback
        // is the final `else` (`TileDrawing.cs:1739-1742`) after the
        // slope/join/half-brick/cage/711 arms — never before them.
        let raised = body
            .find("let flat_uv = flat_src_uv(")
            .expect("generic normalTileRect arm");
        assert!(sunflower < bulb && bulb < raised, "roster order 27 → MultiTileGrass family → generic");
        let arm = &body[bulb..raised];
        assert!(
            arm.contains("multi_tile_grass::grass_sway_2x2")
                && arm.contains("multi_tile_grass::grass_sway_3x2"),
            "the family draws through the MultiTileGrass transforms"
        );
        assert!(
            arm.contains("sunflower_wind_counter"),
            "the pass rides _sunflowerWindCounter (:9109)"
        );
        assert!(
            arm.contains("let bulb_l = tile_light_floats_bright(special_chain.unwrap_or(raw_light_bytes), style.brightness);")
                && !arm.contains("let bulb_l = if tile.fullbright_block()"),
            "the special pass reuses the cell's pre-final override light (J1, c2243)"
        );
        assert!(
            arm.contains("deferred_grass.push(MultiGrassCellDeferred")
                && !arm.contains("push_sprite_origin_rot_paint"),
            "the family records the deferred DrawMultiTileGrass cell (:427, c20994-c20996) \
             instead of drawing inline"
        );
        // c20994-c20996: the deferred buckets replay in PostDrawTiles(false)
        // order — MultiTileVines (:426) -> MultiTileGrass (:427) -> DrawGrass
        // (:431) -> DrawTrees (:433).
        let seam = body
            .find("if split_solid && !pass_solid {")
            .expect("the PostDrawTiles(false) seam");
        let seam_tail = &body[seam..];
        let vines_replay = seam_tail
            .find("deferred_vines.drain(..)")
            .expect("DrawMultiTileVines replay");
        let grass_replay = seam_tail
            .find("deferred_grass.drain(..)")
            .expect("DrawMultiTileGrass replay");
        let windy_replay = seam_tail
            .find("deferred_windy.drain(..)")
            .expect("DrawGrass replay");
        let trees = seam_tail
            .find("draw_tree_foliage(")
            .expect("DrawTrees");
        assert!(
            vines_replay < grass_replay && grass_replay < windy_replay && windy_replay < trees,
            "PostDrawTiles(false) order: DrawMultiTileVines -> DrawMultiTileGrass -> DrawGrass -> DrawTrees"
        );
        assert!(seam_tail.contains("draw_multi_grass_cell(") && seam_tail.contains("draw_windy_grass_cell("));
        // The 521-527 freeze rides the general 2x2 arm's `freeze` flag.
        assert!(
            arm.contains("521..=527") && arm.contains("freeze"),
            "the dragonfly jars freeze (num = 0, flag = false, :9131-9140)"
        );
        // One family dispatch site; the `special_chain` predicate lists the
        // roster in a different order (`238 | 236 | 702 | 485 ...`).
        assert_eq!(body.matches("236 | 238 | 702 | 485").count(), 1);
        assert_eq!(body.matches("238 | 236 | 702 | 485").count(), 1);
        assert_eq!(body.matches("tile.kind == 238").count(), 0);
    }

    /// W4-g84 follow-up draw-order witness: the MultiTileVine arm and the
    /// MultiTileGrass family both sit before the generic normalTileRect arm.
    /// c20994-c20996: the port now defers the MultiTileGrass/sunflower cells
    /// (`deferred_grass`) and the SwaysInWind grass (`deferred_windy`) to the
    /// same `PostDrawTiles(solidLayer: false)` seam as the MultiTileVines
    /// (`deferred_vines`), replaying C# order: `DrawMultiTileVines` (:426) ->
    /// `DrawMultiTileGrass` (:427) -> `DrawGrass` (:431) -> `DrawTrees` (:433).
    /// The arm rides the sunflower counter (`:9436`), the cell's post-vision /
    /// post-override light (`raw_light_bytes`, `:9686-9688`, pre-`GetFinalLight`),
    /// and skips the inline `draw_tile_flames` (the bucket draws its own flame
    /// tail, `:9793-9804`).
    #[test]
    fn w4_g84_the_vine_arm_draws_before_the_generic_raised_arm() {
        let src = include_str!("tiles.rs");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        let grass = body
            .find("236 | 238 | 702 | 485 | 490 | 652")
            .expect("MultiTileGrass family arm");
        let vine = body
            .find("multi_tile_vines::is_multi_tile_vine(tile.kind)")
            .expect("MultiTileVine arm");
        // a16-009: the generic fallback is the final `else`
        // (`TileDrawing.cs:1739-1742`), after the slope/join/half-brick/cage/
        // 711 arms.
        let raised = body
            .find("let flat_uv = flat_src_uv(")
            .expect("generic normalTileRect arm");
        assert!(
            grass < raised && vine < raised,
            "both special arms precede the generic normalTileRect arm"
        );
        let arm = &body[vine..raised];
        assert!(
            arm.contains("multi_tile_vines::vine_sway")
                && arm.contains("deferred_vines.push(VineCellDeferred"),
            "the bucket records the MultiTileVine transform for the deferred \
             PostDrawTiles(false) replay (a16-mv1-1)"
        );
        // a16-mv1-1: the recorded cells replay at the non-solid seam — the
        // C# `PostDrawTiles(solidLayer: false)` head (`TileDrawing.cs:426`),
        // before its own `DrawTrees`/`DrawVines` (`:433-435`).
        let seam = body
            .find("if split_solid && !pass_solid {")
            .expect("the PostDrawTiles(false) seam");
        assert!(
            body[seam..].contains("deferred_vines.drain(..)")
                && body[seam..].contains("multi_tile_vines::draw_vine_cell"),
            "the recorded hanging-object cells draw at the seam"
        );
        // c20994-c20996: MultiTileGrass/sunflower record into `deferred_grass`
        // and replay at the seam between vines and trees. The sunflower arm
        // (before the family) pushes first, so anchor the family's own push
        // from the family dispatch site.
        let grass_deferred = grass
            + body[grass..]
                .find("deferred_grass.push(MultiGrassCellDeferred")
                .expect("deferred MultiTileGrass record");
        assert!(
            grass < grass_deferred && grass_deferred < raised,
            "the bulb family records its deferred PostDrawTiles(false) cell"
        );
        assert!(
            arm.contains("sunflower_wind_counter"),
            "the pass rides _sunflowerWindCounter (:9436)"
        );
        assert!(
            arm.contains("let vine_l = tile_light_floats_bright(special_chain.unwrap_or(raw_light_bytes), style.brightness);")
                && !arm.contains("let vine_l = if tile.fullbright_block()"),
            "the special pass reuses the cell's pre-final override light (J1, :9686-9688)"
        );
        // The inline flame overlay is gated off for the bucket (no double-draw).
        let flame_gate = body
            .find("if !crate::render::multi_tile_vines::is_multi_tile_vine(tile.kind) {")
            .expect("the flame-overlay gate");
        assert!(
            body[flame_gate..].contains("draw_tile_flames"),
            "the gate guards the inline DrawSingleTile_Flames call"
        );
        // Exactly one vine dispatch site + the two gates that skip the
        // generic DrawSingleTile tails (the flame overlay and the glow bind,
        // a16-066).
        assert_eq!(
            body.matches("multi_tile_vines::is_multi_tile_vine(tile.kind)").count(),
            4, // the special_chain predicate + the dispatch arm + the flame gate + the glow gate
        );
    }
    /// W4-g83 wiring witness: the reverse-vine (549) crawl sits at the C#
    /// switch position (`TileDrawing.cs:551-553`) — right after the forward
    /// vine arm (`:541-550`), BEFORE the draw-data dispatch and any
    /// light/visibility gate (the switch precedes them all), and the cell
    /// `continue`s inline (`:553`) exactly like the vine arm (`:550`).
    #[test]
    fn w4_g83_the_reverse_crawl_rides_the_switch_and_skips_the_inline_draw() {
        let src = include_str!("tiles.rs");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        let forward = body
            .find("vines::collect_vine_root(")
            .expect("the forward crawl");
        let reverse = body
            .find("vines::collect_reverse_vine_root(")
            .expect("the reverse crawl");
        let dd = body
            .find("let (dd, glow) = if active")
            .expect("the drawdata dispatch");
        let visible = body.find("stats.visible += 1;").expect("the visibility gate");
        assert!(forward < reverse, "case 549 follows the vine cases (:551)");
        assert!(
            reverse < dd && reverse < visible,
            "the crawl runs before any draw/light gate (the switch head)"
        );
        // The inline skip covers both families — the C# `continue`s.
        assert!(
            body.contains("if vine_cell || reverse_vine_cell {"),
            "the 549 cell never draws through DrawSingleTile (:553)"
        );
        // One crawl site, one dedup set — `_reverseVineRootsPositions`.
        assert_eq!(body.matches("vines::collect_reverse_vine_root(").count(), 1);
    }

    /// W4-g83 wiring witness: `PostDrawTiles`' nature order — `DrawVines`
    /// (`TileDrawing.cs:434`) BEFORE `DrawReverseVines` (`:435`), both after
    /// the tree-canopy pass (`DrawTrees`, `:433`).
    #[test]
    fn w4_g83_the_rising_pass_draws_after_the_hanging_pass() {
        let src = include_str!("tiles.rs");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        let trees = body.find("draw_tree_foliage(").expect("the canopy pass");
        let vines = body.find("vines::draw_vines(").expect("the hanging pass");
        let reverse = body
            .find("vines::draw_reverse_vines(")
            .expect("the rising pass");
        assert!(trees < vines && vines < reverse, "DrawTrees→DrawVines→DrawReverseVines");
        // c20948-c20953: the fused seam AND the `ScreenExtras` replay both
        // draw the rising vines (TileDrawing.cs:434-435).
        assert_eq!(body.matches("vines::draw_reverse_vines(").count(), 2);
    }

    /// TILE-DRAW-2 (W4-f15) draw-order witness: the glow bind sits at the
    /// C# `DrawSingleTile` position — AFTER `DrawBasicTile`'s tail (the
    /// flames hook, `TileDrawing.cs:1743`) and gated on the second
    /// switch's record (`:1361` `glowTexture != null`). The record is no
    /// longer dropped (`_glow` is gone), the platform anchor is the
    /// sprite `pos`, and the 412 cross-fade reads `Main.tileFrame[412]`.
    #[test]
    fn td2_glow_bind_draws_after_the_flames_hook() {
        let src = include_str!("tiles.rs");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        assert!(
            !body.contains("let _glow"),
            "the glow record must be consumed, not dropped (TILE-DRAW-2)"
        );
        let flames = body.find("draw_tile_flames(r, lookups").expect("flames hook");
        let glow = body
            .find("tile_glow::draw_tile_glow(")
            .expect("the glow bind");
        assert!(
            glow > flames,
            "the glow bind follows DrawBasicTile's flames tail (:1743 → :1361)"
        );
        // Exactly one bind site; the record gate is `if let Some(g)`.
        assert_eq!(body.matches("tile_glow::draw_tile_glow").count(), 1);
        let gate = &body[flames..glow];
        assert!(gate.contains("if let Some(g) = glow"));
        // The call feeds the sprite anchor + the 412 animator row.
        let call = &body[glow..glow + 700];
        assert!(call.contains("tile_anim.animation_row(412)"));
        assert!(call.contains("show_invisible_blocks,"));
        // The dark-merge gate counts the glow record (:971 flag) — the
        // shared `tile_draw_gate` receives `glow.is_some()` (J1-1).
        assert!(body.contains("glow.is_some(),"));
    }

    /// c5243 witness: the live pass runs the second-switch glow record for
    /// tree kinds too — ash-tree 634 emits `GlowMask[315]`
    /// (`TileDrawing.cs:6181-6185`) with the 20x20 first-switch metrics
    /// (`:4696-4716`) while the dedicated trunk arm keeps its sprite.
    #[test]
    fn c5243_tree_kinds_run_the_glow_switch() {
        let src = include_str!("tiles.rs");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        let arm = &body
            [body
                .find("} else if is_tree && marker.is_none() {")
                .expect("c5243 tree glow arm")
                ..body
                    .find("(tr_core::drawdata::TileDrawData::default(), None)")
                    .expect("tree fallback arm")];
        assert!(
            arm.contains("crate::drawdata_cases_a::glow_switch(")
                && arm.contains("dd.width = 20;")
                && arm.contains("(dd, glow)"),
            "tree kinds must run the second-switch glow record (ash tree 634 -> GlowMask[315])"
        );
    }

    /// S1-G-1f draw-feed witness: the animator's rows/counters feed the
    /// per-cell drawdata resolution (`Main.tileFrame[typeCache]`,
    /// `TileDrawing.cs:4573` in `GetTileDrawData` / `:1139` in
    /// `DrawSingleTile`) — `draw_data`, `apply_world_corrections` and
    /// `case_draw_data` all receive `anim_row`, and slice B's counter arm
    /// receives `anim_counter`; the weather-vane bob rides `CaseInputs`.
    #[test]
    fn the_animator_rows_feed_the_drawdata_dispatch() {
        let src = include_str!("tiles.rs");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        let dd_block = &body[body.find("let (dd, glow) = if active").unwrap()
            ..body.find("// Resolve the drawn tile frame once").unwrap()];
        assert!(
            dd_block.contains("tile_anim.animation_row(tile.kind)"),
            "draw_data's tile_frame is Main.tileFrame[kind]"
        );
        assert!(
            dd_block.contains("tile_anim.tile_frame_counter[tile.kind as usize]"),
            "slice B's counter is Main.tileFrameCounter[kind]"
        );
        // draw_data, apply_world_corrections and case_draw_data take
        // anim_row, and apply_cases_a takes it for 564's pre-clear glow
        // rect (TILE-DRAW-2) — four `anim_row,` arguments; case_draw_data
        // takes the counter pair.
        assert_eq!(dd_block.matches("anim_row,").count(), 4);
        assert!(dd_block.contains("anim_counter,"));
        assert!(body.contains("weather_vane_bobframe: tile_anim.weather_vane_bobframe"));
    }

    /// W4-d115 wiring round — the dodge afterimages draw BEFORE the main
    /// player copy (`LegacyPlayerRenderer.cs:433-467` precedes the
    /// `:468-475` final draw), inside the same cached player pass, and
    /// the counter step runs in the draw orchestrator (the C# steps it
    /// inside the renderer block — the port steps the live field before
    /// the render clone). Source-scan witness, the back-rope convention.
    /// The pass lives in the shared `draw_local_player` unit both C# player
    /// slots call (`Main.cs:65018` behind-NPCs, `:63961` after-projectiles).
    #[test]
    fn w4_d115_wiring_the_dodge_ghosts_draw_before_the_main_player_copy() {
        let src = include_str!("tiles.rs");
        let local = &src[src.find("fn draw_local_player(").unwrap()..];
        let local = &local[..local.find("pub(crate) fn draw_tiles(").unwrap()];
        let ghosts = local
            .find("draw_dodge_afterimages(")
            .expect("the afterimage pass is wired");
        let main = local[ghosts..].find("draw_player(").expect("the main copy");
        assert!(main > 0, "the ghosts draw before the main copy (:433-467 < :468)");
        // The seated slot rides the behind-NPCs phase inside `draw_tiles`; the
        // normal slot (`DrawPlayers_AfterProjectiles`, `Main.cs:63961`) moved
        // to `draw_post_projectile_players_and_npcs`, called from
        // `frame/draw.rs` AFTER the projectile pass (c1443-c1445).
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        let behind = body
            .find("draw_phase(\"players_behind_npcs\")")
            .unwrap();
        let seated_call =
            behind + body[behind..].find("draw_local_player(").expect("the seated slot");
        assert!(seated_call > behind, "the seated copy rides the behind-NPCs phase");
        assert!(
            !body.contains("draw_phase(\"player\")"),
            "the after-projectile player pass left the tile pass"
        );
        let draw_check = include_str!("../app/frame/draw.rs");
        let player_phase = draw_check
            .find("draw_phase(\"player\")")
            .expect("the player phase");
        let tail_call = draw_check
            .find("draw_post_projectile_players_and_npcs(")
            .expect("the after-projectile player pass");
        assert!(
            player_phase < tail_call,
            "the normal copy rides the player phase after the projectiles"
        );
        // Two afterimage dispatches: the local player (`draw_local_player`)
        // and the remote copies' Brain of Confusion animation counter
        // (`draw_post_projectile_players_and_npcs`, `Player.cs:38401`).
        assert_eq!(local.matches("draw_dodge_afterimages(").count(), 2);
        // The step lives in the draw orchestrator, before the clone.
        let draw_src = include_str!("../app/frame/draw.rs");
        let step = draw_src
            .find("step_shadow_dodge_draw_counter()")
            .expect("the counter step is wired");
        let clone = draw_src.find("let render_player =").unwrap();
        assert!(step < clone, "the step runs before the render clone");
    }
    /// W4-g78 draw-feed witness (WRITTEN NOT RUN): the tile pass's three
    /// Echo gates read the ONE sight input — the wall layer
    /// (`WallDrawing.cs:91`), the dark-coverage merge
    /// (`Main.DrawBlack` `Main.cs:59567-59648`, `TimeLogger.DrawBlackTiles`
    /// `:59647`) and the per-cell `IsVisible`
    /// (`TileDrawing.cs:992`) — and the per-cell gate is the shared
    /// `scene::tile_is_visible` port (the row-48/541/631 overrides included),
    /// not the bare coating bit the pre-wave pass read.
    #[test]
    fn w4_g78_the_echo_gates_ride_the_sight_input() {
        let raw = include_str!("tiles.rs");
        let src = raw.replace("\r\n", "\n");
        let src = src.as_str();
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        // The wall layer: one wall_visible call with the coating bit + sight.
        let wall_layer = &src[src.find("pub(crate) fn draw_wall_layer_with_sight(").unwrap()..];
        let wall_layer = &wall_layer[..wall_layer.find("#[cfg(test)]").unwrap_or(wall_layer.len())];
        assert!(wall_layer.contains(
            "if !wall_visible(\n                tile.wall,\n                extras & EXTRAS_INVISIBLE_WALL != 0,\n                show_invisible,\n            ) {"
        ));
        // The per-cell gate: the shared `tile_draw_gate` (which owns the
        // `IsVisible` veto internally) — the direct `tile_is_visible` call
        // before `stats.visible += 1`, plus J7-8's multi-tile-vine flame-seed
        // scan, which must sight-filter its cells the same way (an
        // Echo-hidden first cell must not seed the strip).
        assert_eq!(body.matches("tr_core::scene::tile_is_visible").count(), 2,
            "the per-cell IsVisible call + the J7-8 seed scan");
        assert!(body.contains("let extras = world.extras_at(row_base + tx as usize);"),
            "the cell reads its extras byte once (C0096)");
        assert!(body.contains(
            "                    fullbright_wall,\n                    invisible_block,\n                    show_invisible_blocks,"
        ), "the gate receives the Glow-wall / Echo-coating bits from that byte");
        assert!(body.contains(
            "                    tile.frame_y,\n                    invisible_block,\n                    show_invisible_blocks,"
        ), "the IsVisible gate receives the Echo-coating bit from that byte");
        assert!(body.contains("tr_render::animated_tiles::tile_draw_gate("),
            "the merge rides the shared flag predicate (J1-1)");
        // No bare-coating `continue` survives (the pre-wave gate).
        assert!(!body.contains("if world.invisible_block(tx, ty) {"));
        assert!(!body.contains("if world.invisible_wall(tx, ty) {"));
        // The vine strips receive the same sight value.
        assert!(body.contains("&vine_roots,\n            show_invisible_blocks,"));
    }

    /// The wall pass owns a `TileBatch` cycle (`WallDrawing.cs:108-205`,
    /// closed by `RestartLayeredBatch`): the fused `All` walk pushes
    /// background liquid/NPC sprites into the world range BEFORE the wall
    /// layer (`render/tiles.rs:1849-1946`), so without the `begin_tile_batch`
    /// the wall black's `SetLayer` (`emit_dark_run`) trips `TileBatch`'s
    /// first-layer-after-sprites guard (`TileBatch.cs:246-250`) — the
    /// play-session panic "Sprites have already been added before setting the
    /// first layer" when the camera reaches a dark-walled area.
    #[test]
    fn the_wall_pass_opens_and_closes_its_own_tile_batch() {
        let raw = include_str!("tiles.rs");
        let src = raw.replace("\r\n", "\n");
        let wall_layer =
            &src[src.find("pub(crate) fn draw_wall_layer_with_sight(").unwrap()..];
        let wall_layer =
            &wall_layer[..wall_layer.find("#[cfg(test)]").unwrap_or(wall_layer.len())];
        let begin = wall_layer
            .find("r.begin_tile_batch();")
            .expect("the wall pass opens a TileBatch pass");
        let end = wall_layer
            .find("r.end_tile_batch();")
            .expect("the wall pass closes its TileBatch pass");
        assert!(begin < end, "begin precedes end");
        let first_emit = wall_layer.find("emit_dark_run(").unwrap();
        assert!(
            begin < first_emit,
            "the pass opens before the first black-strip SetLayer"
        );
    }

    /// A07-0001: `WallDrawing.cs:119` arms a per-wall `TileBatch.SetLayer`
    /// `(solid << 21) | (paint << 16) | wall` before the wall quad. Without
    /// it a lit wall leaves the batch cursor unarmed and the next dark strip
    /// panics on the first-layer guard, and overlapping walls lose the C#
    /// z-order (`(solid<<21)|(paint<<16)|wall`, not the sheet auto-increment).
    #[test]
    fn a07_0001_wall_pass_arms_the_per_cell_wall_layer() {
        let raw = include_str!("tiles.rs");
        let src = raw.replace("\r\n", "\n");
        let wall = &src[src.find("pub(crate) fn draw_wall_layer_with_sight(").unwrap()..];
        let wall = &wall[..wall.find("#[cfg(test)]").unwrap_or(wall.len())];
        let set = wall
            .find("((solid_cell as u32) << 21) | ((wall_paint as u32) << 16) | (tile.wall as u32)")
            .expect("per-wall SetLayer key");
        let quad = wall.find("stats.quads += push_wall_lit(").expect("wall quad");
        let glitter = wall.find("if tile.wall == 347 {").expect("347 glitter");
        assert!(set < quad, "the layer is armed before the wall quad push");
        assert!(quad < glitter, "one SetLayer per wall; glitter auto-increments");
        assert!(wall.contains("let extras = world.extras_at(ty as usize * width + tx as usize);"));
        assert!(wall.contains("let wall_paint = extras & EXTRAS_WALL_PAINT_MASK;"));
        assert!(wall.contains("wall_paint,\n                wall_white,"));
    }

    /// W4-g78: the shown echo wall (318) draws WHITE and never merges into
    /// black coverage — `WallDrawing.cs:100-103` (`color = Color.White` for
    /// wall 318) + `Main.wallLight[318] = true` (`Main.cs:10866`) take the
    /// flat-colour arm regardless of the cell light. The wall pass feeds
    /// the white flag as `fullbright || kind == WALL_ECHO`.
    #[test]
    fn w4_g78_the_shown_echo_wall_feeds_white() {
        let raw = include_str!("tiles.rs");
        let src = raw.replace("\r\n", "\n");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        assert!(
            body.contains("extras & EXTRAS_FULLBRIGHT_WALL != 0 || tile.wall == WALL_ECHO"),
            "the echo wall rides the white-light flag (WallDrawing.cs:100-103)"
        );
        assert!(
            body.contains(
                "glow_mask_id,\n                    fullbright_wall,\n                    invisible_block,"
            ),
            "a shown echo wall (318) / a fullbright wall lifts the shared flag (J1-1)"
        );
    }

    /// J1-5 — `WallDrawing.cs:96-103`: the Glow coating
    /// (`tile.fullbrightWall()`) and wall 318 repaint the colour white
    /// BEFORE the black test (`:104-115`), so a Glow-painted wall draws in an
    /// unlit cell. R-1: the wall loop lives ONLY in `draw_wall_layer*` now;
    /// the fused pass contributes the white flag to the black-coverage split,
    /// and the wall pass skips only a dark cell with a non-white wall.
    #[test]
    fn j1_5_glow_walls_survive_the_black_test() {
        let raw = include_str!("tiles.rs");
        let src = raw.replace("\r\n", "\n");
        // The fused pass.
        let fused = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let fused = &fused[..fused
            .find("pub(crate) fn draw_wall_layer(")
            .unwrap_or_else(|| fused.find("#[cfg(test)]").unwrap())];
        // The fused pass rides the shared tile gate: `tile.wall` +
        // `world.fullbright_wall(tx, ty)` lift the flag (wall 318/fullbright
        // wall, TileDrawing.cs:988-991) inside `tile_draw_gate` (c21004).
        assert!(
            fused.contains("tr_render::animated_tiles::tile_draw_gate("),
            "the fused tile-black gate is the shared predicate (J1-5)"
        );
        assert!(
            fused.contains("                    tile.wall,\n")
                && fused.contains("                    fullbright_wall,\n")
                && fused.contains("                    invisible_block,\n"),
            "the fused tile-black gate feeds tile.wall + fullbright_wall + invisible_block (J1-5, c21004)"
        );
        // The standalone wall layer.
        let layer = &src[src.find("pub(crate) fn draw_wall_layer(").unwrap()..];
        let layer = &layer[..layer.find("#[cfg(test)]").unwrap_or(layer.len())];
        assert!(
            layer.contains("let wall_white = extras & EXTRAS_FULLBRIGHT_WALL != 0 || tile.wall == WALL_ECHO;"),
            "draw_wall_layer lifts the same flag (J1-5)"
        );
        assert!(
            layer.contains("if light_is_zero(light.get(tx, ty), style.brightness) && !wall_white {"),
            "draw_wall_layer's black test exempts them too (J1-5)"
        );
    }

    /// R-1/R-2 witness (fix/r1-walls, WRITTEN NOT RUN — code-only mode):
    ///  * R-1: the fused pass dispatches the wall layer exactly ONCE; the
    ///    re-inlined loop that emitted every wall a second time is gone, and
    ///    the remaining call keeps the C# order (MoonMoon NPCs → walls → WoF,
    ///    `Main.cs:64989-64992`).
    ///  * R-2: the tile black (`TileDrawing.cs:997-1000`, flag lift
    ///    `:988-991`) and the wall black
    ///    (`WallDrawing.cs:104-115`) are independent gates, so a flame/glow
    ///    tile (`gate.draw`) still paints its wall's black coverage.
    #[test]
    fn r1_single_wall_dispatch_and_r2_independent_black_gates() {
        let raw = include_str!("tiles.rs");
        let src = raw.replace("\r\n", "\n");
        let fused = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let fused = &fused[..fused
            .find("pub(crate) fn draw_wall_layer(")
            .unwrap_or_else(|| fused.find("#[cfg(test)]").unwrap())];

        // R-1: exactly one wall dispatch, and it is the sighted entry.
        assert_eq!(
            fused.matches("draw_wall_layer_with_sight(").count(),
            1,
            "R-1: the fused pass must dispatch the wall layer once"
        );
        assert!(
            !fused.contains("stats.walls += 1;"),
            "R-1: no second wall emitter remains inside the fused cell loop"
        );
        let moon = fused.find("draw_phase(\"npcs_moon_moon\")").unwrap();
        let walls = fused.find("draw_wall_layer_with_sight(").unwrap();
        let wof = fused.find("crate::render::wof::draw_wof(").unwrap();
        assert!(
            moon < walls && walls < wof,
            "R-1: walls draw after the MoonMoon cache (:64989) and before WoF (:64992)"
        );

        // The single emitter lives inside the wall pass.
        let layer = &src[src.find("pub(crate) fn draw_wall_layer_with_sight(").unwrap()..];
        let layer = &layer[..layer.find("#[cfg(test)]").unwrap_or(layer.len())];
        assert_eq!(
            layer.matches("stats.walls += 1;").count(),
            1,
            "R-1: one wall-sprite emit site (WallDrawing.DrawWalls)"
        );

        // B02: the wall black moved into `WallDrawing.DrawWalls` — the tile
        // pass keeps only the tile's own `!flag` black.
        assert!(
            fused.contains("let tile_black = gate.draw_black && active;"),
            "B02: the tile's own black stays its `!flag` gate"
        );
        assert!(
            !fused.contains("wall_black"),
            "B02: no wall-black term remains in the tile pass"
        );
        assert!(
            fused.contains("if tile_black {"),
            "B02: the fused black run is the tile black only"
        );
        assert!(
            !fused.contains("if !gate.draw && ((gate.draw_black && active) || wall_black)"),
            "B02: the old combined gate (which hid a flame cell's wall) is gone"
        );
        // The wall layer owns the wall black; a16-t06-3: EVERY zero-light
        // wall joins the strip (`WallDrawing.cs:106-110` has no transparency
        // test) and `wall_transparent` only gates the corner-colour path.
        let wall_layer = &src[src.find("pub(crate) fn draw_wall_layer_with_sight(").unwrap()..];
        let wall_layer = &wall_layer[..wall_layer.find("#[cfg(test)]").unwrap_or(wall_layer.len())];
        assert!(
            wall_layer.contains("&& !wall_transparent(tile.wall)"),
            "B02: `wall_transparent` is the `:129` corner-colour gate"
        );
        assert!(
            wall_layer.contains("emit_dark_run(r, white, run_start, tx - 1, ty, stats, black_off, 0);"),
            "B02: the wall pass emits its own contiguous per-row black strip"
        );
        // B02: the black arm is independent of `tile.active()` (the old bug
        // dropped AIR+wall cells before the tile walk) and runs BEFORE the
        // atlas-sheet lookup (the C# `DrawOwnBlacks` arm precedes LoadWall).
        let dark = &wall_layer[wall_layer
            .find("if light_is_zero(light.get(tx, ty), style.brightness) && !wall_white {")
            .expect("the wall black arm")
            ..wall_layer
                .find("// A lit/white wall ends the dark run.")
                .expect("the lit run close")];
        assert!(!dark.contains("tile.active()"), "B02: air+wall cells still black");
        assert!(
            !dark.contains("wall_transparent(tile.wall)"),
            "a16-t06-3: glass walls black like every other zero-light wall"
        );
        assert!(
            wall_layer.find("if light_is_zero(light.get(tx, ty), style.brightness)").unwrap()
                < wall_layer.find(".missing_walls.insert").unwrap(),
            "B02: black is decided before the sheet lookup"
        );

        // c21004: the wallTarget pass draws NO tile black (C# `RenderBlacks`
        // → `DrawBlack(intoRenderTargets: true)` returns immediately while
        // `DrawOwnBlacks` is true, Main.cs:59569-59572); tile black stays in
        // the tile halves' `tile_draw_gate` (TileDrawing.cs:997-1000).
        let wall_half = fused
            .find("if tile_filter == TileFilter::Wall {")
            .expect("the RenderBlacks arm");
        let wall_half_end = fused
            .find("let extras = world.extras_at(row_base + tx as usize);")
            .expect("the post-wall-arm extras read");
        let wall_half = &fused[wall_half..wall_half_end];
        assert_eq!(
            wall_half.matches("continue;").count(),
            1,
            "c21004: the wall target skips every tile cell (walls only)"
        );
        assert!(
            !wall_half.contains("is_tile_black")
                && !wall_half.contains("emit_dark_run")
                && !wall_half.contains("wall_black"),
            "c21004: no tile or wall black is painted into the wall target"
        );
    }

    /// W4-g34 union draw-feed witness (WRITTEN NOT RUN — code-only mode):
    /// the cage rewrite covers ALL 92 ids (`is_cage_kind`, research/197
    /// §2.2 — the g33 42 + g34 50 union) and reads the wired cage animator
    /// through `furniture_post_pass`'s `frame_of` (the C# `GetTileDrawData`
    /// cage arms, `TileDrawing.cs:5737-6012`: big 5737-5863, small 5864-5945,
    /// water/jellyfish 5946-6012); the `Main.critterCage` flag is cleared at
    /// the pass head (`:479`) and raised for every cage cell (`:5780` etc.).
    /// The old `cage > glow` assertion is INVERTED by the order witness
    /// below (research/197 §2.3 — f14's slice-B/A order).
    #[test]
    fn the_cage_rewrite_feeds_from_the_cage_animator() {
        let src = include_str!("tiles.rs");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        let dd_block = &body[body
            .find("let (dd, glow) = if active")
            .unwrap()
            ..body.find("// Resolve the drawn tile frame once").unwrap()];
        // The rewrite is gated on the FULL cage set and reads the animator.
        assert!(
            dd_block.contains("is_cage_kind(tile.kind)"),
            "the rewrite covers all 92 cage ids (the union wiring)"
        );
        assert!(
            dd_block.contains("cage_anim.frame_of(table, row, idx)"),
            "the cage frame rides the wired animator's tables"
        );
        assert_eq!(
            dd_block.matches("tr_core::drawdata_furniture::furniture_post_pass(").count(),
            1,
            "exactly one live cage dispatch site"
        );
        assert_eq!(
            dd_block.matches("cage_draw_data(").count(),
            0,
            "no second direct cage_draw_data call beside furniture_post_pass (a16-183)"
        );
        // The proximity flag: cleared at the head, raised per cage cell.
        assert!(
            body.contains("*critter_cage = false;"),
            "the pass head clears Main.critterCage (TileDrawing.cs:479)"
        );
        assert!(
            body.contains("*critter_cage = true;"),
            "a drawn cage cell raises Main.critterCage (TileDrawing.cs:5780)"
        );
        assert!(
            body.contains("is_cage_kind(tile.kind)"),
            "the flag covers EVERY cage kind (the animator is whole)"
        );
    }

    /// W4-g34 composite-order witness (WRITTEN NOT RUN — f14's
    /// `w4_f14_the_cage_post_pass_rides_the_first_switch_tail` adapted to
    /// the `furniture_post_pass` call, research/197 §2.3/§5): the cage
    /// rewrite sits at the C# FIRST `GetTileDrawData` switch's tail
    /// (TileDrawing.cs:5737-6012) — AFTER `draw_data` + slice B's
    /// delegated first-switch cases and BEFORE slice A's SECOND switch,
    /// whose 568/569/570/580 glow rects read `tileFrameY + addFrY`
    /// POST-cage (`:6196-6214`), and BEFORE the source-rect resolve
    /// (`:1016`). This REPLACES the old post-slice-A `cage > glow` pin
    /// (the assertion INVERTS to glow > post-cage-read).
    #[test]
    fn the_cage_rewrite_rides_the_first_switch_tail() {
        let src = include_str!("tiles.rs");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        let dd_block = &body[body
            .find("let (dd, glow) = if active")
            .unwrap()
            ..body.find("// Resolve the drawn tile frame once").unwrap()];
        let cases_a = dd_block.find("apply_cases_a").expect("slice A dispatch");
        let chest = dd_block
            .find("is_basic_chest(tile.kind)")
            .expect("the chest rewrite gate");
        assert!(
            cases_a < chest,
            "the chest rewrite runs after GetTileDrawData (TileDrawing.cs:1002)"
        );
    }

    /// W4-d58 draw-feed witness: the chest rewrite sits at the C#
    /// `CacheSpecialDraws_Part2` position — AFTER the whole `GetTileDrawData`
    /// dispatch (static table + world corrections + slice B + slice A) and
    /// BEFORE the source-rect resolution (`DrawSingleTile`,
    /// `TileDrawing.cs:1002` vs `:1016`), gated on `BasicChest` and keyed on
    /// the per-draw `_chestPositions` cache. The lid frame comes from the
    /// store (`Main.chest[i].frame`, `:4344`) — read-only, no RNG draw.
    #[test]
    fn w4_d58_the_chest_rewrite_runs_after_the_dispatch_before_the_rect() {
        let src = include_str!("tiles.rs");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        let dd_block = &body[body
            .find("let (dd, glow) = if active")
            .unwrap()
            ..body.find("// Resolve the drawn tile frame once").unwrap()];
        let chest = dd_block
            .find("is_basic_chest(tile.kind)")
            .expect("the chest rewrite gate");
        assert!(
            dd_block[chest..].contains("tr_render::chest_frame_adjust"),
            "the +0/38/76 selection lives in tr-render"
        );
        assert!(
            dd_block[chest..].contains("crate::chest::chest_draw_frame"),
            "the lid frame rides the _chestPositions cache (:4332-4334)"
        );
        // Exactly one rewrite site, and the per-draw cache is fresh per call
        // (ClearLegacyCachedDraws, :6736-6745). Count the CALL (`let adj =`),
        // not the name — the citation comment above the gate mentions it too.
        assert_eq!(body.matches("let adj = tr_render::chest_frame_adjust").count(), 1);
        assert!(body.contains("let mut chest_positions"));
        // The rewrite writes addFr + the height clamp, nothing else.
        let rewrite = &dd_block[chest..];
        assert!(rewrite.contains("dd.add_fr_x = adj.add_fr_x;"));
        assert!(rewrite.contains("dd.add_fr_y = adj.add_fr_y;"));
        assert!(rewrite.contains("dd.height = h as u16;"));
    }

    /// W4-f14 composite-order witness: the cage post-pass sits at the C#
    /// FIRST `GetTileDrawData` switch's tail (TileDrawing.cs:5737-6012) —
    /// AFTER `draw_data` + slice B's delegated first-switch cases and
    /// BEFORE slice A's SECOND switch, whose 568/569/570/580 glow rects
    /// read `tileFrameY + addFrY` POST-cage (`:6196-6214`), and BEFORE the
    /// source-rect resolve (`:1016`). The `Main.critterCage = true` side
    /// effect rides the same gated block (`:5780` etc.).
    #[test]
    fn w4_f14_the_cage_post_pass_rides_the_first_switch_tail() {
        let src = include_str!("tiles.rs");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        let dd_block = &body[body
            .find("let (dd, glow) = if active")
            .unwrap()
            ..body.find("// Resolve the drawn tile frame once").unwrap()];
        let table = dd_block.find("tr_core::drawdata::draw_data(").expect("the static table");
        let cases_b = dd_block
            .find("crate::drawdata_cases_b::case_draw_data_with_temporary_animations(")
            .expect("slice B");
        let cage = dd_block
            .find("tr_core::drawdata_furniture::furniture_post_pass(")
            .expect("the cage rewrite");
        let cases_a = dd_block
            .find("crate::drawdata_cases_a::apply_cases_a")
            .expect("slice A");
        assert!(table < cases_b, "slice B follows the static table");
        assert!(cases_b < cage, "the cage groups are the FIRST switch's tail");
        assert!(
            cage < cases_a,
            "the SECOND switch's glow rects read the POST-cage addFrY (:6196-6214)"
        );
        // The gate precedes the rewrite and feeds the animator's tables.
        let gate = dd_block.find("is_cage_kind(tile.kind)").unwrap();
        assert!(gate < cage, "the cage-kind gate precedes the rewrite");
        assert!(dd_block.contains("cage_anim.frame_of(table, row, idx)"));
        // The source-rect resolve reads the final addFrX/addFrY (:1016).
        assert!(cage < body.find("// Resolve the drawn tile frame once").unwrap());
    }

    /// W4-g34 union acceptance pin (WRITTEN NOT RUN — g33's
    /// `wired_cage_rewrite_matches_the_static_arms_at_t0` retargeted to
    /// `CritterCageAnimator`, research/197 §5): with the vanilla t=0 tables
    /// the wired cage rewrite is byte-equal to the static arms for EVERY
    /// one of the 92 cage ids — the union wiring changes no pixel until
    /// the animator moves the tables.
    #[test]
    fn wired_cage_rewrite_matches_the_static_arms_at_t0() {
        let a = tr_core::critter_cage_anim::CritterCageAnimator::new();
        let src = include_str!("tiles.rs");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        let dd_block = &body[body
            .find("let (dd, glow) = if active")
            .unwrap()
            ..body.find("// Resolve the drawn tile frame once").unwrap()];
        let cage = dd_block
            .find("tr_core::drawdata_furniture::furniture_post_pass(")
            .expect("the cage rewrite");
        let cages: &[u16] = &[
            275, 276, 277, 278, 279, 280, 281, 296, 297, 309, 358, 359, 413, 414, 542, 550, 551,
            553, 554, 558, 559, 599, 600, 601, 602, 603, 604, 605, 606, 607, 608, 609, 610, 611,
            612, 632, 640, 643, 644, 645, 710, 285, 286, 298, 299, 310, 339, 361, 362, 363, 364,
            391, 392, 393, 394, 532, 533, 538, 544, 555, 556, 582, 619, 629, 282, 505, 543, 598,
            568, 569, 570, 288, 289, 290, 291, 292, 293, 294, 295, 360, 580, 620, 521, 522, 523,
            524, 525, 526, 527, 316, 317, 318,
        ];
        assert_eq!(cages.len(), 92);
        for &kind in cages {
            let static_arm = tr_core::drawdata::draw_data(kind, 13, 7, 18, 18, 0, false);
            let wired = tr_core::drawdata_furniture::cage_draw_data(
                kind, 13, 7, 18, 18,
                tr_core::drawdata_furniture::CAGE_FRAMES,
                |t, r, i| a.frame_of(t, r, i),
            )
            .unwrap();
            assert_eq!(wired, static_arm, "kind {kind}");
        }
        // Exactly one cage rewrite site, gated on a cage kind, and the flag
        // set rides the same block BEFORE the table lookup. The direct
        // `cage_draw_data` call has ONE caller (`furniture_post_pass`);
        // draw_tiles must not call it a second time (a16-183).
        assert_eq!(
            dd_block.matches("tr_core::drawdata_furniture::furniture_post_pass(").count(),
            1
        );
        assert_eq!(
            dd_block.matches("cage_draw_data(").count(),
            0,
            "no second direct cage rewrite call beside furniture_post_pass"
        );
        assert!(dd_block.contains("is_cage_kind(tile.kind)"));
        let gate = dd_block.find("is_cage_kind(tile.kind)").unwrap();
        let flag = dd_block.find("cage_anim.critter_cage = true").unwrap();
        assert!(gate < flag && flag < cage, "the flag set gates the rewrite");
        // The lookup feeds the animator's tables (not a zero stand-in).
        assert!(dd_block.contains("cage_anim.frame_of(table, row, idx)"));
        // The chest half stays unwired here (the W4-d58 seam owns :1002):
        // the post-pass call carries only the cage tables + the animator,
        // never a chest frame.
        let post = dd_block.find("furniture_post_pass(").unwrap();
        let call = &dd_block[post..(post + 400).min(dd_block.len())];
        assert!(
            !call.contains("chest"),
            "the chest half stays unwired here (W4-d58 owns :1002)"
        );
    }

    /// W4-f14 flag-clear witness: `Main.critterCage = false` rides the
    /// walk's start (the port's stand-in for the non-solid layer's
    /// `Draw` head, TileDrawing.cs:477-480), BEFORE any cell can set it.
    #[test]
    fn w4_f14_the_walk_start_clears_the_cage_flag() {
        let src = include_str!("tiles.rs");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        let clear = body.find("cage_anim.critter_cage = false").expect("the clear");
        let set = body.find("cage_anim.critter_cage = true").expect("the set");
        let walk = body
            .find("let mut run_start = -1i32;")
            .expect("the tile walk's head");
        assert!(clear < walk && walk < set, "the clear precedes the walk");
        assert_eq!(body.matches("cage_anim.critter_cage = false").count(), 1);
    }

    // S1-G-9: `DrawSingleTile_SlicedBlock`'s per-slice light chain
    // (`TileDrawing.cs:3603-3606` high arm, `:3661-3664` medium arm): the
    // slice averages the neighbourhood colour with the tile's own RAW light
    // (`drawData.tileLight`, `:3553`), then `GetFinalLight` (`:4394-4427`
    // Color, `:4429-4440` Vector3) applies the tint and the actuation ghost
    // (`Tile.actColor`, `Tile.cs:282-288`) or `Main.shine` to that AVERAGE.
    #[test]
    fn sliced_block_averages_the_neighbourhood_with_the_own_light() {
        // The centre slice: (own + own) * 0.5 = own; an edge slice: the
        // average of the two.
        let own = [0.8, 0.6, 0.4];
        assert_eq!(sliced_light(own, own, false), own);
        let edge = sliced_light([0.2, 0.2, 0.2], own, false);
        assert_eq!(edge, [0.5, 0.4, 0.3]);
    }

    #[test]
    fn sliced_block_applies_the_actuation_ghost_per_slice() {
        // `TileDrawing.cs:4432-4434`: the actuated tile's RGB x 0.4 rides
        // the per-slice GetFinalLight — the ghost hits the AVERAGE, not the
        // raw slice.
        let got = sliced_light([0.5, 0.5, 0.5], [0.1, 0.1, 0.1], true);
        assert!((got[0] - 0.12).abs() < 1e-6, "{got:?}");
        // The pre-fix shapes: the ghost on the raw neighbour (no average)
        // reads 0.2, whereas the own-light double ghost reads 0.04
        // (0.1 x 0.4) — the regression pin.
        let raw_neighbour_ghost = 0.5f32 * 0.4;
        assert!((raw_neighbour_ghost - 0.2).abs() < 1e-6);
        assert!((raw_neighbour_ghost - got[0]).abs() > 0.05);
    }

    #[test]
    fn sliced_block_uses_the_raw_own_light_in_the_average() {
        // S1-G-9's second half: `:3553` feeds the sliced arm the RAW
        // `drawData.tileLight`, so the caller must not pre-ghost `own` — the
        // per-slice `GetFinalLight` is the only ×0.4 in the chain. Ghosting
        // the caller's value too would square the factor (0.4 -> 0.16).
        let raw_own = [0.5, 0.5, 0.5];
        let slice = [0.5, 0.5, 0.5];
        let good = sliced_light(slice, raw_own, true);
        let double_ghosted = sliced_light(slice, [0.2, 0.2, 0.2], true);
        assert!((good[0] - 0.2).abs() < 1e-6, "{good:?}");
        assert!((double_ghosted[0] - 0.14).abs() < 1e-6, "{double_ghosted:?}");
        assert!((good[0] - double_ghosted[0]).abs() > 0.05);
        // a16-t09-1: the helper is only half the chain — pin the CALLER's
        // contract too. `cell_light` must hand the sliced arm the
        // pre-`GetFinalLight` bytes: for an actuated cell the second tuple
        // slot is the un-ghosted `drawData.tileLight` (`:3553`) while the
        // first is already ×0.4 (`:4434`).
        // c20971-c20975: `cell_light` now takes the brightness-applied
        // `Lighting.GetColor` bytes; the pre-ghost `own` is the exact C#
        // `tileLight` byte Colour ([120,240,255] @ br 1.2 -> breathe 1.15f ->
        // [138,255,255], FNA f32 product rounds 120*1.15f to 138.0 then
        // truncates + clamps).
        let (final_bytes, raw_bytes, _) =
            cell_light(481, 0, 0, false, [120, 240, 255, 255], 225, 0.375, false, true, 0.0, 1.2, [1.0, 0.5, 1.0]);
        assert_eq!(raw_bytes, [138, 255, 255, 255], "own = the pre-ghost override (c21015/c21016: clamped, byte-space breathe)");
        assert_eq!(final_bytes, [55, 102, 102, 255], "final = actColor(own)");
        let own = [
            raw_bytes[0] as f32 / 255.0,
            raw_bytes[1] as f32 / 255.0,
            raw_bytes[2] as f32 / 255.0,
        ];
        let once = sliced_light(own, own, true);
        let twice = sliced_light(
            [
                final_bytes[0] as f32 / 255.0,
                final_bytes[1] as f32 / 255.0,
                final_bytes[2] as f32 / 255.0,
            ],
            own,
            true,
        );
        assert!((once[0] - own[0] * 0.4).abs() < 1e-6, "one ghost: {once:?}");
        assert!(twice[0] < once[0], "feeding `final` squares the ghost: {twice:?}");
    }

    #[test]
    fn sliced_block_glow_coating_draws_full_white_slices() {
        // `TileDrawing.cs:3555-3558` / `:3638-3641`: a Glow-coated
        // (`fullbrightBlock`) block replaces every slice with
        // `_glowPaintColorSlices` (`:160-...`, all `Vector3.One`), so each
        // slice averages 1.0 with the own light — the centre slice is at
        // least 0.5 whatever the darkness. c21006: drive the REAL
        // substitution helper `push_sliced` calls on a dark raw slice.
        for own in [[0.0, 0.0, 0.0], [0.2, 0.3, 0.4]] {
            let slice = sliced_block_slice(true, [0.0; 3], 1.2);
            assert_eq!(
                slice,
                [1.0; 3],
                "fullbright replaces the raw slice with _glowPaintColorSlices"
            );
            let centre = sliced_light(slice, own, false);
            for k in 0..3 {
                let want = (1.0 + own[k]) * 0.5;
                assert!(
                    (centre[k] - want).abs() < 1e-6,
                    "(1 + own) * 0.5: got {centre:?}, want {want}"
                );
            }
        }
        assert_eq!(sliced_light([1.0; 3], [1.0; 3], false), [1.0; 3]);
        // Without the glow replacement the raw sample only takes the
        // brightness scale — a black cell stays black.
        assert_eq!(sliced_block_slice(false, [0.0; 3], 1.2), [0.0; 3]);
        let scaled = sliced_block_slice(false, [0.5, 0.5, 0.5], 1.2);
        assert!((scaled[0] - 0.6).abs() < 1e-6, "raw × GlobalBrightness: {scaled:?}");
        assert_eq!(sliced_light(scaled, [0.0; 3], false), [0.3; 3]);
    }

    /// J5-11 + c21007 + A07-0258: the wall quad's four vertex colours
    /// (`GetCornerColors` TL/TR/BL/BR order) checked against HAND-COMPUTED C#
    /// values — corner light × `GlobalBrightness` 1.2, truncated to a byte
    /// `(int)(v * 255)` (`Lighting.cs:230-248`/`:309-327`), clamped to 1,
    /// alpha 1 — NOT recomputed with the same `style.shade` the code under
    /// test calls. Also pins the two extra `WallDrawing` paths: walls 341-345
    /// lerp 50% toward white in byte space (`Color.Lerp`,
    /// `WallDrawing.cs:143-146`) and a Glow wall (`fullbrightWall`,
    /// `_glowPaintColors`, `:147-150`) is white whatever the cell light is.
    #[test]
    fn wall_vertex_colours_follow_the_corner_order() {
        let style = LightStyle::for_mode(tr_core::lighting::LightMode::Color);
        // Known corner light (TL, TR, BL, BR) as `Lighting.GetCornerColors`
        // returns it.
        let corners = [
            [0.1, 0.2, 0.3],
            [0.4, 0.5, 0.6],
            [0.7, 0.8, 0.9],
            [1.0, 0.0, 0.5],
        ];
        let v = wall_quad_colors(corners, &style, 3, 4, 0.0, 1, false, [0, 0, 0]);
        // A07-0258: `(int)(corner * 1.2 * 255)` bytes.
        let expect_bytes = [
            [30u32, 61, 91],
            [122, 153, 183],
            [214, 244, 255], // 0.9 × 1.2 = 1.08 → clamped
            [255, 0, 153],
        ];
        for i in 0..4 {
            assert_eq!(v[i][3], 1.0, "alpha corner {i}");
            for k in 0..3 {
                let want = expect_bytes[i][k] as f32 / 255.0;
                assert!(
                    (v[i][k] - want).abs() < 1e-6,
                    "corner {i} channel {k}: {:?} vs {want}",
                    v[i]
                );
            }
        }
        assert_ne!(v[0], v[1], "TL and TR must stay distinct");
        assert_ne!(v[2], v[3], "BL and BR must stay distinct");
        // Walls 341..=345 (`WallDrawing.cs:143-146`): `Color.Lerp(c, White,
        // 0.5)` truncates on the byte channels → `(byte)(b + (255-b)*0.5)`.
        for wall in [341u16, 342, 343, 344, 345] {
            let w = wall_quad_colors(corners, &style, 3, 4, 0.0, wall, false, [0, 0, 0]);
            for i in 0..4 {
                for k in 0..3 {
                    let b = expect_bytes[i][k];
                    let want = ((b + 255) / 2) as f32 / 255.0;
                    assert!(
                        (w[i][k] - want).abs() < 1e-6,
                        "wall {wall} corner {i} channel {k}: {:?} vs {want}",
                        w[i]
                    );
                }
            }
        }
        // A wall outside the lerp set keeps the plain corner colours.
        assert_eq!(wall_quad_colors(corners, &style, 3, 4, 0.0, 340, false, [0, 0, 0]), v);
        // A Glow-painted wall (`fullbrightWall`): white regardless of the
        // cell's corners, and still white after the 341..=345 lerp.
        let glow = wall_quad_colors(corners, &style, 3, 4, 0.0, 1, true, [0, 0, 0]);
        assert_eq!(glow, [[1.0, 1.0, 1.0, 1.0]; 4], "fullbright wall = _glowPaintColors");
        let glow_lerp = wall_quad_colors(corners, &style, 3, 4, 0.0, 342, true, [0, 0, 0]);
        assert_eq!(glow_lerp, [[1.0, 1.0, 1.0, 1.0]; 4]);
        // The disco walls 44 / 346 (`WallDrawing.cs:131-138` / `:163-166`)
        // replace the vertices with the disco colour.
        for wall in [44u16, 346] {
            let d = wall_quad_colors(corners, &style, 3, 4, 0.0, wall, false, [255, 128, 0]);
            assert_eq!(d, [[1.0, 128.0 / 255.0, 0.0, 1.0]; 4], "wall {wall} disco");
        }
    }

    /// 40x40 world, no tiles — the `sunflower_sway` probe needs `World::tile`
    /// inside the 2x5 `InAPlaceWithWind` window to answer "no liquid, no
    /// blocking wall" (the `object_world` fixture shape without the floor).
    fn empty_world() -> World {
        let mut w = World::new("t".into(), 40, 40);
        w.compute_column_surface();
        w.compute_chunks();
        w
    }

    /// A wind above the 0.08..0.18 gate (so the cycle lives) under an infinite
    /// surface (so the surface band never zeroes it).
    fn windy() -> Wind {
        let mut wind = Wind::new(7);
        wind.speed_current = 0.5;
        wind.world_surface = f64::INFINITY;
        wind
    }

    // The per-cell transform of `DrawMultiTileGrassInWind`
    // (`TileDrawing.cs:9107-9223`): `num3 = 1 - (j - topLeftY + 1) / sizeY`
    // (`:9155`) per row (0.8/0.6/0.4/0.2 for the flower's four rows), the
    // vertical offset `|windCycle| * 2 * num3` (`:9189`), the rotation
    // `windCycle * 0.07 * num3` about the flower's bottom-center anchor
    // `(topLeftX*16 + 16, topLeftY*16 + 80)` (`:9110`) — the special pass's
    // `sizeX = 2, sizeY = 5` (`:8943-8946`).
    #[test]
    fn test_DW_4_1_sunflower_sway_transform_per_row() {
        let wind = windy();
        let world = empty_world();
        // A style-0 flower with its top-left at (10, 20): the four rows' cells
        // carry frameY 0/18/36/54 and the two columns frameX 0/18.
        let mut per_row: Vec<SunflowerSway> = Vec::new();
        for row in 0..4_i32 {
            for col in 0..2_i32 {
                let (tx, ty) = (10 + col, 20 + row);
                let fx = (18 * col) as i16;
                let fy = (18 * row) as i16;
                let sw = sunflower_sway(&wind, &world, tx, ty, fx, fy, 0.0);
                // The pivot reconstructs the same anchor from every cell:
                // (topLeftX*16 + 16 - tx*16, topLeftY*16 + 80 - ty*16).
                assert_eq!(
                    sw.pivot,
                    [(16 - 16 * col) as f32, (80 - 16 * row) as f32],
                    "pivot of cell ({tx}, {ty})"
                );
                per_row.push(sw);
            }
        }
        // The rows scale exactly 0.8 : 0.6 : 0.4 : 0.2 — dy ratios 4:3:2:1.
        let (d0, d1, d2, d3) = (
            per_row[0].dy,
            per_row[2].dy,
            per_row[4].dy,
            per_row[6].dy,
        );
        assert!(d3 > 0.0, "the bottom row still sways (num3 = 0.2)");
        assert!((d0 / d3 - 4.0).abs() < 1e-4, "{d0} / {d3}");
        assert!((d1 / d3 - 3.0).abs() < 1e-4, "{d1} / {d3}");
        assert!((d2 / d3 - 2.0).abs() < 1e-4, "{d2} / {d3}");
        // |rot| / dy = 0.07 / 2 for every cell, whatever the cycle's sign.
        for sw in &per_row {
            assert!(
                (sw.rot.abs() / sw.dy - 0.035).abs() < 1e-4,
                "rot {} dy {}",
                sw.rot,
                sw.dy
            );
        }
        // A style-1 flower (frameX offset 36) reconstructs the same top-left.
        let sw1 = sunflower_sway(&wind, &world, 11, 20, 54, 0, 0.0);
        assert_eq!(sw1.pivot, [0.0, 80.0]);
        let sw1_bottom = sunflower_sway(&wind, &world, 10, 23, 36, 54, 0.0);
        assert_eq!(sw1_bottom.pivot, [16.0, 32.0]);
    }

    // The counter moves the flower: feeding the cadence
    // `1/420 + num*5/420` (`TileDrawing.cs:379`) changes both the vertical
    // offset and the rotation of the same cell.
    #[test]
    fn test_DW_4_1_sunflower_sway_tracks_the_counter() {
        let wind = windy();
        let world = empty_world();
        let before = sunflower_sway(&wind, &world, 10, 20, 0, 0, 0.0);
        // One in-game second of the fixed-step advance at |wind| = 0.5.
        let mut counter = 0.0_f64;
        for _ in 0..60 {
            tr_core::wind::advance_sunflower_counter(&mut counter, 0.5);
        }
        let after = sunflower_sway(&wind, &world, 10, 20, 0, 0, counter);
        assert_ne!(before.dy, after.dy, "the vertical offset tracks the counter");
        assert_ne!(before.rot, after.rot, "the rotation tracks the counter");
    }

    // `GetWindCycle`'s gates freeze the flower (`TileDrawing.cs:7827-7853`):
    // below the surface band, with sway disabled, or outside
    // `InAPlaceWithWind(topLeft, 2, 5)` (`:9115`, `:9160-9163`) every cell draws
    // statically.
    #[test]
    fn sunflower_sway_gates_freeze_the_flower() {
        let world = empty_world();
        // Below the surface band (y >= worldSurface): cycle 0.
        let mut wind = windy();
        wind.world_surface = 25.0;
        let sw = sunflower_sway(&wind, &world, 10, 30, 0, 0, 0.0);
        assert_eq!(sw.dy, 0.0);
        assert_eq!(sw.rot, 0.0);
        // Sway disabled (`SettingsEnabled_TilesSwayInWind`): cycle 0.
        let mut wind = windy();
        wind.sway_enabled = false;
        let sw = sunflower_sway(&wind, &world, 10, 20, 0, 0, 0.0);
        assert_eq!(sw.dy, 0.0);
        assert_eq!(sw.rot, 0.0);
        // A wind-blocking wall inside the 2x5 probe window (`WallID.Sets.
        // AllowsWind` fails for wall 1): `num3 = 0` — dy and rot are 0 even
        // though the cycle is not.
        let mut wind = windy();
        wind.world_surface = f64::INFINITY;
        let mut walled = empty_world();
        let i = walled.index(10, 22);
        walled.tiles[i].wall = 1;
        let sw = sunflower_sway(&wind, &walled, 11, 20, 18, 0, 0.0);
        assert_eq!(sw.dy, 0.0);
        assert_eq!(sw.rot, 0.0);
        assert_eq!(sw.pivot, [0.0, 80.0]);
    }

    fn sheet_atlas(names: &[&str], w: u32, h: u32) -> Atlas {
        let images = names
            .iter()
            .map(|&name| tr_render::AtlasImage {
                name: name.to_string(),
                width: w,
                height: h,
                // Fully opaque (alpha 255): an `Atlas::rect_is_opaque` scan would
                // report true, so `opaque == false` proves the scan was skipped.
                rgba: vec![255; (w * h * 4) as usize],
                layout: tr_render::SheetLayout::Tile,
            })
            .collect();
        Atlas::build(images, 1024)
    }

    // Bug 19/19b: the cactus draw. `DrawSingleTile` case 80 shifts the source
    // rectangle down by the ground sand's biome row (`TileDrawing.cs:1150-1166`),
    // and only the plain flat arm draws that rect (`:1741`). A port that drops
    // the shift shows the wrong cactus sprite in the evil/hallow/crimson desert.
    #[test]
    fn test_BUG19b_the_cactus_flat_draw_carries_the_biome_row_shift() {
        let atlas = sheet_atlas(&["Tiles_80"], 270, 252);
        let mut lookups = assets::Lookups::build(
            &atlas,
            [(80_u16, "Tiles_80".to_string())].into_iter(),
            std::iter::empty(),
            None,
            None,
            None,
            None,
            None,
        );
        let tf = lookups
            .frame_tex(&atlas, 80, 0, 0)
            .expect("the cactus frame resolves");
        let mut yy = |ground: u16| {
            let mut w = World::new("t".into(), 40, 40);
            for (x, y, kind) in [(20_i32, 19_i32, 80_u16), (20, 20, ground)] {
                let i = w.index(x, y);
                w.tiles[i].kind = kind;
                w.tiles[i].flags = tr_core::tile::FLAG_ACTIVE;
            }
            let mut dd = tr_core::drawdata::TileDrawData::default();
            let tile = *w.tile(20, 19).unwrap();
            dd.apply_world_corrections(&w, 80, 20, 19, 0, 0, 0, &Default::default());
            let uv = flat_src_uv(&dd, &tile, tf, Some(&atlas), &lookups);
            (dd.src_y_shift, uv[1])
        };
        let (plain_shift, plain_y) = yy(53); // normal sand
        let (evil_shift, evil_y) = yy(112); // ebonstone sand
        assert_eq!(plain_shift, 0, "normal sand keeps the cell row");
        assert_eq!(evil_shift, 54, "evil sand moves the sprite 54 px down");
        assert!(evil_y > plain_y, "the evil draw samples a lower row");
        assert!(
            (evil_y - plain_y) * 252.0 > 50.0,
            "the shift reaches the UV: {} vs {}",
            evil_y,
            plain_y
        );
        // `src_y_shift == 0` must reproduce the plain frame exactly.
        assert_eq!(plain_y, tf.uv[1], "no shift, no UV change");
    }

    // A tile whose frames were never written (`frameX/frameY = -1`, the state
    // the old seed bug left behind) resolves no frame at all — the plain-sheet
    // fallback that used to draw sheet-corner garbage is gated out, while the
    // same kind with real frames still resolves.
    #[test]
    fn test_DW_4_3_unframed_tile_draws_nothing() {
        let atlas = sheet_atlas(&["Tiles_27", "Tiles_82"], 126, 148);
        let mut lookups = assets::Lookups::build(
            &atlas,
            [(27_u16, "Tiles_27".to_string()), (82, "Tiles_82".to_string())]
                .into_iter(),
            std::iter::empty(),
            None,
            None,
            None,
            None,
            None,
        );
        let dd = tr_core::drawdata::TileDrawData::default();
        // The fallback WOULD have produced a sprite (the plain sheet cell
        // exists) — the guard is what keeps the unframed tile blank.
        assert!(lookups.plain_tex(27).is_some());
        assert!(lookups.plain_tex(82).is_some());
        for (kind, fx, fy) in [(27_u16, -1_i16, -1_i16), (82, -1, -1), (82, 0, -1)] {
            let frame = resolve_tile_frame(
                &mut lookups,
                Some(&atlas),
                false,
                0,
                kind,
                fx,
                fy,
                &dd,
            );
            assert!(frame.is_none(), "kind {kind} frame ({fx},{fy}) draws nothing");
        }
        // Real frames still resolve: the herbs sit on the 18 px grid, the
        // sunflower's bottom row draws the 16x18 slice.
        let herb = resolve_tile_frame(&mut lookups, Some(&atlas), false, 0, 82, 18, 0, &dd);
        assert!(herb.is_some(), "herb frame (18,0) resolves");
        let bottom = resolve_tile_frame(
            &mut lookups,
            Some(&atlas),
            false,
            0,
            27,
            0,
            54,
            &tr_core::drawdata::TileDrawData {
                height: 18,
                ..Default::default()
            },
        );
        assert!(bottom.is_some(), "sunflower bottom row resolves");
    }

    /// W4-g80 DOC-SWEEP: the 83 herb-maturity sheet swap reaches the pixels.
    /// `DrawSingleTile` case 83 (`TileDrawing.cs:1167-1169`) re-picks the draw
    /// texture through `GetTileDrawTexture` (`:1454-1478`, case 83 at
    /// `:1470-1475`): a harvestable
    /// herb samples `Tiles_84` at the SAME frame, an unharvestable one keeps
    /// `Tiles_83`. The renderer consumes `dd.sheet_kind_override` at the
    /// `resolve_tile_frame` call.
    #[test]
    fn w4_g80_the_harvestable_herb_draws_the_mature_sheet() {
        let atlas = sheet_atlas(&["Tiles_83", "Tiles_84"], 126, 148);
        let mut lookups = assets::Lookups::build(
            &atlas,
            [
                (83_u16, "Tiles_83".to_string()),
                (84, "Tiles_84".to_string()),
            ]
            .into_iter(),
            std::iter::empty(),
            None,
            None,
            None,
            None,
            None,
        );
        let mut w = World::new("t".into(), 40, 40);
        w.day_time = true; // daybloom (style 0) harvests by day
        let dry = tr_core::growth::WeatherCtx::default();
        let mut dd = tr_core::drawdata::draw_data(83, 10, 20, 0, 0, 0, false);
        dd.apply_world_corrections(&w, 83, 10, 20, 0, 0, 0, &dry);
        assert_eq!(dd.sheet_kind_override, Some(84));
        let mature = resolve_tile_frame(
            &mut lookups,
            Some(&atlas),
            false,
            0,
            dd.sheet_kind_override.unwrap_or(83),
            0,
            0,
            &dd,
        )
        .expect("the mature herb frame resolves");
        // The herb's draw-data arm is 16x20 (`TileDrawing.cs:5063-5072`), so
        // the resolved source rect is the 16x20 block on the swapped sheet -
        // not `frame_tex`'s 16x16 grid cell.
        let (hw, hh) = (dd.width as u32, dd.height as u32);
        let own = lookups
            .rect_uv(&atlas, 83, 0, 0, hw, hh)
            .expect("Tiles_83 (0,0)");
        let sheet84 = lookups
            .rect_uv(&atlas, 84, 0, 0, hw, hh)
            .expect("Tiles_84 (0,0)");
        assert_eq!(mature.uv, sheet84.uv, "the swap samples Tiles_84");
        assert_ne!(mature.uv, own.uv, "not the herb's own sheet");
        // Night: no swap — the same call shape keeps Tiles_83.
        w.day_time = false;
        let mut dd = tr_core::drawdata::draw_data(83, 10, 20, 0, 0, 0, false);
        dd.apply_world_corrections(&w, 83, 10, 20, 0, 0, 0, &dry);
        assert_eq!(dd.sheet_kind_override, None);
        let green = resolve_tile_frame(
            &mut lookups,
            Some(&atlas),
            false,
            0,
            dd.sheet_kind_override.unwrap_or(83),
            0,
            0,
            &dd,
        )
        .expect("the green herb frame resolves");
        assert_eq!(green.uv, own.uv, "the unharvestable herb keeps its sheet");
        // The dispatch witness: the production resolve call consumes the
        // override (a dropped unwrap_or would silently keep Tiles_83).
        let src = include_str!("tiles.rs");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        assert!(
            body.contains("dd.sheet_kind_override.unwrap_or(tile.kind)"),
            "the resolve call must consume the case-83 sheet override"
        );
        assert!(
            body.contains("&herb_wx,"),
            "apply_world_corrections must receive the live weather"
        );
    }

    // fix/vines-destroy-walls: the wall pass draws BEHIND vine cells. C#
    // `WallDrawing.DrawWalls` skips a cell only when `FullTile` holds
    // (`WallDrawing.cs:91`, `:244-445`) — a full SOLID unsloped block; a vine
    // is not solid, so its wall always draws. The port's gate is
    // `tile_hides_wall` (the `FullTile` frame-table cull): a non-solid vine
    // frame never qualifies → the wall draws; a full dirt block's centre
    // frame hides it. The pre-fix worldgen pass erased the wall itself; this
    // pins the draw side so a vine cell never suppresses its background wall.
    #[test]
    fn walls_draw_under_vine_cells() {
        // The dirt wall is visible (not 0, not the echo wall 318).
        assert!(wall_visible(2, false, false), "WallID.DirtUnsafe draws");
        let mut w = empty_world();
        for x in 1..=3 {
            let t = w.tile_mut(x, 0).unwrap();
            t.kind = 0;
            t.flags |= tr_core::tile::FLAG_ACTIVE;
            // `WallDrawing.cs:304-309`: a frameY 0 block covers its wall only
            // in the full-block columns 180..=198; (0, 0) is a corner frame.
            t.frame_x = 180;
            t.frame_y = 0;
        }
        // Control: a full dirt block hides the wall (FullTile).
        assert!(
            tile_hides_wall(&w, 2, 0, w.extras_at(w.index(2, 0)), false, false),
            "a full dirt block hides its wall"
        );
        // A non-solid vine cell keeps its background wall.
        w.tile_mut(2, 0).unwrap().kind = 62;
        assert!(
            !tile_hides_wall(&w, 2, 0, w.extras_at(w.index(2, 0)), false, false),
            "a jungle-vine cell keeps its background wall"
        );
        // A neighbour with `blockType() != 0` disables FullTile
        // (`WallDrawing.cs:246`): a half-brick beside the block means the
        // wall face is visible.
        w.tile_mut(2, 0).unwrap().kind = 0;
        w.tile_mut(1, 0).unwrap().flags |= tr_core::tile::FLAG_HALF_BRICK;
        assert!(!tile_hides_wall(&w, 2, 0, w.extras_at(w.index(2, 0)), false, false));
    }

    // S1-G-13 consumers: the `solidLayer` split (`TileDrawing.Draw`'s per-cell
    // test, `TileDrawing.cs:522`, via `IsTileDrawLayerSolid` `:4509-4516`).
    // The fused default keeps every cell; the two halves partition the active
    // cells by solidity; the direct-screen blocks draw no cells.
    #[test]
    fn tile_filter_partitions_the_active_cells_by_solidity() {
        // Dirt (0) is solid; a torch (4) is not. The forced-solid override
        // table (`TileID.Sets.DrawTileInSolidLayer`, `TileID.cs:219-231`)
        // pins 11/78/470/475/579 solid regardless of `_tileSolid`.
        assert!(tile_draw_layer_solid(0), "dirt is solid");
        assert!(!tile_draw_layer_solid(4), "a torch is non-solid");
        // The fused default keeps every cell, active or not.
        assert!(TileFilter::All.keeps(0, true));
        assert!(TileFilter::All.keeps(4, false));
        // The solid half keeps only active solid cells.
        assert!(TileFilter::Solid.keeps(0, true));
        assert!(!TileFilter::Solid.keeps(4, true));
        assert!(!TileFilter::Solid.keeps(0, false), "inactive cells draw in neither half");
        // The non-solid half keeps only active non-solid cells.
        assert!(TileFilter::NonSolid.keeps(4, true));
        assert!(!TileFilter::NonSolid.keeps(0, true));
        assert!(!TileFilter::NonSolid.keeps(4, false));
        // The two halves are complementary on active cells.
        for kind in [0_u16, 4, 11, 78, 470, 475, 579, 82, 192] {
            assert_ne!(
                TileFilter::Solid.keeps(kind, true),
                TileFilter::NonSolid.keeps(kind, true),
                "kind {kind} lands in exactly one half"
            );
        }
        // The direct-screen blocks draw no tile cells.
        assert!(!TileFilter::Screen.keeps(0, true));
        assert!(!TileFilter::ScreenExtras.keeps(4, true));
    }

    // S1-G-13 consumers: the forced-solid override wins over `_tileSolid`
    // (`IsTileDrawLayerSolid` checks `DrawTileInSolidLayer[type].HasValue`
    // first, `TileDrawing.cs:4511-4514`).
    #[test]
    fn tile_filter_honours_the_forced_solid_override() {
        // The generated table sets these to 1 (forced solid).
        for kind in [11_u16, 78, 470, 475, 579] {
            assert_eq!(
                td::SET_DRAW_TILE_IN_SOLID_LAYER.get(kind as usize).copied(),
                Some(1),
                "kind {kind} is forced solid in the generated table"
            );
            assert!(tile_draw_layer_solid(kind), "kind {kind} draws in the solid half");
            assert!(TileFilter::Solid.keeps(kind, true));
            assert!(!TileFilter::NonSolid.keeps(kind, true));
        }
    }

    // GATE RNG fix witnesses (S1-G-13 consumers): the shared leaf-roll
    // stream reproduces the fused single-stream consumption order.

    /// The kind-192 leaf cells are SOLID — they land in the Solid half — but
    /// 192 is NOT the only cell-loop `_rand` roll and the NonSolid half is
    /// NOT roll-free: `DrawTiles_EmitParticles` (`TileDrawing.cs:6814-7013`,
    /// called kind-freely at `:974-977`) also rolls for 718 (`:6819`),
    /// 244 (`:6879`), 565 (`:6902`), 215 (`:6912`), 592 (`:6928`),
    /// 406 (`:6944`), 452 (`:6966`), 384 (`:6985`, the same leaf roll),
    /// 666/712 (`:6989`) and 711 (`:6996-7005`). The solid kinds
    /// (192/384/666/712/711/718) ride the Solid half; the non-solid ones
    /// (244/565/215/592/406/452) ride the NonSolid half. This witness pins
    /// the layer placement only.
    #[test]
    fn the_leaf_cell_rolls_live_in_the_solid_half() {
        assert!(td::TILE_SOLID.has(192), "living-leaf blocks are solid");
        assert!(tile_draw_layer_solid(192));
        assert!(TileFilter::Solid.keeps(192, true));
        assert!(!TileFilter::NonSolid.keeps(192, true));
        // c21009/c21010: the other solid cell-loop rolls of the same battery.
        for kind in [384u16, 666, 712, 711, 718] {
            assert!(TileFilter::Solid.keeps(kind, true), "kind {kind} is solid");
            assert!(!TileFilter::NonSolid.keeps(kind, true), "kind {kind} is solid");
        }
        // The NonSolid half is NOT roll-free: these roll `_rand` too.
        for kind in [244u16, 565, 215, 592, 406, 452] {
            assert!(TileFilter::NonSolid.keeps(kind, true), "kind {kind} is non-solid");
        }
    }

    /// a07-0008: `TileDrawing._rand` (`TileDrawing.cs:104,191`) is ONE
    /// persistent `UnifiedRandom`. Every `_rand` consumer in `draw_tiles`
    /// (vision dust gates, special-arm `Next(4)` rolls, the emit battery,
    /// foliage and vines) steps the `tile_draw_rand` argument — the stream
    /// continues across calls, and the split per-frame `FastRandom leaf_rng`
    /// / `leaf_rng_shared` / `scratch.leaf_rng` mechanism is gone.
    #[test]
    fn a07_0008_one_persistent_unified_random_steps_every_tile_rand_gate() {
        let src = include_str!("tiles.rs");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        assert!(!body.contains("leaf_rng"), "no split FastRandom stream in draw_tiles");
        assert!(!body.contains("0x9E37_79B9_7F4A_7C15"), "no per-call sparkle seed");
        // `FastRandom::next` returns [0, max) == UnifiedRandom::next_max.
        assert!(body.contains("tile_draw_rand.next_max(tr_render::animated_tiles::DANGER_DUST_GATE)"));
        assert!(body.contains("tile_draw_rand.next_max(tr_render::animated_tiles::SPELUNKER_DUST_GATE)"));
        assert!(body.contains("tile_draw_rand.next_max(tr_render::animated_tiles::BIOME_DUST_GATE)"));
        assert!(body.contains("let hit_s = tile_draw_rand.next_max(4) == 0;"));
        assert!(body.contains("let hit = tile_draw_rand.next_max(4) == 0;"));
        // The emit battery and the foliage/vines take the same stream.
        assert!(body.contains("draw_tree_foliage(") && body.contains("tile_draw_rand,"));
        assert!(body.contains("crate::tile_draw_particles::draw_tiles_emit_particles("));
        // The App's persistent `UnifiedRandom` continues across calls: the
        // solid half's roll advances the stream the extras foliage reads.
        let mut stream = tr_core::UnifiedRandom::new(12345);
        let mut reference = tr_core::UnifiedRandom::new(12345);
        let first = stream.next_max(20);
        let second = stream.next_max(20);
        assert_eq!(first, reference.next_max(20));
        assert_eq!(second, reference.next_max(20));
        // The gated consumers no longer seed/clear a scratch stream, and the
        // capture chunk no longer pins a per-chunk FastRandom.
        let lt = include_str!("../app/layer_targets.rs");
        assert!(!lt.contains("leaf_rng_shared"));
        assert!(!lt.contains("scratch.leaf_rng"));
        assert!(!lt.contains("FastRandom::new"));
        let cr = include_str!("../app/capture_render.rs");
        assert!(!cr.contains("leaf_rng_shared"));
        assert!(!cr.contains("scratch.leaf_rng"));
        // The `EmitRand` impl for the FastRandom stand-in is removed.
        let tdp = include_str!("../tile_draw_particles.rs");
        assert!(
            !tdp.contains("impl EmitRand for tr_core::tile_light::FastRandom"),
            "the FastRandom EmitRand adapter is gone"
        );
        // The vine gate takes the UnifiedRandom stream.
        let vines = include_str!("vines.rs");
        assert!(vines.contains("rand: &mut tr_core::UnifiedRandom,"));
        assert!(vines.contains("rand.next_max(tr_render::animated_tiles::BIOME_DUST_GATE) == 0"));
    }

    // ---- W4-g80: the actuated draw lane — disco finalColor + ghost ----

    /// W4-g80 witness — the 160/692 final colour (`TileDrawing.cs:1086-1100`):
    /// the disco bytes with alpha 255 (the 3-byte `Color` ctor), actuated →
    /// `Tile.actColor` double 0.4 truncation (255 → 102, alpha stays 255 —
    /// the `Color` overload preserves A, unlike the wire plate's
    /// `Color * float` which scales alpha too).
    #[test]
    fn w4_g80_the_disco_final_colour_ghosts_through_act_color() {
        // Active: the raw disco cycle, alpha 255.
        let c = disco_final_color([255, 128, 0], false);
        assert_eq!(c, [1.0, 128.0 / 255.0, 0.0, 1.0]);
        // Actuated: 0.4*255=102, 0.4*128=51.2→51, 0.4*0=0 — alpha 255 kept.
        let g = disco_final_color([255, 128, 0], true);
        assert_eq!(g, [102.0 / 255.0, 51.0 / 255.0, 0.0, 1.0]);
        // The vanilla boot state (DiscoR 255, G/B 0, `Main.Initialize`).
        let boot = disco_final_color([255, 0, 0], true);
        assert_eq!(boot, [102.0 / 255.0, 0.0, 0.0, 1.0]);
    }

    /// W4-g80 witness - the override replaces the WHOLE final colour: the
    /// caller's `tileLight` ghost (`tiles.rs`'s `l = raw * 0.4`) must not
    /// ride on top (that would square the factor to 0.16 on the disco
    /// bytes). `push_lit_color`'s override branch returns the resolved bytes
    /// and skips the light shade / `light_scale` / `src_alpha` entirely
    /// (c21008: behavioural check of the pure resolver, not a source scan).
    #[test]
    fn w4_g80_push_lit_draws_the_override_before_the_light_shade() {
        let style = LightStyle::for_mode(tr_core::lighting::LightMode::Color);
        let dd = tr_core::drawdata::TileDrawData {
            light_scale: 0.5,
            src_alpha: 0.5,
            ..Default::default()
        };
        let light = [0.1, 0.2, 0.3];
        // The override is returned untouched whatever the light/scale are.
        let ov = [0.2, 0.4, 0.6, 1.0];
        assert_eq!(
            push_lit_color(light, &style, 3, 4, 0.0, &dd, Some(ov)),
            ov,
            "the override replaces the whole colour (no shade, no light_scale, no src_alpha)"
        );
        // Without an override the light is shaded (×GlobalBrightness 1.2),
        // scaled by `light_scale` and alpha rides `src_alpha` × scale.
        let plain = push_lit_color(light, &style, 3, 4, 0.0, &dd, None);
        for (k, want) in [(0usize, 0.1 * 1.2 * 0.5), (1, 0.2 * 1.2 * 0.5), (2, 0.3 * 1.2 * 0.5), (3, 0.5 * 0.5)] {
            assert!((plain[k] - want).abs() < 1e-6, "channel {k}: {:?} vs {want}", plain);
        }
        assert_ne!(plain, ov, "the shaded light differs from the override");
        // The override wins even over a bright, unscaled light.
        let bright = [1.0, 1.0, 1.0];
        let dd1 = tr_core::drawdata::TileDrawData { light_scale: 1.0, src_alpha: 1.0, ..Default::default() };
        assert_eq!(push_lit_color(bright, &style, 3, 4, 0.0, &dd1, Some(ov)), ov);
        assert_eq!(push_lit_color(bright, &style, 3, 4, 0.0, &dd1, None), [1.0, 1.0, 1.0, 1.0]);
    }

    /// W4-g80 witness — the sliced-block gate carries
    /// `TileID.Sets.DontDrawTileSliced` (`TileDrawing.cs:1529`, the set at
    /// `TileID.cs:151` includes 160): the RainbowBrick never takes the
    /// per-slice `tileLight` path, so its disco `finalColor` always reaches
    /// the flat draw. 692 is NOT in the set, but the sliced arm draws
    /// per-slice light colours (`:3603-3629`) and never reads `finalColor`
    /// — the C# behaves identically, the override simply does not apply
    /// there.
    #[test]
    fn w4_g80_rainbow_brick_is_dont_draw_tile_sliced() {
        assert!(td::SET_DONT_DRAW_TILE_SLICED.has(160), "TileID.cs:151");
        assert!(!td::SET_DONT_DRAW_TILE_SLICED.has(692));
        // The walk gate reads the set (source-order pin).
        let src = include_str!("tiles.rs");
        assert!(src.contains("!td::SET_DONT_DRAW_TILE_SLICED.has(tile.kind)"));
    }

    /// W4-g80 / J1-1 witness — the dark-cell merge rides the SHARED
    /// `tile_draw_gate` (`TileDrawing.cs:979-1000`), not the old hand-rolled
    /// light test. A dark cell keeps its own quad for every 37-row
    /// `Main.tileGlowMask` kind (692 included, Mask 341), for the flame set,
    /// for the `IgnoreDrawLightConditions` set and for a cell on the echo
    /// (318) / a fullbright wall; a dark 160 (no mask/flame row) still merges
    /// (the C# `!flag` return `:1023-1026`).
    #[test]
    fn w4_g80_the_glow_mask_kind_escapes_the_dark_merge() {
        let src = include_str!("tiles.rs");
        assert!(src.contains("tr_render::animated_tiles::tile_draw_gate("));
        assert!(src.contains("tile_glow_mask_o1(tile.kind)"));
        let dark = [0u8, 0, 0, 255];
        // Every record row escapes the dark merge (`flag` = glow-mask != -1).
        for &(kind, _) in tr_core::glowmask::TILE_GLOW_RECORDS {
            let g = tr_render::animated_tiles::tile_draw_gate(
                kind, 0, 0, dark, false, tr_core::glowmask::tile_glow_mask(kind),
                false, false, false, true,
            );
            assert!(g.draw && !g.draw_black, "kind {kind} keeps its quad");
        }
        // 160 / a plain dirt block have no mask row and merge.
        for kind in [160u16, 0, 1] {
            let g = tr_render::animated_tiles::tile_draw_gate(
                kind, 0, 0, dark, false, -1, false, false, false, true,
            );
            assert!(!g.draw && g.draw_black, "kind {kind} merges to black");
        }
    }

    // ---- J1-3 / J1-4: the light override + vision-changers wiring ---------

    /// J1-3 witness — `DrawTiles_GetLightOverride` (`TileDrawing.cs:6747-6812`,
    /// called at `:978`) feeds the SHARED per-cell `l` every `DrawBasicTile` arm
    /// tints from (plain / slope / half / platform): the Illuminant coating
    /// (`fullbrightBlock`) and 541/631/19-row-48 draw White, the herb and
    /// cracked-brick pulses rewrite the bytes, and the actuation ghost rides
    /// on top.
    #[test]
    fn j1_3_the_light_override_reaches_the_plain_slope_and_half_arms() {
        // `fullbrightBlock()` (Illuminant coating) → White.
        let (bytes, _, l) = cell_light(1, 0, 0, true, [10, 20, 30, 255], 225, 0.0, false, false, 0.0, 1.2, [1.0, 0.5, 1.0]);
        assert_eq!(bytes, [255, 255, 255, 255]);
        for v in l {
            assert!((v * 1.2 - 1.0).abs() < 1e-6, "raw-space tint restores White: {l:?}");
        }
        // `541 | 631` and the martian-conduit platform row 48.
        for kind in [541u16, 631] {
            let (bytes, _, l) = cell_light(kind, 0, 0, false, [10, 20, 30, 255], 225, 0.0, false, false, 0.0, 1.2, [1.0, 0.5, 1.0]);
            assert_eq!(bytes, [255, 255, 255, 255], "kind {kind} draws White");
            for v in l {
                assert!((v * 1.2 - 1.0).abs() < 1e-6, "kind {kind} raw-space tint: {l:?}");
            }
        }
        let (bytes, _, l) = cell_light(19, 0, 48 * 18, false, [10, 20, 30, 255], 225, 0.0, false, false, 0.0, 1.2, [1.0, 0.5, 1.0]);
        assert_eq!(bytes, [255, 255, 255, 255], "19 row 48 draws White");
        for v in l {
            assert!((v * 1.2 - 1.0).abs() < 1e-6);
        }
        let (bytes, _, l) = cell_light(19, 0, 47 * 18, false, [10, 20, 30, 255], 225, 0.0, false, false, 0.0, 1.2, [1.0, 0.5, 1.0]);
        assert_eq!(bytes, [10, 20, 30, 255], "row 47 passes the brightness byte through");
        assert!(
            (l[0] * 1.2 * 255.0 - 10.0).abs() < 0.01
                && (l[1] * 1.2 * 255.0 - 20.0).abs() < 0.01
                && (l[2] * 1.2 * 255.0 - 30.0).abs() < 0.01,
            "raw-space tint restores the C# bytes under style.shade ×1.2: {l:?}"
        );
        // The cracked-brick breathe (`TileDrawing.cs:6800-6809`): the byte
        // rewrite on the brightness-applied bytes (clamped, c21015/c21016;
        // c20971: [120,240,255] x 1.15f -> [138,255,255]: the f32 product
        // 120*1.15f rounds to 138.0 before the `(int)` truncation), then the
        // `GetFinalLight` actuation ghost (`:4394-4427`, `actColor` `:4420`;
        // the Vector3 overload is `:4429-4440`).
        let (bytes, _, l) = cell_light(481, 0, 0, false, [120, 240, 255, 255], 225, 0.375, false, false, 0.0, 1.2, [1.0, 0.5, 1.0]);
        assert_eq!(bytes, [138, 255, 255, 255]);
        assert!(
            (l[0] * 1.2 * 255.0 - 138.0).abs() < 0.01
                && (l[1] * 1.2 * 255.0 - 255.0).abs() < 0.01
                && (l[2] * 1.2 * 255.0 - 255.0).abs() < 0.01,
            "no raw-space /br round-trip (c20972): {l:?}"
        );
        let (_, raw_ghost, ghost) = cell_light(481, 0, 0, false, [120, 240, 255, 255], 225, 0.375, false, true, 0.0, 1.2, [1.0, 0.5, 1.0]);
        assert_eq!(raw_ghost, [138, 255, 255, 255], "pre-ghost C# tileLight bytes");
        assert!((ghost[0] * 1.2 * 255.0 - 55.0).abs() < 0.01);
        // The three sprite arms consume the shared `l`.
        let raw = include_str!("tiles.rs");
        let src = raw.replace("\r\n", "\n");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        assert!(body.contains("let (override_bytes, raw_light_bytes, l) = cell_light("));
        assert!(body.contains("push_slope(r, pos, tf.uv, l,"));
        assert!(body.contains("push_half("));
        assert!(body.contains("flat_uv,\n                        l,"), "the plain arm tints with `l`");
    }

    /// J1-4 witness — the Danger Sense / Biome Sight floors
    /// (`TileDrawing.cs:897-963`) hit the right type sets and reach the pass.
    #[test]
    fn j1_4_danger_and_biome_sight_are_wired() {
        // Explosives 135 / boulders are dangerous; plain dirt is not.
        assert!(tr_render::animated_tiles::is_tile_dangerous(
            135, 0, 0, false, false, false, false, false
        ));
        assert!(!tr_render::animated_tiles::is_tile_dangerous(
            1, 0, 0, false, false, false, false, false
        ));
        // Corrupt 23 / crimson 199 / hallow 109, with the sight colours.
        assert_eq!(
            tr_render::animated_tiles::is_tile_biome_sightable(23, false),
            Some([200, 100, 240])
        );
        assert_eq!(
            tr_render::animated_tiles::is_tile_biome_sightable(199, false),
            Some([255, 100, 100])
        );
        assert_eq!(
            tr_render::animated_tiles::is_tile_biome_sightable(109, false),
            Some([255, 160, 240])
        );
        assert_eq!(
            tr_render::animated_tiles::is_tile_biome_sightable(1, false),
            None
        );
        // The combined floors are per-channel maxima (danger 255/50/50 then
        // the hallow sight colour).
        let v = tr_render::animated_tiles::vision_changer_light(
            [0, 0, 0, 255],
            true,
            false,
            Some([255, 160, 240]),
            true,
            true,
            false,
            false,
            false,
        );
        assert_eq!(v.light, [255, 160, 240, 255]);
        // The pass reads both buff flags and both predicates, and runs the
        // dust rolls in C# order before the emit battery.
        let raw = include_str!("tiles.rs");
        let src = raw.replace("\r\n", "\n");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        for needle in [
            "p.danger_sense",
            "p.biome_sight",
            "is_tile_dangerous(",
            "is_tile_biome_sightable(",
            "vision_changer_light(",
        ] {
            assert!(body.contains(needle), "missing {needle}");
        }
        let danger = body.find("DANGER_DUST_GATE").unwrap();
        let spelunker = body.find("SPELUNKER_DUST_GATE").unwrap();
        let biome = body.find("BIOME_DUST_GATE").unwrap();
        assert!(danger < spelunker && spelunker < biome, "the :911 → :930 → :955 order");
    }

    /// J1-4 (review P1) **source-guard** witness — the Spelunker arm covers
    /// the FULL `Main.IsTileSpelunkable` set (the 49-id `tileSpelunker` table
    /// plus the 185/186 frame windows), not the W4-g85 orb-family slice: every
    /// admitted cell must consume `_rand.Next(60)` (`TileDrawing.cs:920-937`),
    /// so the old 12/639-only gate desynchronised `leaf_rng` for the other
    /// 47 ids (ores, chests, …) and left them unhighlighted.
    ///
    /// `draw_tiles` needs a live `SpriteRenderer`, so the pass cannot be
    /// driven in a unit test; this pins the predicate census + the source
    /// wiring (the absent `orb_draw::spelunker_family` call and the canonical
    /// predicate preceding the `SPELUNKER_DUST_GATE` roll). The byte maths of
    /// the roll/dust is covered by `animated_tiles`' own tests.
    #[test]
    fn j1_4_the_spelunker_arm_uses_the_full_tile_spelunker_set() {
        use crate::render::orb_draw::spelunker_family;
        use tr_render::animated_tiles::is_tile_spelunkable;

        let ids: Vec<u16> = (0..=752u16)
            .filter(|&k| is_tile_spelunkable(k, 0, 0))
            .collect();
        assert_eq!(ids.len(), 49, "the tileSpelunker table (got {ids:?})");
        // 47 of the 49 are NOT the orb family — the old gate skipped both
        // their highlight and their RNG draw.
        let widened: Vec<u16> = ids
            .iter()
            .copied()
            .filter(|&k| !spelunker_family(k))
            .collect();
        assert_eq!(widened.len(), 47, "only 12/639 are the orb family");
        // The 185/186 frame-window arms are admitted too.
        assert!(is_tile_spelunkable(185, 576, 18));
        assert!(is_tile_spelunkable(186, 864, 0));
        // The pass gates both the lift and the roll on the canonical
        // predicate (source witness — absent before this fix).
        let raw = include_str!("tiles.rs");
        let src = raw.replace("\r\n", "\n");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        assert!(body.contains("tr_render::animated_tiles::is_tile_spelunkable("));
        assert!(!body.contains("orb_draw::spelunker_family(tile.kind)"));
        let predicate = body.find("is_tile_spelunkable(").unwrap();
        let roll = body.find("SPELUNKER_DUST_GATE").unwrap();
        assert!(predicate < roll, "the lift predicate precedes the roll");
    }

    // ---- W4-d59: the DrawBasicTile slope family wiring --------------------

    /// 40x40 world; `place` activates a tile of `kind` at (x, y).
    fn join_world(tiles: &[(i32, i32, u16)]) -> World {
        let mut w = World::new("joins".into(), 40, 40);
        for &(x, y, kind) in tiles {
            let t = w.tile_mut(x, y).unwrap();
            t.kind = kind;
            t.flags |= tr_core::tile::FLAG_ACTIVE;
        }
        w
    }

    fn half_at(w: &mut World, x: i32, y: i32, kind: u16) {
        let t = w.tile_mut(x, y).unwrap();
        t.kind = kind;
        t.flags |= tr_core::tile::FLAG_ACTIVE | tr_core::tile::FLAG_HALF_BRICK;
    }

    // `TileDrawing.cs:1606`'s gate chain: only a FULL solid, really-solid,
    // non-platform, non-ignoring, slope-drawing block with a half-brick
    // neighbour joins.
    #[test]
    fn half_brick_join_gates_match_the_csharp_chain() {
        // Stone (1) with a half-brick stone on the left joins.
        let mut w = join_world(&[(20, 20, 1)]);
        half_at(&mut w, 19, 20, 1);
        let t = *w.tile(20, 20).unwrap();
        let j = half_brick_join(&w, &t, 20, 20).expect("stone joins");
        assert!(j.left && !j.right && !j.smooth && !j.same_above);
        // The neighbour's halfBrick() bit is read WITHOUT an active test
        // (`:1606` reads `Main.tile[x-1, y].halfBrick()` directly).
        w.tile_mut(19, 20).unwrap().flags &= !tr_core::tile::FLAG_ACTIVE;
        assert!(half_brick_join(&w, &t, 20, 20).is_some());
        // No half-brick neighbours: no join.
        let w2 = join_world(&[(20, 20, 1), (19, 20, 1), (21, 20, 1)]);
        assert!(half_brick_join(&w2, w2.tile(20, 20).unwrap(), 20, 20).is_none());
        // Platforms (19) never join (`!TileID.Sets.Platforms`).
        let mut w3 = join_world(&[(20, 20, 19)]);
        half_at(&mut w3, 19, 20, 1);
        assert!(half_brick_join(&w3, w3.tile(20, 20).unwrap(), 20, 20).is_none());
        // NotReallySolid (10, the wooden beam) never joins.
        let mut w4 = join_world(&[(20, 20, 10)]);
        half_at(&mut w4, 19, 20, 1);
        assert!(half_brick_join(&w4, w4.tile(20, 20).unwrap(), 20, 20).is_none());
        // DontDrawTileSlopes + IgnoresNearbyHalfbricks (137, the detector).
        let mut w5 = join_world(&[(20, 20, 137)]);
        half_at(&mut w5, 19, 20, 1);
        assert!(half_brick_join(&w5, w5.tile(20, 20).unwrap(), 20, 20).is_none());
        // The block itself a half brick: no join (`!drawData.tileCache.halfBrick()`).
        let mut w6 = join_world(&[]);
        half_at(&mut w6, 20, 20, 1);
        half_at(&mut w6, 19, 20, 1);
        assert!(half_brick_join(&w6, w6.tile(20, 20).unwrap(), 20, 20).is_none());
    }

    // The smooth-border set shrinks the corner strip 4 → 2 (`:1621-1624`/`:1636-1639`),
    // and the both-sides column pick reads the tile ABOVE (`:1612-1614`).
    #[test]
    fn half_brick_join_smooth_and_same_above_flags() {
        // Grey brick (38) is in AllBlocksWithSmoothBorders…; stone is not.
        let mut w = join_world(&[(20, 20, 38)]);
        half_at(&mut w, 19, 20, 1);
        assert!(half_brick_join(&w, w.tile(20, 20).unwrap(), 20, 20).unwrap().smooth);
        let mut w2 = join_world(&[(20, 20, 1)]);
        half_at(&mut w2, 19, 20, 1);
        half_at(&mut w2, 21, 20, 1);
        let j = half_brick_join(&w2, w2.tile(20, 20).unwrap(), 20, 20).unwrap();
        assert!(j.left && j.right && !j.same_above);
        // An active same-kind full block above swaps 126 → 90.
        let t = w2.tile_mut(20, 19).unwrap();
        t.kind = 1;
        t.flags |= tr_core::tile::FLAG_ACTIVE;
        assert!(half_brick_join(&w2, w2.tile(20, 20).unwrap(), 20, 20).unwrap().same_above);
        // A bottom slope above (3/4) keeps 126 (`!bottomSlope()`).
        w2.tile_mut(20, 19).unwrap().set_slope(3);
        assert!(!half_brick_join(&w2, w2.tile(20, 20).unwrap(), 20, 20).unwrap().same_above);
        // A different kind above keeps 126.
        let t = w2.tile_mut(20, 19).unwrap();
        t.set_slope(0);
        t.kind = 0;
        assert!(!half_brick_join(&w2, w2.tile(20, 20).unwrap(), 20, 20).unwrap().same_above);
    }

    // The join rects (`TileDrawing.cs:1606-1648`) with frame (36, 18):
    // the bottom strip rides the cell frame + 8; the both-sides top strip
    // reads join column 126/90 at row addFrY ONLY.
    #[test]
    fn half_brick_join_rects_both_sides() {
        let mut t = tr_core::tile::Tile::default();
        t.frame_x = 36;
        t.frame_y = 18;
        let dd = tr_core::drawdata::TileDrawData::default();
        let both = HalfBrickJoin { left: true, right: true, smooth: false, same_above: false };
        assert_eq!(
            half_brick_join_rects(&t, &dd, &both),
            vec![(0.0, 8.0, 36, 26, 16, 8), (0.0, 0.0, 126, 0, 16, 8)]
        );
        let above = HalfBrickJoin { same_above: true, ..both };
        assert_eq!(half_brick_join_rects(&t, &dd, &above)[1], (0.0, 0.0, 90, 0, 16, 8));
        // addFrX/addFrY ride both rects (`:1610-1611`).
        let dd2 = tr_core::drawdata::TileDrawData { add_fr_x: 2, add_fr_y: 4, ..dd };
        assert_eq!(
            half_brick_join_rects(&t, &dd2, &both),
            vec![(0.0, 8.0, 38, 30, 16, 8), (0.0, 0.0, 128, 4, 16, 8)]
        );
    }

    // The one-sided arms: n = 4 (2 for smooth-border kinds); the LEFT arm's
    // corner strips carry addFr, the RIGHT arm's read FIXED sheet columns
    // (`:1625-1631` vs `:1640-1645`).
    #[test]
    fn half_brick_join_rects_one_sided_arms() {
        let mut t = tr_core::tile::Tile::default();
        t.frame_x = 36;
        t.frame_y = 18;
        let dd = tr_core::drawdata::TileDrawData::default();
        let left = HalfBrickJoin { left: true, right: false, smooth: false, same_above: false };
        assert_eq!(
            half_brick_join_rects(&t, &dd, &left),
            vec![
                (0.0, 8.0, 36, 26, 16, 8),
                (4.0, 0.0, 40, 18, 12, 16),
                (0.0, 0.0, 144, 0, 4, 8),
            ]
        );
        let right = HalfBrickJoin { left: false, right: true, smooth: false, same_above: false };
        assert_eq!(
            half_brick_join_rects(&t, &dd, &right),
            vec![
                (0.0, 8.0, 36, 26, 16, 8),
                (0.0, 0.0, 36, 18, 12, 16),
                (12.0, 0.0, 156, 0, 4, 8),
            ]
        );
        // Smooth kinds: n = 2, the extra 2x2 corner pixel (148 left / 156
        // right), and the right arm's strips ignore addFr entirely.
        let dd2 = tr_core::drawdata::TileDrawData { add_fr_x: 2, add_fr_y: 4, ..dd };
        let smooth_left = HalfBrickJoin { smooth: true, ..left };
        assert_eq!(
            half_brick_join_rects(&t, &dd2, &smooth_left),
            vec![
                (0.0, 8.0, 38, 30, 16, 8),
                (2.0, 0.0, 40, 22, 14, 16),
                (0.0, 0.0, 146, 4, 2, 8),
                (0.0, 0.0, 150, 4, 2, 2),
            ]
        );
        let smooth_right = HalfBrickJoin { smooth: true, ..right };
        assert_eq!(
            half_brick_join_rects(&t, &dd2, &smooth_right),
            vec![
                (0.0, 8.0, 38, 30, 16, 8),
                (0.0, 0.0, 38, 22, 14, 16),
                (14.0, 0.0, 158, 0, 2, 8),
                (14.0, 0.0, 156, 0, 2, 2),
            ]
        );
    }

    // Draw-order witness: the slope family sits in the C# `if`-chain order —
    // the platform arm (with its side-fill) BEFORE the generic slope columns,
    // the HasSlopeFrames arm between them, and the half-brick join arm BEFORE
    // the cell's own half-brick arm (`TileDrawing.cs:1527-1648`).
    #[test]
    fn slope_family_dispatch_matches_the_csharp_chain() {
        let src = include_str!("tiles.rs");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        let gate = body.find("SET_DONT_DRAW_TILE_SLOPES.has(tile.kind)").expect("flag2 gate");
        let platform = body.find("td::SET_PLATFORMS.has(tile.kind)").expect("the platform arm");
        let side_fill = body.find("draw_platform_side_fill(").expect("the side-fill hook");
        let slope_frames = body.find("SET_HAS_SLOPE_FRAMES.has(tile.kind)").expect("HasSlopeFrames");
        let columns = body.find("push_slope(r, pos").expect("the generic slope columns");
        let join = body.find("half_brick_join(world, tile, tx, ty)").expect("the join arm");
        let half = body.find("else if tile.half_brick()").expect("the half-brick arm");
        assert!(gate < platform, "flag2 gates the whole slope family (:1530)");
        assert!(platform < side_fill && side_fill < slope_frames, "the platform arm draws its fill first (:1537-1564)");
        assert!(slope_frames < columns, "HasSlopeFrames precedes the columns (:1566)");
        assert!(columns < join && join < half, "the join arm precedes the half-brick arm (:1606)");
        // The platform arm draws the FULL normal rect flat (never columns).
        let arm = &body[platform..slope_frames];
        assert!(arm.contains("flat_src_uv"), "the platform rect is normalTileRect (:1543; cf. :1739-1742)");
        assert!(!arm.contains("push_slope"), "the C# returns early (:1564)");
    }

    /// A07-0250 / `Main.cs:59099-59105`: DrawWaters' per-frame
    /// `LiquidRenderer.Instance.PrepareDraw(drawArea)` lava-bubble drain rides
    /// `draw_foreground_water` (called every fused frame), not `draw_tiles`
    /// (skipped on G6 cached frames); the split `Solid` path keeps its single
    /// drain in draw_tiles (no double-drain).
    #[test]
    fn a07_0250_lava_bubble_drain_rides_the_per_frame_fore_water_pass() {
        let src = include_str!("tiles.rs").replace("\r\n", "\n");
        let fg = &src[src.find("pub(crate) fn draw_foreground_water(").unwrap()..];
        let fg = &fg[..fg.find("pub(crate) fn light_area_rect(").unwrap()];
        assert!(
            fg.contains("let emit_bubbles = !crate::debug_options::hide_water() && !draw_to_screen;"),
            "fore-water gates the drain on hideWater / drawToScreen (Main.cs:59076, :59100)"
        );
        assert!(
            fg.contains("tr_core::liquid_draw::build_with_bubbles(")
                && fg.contains("crate::world_dust::lava_bubbles_gated("),
            "fore-water runs build_with_bubbles + the bubble drain every frame"
        );
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        assert!(
            body.contains(
                "let emit_bubbles = !crate::debug_options::hide_water()\n        && !draw_to_screen\n        && matches!(tile_filter, TileFilter::Solid);"
            ),
            "draw_tiles drains only for the split Solid pass (fused All is fore-water's)"
        );
        assert!(
            !body.contains("TileFilter::All | TileFilter::Solid);"),
            "the fused All walk must not drain a second time"
        );
        let draw = include_str!("../app/frame/draw.rs").replace("\r\n", "\n");
        let call = draw
            .find("crate::render::tiles::draw_foreground_water(")
            .expect("fore-water call");
        let call = &draw[call..call + draw[call..].find(");").unwrap()];
        assert!(
            call.contains("&mut self.liquid_rand,")
                && call.contains("self.rngs.global(),")
                && call.contains("&draw_spawn_ctx,"),
            "the fused per-frame call threads the drain inputs"
        );
    }

    /// A07-0252 / `TileDrawing.cs:8655`, `:9215`: `DrawNature` crops the
    /// source rect to `tileHeight - halfBrickHeight`; the 184 directional
    /// grass and the deferred MultiTileGrass replay must crop half bricks.
    #[test]
    fn a07_0252_half_brick_crops_the_184_and_multi_grass_sources() {
        let src = include_str!("tiles.rs").replace("\r\n", "\n");
        let mg = &src[src.find("fn draw_multi_grass_cell(").unwrap()..];
        let mg = &mg[..mg.find("fn draw_windy_grass_cell(").unwrap()];
        assert!(
            mg.contains("let hb = if c.tile.half_brick() { 8.0 } else { 0.0 };")
                && mg.contains("let src_h = dh - hb;")
                && mg.contains("sub_uv_frac(c.tf.uv, 0.0, 0.0, dw, src_h, dw, dh)")
                && mg.contains("[dw, src_h],")
                && mg.contains("(c.dd.height as f32 - hb) as u32,"),
            "deferred DrawMultiTileGrass crops body + 74-row glow to tileHeight - 8 on half bricks"
        );
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        let g184 = &body[body.find("if tile.kind == 184 {").expect("184 arm")..];
        let g184 = &g184[..g184.find("let special_chain: Option<[u8; 4]> =").unwrap()];
        assert!(
            g184.contains("let src_h = dh - half;")
                && g184.contains("sub_uv_frac(tf.uv, 0.0, 0.0, dw, src_h, dw, dh)")
                && g184.contains("[dw, src_h],")
                && g184.contains("let gh = gh_full - half;")
                && g184.contains("sub_uv_frac(guv, 0.0, 0.0, gw, gh, gw, gh_full)"),
            "DrawAnyDirectionalGrass (184) crops body + glowmask like DrawGrass (c20929)"
        );
    }

    /// A07-0253 / `TileDrawing.cs:1604`, `:1648`, `:1653`: DrawBasicTile's
    /// slope, half-brick-join and sliced arms `return` before
    /// `DrawSingleTile_Flames` (`:1743`); draw_tiles marks those arms and skips
    /// the inline flame/glow hook for them.
    #[test]
    fn a07_0253_slope_join_sliced_arms_skip_draw_tile_flames() {
        let src = include_str!("tiles.rs").replace("\r\n", "\n");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        let decl = body
            .find("let mut skip_flames = false;")
            .expect("skip_flames declaration");
        let slope = body
            .find("} else if tile.slope() != 0 && !td::SET_DONT_DRAW_TILE_SLOPES.has(tile.kind) {")
            .expect("slope arm");
        let join = body
            .find("} else if let Some(join) = half_brick_join(world, tile, tx, ty) {")
            .expect("join arm");
        let half = body.find("} else if tile.half_brick() {").expect("half-brick arm");
        let cage = body
            .find("} else if td::SET_CRITTER_CAGE_LID_STYLE")
            .expect("cage arm");
        let sliced = body.find("} else if style.sliced_blocks").expect("sliced arm");
        let tail = body[sliced..].find("} else if tile.kind == 711 {").expect("711 arm") + sliced;
        let slope_arm = &body[slope..join];
        let join_arm = &body[join..half];
        let half_arm = &body[half..cage];
        let sliced_arm = &body[sliced..tail];
        assert!(decl < slope, "flag declared before the chain");
        assert_eq!(
            body.matches("skip_flames = true;").count(),
            3,
            "only the three returning arms mark skip_flames (:1604, :1648, :1653)"
        );
        assert!(slope_arm.contains("skip_flames = true;"), "slope family returns (:1604)");
        assert!(join_arm.contains("skip_flames = true;"), "half-brick join returns (:1648)");
        assert!(sliced_arm.contains("skip_flames = true;"), "sliced arm returns (:1653)");
        assert!(
            !half_arm.contains("skip_flames"),
            "a half-brick cell falls through to DrawSingleTile_Flames (:1655-1666)"
        );
        let flames_gate = body
            .find("if !crate::render::multi_tile_vines::is_multi_tile_vine(tile.kind) {")
            .expect("flame gate");
        let flames = body.find("draw_tile_flames(r, lookups").expect("flame hook");
        assert!(flames_gate < flames, "the flames hook sits inside the vine gate");
        assert!(
            body[flames_gate..flames].contains("if !skip_flames {"),
            "the hook is skipped when the arm returned early in C#"
        );
        assert!(body[..flames_gate].contains("let mut skip_flames = false;"));
    }

    /// A07-0254 / `Main.cs:22153-22158`: `Main.shimmerShine` is a static field
    /// updated by the sliced Vector3 path; every early return from `draw_tiles`
    /// after the local copy is read must write it back to `DrawScratch`.
    #[test]
    fn a07_0254_every_early_return_persists_scratch_shimmer_shine() {
        let src = include_str!("tiles.rs").replace("\r\n", "\n");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        let local = body
            .find("let mut shimmer_shine = scratch.shimmer_shine;")
            .expect("local copy");
        let tail = &body[local..];
        let returns = tail.matches("return stats;").count();
        let writes = tail.matches("scratch.shimmer_shine = shimmer_shine;").count();
        assert_eq!(
            returns, 2,
            "split-filter + ScreenExtras early returns after the local copy"
        );
        assert_eq!(
            writes,
            returns + 1,
            "each early return plus the fused tail writes the current shimmer_shine back"
        );
        let mut from = 0;
        let mut checked = 0;
        while let Some(i) = tail[from..].find("return stats;") {
            let at = from + i;
            let head = &tail[..at];
            let write = "scratch.shimmer_shine = shimmer_shine;";
            let last_write = head.rfind(write).expect("write-back");
            assert!(
                !head[last_write + write.len()..].contains('{'),
                "no block opens between the write-back and `return stats;`"
            );
            checked += 1;
            from = at + 1;
        }
        assert_eq!(checked, 2);
    }

    /// C0094 — `TileDrawing.cs:522`: `!tile.active()` rejects air at the top of
    /// the cell loop, before `light.get` / vision / cell_light / tier / gate, in
    /// BOTH `solidLayer` passes of the fused `All` walk (C0095 shares the same
    /// root cause through `TileFilter::All => true`).
    #[test]
    fn a5_c0094_air_cells_skipped_in_both_all_passes() {
        // Air is rejected in both halves whatever kind the cleared cell carries.
        for kind in [0u16, 4, 11, 192] {
            assert!(
                cell_skipped_by_layer(TileFilter::All, kind, false, false),
                "air (kind {kind}) skips the non-solid pass"
            );
            assert!(
                cell_skipped_by_layer(TileFilter::All, kind, false, true),
                "air (kind {kind}) skips the solid pass"
            );
        }
        // Active cells still land in exactly one pass.
        assert!(!cell_skipped_by_layer(TileFilter::All, 0, true, true));
        assert!(cell_skipped_by_layer(TileFilter::All, 0, true, false));
        assert!(!cell_skipped_by_layer(TileFilter::All, 4, true, false));
        assert!(cell_skipped_by_layer(TileFilter::All, 4, true, true));
        // The guard is wired before the per-cell pipeline in `draw_tiles`.
        let src = include_str!("tiles.rs").replace("\r\n", "\n");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        let guard = body
            .find("if cell_skipped_by_layer_solid(tile_filter, layer_solid, active, pass_solid) {")
            .expect("the early per-cell layer guard");
        let raw_l = body.find("let raw_l = light.get(tx, ty);").expect("light read");
        let vision = body.find("vision_changer_light(").expect("vision chain");
        let gate = body
            .find("tr_render::animated_tiles::tile_draw_gate(")
            .expect("draw gate");
        assert!(
            guard < raw_l && guard < vision && guard < gate,
            "air is rejected before light.get / vision / gate"
        );
    }

    /// C0095 — the split `Solid`/`NonSolid` halves and `TileFilter::All::keeps`
    /// (which returns `true` for air): the early layer guard still rejects air
    /// and the wrong layer before any per-cell work, while the `Wall` target
    /// keeps its wall-only no-op path.
    #[test]
    fn a5_c0095_split_halves_skip_inactive_and_wrong_layer() {
        assert!(TileFilter::All.keeps(4, false), "All::keeps admits air");
        for active in [false, true] {
            for kind in [0u16, 4, 11] {
                let solid = tile_draw_layer_solid(kind);
                assert_eq!(
                    cell_skipped_by_layer(TileFilter::Solid, kind, active, false),
                    !(active && solid),
                    "Solid half, kind {kind}, active {active}"
                );
                assert_eq!(
                    cell_skipped_by_layer(TileFilter::NonSolid, kind, active, false),
                    !(active && !solid),
                    "NonSolid half, kind {kind}, active {active}"
                );
            }
        }
        assert!(!cell_skipped_by_layer(TileFilter::Wall, 0, false, false));
        assert!(!cell_skipped_by_layer(TileFilter::Wall, 0, true, false));
    }

    /// C0096 — the tile and wall passes read `World.extras` once per cell (the
    /// masks match `World`'s accessors / `Tile.cs` bit fields) instead of one
    /// HashMap probe per gate.
    #[test]
    fn a5_c0096_extras_read_once_per_cell() {
        let mut w = World::new("t".into(), 8, 8);
        let idx = w.index(3, 2);
        w.set_invisible_block(3, 2, true);
        w.set_invisible_wall(3, 2, true);
        w.set_fullbright_wall(3, 2, true);
        w.set_wall_paint(3, 2, 17);
        let extras = w.extras_at(idx);
        assert_eq!(extras & EXTRAS_WALL_PAINT_MASK, w.wall_paint(3, 2));
        assert_eq!(extras & EXTRAS_WALL_PAINT_MASK, 17);
        assert_eq!(extras & EXTRAS_INVISIBLE_BLOCK != 0, w.invisible_block(3, 2));
        assert_eq!(extras & EXTRAS_INVISIBLE_WALL != 0, w.invisible_wall(3, 2));
        assert_eq!(extras & EXTRAS_FULLBRIGHT_WALL != 0, w.fullbright_wall(3, 2));

        // `tile_hides_wall` consumes the passed invisible-block bit.
        let mut w2 = World::new("t".into(), 40, 40);
        for x in 1..=3 {
            let t = w2.tile_mut(x, 0).unwrap();
            t.kind = 0;
            t.flags |= tr_core::tile::FLAG_ACTIVE;
            t.frame_x = 180;
            t.frame_y = 0;
        }
        let i2 = w2.index(2, 0);
        w2.tiles[i2].wall = 2;
        w2.set_invisible_block(2, 0, true);
        let ex = w2.extras_at(w2.index(2, 0));
        assert!(
            !tile_hides_wall(&w2, 2, 0, ex, false, false),
            "an Echo-hidden tile never hides the wall"
        );
        assert!(
            tile_hides_wall(&w2, 2, 0, ex, true, false),
            "a shown Echo tile still hides the wall (FullTile)"
        );

        let src = include_str!("tiles.rs").replace("\r\n", "\n");
        let prod = &src[..src.find("\n#[cfg(test)]\nmod tests {").unwrap()];
        let tile_pass = &prod[prod.find("pub(crate) fn draw_tiles(").unwrap()..];
        let tile_pass = &tile_pass[..tile_pass.find("pub(crate) fn draw_wall_layer(").unwrap()];
        assert!(tile_pass.contains("let extras = world.extras_at(row_base + tx as usize);"));
        assert!(!tile_pass.contains("world.fullbright_wall(tx, ty)"));
        assert!(!tile_pass.contains("world.invisible_block(tx, ty)"));
        let wall = &prod[prod.find("pub(crate) fn draw_wall_layer_with_sight(").unwrap()..];
        assert!(wall.contains("let extras = world.extras_at(ty as usize * width + tx as usize);"));
        assert!(!wall.contains("world.invisible_wall("));
        assert!(!wall.contains("world.fullbright_wall("));
        assert!(!wall.contains("world.wall_paint("));
        assert!(!wall.contains("world.invisible_block("));
        let hides = &prod[prod.find("fn tile_hides_wall(").unwrap()..];
        assert!(hides.contains("if extras & EXTRAS_INVISIBLE_BLOCK != 0 && !show_invisible {"));
        assert!(!hides.contains("world.invisible_block("));
    }

    /// C0100 — `resolve_tile_frame`'s non-16x16 / `addFr` branch goes through
    /// `Lookups::rect_uv`, which is now UV-only (`TileDrawing.cs:1016` builds
    /// the source `Rectangle` arithmetically; no per-pixel alpha scan, even on
    /// a fully opaque atlas).
    #[test]
    fn a5_c0100_resolve_tile_frame_rect_uv_is_uv_only() {
        let atlas = sheet_atlas(&["Tiles_80"], 270, 252);
        let mut lookups = assets::Lookups::build(
            &atlas,
            [(80_u16, "Tiles_80".to_string())].into_iter(),
            std::iter::empty(),
            None,
            None,
            None,
            None,
            None,
        );
        let dd = tr_core::drawdata::TileDrawData {
            width: 20,
            height: 20,
            ..Default::default()
        };
        let frame = resolve_tile_frame(&mut lookups, Some(&atlas), false, 0, 80, 0, 0, &dd)
            .expect("non-16x16 frame resolves");
        assert!(
            !frame.opaque,
            "the UV-only path must not scan the opaque test atlas"
        );
        let rect = atlas.sheet("Tiles_80").expect("Tiles_80 sheet");
        assert_eq!(frame.uv, assets::uv_rect(rect, lookups.atlas_size, 0, 0, 20, 20));
    }

    /// C0101 — `Lookups::rect_uv` is UV-only: no `rect_is_opaque` /
    /// `frame_is_opaque` pixel walk (the scan was removed by C0020 in
    /// `assets.rs`); `FrameTex.opaque` is not read by the tile draw.
    #[test]
    fn a5_c0101_rect_uv_skips_opaque_scan() {
        let atlas = sheet_atlas(&["Tiles_80"], 270, 252);
        let lookups = assets::Lookups::build(
            &atlas,
            [(80_u16, "Tiles_80".to_string())].into_iter(),
            std::iter::empty(),
            None,
            None,
            None,
            None,
            None,
        );
        let frame = lookups.rect_uv(&atlas, 80, 0, 0, 20, 20).expect("rect_uv");
        assert!(
            !frame.opaque,
            "the fully-opaque test atlas would report true if alpha were scanned"
        );
        let assets_src = include_str!("../assets.rs").replace("\r\n", "\n");
        let start = assets_src
            .find("    pub fn rect_uv(")
            .expect("Lookups::rect_uv");
        let rest = &assets_src[start..];
        let end = rest.find("\n    }\n").expect("rect_uv body end");
        let body = &rest[..end];
        assert!(
            !body.contains(".rect_is_opaque(") && !body.contains(".frame_is_opaque("),
            "rect_uv must stay UV-only (no per-call w*h alpha scan)"
        );
        assert!(body.contains("opaque: false"));
    }
}
#[cfg(test)]
mod w4_g75_retire_contract_tests {
    /// W4-g75 retire-contract (`a3093a66f`, folded) - the solid-layer
    /// `DrawTile_LiquidBehindTile` call feeds the manager handle
    /// (`TileDrawing.cs:3890` (`CheckForWaterfall`; the method head is
    /// `DrawTile_LiquidBehindTile` at `:3856`)'s
    /// `Main.instance.waterfallManager.CheckForWaterfall(tileX, tileY)`):
    /// `draw_tiles` already carries `waterfall` (the `DoDraw_Waterfalls`
    /// seam), so the spout clause needs no new plumbing. The `inActive()`
    /// half of the same line rides the g80 lane's gate (af6cd44f).
    #[test]
    fn the_liquid_behind_call_feeds_the_waterfall_manager() {
        let src = include_str!("tiles.rs");
        let call = src
            .find("stats.quads += draw_tile_liquid_behind(")
            .expect("the solid-layer liquid-behind call");
        // Walk the call's own argument list to its matching `)` by paren
        // depth instead of a fixed byte window.
        let open = call + "stats.quads += draw_tile_liquid_behind".len();
        let mut depth = 0usize;
        let mut close = None;
        for (i, ch) in src[open..].char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(open + i);
                        break;
                    }
                }
                _ => {}
            }
        }
        let close = close.expect("the call's argument list closes");
        assert!(
            src[open..close].contains("waterfall,"),
            "the :3890 spout clause needs the manager handle at the call site"
        );
    }

    /// W4-g73 retire phase — the `CalculateWaterStyle` fountain head arm
    /// (`Main.cs:58997-59002`) reaches the tile pass: `draw_tiles` takes the
    /// scene scan (`SceneMetrics`) + live `Main.bgStyle` and resolves
    /// `water_style` through `calculate_water_style_with_fountain` (the head
    /// arm BEFORE the bgStyle switch), so a flowing fountain recolours the
    /// liquid/waterfall sheets exactly like `Main.waterStyle` (`Main.cs:59084`).
    #[test]
    fn the_tile_pass_water_style_carries_the_fountain_head_arm() {
        let src = include_str!("tiles.rs");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        assert!(
            body.contains("metrics: &tr_core::scene::SceneMetrics,"),
            "draw_tiles takes the scene scan"
        );
        assert!(
            body.contains("bg_style: i32,"),
            "draw_tiles takes the live Main.bgStyle"
        );
        let resolve = body
            .find("calculate_water_style_with_fountain(")
            .expect("the head-arm resolution");
        // Walk the call's own argument list to its matching `)` by paren
        // depth instead of a fixed byte window.
        let open = resolve + "calculate_water_style_with_fountain".len();
        let mut depth = 0usize;
        let mut close = None;
        for (i, ch) in body[open..].char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(open + i);
                        break;
                    }
                }
                _ => {}
            }
        }
        let close = close.expect("the resolver's argument list closes");
        let args = &body[open..close];
        assert!(
            args.contains("metrics.active_fountain_color,"),
            "the resolution feeds the fountain colour (the :58999 arm)"
        );
        // The frame's caller supplies the scene-metric values.
        let frame = include_str!("../app/frame/draw.rs");
        let call = frame
            .find("tile_stats = draw_tiles(")
            .expect("the frame's tile-pass call");
        // Walk the call's own argument list to its matching `)` by paren
        // depth (the arguments contain nested closures), so the check does
        // not depend on the call's byte offset or indentation.
        let open = call + "tile_stats = draw_tiles".len();
        let mut depth = 0usize;
        let mut close = None;
        for (i, ch) in frame[open..].char_indices() {
            match ch {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(open + i);
                        break;
                    }
                }
                _ => {}
            }
        }
        let close = close.expect("the call's argument list closes");
        let args = &frame[open..close];
        assert!(
            args.contains("&self.scene_metrics,"),
            "the frame feeds the scan"
        );
        assert!(
            args.contains("self.bg_style,"),
            "the frame feeds the live bgStyle"
        );
    }
}

#[cfg(test)]
mod audit3_fix_tests {
    use super::*;

    // a16-010 (c2253): the sliced-block 9/4-slice arms apply the Vector3
    // `GetFinalLight` (`TileDrawing.cs:4429-4440`) — `ShouldTileShine` gate +
    // `Main.shine(ref Vector3, type)` (`Main.cs:22081-22175`) — before
    // `style.shade`, and the flat arm draws `drawData.finalColor` computed
    // from the pre-`GetFinalLight` bytes (`:3690-3693`, `:4394-4427`).
    #[test]
    fn a16_010_sliced_block_applies_vector3_shine() {
        // `Main.shine(ref Vector3)` per-type factors.
        let half = [0.5f32, 0.5, 0.5];
        let got = shine_vec3(half, 25, 0, 0, 225, 0.0);
        assert!((got[0] - 0.475).abs() < 1e-6, "25 X *0.95: {got:?}");
        assert!((got[1] - 0.425).abs() < 1e-6, "25 Y *0.85: {got:?}");
        assert!((got[2] - 0.55).abs() < 1e-6, "25 Z *1.1: {got:?}");
        // 262..=268 adds 0.39 (the Vector3 overload, not the +100 bytes).
        let got = shine_vec3(half, 262, 0, 0, 225, 0.0);
        assert!((got[0] - 0.89).abs() < 1e-6, "262 +0.39: {got:?}");
        // The default arm multiplies by 1.6 when tileShine2 holds, and is
        // identity otherwise.
        let got = shine_vec3(half, 6, 0, 0, 225, 0.0);
        assert!((got[0] - 0.8).abs() < 1e-6, "shine2 default *1.6: {got:?}");
        assert_eq!(shine_vec3(half, 1, 0, 0, 225, 0.0), half);
        // 204: mouseTextColor drives the num4 pulse (`0.3 + mouse/300`).
        let got = shine_vec3(half, 204, 0, 0, 200, 0.0);
        let num = 0.3f32 + 200.0 / 300.0;
        assert!(
            (got[0] - 0.5f32 * 1.3 * num).abs() < 1e-5,
            "204 pulse: {got:?}"
        );
        // Shimmer blend uses the hard-coded (1.2, 1.0, 1.6) factors and
        // clamps to 1.0.
        let got = shine_vec3(half, 1, 0, 0, 225, 0.5);
        assert!((got[0] - 0.55).abs() < 1e-6, "shimmer X: {got:?}");
        assert!((got[1] - 0.5).abs() < 1e-6, "shimmer Y: {got:?}");
        assert!((got[2] - 0.65).abs() < 1e-6, "shimmer Z: {got:?}");
        let clamped = shine_vec3([0.9, 0.9, 0.9], 6, 0, 0, 225, 0.5);
        assert!(clamped.iter().all(|&c| c <= 1.0), "clamped: {clamped:?}");
        // The per-slice chain: ghost wins over shine (the C# `else if`), and
        // shine lands on the averaged slice before the shade.
        let avg = sliced_final_light(half, half, false, true, 25, 0, 0, 225, 0.0);
        assert!((avg[0] - 0.475).abs() < 1e-6, "{avg:?}");
        let ghost = sliced_final_light(half, half, true, true, 25, 0, 0, 225, 0.0);
        assert!((ghost[0] - 0.2).abs() < 1e-6, "actColor beats shine: {ghost:?}");
        // c20989-c20991: C# runs the sliced average + GetFinalLight in
        // brightness-applied space (GetColor9Slice/4Slice * GlobalBrightness,
        // own = drawData.tileLight byte) and never re-multiplies by
        // GlobalBrightness afterwards (TileDrawing.cs:3603-3606, :4429-4440).
        // Raw slice 0.4 @ br 1.2 -> 0.48; own byte 100 -> 100/255; avg
        // 0.4361 + 0.39 (kind 262 Vector3 shine) = 0.8261 -> C# byte 210
        // (the old raw average + post-shade x1.2 gave ~230).
        let slice = [0.4f32; 3];
        let br = 1.2f32;
        let own_ba = [100.0f32 / 255.0; 3];
        let scaled = [slice[0] * br, slice[1] * br, slice[2] * br];
        let v = sliced_final_light(scaled, own_ba, false, true, 262, 0, 0, 225, 0.0);
        let want = (0.4f32 * br + 100.0 / 255.0) * 0.5 + 0.39;
        assert!((v[0] - want).abs() < 1e-6, "262 brightness-space shine: {v:?}");
        assert_eq!((v[0] * 255.0) as i32, 210, "C# (int)(tileLight.X * 255f)");
        // c20991 flat arm: drawData.finalColor from the brightness-applied
        // tileLight byte (Main.shine(Color) adds +100), drawn verbatim.
        let flat = tr_render::animated_tiles::final_light(
            262, 0, 0, [100, 100, 100, 255], [255, 255, 255, 255],
            false, false, true, 225, 0.0, [1.0, 1.0, 1.0],
        );
        assert_eq!(&flat[..3], &[200, 200, 200], "100 + 100, no second GlobalBrightness");
        // Source pins: brightness-applied average inputs and brightness-free shade.
        let src = include_str!("tiles.rs");
        let body = &src[src.find("fn push_sliced(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        assert!(body.contains("tr_render::animated_tiles::final_light("));
        assert!(body.contains("sliced_final_light("));
        assert!(body.contains("should_tile_shine("));
        assert!(body.contains("style.shade_plain(") && !body.contains("style.shade("));
        assert!(body.contains("let br = if style.brightness > 0.0"));
        assert!(body.contains("tier_light[0] as f32 / 255.0"));
    }

    // a16-009 (c2245): the Rainbow Boulder (711) arm is reachable — the old
    // early sized/flip arm is gone — and the generic fallback is the final
    // else (`TileDrawing.cs:1739-1742`) drawing dd.width x dd.height.
    #[test]
    fn a16_009_711_arm_reachable_and_generic_fallback_is_final_else() {
        let src = include_str!("tiles.rs");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        assert!(
            !body.contains("dd.top != 0 || dd.width != 16 || dd.height != 16 || dd.flip"),
            "the early sized/flip arm is removed"
        );
        let slope = body
            .find("tile.slope() != 0 && !td::SET_DONT_DRAW_TILE_SLOPES.has(tile.kind)")
            .expect("slope arm");
        let cage = body
            .find("} else if td::SET_CRITTER_CAGE_LID_STYLE")
            .expect("cage-lid arm");
        let boulder = body.find("} else if tile.kind == 711 {").expect("711 arm");
        let generic = body.find("let flat_uv = flat_src_uv(").expect("generic else");
        assert!(
            slope < cage && cage < boulder && boulder < generic,
            "C# order: slope -> ... -> cage -> 711 -> final else"
        );
        // The 711 arm draws the full dd.width x dd.height sprite, not 16x16.
        let arm = &body[boulder..generic];
        assert!(
            arm.contains("let (dw, dh) = (dd.width as f32, dd.height as f32);"),
            "the 711 sprite uses the drawdata size"
        );
        assert!(arm.contains("boulder_pos,") && arm.contains("[dw, dh],"));
        // The generic else uses the same size/anchor/flip contract; its
        // `(dw, dh)` size is computed just before `flat_uv`.
        let size = body[..generic]
            .rfind("let (dw, dh) = (dd.width as f32, dd.height as f32);")
            .expect("generic else computes the drawdata size");
        let tail = &body[size..];
        assert!(tail.contains("let flat_uv = flat_src_uv("));
        assert!(tail.contains("let num5 = if dd.no_width_adjust {"));
        assert!(tail.contains("let flat_uv = flip_uv(flat_uv, dd.flip);"));
        assert!(tail.contains("[dw, dh],"));
    }

    // a16-008 / a16-065 / a16-126 (c2244): the vine bucket records every
    // visible same-kind cell (C# DrawMultiTileVinesInWind `:9657-9806`), the
    // shared flame seed scan is x-outer/y-inner with the kind filter, and the
    // windy-grass glow sways with the plant (`:8557-8560`).
    #[test]
    fn a16_008_vine_bucket_per_cell_and_windy_glow() {
        let src = include_str!("tiles.rs");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        // No per-cell origin early-out: only the anchor/object gate remains.
        assert!(
            !body.contains("if !crate::render::multi_tile_vines::multi_tile_vine_origin("),
            "the per-cell origin early-out is removed"
        );
        let anchor = body.find("let anchor_ok = tlx >= x0").expect("anchor gate");
        let push = body
            .find("deferred_vines.push(VineCellDeferred")
            .expect("deferred push");
        assert!(anchor < push, "the object gate precedes the push");
        // Seed scan: x outer, y inner, kind-filtered (a16-126).
        let scan = &body[body
            .find("'seed: for sx_i in tlx..tlx + sx {")
            .expect("x-outer scan")..];
        let scan = &scan[..scan.find("deferred_vines.push(").unwrap()];
        let y_inner = scan.find("for sy_i in tly..tly + sy {").expect("y-inner loop");
        let kind_filter = scan.find("if st.kind != tile.kind {").expect("kind filter");
        assert!(y_inner < kind_filter, "x-outer/y-inner then the kind filter");
        // Windy-grass glow: swayed position/rotation/origin, and the generic
        // glow bind skips windy_grass and the MultiTileVine kinds (a16-066).
        let windy = body.find("} else if windy_grass {").expect("windy arm");
        let slope = body
            .find("} else if tile.slope() != 0 && !td::SET_DONT_DRAW_TILE_SLOPES")
            .unwrap();
        let arm = &body[windy..slope];
        assert!(
            arm.contains("let swayed = [sprite_pos[0] + sway, sprite_pos[1] + sway.abs()];"),
            "the swayed anchor is shared by the sprite and its glow"
        );
        // c20994-c20996: the inline draw records the cell for the deferred
        // `DrawGrass` (`:431`) replay; the swayed sprite + glow draw in
        // `draw_windy_grass_cell`.
        assert!(arm.contains("deferred_windy.push(WindyGrassCellDeferred"));
        assert!(arm.contains("swayed,"));
        assert!(arm.contains("rotation: sway * 0.1,"));
        let windy_helper = &src[src.find("fn draw_windy_grass_cell(").unwrap()..];
        let windy_helper = &windy_helper[..windy_helper.find("/// `Main.DoDraw_Waterfalls`").unwrap()];
        // c20931: the swaying sprite goes through the painted tile sheet.
        assert!(!windy_helper.contains("push_sprite_origin_rot("));
        assert!(windy_helper.contains("push_sprite_origin_rot_paint("));
        assert!(windy_helper.contains("c.tile.paint(),"));
        assert!(windy_helper.contains("flip_uv(guv, c.flip)"));
        assert!(windy_helper.contains("c.swayed,"));
        let generic_gate = body
            .find(
                "if !windy_grass && !crate::render::multi_tile_vines::is_multi_tile_vine(tile.kind) {",
            )
            .expect("generic glow gate");
        assert!(
            body[generic_gate..].contains("if let Some(g) = glow"),
            "the generic glow bind is suppressed for the windy arm and the vine bucket"
        );
    }

    // c2238 (a16-007/062/082): DrawWoF, DrawBackGore and the Moonlord drama
    // run once per frame (`Main.cs:64992-64995`). DrawWoF/DrawBackGore are
    // gated to the fused `All` walk — the split path's single emission is
    // `layer_targets.rs`'s `draw_direct_wof_back_gore` (F448) — and the
    // Moonlord drama is emitted by `All` plus the split
    // `ScreenBehindNonSolid` direct-screen block, never by the tile/wall
    // target passes.
    #[test]
    fn a16_007_wof_backgore_and_drama_are_gated_to_all_or_screen_block() {
        let raw = include_str!("tiles.rs");
        let src = raw.replace("\r\n", "\n");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        assert!(
            body.contains(
                "if tile_filter == TileFilter::All {\n        let sheets = crate::render::wof::WofSheets {"
            ),
            "DrawWoF runs in the fused All walk; the split path uses layer_targets.rs"
        );
        assert!(
            body.contains(
                "if tile_filter == TileFilter::All {\n        stats.quads += crate::render::gore::draw_behind("
            ),
            "DrawBackGore runs in the fused All walk; the split path uses layer_targets.rs"
        );
        let gate = "matches!(tile_filter, TileFilter::All | TileFilter::ScreenBehindNonSolid)";
        assert_eq!(
            body.matches(gate).count(),
            1,
            "the Moonlord drama is emitted by All + the split ScreenBehindNonSolid block only"
        );
        let wof = body.find("crate::render::wof::draw_wof(").unwrap();
        let gore = body.find("crate::render::gore::draw_behind(").unwrap();
        let pieces = body.find("crate::render::screen_fx::draw_moonlord_pieces(").unwrap();
        let behind_npc = body.find("draw_phase(\"npcs_behind_non_solid\")").unwrap();
        assert!(wof < gore && gore < pieces && pieces < behind_npc);
    }

    // a16-063 / a16-175 (c2236): `Main.DrawWaters` gates `PrepareDraw` on
    // `if (!drawToScreen && !isBackground)` (`Main.cs:59100-59105`) and
    // builds it over `drawArea = new Rectangle(firstTileX, firstTileY,
    // lastTileX - firstTileX, lastTileY - firstTileY)` (`:59102-59104`), not
    // the Draw loop's padded bounds (`TileDrawing.cs:509-511`).
    #[test]
    fn a16_063_liquid_prepare_gate_and_draw_area() {
        let area = crate::render::tile_pass::ScreenDrawArea {
            draw_offset: [192.0, 192.0],
            first_tile_x: 10,
            last_tile_x: 30,
            first_tile_y: 6,
            last_tile_y: 26,
            needs_framing: false,
            needs_refresh: false,
        };
        assert_eq!(
            liquid_draw_area(&area),
            (10, 6, 29, 25),
            "drawArea covers first..=last-1 (Rectangle(X, Y, last-first, last-first))"
        );
        // The Draw loop's padded bounds are wider; the liquid prepare must
        // not use them (they made the cache/bubble rect 2 cols wider each
        // side and 4 rows deeper after InternalPrepareDraw's own ±2).
        assert_eq!(
            crate::render::tile_pass::draw_loop_bounds(&area),
            (8, 32, 6, 30)
        );
        let src = include_str!("tiles.rs");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        assert!(
            body.contains(
                "let emit_bubbles = !crate::debug_options::hide_water()\n        && !draw_to_screen\n        && matches!(tile_filter, TileFilter::Solid);"
            ),
            "the bubble drain is gated off under drawToScreen (Retro/Trippy); \
             A07-0250 leaves the fused All path to draw_foreground_water"
        );
        assert!(body.contains(
            "let (liquid_x0, liquid_y0, liquid_x1, liquid_y1) = liquid_draw_area(&area);"
        ));
        assert!(
            body.contains(
                "tr_core::liquid_draw::build_with_bubbles(\n            world,\n            liquid_x0,\n            liquid_y0,\n            liquid_x1,\n            liquid_y1,\n        )"
            ),
            "the liquid cache/bubble build uses the C# drawArea bounds"
        );
    }

    // a16-061 (c2237): `DrawCachedNPCs(DrawCacheNPCsMoonMoon, behindTiles:
    // true)` (`Main.cs:64989`) draws BEFORE `DoDraw_WallsAndBlacks` (`:64990`).
    // The fused All walk emits it before its wall layer; the split path owns
    // the once-per-frame emission in `layer_targets.rs::draw_direct_moon_moon`
    // right before the Wall composite, so `ScreenExtras` (which runs after
    // the Wall/Tile2 composites) must not emit it.
    #[test]
    fn a16_061_moon_moon_is_all_only_and_precedes_walls() {
        let src = include_str!("tiles.rs");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        assert!(
            body.contains(
                "if tile_filter == TileFilter::All {\n        draw_phase(\"npcs_moon_moon\");"
            ),
            "MoonMoon is emitted by the fused All walk only"
        );
        assert_eq!(body.matches("draw_phase(\"npcs_moon_moon\")").count(), 1);
        let moon = body.find("draw_phase(\"npcs_moon_moon\")").unwrap();
        let walls = body.find("draw_wall_layer_with_sight(").unwrap();
        assert!(
            moon < walls,
            "MoonMoon precedes the wall layer (:64989 < :64990)"
        );
        let layers = include_str!("../app/layer_targets.rs");
        let direct = layers
            .find("draw_direct_moon_moon(")
            .expect("the split path emission");
        let wall_comp = layers
            .find("composite_one(gpu, renderer, family, compositor, SceneLayer::Wall")
            .expect("the Wall composite");
        assert!(
            direct < wall_comp,
            "the split layer path emits MoonMoon before the Wall composite"
        );
    }

    // a16-066 (c2246): the MultiTileVine kinds never reach `DrawSingleTile`'s
    // `glowTexture` bind in C# — `Draw()` `continue`s the type before it
    // (`TileDrawing.cs:572-604`) and `DrawMultiTileVinesInWind` discards the
    // glow outputs (`out var _, out var _, out var _`, `:9683`).
    #[test]
    fn a16_066_multi_tile_vine_glow_bind_is_skipped() {
        let src = include_str!("tiles.rs");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        let gate = body
            .find(
                "if !windy_grass && !crate::render::multi_tile_vines::is_multi_tile_vine(tile.kind) {",
            )
            .expect("the generic glow gate skips the vine kinds");
        // Walk the gate's brace-matched block (c21024: no fixed byte window;
        // c20942 added the platform anchor logic between the bind and call).
        let tail = &body[gate..];
        let mut depth = 0i32;
        let mut gate_end = 0usize;
        for (i, ch) in tail.char_indices() {
            match ch {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        gate_end = gate + i;
                        break;
                    }
                }
                _ => {}
            }
        }
        assert!(gate_end > gate, "the glow gate has a closed block");
        let block = &body[gate..gate_end];
        let bind = block.find("if let Some(g) = glow").expect("the glow bind");
        let call = block
            .find("tile_glow::draw_tile_glow(")
            .expect("the gated glow call");
        assert!(
            call > bind,
            "the vine gate guards the glow bind and its draw_tile_glow call"
        );
        // Only one generic bind site (the bucket's own jar glow lives in
        // `multi_tile_vines.rs`).
        assert_eq!(body.matches("tile_glow::draw_tile_glow").count(), 1);
        // The bucket still records its deferred cells unchanged.
        let arm = &body[body
            .find("} else if crate::render::multi_tile_vines::is_multi_tile_vine(tile.kind) {")
            .expect("the vine arm")..];
        let arm = &arm[..arm.find("} else if windy_grass {").expect("the windy arm")];
        assert!(arm.contains("deferred_vines.push(VineCellDeferred"));
    }

    // a16-067 (c2250): the 347-wall Glow_361 glitter and the 711 boulder aura
    // are XNA alpha-0 additive terms (`LiquidRenderer.cs:770` `color.A = 0`;
    // `TileDrawing.cs:1710-1711` `color.A = 0; color *= 0.3f;`): raw rgb with
    // alpha 0, NOT renormalised to alpha 1 (the old `premultiply_glitter`
    // divided rgb by the max and set alpha = max, brightening the glitter
    // ~1/max and darkening the wall by 1-max under `One, OneMinusSrcAlpha`).
    #[test]
    fn a16_067_wall_glitter_and_boulder_aura_are_raw_alpha0_additive() {
        for (x, y, tve) in [(12, 34, 123.5f64), (0, 0, 0.0), (-7, 9, 42.0)] {
            let g = wall_shimmer_glitter_rgba(x, y, tve);
            assert_eq!(g[3], 0.0, "Glow_361 glitter tint keeps alpha 0");
            assert!(
                g.iter().take(3).all(|&c| c >= 0.0 && c <= 0.35 + 1e-6),
                "GetShimmerGlitterColor * 0.7 stays <= 0.35: {g:?}"
            );
        }
        let rgb = tr_core::tile_light::hsl_to_rgb(0.25, 1.0, 0.5);
        let c = boulder_aura_color(rgb);
        assert_eq!(c[3], 0.0, "boulder aura keeps color.A = 0");
        for i in 0..3 {
            let b = (rgb[i] * 255.0).round() as u8;
            let scaled = (b as f32 * 0.3) as u8 as f32 / 255.0;
            assert!((c[i] - scaled).abs() < 1e-6, "{c:?}");
        }
        let src = include_str!("tiles.rs");
        let code = &src[..src.find("mod tests {").unwrap()];
        assert!(
            !code.contains("fn premultiply_glitter"),
            "the non-additive renormaliser is gone"
        );
        let wall = &src[src.find("fn draw_wall_layer_with_sight(").unwrap()..];
        assert!(wall.contains("wall_shimmer_glitter_rgba(tx, ty, tve)"));
        assert!(wall.contains("wall_shimmer_glitter_rgba(tx + 1, ty + 1, tve)"));
    }

    // a16-068 (c2251) + c20971-c20975: the non-multiplicative override/shine
    // arms run on the brightness-applied `Lighting.GetColor` bytes in C#
    // (`TileDrawing.cs:6775-6789` for 84; `Main.cs:22036-22046` for
    // `Main.shine` 262..=268). `cell_light` takes that byte Colour and stores
    // the resulting C# bytes; `tint` is only the raw-space float for
    // `style.shade`'s single ×`br`.
    #[test]
    fn a16_068_pulse_blend_and_additive_shine_use_brightness_bytes() {
        // 84 column 6: raw G = 100 -> GetColor byte (int)(100*1.2) = 120 ->
        // C# blend (222 + 120*2)/3 = 154 (the old raw-byte blend gave 140,
        // then ×1.2 in `style.shade` = 168 ~ 1.2× too bright).
        let (bytes, lit, l) = cell_light(
            84, 6 * 18, 0, false, [96, 120, 120, 255], 222, 0.0, false, false, 0.0, 1.2,
            [1.0, 0.5, 1.0],
        );
        let expect = ((222 + 120 * 2) / 3) as u8; // 154
        assert_eq!(expect, 154);
        assert_eq!(lit[1], expect, "C# blend on the brightness-applied byte");
        assert_eq!(bytes[1], expect);
        assert_eq!(lit[2], expect);
        assert!(
            (l[1] * 1.2 * 255.0 - 154.0).abs() < 0.01,
            "after style.shade ×1.2 the pulse is the C# byte: {l:?}"
        );
        // When the C# blend does not beat the brightness byte (raw 190 ->
        // GetColor 228, blend (222 + 456)/3 = 226 <= 228), the brightness
        // byte survives.
        let (bytes, lit, l) = cell_light(
            84, 6 * 18, 0, false, [96, 228, 228, 255], 222, 0.0, false, false, 0.0, 1.2,
            [1.0, 0.5, 1.0],
        );
        assert_eq!(lit[1], 228, "blend 226 <= 228 keeps the brightness byte");
        assert_eq!(bytes[1], 228);
        assert!((l[1] * 1.2 * 255.0 - 228.0).abs() < 0.01);
        // 262..=268 glow mushroom: GetColor 120 + 100 = 220.
        let (bytes, _, l) = cell_light(
            262, 0, 0, false, [120, 120, 120, 255], 222, 0.0, false, false, 0.0, 1.2,
            [1.0, 0.5, 1.0],
        );
        assert_eq!(bytes[0], 220, "C# Main.shine +100 on the brightness byte");
        assert!(
            (l[0] * 1.2 * 255.0 - 220.0).abs() < 0.01,
            "style.shade ×1.2 restores the C# +100 byte: {l:?}"
        );
        // The actuation ghost beats shine (`GetFinalLight`'s `else if`).
        let (bytes, _, _) = cell_light(
            262, 0, 0, false, [120, 120, 120, 255], 222, 0.0, false, true, 0.0, 1.2,
            [1.0, 0.5, 1.0],
        );
        assert_eq!(bytes[0], 48, "actColor(120) = 48, no +100 shine");
    }

    // ---- F537 clusters (c2235, c2239, c2241, c2242, c2243, c2247) ----------

    /// c2235 — `Main.gfxQuality` defaults to `1f` (`Main.cs:1036`): the
    /// `DrawScratch::default()` seed and the split-layer/capture wall wrapper
    /// must match that tier, not the lowest tier 0.0 (whose
    /// `TileDrawing.cs:484-491` byte tiers wrap: high [255, 24, 50] vs the C#
    /// default [30, 33, 36]).
    #[test]
    fn f537_draw_scratch_gfx_quality_defaults_to_csharp_1() {
        let scratch = DrawScratch::default();
        assert_eq!(scratch.gfx_quality, 1.0, "Main.gfxQuality = 1f (Main.cs:1036)");
        assert_eq!(scratch.sun_circle, 0.0, "Main.sunCircle is zero-seeded (Main.cs:560)");
        let tiers = tr_render::quality_light::quality_light_tiers(scratch.gfx_quality, false);
        assert_eq!(tiers.high, [30, 33, 36]);
        assert_eq!(tiers.medium, [2, 2, 2]);
        let raw = include_str!("tiles.rs");
        let src = raw.replace("\r\n", "\n");
        let wall = &src[src.find("pub(crate) fn draw_wall_layer(").unwrap()..];
        let wall = &wall[..wall.find("pub(crate) fn draw_wall_layer_with_sight(").unwrap()];
        assert!(
            wall.contains("1.0,\n        x0,"),
            "draw_wall_layer passes the C# default 1f, not the lowest tier 0.0"
        );
        assert!(!wall.contains("\n        0.0,\n        x0,"));
    }

    /// c2239 — the sliced-block tier input is `Lighting.GetColor`'s byte cast
    /// on the CONTINUOUS LightMap float (`Lighting.cs:229-238`), then the
    /// vision floors (`TileDrawing.cs:897-963`) and `DrawTiles_GetLightOverride`
    /// (`:978`) in byte space (`:3524`). Re-quantising the raw u8 map bytes
    /// gave 152 where C# gives 153 for raw 0.5 at GlobalBrightness 1.2.
    #[test]
    fn f537_tier_light_bytes_quantise_the_float_lightmap_once() {
        let plain = tile_light_tier_bytes(
            [0.5, 0.5, 0.5], 1.2, false, false, None, 1, 0, 0, false, 225, 0.0, false,
        );
        assert_eq!(plain, [153, 153, 153], "C# (int)(0.5 * 1.2 * 255) = 153");
        let blind = tile_light_tier_bytes(
            [0.5, 0.5, 0.5], 1.0, false, false, None, 1, 0, 0, false, 225, 0.0, false,
        );
        assert_eq!(blind, [127, 127, 127], "GlobalBrightness 1.0 -> 127");
        // Vision floors run on the brightness-applied bytes.
        let danger = tile_light_tier_bytes(
            [0.1, 0.1, 0.1], 1.2, true, false, None, 1, 0, 0, false, 225, 0.0, false,
        );
        assert_eq!(danger, [255, 50, 50]);
        let spelunk = tile_light_tier_bytes(
            [0.1, 0.1, 0.1], 1.2, false, true, None, 1, 0, 0, false, 225, 0.0, false,
        );
        assert_eq!(spelunk, [200, 170, 30]);
        // GetLightOverride byte arms: 541/fullbright white, herb pulse bytes.
        let white = tile_light_tier_bytes(
            [0.1, 0.1, 0.1], 1.2, false, false, None, 541, 0, 0, false, 225, 0.0, false,
        );
        assert_eq!(white, [255, 255, 255]);
        let fb = tile_light_tier_bytes(
            [0.1, 0.1, 0.1], 1.2, false, false, None, 1, 0, 0, true, 225, 0.0, false,
        );
        assert_eq!(fb, [255, 255, 255]);
        let herb = tile_light_tier_bytes(
            [0.1, 0.1, 0.1], 1.2, false, false, None, 83, 90, 0, false, 200, 0.0, true,
        );
        assert_eq!(herb[1], 200);
        assert_eq!(herb[2], 200);
        // Source: `draw_tiles` builds the tier bytes from `raw_l` (float), and
        // `push_sliced` consumes the same byte Colour.
        let raw = include_str!("tiles.rs");
        let src = raw.replace("\r\n", "\n");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        assert!(body.contains("let tier_light = tile_light_tier_bytes("));
        assert!(body.contains("tier_light,\n                        inactive,"));
        let sliced = &src[src.find("fn push_sliced(").unwrap()..];
        let sliced = &sliced[..sliced.find("#[cfg(test)]").unwrap()];
        assert!(!sliced.contains("quality_light::tile_light_bytes("));
    }

    /// c2241/c2243 — `tile_light_floats` converts the pre-`GetFinalLight`
    /// override bytes back to raw-space floats; an actuated tile's final bytes
    /// are ghosted (actColor ×0.4) while the override bytes are not. The
    /// platform/planter back rope and the sunflower / windy-grass special arms
    /// use the pre-final bytes, never the ghosted `l`.
    #[test]
    fn f537_pre_final_override_light_is_used_by_back_rope_and_special_grass() {
        let (final_bytes, override_bytes, l) = cell_light(
            27, 0, 0, false, [200, 100, 50, 255], 225, 0.0, false, true, 0.0, 1.2,
            [1.0, 0.5, 1.0],
        );
        assert_eq!(final_bytes, [80, 40, 20, 255], "GetFinalLight actColor ghost");
        assert_eq!(override_bytes, [200, 100, 50, 255], "pre-GetFinalLight override bytes");
        assert!((l[0] - 80.0 / (255.0 * 1.2)).abs() < 1e-6, "raw-space tint: style.shade ×1.2 gives 80/255");
        assert_eq!(
            tile_light_floats(override_bytes),
            [200.0 / 255.0, 100.0 / 255.0, 50.0 / 255.0]
        );
        assert!(
            (tile_light_floats_bright(override_bytes, 1.2)[0] - 200.0 / (255.0 * 1.2)).abs()
                < 1e-6,
            "special arms divide brightness in float space (c20972)"
        );
        let raw = include_str!("tiles.rs");
        let src = raw.replace("\r\n", "\n");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        // Platform/planter (non-314) back rope: override bytes; 314 keeps `l`.
        let rope = body.find("ropes::wants_back_rope").expect("back rope hook");
        let rope = &body[rope..rope + body[rope..].find("draw_back_rope(").unwrap()];
        assert!(rope.contains("if tile.kind == 314 {"));
        assert!(rope.contains("tile_light_floats_bright(raw_light_bytes, style.brightness)"));
        // Sunflower (`:9166-9168`, `:9215`): no GetFinalLight.
        let sunflower = body.find("} else if tile.kind == 27 {").expect("sunflower arm");
        let sunflower = &body[sunflower..];
        let sunflower = &sunflower[..sunflower.find("} else if matches!(").unwrap()];
        assert!(
            sunflower.contains("tile_light_floats_bright(special_chain.unwrap_or(raw_light_bytes), style.brightness)"),
            "sunflower uses the pre-final override bytes (TileDrawing.cs:9166-9168)"
        );
        assert!(!sunflower.contains("style.shade(l,"));
        // Windy grass DrawGrass (`:8528-8530`, `:8556`): no GetFinalLight.
        let windy = body.find("} else if windy_grass {").expect("windy arm");
        let windy = &body[windy..windy + body[windy..].find("} else if tile.slope() != 0").unwrap()];
        assert!(
            windy.contains("tile_light_floats_bright(special_chain.unwrap_or(raw_light_bytes), style.brightness)"),
            "DrawGrass uses the pre-final override bytes (TileDrawing.cs:8528-8530)"
        );
        assert!(!windy.contains("style.shade(l,"));
    }

    /// c2242 — `ShouldSwayInWind` (`TileDrawing.cs:7855-7870`) checks
    /// `Main.SettingsEnabled_TilesSwayInWind` FIRST: disabled, every kind
    /// returns false (the cell takes DrawSingleTile and consumes no
    /// `DrawGrass` `_rand.Next(4)`, `:8527`).
    #[test]
    fn f537_should_sway_in_wind_honours_the_settings_gate() {
        assert!(should_sway_in_wind(true, 3, 0), "kind 3 is SwaysInWindBasic");
        assert!(!should_sway_in_wind(false, 3, 0), "SettingsEnabled_TilesSwayInWind off");
        assert!(!should_sway_in_wind(false, 227, 0));
        assert!(!should_sway_in_wind(true, 1, 0), "dirt is not in the table");
        assert!(should_sway_in_wind(true, 227, 0));
        for fx in [204i16, 238, 408, 442, 476] {
            assert!(!should_sway_in_wind(true, 227, fx), "227 frameX {fx} exempt");
        }
        assert!(should_sway_in_wind(true, 227, 222));
        let raw = include_str!("tiles.rs");
        let src = raw.replace("\r\n", "\n");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        assert!(body.contains(
            "let windy_grass =\n                    should_sway_in_wind(wind.sway_enabled, tile.kind, tile.frame_x);"
        ));
        let arm = &body[body.find("} else if windy_grass {").unwrap()..];
        let arm = &arm[..arm.find("} else if tile.slope() != 0").unwrap()];
        assert!(
            body.contains("let hit_s = tile_draw_rand.next_max(4) == 0;")
                && arm.contains("special_chain.unwrap_or(raw_light_bytes)"),
            "the DrawGrass roll + chain live in special_chain, the arm tints from it"
        );
    }

    /// c2247 — `Main.sunCircle` (`Main.cs:560`, `:63538-63542`) is a
    /// persistent f32 counter: `+= 0.01f`, and `if ((double)sunCircle > 6.285)
    /// sunCircle -= 6.285f;`. It is not derived from `timeForVisualEffects`,
    /// which resets at 216000 (`Main.cs:17437-17440`).
    #[test]
    fn f537_sun_circle_advances_and_wraps_like_csharp() {
        let mut c = 0.0f32;
        for _ in 0..10 {
            advance_sun_circle(&mut c);
        }
        assert!((c - 0.1).abs() < 1e-5, "ten 0.01f steps: {c}");
        let mut wrap = 6.28f32;
        advance_sun_circle(&mut wrap);
        assert!(
            wrap > 0.0 && wrap < 0.01,
            "6.28 + 0.01 > 6.285 -> -= 6.285f: {wrap}"
        );
        assert!((wrap - (6.29f32 - 6.285)).abs() < 1e-4, "wrap value {wrap}");
        // 1300 frames (~21.7 s): the clock crosses the wrap twice and never
        // exceeds 6.285 nor jumps back to 0 by a full cycle.
        let mut c = 0.0f32;
        let mut crossed = 0;
        let mut prev = 0.0f32;
        for _ in 0..1300 {
            advance_sun_circle(&mut c);
            assert!(c >= 0.0 && c <= 6.285, "sunCircle out of range: {c}");
            if c < prev {
                crossed += 1;
                assert!(prev > 6.2 && c < 0.05, "wrap step smooth: {prev} -> {c}");
            }
            prev = c;
        }
        assert!(crossed >= 2, "two 6.285 wraps in 1300 frames: {crossed}");
        let raw = include_str!("tiles.rs");
        let src = raw.replace("\r\n", "\n");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        assert!(body.contains("advance_sun_circle(&mut scratch.sun_circle);"));
        assert!(body.contains("scratch.sun_circle,"));
        assert!(!body.contains("params.time_for_visuals * 0.01"));
    }

    /// a07-0009: `Minecart.GetSourceRect` (`Minecart.cs:1536-1549`) — frame
    /// ids 0..35 index the 18 px `_texturePosition` grid, booster frames
    /// (`_trackType == 2`: ids 30..35) add `18 * animationFrame`
    /// (`Main.tileFrame[314]`), the decoration/bumper rows 36..39 are fixed
    /// (`(0,108)`, `(18,108)`, `(18,126)`, `(0,126)`), out-of-range ids draw
    /// nothing (`Rectangle(0,0,0,0)`).
    #[test]
    fn a07_0009_minecart_get_source_rect_matches_the_texture_table() {
        assert_eq!(minecart_source_rect(-1, 0), None);
        assert_eq!(minecart_source_rect(40, 0), None);
        assert_eq!(minecart_source_rect(0, 3), Some((0, 0)), "plain rail ignores animation");
        assert_eq!(minecart_source_rect(1, 3), Some((18, 0)));
        assert_eq!(minecart_source_rect(2, 0), Some((36, 18)), "bumper-left glyph row 1");
        assert_eq!(minecart_source_rect(4, 0), Some((0, 36)));
        assert_eq!(minecart_source_rect(21, 2), Some((18, 72)), "pressure rail not animated");
        assert_eq!(minecart_source_rect(29, 2), Some((126, 36)));
        // Boosters (`_trackType == 2`, frames 30..35): +18 per animation frame.
        for f in 30..36i16 {
            let (x0, y0) = minecart_source_rect(f, 0).unwrap();
            let (x1, y1) = minecart_source_rect(f, 3).unwrap();
            assert_eq!(x0, x1);
            assert_eq!(y1, y0 + 54, "frame {f} booster animation row");
        }
        assert_eq!(minecart_source_rect(30, 0), Some((36, 54)));
        assert_eq!(minecart_source_rect(31, 4), Some((54, 54 + 72)));
        assert_eq!(minecart_source_rect(35, 1), Some((126, 54 + 18)));
        // 36..39: left decor, right decor, bouncy bumper, regular bumper.
        assert_eq!(minecart_source_rect(36, 2), Some((0, 108)));
        assert_eq!(minecart_source_rect(37, 2), Some((18, 108)));
        assert_eq!(minecart_source_rect(38, 2), Some((18, 126)));
        assert_eq!(minecart_source_rect(39, 2), Some((0, 126)));
    }

    /// a07-0009: `Minecart.DrawLeftDecoration`/`DrawRightDecoration`
    /// (`Minecart.cs:1459-1475`) — side connection 2; ids outside 0..36
    /// return false.
    #[test]
    fn a07_0009_minecart_decorations_follow_the_connection_tables() {
        let left: Vec<i16> = (0..36).filter(|&f| minecart_draw_left_decoration(f)).collect();
        let right: Vec<i16> = (0..36).filter(|&f| minecart_draw_right_decoration(f)).collect();
        assert_eq!(left, vec![4, 9, 10, 16, 26, 33, 35]);
        assert_eq!(right, vec![5, 8, 11, 17, 27, 32, 34]);
        for f in [-1i16, 36, 37, 100] {
            assert!(!minecart_draw_left_decoration(f));
            assert!(!minecart_draw_right_decoration(f));
        }
    }

    /// a07-0009: `Minecart.DrawBumper`/`DrawBouncyBumper`
    /// (`Minecart.cs:1477-1501`) — `_tileHeight[frame][0]` first, else the
    /// `[7]` edge, for the -1 (regular: frames 2/3/10-13) and -2 (bouncy:
    /// 24..29) sentinels.
    #[test]
    fn a07_0009_minecart_bumpers_match_the_tile_height_sentinels() {
        let bumper: Vec<i16> = (0..36).filter(|&f| minecart_draw_bumper(f)).collect();
        let bouncy: Vec<i16> = (0..36).filter(|&f| minecart_draw_bouncy_bumper(f)).collect();
        assert_eq!(bumper, vec![2, 3, 10, 11, 12, 13]);
        assert_eq!(bouncy, vec![24, 25, 26, 27, 28, 29]);
        for f in [-1i16, 36, 40] {
            assert!(!minecart_draw_bumper(f));
            assert!(!minecart_draw_bouncy_bumper(f));
        }
    }

    /// a07-0009: `Minecart.TrackColors` (`Minecart.cs:1338-1457`) — a
    /// single-layer track (`frameY == -1`) keeps front == back == own paint;
    /// a double-layer cell borrows the paint of the side neighbour a piece
    /// continues into (left/right at `j - 1 / j / j + 1` per the connection
    /// class), with the `num == num3`, `num2 == num4` and final
    /// `num2 <= num` / `num4 <= num3` branches.
    #[test]
    fn a07_0009_minecart_track_colors_use_neighbour_paint() {
        use tr_core::tile::FLAG_ACTIVE;
        let mut w = World::new("tracks".into(), 16, 16);
        let put = |w: &mut World, x: i32, y: i32, kind: u16, fx: i16, fy: i16, paint: u8| {
            let t = w.tile_mut(x, y).unwrap();
            t.kind = kind;
            t.flags |= FLAG_ACTIVE;
            t.frame_x = fx;
            t.frame_y = fy;
            t.set_paint(paint);
        };
        // Non-314 -> (0, 0).
        let other = *w.tile(1, 1).unwrap();
        assert_eq!(minecart_track_colors(&w, 1, 1, &other), (0, 0));

        // Single layer (frameY == -1): both sheets keep the cell's paint.
        put(&mut w, 6, 6, 314, 1, -1, 7);
        let single = *w.tile(6, 6).unwrap();
        assert_eq!(minecart_track_colors(&w, 6, 6, &single), (7, 7));

        // Double straight layer (frame 1: conns (1,1) both): num == num3.
        put(&mut w, 6, 6, 314, 1, 1, 7);
        put(&mut w, 5, 6, 314, 1, -1, 3);
        put(&mut w, 7, 6, 314, 1, -1, 5);
        let center = *w.tile(6, 6).unwrap();
        assert_eq!(minecart_track_colors(&w, 6, 6, &center), (5, 5), "front num6=5, back num8=5");

        // No right neighbour: num6 == 0 -> front falls back to num5; num8 == 0
        // -> back falls back to num7 (the left paint).
        put(&mut w, 7, 6, 0, 0, 0, 0);
        assert_eq!(minecart_track_colors(&w, 6, 6, &center), (3, 3));

        // Curved mixed pair: frameX=4 (l=2,r=1), frameY=5 (l=1,r=2):
        // num=2, num2=1, num3=1, num4=2 -> neither side matches equally nor
        // straight -> final branch: front = num6 (num2<=num), back = num7
        // (num4>num3).
        put(&mut w, 8, 8, 314, 4, 5, 7);
        put(&mut w, 7, 9, 314, 1, -1, 11); // k=0: left, j+1 -> num5
        put(&mut w, 9, 8, 314, 1, -1, 12); // k=1: right, j -> num6
        put(&mut w, 7, 8, 314, 1, -1, 13); // k=2: left, j -> num7
        put(&mut w, 9, 9, 314, 1, -1, 14); // k=3: right, j+1 -> num8
        let curve = *w.tile(8, 8).unwrap();
        assert_eq!(minecart_track_colors(&w, 8, 8, &curve), (12, 13));

        // Same mixed pair without the two "matching" neighbours: the fallback
        // arms pick num5 for front and num7 for back.
        put(&mut w, 9, 8, 0, 0, 0, 0);
        put(&mut w, 9, 9, 0, 0, 0, 0);
        assert_eq!(minecart_track_colors(&w, 8, 8, &curve), (11, 13));
    }

    /// a07-0009: the track arm is wired into `draw_tiles` before the
    /// `DrawBasicTile` chain and `resolve_tile_frame` accepts the negative
    /// track frame (`frameY == -1`) instead of dropping the cell as unframed.
    #[test]
    fn a07_0009_minecart_track_arm_is_wired_and_frame_y_minus_one_survives() {
        let raw = include_str!("tiles.rs");
        let src = raw.replace("\r\n", "\n");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        let call = body
            .find("stats.quads += push_minecart_track(")
            .expect("314 track call");
        let arm = body[..call].rfind("if tile.kind == 314 {").expect("314 arm");
        let chain = body.find("} else if is_tree {").expect("DrawBasicTile chain head");
        assert!(arm < chain, "the 314 arm heads the cell-sprite chain");
        let rope = body.find("ropes::wants_back_rope").expect("back rope hook");
        assert!(rope < arm, "the back rope (TileDrawing.cs:3824) draws first");
        let arm_txt = &body[arm..chain];
        assert!(arm_txt.contains("push_minecart_track("));
        assert!(arm_txt.contains("tile_anim.animation_row(314)"));
        assert!(arm_txt.contains(" l,"), "tinted with GetFinalLight");
        // resolve_tile_frame: the 314 branch precedes the negative-frame drop.
        let rtf = &src[src.find("pub(crate) fn resolve_tile_frame(").unwrap()..];
        let rtf = &rtf[..rtf.find("fn shroom_cap_frame(").unwrap()];
        let k314 = rtf.find("if kind == 314 {").expect("314 frame branch");
        let neg = rtf.find("if frame_x < 0 || frame_y < 0 {").expect("negative-frame drop");
        assert!(k314 < neg, "314 frameY == -1 is accepted before the unframed drop");
        // Missing track sheet still records itself for the repack.
        let mut lookups = assets::Lookups::default();
        let dd = tr_core::drawdata::TileDrawData::default();
        assert!(resolve_tile_frame(&mut lookups, None, false, 0, 314, 0, -1, &dd).is_none());
        assert!(lookups.missing_tiles.contains(&314));
    }

    /// A07-0122 — `TileDrawing.DrawXmasTree` (`TileDrawing.cs:3696-3796`):
    /// anchor gate (frameX >= 10), the frameY == 7 look-up (tileTop -112,
    /// frame swap), the ornament bit groups and the Xmas_0..4 part list with
    /// 66 px columns / 130 px tileFrame[171] rows, and the Xmas_3 index-3
    /// light-colour exception.
    #[test]
    fn a07_0122_xmas_tree_parts_and_anchor_match_draw_xmas_tree() {
        // Non-anchor cells of the 4x8 tree have frameX 0..3 (< 10): nothing.
        for col in 0..4i16 {
            assert_eq!(xmas_tree_anchor(20, col, col, None), None);
        }
        // Anchor cell: frameX = 10, frameY = ornament bitmask.
        assert_eq!(xmas_tree_anchor(20, 10, 0, None), Some((0, 10, 0)));
        // frameY == 7 looks the cell 7 rows up and shifts tileTop by -112.
        assert_eq!(xmas_tree_anchor(20, 10, 7, Some((10, 0))), Some((-112, 10, 0)));
        assert_eq!(xmas_tree_anchor(20, 10, 7, None), Some((0, 10, 7)));
        assert_eq!(xmas_tree_anchor(7, 10, 7, None), Some((0, 10, 7)));
        assert_eq!(xmas_tree_anchor(20, 10, 7, Some((2, 5))), None);

        // Bit groups (TileDrawing.cs:3709-3768).
        assert_eq!(xmas_tree_bits(0), (0, 0, 0, 0));
        assert_eq!(xmas_tree_bits(1), (1, 0, 0, 0));
        assert_eq!(xmas_tree_bits(4), (4, 0, 0, 0));
        assert_eq!(xmas_tree_bits(8), (0, 1, 0, 0));
        assert_eq!(xmas_tree_bits(64), (0, 0, 1, 0));
        assert_eq!(xmas_tree_bits(1024), (0, 0, 0, 1));
        assert_eq!(xmas_tree_bits(0x3fff), (7, 7, 15, 15));

        // A bare tree (frameY == 0): only the 64x128 base, tree light.
        assert_eq!(xmas_tree_quads(0, 0), vec![("Xmas_0", 0, 0, true)]);
        // Style 4 of obj 0 -> bits 4 -> num2 = 4 -> index 3 keeps the light
        // colour; every other Xmas_3 column is white.
        assert_eq!(
            xmas_tree_quads(4, 0),
            vec![("Xmas_0", 0, 0, true), ("Xmas_3", 198, 0, true)]
        );
        assert_eq!(
            xmas_tree_quads(1, 0),
            vec![("Xmas_0", 0, 0, true), ("Xmas_3", 0, 0, false)]
        );
        assert_eq!(
            xmas_tree_quads(2, 0),
            vec![("Xmas_0", 0, 0, true), ("Xmas_3", 66, 0, false)]
        );
        // One part from each group: draw order base, Xmas_3, Xmas_1, Xmas_2,
        // Xmas_4 with the 130 * tileFrame[171] row and 66 px columns.
        assert_eq!(
            xmas_tree_quads(1 | 8 | 64 | 1024, 2),
            vec![
                ("Xmas_0", 0, 0, true),
                ("Xmas_3", 0, 0, false),
                ("Xmas_1", 0, 0, true),
                ("Xmas_2", 0, 0, true),
                ("Xmas_4", 0, 260, false),
            ]
        );
        // obj 1 style 6 -> bits 48 -> column 5 of Xmas_1 (396 px wide).
        assert_eq!(xmas_tree_quads(48, 0)[1], ("Xmas_1", 330, 0, true));
        // obj 2 style 11 -> column 10 of Xmas_2 (726 px wide).
        assert_eq!(xmas_tree_quads(64 | 128 | 512, 0)[1], ("Xmas_2", 660, 0, true));
        // obj 3 style 11 -> bits 1024|2048|8192 -> num5 = 11 -> column 10,
        // row 130 * tileFrame[171] (0..3), white.
        assert_eq!(
            xmas_tree_quads(1024 | 2048 | 8192, 3)[1],
            ("Xmas_4", 660, 390, false)
        );
    }

    /// A07-0122 — the 171 arm is wired into `draw_tiles`'s cell-sprite chain
    /// right after the 314 track arm (C# `:1184-1195`: 314 → 171 →
    /// DrawBasicTile), before the DrawBasicTile slope arm, and the five
    /// Xmas_0..4 sheets are listed in `GLOW_SHEET_NAMES` under the
    /// `Images/Xmas_<i>` names (`AssetInitializer.cs:679-681`).
    #[test]
    fn a07_0122_xmas_tree_arm_and_sheets_are_wired() {
        let raw = include_str!("tiles.rs");
        let src = raw.replace("\r\n", "\n");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        let arm = body.find("} else if tile.kind == 171 {").expect("171 arm");
        let k314 = body[..arm].rfind("if tile.kind == 314 {").expect("314 arm");
        let tree = body.find("} else if is_tree {").expect("is_tree arm");
        let slope = body
            .find("} else if tile.slope() != 0 && !td::SET_DONT_DRAW_TILE_SLOPES.has(tile.kind) {")
            .expect("slope arm");
        assert!(
            k314 < arm && arm < tree && tree < slope,
            "171 dispatch sits between the 314 track arm and DrawBasicTile"
        );
        let arm_txt = &body[arm..tree];
        assert!(arm_txt.contains("push_xmas_tree("));
        assert!(arm_txt.contains("tile_anim.animation_row(171)"));
        assert!(arm_txt.contains("tile.frame_x,") && arm_txt.contains("tile.frame_y,"));
        let helper = &src[src.find("fn push_xmas_tree(").unwrap()..];
        let helper = &helper[..helper.find("fn order_waterfall_quads(").unwrap()];
        assert!(helper.contains("style.shade(light.get(tx + 1, ty - 3)"));
        assert!(helper.contains("glow_uv(sheet, sx, sy, 64, 128)"));
        assert!(helper.contains("+ 2.0"));
        let assets = include_str!("../assets.rs");
        for name in ["Xmas_0", "Xmas_1", "Xmas_2", "Xmas_3", "Xmas_4"] {
            let needle = format!("\"{name}\",");
            assert!(
                assets.contains(needle.as_str()),
                "{name} not packed in GLOW_SHEET_NAMES"
            );
        }
    }

    /// A07-0123 — `DrawBlackHelper`'s layer is the owner's: `TileDrawing`
    /// constructs `new DrawBlackHelper(Layer_Tiles, ...)` (`TileDrawing.cs:502`)
    /// and `WallDrawing` `new DrawBlackHelper(0u, ...)` (`WallDrawing.cs:78`);
    /// `EndStrip` arms `Main.tileBatch.SetLayer(layer, 0)`
    /// (`DrawBlackHelper.cs:35`). `emit_dark_run` takes the layer: the wall
    /// pass passes 0, the tile pass `LAYER_TILES`.
    #[test]
    fn a07_0123_emit_dark_run_takes_the_owner_layer() {
        let raw = include_str!("tiles.rs");
        let src = raw.replace("\r\n", "\n");
        let helper = &src[src.find("fn emit_dark_run(").unwrap()..];
        let helper = &helper[..helper.find("stats.dark_rects += 1;").unwrap()];
        assert!(helper.contains("layer: u32,"));
        assert!(helper.contains("r.set_tile_layer(layer, 0);"));
        let prod = &src[..src.find("\n#[cfg(test)]\nmod tests {").unwrap()];
        let scan = &prod[prod.find("stats.dark_rects += 1;").unwrap()..];
        let mut tile_calls = 0;
        let mut wall_calls = 0;
        for (i, _) in scan.match_indices("emit_dark_run(") {
            let s = &scan[i..];
            let end = s.find(");").expect("call end") + 2;
            let call = &s[..end];
            if call.ends_with(", 0);") {
                wall_calls += 1;
            } else {
                assert!(
                    call.ends_with(", tr_render::batch::LAYER_TILES);"),
                    "tile black arms LAYER_TILES (TileDrawing.cs:502): {call}"
                );
                tile_calls += 1;
            }
        }
        // C0094/C0095 merged the duplicate All-layer and split-layer flush
        // blocks into one `cell_skipped_by_layer` guard, so the tile pass has
        // eight dark-run call sites (was nine).
        assert_eq!(tile_calls, 8, "tile-pass dark-run calls keep LAYER_TILES");
        assert_eq!(wall_calls, 5, "wall-pass dark-run calls arm layer 0");
        // `DrawBlackHelper(0u, ...)`: LayerStack 0 sorts under every wall layer
        // (`WallDrawing.cs:119` arms `... | wall` >= 1 -> >= 0x100).
        assert_eq!(tr_render::batch::layer_stack(0, 0), 0);
        assert!(tr_render::batch::layer_stack(0, 0) < tr_render::batch::layer_stack(1, 0));
    }

    /// A07-0124 — `WallDrawing.DrawOutline` queues to `Main.spriteBatch`
    /// (`WallDrawing.cs:51`), which `TileDrawingBase.End` flushes AFTER
    /// `Main.tileBatch.End()` (`TileDrawingBase.cs:28-30`), so the blend
    /// outlines draw over every wall sprite. The port collects them and pushes
    /// after `r.end_tile_batch()`, never inline in the wall batch.
    #[test]
    fn a07_0124_wall_outlines_flush_after_the_wall_tile_batch() {
        let raw = include_str!("tiles.rs");
        let src = raw.replace("\r\n", "\n");
        let wall = &src[src.find("pub(crate) fn draw_wall_layer_with_sight(").unwrap()..];
        let wall = &wall[..wall.find("#[cfg(test)]").unwrap_or(wall.len())];
        let decl = wall.find("let mut outline_quads").expect("outline collector");
        let end = wall.find("r.end_tile_batch();").expect("wall batch end");
        assert!(decl < end, "the collector is declared before the wall loop");
        let edge = &wall[wall.find("let mut edge =").expect("edge closure")..end];
        assert!(edge.contains("outline_quads.push(("));
        assert!(
            !edge.contains("r.push_sprite("),
            "no inline wall-batch outline push"
        );
        let tail = &wall[end..];
        let flush = tail
            .find("for (pos, size, uv, col) in outline_quads")
            .expect("outline flush after end_tile_batch");
        assert!(flush > 0, "outlines flush after the wall TileBatch closes");
        assert!(tail.contains("r.push_sprite(pos, size, uv, col);"));
    }

    /// A07-0249 — `TileBatch` sorts batches by `(LayerStack << 16) | Texture`
    /// (`TileBatch.cs:49`, `:669-675`) with Texture = the pass's first-use
    /// ordinal (`:513-521`), so the waterfall pass draws all Layer_Rain quads
    /// before Layer_Waterfall ones and groups each layer by texture first-use
    /// order (shared across both layers), keeping push order inside a bucket.
    #[test]
    fn a07_0249_waterfall_quads_group_by_texture_in_first_use_order() {
        use tr_core::waterfall::{WaterfallDraw, WATERFALL_LAYER_FALLS, WATERFALL_LAYER_RAIN};
        let q = |tag: u8, layer: u8, texture: u8| WaterfallDraw {
            layer,
            texture,
            pos: [tag as f32, 0.0],
            source: [0, 0, 16, 16],
            flip: false,
            color: [1.0; 4],
            cell: [0, 0],
            opacity: 1.0,
        };
        // Push order: rain 12, fall 22, rain 11, fall 11, fall 22, fall 12.
        let quads = vec![
            q(1, WATERFALL_LAYER_RAIN, 12),
            q(2, WATERFALL_LAYER_FALLS, 22),
            q(3, WATERFALL_LAYER_RAIN, 11),
            q(4, WATERFALL_LAYER_FALLS, 11),
            q(5, WATERFALL_LAYER_FALLS, 22),
            q(6, WATERFALL_LAYER_FALLS, 12),
        ];
        // Texture ordinals in first-use order across the pass: 12 -> 0,
        // 22 -> 1, 11 -> 2. Rain buckets: 12 (tag 1), 11 (tag 3). Falls
        // buckets in ordinal order: 12 (tag 6), 22 (tags 2, 5), 11 (tag 4).
        let tags: Vec<u8> = order_waterfall_quads(quads)
            .into_iter()
            .map(|d| d.pos[0] as u8)
            .collect();
        assert_eq!(tags, vec![1, 3, 6, 2, 5, 4]);
    }

    /// A07-0125 (REFUTED) — `Main.wallLight[318] = true` (`Main.cs:10866`,
    /// `tr_core::tiledata::WALL_LIGHT[318]`), so `WallDrawing.cs:129`'s
    /// `!Main.wallLight[wall]` gate is false for the Echo wall: 318 always
    /// takes the flat `color = Color.White` arm (`:100-103`, `:160-171`) and
    /// never reaches `GetCornerColors`; passing `wall_white` as `fullbright`
    /// is therefore exact for 318.
    #[test]
    fn a07_0125_echo_wall_318_is_wall_light_so_never_corner_coloured() {
        assert_eq!(WALL_ECHO, 318);
        assert!(td::WALL_LIGHT[WALL_ECHO as usize]);
        let style = LightStyle::for_mode(tr_core::lighting::LightMode::Color);
        let solid_cell = false;
        let flat = !(style.sliced_blocks
            && !td::WALL_LIGHT[WALL_ECHO as usize]
            && !wall_transparent(WALL_ECHO)
            && !solid_cell);
        assert!(flat, "the echo wall is always on the flat-colour arm");
    }
}

#[cfg(test)]
mod f576_audit3_tests {
    use super::*;

    /// c2249 — `Main.DoUpdate_AnimateWalls` (`Main.cs:19735-19822`) increments
    /// `wallFrameCounter[144]` BEFORE the ladder, so the k-th update tests
    /// `counter(k) = ((k - 1) mod 181) + 1` (the reset past 180 at `:19819-19822`
    /// leaves c = 181 on frame 0 and restarts at c = 1 next update). The old
    /// `1 + t % 181` was one tick ahead at the ladder boundaries (t = 4 gave
    /// frame 2 instead of 0). `1 + (t - 1).rem_euclid(181)` maps t = 0 to
    /// c = 181 (frame 0).
    #[test]
    fn c2249_wall_144_frame_counter_keeps_csharp_tick_phase() {
        assert_eq!(wall_anim_frame(144, 0, 0, 0), 0, "before the first update c = 0 -> 0");
        assert_eq!(wall_anim_frame(144, 1, 0, 0), 0, "c = 1 < 5 -> 0");
        assert_eq!(wall_anim_frame(144, 4, 0, 0), 0, "c = 4 < 5 -> 0");
        assert_eq!(wall_anim_frame(144, 5, 0, 0), 2, "c = 5 < 10 -> 2");
        assert_eq!(wall_anim_frame(144, 9, 0, 0), 2);
        assert_eq!(wall_anim_frame(144, 10, 0, 0), 3);
        assert_eq!(wall_anim_frame(144, 34, 0, 0), 7);
        assert_eq!(wall_anim_frame(144, 35, 0, 0), 8);
        assert_eq!(wall_anim_frame(144, 89, 0, 0), 8);
        assert_eq!(wall_anim_frame(144, 90, 0, 0), 7);
        assert_eq!(wall_anim_frame(144, 124, 0, 0), 1);
        assert_eq!(wall_anim_frame(144, 125, 0, 0), 0);
        assert_eq!(wall_anim_frame(144, 181, 0, 0), 0, "c = 181 -> frame 0, then reset");
        assert_eq!(wall_anim_frame(144, 182, 0, 0), 0, "restart c = 1");
        assert_eq!(wall_anim_frame(144, 186, 0, 0), 2, "c = 5 again");
        for t in 0..181 {
            assert_eq!(
                wall_anim_frame(144, t + 181, 0, 0),
                wall_anim_frame(144, t, 0, 0),
                "181-tick period at t {t}"
            );
        }
    }

    /// c20962/c20963 — the wall phase reads the integer fixed-update counter
    /// (`DrawScratch::wall_anim_ticks`, advanced once per
    /// `App::animate_tiles_phase` = the `DoUpdate_AnimateWalls` slot after
    /// the focus-pause return), not `(anim_time * 60.0) as i32`.
    #[test]
    fn c20962_wall_ticks_come_from_the_fixed_update_counter() {
        let raw = include_str!("tiles.rs");
        let src = raw.replace("\r\n", "\n");
        let walls = &src[src.find("pub(crate) fn draw_wall_layer_with_sight(").unwrap()..];
        let head = &walls[..walls.find("for ty in y0..y1").unwrap()];
        assert!(head.contains("let ticks = wall_anim_ticks;"));
        assert!(!head.contains("anim_time * 60.0"));
        assert_eq!(DrawScratch::default().wall_anim_ticks, 0);
        let wr = include_str!("../app/frame/world.rs").replace("\r\n", "\n");
        assert!(
            wr.contains(
                "self.scratch.wall_anim_ticks = self.scratch.wall_anim_ticks.wrapping_add(1);"
            ),
            "the wall tick advances in the post-focus-pause update slot"
        );
    }

    /// c2252 — the half-brick join arm draws `drawData.finalColor` on every
    /// quad (`TileDrawing.cs:1610`, `:1616`, `:1625-1631`, `:1640-1645`), so
    /// the 160/692 disco override (`:1090-1100`) and the 129 fixed colour
    /// (`:1101-1103`) reach it verbatim via `color_override` (the
    /// `push_lit` / `push_slope` pattern).
    #[test]
    fn c2252_half_brick_join_consumes_the_final_color_override() {
        let raw = include_str!("tiles.rs");
        let src = raw.replace("\r\n", "\n");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        let call = body.find("push_half_brick_join(").expect("half-brick join call");
        let call = &body[call..call + body[call..].find(");").unwrap()];
        assert!(call.contains("color_override,"), "caller threads color_override");
        let f = &src[src.find("fn push_half_brick_join(").unwrap()..];
        let f = &f[..f.find("fn sliced_light(").unwrap()];
        assert!(f.contains("final_override: Option<[f32; 4]>,"));
        let ov = f.find("Some(c) => c").expect("override arm");
        let shade = f.find("style.shade").expect("shade arm");
        assert!(ov < shade, "override replaces the shaded light");
    }

    /// c2254 — the flame tints are pushed with the alpha they carry
    /// (`g.color` / `q.color`, `tr_core::flame::col` keeps `a / 255`);
    /// `sprite.rs`'s `BlendMode::AlphaBlend` and `sprite.wgsl` implement
    /// XNA's premultiplied `(One, OneMinusSrcAlpha)`, so a = 0 is a pure rgb
    /// add and partial alpha is not dimmed. The old "alpha 1 lift" / "dims
    /// the flame" doc claims are gone.
    #[test]
    fn c2254_flame_tints_keep_their_alpha_without_lift() {
        let raw = include_str!("tiles.rs");
        let src = raw.replace("\r\n", "\n");
        // Scan the production half only: this test's own literals below
        // would otherwise match the source scan.
        let prod = &src[..src.find("\n#[cfg(test)]\nmod tests {").unwrap()];
        assert!(!prod.contains("pushed with alpha 1"), "stale alpha-lift claim");
        assert!(!prod.contains("dims the flame"), "stale dim claim");
        let f = &src[src.find("fn draw_tile_flames(").unwrap()..];
        let f = &f[..f.find("#[cfg(test)]").unwrap()];
        assert!(f.contains("g.color,"), "glow quads push the flame colour as-is");
        assert!(f.contains("q.color,"), "flame quads push the flame colour as-is");
        assert!(prod.contains("BlendMode::AlphaBlend"));
    }

    /// F557 c2141 — `Draw` `continue`s every 519 cell (`TileDrawing.cs:687-692`)
    /// and registers a MultiTileGrass special only at a base cell
    /// (`frameX / 18 <= 4`); `DrawMultiTileGrass` draws the climbed stem
    /// (`:8983-8987` `ClimbCatTail`; sizeY = 0 -> the `:9144` loop is empty).
    /// The inline 519 arm must gate on `cattail_should_draw` before its
    /// `_rand.Next(4)` roll and push.
    #[test]
    fn f557_c2141_cattail_arm_gates_on_cattail_should_draw() {
        let raw = include_str!("tiles.rs");
        let src = raw.replace("\r\n", "\n");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        let arm = body
            .find("236 | 238 | 702 | 485 | 490 | 652")
            .expect("MultiTileGrass family arm");
        let arm = &body[arm
            ..arm + body[arm..].find("} else if crate::render::multi_tile_vines").unwrap()];
        let gate = arm.find("if tile.kind == 519").expect("519 gate");
        let gate_end = gate + arm[gate..].find("continue;").expect("gate continue");
        assert!(arm[gate..gate_end].contains("cattail_should_draw(world, tx, ty)"));
        let roll = body
            .find("let hit_s = tile_draw_rand.next_max(4) == 0;")
            .expect("special_chain roll");
        let arm_at = body
            .find("236 | 238 | 702 | 485 | 490 | 652")
            .expect("MultiTileGrass family arm");
        assert!(roll < arm_at, "the chain roll precedes the arms");
        let sway = arm.find("cattail_sway(").expect("sway");
        assert!(gate < sway, "gate precedes the push");
    }

    /// F537 c2243 follow-up — the bulb / MultiTileGrass family and the
    /// MultiTileVine arms share the sunflower's `Lighting.GetColor` -> vision
    /// changers -> `DrawTiles_GetLightOverride` chain with NO `GetFinalLight`
    /// (`TileDrawing.cs:9166-9168`, `:9686-9688`), so they tint from the
    /// pre-final override bytes (`raw_light_bytes`), never the ghosted
    /// `override_bytes`.
    #[test]
    fn f537_c2243_bulb_and_vine_arms_use_pre_final_override_light() {
        let raw = include_str!("tiles.rs");
        let src = raw.replace("\r\n", "\n");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        let grass = body
            .find("236 | 238 | 702 | 485 | 490 | 652")
            .expect("MultiTileGrass family arm");
        let grass = &body[grass
            ..grass + body[grass..].find("} else if crate::render::multi_tile_vines").unwrap()];
        assert!(
            grass.contains(
                "let bulb_l = tile_light_floats_bright(special_chain.unwrap_or(raw_light_bytes), style.brightness);"
            ),
            "bulb arm uses the pre-final override bytes (TileDrawing.cs:9166-9168)"
        );
        assert!(!grass.contains("override_bytes["), "no ghosted final bytes");
        assert!(
            body.contains(
                "let vine_l = tile_light_floats_bright(special_chain.unwrap_or(raw_light_bytes), style.brightness);"
            ),
            "vine arm uses the pre-final override bytes (TileDrawing.cs:9686-9688)"
        );
        assert!(!body.contains("override_bytes[0] as f32 / 255.0"));
    }

    /// A07-0118 — `Main.drawToScreen = Lighting.UpdateEveryFrame =
    /// !Main.RenderTargetsRequired && !Lighting.NotRetro` (`Lighting.cs:77-87`);
    /// `RenderTargetsRequired` is true at zoom > 1 (`Main.cs:2784-2794`,
    /// `Main.cs:63436-63443`), so Retro/Trippy draw straight to the screen
    /// only at zoom <= 1: above it the 192 px pad stays on, the bubble drain
    /// runs, and `update_every_frame` (the emit entry gate) is false.
    #[test]
    fn a07_0118_draw_to_screen_requires_zoom_one() {
        use tr_core::lighting::LightMode;
        // The predicate itself: Retro/Trippy at zoom <= 1 only.
        assert!(draw_to_screen_for(LightMode::Retro, 1.0));
        assert!(draw_to_screen_for(LightMode::Trippy, 0.75));
        assert!(!draw_to_screen_for(LightMode::Retro, 2.0));
        assert!(!draw_to_screen_for(LightMode::Trippy, 1.25));
        assert!(!draw_to_screen_for(LightMode::Color, 1.0));
        assert!(!draw_to_screen_for(LightMode::White, 1.0));
        // draw_foreground_water and draw_tiles share the zoom-aware predicate,
        // and the emit entry gate reads the same in-scope `draw_to_screen`.
        let src = include_str!("tiles.rs").replace("\r\n", "\n");
        let fg = &src[src.find("pub(crate) fn draw_foreground_water(").unwrap()..];
        let fg = &fg[..fg.find("pub(crate) fn draw_tiles(").unwrap()];
        assert!(
            fg.contains("let draw_to_screen = draw_to_screen_for(style.mode, zoom);"),
            "foreground water uses the zoom-aware drawToScreen predicate"
        );
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        assert!(
            body.contains("let draw_to_screen = draw_to_screen_for(style.mode, zoom);"),
            "draw_tiles uses the zoom-aware drawToScreen predicate"
        );
        let gate = &body[body.find("emit_entry_gate(").unwrap()..];
        let gate = &gate[..gate.find("tile_frame_seed_at(anim_time)").unwrap()];
        assert!(
            gate.contains("emit_effects,") && gate.contains("draw_to_screen,"),
            "emit_entry_gate receives `draw_to_screen` as update_every_frame"
        );
        assert!(
            !gate.contains("style.mode"),
            "the emit entry gate folds the zoom>1 RenderTargetsRequired term"
        );
    }
}

#[cfg(test)]
mod a07_fix2_tests {
    use super::*;

    /// A07-0260 — `TileDrawing.cs:1086-1088`: cobwebs 51/697 set
    /// `finalColor = tileLight * 0.5f`. XNA `Color * float` truncates each
    /// channel to a byte (`(int)(v * 0.5f)`), alpha included
    /// (`(int)(255 * 0.5f) = 127`). `cell_light` stores those bytes and the
    /// caller's `color_override` draws them verbatim (no float ×0.5 via
    /// `dd.light_scale` on top).
    #[test]
    fn a07_0260_cobweb_half_light_uses_byte_truncation_and_alpha_127() {
        for kind in [51u16, 697] {
            let (bytes, lit, l) = cell_light(
                kind, 0, 0, false, [200, 101, 41, 255], 225, 0.0, false, false, 0.0, 1.2,
                [1.0, 0.5, 1.0],
            );
            assert_eq!(lit, [200, 101, 41, 255], "kind {kind}: pre-final tileLight bytes");
            // (int)(200*0.5)=100, (int)(101*0.5)=50, (int)(41*0.5)=20, (int)(255*0.5)=127.
            assert_eq!(bytes, [100, 50, 20, 127], "kind {kind}: XNA Color*0.5f truncation");
            // The raw-space tint restores those bytes under style.shade ×1.2.
            for (k, want) in [(0usize, 100.0), (1, 50.0), (2, 20.0)] {
                assert!(
                    (l[k] * 1.2 * 255.0 - want).abs() < 0.01,
                    "kind {kind} channel {k}: {l:?}"
                );
            }
            let full = cell_light(
                kind, 0, 0, false, [255, 255, 255, 255], 225, 0.0, false, false, 0.0, 1.2,
                [1.0, 0.5, 1.0],
            )
            .0;
            assert_eq!(full, [127, 127, 127, 127], "kind {kind}: 255*0.5f -> 127, alpha scaled too");
        }
        // The override is the finalColor bytes verbatim: drawn through
        // push_lit_color it keeps alpha 127/255 and is not scaled a second
        // time by `dd.light_scale = 0.5`.
        let ov = cobweb_final_override(51, [100, 50, 20, 127]).expect("kind 51 override");
        assert_eq!(ov, [100.0 / 255.0, 50.0 / 255.0, 20.0 / 255.0, 127.0 / 255.0]);
        assert_eq!(cobweb_final_override(697, [100, 50, 20, 127]), Some(ov));
        assert_eq!(cobweb_final_override(1, [100, 50, 20, 127]), None);
        let style = LightStyle::for_mode(tr_core::lighting::LightMode::Color);
        let dd = tr_core::drawdata::TileDrawData {
            light_scale: 0.5,
            src_alpha: 1.0,
            ..Default::default()
        };
        let color = push_lit_color([0.1, 0.2, 0.3], &style, 0, 0, 0.0, &dd, Some(ov));
        assert_eq!(color, ov, "override bypasses light_scale and src_alpha");
        // The draw_tiles wiring builds color_override from the helper.
        let raw = include_str!("tiles.rs");
        let src = raw.replace("\r\n", "\n");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        assert!(
            body.contains(".or_else(|| cobweb_final_override(tile.kind, override_bytes));"),
            "cobweb finalColor flows through color_override"
        );
    }

    /// A07-0261 — `TileDrawing.cs:1655-1666`, `:1016-1022`: the half-brick arm
    /// uses `num5 = (tileWidth - 16) / 2` and `tileWidth`/`tileHeight`, so
    /// kind 726 (20x20) draws a 20x8 top at x-2 and a 20x4 join strip, not the
    /// hard-coded 16x4/16x8.
    #[test]
    fn a07_0261_half_brick_geometry_uses_tile_width_and_num5() {
        // 16x16 solid (num5 = 0): unchanged top 16x4 + join 16x4.
        let (top, join) = half_brick_layout(0.0, 16.0, 16.0, true);
        assert_eq!(top, [0.0, 8.0, 16.0, 4.0]);
        assert_eq!(join, Some([0.0, 12.0]));
        let (top, join) = half_brick_layout(0.0, 16.0, 16.0, false);
        assert_eq!(top, [0.0, 8.0, 16.0, 8.0]);
        assert_eq!(join, None);
        // Kind 726 (20x20, num5 = (20 - 16) / 2 = 2): top 20x8 at x-2,
        // join strip 20x4 at x-2, y+12 (`TileDrawing.cs:4602-4607`, `:1663-1664`).
        let (top, join) = half_brick_layout(2.0, 20.0, 20.0, true);
        assert_eq!(top, [-2.0, 8.0, 20.0, 8.0]);
        assert_eq!(join, Some([-2.0, 12.0]));
        // No join (fall-through `normalTileRect` / platform): 20x12 at x-2.
        let (top, join) = half_brick_layout(2.0, 20.0, 20.0, false);
        assert_eq!(top, [-2.0, 8.0, 20.0, 12.0]);
        assert_eq!(join, None);
        // Drawdata 726 is 20x20 at the sheet origin; num5 = 2 (not 0).
        let dd = tr_core::drawdata::TileDrawData {
            width: 20,
            height: 20,
            ..Default::default()
        };
        assert_eq!(((dd.width as f32 - 16.0) * 0.5), 2.0);
        // Wiring: caller computes num5, passes tileWidth/tileHeight and the
        // join strip width is dd.width (no hard-coded 16 px width in push_half).
        let raw = include_str!("tiles.rs");
        let src = raw.replace("\r\n", "\n");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        let half = body.find("} else if tile.half_brick() {").expect("half-brick arm");
        let arm = &body[half..];
        let arm = &arm[..arm.find("} else if td::SET_CRITTER_CAGE_LID_STYLE").expect("cage arm")];
        assert!(arm.contains("let num5 = if dd.no_width_adjust {"));
        assert!(arm.contains("(dd.width as f32 - 16.0) * 0.5"));
        assert!(arm.contains("dd.width as u32,"), "join strip width is tileWidth");
        assert!(
            arm.contains("num5,\n                        dd.width as f32,\n                        dd.height as f32,"),
            "push_half receives num5/tileWidth/tileHeight"
        );
        let ph = &src[src.find("fn push_half(").unwrap()..];
        let ph = &ph[..ph.find("\n}\n").unwrap()];
        assert!(ph.contains("half_brick_layout(num5, tile_w, tile_h, join_uv.is_some())"));
        assert!(ph.contains("sub_uv_frac(uv, 0.0, 0.0, top_rect[2], top_rect[3], tile_w, tile_h)"));
        assert!(ph.contains("[tile_w, 4.0],"), "join strip is tileWidth wide");
        assert!(!ph.contains("16.0, 4.0"));
        assert!(!ph.contains("16.0, 8.0"));
    }

    /// A07-0262 — `TileDrawing.cs:3611-3628` (9-slice) / `:3669-3686`
    /// (4-slice): every slice colour is quantised through the C# byte cast
    /// `(int)(tileLight.X * 255f)` (clamped >255, alpha 255), matching the
    /// flat arm's `final_light` bytes; a raw float was up to 1/255 brighter.
    #[test]
    fn a07_0262_sliced_block_arms_quantise_light_to_bytes() {
        // 0.5 * 255 = 127.5 -> C# (int) truncation = 127/255 (not 0.5).
        let q = quantise_slice_color([0.5, 0.5, 0.5]);
        let want = 127.0f32 / 255.0;
        assert_eq!(q, [want, want, want, 1.0]);
        // Per-channel truncation and the `> 255` clamp (alpha stays 255).
        let q = quantise_slice_color([0.999, 1.0, 1.5]);
        assert_eq!(q, [254.0 / 255.0, 1.0, 1.0, 1.0]);
        // Equivalence with C#'s `(int)(v * 255f)` byte cast over a range.
        for v in [0.0f32, 0.123, 0.5, 0.8261, 0.9999, 1.0, 1.2] {
            let q = quantise_slice_color([v, v, v])[0];
            let want_byte = ((v * 255.0) as i32).min(255) as u8;
            assert_eq!((q * 255.0).round() as u8, want_byte, "v {v}");
        }
        // A slice from the high arm (kind 262 shine, no ghost): C# byte is 210.
        let scaled = [0.4f32 * 1.2; 3];
        let own = [100.0f32 / 255.0; 3];
        let v = sliced_final_light(scaled, own, false, true, 262, 0, 0, 225, 0.0);
        assert_eq!((v[0] * 255.0) as i32, 210, "C# (int)(tileLight.X * 255f)");
        assert_eq!(quantise_slice_color(v)[0], 210.0 / 255.0);
        // Source pin: both slice arms push the quantised colour; the flat arm
        // already quantises through `final_light`/255.
        let raw = include_str!("tiles.rs");
        let src = raw.replace("\r\n", "\n");
        let body = &src[src.find("fn push_sliced(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        assert_eq!(
            body.matches("quantise_slice_color(c)").count(),
            2,
            "both the 9-slice and 4-slice arms quantise"
        );
        assert!(body.contains("final_bytes[0] as f32 / 255.0"), "flat arm already quantises");
    }
}

#[cfg(test)]
mod a07_m347_wall_tests {
    use super::*;

    /// A07-0256 — `LiquidRenderer.cs:769`: the hue is
    /// `(float)(((double)(x + y/6f) + Main.timeForVisualEffects / 30.0) / 6.0) % 1f`
    /// with the f64 session clock (`Main.cs:1280`); the old f32 clock froze
    /// the hue resolution once the clock grew large.
    #[test]
    fn a07_0256_wall_shimmer_glitter_hue_uses_f64_time() {
        let tve = 10_000_000.375f64;
        let mut shifted = false;
        for (x, y) in [(0, 0), (12, 34), (-7, 9)] {
            let pos = x as f32 + y as f32 / 6.0;
            let hue = (((pos as f64 + tve / 30.0) / 6.0) as f32) % 1.0;
            let c = crate::ui::color::hsl_to_rgb(hue as f64, 1.0, 0.5, 0);
            let half = crate::render::special_tiles::xna_scale_color(c, 0.5);
            let scaled = crate::render::special_tiles::xna_scale_color(half, 0.7);
            let got = wall_shimmer_glitter(x, y, tve);
            for i in 0..3 {
                assert!(
                    (got[i] - scaled[i] as f32 / 255.0).abs() < 1e-6,
                    "channel {i}: {got:?} vs {scaled:?}"
                );
            }
            let old_tve = tve as f32;
            let old_hue =
                (((pos as f64 + old_tve as f64 / 30.0) / 6.0) as f32) % 1.0;
            if (old_hue - hue).abs() > 1e-5 {
                shifted = true;
            }
        }
        assert!(
            shifted,
            "the f32-rounded clock shifts the hue at this session clock"
        );
        let src = include_str!("tiles.rs").replace("\r\n", "\n");
        let code = &src[..src.find("mod tests {").unwrap()];
        assert!(code.contains("fn wall_shimmer_glitter(x: i32, y: i32, tve: f64)"));
        assert!(code.contains("let tve = time_for_visuals;"));
        assert!(!code.contains("time_for_visuals as f32"));
    }

    /// A07-0257 — `LiquidRenderer.cs:771` + `WallDrawing.cs:156`/`:175`: XNA
    /// `new Color(ToVector4() * 0.5f)` truncates the bytes, then `Color * 0.7f`
    /// truncates again (255 -> 127 -> 88, not 89.25).
    #[test]
    fn a07_0257_wall_shimmer_glitter_truncates_both_color_scales() {
        let g = wall_shimmer_glitter(0, 0, 0.0);
        assert_eq!(g[0], 88.0 / 255.0, "hue 0: 255 -> trunc(127.5)=127 -> trunc(88.9)=88");
        assert_eq!(g[1], 0.0);
        assert_eq!(g[2], 0.0);
        for (x, y, tve) in [
            (0, 0, 0.0f64),
            (12, 34, 123.5),
            (-7, 9, 42.0),
            (5, 3, 99_999.0),
        ] {
            let pos = x as f32 + y as f32 / 6.0;
            let hue = (((pos as f64 + tve / 30.0) / 6.0) as f32) % 1.0;
            let c = crate::ui::color::hsl_to_rgb(hue as f64, 1.0, 0.5, 0);
            let got = wall_shimmer_glitter(x, y, tve);
            for i in 0..3 {
                let half = (c[i] as f32 * 0.5) as u8;
                let want = ((half as f32 * 0.7) as i32) as f32 / 255.0;
                assert_eq!(got[i], want, "x={x} y={y} channel {i}");
                let b = (got[i] * 255.0).round() as i32;
                assert!(
                    (got[i] - b as f32 / 255.0).abs() < 1e-6,
                    "glitter channel is a byte / 255"
                );
            }
        }
    }

    /// A07-0258 — `Lighting.cs:230-248` (`GetColor`) / `:309-327`
    /// (`GetCornerColors`): both the flat arm (`[lit; 4]`) and the corner arm
    /// truncate each channel to a byte `(int)(v * 255)` before the wall quad.
    #[test]
    fn a07_0258_wall_vertex_colours_quantise_like_get_corner_colors() {
        let style = LightStyle::for_mode(tr_core::lighting::LightMode::Color);
        let corners: [[f32; 3]; 4] = [
            [0.13, 0.27, 0.41],
            [0.52, 0.66, 0.71],
            [0.83, 0.94, 0.99],
            [0.0, 0.5, 1.0],
        ];
        let v = wall_quad_colors(corners, &style, 1, 2, 0.0, 1, false, [0, 0, 0]);
        let flat = wall_quad_colors([[0.3, 0.6, 0.9]; 4], &style, 1, 2, 0.0, 1, false, [0, 0, 0]);
        let byte = |raw: f32| {
            (((raw * style.brightness).clamp(0.0, 1.0)) * 255.0) as u8
        };
        for i in 0..4 {
            assert_eq!(v[i][3], 1.0);
            for k in 0..3 {
                assert_eq!(v[i][k], byte(corners[i][k]) as f32 / 255.0);
                assert_eq!(flat[i][k], byte([0.3, 0.6, 0.9][k]) as f32 / 255.0);
            }
        }
    }

    /// A07-0259 — `WallDrawing.cs:265-268`: with `DebugOptions.
    /// ShowUnbreakableWall` on, wall 350 behind a full tile is NOT culled by
    /// `FullTile`; the default (off) still culls it, and other walls cull.
    #[test]
    fn a07_0259_tile_hides_wall_unbreakable_wall_350() {
        let mut w = World::new("t".into(), 40, 40);
        for x in 1..=3 {
            let t = w.tile_mut(x, 0).unwrap();
            t.kind = 0;
            t.flags |= tr_core::tile::FLAG_ACTIVE;
            t.frame_x = 180;
            t.frame_y = 0;
        }
        let i = w.index(2, 0);
        w.tiles[i].wall = 350;
        assert!(
            tile_hides_wall(&w, 2, 0, w.extras_at(w.index(2, 0)), false, false),
            "default: a full dirt block hides wall 350"
        );
        assert!(
            !tile_hides_wall(&w, 2, 0, w.extras_at(w.index(2, 0)), false, true),
            "ShowUnbreakableWall keeps wall 350 visible under a full tile"
        );
        w.tiles[i].wall = 349;
        assert!(
            tile_hides_wall(&w, 2, 0, w.extras_at(w.index(2, 0)), false, true),
            "the debug arm is limited to wall 350"
        );
        w.tiles[i].wall = 350;
        w.tiles[i].flags &= !tr_core::tile::FLAG_ACTIVE;
        assert!(!tile_hides_wall(&w, 2, 0, w.extras_at(w.index(2, 0)), false, false));
        let src = include_str!("tiles.rs").replace("\r\n", "\n");
        let code = &src[..src.find("mod tests {").unwrap()];
        assert!(code.contains(
            "fn draw_wall_layer_with_sight(\n    r: &mut SpriteRenderer,\n    world: &World,"
        ) || code.contains("show_unbreakable_wall: bool,"));
        assert!(code.contains("if show_unbreakable_wall && tile.wall == 350 {"));
        assert!(code.contains(
            "tile_hides_wall(world, tx, ty, extras, show_invisible, show_unbreakable_wall)"
        ));
    }
}

#[cfg(test)]
mod a5_md_b45_tests {
    use super::*;

    /// C0098/C0099 — the split `Solid`/`NonSolid` tile passes paint the same
    /// `!flag` tile black as the fused `All` walk (`TileDrawing.cs:997-1000`,
    /// `:1023-1026`); the wall-target callback paints none (c21004).
    #[test]
    fn a5_c0098_split_passes_join_tile_black_run() {
        assert!(tile_black_joins_run(TileFilter::All));
        assert!(tile_black_joins_run(TileFilter::Solid));
        assert!(tile_black_joins_run(TileFilter::NonSolid));
        for filter in [
            TileFilter::Wall,
            TileFilter::ScreenExtras,
            TileFilter::Screen,
            TileFilter::ScreenBehindNonSolid,
        ] {
            assert!(!tile_black_joins_run(filter), "{filter:?} draws no tile black");
        }
        let src = include_str!("tiles.rs").replace("\r\n", "\n");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        let gate = body
            .find("let tile_black = gate.draw_black && active;")
            .expect("tile black gate");
        let tail = &body[gate..];
        let black = &tail[tail.find("if tile_black {").unwrap()
            ..tail.find("} else if run_start >= 0 {").unwrap()];
        assert!(
            black.contains("if tile_black_joins_run(tile_filter) {"),
            "dark-run start is decided by the shared filter predicate"
        );
        assert!(black.contains("stats.dark_cells += 1;"));
        assert!(
            !black.contains("tile_filter == TileFilter::All"),
            "the split halves must not be excluded from the tile-black run"
        );
    }

    /// C0471 — no `format!("Glow_...")` / `format!("CageTop_...")` in the
    /// production tile paths; numeric masks use the static name table (with a
    /// zero-allocation stack fallback) and cage lids use static literals.
    #[test]
    fn a5_c0471_tile_glow_lookups_are_format_free() {
        let src = include_str!("tiles.rs").replace("\r\n", "\n");
        let prod = &src[..src.find("\n#[cfg(test)]\nmod tests {").unwrap()];
        assert!(!prod.contains("format!(\"Glow_"));
        assert!(!prod.contains("format!(\"CageTop_"));
        assert_eq!(CAGE_TOP_NAMES.len(), 5);
        assert_eq!(CAGE_TOP_NAMES[0], "CageTop_0");
        assert_eq!(CAGE_TOP_NAMES[4], "CageTop_4");
        let mut buf = [0u8; 16];
        assert_eq!(glow_sheet_key(202, &mut buf), "Glow_202");
        assert_eq!(glow_sheet_key(51, &mut buf), "Glow_51");
        // Unknown masks fall back to the stack buffer, still no heap String.
        assert_eq!(glow_sheet_key(297, &mut buf), "Glow_297");
        assert_eq!(glow_sheet_key(65535, &mut buf), "Glow_65535");
        assert!(prod.contains("crate::render::tile_glow::glow_mask_uv("));
        assert!(prod.contains("CAGE_TOP_NAMES.get(lid_style as usize)"));
        let draw_body = &prod[prod.find("pub(crate) fn draw_tiles(").unwrap()..];
        let draw_body = &draw_body[..draw_body.find("pub(crate) fn draw_wall_layer(").unwrap()];
        assert!(draw_body.contains("glow_mask_uv("));
        // 184 arm and the generic flame/glow path.
        let flames = &prod[prod.find("fn draw_tile_flames(").unwrap()..];
        assert!(flames.contains("glow_mask_uv("));
        assert!(flames.contains("glow_sheet_key(id, &mut buf)"));
    }

    /// C0472 — the fused-frame liquid build is parked by `draw_tiles` and
    /// consumed once by `draw_foreground_water` when the world/area/tick key
    /// matches; a stale tick/area entry is dropped and rebuilt.
    #[test]
    fn a5_c0472_liquid_prepare_cache_is_consumed_once() {
        let world = World::new("t".into(), 8, 8);
        let key = liquid_prepare_key(&world, 0, 0, 7, 7, 42.0);
        store_prepared_liquid(key, Vec::new(), vec![(1, 2)]);
        let (draws, bubbles) = take_prepared_liquid(key).expect("same-frame cache hit");
        assert!(draws.is_empty());
        assert_eq!(bubbles, vec![(1, 2)]);
        assert!(take_prepared_liquid(key).is_none(), "consumed once per frame");
        store_prepared_liquid(key, Vec::new(), vec![(3, 4)]);
        let other_tick = liquid_prepare_key(&world, 0, 0, 7, 7, 43.0);
        assert!(take_prepared_liquid(other_tick).is_none(), "stale frame is dropped");
        assert!(take_prepared_liquid(key).is_none(), "stale entry was cleared");

        let src = include_str!("tiles.rs").replace("\r\n", "\n");
        let fg = &src[src.find("pub(crate) fn draw_foreground_water(").unwrap()..];
        let fg = &fg[..fg.find("pub(crate) fn light_area_rect(").unwrap()];
        assert!(fg.contains("take_prepared_liquid(prepared_key)"));
        assert!(!fg.contains("store_prepared_liquid("));
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        let store = body.find("store_prepared_liquid(").expect("draw_tiles parks liquid build");
        let bg = body.find("LiquidPass::Background").expect("background water pass");
        assert!(store > bg, "parks after the background water draw uses the list");
    }

    /// C0473 — the per-call walk collections are `DrawScratch` fields taken
    /// and cleared (capacity reused), not fresh HashSet/HashMap/Vec per call.
    #[test]
    fn a5_c0473_draw_tiles_reuses_scratch_collections() {
        let src = include_str!("tiles.rs").replace("\r\n", "\n");
        let prod = &src[..src.find("\n#[cfg(test)]\nmod tests {").unwrap()];
        let body = &prod[prod.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("pub(crate) fn draw_wall_layer(").unwrap()];
        for field in [
            "walk_vine_roots",
            "walk_vine_roots_seen",
            "walk_reverse_vine_roots",
            "walk_reverse_vine_roots_seen",
            "walk_deferred_vines",
            "walk_deferred_grass",
            "walk_deferred_windy",
            "walk_deferred_any_directional",
            "walk_chest_positions",
            "walk_legacy_specials",
        ] {
            let needle = format!("std::mem::take(&mut scratch.{field})");
            assert!(body.contains(&needle), "missing {needle}");
        }
        assert!(
            !body.contains("let mut chest_positions: std::collections::HashMap<(i32, i32), Option<i32>> =\n        std::collections::HashMap::new();"),
            "chest_positions must not allocate a fresh map per call"
        );
        assert_eq!(
            body.matches("std::collections::HashSet::new()").count(),
            0,
            "vine dedup sets come from the scratch"
        );
        // The capacity survives the take -> clear -> put-back round trip.
        let mut scratch = DrawScratch::default();
        scratch.walk_legacy_specials.push((4, 5));
        let mut local = std::mem::take(&mut scratch.walk_legacy_specials);
        local.clear();
        let cap = local.capacity();
        assert!(cap >= 1);
        scratch.walk_legacy_specials = local;
        assert_eq!(scratch.walk_legacy_specials.len(), 0);
        assert!(scratch.walk_legacy_specials.capacity() >= cap);
    }

    /// C0475 — `tile_light_tier_bytes` is computed lazily inside the sliced
    /// arm (its only consumer), not for every active cell.
    #[test]
    fn a5_c0475_tier_light_is_computed_in_sliced_arm_only() {
        let src = include_str!("tiles.rs").replace("\r\n", "\n");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        assert_eq!(body.matches("let tier_light = tile_light_tier_bytes(").count(), 1);
        let sliced = body.find("} else if style.sliced_blocks").expect("sliced arm");
        let compute = body
            .find("let tier_light = tile_light_tier_bytes(")
            .expect("lazy tier computation");
        let push = body.find("stats.quads += push_sliced(").expect("push_sliced");
        assert!(sliced < compute && compute < push);
    }

    /// C0476 — an open dark run is flushed BEFORE the lit cell arms its own
    /// batch layer, so `emit_dark_run`'s `LAYER_TILES` push does not consume
    /// the armed layer of the cell after the dark strip.
    #[test]
    fn a5_c0476_dark_run_flush_precedes_cell_layer_arm() {
        let src = include_str!("tiles.rs").replace("\r\n", "\n");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        let gate = body
            .find("let tile_black = gate.draw_black && active;")
            .expect("tile black gate");
        let tail = &body[gate..];
        let flush = tail
            .find("} else if run_start >= 0 {")
            .expect("dark-run flush after the tile black gate");
        let arm = tail
            .find("r.set_tile_layer(cell_layer, 0);")
            .expect("per-cell layer arm");
        assert!(
            flush < arm,
            "the dark-run flush must precede `set_tile_layer(cell_layer, 0)`"
        );
    }

    /// C0477 — tile 184 (`AnyDirectionalGrass`) is recorded during the walk
    /// and replayed on the `PostDrawTiles(false)` seam after `DrawGrass` and
    /// before `DrawTrees`, including the split `ScreenExtras` half.
    #[test]
    fn a5_c0477_any_directional_grass_is_deferred_after_draw_grass() {
        let src = include_str!("tiles.rs").replace("\r\n", "\n");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        let arm = &body[body.find("if tile.kind == 184 {").unwrap()
            ..body.find("let special_chain: Option<[u8; 4]> =").unwrap()];
        assert!(arm.contains("deferred_any_directional.push(AnyDirectionalGrassCellDeferred"));
        assert!(
            !arm.contains("r.push_sprite_origin_rot_paint("),
            "184 must not draw inline in the tile batch"
        );
        assert!(body.contains("scratch.any_directional_grass = std::mem::take(&mut deferred_any_directional);"));

        let seam = &body[body.find("if split_solid && !pass_solid {").unwrap()..];
        let windy = seam.find("deferred_windy.drain(..)").expect("DrawGrass replay");
        let any = seam
            .find("deferred_any_directional.drain(..)")
            .expect("DrawAnyDirectionalGrass replay");
        let trees = seam.find("draw_tree_foliage(").expect("DrawTrees");
        assert!(
            windy < any && any < trees,
            "PostDrawTiles(false): DrawGrass -> DrawAnyDirectionalGrass -> DrawTrees"
        );

        let extras = &body[body
            .find("if tile_filter == TileFilter::ScreenExtras && !scratch.windy_grass.is_empty()")
            .expect("ScreenExtras DrawGrass replay")..];
        let extras_any = extras
            .find("scratch.any_directional_grass")
            .expect("ScreenExtras 184 replay");
        let extras_trees = extras
            .find("if tile_filter == TileFilter::ScreenExtras && !crate::env::no_foliage()")
            .expect("ScreenExtras DrawTrees");
        assert!(extras_any < extras_trees);
        let helper = &src[src.find("fn draw_any_directional_grass_cell(").unwrap()..];
        assert!(helper.contains("r.push_sprite_origin_rot_paint("));
    }

    /// C0478 — `Main.tileGlowMask[type]` is an O(1) dense table equal to the
    /// record table for every `u16` kind, and the tile walk reads it once per
    /// active cell instead of the 37-entry linear scan twice.
    #[test]
    fn a5_c0478_tile_glow_mask_lookup_is_o1() {
        assert_eq!(tile_glow_mask_o1(0), -1);
        assert_eq!(tile_glow_mask_o1(160), -1);
        assert_eq!(tile_glow_mask_o1(350), 94);
        assert_eq!(tile_glow_mask_o1(537), 262);
        assert_eq!(tile_glow_mask_o1(725), 371);
        assert_eq!(tile_glow_mask_o1(9999), -1);
        for kind in 0..=u16::MAX {
            assert_eq!(
                tile_glow_mask_o1(kind),
                tr_core::glowmask::tile_glow_mask(kind),
                "kind {kind}"
            );
        }
        let src = include_str!("tiles.rs").replace("\r\n", "\n");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        assert!(body.contains("let glow_mask_id = tile_glow_mask_o1(tile.kind);"));
        assert!(body.contains("if active && glow_mask_id != -1 {"));
        assert!(!body.contains("tr_core::glowmask::tile_glow_mask(tile.kind)"));
        assert!(!body.contains("tile_glow_mask::glow_mask_id(tile.kind)"));
    }

    /// C0955 — `tile_draw_layer_solid(kind)` is evaluated once per cell per
    /// pass in `draw_tiles` and reused for the layer guard, the legacy-point
    /// test and the liquid-behind probe; the narrowed guard agrees with the
    /// original `cell_skipped_by_layer` on every filter.
    #[test]
    fn a5_c0955_layer_solid_hoisted_once_per_cell() {
        let src = include_str!("tiles.rs").replace("\r\n", "\n");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        assert_eq!(
            body.matches("tile_draw_layer_solid(").count(),
            1,
            "one layer lookup per cell per pass"
        );
        assert!(body.contains("let layer_solid = tile_draw_layer_solid(tile.kind);"));
        let lookup = body.find("let layer_solid = tile_draw_layer_solid(tile.kind);").unwrap();
        let guard = body
            .find("if cell_skipped_by_layer_solid(tile_filter, layer_solid, active, pass_solid) {")
            .unwrap();
        assert!(lookup < guard, "the lookup precedes the layer guard");
        assert!(body.contains("&& tile_filter.keeps_layer(layer_solid, active)"));
        assert!(body.contains("if active && layer_solid {"));
        assert!(!body.contains("tile_filter.keeps(tile.kind, active)"));

        for filter in [
            TileFilter::All,
            TileFilter::Solid,
            TileFilter::NonSolid,
            TileFilter::Wall,
            TileFilter::ScreenExtras,
            TileFilter::Screen,
            TileFilter::ScreenBehindNonSolid,
        ] {
            for kind in [0u16, 4, 11, 78, 192, 470, 711] {
                for active in [false, true] {
                    for pass_solid in [false, true] {
                        assert_eq!(
                            cell_skipped_by_layer_solid(
                                filter,
                                tile_draw_layer_solid(kind),
                                active,
                                pass_solid
                            ),
                            cell_skipped_by_layer(filter, kind, active, pass_solid),
                            "filter {filter:?} kind {kind} active {active} pass {pass_solid}"
                        );
                    }
                }
            }
        }
    }

    /// C0956 — the `WorldGen.SolidTile(x, y - 1)` probe feeding
    /// `GetTileDrawData` runs only for torches (kind 4), matching C#'s
    /// `case 4`-local probe (`TileDrawing.cs:4729-4736`).
    #[test]
    fn a5_c0956_solid_above_probe_only_for_torches() {
        let src = include_str!("tiles.rs").replace("\r\n", "\n");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        let probe = &body[body
            .find("let (dd, glow) = if active && marker.is_none() && !is_tree {")
            .expect("GetTileDrawData block")..];
        let probe = &probe[..probe
            .find("let mut dd = tr_core::drawdata::draw_data(")
            .expect("draw_data call")];
        let kind4 = probe
            .find("let solid_above = tile.kind == 4")
            .expect("kind-4 guarded solid_above");
        let call = probe
            .find("&& crate::drawdata_cases_a::solid_tile(world, tx, ty - 1);")
            .expect("short-circuited solid_tile probe");
        assert!(kind4 < call, "solid_tile only runs when kind == 4");
        assert!(
            !probe.contains("let solid_above = crate::drawdata_cases_a::solid_tile"),
            "no unconditional world probe before draw_data"
        );
    }

    /// C0957 — the plant frame fitting reads sheet dimensions from the
    /// pre-resolved `tile_rects` cache instead of hashing the sheet name
    /// through `Atlas::sheet` per grass/plant cell.
    #[test]
    fn a5_c0957_plant_frame_uses_cached_tile_rect() {
        let src = include_str!("tiles.rs").replace("\r\n", "\n");
        let rtf = &src[src.find("pub(crate) fn resolve_tile_frame(").unwrap()..];
        let rtf = &rtf[..rtf.find("fn shroom_cap_frame(").unwrap()];
        assert!(
            !rtf.contains(".sheet("),
            "resolve_tile_frame must not hash sheet names per cell"
        );
        assert!(
            rtf.contains(".tile_rects"),
            "plant fitting reads the cached sheet rect"
        );
        let rects = rtf.find(".tile_rects").expect("tile_rects use");
        let atlas = rtf.find("let frame = atlas.and_then(|a| {").expect("frame lookup");
        assert!(rects < atlas);
    }

    /// C0958 — the Rainbow Boulder (711) aura applies XNA `Color * 0.3f`
    /// byte truncation to the already-quantised `Main.hslToRgb` channels:
    /// `(byte)(b * 0.3f) / 255`.
    #[test]
    fn a5_c0958_boulder_aura_truncates_scaled_byte() {
        let c = boulder_aura_color([5.0 / 255.0, 255.0 / 255.0, 2.0 / 255.0]);
        let expect = [1.0f32 / 255.0, 76.0 / 255.0, 0.0 / 255.0, 0.0];
        for i in 0..4 {
            assert!((c[i] - expect[i]).abs() < 1e-7, "channel {i}: {c:?}");
        }
        let c = boulder_aura_color([84.0 / 255.0, 0.0, 5.0 / 255.0]);
        assert!((c[0] - 25.0 / 255.0).abs() < 1e-7, "84 * 0.3 = 25.2 -> 25");
        assert_eq!(c[1], 0.0);
        assert!((c[2] - 1.0 / 255.0).abs() < 1e-7, "5 * 0.3 = 1.5 -> 1");
        assert_eq!(c[3], 0.0, "alpha stays 0");
    }
}
