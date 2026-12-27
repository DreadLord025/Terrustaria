//! `TileDrawing.DrawMultiTileVines` / `DrawMultiTileVinesInWind` — the
//! hanging-object bucket (W4-g84 follow-up, the general-roster census). C#
//! never draws these cells through `DrawSingleTile`: the draw-area switch
//! registers the object's top-left cell as a `TileCounterType.MultiTileVine`
//! special point (`TileDrawing.cs:539-604`, the MultiTileVine cases
//! `:554-604`), and `PostDrawTiles` draws the object (`DrawMultiTileVines`
//! `:9016-9075`, the size arm `:9032-9071`; `DrawMultiTileVinesInWind`
//! `:9434-9807`) about its TOP-centre anchor.
//!
//! The roster (the registration census vs the port's prior kind arms):
//! 34 chandeliers, 95/126/444 Chinese lanterns / disco ball / bee hive,
//! 454 pigronata, 42/270/271/572/581/660 hanging bottles + jars, 91 banners,
//! 465/591/592 war-table banner / suspended pots / suspended brazier, and
//! 698 the dead-cells display jar. Before this module every one of them drew
//! through the static-generic raised arm — no wind lean, no platform lift,
//! no jar glow / lid / item-icon specials.
//!
//! The port keeps the fused row-major tile pass, but the walk only RECORDS
//! each cell's transform there (the RNG rolls stay in the walk, stream order
//! unchanged); the recorded cells replay at the
//! `PostDrawTiles(solidLayer: false)` seam (`TileDrawing.cs:426`, the
//! `render/tiles.rs` `deferred_vines` list) with the special pass's per-cell
//! transform — a16-mv1-1. The object's top-left
//! is reconstructed from the frame grid (`col = frameX/18 % sizeX`,
//! `row = frameY/18 % sizeY` — the `CheckChand`/`Check2xX`/`CheckSuper`
//! pattern, `WorldGen.CheckChand :53333`/`Check2xX :38418`/`CheckSuper :48577`).
//!
//! Deviations (ANALYSIS "The MultiTileVines roster (W4-g84 follow-up)"):
//! - the bucket replays in the walk's row-major order, not the C# bucket's
//!   x-outer / y-inner order (same cells, same transforms);
//! - the `DrawAnimatedTile_AdjustForVisionChangers` /
//!   `DrawTiles_GetLightOverride` chain (`:9686-9687`) is the d56 unwired
//!   lane — identity outside the unported vision potions + Glow coating;
//! - the `_rand.Next(4)` flag5 roll + dust (`:9684-9691`) runs per cell in
//!   the walk's row-major order rather than the C# bucket's x-outer /
//!   y-inner order (A07-0078 — pinned by `a07_0078_*`, recorded in
//!   `docs/ANALYSIS.md`; no `_rand` draw happens at the deferred seam);
//! - the shared flame seed (`:9656`/`:9794-9798`) latches the object's
//!   first VISIBLE cell with a non-zero seed in the C#'s x-outer/y-inner
//!   walk; the recording pass scans the same cells at the walk's seed base
//!   and replays the value (`render/tiles.rs`);
//! - the 698 item icon's `ItemSlot.DrawItemIcon` chain (`GetItemLight`/
//!   `GetAlpha`/`item.color`/glowMask/`TrapSigned`/`DrawUnsafeIndicator`,
//!   `:9784`, `ItemSlot.cs:2880-2954`) is wired through the shared
//!   `te_furniture`/`ui::slot` helpers (the d57 furniture lane).

use tr_core::tiledata as td;
use tr_core::wind::Wind;
use tr_core::World;

/// `DrawMultiTileVines`' per-type `(sizeX, sizeY)` (`TileDrawing.cs:9032-9071`).
pub(crate) fn multi_tile_vine_size(kind: u16) -> (i32, i32) {
    match kind {
        34 => (3, 3),
        454 => (4, 3),
        42 | 270 | 271 | 572 | 581 | 660 => (1, 2),
        91 => (1, 3),
        95 | 126 | 444 => (2, 2),
        465 | 591 | 592 => (2, 3),
        698 => (1, 1),
        _ => (1, 1),
    }
}

/// Whether `kind` registers a MultiTileVine special point
/// (`TileDrawing.cs:539-604`). The 549 seaweed is a ReverseVine (bucket 7),
/// NOT this bucket, and the VineThreads (52/62/115/205/382/528/636/638) are
/// the strip pass (`render/vines.rs`).
pub(crate) fn is_multi_tile_vine(kind: u16) -> bool {
    matches!(
        kind,
        34 | 95 | 126 | 444 | 454 | 42 | 270 | 271 | 572 | 581 | 660 | 91 | 465 | 591 | 592
            | 698
    )
}

/// The per-kind frame-origin gate of the registration switch
/// (`TileDrawing.cs:554-604`): C# registers ONLY the object's origin cell as
/// the `TileCounterType.MultiTileVine` special point and unconditionally
/// `continue`s every other cell of the kind (`:555-559` /
/// `:567-582` / `:584-604`), so an orphan cell of a broken or edge object
/// never draws. Each arm is `frameX % w == 0 && frameY % h == 0`; the 698 jar
/// keeps the C# exact-zero test `frameY == 0` (`:561`). Returns `true` when
/// the cell is the object's origin cell.
///
/// The call site (`render/tiles.rs`'s vine arm) is the other half of
/// a16-mv1-3: it skips a non-origin cell (and one whose reconstructed anchor
/// is missing / of another kind) before recording the deferred draw.
pub(crate) fn multi_tile_vine_origin(kind: u16, frame_x: i16, frame_y: i16) -> bool {
    let (fw, fh) = match kind {
        34 => (54, 54),
        454 => (72, 54),
        42 | 270 | 271 | 572 | 581 | 660 => (18, 36),
        91 => (18, 54),
        95 | 126 | 444 => (36, 36),
        465 | 591 | 592 => (36, 54),
        // `case 698: if (frameX % 18 == 0 && frameY == 0)` (`:561`).
        698 => return frame_x % 18 == 0 && frame_y == 0,
        _ => return false,
    };
    frame_x % fw == 0 && frame_y % fh == 0
}

/// The object's top-left reconstructed from the cell's frame grid:
/// `col = frameX/18 % sizeX`, `row = frameY/18 % sizeY`
/// (`WorldGen.CheckChand :53333`, `Check2xX :38418`,
/// `CheckSuper :48577`). Returns `(topLeftX, topLeftY, sizeX, sizeY)`.
pub(crate) fn vine_top_left(
    kind: u16,
    tx: i32,
    ty: i32,
    frame_x: i16,
    frame_y: i16,
) -> (i32, i32, i32, i32) {
    let (sx, sy) = multi_tile_vine_size(kind);
    let col = (frame_x as i32 / 18).rem_euclid(sx);
    let row = (frame_y as i32 / 18).rem_euclid(sy);
    (tx - col, ty - row, sx, sy)
}

/// `WorldGen.IsBelowANonHammeredPlatform` (`WorldGen.cs:38724-38736`): the
/// cell above is an active, un-hammered (no half-brick, no slope) platform.
pub(crate) fn is_below_a_non_hammered_platform(world: &World, x: i32, y: i32) -> bool {
    if y < 1 {
        return false;
    }
    let Some(tile) = world.tile(x, y - 1) else {
        return false;
    };
    tile.active() && td::SET_PLATFORMS.has(tile.kind) && !tile.half_brick() && tile.slope() == 0
}

/// The 34/126 hanging-planter style override (`TileDrawing.cs:9468-9548`):
/// `tile.frameY / 54 + tile.frameX / 108 * 37` selects a `(num3, num5, flag2,
/// num2-mult)` tuple. `num3 = None` means the per-row height fraction is
/// replaced by `num5`'s constant. Returns `(Option<f32>, f32, bool, f32)`.
pub(crate) fn planter_style(frame_x: i16, frame_y: i16) -> (Option<f32>, f32, bool, f32) {
    let style = frame_y as i32 / 54 + frame_x as i32 / 108 * 37;
    match style {
        9 => (None, -1.0, true, 0.3),
        11 => (Some(1.0), 0.0, false, 0.5),
        12 | 18 | 21 => (None, -1.0, false, 1.0),
        23 => (Some(0.0), 0.0, false, 1.0),
        25 => (None, -1.0, true, 1.0),
        32 | 33 => (Some(1.0), 0.0, false, 0.5),
        35 => (Some(0.0), 0.0, false, 1.0),
        36 => (None, -1.0, true, 1.0),
        37 => (None, -1.0, true, 0.5),
        39 => (None, -1.0, true, 1.0),
        40 | 41 | 42 | 43 => (None, -2.0, true, 0.5),
        44 => (None, -3.0, false, 1.0),
        54 | 55 | 60 | 65 | 68 | 70 => (Some(0.0), 0.0, false, 1.0),
        67 => (Some(1.0), 0.0, false, 1.0),
        _ => (Some(1.0), 0.0, false, 1.0),
    }
}

/// The 42 hanging-bottle style override (`TileDrawing.cs:9553-9616`):
/// `tile.frameY / 36` selects the tuple (same shape as [`planter_style`]).
pub(crate) fn bottle_style(frame_y: i16) -> (Option<f32>, f32, bool, f32) {
    match frame_y as i32 / 36 {
        0 => (None, -1.0, false, 1.0),
        9 => (Some(0.0), 0.0, false, 1.0),
        12 | 14 | 28 => (None, -1.0, false, 1.0),
        30 | 32 | 33 => (Some(0.0), 0.0, false, 1.0),
        34 => (None, -1.0, false, 1.0),
        35 => (Some(0.0), 0.0, false, 1.0),
        38 => (None, -1.0, false, 1.0),
        39 => (None, -1.0, true, 1.0),
        // `:9599-9607`: `num3 = 0f; num3 = null;` — the second write wins.
        40 | 41 | 42 | 43 => (None, -1.0, true, 1.0),
        54 | 55 | 60 | 65 | 67 | 70 => (Some(0.0), 0.0, false, 1.0),
        _ => (Some(1.0), 0.0, false, 1.0),
    }
}

