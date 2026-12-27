//! S1-G-1e — the special-tile slice: `DrawSpecialTilesLegacy`
//! (`TileDrawing.cs:8047-8183`), the chest frame offsets
//! (`CacheSpecialDraws_Part2`, `TileDrawing.cs:4319-4392`, +0/38/76) and the
//! platform slope side-fills (`DrawBasicTile`, `TileDrawing.cs:1535-1564`,
//! glow arm `:1385-1418`).
//!
//! **WIRED.** The platform slope side-fills are WIRED: `render/tiles.rs`'s
//! cell dispatch calls [`platform_side_fill`] + [`push_platform_side_fill`]
//! in the `TileID.Sets.Platforms && slope > 0` arm of `DrawBasicTile`, BEFORE
//! the generic `push_slope` column path (the C# returns early, `:1564`); the
//! glow-arm twin fill (`:1385-1418`) lives in `render/tile_glow.rs`. The
//! chest frame offsets MOVED to `tr_render::chest_frames` and were WIRED —
//! `render/tiles.rs::draw_tiles` applies them after the drawdata dispatch,
//! keyed on `chest::find_chest` over the anchor with the per-draw
//! `_chestPositions` cache (`TileDrawing.cs:4319-4354`). The legacy special
//! pass [`draw_legacy_specials`] is called from `render/tiles.rs::draw_tiles`
//! at the tail of every `Draw(solidLayer)` (`TileDrawing.cs:741`) and draws
//! the 237 sun orb ([`draw_sun_orb`]) / 620 butterfly cage
//! ([`draw_butterfly_cage_uv`]) from the `CacheSpecialDraws_Part1`
//! legacy-point collection (`:4280-4287`, `render/special_points.rs`).
//!
//! Deferrals (recorded in docs/ANALYSIS.md "S1-G-1e special tiles"):
//! * The tile-entity arms (395 item frame, 520 food platter, 471 weapons
//!   rack TE lookup) live in `render/te_furniture.rs` (wired from
//!   `app/frame/draw.rs`) — only the 334 weapon-rack DISPLAY decode maths is
//!   ported here. The legacy 334 arm in [`draw_legacy_specials`] is
//!   UNREACHABLE / TEST-ONLY parity code: no registration path (C#
//!   `AddSpecialLegacyPoint` in `CacheSpecialDraws_Part1`,
//!   `TileDrawing.cs:4280-4287`, or the port's `special_points::legacy_point`)
//!   ever registers a 334 point. Its item draw is also a PARTIAL port and must
//!   not be mistaken for a complete one: it omits the
//!   `Main.itemAnimations[type]` animated source rect (`:8085`), the
//!   `Item.Prefix(frameX2)` stat/colour effects (`:8082`) and the
//!   `item.color != default(Color)` second pass with `item.GetColor(color)`
//!   (`:8101-8104`).
//! * The butterfly cage frame input rides `Main.butterflyCageFrame[8, f]`,
//!   animated by `AnimateTiles_CritterCages` — the S1-F-9b deferred animator
//!   half; the caller passes the frame row until that lands.
//! * The `TileBatch.SetLayer(Layer_BehindTiles, 0)` (`TileDrawing.cs:1546`
//!   slope 1 / `:1556` slope 2; glow arm stack 1 `:1402`/`:1416`) is armed by
//!   [`push_platform_side_fill`] through [`platform_side_fill_layer`], and
//!   `render/tile_glow.rs` arms the glow twin's stack 1. [`draw_legacy_specials`]
//!   arms `SetLayer(0u, 0)` per legacy point (`:8062`) on the restarted batch
//!   (`RestartLayeredBatch`, `:8053` = `r.end_tile_batch()` in `render/tiles.rs`).

use tr_core::tiledata::{SET_BLOCKS_STAIRS, SET_PLATFORMS, TILE_SOLID};
use tr_render::SpriteRenderer;

// ---------------------------------------------------------------------------
// XNA byte maths (the G-3 verifier finding: TWO-step truncations)
// ---------------------------------------------------------------------------

/// XNA `Color.MultiplyRGBA` (`Utils.cs:2108-2112`) — per-channel
/// `(byte)((float)(a * b) / 255f)`, i.e. a truncating divide by 255 on the raw
/// bytes (NOT `>> 8`: `127 * 255` gives 127, not 126). The first of the two
/// truncation steps; the float scale ([`xna_scale_color`]) is the second.
/// `a * b <= 65025` is exact in `f32` and the fractional part of `x / 255` is
/// at least `1/255`, far above the `f32` rounding error, so the integer divide
/// reproduces the C# float truncation for every byte pair.
pub(crate) fn xna_multiply_rgba(a: [u8; 4], b: [u8; 4]) -> [u8; 4] {
    let m = |x: u8, y: u8| ((x as u32 * y as u32) / 255) as u8;
    [m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2]), m(a[3], b[3])]
}

/// XNA `Color operator*(Color, float)` — `(int)(channel * scale)` per
/// channel, truncation toward zero (the second truncation step), handed to
/// the `Color(int, int, int, int)` constructor which clamps each channel to
/// `0..=255` (`MathHelper.Clamp`), so a negative fade paints transparent
/// black instead of wrapping the byte.
pub(crate) fn xna_scale_color(c: [u8; 4], scale: f32) -> [u8; 4] {
    let s = |x: u8| ((x as f32 * scale) as i32).clamp(0, 255) as u8;
    [s(c[0]), s(c[1]), s(c[2]), s(c[3])]
}

// ---------------------------------------------------------------------------
// Chest frames — CacheSpecialDraws_Part2 (TileDrawing.cs:4319-4392)
// ---------------------------------------------------------------------------
//
// W4-d58 (R2 chest slice): the frame-selection maths MOVED to
// `tr_render::chest_frames` — the canonical `pub fn chest_frame_adjust`
// (`fn chest_frame_adjust` in the S1-G-1e row) plus `chest_anchor` and
// `ChestFrameAdjust` — and is WIRED; the tr-core chest_draw_rewrite dup was
// deleted at W4-f16 (keep-one: NO second frame selector is ported here).
// `render/tiles.rs::draw_tiles` applies
// it after the drawdata dispatch (the C# `:993` position), keyed on
// `chest::find_chest` over the anchor with the per-draw `_chestPositions`
// cache. The i43 sim-side lid animator (`chest::update_chest_frames`) feeds
// `WorldChest.frame`; the draw side reads it without RNG.

// ---------------------------------------------------------------------------
// Platform slope side-fills — DrawBasicTile (TileDrawing.cs:1527-1564)
// ---------------------------------------------------------------------------

