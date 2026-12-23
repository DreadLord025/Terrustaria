//! Runtime readers for Terraria's original `.xnb` content, ported from the
//! original pipeline (`tools/XnbExtract` for the container, `decompiled-libs/ReLogic`
//! for `DynamicSpriteFontReader`).

pub mod adpcm;
pub mod dxt;
pub mod effect;
pub mod font;
pub mod lzx;
pub mod sound;
pub mod texture;
pub mod xact;
pub mod xnb;

pub use adpcm::decode_msadpcm;
pub use adpcm::AdpcmBlockInfo;
pub use effect::load_effect_pass_names;
pub use font::{load_font, DynamicSpriteFont, FontPage, Glyph};
pub use sound::{load_sound, Sound};
pub use texture::{load_texture, RgbaImage};
pub use xact::{
    parse_sound_bank, parse_wave_bank_entries, parse_wave_bank_entry, Codec, MiniFormat,
    XactSoundBank, XactWaveBank, XactWaveBankEntry,
};

/// Resolves the retail Content root shared by the decode pins. Panics instead of
/// silently passing when `TR_CONTENT` is unset: those tests are `#[ignore]`d, so a
/// green (non-ignored) result must mean the pixels were actually decoded.
#[cfg(test)]
fn content_root() -> std::path::PathBuf {
    std::path::PathBuf::from(
        std::env::var_os("TR_CONTENT").expect("TR_CONTENT must point at a retail Content dir"),
    )
}

#[cfg(test)]
mod tests {
    /// FNV-1a over the decoded RGBA of `Images/Tiles_0.xnb` from the retail 1.4.5.8
    /// copy. This pins the runtime decoder to the pixels verified against the
    /// original extraction (0-diff before the PNGs were removed).
    #[test]
    #[ignore = "requires TR_CONTENT + retail Content assets"]
    fn decodes_tiles_deterministically() {
        let dir = crate::content_root();
        let img = crate::load_texture(dir.join("Images/Tiles_0.xnb")).expect("Tiles_0");
        assert_eq!((img.width, img.height), (288, 270));
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in &img.pixels {
            h ^= *b as u64;
            h = h.wrapping_mul(0x100_0000_01b3);
        }
        println!("Tiles_0 fnv {h:016x}");
        assert_eq!(h, HASH);
    }

    const HASH: u64 = 0xdb76_2213_37e7_e205;

    /// FNV of the decoded `Images/Misc/noise` RGBA (pinned by
    /// `test_DW_2_3_noise_xnb_decodes` against the retail `.xnb`).
    const NOISE_HASH: u64 = 0xf3ed_720d_4478_1edd;

    /// Pins the P4 minimap/boss-bar sheet sizes decoded from the retail
    /// `.xnb`s (the whole-UI P4 research §C/§H): the Default frame 256x264,
    /// the three Default buttons 18x18 and `UI_BossBar` 516x348. The geometry
    /// in `tr-app/src/ui/minimap.rs` hard-codes no sheet size — it reads
    /// `SheetRect::width/height` like `Button.Size` does (`MinimapFrame.cs:24`)
    /// — so this is the runtime pin that the geometry tables and the shipped
    /// assets cannot drift apart.
    #[test]
    #[ignore = "requires TR_CONTENT + retail Content assets"]
    fn decodes_minimap_and_boss_bar_sheets_at_the_pinned_sizes() {
        let dir = crate::content_root();
        let frame = crate::load_texture(dir.join("Images/UI/Minimap/Default/MinimapFrame.xnb"))
            .expect("MinimapFrame");
        assert_eq!((frame.width, frame.height), (256, 264));
        for name in ["MinimapButton_Reset", "MinimapButton_ZoomIn", "MinimapButton_ZoomOut"] {
            let img = crate::load_texture(dir.join(format!("Images/UI/Minimap/Default/{name}.xnb")))
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!((img.width, img.height), (18, 18), "{name}");
        }
        let boss = crate::load_texture(dir.join("Images/UI/UI_BossBar.xnb")).expect("UI_BossBar");
        assert_eq!((boss.width, boss.height), (516, 348));
    }