/// One hanging-object cell's wind transform — the `Draw` call's position,
/// rotation and pivot (`TileDrawing.cs:9692-9711`). Pure world/wind state,
/// so the maths is unit-testable without a GPU (the `BulbSway` shape).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct VineSway {
    /// The unrotated sprite top-left (`vector3 + (0, vector4.Y)`,
    /// `:9692-9701`): the cell's `vector3 = (i*16, j*16 + tileTop) +
    /// vector2` shifted by the vertical sway. The pivot lands at
    /// `pos + origin = vector5` (the anchor + vertical sway).
    pub pos: [f32; 2],
    /// `num8 = windCycle * num2 * num7` (`:9703`) — the rotation about the
    /// top-centre anchor.
    pub rot: f32,
    /// `origin = vector - vector3` (`:9695`) — the rotation pivot relative
    /// to the cell sprite's top-left.
    pub origin: [f32; 2],
    /// The 592 suspended brazier draws `GlowMask[294]` over the cell
    /// (`:9636-9637`, `:9789-9792`).
    pub glow_592: bool,
    /// The 660 shimmerfly jar's bottom row draws the `Extra_260` white +
    /// HSL glow pair (`:9704-9721`).
    pub fairy_660: bool,
    /// The 698 dead-cells jar draws its two lid rows + the item icon
    /// (`:9722-9788`).
    pub jar_698: bool,
}

/// The wind transform of the hanging-object cell at `(tx, ty)` whose
/// object's top-left is `(tlx, tly)` with size `(sx, sy)`. Reads the anchor
/// tile for the style switch; `tile_top` is the cell's `GetTileDrawData`
/// `tileTop`. The anchor `vector` sits at the object's top-centre minus 2
/// (`:9442-9447`), lifted 8 px under a non-hammered platform (`:9449-9453`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn vine_sway(
    wind: &Wind,
    world: &World,
    tx: i32,
    ty: i32,
    tlx: i32,
    tly: i32,
    sx: i32,
    sy: i32,
    tile_top: i16,
    sunflower_wind_counter: f64,
) -> VineSway {
    let kind = world.tile(tlx, tly).map(|t| t.kind).unwrap_or(0);
    let anchor_fx = world.tile(tlx, tly).map(|t| t.frame_x).unwrap_or(0);
    let anchor_fy = world.tile(tlx, tly).map(|t| t.frame_y).unwrap_or(0);
    // `windCycle = GetWindCycle(...)` (`:9436`); `num = windCycle` (`:9437`).
    let base_cycle = wind.cycle(tlx, tly, sunflower_wind_counter);
    let mut wind_cycle = base_cycle;
    // `windCycle += GetHighestWindGridPushComplex(tlx, tly, sx, sy, 60,
    // 1.26, 3, swapLoopDir: true)` (`:9440-9441`).
    wind_cycle +=
        wind.get_highest_wind_grid_push_complex(tlx, tly, sx, sy, 60, 1.26, 3, true);
    // `vector = (tlx*16 + sx*16*0.5, tly*16)` (`:9442`).
    let mut vector = [tlx as f32 * 16.0 + sx as f32 * 8.0, tly as f32 * 16.0];
    // `vector2 = (0, -2); vector += vector2` (`:9446-9447`).
    let mut vector2 = [0.0f32, -2.0];
    vector[1] += vector2[1];
    // The platform lift (`:9449-9453`): the 465/591/592 family checks BOTH
    // columns, the rest only when 1-wide.
    let wide_family = kind == 465 || kind == 591 || kind == 592;
    let lifted = if !wide_family {
        sx == 1 && is_below_a_non_hammered_platform(world, tlx, tly)
    } else {
        is_below_a_non_hammered_platform(world, tlx, tly)
            && is_below_a_non_hammered_platform(world, tlx + 1, tly)
    };
    if lifted {
        vector[1] -= 8.0;
        vector2[1] -= 8.0;
    }
    // The style state (`:9456-9462`): `num3` the optional height override,
    // `num5` the Y sway scale, `flag2` the +16 anchor lift, `flag3` the 698
    // wind-cancel, `num2` the rotation multiplier (negated at `:9650`).
    // `num4` the X sway scale feeds `vector4.X` (`:9694`) which the C#
    // DISCARDS (only `vector4.Y` is used, `:9701`) — a dead write, kept out.
    let mut num3: Option<f32> = None;
    let mut num5 = -4.0f32;
    let mut flag2 = false;
    let mut flag3 = false;
    let mut num2 = 0.15f32;
    let mut glow_592 = false;
    let mut off_x = 0.0f32;
    match kind {
        34 | 126 => {
            let (n3, n5, f2, scale) = planter_style(anchor_fx, anchor_fy);
            num3 = n3;
            num5 = n5;
            flag2 = f2;
            num2 *= scale;
        }
        42 => {
            let (n3, n5, f2, scale) = bottle_style(anchor_fy);
            num3 = n3;
            num5 = n5;
            flag2 = f2;
            num2 *= scale;
        }
        95 | 270 | 271 | 444 | 454 | 572 | 581 | 660 => {
            num3 = Some(1.0);
            num5 = 0.0;
        }
        591 => {
            num5 = -2.0;
        }
        592 => {
            num5 = -2.0;
            glow_592 = true;
        }
        698 => {
            num5 = -1.0;
            // `offSet.X -= 10f` (`:9642`) — shifts the anchor AND the cell
            // (the origin cancels), so the whole jar draws 10 px left.
            off_x = -10.0;
            flag3 = true;
        }
        _ => {}
    }
    if flag2 {
        vector[1] += 16.0; // `:9646-9649`.
    }
    num2 *= -1.0; // `:9650`.
    // `flag4 = InAPlaceWithWind(tlx, tly, sx, sy)`; `flag3 || !flag4 ->
    // windCycle -= num` (`:9652-9655`) — leaves only the grid push.
    let flag4 = wind.in_a_place_with_wind(world, tlx, tly, sx, sy);
    if flag3 || !flag4 {
        wind_cycle -= base_cycle;
    }
    // `num7 = (j - topLeftY + 1) / sizeY`, 0 -> 0.1 (`:9670-9674`), then the
    // style override (`:9675-9678`) and the flag2 top-row zero (`:9679-9682`).
    let row = ty - tly;
    let mut num7 = (row + 1) as f32 / sy as f32;
    if num7 == 0.0 {
        num7 = 0.1;
    }
    if let Some(n3) = num3 {
        num7 = n3;
    }
    if flag2 && row == 0 {
        num7 = 0.0;
    }
    // `vector3 = (i*16, j*16 + tileTop) + vector2` (`:9692-9693`).
    let vector3 = [
        tx as f32 * 16.0 + vector2[0] + off_x,
        ty as f32 * 16.0 + tile_top as f32 + vector2[1],
    ];
    // `vector4.Y = |windCycle| * num5 * num7` (`:9694`); `vector5 = vector +
    // (0, vector4.Y)` (`:9701`). The unrotated top-left is `vector5 - origin
    // = vector3 + (0, vector4.Y)`.
    let dy = wind_cycle.abs() * num5 * num7;
    // J7-7: C# `origin = vector - vector3` (`:9695`); `vector3` already
    // carries `offSet.X -= 10` (`:9642`/`:9692`), `vector` does not.
    let origin = [vector[0] - vector3[0], vector[1] - vector3[1]];
    VineSway {
        pos: [vector3[0], vector3[1] + dy],
        rot: wind_cycle * num2 * num7, // `num8` (`:9703`).
        origin,
        glow_592,
        fairy_660: kind == 660 && row == sy - 1,
        jar_698: kind == 698,
    }
}

/// The 698 jar's rarity colour (`TileDrawing.cs:9746-9760` +
/// `Item.GetPopupRarityColor`, `Item.cs:647-702`). `expert` maps rare to -12
/// (the disco colour); -13 is the master colour. Returns the raw RGB bytes.
fn jar_rarity_color(rare: i32, expert: bool, disco: [u8; 3], master_color: f32) -> [u8; 3] {
    let num12 = if expert { -12 } else { rare };
    match num12 {
        -12 => disco,
        -13 => [255, (master_color * 200.0) as u8, 0],
        1 => [150, 150, 255],
        2 => [150, 255, 150],
        3 => [255, 200, 150],
        4 => [255, 150, 150],
        5 => [255, 150, 255],
        -11 => [255, 175, 0],
        -1 => [130, 130, 130],
        6 => [210, 160, 255],
        7 => [150, 255, 10],
        8 => [255, 255, 10],
        9 => [5, 200, 255],
        10 => [255, 40, 100],
        r if r >= 11 => [180, 40, 255],
        _ => [255, 255, 255],
    }
}

/// A pixel sub-rect of a whole-sheet uv: [`tr_render::SpriteRenderer::sheets`]
/// stores the FULL image as `[u0, v0, u1, v1]`, so the `(sx, sy, w, h)` offset
/// is added in pixels over the atlas denominator (the `assets::uv_rect`
/// arithmetic). C# samples `Extra[260]` with the tile's own `rectangle`
/// (`TileDrawing.cs:9702`), i.e. one frame of the sheet, not the whole image.
fn sheet_sub_uv(
    sheets: &std::collections::HashMap<String, [f32; 4]>,
    atlas_size: (u32, u32),
    name: &str,
    sx: i32,
    sy: i32,
    w: u32,
    h: u32,
) -> Option<[f32; 4]> {
    let full = *sheets.get(name)?;
    let (aw, ah) = (atlas_size.0 as f32, atlas_size.1 as f32);
    let x0 = full[0] + sx.max(0) as f32 / aw;
    let y0 = full[1] + sy.max(0) as f32 / ah;
    Some([x0, y0, x0 + w as f32 / aw, y0 + h as f32 / ah])
}

