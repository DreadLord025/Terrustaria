//! TILE-DRAW-2 glow bind (W4-f15): `DrawSingleTile`'s `glowTexture` draw
//! (`TileDrawing.cs:1361-1421`) — the SECOND `GetTileDrawData` switch's
//! glow record (`drawdata_cases_a::GlowData`) bound to its GlowMask sheet
//! and drawn right after the cell sprite + `DrawSingleTile_Flames`
//! (the flames hook runs inside `DrawBasicTile`, `:1743`; the glow bind
//! follows it at `:1361`).
//!
//! Order and maths, verbatim:
//! * 412 LunarCraftingStation cross-fade (`:1363-1375`): two draws, rows
//!   `tileFrame[412]/60` and `(row+1)%4` at `+row*54` rect Y, colours
//!   `glowColor*(1-t)` / `glowColor*t` with `t = (tileFrame%60)/60f` —
//!   XNA's per-byte truncating float scale (both truncation steps ride
//!   `special_tiles::xna_scale_color`).
//! * Everything else (`:1376-1420`): ONE draw at
//!   `(tileX*16 - (tileWidth-16)/2, tileY*16 + tileTop)` — note this is
//!   NOT the sprite's `vector`: no halfBrickHeight, no draw_dx/dy, and no
//!   `DoNotAdjustDrawPositionBasedOnTileWidth` exemption (711's glow
//!   centres even though its sprite does not).
//! * Platforms (`TileID.Sets.Platforms`) use the sprite anchor `vector`
//!   instead (`:1379-1382`), and a sloped platform adds a second glow
//!   side-fill one cell below (`:1385-1419`) with the SAME neighbour
//!   gates and X picks as `DrawBasicTile`'s side-fill (`:1544`/`:1554` —
//!   shared decision: `special_tiles::platform_side_fill`), keeping the
//!   glow rect's Y/size (`:1393-1401`/`:1407-1415`). The neighbour
//!   `invisibleBlock()` reads use `FillNeighbor::from_world`, i.e. the real
//!   Echo-coating bit (`World::invisible_block`), matching both sides of
//!   the C# gate (`:1391`/`:1405`, same as `DrawBasicTile`'s arm). The
//!   gate's trailing `tile` clauses read the BELOW cell — the C# `Tile
//!   tile = Main.tile[tileX, tileY + 1]` local shadows the drawn cell
//!   (`:1387`, as `:1539`).
//!
//! Sheet binding: `mask > 0` → `Images/Glow_{mask}`
//! (`AssetInitializer.cs:657-660`); `mask == 0` is the tile-sheet sentinel
//! (637's `GetTileDrawTexture` — the cell's PAINTED sheet, honoured through
//! the paint shader — and 711's `TextureAssets.Tile[711]`, `:5022`, which
//! never takes paint).
//!
//! Layer targets (S1-G-13): the main glow arms `SetLayer(Layer_Tiles, 1)`
//! (`:1383`) and the sloped-platform side-fill arms
//! `SetLayer(Layer_BehindTiles, 1)` (`:1402`/`:1416`) via
//! `SpriteRenderer::set_tile_layer`. Alpha-zero tints keep alpha 0: the
//! sprite pipeline implements XNA's premultiplied AlphaBlend (`sprite.wgsl`
//! rgb-factor-One), so no flame-style alpha lift is needed.

use crate::assets;
use crate::drawdata_cases_a::GlowData;
use crate::render::entities::flip_uv;
use crate::render::special_tiles::{platform_side_fill, xna_scale_color, FillNeighbor};
use tr_core::drawdata::TileDrawData;
use tr_core::tiledata::SET_PLATFORMS;
use tr_core::{World, TILE_PX};
use tr_render::{Atlas, SpriteRenderer};

/// One neighbour snapshot for the platform side-fill gates
/// (`Main.tile[x, y+1]` etc., `TileDrawing.cs:1387-1389`); an out-of-world
/// cell reads as the empty default tile. The Echo-coating bit is the real
/// `Tile.invisibleBlock()` (`World::invisible_block`) — the C# gate reads it
/// at `:1391`/`:1405` — so this goes through [`FillNeighbor::from_world`],
/// not `from_tile`'s `false` stand-in.
fn neighbor(world: &World, x: i32, y: i32) -> FillNeighbor {
    FillNeighbor::from_world(world, x, y)
}