/// The neighbour-cell facts the side-fill gates read. `invisible` is
/// `Tile.invisibleBlock()` (`Tile.cs:528-531`, `bTileHeader3 & 0x20`); the
/// port carries it in the world extras byte (`World::invisible_block`,
/// `world.rs`), so [`FillNeighbor::from_world`] reads the real bit —
/// [`FillNeighbor::from_tile`] keeps `false` for callers without the world.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct FillNeighbor {
    pub active: bool,
    pub kind: u16,
    pub slope: u8,
    pub half_brick: bool,
    pub invisible: bool,
}

impl FillNeighbor {
    /// Snapshot a world tile; the invisible bit reads `false` (no world
    /// handle — use [`FillNeighbor::from_world`] at the draw seam).
    pub(crate) fn from_tile(t: &tr_core::tile::Tile) -> Self {
        Self {
            active: t.active(),
            kind: t.kind,
            slope: t.slope(),
            half_brick: t.half_brick(),
            invisible: false,
        }
    }

    /// Snapshot the tile at `(x, y)` WITH the Echo-coating bit
    /// (`Tile.invisibleBlock()` via `World::invisible_block`). An
    /// out-of-world cell reads the default (inactive) tile — the C#
    /// `Main.tile[x, y]` outside the draw area never reaches the gates.
    pub(crate) fn from_world(world: &tr_core::world::World, x: i32, y: i32) -> Self {
        match world.tile(x, y) {
            Some(t) => Self {
                invisible: world.invisible_block(x, y),
                ..Self::from_tile(t)
            },
            None => Self::default(),
        }
    }
}

/// `Tile.blockType()` (`Tile.cs:202-214`): half brick → 1, slope n → n+1,
/// full block → 0.
fn block_type(half_brick: bool, slope: u8) -> u8 {
    if half_brick {
        return 1;
    }
    if slope > 0 {
        return slope + 1;
    }
    0
}

/// The side-fill draw decision: a 16×16 sprite one cell BELOW the platform
/// (`normalTilePosition + (0, 16)`), on the behind-tiles layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PlatformSideFill {
    /// The source rect: `(198|324|162|306, drawData.tileFrameY, 16, 16)`
    /// (`TileDrawing.cs:1547-1551` / `:1557-1561`). The glow arm
    /// (`:1393-1401` / `:1407-1415`) reuses the SAME X pick on the glow
    /// rect, keeping the glow rect's Y/size.
    pub src: [i32; 4],
    /// `SetLayer(Layer_BehindTiles, 0)` (`:1546`/`:1556`; glow arm stack 1,
    /// `:1402`/`:1416`) — [`platform_side_fill_layer`] turns this decision
    /// into the `(layer, stack)` pair that [`push_platform_side_fill`] arms
    /// before its push.
    pub behind_tiles: bool,
}

/// `DrawBasicTile`'s platform-slope arm (`TileDrawing.cs:1535-1564`).
/// `below`/`left_below`/`right_below` are `Main.tile[tileX, tileY+1]`,
/// `[tileX-1, tileY+1]`, `[tileX+1, tileY+1]` (`:1539-1541`). The caller
/// draws the platform's normal rect FIRST (`:1543`) and returns early
/// (`:1564`) — the generic slope-column path never runs for platforms.
pub(crate) fn platform_side_fill(
    slope: u8,
    frame_y: i16,
    below: &FillNeighbor,
    left_below: &FillNeighbor,
    right_below: &FillNeighbor,
    show_invisible_blocks: bool,
) -> Option<PlatformSideFill> {
    // The `(!tile.active() || … || !BlocksStairs[tile.type])` tail shared
    // by both arms (`:1544` / `:1554`), with the per-arm blockType veto.
    let below_allows = |veto_block_type: u8| {
        !below.active
            || (!show_invisible_blocks && below.invisible)
            || (block_type(below.half_brick, below.slope) != 0
                && block_type(below.half_brick, below.slope) != veto_block_type)
            || !SET_BLOCKS_STAIRS.has(below.kind)
    };
    if slope == 1
        && right_below.active
        && (show_invisible_blocks || !right_below.invisible)
        && TILE_SOLID.has(right_below.kind)
        && right_below.slope != 2
        && !right_below.half_brick
        && below_allows(5)
    {
        // TileDrawing.cs:1547-1551 — an unsloped platform neighbour uses
        // the platform-specific fill column 324, else 198.
        let x = if SET_PLATFORMS.has(right_below.kind) && right_below.slope == 0 {
            324
        } else {
            198
        };
        return Some(PlatformSideFill {
            src: [x, frame_y as i32, 16, 16],
            behind_tiles: true,
        });
    }
    if slope == 2
        && left_below.active
        && (show_invisible_blocks || !left_below.invisible)
        && TILE_SOLID.has(left_below.kind)
        && left_below.slope != 1
        && !left_below.half_brick
        && below_allows(4)
    {
        // TileDrawing.cs:1557-1561
        let x = if SET_PLATFORMS.has(left_below.kind) && left_below.slope == 0 {
            306
        } else {
            162
        };
        return Some(PlatformSideFill {
            src: [x, frame_y as i32, 16, 16],
            behind_tiles: true,
        });
    }
    None
}

/// Draw the side-fill sprite: `normalTilePosition + (0, 16)`, the platform
/// sheet rect from [`PlatformSideFill::src`] (`TileDrawing.cs:1552`/`:1562`).
/// `sheet_uv` maps platform-sheet pixels to atlas UVs (the caller's
/// `Atlas::uv("Tiles_19", …)` equivalent); the tint is `drawData.finalColor`.
/// The C# passes `drawData.tileSpriteEffect` (`:1552`) and the painted
/// `drawTexture`, so the flip and the paint byte ride the push too.
///
/// The C# arms `Main.tileBatch.SetLayer(Layer_BehindTiles, 0)` right before
/// this draw (`:1546`/`:1556`); [`push_platform_side_fill`] arms it through
/// [`platform_side_fill_layer`] (stack 0; the glow twin uses stack 1 in
/// `render/tile_glow.rs`). The first layer of the pass must already be armed
/// (`TileBatchState::set_layer`'s first-layer-after-sprites assert,
/// `TileBatch.cs:246-250`), as `render/tiles.rs` does per active cell.
pub(crate) fn push_platform_side_fill(
    r: &mut SpriteRenderer,
    sheet_uv: impl Fn(f32, f32, f32, f32) -> Option<[f32; 4]>,
    pos: [f32; 2],
    fill: &PlatformSideFill,
    color: [f32; 4],
    flip: bool,
    paint: u8,
) -> u32 {
    let [sx, sy, sw, sh] = fill.src;
    if let Some(uv) = sheet_uv(sx as f32, sy as f32, sw as f32, sh as f32) {
        // C# arms `Main.tileBatch.SetLayer(Layer_BehindTiles, 0)` right
        // before the side-fill draw (`TileDrawing.cs:1546`/`:1556`,
        // stack 1 on the glow twins `:1402`/`:1416`).
        if let Some((layer, stack)) = platform_side_fill_layer(fill, 0) {
            r.set_tile_layer(layer, stack);
        }
        r.push_sprite_paint(
            [pos[0], pos[1] + 16.0],
            [sw as f32, sh as f32],
            crate::render::entities::flip_uv(uv, flip),
            color,
            0.0,
            paint,
        );
        return 1;
    }
    0
}