/// The full per-cell draw of a hanging-object cell — the sprite, the 592
/// glowmask, the 660 fairy-jar pair, the 698 jar lids + item icon, and the
/// shared-seed flame tail (`TileDrawing.cs:9704-9804`). `sw` is the cell's
/// [`vine_sway`]; `tf`/`dd` the resolved frame + draw data; `tint` the RAW
/// `Lighting.GetColor` (no actuation ghost); `shared_seed` the object's
/// latched flame seed (the top-left cell's `frame_seed_for`, the C#'s
/// x-outer/y-inner first-cell latch `:9794-9798`). Returns the quad count.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_vine_cell(
    r: &mut tr_render::SpriteRenderer,
    lookups: &mut crate::assets::Lookups,
    atlas: Option<&tr_render::Atlas>,
    world: &World,
    tile: &tr_core::Tile,
    dd: &tr_core::drawdata::TileDrawData,
    tf: crate::assets::FrameTex,
    sw: &VineSway,
    tlx: i32,
    tly: i32,
    tx: i32,
    ty: i32,
    tint: [f32; 3],
    anim_time: f32,
    params: &tr_core::lighting::LightParams,
    shared_seed: u64,
    jar_ctx: &JarIconCtx,
) -> u32 {
    use crate::render::player_layers::flip_uv;
    let mut quads = 0u32;
    let kind = tile.kind;
    // `halfBrickHeight` (`GetTileDrawData` `TileDrawing.cs:6156-6159`): 8 when
    // the cell is a half brick; every rect drawn below uses
    // `tileHeight - halfBrickHeight` (`:9702`).
    let src_h = dd.height.saturating_sub(if tile.half_brick() { 8 } else { 0 });
    let (dw, dh) = (dd.width as f32, src_h as f32);
    let full_dh = dd.height as f32;
    let uv = flip_uv(tf.uv, dd.flip);
    // `vector5 = vector + (0, vector4.Y)` — the pivot lands here.
    let vector5 = [sw.pos[0] + sw.origin[0], sw.pos[1] + sw.origin[1]];
    let cell_rect_uv = if tile.half_brick() {
        crate::render::tiles::sub_uv_frac(uv, 0.0, 0.0, dw, dh, dw, full_dh)
    } else {
        uv
    };
    // The 660 fairy-jar bottom row (`:9704-9721`): an `Extra_260` white copy
    // BEFORE the tile draw, the tile draw itself, then the HSL glow (A=127).
    // C# draws `Extra[260]` with the tile's OWN `(tileFrameX + addFrX,
    // tileFrameY + addFrY)` rectangle (`:9702`/`:9709`/`:9720`), so only that
    // 16x16 frame of the sheet is sampled — not the whole image.
    let extra_uv = if sw.fairy_660 {
        let fx = (dd.frame_x_override.unwrap_or(tile.frame_x) + dd.add_fr_x) as i32;
        let fy = (dd.frame_y_override.unwrap_or(tile.frame_y) + dd.add_fr_y) as i32;
        sheet_sub_uv(
            &r.sheets,
            r.atlas_size,
            "Extra_260",
            fx,
            fy,
            dd.width as u32,
            src_h as u32,
        )
        .map(|u| flip_uv(u, dd.flip))
    } else {
        None
    };
    if let Some(extra) = extra_uv {
        r.push_sprite_origin_rot(
            sw.pos, [dw, dh], extra, [1.0, 1.0, 1.0, 1.0], sw.rot, sw.origin,
        );
        quads += 1;
    }
    // The tile draw (`:9711`) — every cell, the 660 bottom row included.
    r.push_sprite_origin_rot_paint(
        sw.pos, [dw, dh], cell_rect_uv, [tint[0], tint[1], tint[2], 1.0],
        sw.rot, sw.origin, tile.paint(),
    );
    quads += 1;
    if sw.fairy_660 {
        if let Some(extra) = extra_uv {
            // `hue = ((i+j)%200 * 0.11 + timeForVisualEffects/360) % 1`
            // (`:9715`); `hslToRgb(hue, 1, 0.8)`, A=127 (`:9716`).
            let hue = (((tx + ty) % 200) as f32 * 0.11f32
                + params.time_for_visuals as f32 / 360.0f32)
                % 1.0f32;
            let hsl = tr_core::tile_light::hsl_to_rgb(hue, 1.0, 0.8);
            r.push_sprite_origin_rot(
                sw.pos, [dw, dh], extra, [hsl[0], hsl[1], hsl[2], 127.0 / 255.0],
                sw.rot, sw.origin,
            );
            quads += 1;
        }
    }
    // The 698 dead-cells jar (`:9722-9788`): the two lid rows + the item icon.
    if sw.jar_698 {
        quads += draw_dead_cells_jar(
            r, lookups, atlas, world, tile, dd, tf, sw, tlx, tly, tx, ty, tint,
            anim_time, vector5, params, jar_ctx,
        );
    }
    // The 592 glowmask (`:9789-9792`): `Glow_294`, white-alpha-0, same rect.
    if sw.glow_592 {
        let fx = dd.frame_x_override.unwrap_or(tile.frame_x) + dd.add_fr_x;
        let fy = dd.frame_y_override.unwrap_or(tile.frame_y) + dd.add_fr_y;
        if let Some(glow) = lookups.glow_uv("Glow_294", fx as i32, fy as i32, dw as u32, src_h as u32) {
            r.push_sprite_origin_rot(
                sw.pos, [dw, dh], glow, [1.0, 1.0, 1.0, 0.0], sw.rot, sw.origin,
            );
            quads += 1;
        }
    }
    // The shared-seed flame tail (`:9793-9804`): `GetTileFlameData` per cell,
    // the object's first non-zero seed latched and reused. The flame rect is
    // the cell rect (`tileFrameX + addFrX, tileFrameY + addFrY`).
    let fd = tr_core::flame::tile_flame_data(
        tx, ty, kind, tile.frame_x, tile.frame_y,
        tr_core::flame::tile_frame_seed_at(anim_time), params.global_time, params.disco,
    );
    if fd.count > 0 {
        let mut seed = if shared_seed != 0 { shared_seed } else { fd.seed };
        let fx = (dd.frame_x_override.unwrap_or(tile.frame_x) + dd.add_fr_x) as i32;
        let fy = (dd.frame_y_override.unwrap_or(tile.frame_y) + dd.add_fr_y) as i32;
        // The flame texture: the three jar types use their own sheets
        // (`GetTileFlameData :1870-1894`), the rest `Flames[fd.sheet]`.
        let flame_uv = |sx: i32, sy: i32| -> Option<[f32; 4]> {
            match kind {
                270 => lookups.glow_uv("FireflyJar", sx, sy, dw as u32, src_h as u32),
                271 => lookups.glow_uv("LightningBugJar", sx, sy, dw as u32, src_h as u32),
                581 => lookups.glow_uv("Glow_291", sx, sy, dw as u32, src_h as u32),
                _ => lookups.flame_uv(fd.sheet, sx, sy, dw as u32, src_h as u32),
            }
        };
        for _ in 0..fd.count {
            let dx = tr_core::flame::random_int(&mut seed, fd.rx.0, fd.rx.1) as f32 * fd.mx;
            let dy = tr_core::flame::random_int(&mut seed, fd.ry.0, fd.ry.1) as f32 * fd.my;
            if let Some(fuv) = flame_uv(fx, fy) {
                // `TileDrawing.cs:9803`: the flame tail draws with the cell's
                // `tileSpriteEffect` — `FlipHorizontally` for 270/271/581 on
                // even x (`:5643-5670`, 660 `:5672-5696`) — so the flame/glow
                // uv mirrors with the base tile quad (`:9711`).
                let fuv = flip_uv(fuv, dd.flip);
                r.push_sprite_origin_rot(
                    [sw.pos[0] + dx, sw.pos[1] + dy], [dw, dh], fuv, fd.color,
                    sw.rot, sw.origin,
                );
                quads += 1;
            }
        }
    }
    quads
}

/// `item.scale` of the jar's TE item (`TileDrawing.cs:9784`
/// `ItemSlot.DrawItemIcon(item, ..., item.scale, ...)`). The TE read path
/// (`TEDeadCellsDisplayJar.ReadExtraData`/`TryPlacing`) runs `item.Prefix`,
/// and `Item.Prefix` multiplies `scale *= size` (`Item.cs:577`), so the
/// registry row alone misses the prefix's size multiplier — `TeItem.prefix`
/// carries the wire prefix. Pure so the multiplier is witnessable without a GPU.
fn jar_item_scale(it: tr_core::tile_entities::TeItem) -> f32 {
    crate::prefix::prefixed_stats(it.kind, it.prefix as u16).map_or(1.0, |s| s.scale)
}

/// `ItemSlot.DrawItem_GetColorAndScale`'s size clamp (`ItemSlot.cs:2972-2987`):
/// the longest side of the item's (animated) `frame` over `size_limit` scales
/// by `size_limit / longest`, then the 5669 pet item's fixed half-scale at
/// `sizeLimit == 20f` (`:2982-2985`), multiplied by `item.scale`.
fn jar_icon_scale(iw: f32, ih: f32, size_limit: f32, kind: u16, item_scale: f32) -> f32 {
    let longest = iw.max(ih);
    let mut limit = if longest > size_limit {
        size_limit / longest
    } else {
        1.0
    };
    if kind == 5669 && size_limit == 20.0 {
        limit = 0.5;
    }
    item_scale * limit
}