/// The 412 cross-fade rows/weights (`TileDrawing.cs:1365-1367`):
/// `num20 = tileFrame/60`, `num21 = (num20+1)%4`,
/// `num22 = (tileFrame%60)/60f` — draws `(num20, 1-num22)`, `(num21, num22)`.
pub(crate) fn lunar_crossfade(tile_frame: i32) -> [(i32, f32); 2] {
    let num20 = tile_frame / 60;
    let num21 = (num20 + 1) % 4;
    let num22 = (tile_frame % 60) as f32 / 60.0;
    [(num20, 1.0 - num22), (num21, num22)]
}

/// The glow draw anchor (`TileDrawing.cs:1378-1382`): the plain centred
/// `(tileX*16 - (tileWidth-16)/2, tileY*16 + tileTop)` — NOT the sprite's
/// `vector` (no halfBrickHeight / draw_dx/dy / no_width_adjust exemption) —
/// except platforms, which reuse the sprite anchor (`:1379-1381`).
pub(crate) fn glow_anchor(
    kind: u16,
    tx: i32,
    ty: i32,
    dd: &TileDrawData,
    sprite_anchor: [f32; 2],
) -> [f32; 2] {
    if SET_PLATFORMS.has(kind) {
        sprite_anchor
    } else {
        [
            tx as f32 * TILE_PX - (dd.width as f32 - 16.0) * 0.5,
            ty as f32 * TILE_PX + dd.top as f32,
        ]
    }
}

/// The PaintID a glow quad carries. Only 637's glow binds
/// `GetTileDrawTexture(tileCache, x, y)` (`:6187`), which keys the tile sheet
/// on `tile.color()` — the painted sheet the port draws through the paint
/// shader. Every other glow sheet is either a raw `GlowMask` strip (never
/// painted) or 711's raw `TextureAssets.Tile[711]` (`:5022`), so it stays 0.
fn glow_sheet_paint(world: &World, kind: u16, tx: i32, ty: i32) -> u8 {
    if kind == 637 {
        world.tile(tx, ty).map(|t| t.paint()).unwrap_or(0)
    } else {
        0
    }
}

/// `Images/Glow_{mask}` sheet names as compile-time literals: the C#
/// `TextureAssets.GlowMask[mask]` array index (`TileDrawing.cs:1198-1201`) is
/// a numeric table, so the port must not `format!` a heap `String` per tile.
/// Covers every mask the tile glow paths use: the 47 `GlowData` masks of
/// `drawdata_cases_a` (the `:1361-1421` second switch) plus the 35
/// `Main.tileGlowMask` rows of `tr_core::glowmask` (the `:1196-1360` block).
/// Sorted by mask for binary search (`mask == 0` is the tile-sheet sentinel
/// and has no `Glow_*` sheet).
pub(crate) const GLOW_MASK_NAMES: &[(u16, &str)] = &[
    (51, "Glow_51"),
    (52, "Glow_52"),
    (53, "Glow_53"),
    (54, "Glow_54"),
    (55, "Glow_55"),
    (56, "Glow_56"),
    (57, "Glow_57"),
    (58, "Glow_58"),
    (59, "Glow_59"),
    (60, "Glow_60"),
    (61, "Glow_61"),
    (62, "Glow_62"),
    (63, "Glow_63"),
    (64, "Glow_64"),
    (65, "Glow_65"),
    (66, "Glow_66"),
    (67, "Glow_67"),
    (68, "Glow_68"),
    (69, "Glow_69"),
    (88, "Glow_88"),
    (94, "Glow_94"),
    (111, "Glow_111"),
    (112, "Glow_112"),
    (113, "Glow_113"),
    (114, "Glow_114"),
    (115, "Glow_115"),
    (116, "Glow_116"),
    (117, "Glow_117"),
    (118, "Glow_118"),
    (119, "Glow_119"),
    (120, "Glow_120"),
    (121, "Glow_121"),
    (122, "Glow_122"),
    (123, "Glow_123"),
    (124, "Glow_124"),
    (125, "Glow_125"),
    (126, "Glow_126"),
    (127, "Glow_127"),
    (130, "Glow_130"),
    (201, "Glow_201"),
    (202, "Glow_202"),
    (214, "Glow_214"),
    (215, "Glow_215"),
    (243, "Glow_243"),
    (258, "Glow_258"),
    (259, "Glow_259"),
    (260, "Glow_260"),
    (261, "Glow_261"),
    (262, "Glow_262"),
    (263, "Glow_263"),
    (264, "Glow_264"),
    (265, "Glow_265"),
    (267, "Glow_267"),
    (268, "Glow_268"),
    (269, "Glow_269"),
    (270, "Glow_270"),
    (289, "Glow_289"),
    (311, "Glow_311"),
    (312, "Glow_312"),
    (313, "Glow_313"),
    (314, "Glow_314"),
    (315, "Glow_315"),
    (326, "Glow_326"),
    (327, "Glow_327"),
    (329, "Glow_329"),
    (330, "Glow_330"),
    (333, "Glow_333"),
    (336, "Glow_336"),
    (337, "Glow_337"),
    (338, "Glow_338"),
    (339, "Glow_339"),
    (340, "Glow_340"),
    (341, "Glow_341"),
    (348, "Glow_348"),
    (349, "Glow_349"),
    (353, "Glow_353"),
    (359, "Glow_359"),
    (362, "Glow_362"),
    (368, "Glow_368"),
    (369, "Glow_369"),
    (371, "Glow_371"),
];