/// The `TileBatch.SetLayer` decision for a side-fill quad: C# arms
/// `Layer_BehindTiles` for BOTH slope arms (`TileDrawing.cs:1546` slope 1,
/// `:1556` slope 2, stack 0; the glow arm's twin fill uses stack 1 at
/// `:1402`/`:1416`). Returns `Some((tr_render::batch::LAYER_BEHIND_TILES,
/// stack))` when [`PlatformSideFill::behind_tiles`] is set — `None` leaves
/// the quad on the current layer.
///
/// The layer is one-shot: `SpriteRenderer::set_tile_layer` →
/// `TileBatchState::set_layer` arms the next world push, and the
/// first-layer-after-sprites guard (`TileBatch.cs:246-250`) is satisfied
/// because `render/tiles.rs` arms every active cell's layer before its
/// draws. Consumed by [`push_platform_side_fill`] (stack 0); the glow twin
/// uses stack 1 directly in `render/tile_glow.rs`.
pub(crate) fn platform_side_fill_layer(fill: &PlatformSideFill, stack: u8) -> Option<(u32, u8)> {
    fill.behind_tiles
        .then_some((tr_render::batch::LAYER_BEHIND_TILES, stack))
}

// ---------------------------------------------------------------------------
// DrawSpecialTilesLegacy (TileDrawing.cs:8047-8183)
// ---------------------------------------------------------------------------

/// The 237 arm (`TileDrawing.cs:8063-8066`): the Lihzahrd sun orb, drawn
/// from the tile at `(x*16 + 8, y*16 - 36)` rotating about the texture
/// centre with `Main.sunCircle`, tinted
/// `Color(mouseTextColor, mouseTextColor, mouseTextColor, 0)`.
/// `uv`/`size` are the full `TextureAssets.SunOrb` texture (the caller's
/// decode); the origin is the INTEGER `Width()/2, Height()/2` (`:8065`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_sun_orb(
    r: &mut SpriteRenderer,
    uv: [f32; 4],
    size: [f32; 2],
    screen_pos: [f32; 2],
    off: [f32; 2],
    tx: i32,
    ty: i32,
    mouse_text_color: u8,
    sun_circle: f32,
) {
    // TileDrawing.cs:8065 — the anchor position and centre origin. The camera
    // enters as `(int)screenPosition.X/Y` (`:8065`), truncation toward zero —
    // the raw float would shift the orb by up to 1 px at fractional scroll.
    let pos = [
        (tx * 16) as f32 - screen_pos[0] as i32 as f32 + 8.0 + off[0],
        (ty * 16) as f32 - screen_pos[1] as i32 as f32 - 36.0 + off[1],
    ];
    let origin = [(size[0] as i32 / 2) as f32, (size[1] as i32 / 2) as f32];
    let c = mouse_text_color as f32 / 255.0;
    // The C# draws with the origin at `pos`: the unrotated top-left is
    // `pos - origin` (scale 1).
    r.push_sprite_origin_rot(
        [pos[0] - origin[0], pos[1] - origin[1]],
        size,
        uv,
        [c, c, c, 0.0],
        sun_circle,
        origin,
    );
}

/// `GetWaterAnimalCageFrame` (`TileDrawing.cs:6651-6656`):
/// `(x - frameX/18)/2 * ((y - frameY/18)/3) % Main.cageFrames` — C# integer
/// division truncates toward zero, `Main.cageFrames = 25`
/// (`Main.cs:66901`, the port's `tile_light::CAGE_FRAMES`).
pub(crate) fn water_animal_cage_frame(x: i32, y: i32, frame_x: i16, frame_y: i16) -> i32 {
    let num = x - frame_x as i32 / 18;
    let num2 = y - frame_y as i32 / 18;
    (num / 2 * (num2 / 3)) % tr_core::tile_light::CAGE_FRAMES as i32
}

/// The 620 arm's halo tint (`TileDrawing.cs:8173-8175`):
/// `new Color(127,127,127,0).MultiplyRGBA(hslToRgb((t + j/6) % 1, 1, 0.5))`,
/// then `*= 1f - num12 * 0.5f` with `num12 = 1` (`:8167`) → `* 0.5`, then
/// `A = 0`. TWO truncation steps: the `/255` byte multiply
/// ([`xna_multiply_rgba`]), then the `(int)(byte * 0.5)` float scale.
pub(crate) fn cage_halo_color(j: u32, global_time_wrapped_hourly: f32) -> [f32; 4] {
    let hsl = tr_core::tile_light::hsl_to_rgb(
        (global_time_wrapped_hourly + j as f32 / 6.0) % 1.0,
        1.0,
        0.5,
    );
    // The palette returns exact `byte / 255.0` floats; `round` recovers the
    // byte without the f32 divide/multiply round-trip landing a hair below
    // the integer (a plain `as i32` could truncate 126.0 - 3e-5 to 125).
    let hsl_bytes = [
        (hsl[0] * 255.0).round() as u8,
        (hsl[1] * 255.0).round() as u8,
        (hsl[2] * 255.0).round() as u8,
        255,
    ];
    let multiplied = xna_multiply_rgba([127, 127, 127, 0], hsl_bytes);
    let mut scaled = xna_scale_color(multiplied, 0.5);
    scaled[3] = 0; // `color5.A = 0` (TileDrawing.cs:8175)
    [
        scaled[0] as f32 / 255.0,
        scaled[1] as f32 / 255.0,
        scaled[2] as f32 / 255.0,
        0.0,
    ]
}