/// The `DrawItemIcon` inputs the 698 jar icon reads beyond `LightParams`:
/// `Main.essScale` (the `GetItemLight` pulse arms), `Main.LocalPlayer.miscCounter`
/// (the 5669/3858/5670 glow clocks) and the local player's live colours (the
/// dynamic `item.color` rows 269/270/271/5104-5106/5136/5305). Built by
/// `draw_tiles` from its own `ess_scale`/`player` inputs.
#[derive(Clone, Copy, Debug)]
pub(crate) struct JarIconCtx {
    pub ess_scale: f32,
    pub misc_counter: u32,
    pub player_colors: crate::ui::PlayerColors,
}

/// The 698 jar's `(rare, expert)` lid rarity. The TE stores a PREFIXED item
/// (`TEDeadCellsDisplayJar.TryPlacing`/`ReadExtraData` call `Item.Prefix`,
/// `TEDeadCellsDisplayJar.cs:82-83`/`:50-51`), whose `Item.Prefix` shifts
/// `rare` by the value multiplier (`Item.cs:582-597`, `prefix::prefixed_stats`);
/// `expert` stays the per-type `Item.expert`. Pure so the shift is witnessable.
fn jar_item_rare(it: tr_core::tile_entities::TeItem) -> (i32, bool) {
    crate::registry::get(it.kind).map_or((0, false), |d| {
        let rare = crate::prefix::prefixed_stats(it.kind, it.prefix as u16)
            .map_or(d.rare, |s| s.rare);
        (rare, d.expert)
    })
}