/// `Glow_{mask}` as a `&'static str` (no allocation); `None` for `mask == 0`
/// (the tile-sheet sentinel) and unknown masks.
pub(crate) fn glow_sheet_name(mask: u16) -> Option<&'static str> {
    GLOW_MASK_NAMES
        .binary_search_by_key(&mask, |&(m, _)| m)
        .ok()
        .map(|i| GLOW_MASK_NAMES[i].1)
}

/// Zero-allocation `Glow_{mask}` key into a 16-byte stack buffer (u16 is at
/// most 5 digits + the 5-byte `Glow_` prefix = 10 bytes). Fallback for masks
/// outside [`GLOW_MASK_NAMES`], so exotic ids still resolve.
fn format_glow_key(buf: &mut [u8; 16], mask: u16) -> &str {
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
    // The buffer is ASCII digits by construction.
    std::str::from_utf8(&buf[..5 + len]).unwrap_or("")
}

/// `Lookups::glow_uv` for a numeric `Main.tileGlowMask` / `GlowData.mask`
/// index: the name comes from the static [`GLOW_MASK_NAMES`] table (or the
/// stack buffer fallback), so no heap `String` is allocated per glow tile.
pub(crate) fn glow_mask_uv(
    lookups: &assets::Lookups,
    mask: u16,
    sx: i32,
    sy: i32,
    w: u32,
    h: u32,
) -> Option<[f32; 4]> {
    if let Some(name) = glow_sheet_name(mask) {
        return lookups.glow_uv(name, sx, sy, w, h);
    }
    let mut buf = [0u8; 16];
    let key = format_glow_key(&mut buf, mask);
    lookups.glow_uv(key, sx, sy, w, h)
}