    /// Pins the P6 front-end sheet sizes decoded from the retail `.xnb`s
    /// (the whole-UI P6 plan's Uncertainty-1 table, load-bearing rows). The
    /// card/creation geometry reads `SheetRect::width/height` at runtime like
    /// `UIImageButton.cs:30-33` does, so this is the pin that keeps the
    /// geometry tables and the shipped assets from drifting apart.
    #[test]
    #[ignore = "requires TR_CONTENT + retail Content assets"]
    fn decodes_p6_front_end_sheets_at_the_pinned_sizes() {
        let dir = crate::content_root();
        let cases: &[(&str, u32, u32)] = &[
            ("UI/ButtonPlay", 22, 22),
            ("UI/PlayerBackground", 59, 58),
            ("UI/InnerPanelBackground", 24, 27),
            ("UI/Divider", 8, 4),
            ("UI/IconPlayedBefore", 25, 28),
            ("UI/CharCreation/CategoryPanel", 44, 44),
            ("UI/CharCreation/SmallPanel", 32, 32),
            ("UI/CharCreation/PanelGrayscale", 44, 44),
            ("UI/WorldCreation/PreviewBorder", 84, 84),
            ("UI/WorldCreation/PreviewDifficultyNormal1", 76, 76),
            ("UI/VK_Shift", 26, 26),
            ("UI/VK_Backspace", 54, 26),
        ];
        for (name, w, h) in cases {
            let img = crate::load_texture(dir.join(format!("Images/{name}.xnb")))
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!((img.width, img.height), (*w, *h), "{name}");
        }
    }