/// The 698 jar's lid rows + item icon (`TileDrawing.cs:9722-9788`). The TE
/// lookup is at the ANCHOR (`:9722`); the jar texture draws three stacked
/// rects (base, +46, +92), the bottom two carrying rarity-derived colours —
/// all through `tileDrawTexture` (`:9696`, the painted tile sheet). The item
/// icon's centre is the rotated `(-2, 24+num11)` offset and its source rect
/// is the animated `DrawItemIcon` frame (`ItemSlot.cs:2861-2871`). The full
/// `ItemSlot.DrawItemIcon` chain (`GetItemLight`/`GetAlpha`/`item.color`/
/// glowMask/`TrapSigned`/`DrawUnsafeIndicator`, `ItemSlot.cs:2880-2954`) is
/// ported through the shared `te_furniture`/`ui::slot` helpers.
#[allow(clippy::too_many_arguments)]
fn draw_dead_cells_jar(
    r: &mut tr_render::SpriteRenderer,
    lookups: &mut crate::assets::Lookups,
    atlas: Option<&tr_render::Atlas>,
    world: &World,
    tile: &tr_core::Tile,
    dd: &tr_core::drawdata::TileDrawData,
    tf: crate::assets::FrameTex,
    sw: &VineSway,
    tlx: i32,
    tly: i32,
    tx: i32,
    ty: i32,
    tint: [f32; 3],
    anim_time: f32,
    vector5: [f32; 2],
    params: &tr_core::lighting::LightParams,
    jar_ctx: &JarIconCtx,
) -> u32 {
    use crate::render::player_layers::flip_uv;
    let mut quads = 0u32;
    // `halfBrickHeight` (`TileDrawing.cs:6156-6159`, `:9702`): the base and
    // lid rects are `tileHeight - halfBrickHeight` high; `rectangle2` and
    // `value4` inherit it (`:9741-9744`).
    let src_h = dd.height.saturating_sub(if tile.half_brick() { 8 } else { 0 });
    let (dw, dh) = (dd.width as f32, src_h as f32);
    // `if (type2 == 698 && TileEntity.TryGetAt<TEDeadCellsDisplayJar>(...))`
    // (`:9722`): the WHOLE lid/icon block is gated on the TE, not just the
    // item — a jar tile whose TE is missing (broken/legacy save) draws no lids.
    let anchor = match world.tile_entities.get_at(tlx as i16, tly as i16) {
        Some(e) if e.kind == tr_core::tile_entities::TeKind::DeadCellsDisplayJar => e,
        _ => return 0,
    };
    // The TE item at the ANCHOR (`:9724`). `TEDeadCellsDisplayJar.TryPlacing`/
    // `ReadExtraData` run `item.Prefix` (`TEDeadCellsDisplayJar.cs:82-83`/
    // `:50-51`), so `item.rare` is the PREFIX-shifted rarity (`jar_item_rare`)
    // — not the base registry row; an empty jar keeps the default
    // `(150,150,255)` lid (`num12 = 1`).
    let item = match &anchor.data {
        tr_core::tile_entities::TeData::Item(Some(it)) if !it.is_air() => Some(*it),
        _ => None,
    };
    // `num9 = tileFrameX / 38` (`:9725`) — the dd-remapped frameX column.
    let remapped_fx = dd.frame_x_override.unwrap_or(tile.frame_x);
    let num9 = remapped_fx as i32 / 38;
    let (num10, num11) = match num9 {
        1 => (18.0f32, 0i32),
        2 => (20.0, 0),
        _ => (22.0, -1),
    }; // `:9726-9740`.
    let (rare, expert) = match item {
        // J7-9: `num12 = item.rare; if (item.expert) num12 = -12;`
        // (`TileDrawing.cs:9749-9753`). `rare` is the prefix-shifted value
        // (`jar_item_rare`); `TeItem` has no master flag, so the -13 arm only
        // reaches a -13 registry row and reads the live `Main.masterColor`
        // (`params.master_color`, `:9757`).
        Some(it) => jar_item_rare(it),
        None => (1, false),
    };
    // `int num12 = 1; ... num12 = item.rare; if (item.expert) num12 = -12;`
    // (`:9745-9753`) — the SAME folded value gates the HSL recolour AND picks
    // the colour, so compute it once (F6).
    let num12 = if expert { -12 } else { rare };
    let color3 = jar_rarity_color(rare, expert, params.disco, params.master_color);
    let hsl = crate::ui::color::rgb_to_hsl([color3[0], color3[1], color3[2], 255]);
    let mut color4 = color3;
    let mut color4_a = 1.0f32;
    // `color3 *= 0.25f` (`:9764`) — the XNA byte scale hits R,G,B AND A
    // (`255 * 0.25 = 63.75 -> 63`), so the +92 row is 25 % opaque (`:9769`).
    let c3 = [
        (color3[0] as f32 * 0.25) as u8,
        (color3[1] as f32 * 0.25) as u8,
        (color3[2] as f32 * 0.25) as u8,
    ];
    let c3_a = (255.0f32 * 0.25) as u8;
    // `if (num12 != -1) color4 = hslToRgb(h, clamp(s+0.5), clamp(l), 127)`
    // (`:9765-9768`). Otherwise `color4` keeps the UNSCALED `color3`
    // (`:9763`, assigned before the `*= 0.25f`), i.e. A = 255.
    if num12 != -1 {
        let s = (hsl.1 as f32 + 0.5).clamp(0.0, 1.0);
        let l = (hsl.2 as f32).clamp(0.0, 1.0);
        let rgb = tr_core::tile_light::hsl_to_rgb(hsl.0 as f32, s, l);
        color4 = [
            (rgb[0] * 255.0) as u8,
            (rgb[1] * 255.0) as u8,
            (rgb[2] * 255.0) as u8,
        ];
        color4_a = 127.0 / 255.0;
    }
    // The +92 row (`value4`, `:9743-9744`, `:9769`): tinted `color3 * 0.25`. The
    // lid rects sit BELOW the 44 px base frame on the jar sheet, so they
    // resolve via `rect_uv` at `frameY + 92` / `+ 46` (the sunflower-glow
    // precedent, `tiles.rs:957-965`), not a sub-rect of the base frame.
    let base_fx = dd.frame_x_override.unwrap_or(tile.frame_x) + dd.add_fr_x;
    let base_fy = dd.frame_y_override.unwrap_or(tile.frame_y) + dd.add_fr_y;
    let lid_uv = |dy: i16| -> Option<[f32; 4]> {
        atlas.and_then(|a| {
            lookups
                .rect_uv(a, 698, base_fx, base_fy + dy, dd.width as u32, src_h as u32)
                .map(|f| flip_uv(f.uv, dd.flip))
        })
    };
    if let Some(bottom_uv) = lid_uv(92) {
        // `TileDrawing.cs:9769`: the +92 row draws `tileDrawTexture`
        // (`GetTileDrawTexture` -> `LookupTileDrawTexture`, `:1500-1512`),
        // the paint-system recolour when the cell is painted, so it carries
        // `tile.paint()` like the base tile (`:9711`).
        r.push_sprite_origin_rot_paint(
            sw.pos, [dw, dh], bottom_uv,
            [
                c3[0] as f32 / 255.0,
                c3[1] as f32 / 255.0,
                c3[2] as f32 / 255.0,
                c3_a as f32 / 255.0,
            ],
            sw.rot, sw.origin, tile.paint(),
        );
        quads += 1;
    }
    // The item icon (`:9770-9785`).
    if let Some(it) = item {
        let mut spin_y = 24.0 + num11 as f32;
        match num9 {
            1 => spin_y += 4.0,
            2 => spin_y += 6.0,
            _ => {}
        }
        let (s, c) = sw.rot.sin_cos();
        let spin = [-2.0, spin_y];
        let rotated = [spin[0] * c - spin[1] * s, spin[0] * s + spin[1] * c];
        let center = [vector5[0] + rotated[0] + 2.0, vector5[1] + rotated[1]];
        // `tileLight = Color.Lerp(tileLight, Color.White, 0.5f)` (`:9783`)
        // over the byte `Lighting.GetColor`: `tint` is the 0..1 shade, so the
        // lerp runs per byte (XNA's `Color.Lerp` truncation), A stays 255.
        let tile_light = [
            (tint[0].clamp(0.0, 1.0) * 255.0) as u8,
            (tint[1].clamp(0.0, 1.0) * 255.0) as u8,
            (tint[2].clamp(0.0, 1.0) * 255.0) as u8,
            255u8,
        ];
        let lerp_byte = |x: u8| (x as f32 + (255.0 - x as f32) * 0.5) as u8;
        let env = [
            lerp_byte(tile_light[0]),
            lerp_byte(tile_light[1]),
            lerp_byte(tile_light[2]),
            255u8,
        ];
        // `ItemSlot.DrawItemIcon` (`ItemSlot.cs:2861-2871`): a registered
        // `Main.itemAnimations[type]` replaces the whole `value.Frame()`
        // sheet with ONE `drawAnimation.GetFrame(value, override)` row — the
        // food 3-frame strip (`Main.cs:3881-3885`), 75, 520/521/547-549/575,
        // 3453-3455, 3580/3581, 4068-4070 and 5644 (frame 0 outside context
        // 31) — and that cropped frame drives the `sizeLimit` clamp
        // (`:2978-2981`) and the `frame.Size()/2` origin (`:2886`). Context
        // 40 is the non-31 override arm, which is `item_icon_rect`'s `-1`.
        // `anim_time * 60` is the global 60 Hz `Main.itemAnimations` clock
        // (the `te_furniture.rs` convention).
        let ticks = (anim_time * 60.0) as u32;
        if let Some((iuv, iw, ih)) = crate::ui::slot::item_icon_rect(&*lookups, it.kind, ticks) {
            // `DrawItem_GetColorAndScale` (`ItemSlot.cs:2972-2987`):
            // `itemLight = environment` then `GetItemLight` (`:3785-3826`)
            // rewrites the tint for the disco/pulse items and returns `scale2`
            // (the `ItemIconPulse` `Main.essScale` and the 58/184/4143
            // `essScale*0.25+0.75` pulse); `finalDrawScale = scale * num * scale2`
            // (`:2986`), `scale` the prefixed `item.scale` (`jar_item_scale`,
            // `Item.cs:577`), `num` the `sizeLimit` clamp (5669 half-scale, F8).
            let (item_light, scale2) = crate::render::te_furniture::get_item_light(
                env, it.kind, jar_ctx.ess_scale, params.disco,
            );
            let draw_scale =
                jar_icon_scale(iw, ih, num10, it.kind, jar_item_scale(it)) * scale2;
            let (w, h) = (iw * draw_scale, ih * draw_scale);
            let to_f = |c: [u8; 4]| {
                [
                    c[0] as f32 / 255.0,
                    c[1] as f32 / 255.0,
                    c[2] as f32 / 255.0,
                    c[3] as f32 / 255.0,
                ]
            };
            // `Color color = item.GetAlpha(itemLight)` (`ItemSlot.cs:2887`;
            // `Item.cs:41361-41533`): the per-type self-lit/ghost tint over the
            // `GetItemLight` output.
            let g_fade = crate::item::main_g_fade(anim_time);
            let item_alpha = crate::registry::get(it.kind).map_or(0, |d| d.alpha);
            let color = crate::render::te_furniture::item_get_alpha(
                it.kind, item_alpha, g_fade, params.disco, item_light,
            );
            // `TileDrawing.cs:9784` → `ItemSlot.DrawItemIcon` →
            // `spriteBatch.Draw(value, screenPositionForItemCenter, frame,
            // color * itemFade, 0f, origin, finalDrawScale * num, effects, 0f)`
            // (`ItemSlot.cs:2888`): the world `SpriteBatch` under
            // `Main.Transform` (`TileDrawing.cs:424-436`), so the icon belongs
            // in the world range (not the screen-space UI range). Context 40
            // has no flip and `itemFade = 1`.
            let tl = [center[0] - w * 0.5, center[1] - h * 0.5];
            r.push_sprite(tl, [w, h], iuv, to_f(color));
            quads += 1;
            // `ItemSlot.cs:2889-2897`: `if (item.color != Color.Transparent)`
            // draws the icon a second time over the UNMODIFIED environment
            // colour (`item.GetColor(environmentColor)`); context 40 skips the
            // context-13 `A = 255` override.
            let item_color =
                crate::render::te_furniture::te_item_color(it.kind, jar_ctx.player_colors);
            if item_color != [0, 0, 0, 0] {
                let second = crate::render::te_furniture::item_get_color(item_color, env);
                r.push_sprite(tl, [w, h], iuv, to_f(second));
                quads += 1;
            }
            // `ItemSlot.cs:2898-2954` — the `DrawItemIcon` tails after the
            // base + `item.color` passes: the glowMask overlay, the `TrapSigned`
            // `Wire` badge and the `DrawUnsafeIndicator` `Extra[258]` badge.
            let pulse = crate::ui::UiPulse {
                misc_counter: jar_ctx.misc_counter,
                disco: params.disco,
                global_time: params.global_time,
                ess_scale: jar_ctx.ess_scale,
                g_fade,
                item_anim_ticks: ticks,
                player_colors: jar_ctx.player_colors,
                ..Default::default()
            };
            // `:2898-2940`: `item.glowMask != -1` minus 3779/46/5462.
            if crate::ui::slot::item_glow_active(it.kind) {
                if let Some(def) = crate::registry::get(it.kind) {
                    let shoot = def.projectile.unwrap_or(0);
                    let gtint = crate::ui::slot::item_glow_tint(it.kind, shoot, pulse);
                    if it.kind == 3858 {
                        // `:2921-2925`: `GlowMask[233].Frame(1, 3, 0,
                        // miscCounter % 15 / 5)`, `Height -= 2`.
                        if let Some(rect) = lookups.glow_sheets.get("Glow_233") {
                            let row_h = rect.height / 3;
                            let row = (pulse.misc_counter % 15 / 5) as i32;
                            let gh = row_h.saturating_sub(2);
                            if let Some(uv) = lookups.glow_uv(
                                "Glow_233", 0, row * row_h as i32, rect.width, gh,
                            ) {
                                let gw = rect.width as f32 * draw_scale;
                                let gfh = gh as f32 * draw_scale;
                                r.push_sprite(
                                    [center[0] - gw * 0.5, center[1] - gfh * 0.5],
                                    [gw, gfh], uv, to_f(gtint),
                                );
                                quads += 1;
                            }
                        }
                    } else {
                        let name = format!("Glow_{}", def.glow_mask);
                        let frame = crate::ui::slot::item_anim_frame(it.kind, ticks).unwrap_or(0);
                        let sy = (frame as f32 * (ih + 2.0)) as i32;
                        if let Some(uv) = lookups.glow_uv(&name, 0, sy, iw as u32, ih as u32) {
                            r.push_sprite(tl, [w, h], uv, to_f(gtint));
                            quads += 1;
                            // `:2934-2939`: the 5670/5671 pair draws a second
                            // time at `GetPhaseColor(shoot, drawColor: true)`.
                            if matches!(it.kind, 5670 | 5671) {
                                let second = crate::ui::slot::phase_color(
                                    shoot, pulse.misc_counter, true,
                                );
                                r.push_sprite(tl, [w, h], uv, to_f(second));
                                quads += 1;
                            }
                        }
                    }
                }
            }
            // `ItemSlot.cs:2941-2946`: TrapSigned `Wire` `(4, 58, 8, 8)`,
            // origin `(4, 4)`, at `center + frame.Size()*0.45*(1,-1)*scale`.
            if crate::id_tables::item_trap_signed(it.kind) {
                if let Some(wire) = lookups.wire.as_ref() {
                    let uv = crate::assets::uv_rect(wire, lookups.atlas_size, 4, 58, 8, 8);
                    let bx = center[0] + iw * 0.45 * draw_scale;
                    let by = center[1] - ih * 0.45 * draw_scale;
                    let s = 8.0 * draw_scale;
                    r.push_sprite(
                        [bx - 4.0 * draw_scale, by - 4.0 * draw_scale],
                        [s, s], uv, to_f(env),
                    );
                    quads += 1;
                }
            }
            // `ItemSlot.cs:2947-2954`: DrawUnsafeIndicator `Extra[258]` whole
            // frame, origin `frame2.Size()/2`.
            if crate::id_tables::item_draw_unsafe_indicator(it.kind) {
                if let Some(rect) = lookups.extra_258.as_ref() {
                    if let Some(uv) = lookups.hud_uv(Some(rect)) {
                        let bx = center[0] + (iw * 0.45 - 4.0) * draw_scale;
                        let by = center[1] - (ih * 0.45 - 4.0) * draw_scale;
                        let ew = rect.width as f32 * draw_scale;
                        let eh = rect.height as f32 * draw_scale;
                        r.push_sprite(
                            [bx - ew * 0.5, by - eh * 0.5],
                            [ew, eh], uv, to_f(env),
                        );
                        quads += 1;
                    }
                }
            }
        }
    }
    // The +46 row (`rectangle2`, `:9741`, `:9787`): tinted `color4`. Its alpha
    // is 127 when the HSL recolour ran and 255 (the unscaled `color3`) when
    // `num12 == -1`.
    if let Some(mid_uv) = lid_uv(46) {
        // `TileDrawing.cs:9787`: same painted `tileDrawTexture` as the +92 row.
        r.push_sprite_origin_rot_paint(
            sw.pos, [dw, dh], mid_uv,
            [
                color4[0] as f32 / 255.0,
                color4[1] as f32 / 255.0,
                color4[2] as f32 / 255.0,
                color4_a,
            ],
            sw.rot, sw.origin, tile.paint(),
        );
        quads += 1;
    }
    let _ = (tf, tx, ty);
    quads
}

