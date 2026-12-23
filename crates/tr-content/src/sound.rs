//! `SoundEffectReader`: decodes the PCM payload of a `Sounds/*.xnb` cue.
//! Layout (XNA `SoundEffectWriter`): format size + `WAVEFORMATEX`, data size + PCM,
//! then loop start/length and duration in milliseconds (three trailing i32).

use std::path::Path;

use anyhow::{bail, Result};

use crate::xnb::{ByteReader, XnbFile};

pub struct Sound {
    pub format_tag: u16,
    pub channels: u16,
    pub sample_rate: u32,
    pub bits_per_sample: u16,
    /// Raw PCM bytes (`SoundEffect` data).
    pub data: Vec<u8>,
    pub loop_start: i32,
    pub loop_length: i32,
    pub duration_ms: i32,
}

/// Validates the `WAVEFORMATEX` fields against the consumer contract:
/// `audio.rs` reads `Sound::data` as 16-bit little-endian PCM
/// (`chunks_exact(2)` -> `i16::from_le_bytes`) for 1-2 rodio channels, so any
/// other format would be played as noise.
fn validate_pcm_format(format_tag: u16, channels: u16, bits_per_sample: u16) -> Result<()> {
    if format_tag != 1 {
        bail!("unsupported WAVEFORMATEX format tag {format_tag} (only PCM 1)");
    }
    if !(1..=2).contains(&channels) {
        bail!("unsupported channel count {channels} (only mono/stereo)");
    }
    if bits_per_sample != 16 {
        bail!("unsupported bits per sample {bits_per_sample} (only 16-bit PCM)");
    }
    Ok(())
}

pub fn load_sound(path: impl AsRef<Path>) -> Result<Sound> {
    let raw = std::fs::read(path.as_ref())?;
    let xnb = XnbFile::read(&raw)?;
    if !xnb.asset_reader()?.contains("SoundEffectReader") {
        bail!("{}: not a SoundEffect asset", path.as_ref().display());
    }
    let mut r = ByteReader::new(&xnb.payload);
    let format_size = r.read_i32()?;
    if !(16..=64).contains(&format_size) {
        bail!("bad format size {format_size}");
    }
    let format = r.read_bytes(format_size as usize)?.to_vec();
    let data_size = r.read_i32()?;
    if data_size < 0 {
        bail!("bad data size {data_size}");
    }
    let data = r.read_bytes(data_size as usize)?.to_vec();
    let format_tag = u16::from_le_bytes([format[0], format[1]]);
    let channels = u16::from_le_bytes([format[2], format[3]]);
    let sample_rate = u32::from_le_bytes([format[4], format[5], format[6], format[7]]);
    let bits_per_sample = u16::from_le_bytes([format[14], format[15]]);
    validate_pcm_format(format_tag, channels, bits_per_sample)?;
    if sample_rate == 0 {
        bail!("bad sample rate 0");
    }
    let frame_size = channels as usize * (bits_per_sample as usize / 8);
    if data.is_empty() {
        bail!("empty PCM data");
    }
    if data.len() % frame_size != 0 {
        bail!(
            "PCM data size {} is not a multiple of the {frame_size}-byte frame size",
            data.len()
        );
    }
    if r.remaining() < 12 {
        bail!(
            "truncated SoundEffectReader payload: {} bytes left, need 12 for loop/duration",
            r.remaining()
        );
    }
    let loop_start = r.read_i32()?;
    let loop_length = r.read_i32()?;
    let duration_ms = r.read_i32()?;
    Ok(Sound {
        format_tag,
        channels,
        sample_rate,
        bits_per_sample,
        data,
        loop_start,
        loop_length,
        duration_ms,
    })
}