/// The 620 arm (`TileDrawing.cs:8158-8181`): the butterfly critter cage.
/// `Extra[202]` sheet, source `(0, 34 * butterflyCageFrame[8, f], 32, 32)`,
/// base position `(x*16, y*16 + 2) + off`; a white base draw, six HSL halo
/// copies on a radius-4 ring (`(2*num10 + 2)`, `num10 = 1`), then a
/// `Color(255,255,255,0) * 0.1f` overlay. `cage_frame` is the animated
/// `Main.butterflyCageFrame[8, waterAnimalCageFrame]` row — the
/// `AnimateTiles_CritterCages` half deferred by S1-F-9b; the caller passes
/// it. `sheet_uv` maps `Extra[202]` pixels to atlas UVs. The C#'s
/// `Main.critterCage = true` proximity flag (`:8162`) gates the deferred
/// cage animator — it rides the wiring step with the animator itself.
#[allow(clippy::too_many_arguments)]
#[allow(dead_code)] // frame-resolving convenience form; the wired path calls draw_butterfly_cage_uv.
pub(crate) fn draw_butterfly_cage(
    r: &mut SpriteRenderer,
    sheet_uv: impl Fn(f32, f32, f32, f32) -> Option<[f32; 4]>,
    screen_pos: [f32; 2],
    off: [f32; 2],
    tx: i32,
    ty: i32,
    cage_frame: i32,
    global_time_wrapped_hourly: f32,
) {
    // TileDrawing.cs:8168-8170 — the base draw's source quad.
    let Some(uv) = sheet_uv(0.0, 34.0 * cage_frame as f32, 32.0, 32.0) else {
        return;
    };
    draw_butterfly_cage_uv(r, uv, screen_pos, off, tx, ty, global_time_wrapped_hourly);
}

/// The 334 weapon-rack display decode (`TileDrawing.cs:8067-8079, :8094-8098`):
/// `frameX >= 5000` packs the item — `type = frameX % 5000 - 100`, the
/// style count is the number of 5000 chunks (`num4`, flip at `>= 3`), and
/// the prefix rides the RIGHT neighbour's `frameX`
/// (`< 25000 ? -10000 : -25000`, `:8078-8079`). `None` below the 5000 gate.
///
/// Parity decode only: see [`draw_legacy_specials`] — the 334 legacy arm is
/// unreachable in both engines, and its item draw is a partial port.
pub(crate) fn weapon_rack_decode(frame_x: i16, right_frame_x: i16) -> Option<(i32, i32, bool)> {
    if frame_x < 5000 {
        return None;
    }
    // TileDrawing.cs:8069-8077
    let mut num3 = frame_x as i32;
    let mut num4 = 0;
    let item_type = num3 % 5000 - 100;
    while num3 >= 5000 {
        num4 += 1;
        num3 -= 5000;
    }
    // TileDrawing.cs:8078-8079
    let r = right_frame_x as i32;
    let prefix = if r < 25000 { r - 10000 } else { r - 25000 };
    // TileDrawing.cs:8094-8098
    Some((item_type, prefix, num4 >= 3))
}

/// The 334 arm's 40 px display clamp (`TileDrawing.cs:8088-8093`):
/// `scale = 1`, shrunk to `40/max-dimension` when the source exceeds 40 px
/// (the `width <= height` tie picks the HEIGHT divisor), then
/// `*= item.scale`.
pub(crate) fn weapon_rack_display_scale(width: i32, height: i32, item_scale: f32) -> f32 {
    let mut num5 = 1.0f32;
    if width > 40 || height > 40 {
        num5 = if width <= height {
            40.0 / height as f32
        } else {
            40.0 / width as f32
        };
    }
    num5 * item_scale
}

/// The 334 arm's item draw (`TileDrawing.cs:8100`): anchored at
/// `(x*16 + 24, y*16 + 8) + off`, origin the INTEGER `(width/2, height/2)`,
/// scaled by [`weapon_rack_display_scale`], flipped on style counts >= 3.
///
/// PARTIAL parity helper (its only caller, [`draw_legacy_specials`], is an
/// UNREACHABLE / TEST-ONLY arm in both engines): the C# also selects the
/// `Main.itemAnimations[item.type].GetFrame(value)` animated source rect
/// (`:8085`), applies `Item.Prefix(frameX2)` (`:8082`) and — when
/// `item.color != default(Color)` — draws a second pass with
/// `item.GetColor(color)` (`:8101-8104`). The port draws ONE pass with the
/// passed `uv`/`color`; `ItemDef` carries neither `item.color` nor an
/// animation frame yet, and the animation needs the `Main.itemAnimations`
/// clock the caller does not pass.
#[allow(clippy::too_many_arguments)]
pub(crate) fn push_weapon_rack_item(
    r: &mut SpriteRenderer,
    uv: [f32; 4],
    size: [f32; 2],
    screen_pos: [f32; 2],
    off: [f32; 2],
    tx: i32,
    ty: i32,
    scale: f32,
    flip: bool,
    color: [f32; 4],
) {
    // TileDrawing.cs:8100 — same `(int)screenPosition` floor on the anchor.
    let pos = [
        (tx * 16) as f32 - screen_pos[0] as i32 as f32 + 24.0 + off[0],
        (ty * 16) as f32 - screen_pos[1] as i32 as f32 + 8.0 + off[1],
    ];
    let origin = [(size[0] as i32 / 2) as f32, (size[1] as i32 / 2) as f32];
    let uv = if flip {
        [uv[2], uv[1], uv[0], uv[3]]
    } else {
        uv
    };
    // TileBatch.Draw with origin + scale: top-left = pos - origin * scale.
    r.push_sprite(
        [pos[0] - origin[0] * scale, pos[1] - origin[1] * scale],
        [size[0] * scale, size[1] * scale],
        uv,
        color,
    );
}