#[cfg(test)]
mod tests {
    use super::*;
    use tr_core::tile::FLAG_ACTIVE;

    fn empty_world() -> World {
        let mut w = World::new("t".into(), 40, 40);
        w.compute_column_surface();
        w.compute_chunks();
        w
    }

    fn windy() -> Wind {
        let mut wind = Wind::new(7);
        wind.speed_current = 0.5;
        wind.world_surface = f64::INFINITY;
        wind
    }

    /// A hanging object with its top-left at `(tlx, tly)`, `sx`×`sy` cells.
    fn vine_world(kind: u16, tlx: i32, tly: i32, sx: i32, sy: i32) -> World {
        let mut w = empty_world();
        for row in 0..sy {
            for col in 0..sx {
                let i = w.index(tlx + col, tly + row);
                w.tiles[i].kind = kind;
                w.tiles[i].flags = FLAG_ACTIVE;
                w.tiles[i].frame_x = (18 * col) as i16;
                w.tiles[i].frame_y = (18 * row) as i16;
            }
        }
        w.compute_chunks();
        w
    }

    // W4-g84 witness V1 — the size table (`TileDrawing.cs:9032-9070`) and the
    // registration roster (`:554-604`): every MultiTileVine kind is covered,
    // the 549 seaweed (ReverseVine) and the VineThreads are NOT.
    #[test]
    fn w4_g84_vine_size_table_and_roster() {
        assert_eq!(multi_tile_vine_size(34), (3, 3));
        assert_eq!(multi_tile_vine_size(454), (4, 3));
        assert_eq!(multi_tile_vine_size(42), (1, 2));
        assert_eq!(multi_tile_vine_size(270), (1, 2));
        assert_eq!(multi_tile_vine_size(660), (1, 2));
        assert_eq!(multi_tile_vine_size(91), (1, 3));
        assert_eq!(multi_tile_vine_size(95), (2, 2));
        assert_eq!(multi_tile_vine_size(126), (2, 2));
        assert_eq!(multi_tile_vine_size(444), (2, 2));
        assert_eq!(multi_tile_vine_size(465), (2, 3));
        assert_eq!(multi_tile_vine_size(591), (2, 3));
        assert_eq!(multi_tile_vine_size(592), (2, 3));
        assert_eq!(multi_tile_vine_size(698), (1, 1));
        for k in [34, 95, 126, 444, 454, 42, 270, 271, 572, 581, 660, 91, 465, 591, 592, 698] {
            assert!(is_multi_tile_vine(k), "kind {k} registers MultiTileVine");
        }
        assert!(!is_multi_tile_vine(549)); // ReverseVine, bucket 7
        assert!(!is_multi_tile_vine(52)); // VineThreads strip
        assert!(!is_multi_tile_vine(238)); // MultiTileGrass
    }

    // a16-mv1-3 witness — the per-kind registration gate
    // (`TileDrawing.cs:554-604`): C# registers ONLY the origin cell (its
    // `if (frameX % w == 0 && frameY % h == 0)`) and `continue`s every other
    // cell of the kind, so an orphan cell of a broken/edge object never
    // reaches `DrawMultiTileVines`.
    #[test]
    fn a16_mv1_3_vine_origin_gate() {
        // 34 chandelier: 54/54.
        assert!(multi_tile_vine_origin(34, 0, 0));
        assert!(multi_tile_vine_origin(34, 54 * 2, 54 * 37));
        assert!(!multi_tile_vine_origin(34, 18, 0));
        assert!(!multi_tile_vine_origin(34, 0, 18));
        // 454 pigronata: 72/54.
        assert!(multi_tile_vine_origin(454, 72, 54));
        assert!(!multi_tile_vine_origin(454, 18, 0));
        // 42/270/271/572/581/660: 18/36.
        for k in [42, 270, 271, 572, 581, 660] {
            assert!(multi_tile_vine_origin(k, 0, 0), "kind {k}");
            assert!(multi_tile_vine_origin(k, 0, 36), "kind {k}");
            assert!(!multi_tile_vine_origin(k, 0, 18), "kind {k} orphan row");
        }
        // 91 banner: 18/54.
        assert!(multi_tile_vine_origin(91, 0, 54));
        assert!(!multi_tile_vine_origin(91, 0, 36));
        // 95/126/444: 36/36.
        for k in [95, 126, 444] {
            assert!(multi_tile_vine_origin(k, 36, 36), "kind {k}");
            assert!(!multi_tile_vine_origin(k, 18, 0), "kind {k} orphan column");
        }
        // 465/591/592: 36/54.
        for k in [465, 591, 592] {
            assert!(multi_tile_vine_origin(k, 0, 54), "kind {k}");
            assert!(!multi_tile_vine_origin(k, 18, 54), "kind {k} orphan column");
        }
        // 698 dead-cells jar: 18/0 — the C# exact-zero `frameY == 0`.
        assert!(multi_tile_vine_origin(698, 18 * 3, 0));
        assert!(!multi_tile_vine_origin(698, 18, 18));
        // Not a MultiTileVine kind (`549` is the ReverseVine bucket).
        assert!(!multi_tile_vine_origin(549, 0, 0));
    }

    // W4-g84 witness V2 — the top-left reconstruction: every cell of a 3×3
    // chandelier and a 2×3 brazier reconstructs the SAME top-left from its
    // frame grid (`col = frameX/18 % sizeX`, `row = frameY/18 % sizeY`).
    #[test]
    fn w4_g84_vine_top_left_reconstruction() {
        for row in 0..3 {
            for col in 0..3 {
                let (tlx, tly, sx, sy) =
                    vine_top_left(34, 10 + col, 20 + row, (18 * col) as i16, (18 * row) as i16);
                assert_eq!((tlx, tly, sx, sy), (10, 20, 3, 3));
            }
        }
        for row in 0..3 {
            for col in 0..2 {
                let (tlx, tly, sx, sy) =
                    vine_top_left(592, 10 + col, 20 + row, (18 * col) as i16, (18 * row) as i16);
                assert_eq!((tlx, tly, sx, sy), (10, 20, 2, 3));
            }
        }
        // A style-shifted chandelier (frameX 108, frameY 54*37 wrap) still
        // reconstructs via the modulo grid.
        let (tlx, tly, _, _) = vine_top_left(34, 11, 21, 108 + 18, 54 + 18);
        assert_eq!((tlx, tly), (10, 20));
    }

    // W4-g84 witness V3 — the planter / bottle style tables verbatim
    // (`TileDrawing.cs:9464-9549` / `:9550-9616`), including the 42-style
    // `num3 = 0; num3 = null` dead-write (the second write wins → None).
    #[test]
    fn w4_g84_vine_style_tables() {
        // 34/126: style = frameY/54 + frameX/108*37.
        assert_eq!(planter_style(0, 9 * 54), (None, -1.0, true, 0.3));
        assert_eq!(planter_style(0, 11 * 54), (Some(1.0), 0.0, false, 0.5));
        assert_eq!(planter_style(0, 23 * 54), (Some(0.0), 0.0, false, 1.0));
        assert_eq!(planter_style(0, 40 * 54), (None, -2.0, true, 0.5));
        assert_eq!(planter_style(0, 44 * 54), (None, -3.0, false, 1.0));
        assert_eq!(planter_style(0, 67 * 54), (Some(1.0), 0.0, false, 1.0));
        // frameX 108 adds 37 to the style index.
        assert_eq!(planter_style(108, 0), planter_style(0, 37 * 54));
        // 42: style = frameY/36.
        assert_eq!(bottle_style(0), (None, -1.0, false, 1.0));
        assert_eq!(bottle_style(9 * 36), (Some(0.0), 0.0, false, 1.0));
        assert_eq!(bottle_style(39 * 36), (None, -1.0, true, 1.0));
        // The dead-write: 40-43 → None (not Some(0.0)).
        assert_eq!(bottle_style(40 * 36), (None, -1.0, true, 1.0));
        assert_eq!(bottle_style(54 * 36), (Some(0.0), 0.0, false, 1.0));
    }

    // W4-g84 witness V4 — the platform lift (`:9449-9453`): a 1-wide bottle
    // under a non-hammered platform lifts 8 px (the anchor AND vector2); a
    // hammered (sloped) platform does not. The 2-wide 591/592 family needs
    // BOTH columns under platforms.
    #[test]
    fn w4_g84_vine_platform_lift() {
        let mut w = vine_world(270, 10, 20, 1, 2);
        // A platform (19) above the top-left.
        let i = w.index(10, 19);
        w.tiles[i].kind = 19;
        w.tiles[i].flags = FLAG_ACTIVE;
        let wind = windy();
        let lifted = vine_sway(&wind, &w, 10, 20, 10, 20, 1, 2, 0, 0.0);
        let no_platform = vine_sway(&wind, &vine_world(270, 10, 20, 1, 2), 10, 20, 10, 20, 1, 2, 0, 0.0);
        // The lift shifts the DRAW position up 8 (`vector.Y -= 8` at
        // `:9449-9453`); `vector2.Y` shifts by the same amount, so the
        // rotation pivot (`vector - vector3`) is unchanged.
        assert_eq!(lifted.pos[1] - no_platform.pos[1], -8.0);
        assert_eq!(lifted.origin[1], no_platform.origin[1]);
        // A sloped platform does not lift.
        let i = w.index(10, 19);
        w.tiles[i].set_slope(1);
        let sloped = vine_sway(&wind, &w, 10, 20, 10, 20, 1, 2, 0, 0.0);
        assert_eq!(sloped.pos[1], no_platform.pos[1]);
    }

