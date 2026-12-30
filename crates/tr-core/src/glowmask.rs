//! `Main.tileGlowMask` — the per-tile-type glow-mask sheet table
//! (`Main.cs:1536` decl, `:8723` the −1 reset loop, `:1536` the
//! `new short[TileID.Count]` allocation, `:10310-10354` the assignments).
//!
//! Consumer census (W4-g35): `TileDrawing.DrawSingleTile`
//! (`TileDrawing.cs:1196-1307`) reads the table AFTER `DrawBasicTile`:
//! `!= -1` opens the glow block, `TextureAssets.GlowMask.IndexInRange(num8)`
//! swaps `drawTexture` to the glow sheet (the −2 sentinel on tile 129 fails
//! the range check and keeps the tile's own texture), then a per-type colour
//! switch (the moss colours `_lavaMossGlow`/`_kryptonMossGlow`/`_xenonMossGlow`/
//! `_argonMossGlow`/`_violetMossGlow`, the disco 627/628/692, the shimmer
//! glitter 659/667/708, the portal 209, the meteor 370/390, the lamp 350
//! cosine, the lava 717 `LavaLightA`, the 129 four-copy hsl ring, the 725
//! Noir-filter arm) and the slope/half-brick draw ladder (`:1309-1358`).
//! The `:980` flag gate (`glowTexture != null || tileGlowMask != -1 ||
//! tileFlame`) keeps glow tiles out of the black-cell merge.
//!
//! The TEXTURE BINDING + colour switch + draw ladder are TILE-DRAW-2
//! (task W4-f15); this module is the record table that binding reads.
//! Two dead colour arms are recorded for the census: `case 391`
//! (`TileDrawing.cs:1265`) and `case 718` (`:1208`) have colour arms but NO
//! `tileGlowMask` assignment anywhere in `Main.cs` — the `!= -1` gate never
//! opens for them (verbatim source state, not a port gap).
//!
//! The `DrawSingleTile_Flames` per-type glow branches (`TileDrawing.cs:
//! 2707-3514`) are a SEPARATE mechanism already ported in `flame.rs`
//! (`glow_quads`); they do not read this table.

/// One `Main.tileGlowMask[type] = mask` assignment, in source order
/// (`Main.cs:10310-10354`). The value is the C# `short` verbatim: a
/// `TextureAssets.GlowMask` index (`Images/Glow_{id}`,
/// `Initializers/AssetInitializer.cs:657-660`), or the −2 sentinel (tile 129,
/// `:10334` — `IndexInRange` fails, the glow block keeps the painted tile texture).
pub const TILE_GLOW_RECORDS: &[(u16, i16)] = &[
    (350, 94),   // :10310 — MartianConduitPlating
    (390, 130),  // :10311 — LavaLamp
    (381, 126),  // :10312 — LavaMoss
    (517, 258),  // :10313 — LavaMossBrick
    (687, 336),  // :10314 — LavaMossBlock
    (534, 259),  // :10315 — KryptonMoss
    (535, 260),  // :10316 — KryptonMossBrick
    (689, 338),  // :10317 — KryptonMossBlock
    (536, 261),  // :10318 — XenonMoss
    (537, 262),  // :10319 — XenonMossBrick
    (690, 339),  // :10320 — XenonMossBlock
    (539, 263),  // :10321 — ArgonMoss
    (540, 264),  // :10322 — ArgonMossBrick
    (688, 337),  // :10323 — ArgonMossBlock
    (625, 311),  // :10324 — VioletMoss
    (626, 312),  // :10325 — VioletMossBrick
    (691, 340),  // :10326 — VioletMossBlock
    (627, 313),  // :10327 — RainbowMoss (disco colour, TileDrawing.cs:1253)
    (628, 314),  // :10328 — RainbowMossBrick (disco colour)
    (692, 341),  // :10329 — RainbowMossBlock (disco colour)
    (370, 111),  // :10330 — MeteoriteBrick (meteor colour, TileDrawing.cs:1261)
    (429, 214),  // :10331 — WireBulb (painted-sheet swap :1271-1274)
    (209, 215),  // :10332 — Cannon (PortalHelper.GetPortalColor :1268-1269)
    (445, 214),  // :10333 — PixelBox (painted-sheet swap :1271-1274)
    (129, -2),   // :10334 — Crystals: the SENTINEL — IndexInRange(-2) fails,
                 // the glow block keeps the painted tile texture (:1276-1293)
    (633, 326),  // :10335 — AshGrass (Lerp(White, finalColor, 0.75) :1217-1218)
    (659, 348),  // :10336 — ShimmerBlock (shimmer glitter :1220-1223)
    (667, 349),  // :10337 — ShimmerBrick (shimmer glitter)
    (708, 359),  // :10338 — Shimmerfall (shimmer glitter)
    (699, 353),  // :10339 — DeadCellsPotionStation (White :1258-1259)
    (717, 362),  // :10342 — LavaCloud (LavaLightA colour :1211-1215)
    (410, 201),  // :10349 — LunarMonolith
    (509, 265),  // :10350 — VoidMonolith
    (658, 333),  // :10351 — ShimmerMonolith
    (720, 368),  // :10352 — CRTMonolith
    (721, 369),  // :10353 — RetroMonolith
    (725, 371),  // :10354 — NoirMonolith (Noir-filter arm :1295-1306)
];
// The table is COMPLETE: `Main.tileGlowMask` has exactly these 37
// assignments (`Main.cs:10310-10354`, the :10340-10341 and :10343-10348
// gaps carry tileLighted/tileSolid writes only — no glow rows).