/// [`draw_butterfly_cage`] with the frame's source UV already resolved by the
/// caller (the frame pass resolves `Extra_202`'s `(0, 34*frame, 32, 32)` quad
/// from the atlas once per registered cell).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_butterfly_cage_uv(
    r: &mut SpriteRenderer,
    uv: [f32; 4],
    screen_pos: [f32; 2],
    off: [f32; 2],
    tx: i32,
    ty: i32,
    global_time_wrapped_hourly: f32,
) {
    // TileDrawing.cs:8169 — the anchor floors the camera (`(int)screenPosition`).
    let vector = [
        (tx * 16) as f32 - screen_pos[0] as i32 as f32 + off[0],
        (ty * 16) as f32 - screen_pos[1] as i32 as f32 + 2.0 + off[1],
    ];
    r.push_sprite(vector, [32.0, 32.0], uv, [1.0, 1.0, 1.0, 1.0]);
    // TileDrawing.cs:8171-8179 — the six halo copies. `num11 = 6`,
    // `num12 = 1` → ring radius `2*1 + 2 = 4`; `ToRotationVector2` is
    // `(cos, sin)` (Utils.cs:1665-1668).
    for j in 0..6u32 {
        let angle = j as f32 / 6.0 * (std::f32::consts::PI * 2.0);
        let position2 = [
            vector[0] + angle.cos() * 4.0,
            vector[1] + angle.sin() * 4.0,
        ];
        r.push_sprite(
            position2,
            [32.0, 32.0],
            uv,
            cage_halo_color(j, global_time_wrapped_hourly),
        );
    }
    // TileDrawing.cs:8180 — `new Color(255,255,255,0) * 0.1f` → (25,25,25,0).
    let overlay = xna_scale_color([255, 255, 255, 0], 0.1);
    r.push_sprite(
        vector,
        [32.0, 32.0],
        uv,
        [
            overlay[0] as f32 / 255.0,
            overlay[1] as f32 / 255.0,
            overlay[2] as f32 / 255.0,
            0.0,
        ],
    );
}