    // W4-g84 witness V5 — the 698 wind-cancel + 10 px left shift
    // (`:9639-9644`, `:9652-9655`): flag3 forces `windCycle -= num`, leaving
    // only the grid push (zero with no wind-grid activity), and the whole
    // jar draws 10 px left. The 592 glow flag is set.
    #[test]
    fn w4_g84_vine_jar_cancel_and_shift() {
        let w = vine_world(698, 10, 20, 1, 1);
        let wind = windy();
        let sw = vine_sway(&wind, &w, 10, 20, 10, 20, 1, 1, 0, 0.0);
        assert!(sw.jar_698);
        // No wind-grid push → windCycle 0 → no sway.
        assert_eq!(sw.rot, 0.0);
        // The 10 px left shift lands on the draw position.
        let plain = vine_sway(&wind, &vine_world(270, 10, 20, 1, 2), 10, 20, 10, 20, 1, 2, 0, 0.0);
        assert_eq!(sw.pos[0] - plain.pos[0], -10.0);
        let brazier = vine_sway(&wind, &vine_world(592, 10, 20, 2, 3), 10, 20, 10, 20, 2, 3, 0, 0.0);
        assert!(brazier.glow_592);
    }

    // W4-g84 witness V6 — the per-row num7 ladder + the flag2 top-row zero:
    // a 3-row banner (91) has num7 1/3, 2/3, 1 (bottom); the rot scales with
    // num7. The 660 fairy flag fires only on the bottom row.
    #[test]
    fn w4_g84_vine_num7_ladder_and_fairy_row() {
        let w = vine_world(91, 10, 20, 1, 3);
        let wind = windy();
        let top = vine_sway(&wind, &w, 10, 20, 10, 20, 1, 3, 0, 0.0);
        let mid = vine_sway(&wind, &w, 10, 21, 10, 20, 1, 3, 0, 0.0);
        let bot = vine_sway(&wind, &w, 10, 22, 10, 20, 1, 3, 0, 0.0);
        // num7 = 1/3, 2/3, 1 → rot ratio 1:2:3 (ulp tolerance).
        assert!((mid.rot - top.rot * 2.0).abs() < 1e-5);
        assert!((bot.rot - top.rot * 3.0).abs() < 1e-5);
        assert!(!top.fairy_660 && !bot.fairy_660); // kind 91, not 660
        let fj = vine_world(660, 10, 20, 1, 2);
        let fj_top = vine_sway(&wind, &fj, 10, 20, 10, 20, 1, 2, 0, 0.0);
        let fj_bot = vine_sway(&wind, &fj, 10, 21, 10, 20, 1, 2, 0, 0.0);
        assert!(!fj_top.fairy_660);
        assert!(fj_bot.fairy_660);
    }

    // a16-003 witness — the 698 jar item icon draws in the WORLD sprite
    // range (`TileDrawing.cs:9784` → `ItemSlot.DrawItemIcon` →
    // `spriteBatch.Draw` at `ItemSlot.cs:2888` under `Main.Transform`,
    // `TileDrawing.cs:424-436`), never through the screen-space UI range.
    #[test]
    fn a16_jar_item_icon_uses_the_world_range() {
        let src = include_str!("multi_tile_vines.rs");
        let start = src
            .find("fn draw_dead_cells_jar(")
            .expect("draw_dead_cells_jar definition");
        let end = src[start..]
            .find("\n#[cfg(test)]")
            .expect("end of draw_dead_cells_jar");
        let body = &src[start..start + end];
        assert!(
            body.contains("r.push_sprite("),
            "the jar item icon must push into the world range"
        );
        assert!(
            !body.contains("push_ui_sprite"),
            "the jar item icon must not push into the screen-space UI range"
        );
    }

    // a16-125 witness — the 698 jar's `item.scale` carries the TeItem prefix
    // multiplier: `TEDeadCellsDisplayJar.ReadExtraData`/`TryPlacing` call
    // `item.Prefix(prefix)` and `Item.Prefix` multiplies `scale *= size`
    // (`Item.cs:577`), which `TileDrawing.cs:9784` passes to `DrawItemIcon`.
    #[test]
    fn a16_jar_item_scale_carries_the_prefix_size_multiplier() {
        use tr_core::tile_entities::TeItem;
        let base = crate::registry::get(1).map_or(1.0, |d| d.scale);
        let plain = TeItem { kind: 1, prefix: 0, stack: 1 };
        let large = TeItem { kind: 1, prefix: 1, stack: 1 };
        let massive = TeItem { kind: 1, prefix: 2, stack: 1 };
        assert_eq!(jar_item_scale(plain), base);
        // Prefix 1 "Large" is size ×1.12, prefix 2 "Massive" ×1.18
        // (`Item.cs:709-1078` switch, mirrored in `prefix::Multipliers`).
        assert!((jar_item_scale(large) - base * 1.12).abs() < 1e-6);
        assert!((jar_item_scale(massive) - base * 1.18).abs() < 1e-6);
        assert!(jar_item_scale(large) > base);
    }