/// The glow-bind draw (`TileDrawing.cs:1361-1421`). `sprite_anchor` is the
/// caller's `vector` (`:1022` — `pos + draw_dx/dy`, `+ dd.top +
/// halfBrickHeight`), used ONLY by the platform arm (`:1379-1381`); every other
/// kind re-derives the plain centred anchor (`:1378`). `tile_frame_412` is
/// `Main.tileFrame[412]` (`:1365-1367`). Returns the quad count pushed.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_tile_glow(
    r: &mut SpriteRenderer,
    lookups: &assets::Lookups,
    atlas: Option<&Atlas>,
    world: &World,
    kind: u16,
    tx: i32,
    ty: i32,
    dd: &TileDrawData,
    glow: &GlowData,
    sprite_anchor: [f32; 2],
    tile_frame_412: i32,
    show_invisible_blocks: bool,
) -> u32 {
    let [sx, sy, sw, sh] = glow.src;
    if sw <= 0 || sh <= 0 {
        return 0;
    }
    // The sheet pick: GlowMask strip or the tile's own sheet (mask 0).
    let uv = if glow.mask == 0 {
        let Some(a) = atlas else { return 0 };
        lookups
            .rect_uv(a, kind, sx, sy, sw as u32, sh as u32)
            .map(|f| f.uv)
    } else {
        glow_mask_uv(lookups, glow.mask, sx as i32, sy as i32, sw as u32, sh as u32)
    };
    let Some(uv) = uv else { return 0 };
    let uv = flip_uv(uv, dd.flip);
    let size = [sw as f32, sh as f32];
    let tint = [
        glow.color[0] as f32 / 255.0,
        glow.color[1] as f32 / 255.0,
        glow.color[2] as f32 / 255.0,
        glow.color[3] as f32 / 255.0,
    ];
    let mut quads = 0;
    if kind == 412 {
        // `:1363-1375` — the two-row cross-fade.
        let pos = glow_anchor(kind, tx, ty, dd, sprite_anchor);
        for (row, scale) in lunar_crossfade(tile_frame_412) {
            let Some(row_uv) = glow_mask_uv(
                lookups,
                glow.mask,
                sx as i32,
                sy as i32 + row * 18 * 3,
                sw as u32,
                sh as u32,
            ) else {
                continue;
            };
            let c = xna_scale_color(glow.color, scale);
            r.push_sprite(
                pos,
                size,
                flip_uv(row_uv, dd.flip),
                [
                    c[0] as f32 / 255.0,
                    c[1] as f32 / 255.0,
                    c[2] as f32 / 255.0,
                    c[3] as f32 / 255.0,
                ],
            );
            quads += 1;
        }
        return quads;
    }
    // `:1378-1382` — the plain centred anchor, or `vector` on platforms.
    let platform = SET_PLATFORMS.has(kind);
    let pos = glow_anchor(kind, tx, ty, dd, sprite_anchor);
    // 637's `GetTileDrawTexture` (`:6187`) is the painted sheet; the shader
    // recolors the texel, so no separate texture swap is needed here.
    let paint = glow_sheet_paint(world, kind, tx, ty);
    // `SetLayer(Layer_Tiles, 1)` (`:1383`): the glow overlay rides one stack
    // above the cell's tile layer.
    r.set_tile_layer(tr_render::batch::LAYER_TILES, 1);
    r.push_sprite_paint(pos, size, uv, tint, 0.0, paint);
    quads += 1;
    // `:1385-1419` — the sloped-platform glow side-fill, one cell below.
    let self_slope = world.tile(tx, ty).map(|t| t.slope()).unwrap_or(0);
    if platform && self_slope != 0 {
        if let Some(fill) = platform_side_fill(
            self_slope,
            0, // the Y is overridden below — the glow keeps its own rect Y
            &neighbor(world, tx, ty + 1),
            &neighbor(world, tx - 1, ty + 1),
            &neighbor(world, tx + 1, ty + 1),
            show_invisible_blocks,
        ) {
            // `:1393-1401`/`:1407-1415`: the fill's X pick on the GLOW
            // rect, keeping its Y/size.
            let fill_uv = if glow.mask == 0 {
                let Some(a) = atlas else { return quads };
                lookups
                    .rect_uv(a, kind, fill.src[0] as i16, sy, sw as u32, sh as u32)
                    .map(|f| f.uv)
            } else {
                glow_mask_uv(
                    lookups,
                    glow.mask,
                    fill.src[0],
                    sy as i32,
                    sw as u32,
                    sh as u32,
                )
            };
            if let Some(fill_uv) = fill_uv {
                // `SetLayer(Layer_BehindTiles, 1)` (`:1402`/`:1416`).
                r.set_tile_layer(tr_render::batch::LAYER_BEHIND_TILES, 1);
                r.push_sprite_paint(
                    [pos[0], pos[1] + 16.0],
                    size,
                    flip_uv(fill_uv, dd.flip),
                    tint,
                    0.0,
                    paint,
                );
                quads += 1;
            }
        }
    }
    quads
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The 412 cross-fade (`TileDrawing.cs:1365-1367`): frame 0 → rows
    /// (0, 1.0) / (1, 0.0); frame 90 → row 1 at 0.5 both; frame 239 →
    /// rows 3 / 0 (the `%4` wrap) at 1/60 and 59/60.
    #[test]
    fn td2_lunar_crossfade_rows_and_weights() {
        assert_eq!(lunar_crossfade(0), [(0, 1.0), (1, 0.0)]);
        assert_eq!(lunar_crossfade(90), [(1, 0.5), (2, 0.5)]);
        let f = lunar_crossfade(239);
        assert_eq!((f[0].0, f[1].0), (3, 0));
        assert!((f[0].1 - 1.0 / 60.0).abs() < 1e-6);
        assert!((f[1].1 - 59.0 / 60.0).abs() < 1e-6);
    }

    /// The glow anchor is NOT the sprite vector (`:1378`): no
    /// halfBrickHeight, no draw_dx/dy, no no_width_adjust exemption —
    /// 711's glow centres while its sprite hangs left. Platforms alone
    /// reuse the sprite anchor (`:1379-1381`).
    #[test]
    fn td2_glow_anchor_differs_from_the_sprite_vector() {
        let mut dd = TileDrawData {
            width: 18,
            height: 20,
            top: 2,
            ..Default::default()
        };
        dd.no_width_adjust = true; // 711
        let sprite = [10.0 * TILE_PX + 3.0, 20.0 * TILE_PX + 2.0 + 8.0];
        assert_eq!(
            glow_anchor(711, 10, 20, &dd, sprite),
            [10.0 * TILE_PX - 1.0, 20.0 * TILE_PX + 2.0],
        );
        // Platform 19: exactly the sprite anchor.
        assert_eq!(glow_anchor(19, 10, 20, &dd, sprite), sprite);
    }

    /// 637's glow binds `GetTileDrawTexture(tileCache, x, y)` (`:6187`), i.e.
    /// the PAINTED tile sheet — so its quad carries the cell's PaintID through
    /// the paint shader. 711's raw `TextureAssets.Tile[711]` (`:5022`) and the
    /// `GlowMask` strips never take paint.
    #[test]
    fn td2_637_glow_carries_cell_paint_only() {
        let mut w = World::new("t".into(), 40, 40);
        let i = w.index(10, 10);
        w.tiles[i].kind = 637;
        w.tiles[i].flags = tr_core::tile::FLAG_ACTIVE;
        w.tiles[i].set_paint(13);
        assert_eq!(glow_sheet_paint(&w, 637, 10, 10), 13);
        assert_eq!(glow_sheet_paint(&w, 711, 10, 10), 0);
        assert_eq!(glow_sheet_paint(&w, 637, 20, 20), 0, "empty cell");
    }

    /// The side-fill decision is SHARED with DrawBasicTile's arm
    /// (`special_tiles::platform_side_fill`): a slope-1 platform over a
    /// full stone block right-below picks X 198; an unsloped platform
    /// neighbour picks 324 (`:1393-1415`). The glow keeps its own Y/size.
    #[test]
    fn td2_platform_glow_side_fill_gate_and_x_picks() {
        let mut w = World::new("t".into(), 40, 40);
        let put = |w: &mut World, x: i32, y: i32, kind: u16, slope: u8| {
            let i = w.index(x, y);
            w.tiles[i].kind = kind;
            w.tiles[i].flags = tr_core::tile::FLAG_ACTIVE;
            w.tiles[i].set_slope(slope);
        };
        put(&mut w, 10, 10, 19, 1);
        put(&mut w, 11, 11, 1, 0); // stone below-right
        let fill = platform_side_fill(
            1,
            0,
            &neighbor(&w, 10, 11),
            &neighbor(&w, 9, 11),
            &neighbor(&w, 11, 11),
            false,
        )
        .expect("slope-1 over stone fills");
        assert_eq!(fill.src[0], 198);
        put(&mut w, 11, 11, 19, 0); // unsloped platform neighbour
        let fill = platform_side_fill(
            1,
            0,
            &neighbor(&w, 10, 11),
            &neighbor(&w, 9, 11),
            &neighbor(&w, 11, 11),
            false,
        )
        .expect("platform neighbour fills");
        assert_eq!(fill.src[0], 324);
    }

    /// A5-C0469 / `TileDrawing.cs:1198-1201`: the `Glow_{mask}` sheet pick is
    /// a numeric table lookup (`TextureAssets.GlowMask[mask]`), never a
    /// per-tile `format!` + heap `String` + string-hash lookup.
    #[test]
    fn a5_c0469_glow_mask_names_are_static_and_complete() {
        // Sorted for binary search and every literal equals `Glow_{mask}`.
        let mut prev = 0u16;
        for &(mask, name) in GLOW_MASK_NAMES {
            assert!(mask > prev, "strictly sorted at {mask}");
            prev = mask;
            assert_eq!(name, format!("Glow_{mask}"));
            assert_eq!(glow_sheet_name(mask), Some(name));
        }
        assert_eq!(glow_sheet_name(0), None, "0 is the tile-sheet sentinel");
        assert_eq!(glow_sheet_name(9999), None);
        assert_eq!(glow_sheet_name(202), Some("Glow_202")); // 412 cross-fade
        assert_eq!(glow_sheet_name(51), Some("Glow_51"));

        // Every `Main.tileGlowMask` record mask is covered.
        for &(_, mask) in tr_core::glowmask::TILE_GLOW_RECORDS {
            if mask >= 0 {
                assert!(
                    glow_sheet_name(mask as u16).is_some(),
                    "tileGlowMask record {mask} missing from the static table"
                );
            }
        }
        // Every `GlowData.mask` of the `:1361-1421` switch is covered.
        let cases = include_str!("../drawdata_cases_a.rs");
        let mut found = 0;
        let mut rest = cases;
        while let Some(at) = rest.find("mask:") {
            rest = &rest[at + 5..];
            let digits: String = rest
                .trim_start()
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if let Ok(mask) = digits.parse::<u16>() {
                if mask != 0 {
                    assert!(
                        glow_sheet_name(mask).is_some(),
                        "GlowData mask {mask} missing from the static table"
                    );
                    found += 1;
                }
            }
        }
        assert!(found >= 40, "parsed the GlowData mask census ({found})");

        // The stack fallback produces the exact same key without allocating.
        let mut buf = [0u8; 16];
        for v in [0u16, 1, 51, 202, 999, 1000, 65535] {
            assert_eq!(format_glow_key(&mut buf, v), format!("Glow_{v}"));
        }

        // `draw_tile_glow` itself must be format!-free and go through the
        // numeric helper at all three sheet picks (main, 412, side-fill).
        let src = include_str!("tile_glow.rs").replace("\r\n", "\n");
        let at = src.find("pub(crate) fn draw_tile_glow(").unwrap();
        let rest = &src[at..];
        let body = &rest[..rest.find("\n}\n").unwrap()];
        assert!(
            !body.contains(&["format", "!("].concat()),
            "draw_tile_glow must not build Glow_ names with format!"
        );
        assert_eq!(
            body.matches("glow_mask_uv(").count(),
            3,
            "main uv, 412 cross-fade uv and sloped side-fill uv"
        );
    }

    /// A5-C0469: `glow_mask_uv` resolves the numeric mask through the static
    /// table and returns the same atlas UV `Lookups::glow_uv` would.
    #[test]
    fn a5_c0469_glow_mask_uv_reads_numeric_sheet() {
        let mut lookups = assets::Lookups::default();
        lookups.atlas_size = (256, 256);
        lookups.glow_sheets.insert(
            "Glow_202",
            tr_render::SheetRect {
                x: 16,
                y: 32,
                width: 64,
                height: 128,
                plain_frame: (0, 0),
            },
        );
        let uv = glow_mask_uv(&lookups, 202, 0, 0, 16, 16).expect("Glow_202 resolves");
        assert_eq!(uv, lookups.glow_uv("Glow_202", 0, 0, 16, 16).unwrap());
        assert_eq!(uv, [16.0 / 256.0, 32.0 / 256.0, 32.0 / 256.0, 48.0 / 256.0]);
        assert!(glow_mask_uv(&lookups, 51, 0, 0, 16, 16).is_none(), "absent sheet");
    }
}