/// `DrawSpecialTilesLegacy(screenPosition, offSet)` (`TileDrawing.cs:8047-
/// 8183`) over the `_specialTileX/Y` points the Draw loop registered
/// (`CacheSpecialDraws_Part1`, `:4280-4287`) — the tail of every
/// `Draw(solidLayer)` (`:741`).
///
/// The port's [`SpriteRenderer`] applies the camera transform, so the C#
/// `(int)screenPosition`/`offSet` terms are zero here and every arm's
/// `tx*16` anchor is a world-pixel position.
///
/// The 334 arm stays for parity although NOTHING registers a 334 point — in
/// C# too (`AddSpecialLegacyPoint` is called only for 620/237 above the
/// switch, `TileDrawing.cs:4280-4287`; the modern weapon rack is the TE-471
/// arm), so this legacy display arm is UNREACHABLE / TEST-ONLY in vanilla as
/// well. The same holds in the port (`special_points::legacy_point` matches
/// 620/237 only), and the arm is a PARTIAL port: the `itemAnimations` frame
/// selection (`:8085`), `Prefix(frameX2)` (`:8082`) and the `item.color`
/// second pass (`:8101-8104`) are omitted (see [`push_weapon_rack_item`]).
/// Do not treat it as a complete port.
///
/// A07-0228 / `TileDrawing.cs:8065` + `TileDrawingBase.cs:28-30`: the 237
/// sun orb goes through Deferred `Main.spriteBatch`, flushed at
/// `TileDrawingBase.End` AFTER `Main.tileBatch.End`, so it always lands
/// after every tileBatch quad of this legacy pass (the 620 cage, `:8170`).
/// The orb pushes are therefore deferred past this pass's
/// [`SpriteRenderer::end_tile_batch`] (next epoch, unlayered) instead of
/// sharing the layer-0 texture-ordinal sort key with the cage.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_legacy_specials(
    r: &mut SpriteRenderer,
    world: &tr_core::World,
    atlas: Option<&tr_render::Atlas>,
    lookups: &crate::assets::Lookups,
    light: &tr_core::lighting::LightMap,
    style: &tr_core::lighting::LightStyle,
    anim_time: f32,
    points: &[(i32, i32)],
    mouse_text_color: u8,
    sun_circle: f32,
    global_time_wrapped_hourly: f32,
    butterfly_frame: impl Fn(i32, i32) -> i32,
) {
    // `if (_specialTilesCount == 0) return;` (`:8049-8052`).
    if points.is_empty() {
        return;
    }
    let Some(atlas) = atlas else {
        return;
    };
    // A07-0228: 237 points are collected here and pushed after the legacy
    // `TileBatch` pass closes (below), like the C# Deferred spriteBatch.
    let mut sun_orbs: Vec<(i32, i32)> = Vec::new();
    for &(tx, ty) in points {
        let Some(tile) = world.tile(tx, ty) else {
            continue;
        };
        // `Main.tileBatch.SetLayer(0u, 0)` (`TileDrawing.cs:8062`) — each
        // legacy point arms layer 0 / stack 0 (the restarted batch, `:8053`).
        r.set_tile_layer(0, 0);
        // `if (type == 237)` (`:8063-8066`) — the Lihzahrd sun orb.
        // `Main.spriteBatch.Draw` at `:8065` is Deferred and flushed after
        // `Main.tileBatch.End` (`TileDrawingBase.cs:28-30`), so the push is
        // deferred past `r.end_tile_batch()` below (A07-0228).
        if tile.kind == 237 {
            sun_orbs.push((tx, ty));
        }
        // `if (type == 334 && frameX >= 5000)` (`:8067-8105`) — the legacy
        // weapon-rack display. UNREACHABLE / TEST-ONLY: no registration path
        // in C# (`AddSpecialLegacyPoint` only for 620/237, `:4280-4287`) or
        // in the port (`special_points::legacy_point`), and a PARTIAL port:
        // `itemAnimations` frame (`:8085`), `Prefix(frameX2)` (`:8082`) and
        // the `item.color != default(Color)` second pass (`:8101-8104`) are
        // omitted. `netDefaults(itemType)` sets the display scale
        // (`item.scale` = the type default); `_prefix` is decoded for parity
        // only (its stat/colour effects ride the deferred prefix wiring).
        if tile.kind == 334 && tile.frame_x >= 5000 {
            let right_frame_x = world.tile(tx + 1, ty).map_or(0, |t| t.frame_x);
            if let Some((item_type, _prefix, flip)) = weapon_rack_decode(tile.frame_x, right_frame_x)
            {
                // `item.netDefaults(num5)` with `num5 = frameX % 5000 - 100`:
                // a non-positive decode is air, which draws nothing.
                let item_kind = (item_type > 0).then(|| item_type.min(u16::MAX as i32) as u16);
                if let Some((uv, w, h)) = item_kind.and_then(|k| lookups.item_icon(k)) {
                    let def_scale = crate::itemdata::ITEMS
                        .get(item_kind.unwrap_or(0) as usize)
                        .map_or(1.0, |d| d.scale);
                    let scale = weapon_rack_display_scale(w as i32, h as i32, def_scale);
                    // `Color color = Lighting.GetColor(num, num2)` (`:8099`):
                    // the raw sample scaled by GlobalBrightness (`style.shade`,
                    // A07-0230) instead of the bare `light.get`.
                    let c = style.shade(light.get(tx, ty), tx, ty, anim_time);
                    push_weapon_rack_item(
                        r,
                        uv,
                        [w, h],
                        [0.0, 0.0],
                        [0.0, 0.0],
                        tx,
                        ty,
                        scale,
                        flip,
                        [c[0], c[1], c[2], 1.0],
                    );
                }
            }
        }
        // `if (type == 620)` (`:8158-8181`) — the butterfly critter cage.
        if tile.kind == 620 && atlas.sheet("Extra_202").is_some() {
            let water_frame = water_animal_cage_frame(tx, ty, tile.frame_x, tile.frame_y);
            // `Main.butterflyCageFrame[8, waterAnimalCageFrame]` (`:8165`).
            let cage_frame = butterfly_frame(8, water_frame);
            if let Some(uv) = r.uv(
                "Extra_202",
                0.0,
                34.0 * cage_frame as f32,
                32.0,
                32.0,
            ) {
                draw_butterfly_cage_uv(
                    r,
                    uv,
                    [0.0, 0.0],
                    [0.0, 0.0],
                    tx,
                    ty,
                    global_time_wrapped_hourly,
                );
            }
        }
    }
    // Close the restarted legacy batch (`RestartLayeredBatch` at `:8053`;
    // the C# closes it with the later `TileBatch.End`) so the world pushes
    // that follow stay unlayered in their own pass epoch.
    r.end_tile_batch();
    // A07-0228: the `Main.spriteBatch` flush half (`TileDrawingBase.cs:28-30`)
    // — the 237 orbs land unlayered in the bumped pass epoch, after every
    // tileBatch quad of this legacy pass (the 620 cage) and before the
    // trailing world sprites in push order.
    for (tx, ty) in sun_orbs {
        if let Some(rect) = atlas.sheet("SunOrb") {
            let size = [rect.width as f32, rect.height as f32];
            if let Some(uv) = r.uv("SunOrb", 0.0, 0.0, size[0], size[1]) {
                draw_sun_orb(
                    r,
                    uv,
                    size,
                    [0.0, 0.0],
                    [0.0, 0.0],
                    tx,
                    ty,
                    mouse_text_color,
                    sun_circle,
                );
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Tests-as-code (written, NOT run — code-only mode)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    // -- XNA byte maths ------------------------------------------------------

    #[test]
    fn xna_multiply_truncates_by_255() {
        // `(int)(127 * 255 / 255f)` = 127 (Utils.cs:2110 — NOT the `>> 8` 126);
        // `(int)(127 * 128 / 255f)` = 63.75 truncated to 63.
        assert_eq!(xna_multiply_rgba([127, 127, 127, 0], [255, 0, 128, 255]), [127, 0, 63, 0]);
    }

    #[test]
    fn xna_scale_truncates_toward_zero() {
        // (int)(126 * 0.5) = 63; (int)(255 * 0.1) = 25 (25.5 truncates).
        assert_eq!(xna_scale_color([126, 255, 1, 0], 0.5), [63, 127, 0, 0]);
        assert_eq!(xna_scale_color([255, 255, 255, 0], 0.1), [25, 25, 25, 0]);
    }

    #[test]
    fn cage_halo_is_the_two_step_truncation() {
        // hue 0 → hsl bytes (255, 0, 0): 127*255/255 = 127, (int)(127*0.5)
        // = 63; alpha forced 0. One combined float multiply would give
        // 127*0.5 = 63.5 → a different byte after quantisation.
        let c = cage_halo_color(0, 0.0);
        assert_eq!(c, [63.0 / 255.0, 0.0, 0.0, 0.0]);
    }

    // -- chest frames --------------------------------------------------------
    // W4-d58: the chest_frame_adjust/chest_anchor witnesses moved with the
    // functions into `tr_render::chest_frames::tests` (keep-one).

    // -- platform side-fills ---------------------------------------------------

    fn solid(kind: u16) -> FillNeighbor {
        FillNeighbor { active: true, kind, slope: 0, half_brick: false, invisible: false }
    }

    #[test]
    fn slope1_fills_from_198_when_the_right_below_is_solid() {
        // TileDrawing.cs:1544, :1547-1552 — stone (kind 1) below-right.
        let f = platform_side_fill(1, 0, &FillNeighbor::default(), &FillNeighbor::default(), &solid(1), false);
        assert_eq!(f, Some(PlatformSideFill { src: [198, 0, 16, 16], behind_tiles: true }));
    }

    #[test]
    fn slope1_fills_from_324_for_an_unsloped_platform() {
        // TileDrawing.cs:1548-1551 — platform kind 19, slope 0.
        let f = platform_side_fill(1, 18, &FillNeighbor::default(), &FillNeighbor::default(), &solid(19), false);
        assert_eq!(f.unwrap().src, [324, 18, 16, 16]);
        // A SLOPED platform neighbour keeps the generic 198 column.
        let mut sloped = solid(19);
        sloped.slope = 1;
        let f2 = platform_side_fill(1, 0, &FillNeighbor::default(), &FillNeighbor::default(), &sloped, false);
        assert_eq!(f2.unwrap().src[0], 198);
    }

    #[test]
    fn slope2_fills_from_162_and_306() {
        // TileDrawing.cs:1554, :1557-1562 — the mirror arm.
        let f = platform_side_fill(2, 0, &FillNeighbor::default(), &solid(1), &FillNeighbor::default(), false);
        assert_eq!(f.unwrap().src, [162, 0, 16, 16]);
        let f2 = platform_side_fill(2, 0, &FillNeighbor::default(), &solid(19), &FillNeighbor::default(), false);
        assert_eq!(f2.unwrap().src[0], 306);
    }

    #[test]
    fn the_opposite_slope_and_half_brick_neighbours_veto() {
        // slope 1 refuses a slope-2 right neighbour (:1544 `slope() != 2`).
        let mut n = solid(1);
        n.slope = 2;
        assert!(platform_side_fill(1, 0, &FillNeighbor::default(), &FillNeighbor::default(), &n, false).is_none());
        // …and a half brick.
        let mut h = solid(1);
        h.half_brick = true;
        assert!(platform_side_fill(1, 0, &FillNeighbor::default(), &FillNeighbor::default(), &h, false).is_none());
        // slope 2 refuses slope 1 (:1554).
        let mut m = solid(1);
        m.slope = 1;
        assert!(platform_side_fill(2, 0, &FillNeighbor::default(), &m, &FillNeighbor::default(), false).is_none());
    }

    #[test]
    fn a_stair_blocking_full_block_below_vetoes_the_fill() {
        // Closed tall gate (386, BlocksStairs) directly below, full block
        // (blockType 0) → the tail's last clause fails (:1544).
        let below = solid(386);
        assert!(platform_side_fill(1, 0, &below, &FillNeighbor::default(), &solid(1), false).is_none());
        // The same gate sloped (blockType != 0/5) allows the fill.
        let mut sloped_gate = solid(386);
        sloped_gate.slope = 1; // blockType 2
        assert!(platform_side_fill(1, 0, &sloped_gate, &FillNeighbor::default(), &solid(1), false).is_some());
        // A slope-4 gate (blockType 5) vetoes the slope-1 arm…
        let mut steep = solid(386);
        steep.slope = 4; // blockType 5
        assert!(platform_side_fill(1, 0, &steep, &FillNeighbor::default(), &solid(1), false).is_none());
        // …but not the slope-2 arm (its veto is blockType 4).
        assert!(platform_side_fill(2, 0, &steep, &solid(1), &FillNeighbor::default(), false).is_some());
        // A non-BlocksStairs kind below never vetoes.
        assert!(platform_side_fill(1, 0, &solid(1), &FillNeighbor::default(), &solid(1), false).is_some());
    }

    #[test]
    fn slopes_3_4_and_inactive_neighbours_draw_no_fill() {
        assert!(platform_side_fill(3, 0, &FillNeighbor::default(), &solid(1), &solid(1), false).is_none());
        assert!(platform_side_fill(4, 0, &FillNeighbor::default(), &solid(1), &solid(1), false).is_none());
        let mut inactive = solid(1);
        inactive.active = false;
        assert!(platform_side_fill(1, 0, &FillNeighbor::default(), &FillNeighbor::default(), &inactive, false).is_none());
    }

    #[test]
    fn block_type_matches_tile_cs() {
        // Tile.cs:202-214.
        assert_eq!(block_type(false, 0), 0);
        assert_eq!(block_type(true, 0), 1);
        assert_eq!(block_type(true, 3), 1); // half brick wins
        assert_eq!(block_type(false, 1), 2);
        assert_eq!(block_type(false, 4), 5);
    }

    #[test]
    fn from_world_reads_the_echo_bit_and_defaults_out_of_world() {
        // W4-d59: the draw seam snapshots neighbours WITH the Echo bit
        // (`World::invisible_block`, the extras byte's 0x20).
        let mut w = tr_core::world::World::new("fills".into(), 8, 8);
        let t = w.tile_mut(3, 4).unwrap();
        t.kind = 1;
        t.flags = tr_core::tile::FLAG_ACTIVE;
        t.set_slope(2);
        let n = FillNeighbor::from_world(&w, 3, 4);
        assert!(n.active && n.kind == 1 && n.slope == 2 && !n.invisible);
        w.set_invisible_block(3, 4, true);
        assert!(FillNeighbor::from_world(&w, 3, 4).invisible);
        // from_tile keeps the bit false (no world handle).
        assert!(!FillNeighbor::from_tile(w.tile(3, 4).unwrap()).invisible);
        // Out-of-world: the default inactive tile (the gates never fire).
        let o = FillNeighbor::from_world(&w, -1, 4);
        assert!(!o.active && !o.invisible);
        // The Echo veto: a coated right-below neighbour blocks the slope-1
        // fill unless Echo sight is on (`TileDrawing.cs:1544`).
        let mut rb = solid(1);
        rb.invisible = true;
        assert!(platform_side_fill(1, 0, &FillNeighbor::default(), &FillNeighbor::default(), &rb, false).is_none());
        assert!(platform_side_fill(1, 0, &FillNeighbor::default(), &FillNeighbor::default(), &rb, true).is_some());
        // An Echo-coated stair-blocker BELOW does NOT veto while Echo sight
        // is off: (`!show_invisible_blocks && below.invisible`) satisfies the
        // shared tail (`TileDrawing.cs:1544`), so the fill IS drawn.
        let mut below = solid(386);
        below.invisible = true;
        assert!(platform_side_fill(1, 0, &below, &FillNeighbor::default(), &solid(1), false).is_some());
    }

    // -- DrawSpecialTilesLegacy ----------------------------------------------

    #[test]
    fn water_cage_frame_is_the_truncating_product_mod_25() {
        // TileDrawing.cs:6651-6656: (x - fx/18)/2 * ((y - fy/18)/3) % 25.
        assert_eq!(water_animal_cage_frame(4, 6, 0, 0), 4); // 2 * 2
        assert_eq!(water_animal_cage_frame(10, 20, 18, 36), 24); // 4 * 6
        assert_eq!(water_animal_cage_frame(20, 30, 0, 0), 0); // 10 * 10 = 100 % 25
        // Truncation toward zero on negatives (C# int division).
        assert_eq!(water_animal_cage_frame(-3, 6, 0, 0), -2); // (-3/2)*2 = -1*2
    }

    #[test]
    fn weapon_rack_decode_unpacks_type_prefix_and_flip() {
        // One 5000 chunk: item 1, no flip.
        assert_eq!(weapon_rack_decode(5101, 10005), Some((1, 5, false)));
        // Two chunks: still no flip (num4 >= 3 gates it).
        assert_eq!(weapon_rack_decode(10101, 10000), Some((1, 0, false)));
        // Three chunks: flip.
        assert_eq!(weapon_rack_decode(15101, 25081), Some((1, 81, true)));
        // Below the gate: nothing.
        assert_eq!(weapon_rack_decode(4999, 10000), None);
    }

    #[test]
    fn weapon_rack_scale_clamps_to_40px() {
        // TileDrawing.cs:8088-8093.
        assert_eq!(weapon_rack_display_scale(20, 20, 1.0), 1.0);
        assert_eq!(weapon_rack_display_scale(80, 40, 1.0), 0.5); // width divisor
        assert_eq!(weapon_rack_display_scale(40, 80, 1.0), 0.5); // height divisor
        assert_eq!(weapon_rack_display_scale(60, 60, 1.0), 40.0 / 60.0); // tie → height
        assert_eq!(weapon_rack_display_scale(80, 80, 0.5), 0.25); // *= item.scale
    }

    // F557 c2201 — the `TileBatch.SetLayer(Layer_BehindTiles, 0)` decision
    // for the platform side-fills (`TileDrawing.cs:1546` slope 1, `:1556`
    // slope 2; the glow arm's twin fill uses stack 1 at `:1402`/`:1416`).
    #[test]
    fn f557_platform_side_fill_layer_is_behind_tiles_stack_0() {
        let f1 = platform_side_fill(
            1, 0, &FillNeighbor::default(), &FillNeighbor::default(), &solid(1), false,
        )
        .expect("slope-1 fill");
        let f2 = platform_side_fill(
            2, 0, &FillNeighbor::default(), &solid(1), &FillNeighbor::default(), false,
        )
        .expect("slope-2 fill");
        assert!(f1.behind_tiles && f2.behind_tiles);
        assert_eq!(
            platform_side_fill_layer(&f1, 0),
            Some((tr_render::batch::LAYER_BEHIND_TILES, 0)),
        );
        assert_eq!(platform_side_fill_layer(&f2, 0), Some((1, 0)));
        assert_eq!(platform_side_fill_layer(&f1, 1), Some((1, 1)), "glow arm stack 1");
        let plain = PlatformSideFill { src: [0, 0, 16, 16], behind_tiles: false };
        assert_eq!(platform_side_fill_layer(&plain, 0), None);
    }

    // F557 c2202 — the 334 legacy arm is unreachable parity code: no C#
    // registration path (`CacheSpecialDraws_Part1` calls `AddSpecialLegacyPoint`
    // only for the 620/237 frame tests, `TileDrawing.cs:4280-4287`) and the
    // port's `special_points::legacy_point` matches 620/237 only.
    #[test]
    fn f557_weapon_rack_334_legacy_arm_is_never_registered() {
        assert!(!crate::render::special_points::legacy_point(334, 0, 0));
        assert!(!crate::render::special_points::legacy_point(334, 5000, 0));
        assert!(!crate::render::special_points::legacy_point(334, 5000, 18));
        assert!(crate::render::special_points::legacy_point(620, 0, 0));
        assert!(crate::render::special_points::legacy_point(237, 18, 0));
    }

    /// A07-0228 (`TileDrawing.cs:8065`, `TileDrawingBase.cs:28-30`): the 237
    /// sun orb is a Deferred `Main.spriteBatch` draw flushed after
    /// `Main.tileBatch.End`, so it must be emitted after the legacy pass's
    /// `end_tile_batch()` (the 620 cage is a tileBatch draw, `:8170`).
    #[test]
    fn a07_0228_sun_orb_is_deferred_past_the_legacy_tile_batch() {
        let raw = include_str!("special_tiles.rs");
        let src = raw.replace("\r\n", "\n");
        let body = &src[src.find("pub(crate) fn draw_legacy_specials(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap_or(body.len())];
        let cage = body.find("draw_butterfly_cage_uv(").expect("620 cage push");
        let end = body.find("r.end_tile_batch();").expect("legacy batch close");
        let orb = body.find("draw_sun_orb(").expect("237 sun orb push");
        assert!(cage < end, "the 620 cage stays in the legacy tileBatch");
        assert!(end < orb, "the 237 orb is pushed after end_tile_batch (spriteBatch flush)");
        assert!(body.contains("sun_orbs.push((tx, ty));"));
        // Why the deferral matters: on the same layer 0 the sort key orders
        // by first-use texture ordinal, so an orb seen first (ordinal 0)
        // sorted UNDER a later cage (ordinal 1); the bumped epoch lifts the
        // orb past every layer-0 key of the legacy pass.
        let layer0 = tr_render::batch::layer_stack(0, 0);
        assert!(
            tr_render::batch::sort_key(layer0, 0) < tr_render::batch::sort_key(layer0, 1),
            "same-batch ordering puts the earlier-ordinal sheet first"
        );
        let next_epoch = 1u64 << 48;
        assert!(
            next_epoch > tr_render::batch::sort_key(layer0, u16::MAX as u32),
            "next epoch sorts after every legacy-pass key"
        );
    }

    /// A07-0229: the 334 legacy arm is a documented PARTIAL parity port, and
    /// it is dead in both engines: `AddSpecialLegacyPoint` never receives a
    /// 334 (`TileDrawing.cs:4280-4287`: only the TE-free 620/237 tests), and
    /// the port's `cache_legacy_point` matches 620/237 only. The full port
    /// (itemAnimations frame / Prefix / item.color second pass) stays
    /// skipped as unreachable code; the tint fix rides A07-0230.
    #[test]
    fn a07_0229_weapon_rack_334_legacy_arm_is_unreachable_parity_code() {
        let mut legacy = crate::render::tile_draw_pass::LegacyCaches::default();
        for &fx in &[0i16, 5000, 10000, 15000, 5101] {
            assert!(!crate::render::special_points::legacy_point(334, fx, 0));
            crate::render::special_points::cache_legacy_point(1, 1, 334, fx, 0, &mut legacy);
        }
        assert!(legacy.legacy_points.is_empty(), "334 never enters the legacy list");
        let raw = include_str!("special_tiles.rs");
        let src = raw.replace("\r\n", "\n");
        let doc = &src[..src.find("pub(crate) fn draw_legacy_specials(").unwrap()];
        assert!(doc.contains("UNREACHABLE / TEST-ONLY"));
        assert!(doc.contains("PARTIAL port"));
    }

    /// A07-0230 (`TileDrawing.cs:8099-8100`): the legacy 334 display tint is
    /// `Lighting.GetColor(x, y)` — the raw engine sample × GlobalBrightness —
    /// so the arm must use `style.shade(light.get(...))`, not the bare
    /// `light.get`. Dead parity branch, but the tint now matches.
    #[test]
    fn a07_0230_weapon_rack_legacy_tint_uses_light_style_shade() {
        let raw = include_str!("special_tiles.rs");
        let src = raw.replace("\r\n", "\n");
        let body = &src[src.find("pub(crate) fn draw_legacy_specials(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap_or(body.len())];
        let arm = &body[body.find("if tile.kind == 334 && tile.frame_x >= 5000").unwrap()..];
        let arm = &arm[..arm.find("if tile.kind == 620").unwrap()];
        assert!(arm.contains("let c = style.shade(light.get(tx, ty), tx, ty, anim_time);"));
        assert!(arm.contains("[c[0], c[1], c[2], 1.0],"));
        assert!(!arm.contains("let l = light.get(tx, ty);"));
        // `style.shade` applies GlobalBrightness (1.2): raw 0.5 -> 0.6.
        let style = tr_core::lighting::LightStyle::for_mode(tr_core::lighting::LightMode::Color);
        let c = style.shade([0.5, 0.5, 0.5], 0, 0, 0.0);
        assert!((c[0] - 0.6).abs() < 1e-6, "GlobalBrightness 1.2 applied: {c:?}");
    }
}