    /// AUDIT 4 c27184: non-ignored synthetic golden that drives the compressed
    /// XNB path (header -> LZX Uncompressed block -> reader table -> Texture2D
    /// DXT1 and DynamicSpriteFont payloads) in CI, where the retail pins above
    /// are `#[ignore]`d for want of TR_CONTENT.
    #[test]
    fn synthetic_compressed_xnb_round_trips_lzx_dxt_and_font() {
        fn seven(out: &mut Vec<u8>, mut v: u32) {
            loop {
                let b = (v & 0x7F) as u8;
                v >>= 7;
                if v == 0 {
                    out.push(b);
                    return;
                }
                out.push(b | 0x80);
            }
        }
        fn body(readers: &[&str], payload: &[u8]) -> Vec<u8> {
            let mut b = Vec::new();
            seven(&mut b, readers.len() as u32); // reader count
            for reader in readers {
                seven(&mut b, reader.len() as u32);
                b.extend_from_slice(reader.as_bytes());
                b.extend_from_slice(&0i32.to_le_bytes()); // reader version
            }
            seven(&mut b, 0); // shared resources
            seven(&mut b, 1); // type id
            b.extend_from_slice(payload);
            b
        }
        // LZX stream with one Uncompressed block (type 3) under the 0xFF frame
        // header: bitstream = 1-bit intel flag 0 | 3-bit type 3 | 16-bit
        // block_length hi | 8-bit lo | 4 pad bits, then raw R0/R1/R2 and bytes.
        fn compressed_xnb(body: &[u8]) -> Vec<u8> {
            let frame = body.len() as u16;
            let block_size = 16 + frame;
            let mut stream = vec![0xFFu8];
            stream.extend_from_slice(&frame.to_be_bytes());
            stream.extend_from_slice(&block_size.to_be_bytes());
            let bits = (3u32 << 28)
                | ((frame as u32 >> 8) << 12)
                | ((frame as u32 & 0xFF) << 4);
            stream.extend_from_slice(&((bits >> 16) as u16).to_le_bytes());
            stream.extend_from_slice(&(bits as u16).to_le_bytes());
            for r in [1u32, 1, 1] {
                stream.extend_from_slice(&r.to_le_bytes());
            }
            stream.extend_from_slice(body);
            let mut raw = b"XNBw".to_vec();
            raw.push(5); // version
            raw.push(0x80); // LZX-compressed
            raw.extend_from_slice(&((14 + stream.len()) as i32).to_le_bytes());
            raw.extend_from_slice(&(body.len() as i32).to_le_bytes());
            raw.extend_from_slice(&stream);
            raw
        }

        // 4x4 DXT1 texture: one block, c0 = 0xF800 (red), c1 = 0, indices 0.
        let mut tex = Vec::new();
        for v in [4i32, 4, 4, 1, 8] {
            tex.extend_from_slice(&v.to_le_bytes());
        }
        tex.extend_from_slice(&[0x00, 0xF8, 0x00, 0x00, 0, 0, 0, 0]);
        let raw = compressed_xnb(&body(
            &["Microsoft.Xna.Framework.Content.Texture2DReader"],
            &tex,
        ));
        let xnb = crate::xnb::XnbFile::read(&raw).expect("compressed XNB container");
        assert!(xnb.asset_reader().expect("reader").contains("Texture2DReader"));
        let mut br = crate::xnb::ByteReader::new(&xnb.payload);
        let img = crate::texture::read_texture_with(&mut br, crate::texture::TextureLayout::FormatFirst)
            .expect("DXT1 texture");
        assert_eq!((img.width, img.height), (4, 4));
        assert_eq!(img.pixels.len(), 64);
        assert!(
            img.pixels.chunks_exact(4).all(|p| p == [255u8, 0, 0, 255].as_slice()),
            "DXT1 block decodes to opaque red"
        );

        // Font: 1 page 8x8 DXT3 (four 64-byte blocks) with one glyph 'A'.
        let mut font = Vec::new();
        font.extend_from_slice(&2.5f32.to_le_bytes());
        font.extend_from_slice(&29i32.to_le_bytes());
        seven(&mut font, 42); // default char '*'
        font.extend_from_slice(&1i32.to_le_bytes()); // page count
        seven(&mut font, 2); // RID_TEXTURE
        for v in [5i32, 8, 8, 1, 64] {
            font.extend_from_slice(&v.to_le_bytes());
        }
        for _ in 0..4 {
            font.extend_from_slice(&[0xFF; 8]); // 4-bit alpha 15 per pixel
            font.extend_from_slice(&[0x00, 0xF8, 0x00, 0x00, 0, 0, 0, 0]); // red block
        }
        for (rid, rect) in [(3u32, [0i32, 0, 4, 4]), (3, [0, 0, 4, 4])] {
            seven(&mut font, rid);
            font.extend_from_slice(&1i32.to_le_bytes());
            for v in rect {
                font.extend_from_slice(&v.to_le_bytes());
            }
        }
        seven(&mut font, 5); // RID_CHAR_LIST
        font.extend_from_slice(&1i32.to_le_bytes());
        font.push(b'A');
        seven(&mut font, 7); // RID_VECTOR3_LIST
        font.extend_from_slice(&1i32.to_le_bytes());
        for v in [1.0f32, 2.0, 3.0] {
            font.extend_from_slice(&v.to_le_bytes());
        }
        let raw = compressed_xnb(&body(
            &[
                "ReLogic.Content.Readers.DynamicSpriteFontReader",
                "Microsoft.Xna.Framework.Content.Texture2DReader",
                "Microsoft.Xna.Framework.Content.ListReader`1[[Microsoft.Xna.Framework.Rectangle, Microsoft.Xna.Framework]]",
                "Microsoft.Xna.Framework.Content.ListReader`1[[Microsoft.Xna.Framework.Vector2, Microsoft.Xna.Framework]]",
                "Microsoft.Xna.Framework.Content.ListReader`1[[System.Char, System.Private.CoreLib]]",
                "System.StringReader",
                "Microsoft.Xna.Framework.Content.ListReader`1[[Microsoft.Xna.Framework.Vector3, Microsoft.Xna.Framework]]",
            ],
            &font,
        ));
        let xnb = crate::xnb::XnbFile::read(&raw).expect("compressed font XNB");
        assert!(xnb.asset_reader().expect("reader").contains("DynamicSpriteFontReader"));
        let parsed = crate::font::read_font(&xnb.readers, &xnb.payload).expect("font payload");
        assert_eq!(parsed.spacing, 2.5);
        assert_eq!(parsed.line_spacing, 29);
        assert_eq!(parsed.default_char, '*');
        assert_eq!(parsed.pages.len(), 1);
        let page = &parsed.pages[0];
        assert_eq!((page.format, page.width, page.height), (5, 8, 8));
        assert_eq!(page.mip0.len(), 64);
        assert_eq!(page.glyphs.len(), 1);
        assert_eq!(page.glyphs[0].ch, 'A');
        assert_eq!(page.glyphs[0].src, [0, 0, 4, 4]);
        assert_eq!(page.glyphs[0].pad, [0, 0, 4, 4]);
        assert_eq!(page.glyphs[0].kerning, [1.0, 2.0, 3.0]);
    }

