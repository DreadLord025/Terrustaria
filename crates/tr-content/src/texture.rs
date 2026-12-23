//! `Texture2DReader`: decodes the embedded surface of a `.xnb` texture to RGBA8.
//! Reimplementation of the texture half of the `XnbExtract` prototype
//! (not checked into this repo).

use std::path::Path;

use anyhow::{bail, Result};

use crate::dxt;
use crate::xnb::{ByteReader, XnbFile};

#[derive(Clone)]
pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    /// RGBA8, row-major.
    pub pixels: Vec<u8>,
}

/// Field order of the texture header. `FormatFirst` matches `Texture2DWriter`
/// (format, width, height, mipCount), which the extracted `Images/*.xnb` use —
/// it is the only variant `load_texture` passes, so the other three are
/// currently unreachable (kept for other XNB writers, e.g. hand-made exports).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextureLayout {
    FormatFirst,
    /// format, mipCount, width, height.
    FormatMipsFirst,
    /// width, height, format, mipCount.
    SizeFirst,
    /// format, width, height, mipCount with the pixel bytes written directly,
    /// no per-mip byte count.
    FormatFirstBare,
}

pub fn load_texture(path: impl AsRef<Path>) -> Result<RgbaImage> {
    let raw = std::fs::read(path.as_ref())?;
    let xnb = XnbFile::read(&raw)?;
    if !xnb.asset_reader()?.contains("Texture2DReader") {
        bail!("{}: not a Texture2D asset", path.as_ref().display());
    }
    let mut br = ByteReader::new(&xnb.payload);
    read_texture_with(&mut br, TextureLayout::FormatFirst)
}

/// Exact byte length of one surface for `format`: Color = w*h*4 RGBA8;
/// DXT1 = 8 bytes per 4x4 block; DXT3/DXT5 = 16 bytes per 4x4 block.
fn surface_len(format: i32, w: u32, h: u32) -> Option<usize> {
    match format {
        0 => Some((w as usize) * (h as usize) * 4),
        4 => Some((((w + 3) / 4) as usize) * (((h + 3) / 4) as usize) * 8),
        5 | 6 => Some((((w + 3) / 4) as usize) * (((h + 3) / 4) as usize) * 16),
        _ => None,
    }
}

/// Reads one `Texture2D` object (`Texture2DReader.Read`). Each mip is preceded by
/// its byte count; only mip 0 is converted.
pub(crate) fn read_texture_with(br: &mut ByteReader, layout: TextureLayout) -> Result<RgbaImage> {
    let (format, width, height, mip_count) = match layout {
        TextureLayout::FormatFirst => {
            let f = br.read_i32()?;
            let w = br.read_i32()?;
            let h = br.read_i32()?;
            let m = br.read_i32()?;
            (f, w, h, m)
        }
        TextureLayout::FormatMipsFirst => {
            let f = br.read_i32()?;
            let m = br.read_i32()?;
            let w = br.read_i32()?;
            let h = br.read_i32()?;
            (f, w, h, m)
        }
        TextureLayout::SizeFirst => {
            let w = br.read_i32()?;
            let h = br.read_i32()?;
            let f = br.read_i32()?;
            let m = br.read_i32()?;
            (f, w, h, m)
        }
        TextureLayout::FormatFirstBare => {
            let f = br.read_i32()?;
            let w = br.read_i32()?;
            let h = br.read_i32()?;
            let m = br.read_i32()?;
            (f, w, h, m)
        }
    };
    let bare = layout == TextureLayout::FormatFirstBare;
    if !(1..=4096).contains(&width) || !(1..=4096).contains(&height) {
        bail!("bad texture size {width}x{height}");
    }
    // Full mip chain length of the largest dimension: floor(log2(max)) + 1 (<= 13 for 4096).
    let max_mips = 32 - width.max(height).leading_zeros() as i32;
    if !(1..=max_mips).contains(&mip_count) {
        bail!("bad mip count {mip_count}");
    }
    let width = width as u32;
    let height = height as u32;
    let mut pixels: Option<Vec<u8>> = None;
    for mip in 0..mip_count {
        let (size, data) = if bare {
            // No per-mip byte count is stored, so derive it from that mip's own
            // dimensions: mip 0 is `width`x`height`, each further mip halves both.
            let (w, h) = ((width >> mip).max(1), (height >> mip).max(1));
            let n = surface_len(format, w, h)
                .ok_or_else(|| anyhow::anyhow!("unsupported surface format {format}"))?;
            (n as i32, br.read_bytes(n)?)
        } else {
            let size = br.read_i32()?;
            if size < 0 {
                bail!("negative mip size {size}");
            }
            (size, br.read_bytes(size as usize)?)
        };
        let _ = size;
        if mip == 0 {
            // mip 0's stored byte count must be EXACTLY the surface the format
            // needs (a trailing/padded buffer must not leak into `pixels`):
            // Color = width*height*4 RGBA8; DXT1 = 8 bytes per 4x4 block;
            // DXT3/DXT5 = 16 bytes per 4x4 block.
            let expected_len = surface_len(format, width, height);
            if let Some(expected_len) = expected_len {
                if data.len() != expected_len {
                    bail!(
                        "mip 0 size {} != expected {expected_len} for format {format} at {width}x{height}",
                        data.len()
                    );
                }
            }
            pixels = Some(match format {
                // `SurfaceFormat.Color` stores `XNA Color`, i.e. RGBA8 in memory.
                0 => data.to_vec(),
                4 => dxt::decompress_dxt1(data, width as i32, height as i32)?,
                5 => dxt::decompress_dxt3(data, width as i32, height as i32)?,
                6 => dxt::decompress_dxt5(data, width as i32, height as i32)?,
                other => bail!("unsupported surface format {other}"),
            });
        }
    }
    let pixels = pixels.ok_or_else(|| anyhow::anyhow!("no mip 0"))?;
    if pixels.len() < (width * height * 4) as usize {
        bail!("short pixel buffer: {} bytes for {width}x{height}", pixels.len());
    }
    Ok(RgbaImage { width, height, pixels })
}

