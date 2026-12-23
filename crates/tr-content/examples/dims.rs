//! Prints the mip-0 dimensions of the `Texture2D` `.xnb` files named on the command
//! line. The payload probe below only holds for a `Texture2DReader` asset, so any
//! other asset type (font, sound, effect) is reported and skipped, not panicked on.

use anyhow::{bail, Result};

fn main() {
    for p in std::env::args().skip(1) {
        match texture_dims(&p) {
            Ok((w, h)) => println!("{p} {w}x{h}"),
            Err(e) => eprintln!("{p}: {e}"),
        }
    }
}

/// Reads the `Texture2D` mip-0 `width`/`height` from a `.xnb` file.
fn texture_dims(p: &str) -> Result<(i32, i32)> {
    let raw = std::fs::read(p)?;
    let f = tr_content::xnb::XnbFile::read(&raw)?;
    // The probe reads `format, width, height`; fonts/sounds/effects have their own
    // payload layouts, so gate on the reader kind before probing (same check as
    // `texture.rs`'s loader) instead of unwrapping into a panic.
    let reader = f.asset_reader()?;
    if !reader.contains("Texture2DReader") {
        bail!("not a Texture2D asset (reader '{reader}')");
    }
    let mut r = tr_content::xnb::ByteReader::new(&f.payload);
    let _format = r.read_i32()?;
    let w = r.read_i32()?;
    let h = r.read_i32()?;
    let mip_count = r.read_i32()?;
    // Same header bounds as `texture.rs`'s loader so a corrupt header is an error,
    // not a bogus dimension line.
    if !(1..=4096).contains(&w) || !(1..=4096).contains(&h) {
        bail!("bad texture size {w}x{h}");
    }
    let max_mips = 32 - w.max(h).leading_zeros() as i32;
    if !(1..=max_mips).contains(&mip_count) {
        bail!("bad mip count {mip_count}");
    }
    Ok((w, h))
}