    /// Source body of a provider function in this file (from its `fn name(`
    /// to the test module) — the source-scan witnesses below.
    fn src_body(name: &str) -> &'static str {
        let src: &'static str = include_str!("multi_tile_vines.rs");
        let start = src.find(name).expect("function definition");
        let end = src[start..].find("\n#[cfg(test)]").expect("end of function");
        &src[start..start + end]
    }

    // c2144 (a16-038): `ItemSlot.DrawItemIcon` takes `frame = value.Frame()`
    // then replaces it with `drawAnimation.GetFrame(value, frameCounterOverride)`
    // (`ItemSlot.cs:2861-2871`); the cropped frame drives the `sizeLimit`
    // clamp (`:2978-2981`) and the `frame.Size()/2` origin (`:2886`). The 698
    // jar icon must read the frame through `ui::slot::item_icon_rect` with
    // the 60 Hz animation clock, not the whole `Item_<id>` sheet.
    #[test]
    fn c2144_jar_item_icon_uses_the_animated_frame() {
        let body = src_body("fn draw_dead_cells_jar(");
        assert!(
            body.contains("item_icon_rect("),
            "the jar icon must resolve the animated DrawItemIcon frame"
        );
        assert!(
            body.contains("(anim_time * 60.0) as u32"),
            "the animation frame clock is the global 60 Hz tick count"
        );
        assert!(
            body.contains("jar_icon_scale(iw, ih, num10"),
            "the sizeLimit clamp must use the cropped frame dimensions"
        );
        assert!(
            !body.contains("lookups.item_icon("),
            "the whole multi-frame Item_<id> sheet must not be drawn"
        );
    }

    // c2144 (a16-038): the clamp over the animated frame size
    // (`ItemSlot.cs:2878-2881`). A food sheet (16x48,
    // `DrawAnimationVertical(int.MaxValue, 3)`, `Main.cs:3881-3885`) crops to
    // a 16x14 frame (`DrawAnimationVertical.cs:65-66`: `Height -= 2`), which
    // no longer clamps under sizeLimit 22 (the whole strip would be 22/48).
    #[test]
    fn c2144_jar_icon_scale_clamps_the_animated_frame() {
        let whole = jar_icon_scale(16.0, 48.0, 22.0, 1, 1.0);
        assert!((whole - 22.0 / 48.0).abs() < 1e-6);
        assert_eq!(jar_icon_scale(16.0, 14.0, 22.0, 1, 1.0), 1.0);
        assert!((jar_icon_scale(16.0, 30.0, 18.0, 1, 1.0) - 0.6).abs() < 1e-6);
        // `if (item.type == 5669 && sizeLimit == 20f) num = 0.5f;` (`:2982-2985`).
        assert_eq!(jar_icon_scale(16.0, 14.0, 20.0, 5669, 1.0), 0.5);
        // `finalDrawScale = scale * num` (`:2986`), `scale` prefix-multiplied.
        assert!((jar_icon_scale(16.0, 14.0, 18.0, 1, 1.12) - 1.12).abs() < 1e-6);
    }

    // c2142 (a16-123): `TileDrawing.cs:9803` draws the flame tail with the
    // cell's `tileSpriteEffect`; `GetTileDrawData` sets `FlipHorizontally`
    // for 270/271/581 on even x (`:5643-5670`; 660 `:5672-5696`), so the
    // flame/glow uv must be mirrored with `flip_uv(fuv, dd.flip)` like the
    // base tile quad (`:9711`).
    #[test]
    fn c2142_flame_tail_honours_the_tile_flip() {
        let body = src_body("fn draw_vine_cell(");
        let flame = body
            .find("if let Some(fuv) = flame_uv(fx, fy)")
            .expect("flame tail block");
        let tail = &body[flame..];
        let push = tail.find("push_sprite_origin_rot(").expect("flame push");
        assert!(
            tail[..push].contains("flip_uv(fuv, dd.flip)"),
            "the flame uv must be horizontally flipped with the cell"
        );
    }

    // c2143 (a16-124): both 698 lid rows draw `tileDrawTexture`
    // (`TileDrawing.cs:9769`, `:9787`) = `GetTileDrawTexture(tile2, i, j)`
    // (`:9696`) — the paint-system recolour when `tile.color() != 0`
    // (`:1500-1512`) — so both must push through the painted path with the
    // cell's PaintID, like the base tile (`:9711`).
    #[test]
    fn c2143_painted_jar_lid_rows_use_the_painted_sheet() {
        let body = src_body("fn draw_dead_cells_jar(");
        assert_eq!(
            body.matches("push_sprite_origin_rot_paint(").count(),
            2,
            "the +92 and +46 lid rows must both use the painted push"
        );
        assert!(
            !body.contains("push_sprite_origin_rot("),
            "neither lid row may bypass the paint system"
        );
        assert_eq!(
            body.matches("sw.origin, tile.paint(),").count(),
            2,
            "both lid rows pass the cell's PaintID"
        );
    }

    // c20129: the 698 jar lid rarity is the PREFIX-shifted `item.rare`
    // (`Item.Prefix`, `Item.cs:582-597`; `TEDeadCellsDisplayJar.cs:50-51`/
    // `:82-83`), not the base registry row (`TileDrawing.cs:9749`). Item 1
    // (rare 0) + prefix 4 "Massive" shifts rare to 2; the expert item 3097's
    // `expert` flag survives the prefix shift.
    #[test]
    fn c20129_jar_lid_rare_carries_the_prefix_shift() {
        use tr_core::tile_entities::TeItem;
        let base = crate::registry::get(1).expect("item 1 row");
        assert_eq!(base.rare, 0);
        assert_eq!(
            crate::prefix::prefixed_stats(1, 4).expect("item 1 row").rare,
            2
        );
        assert_eq!(jar_item_rare(TeItem { kind: 1, prefix: 0, stack: 1 }), (0, false));
        assert_eq!(jar_item_rare(TeItem { kind: 1, prefix: 4, stack: 1 }), (2, false));
        assert_eq!(jar_item_rare(TeItem { kind: 3097, prefix: 8, stack: 1 }), (-1, true));
        // Unregistered kind keeps the empty-jar fallback (0, false).
        assert_eq!(jar_item_rare(TeItem { kind: 0, prefix: 0, stack: 1 }), (0, false));
    }

    // c20130: the -13 master rarity reads the live `Main.masterColor`
    // (`TileDrawing.cs:9757`), threaded through `LightParams::master_color`.
    #[test]
    fn c20130_jar_master_colour_uses_the_live_master_color() {
        assert_eq!(jar_rarity_color(-13, false, [0, 0, 0], 0.5), [255, 100, 0]);
        assert_eq!(jar_rarity_color(-13, false, [0, 0, 0], 1.0), [255, 200, 0]);
        let body = src_body("fn draw_dead_cells_jar(");
        assert!(
            body.contains("jar_rarity_color(rare, expert, params.disco, params.master_color)"),
            "the -13 lid colour must read params.master_color, not a literal 1.0"
        );
        assert_eq!(tr_core::lighting::LightParams::default().master_color, 1.0);
    }

    // c20132/c20133: the 698 jar icon runs the full `ItemSlot.DrawItemIcon`
    // chain (`ItemSlot.cs:2880-2954`): `GetItemLight` scale2 in
    // `finalDrawScale`, `GetAlpha`, the `item.color` second pass, the glowMask
    // overlay and the `TrapSigned`/`DrawUnsafeIndicator` badges.
    #[test]
    fn c20132_c20133_jar_icon_runs_the_full_draw_item_icon_chain() {
        let body = src_body("fn draw_dead_cells_jar(");
        for needle in [
            "get_item_light(",
            "* scale2",
            "item_get_alpha(",
            "te_item_color(",
            "item_get_color(",
            "item_glow_active(",
            "item_glow_tint(",
            "item_trap_signed(",
            "item_draw_unsafe_indicator(",
        ] {
            assert!(body.contains(needle), "jar icon chain must contain `{needle}`");
        }
        // No UI-range push and only the world `push_sprite` base/tail passes.
        assert!(!body.contains("push_ui_sprite"));
        assert!(body.matches("r.push_sprite(").count() >= 4);
    }

    // A07-0078 — recorded deviation (docs/ANALYSIS.md "Audit 7 MultiTileVine
    // per-cell `_rand.Next(4)` order"): C# rolls `flag5 = _rand.Next(4) == 0`
    // inside the per-object bucket loop of `DrawMultiTileVinesInWind`
    // (`TileDrawing.cs:9657-9691`: `for (int i = topLeftX; i < topLeftX +
    // sizeX; i++)` outer, `for (int j = topLeftY; j < topLeftY + sizeY; j++)`
    // inner) during `PostDrawTiles(false)` (`:426`), while the live port rolls
    // in the row-major tile walk's `special_chain` (`render/tiles.rs`) and
    // only replays the sprites at the deferred seam. This pin ASSERTS the
    // current deviation so the RNG stream is not claimed to match C#; if it
    // fails, the roll moved (hopefully into the bucket-ordered replay).
    #[test]
    fn a07_0078_vine_rand4_roll_stays_in_walk_row_major_order() {
        // Walk row-major (y outer, x inner) vs C# bucket (x outer, y inner)
        // disagree for every 2D object (2x2 / 3x3 / 4x3 / 2x3); the 1-wide
        // (1x2 / 1x3) and 1x1 kinds have identical orders by shape.
        let walk = |tlx: i32, tly: i32, sx: i32, sy: i32| -> Vec<(i32, i32)> {
            let mut v = Vec::new();
            for y in tly..tly + sy {
                for x in tlx..tlx + sx {
                    v.push((x, y));
                }
            }
            v
        };
        let bucket = |tlx: i32, tly: i32, sx: i32, sy: i32| -> Vec<(i32, i32)> {
            let mut v = Vec::new();
            for x in tlx..tlx + sx {
                for y in tly..tly + sy {
                    v.push((x, y));
                }
            }
            v
        };
        for (kind, (sx, sy)) in [(34u16, (3, 3)), (454, (4, 3)), (95, (2, 2)), (465, (2, 3))] {
            assert_eq!(multi_tile_vine_size(kind), (sx, sy), "kind {kind} size");
            assert_ne!(
                walk(10, 20, sx, sy),
                bucket(10, 20, sx, sy),
                "kind {kind}: the row-major walk order differs from the C# x-outer/y-inner \
                 bucket order for {sx}x{sy}"
            );
        }
        // Source pin: the production `_rand.Next(4)` roll lives inside the
        // walk's `special_chain` (predicate includes the MultiTileVine kinds),
        // before the vine dispatch arm, and the arm burns no roll of its own.
        let raw: &'static str = include_str!("tiles.rs");
        let src = raw.replace("\r\n", "\n");
        let body = &src[src.find("pub(crate) fn draw_tiles(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        let chain = body
            .find("let special_chain: Option<[u8; 4]> = if tile.kind == 27")
            .expect("special_chain");
        let pred = &body[chain..chain + body[chain..].find("{\n").expect("if body brace")];
        assert!(
            pred.contains("|| crate::render::multi_tile_vines::is_multi_tile_vine(tile.kind)")
                && pred.contains("|| windy_grass"),
            "special_chain still includes the MultiTileVine kinds (walk roll)"
        );
        let roll = body
            .find("let hit_s = tile_draw_rand.next_max(4) == 0;")
            .expect("walk _rand.Next(4) roll");
        let arm = body
            .find("} else if crate::render::multi_tile_vines::is_multi_tile_vine(tile.kind) {")
            .expect("MultiTileVine dispatch arm");
        let push = body
            .find("deferred_vines.push(VineCellDeferred")
            .expect("deferred vine record");
        assert!(
            chain < roll && roll < arm && arm < push,
            "A07-0078 deviation: the vine Next(4) roll is consumed in the row-major \
             walk's special_chain, not in the deferred bucket replay"
        );
        let arm_end = arm + body[arm..].find("} else if windy_grass {").expect("windy arm");
        assert!(
            !body[arm..arm_end].contains("next_max"),
            "the vine arm itself burns no roll (it reads special_chain's light)"
        );
        // Both deferred replay sites draw only — no `_rand` draw at the
        // PostDrawTiles(false) seam (fused `All` seam and split ScreenExtras).
        let replay = body
            .find("for v in deferred_vines.drain(..) {")
            .expect("fused PostDrawTiles(false) vine replay");
        let replay_end = replay
            + body[replay..]
                .find("for g in deferred_grass.drain(..) {")
                .expect("deferred grass replay");
        let replay_src = &body[replay..replay_end];
        assert!(
            replay_src.contains("draw_vine_cell(")
                && !replay_src.contains("tile_draw_rand")
                && !replay_src.contains("next_max"),
            "the fused seam replays vine cells without rolling"
        );
        let split = body
            .find("for v in std::mem::take(&mut scratch.multi_tile_vines) {")
            .expect("split ScreenExtras vine replay");
        let split_end = split
            + body[split..]
                .find("if tile_filter == TileFilter::ScreenExtras && !scratch.multi_tile_grass.is_empty()")
                .expect("split grass replay");
        let split_src = &body[split..split_end];
        assert!(
            split_src.contains("draw_vine_cell(")
                && !split_src.contains("tile_draw_rand")
                && !split_src.contains("next_max"),
            "the ScreenExtras seam replays vine cells without rolling"
        );
        // The C#-ordered body already exists in the unwired g31 drains
        // (`tile_drains::multi_tile_vines_in_wind`: x-outer / y-inner loop,
        // `rng.next_max(4)` at `:9684`) and is the merge target.
        let drains: &'static str = include_str!("tile_drains.rs");
        let f = drains
            .find("pub(crate) fn multi_tile_vines_in_wind(")
            .expect("g31 drain body");
        let seg = &drains[f..];
        let ix = seg
            .find("for i in top_left_x..top_left_x + size_x {")
            .expect("x-outer loop");
        let jy = seg
            .find("for j in top_left_y..top_left_y + size_y {")
            .expect("y-inner loop");
        let drain_roll = seg
            .find("let can_do_dust = rng.next_max(4) == 0;")
            .expect("drain Next(4) roll");
        assert!(
            ix < jy && jy < drain_roll,
            "the unwired drain uses the C# x-outer/y-inner order with the roll inside"
        );
    }
}