    /// Pins the tile-flame and tile-glow sheet sizes decoded from the retail
    /// `.xnb`s (`TILE-DRAW-2`): `TextureAssets.Flames` (`Images/Flame_0..17`,
    /// `AssetInitializer.cs:687-690`) and the glow sheets
    /// `DrawSingleTile_Flames` draws (`Images/Glow_{id}` per
    /// `AssetInitializer.cs:657-660`, plus the named jar/timer sheets). The
    /// flame pass reads frame coordinates straight off the tile into these
    /// sheets (`TileDrawing.cs:2745`, `:2847`), so the decoded sizes are the
    /// pin that keeps the port's frame math and the shipped assets from
    /// drifting apart — e.g. the torch sheet 132x528 holds the 22 px frame
    /// grid six columns wide, and the moondial `Glow_335` 36x432 holds eight
    /// 54 px moon-phase rows.
    /// DW-2.3: `Images/Misc/noise` — the noise image every M1 screen filter binds
    /// (`ScreenEffectInitializer.cs:30-40`) — decodes at its retail size with the
    /// pixels pinned by FNV (the `decodes_tiles_deterministically` pattern).
    /// `ScreenShaderData.cs:175-177` gives it LinearWrap because 256x256 is POT.
    #[test]
    #[ignore = "requires TR_CONTENT + retail Content assets"]
    fn test_DW_2_3_noise_xnb_decodes() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/Content/Images/Misc/noise.xnb"
        );
        let img = crate::load_texture(std::path::PathBuf::from(path))
            .unwrap_or_else(|e| panic!("noise.xnb at {path}: {e}"));
        assert_eq!((img.width, img.height), (256, 256));
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in &img.pixels {
            h ^= *b as u64;
            h = h.wrapping_mul(0x100_0000_01b3);
        }
        println!("noise fnv {h:016x}");
        assert_eq!(h, NOISE_HASH);
    }

    #[test]
    #[ignore = "requires TR_CONTENT + retail Content assets"]
    fn decodes_flame_and_glow_sheets_at_the_pinned_sizes() {
        let dir = crate::content_root();
        let cases: &[(&str, u32, u32)] = &[
            ("Flame_0", 132, 528),
            ("Flame_1", 36, 1412),
            ("Flame_2", 142, 2016),
            ("Flame_3", 214, 2000),
            ("Flame_4", 70, 2048),
            ("Flame_5", 18, 22),
            ("Flame_6", 34, 34),
            ("Flame_7", 72, 324),
            ("Flame_8", 86, 248),
            ("Flame_9", 54, 378),
            ("Flame_10", 54, 216),
            ("Flame_11", 54, 270),
            ("Flame_12", 54, 648),
            ("Flame_13", 70, 2014),
            ("Flame_14", 106, 72),
            ("Flame_15", 864, 324),
            ("Flame_16", 18, 22),
            ("Flame_17", 18, 22),
            ("Glow_131", 54, 684),
            ("Glow_291", 108, 36),
            ("Glow_293", 54, 756),
            ("Glow_295", 18, 234),
            ("Glow_296", 36, 468),
            ("Glow_297", 486, 108),
            ("Glow_298", 108, 90),
            ("Glow_299", 324, 108),
            ("Glow_300", 54, 684),
            ("Glow_325", 36, 54),
            ("Glow_334", 48, 58),
            ("Glow_335", 36, 432),
            ("FireflyJar", 108, 36),
            ("LightningBugJar", 108, 36),
            ("XmasLight", 108, 72),
            ("Timer", 90, 36),
            ("SunAltar", 54, 36),
            ("jellyfishBowl1", 36, 360),
            ("jellyfishBowl2", 36, 360),
            ("jellyfishBowl3", 36, 360),
        ];
        for (name, w, h) in cases {
            let img = crate::load_texture(dir.join(format!("Images/{name}.xnb")))
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!((img.width, img.height), (*w, *h), "{name}");
        }
    }
}

/// One-off debug aid (NOT a pin): dumps the decoded RGBA of `Flame_0` and
/// `Tiles_4` for external pixel diffs. It is `#[ignore]`d so a normal test
/// run never writes files, and the target directory comes from
/// `TR_TILE_DUMP` (created on demand) instead of a hardcoded Desktop path;
/// a missing env var or a failed decode/write fails readably instead of
/// panicking an ordinary run.
#[cfg(test)]
mod tmp_dump {
    #[test]
    #[ignore = "debug aid: requires TR_CONTENT + TR_TILE_DUMP"]
    fn dump_flame0_tiles4_rgba() {
        let dir = crate::content_root();
        let out_dir = std::path::PathBuf::from(
            std::env::var_os("TR_TILE_DUMP")
                .expect("TR_TILE_DUMP must name the output directory for the RGBA dump"),
        );
        std::fs::create_dir_all(&out_dir).expect("create TR_TILE_DUMP");
        for (name, out) in [("Flame_0", "flame0.rgba"), ("Tiles_4", "tiles4.rgba")] {
            let img = crate::load_texture(dir.join(format!("Images/{name}.xnb")))
                .unwrap_or_else(|e| panic!("{name} decode: {e}"));
            std::fs::write(out_dir.join(out), &img.pixels)
                .unwrap_or_else(|e| panic!("{out} write: {e}"));
            println!("{name} {}x{}", img.width, img.height);
        }
    }
}