/// AUDIT 3 c2956 (a01-067) — the mip-0 byte count must match the format's
/// exact surface size (SurfaceFormat.Color width*height*4; DXT block count),
/// so a padded/trailing buffer is rejected instead of leaking into `pixels`.
#[cfg(test)]
mod tests {
    use super::*;

    fn payload(format: i32, w: i32, h: i32, mips: i32, mip0: &[u8]) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend_from_slice(&format.to_le_bytes());
        b.extend_from_slice(&w.to_le_bytes());
        b.extend_from_slice(&h.to_le_bytes());
        b.extend_from_slice(&mips.to_le_bytes());
        b.extend_from_slice(&(mip0.len() as i32).to_le_bytes());
        b.extend_from_slice(mip0);
        b
    }

    fn read(bytes: &[u8]) -> Result<RgbaImage> {
        let mut br = ByteReader::new(bytes);
        read_texture_with(&mut br, TextureLayout::FormatFirst)
    }

    #[test]
    fn color_mip0_size_must_equal_width_height_four() {
        let ok = payload(0, 2, 2, 1, &[0u8; 16]);
        let img = read(&ok).expect("exact Color mip 0");
        assert_eq!(img.pixels.len(), 16);
        // One trailing byte must not leak into pixels.
        let long = payload(0, 2, 2, 1, &[0u8; 17]);
        assert!(read(&long).is_err(), "trailing byte rejected");
        let short = payload(0, 2, 2, 1, &[0u8; 15]);
        assert!(read(&short).is_err(), "short buffer rejected");
    }

    #[test]
    fn dxt_mip0_size_must_equal_the_block_count_bytes() {
        // DXT1 4x4: one 8-byte block.
        assert!(read(&payload(4, 4, 4, 1, &[0u8; 8])).is_ok());
        assert!(read(&payload(4, 4, 4, 1, &[0u8; 9])).is_err(), "DXT1 trailing byte");
        // DXT3/DXT5 4x4: one 16-byte block.
        for format in [5, 6] {
            assert!(read(&payload(format, 4, 4, 1, &[0u8; 16])).is_ok());
            assert!(read(&payload(format, 4, 4, 1, &[0u8; 17])).is_err(), "DXT{format} trailing byte");
        }
        // A 5x5 DXT1 surface needs 2x2 = 4 blocks = 32 bytes, not 8.
        assert!(read(&payload(4, 5, 5, 1, &[0u8; 8])).is_err(), "block count, not pixels");
        assert!(read(&payload(4, 5, 5, 1, &[0u8; 32])).is_ok());
    }

    #[test]
    fn mip_count_follows_largest_dimension_chain() {
        // 16x16 has a full chain of 5 mips.
        let mut ok = payload(0, 16, 16, 5, &[0u8; 16 * 16 * 4]);
        for _ in 1..5 {
            ok.extend_from_slice(&0i32.to_le_bytes());
        }
        assert!(read(&ok).is_ok(), "5 mips for 16x16 accepted");
        assert!(read(&payload(0, 16, 16, 0, &[0u8; 16])).is_err(), "0 mips rejected");
        assert!(read(&payload(0, 16, 16, 6, &[0u8; 16 * 16 * 4])).is_err(), "6 mips rejected");
    }

    #[test]
    fn bare_layout_sizes_dxt_mips_by_blocks() {
        // FormatFirstBare DXT1 4x4: exactly one 8-byte block, no per-mip size prefix.
        let mut b = Vec::new();
        for v in [4i32, 4, 4, 1] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.extend_from_slice(&[0u8; 8]);
        let mut br = ByteReader::new(&b);
        assert!(read_texture_with(&mut br, TextureLayout::FormatFirstBare).is_ok());
        // DXT3 4x4: one 16-byte block; 8 bytes is short.
        let mut b3 = Vec::new();
        for v in [5i32, 4, 4, 1] {
            b3.extend_from_slice(&v.to_le_bytes());
        }
        b3.extend_from_slice(&[0u8; 8]);
        let mut br3 = ByteReader::new(&b3);
        assert!(read_texture_with(&mut br3, TextureLayout::FormatFirstBare).is_err());
    }
}