/// AUDIT 3 c2955 (a01-068) — `load_sound` rejects non-PCM/8-bit/multi-channel
/// streams the `audio.rs` 16-bit LE consumer cannot decode.
#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;

    fn wave_format(tag: u16, channels: u16, rate: u32, bits: u16) -> Vec<u8> {
        let block_align = channels * bits / 8;
        let mut f = vec![0u8; 16];
        f[0..2].copy_from_slice(&tag.to_le_bytes());
        f[2..4].copy_from_slice(&channels.to_le_bytes());
        f[4..8].copy_from_slice(&rate.to_le_bytes());
        f[8..12].copy_from_slice(&(rate * block_align as u32).to_le_bytes());
        f[12..14].copy_from_slice(&block_align.to_le_bytes());
        f[14..16].copy_from_slice(&bits.to_le_bytes());
        f
    }

    fn xnb_with_sound(format: &[u8], data: &[u8]) -> Vec<u8> {
        xnb_with_sound_trailing(format, data, &[0u8; 12])
    }

    fn xnb_with_sound_trailing(format: &[u8], data: &[u8], trailing: &[u8]) -> Vec<u8> {
        let mut body = Vec::new();
        body.push(1u8); // reader count
        let reader = b"Microsoft.Xna.Framework.Content.SoundEffectReader";
        body.push(reader.len() as u8);
        body.extend_from_slice(reader);
        body.extend_from_slice(&0i32.to_le_bytes()); // reader version
        body.push(0u8); // shared resource count
        body.push(1u8); // type id
        body.extend_from_slice(&(format.len() as i32).to_le_bytes());
        body.extend_from_slice(format);
        body.extend_from_slice(&(data.len() as i32).to_le_bytes());
        body.extend_from_slice(data);
        body.extend_from_slice(trailing);
        let mut raw = Vec::new();
        raw.extend_from_slice(b"XNB");
        raw.push(b'w');
        raw.push(5);
        raw.push(0);
        raw.extend_from_slice(&((10 + body.len()) as i32).to_le_bytes());
        raw.extend_from_slice(&body);
        raw
    }

    fn with_temp_xnb(bytes: &[u8], f: impl FnOnce(&Path)) {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let path = std::env::temp_dir().join(format!(
            "tr-content-sound-{}-{}.xnb",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::write(&path, bytes).unwrap();
        f(&path);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn load_sound_rejects_formats_the_pcm16_consumer_cannot_decode() {
        let data = [0u8; 8];
        for (tag, channels, bits) in [(3u16, 1u16, 16u16), (1, 0, 16), (1, 3, 16), (1, 1, 8)] {
            let raw = xnb_with_sound(&wave_format(tag, channels, 22050, bits), &data);
            with_temp_xnb(&raw, |path| {
                assert!(
                    load_sound(path).is_err(),
                    "tag={tag} channels={channels} bits={bits} must be rejected"
                );
            });
        }
        // AUDIT 4 c27196: sample_rate 0, empty data and data not aligned to the
        // channels*2 frame size are rejected too.
        let format = wave_format(1, 1, 22050, 16);
        let cases: [(&[u8], &[u8]); 4] = [
            (&wave_format(1, 1, 0, 16), &[0u8; 8]),
            (&format, &[]),
            (&wave_format(1, 2, 22050, 16), &[0u8; 6]),
            (&format, &[0u8; 3]),
        ];
        for (format, data) in cases {
            let raw = xnb_with_sound(format, data);
            with_temp_xnb(&raw, |path| {
                assert!(
                    load_sound(path).is_err(),
                    "rate=0/empty/misaligned PCM (data {} bytes) must be rejected",
                    data.len()
                );
            });
        }
        // AUDIT 4 c27197: payload truncated before the three trailing i32 is rejected.
        let raw = xnb_with_sound_trailing(&format, &[0u8; 8], &[]);
        with_temp_xnb(&raw, |path| {
            assert!(load_sound(path).is_err(), "payload without loop/duration must be rejected");
        });
    }

    #[test]
    fn load_sound_accepts_pcm16_mono_and_stereo() {
        for channels in [1u16, 2u16] {
            let data = [1u8, 0, 255, 255];
            let raw = xnb_with_sound(&wave_format(1, channels, 44100, 16), &data);
            with_temp_xnb(&raw, |path| {
                let s = load_sound(path).expect("PCM16 accepted");
                assert_eq!((s.format_tag, s.channels, s.sample_rate, s.bits_per_sample), (1, channels, 44100, 16));
                assert_eq!(s.data, data);
            });
        }
    }
}