/// `Main.tileGlowMask[type]` (`Main.cs:10310-10354`): the glow-mask sheet
/// index, or −1 (the `:8723` reset stock) for every unlisted type. Tile
/// ids beyond the table keep −1 like the C# array's untouched cells.
pub fn tile_glow_mask(kind: u16) -> i16 {
    // O(1) `match` jump table (AUDIT-5 C0635) instead of the linear record
    // scan; the `TILE_GLOW_RECORDS` table stays the source census and is
    // asserted equal to this switch for every id in the tests.
    match kind {
        350 => 94,
        390 => 130,
        381 => 126,
        517 => 258,
        687 => 336,
        534 => 259,
        535 => 260,
        689 => 338,
        536 => 261,
        537 => 262,
        690 => 339,
        539 => 263,
        540 => 264,
        688 => 337,
        625 => 311,
        626 => 312,
        691 => 340,
        627 => 313,
        628 => 314,
        692 => 341,
        370 => 111,
        429 => 214,
        209 => 215,
        445 => 214,
        129 => -2,
        633 => 326,
        659 => 348,
        667 => 349,
        708 => 359,
        699 => 353,
        717 => 362,
        410 => 201,
        509 => 265,
        658 => 333,
        720 => 368,
        721 => 369,
        725 => 371,
        _ => -1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn w4_g35_the_reset_stock_is_minus_one() {
        // `Main.cs:8723` — every cell starts −1; unlisted types stay dark.
        assert_eq!(tile_glow_mask(0), -1);
        assert_eq!(tile_glow_mask(1), -1);
        // 391/718 have colour arms in TileDrawing but NO table assignment.
        assert_eq!(tile_glow_mask(391), -1);
        assert_eq!(tile_glow_mask(718), -1);
    }

    #[test]
    fn w4_g35_the_landed_records_match_the_source() {
        assert_eq!(tile_glow_mask(350), 94); // :10310
        assert_eq!(tile_glow_mask(537), 262); // :10319
        assert_eq!(tile_glow_mask(692), 341); // :10329
        assert_eq!(tile_glow_mask(627), 313); // :10327
        assert_eq!(tile_glow_mask(129), -2); // :10334 — the sentinel
        assert_eq!(tile_glow_mask(429), 214); // :10331
        assert_eq!(tile_glow_mask(445), 214); // :10333 — the shared mask
        assert_eq!(tile_glow_mask(725), 371); // :10354 — the last row
    }

    #[test]
    fn w4_g35_the_table_is_the_complete_census() {
        // 37 assignments, Main.cs:10310-10354 — one row each, source order.
        assert_eq!(TILE_GLOW_RECORDS.len(), 37);
        let mut sorted: Vec<u16> = TILE_GLOW_RECORDS.iter().map(|&(t, _)| t).collect();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), 37, "no duplicate tile ids");
        // The mask ids stay inside GlowMaskID.Count = 384 (GlowMaskID.cs:777)
        // except the deliberate -2 sentinel.
        for &(_, m) in TILE_GLOW_RECORDS {
            assert!(m == -2 || (0..384).contains(&m), "mask {m} out of range");
        }
    }

    /// C0635 — `tile_glow_mask` is an O(1) `match` jump table and agrees with
    /// the `Main.tileGlowMask` record census for every tile id.
    #[test]
    fn a5_c0635_tile_glow_mask_matches_record_table_for_all_ids() {
        for kind in 0..=2048u16 {
            let expected = TILE_GLOW_RECORDS
                .iter()
                .find(|&&(t, _)| t == kind)
                .map_or(-1, |&(_, m)| m);
            assert_eq!(tile_glow_mask(kind), expected, "kind {kind}");
        }
        // Also check the top of the u16 range keeps the −1 reset stock.
        assert_eq!(tile_glow_mask(u16::MAX), -1);
    }
}
