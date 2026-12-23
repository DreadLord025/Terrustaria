//! `EffectReader`: extracts the compiled effect's pass names from a `.xnb` Effect
//! asset (M1.4-BG-18 phase 2). Scope is deliberately narrow — names only, no HLSL
//! translation: the WGSL filter passes are hand-written from the pass semantics
//! (plan §Phase 2, "только имена пассов, не трансляция HLSL").

use std::path::Path;

use anyhow::{Result, bail};

use crate::xnb::{ByteReader, XnbFile};

/// Loads an Effect `.xnb` and returns its pass names in blob order.
pub fn load_effect_pass_names(path: impl AsRef<Path>) -> Result<Vec<String>> {
    let raw = std::fs::read(path.as_ref())?;
    let xnb = XnbFile::read(&raw)?;
    // Match the reader type name, not a substring: `SoundEffectReader` contains
    // `EffectReader` and would otherwise pass the gate.
    let reader = xnb.asset_reader()?;
    let reader_type = reader.split(',').next().unwrap_or(reader).trim();
    if reader_type.rsplit('.').next() != Some("EffectReader") {
        bail!("{}: not an Effect asset", path.as_ref().display());
    }
    pass_names_from_payload(&xnb.payload)
}

/// Reads one `Effect` object (`EffectReader.Read`): an int32 blob size followed by
/// the raw D3DX effect bytes. The D3DX object table is not parsed; the pass names
/// are the NUL-terminated ASCII identifiers embedded in the blob — the probe behind
/// this (phase-2 discovery) showed every `ScreenShader.fx` technique/pass name
/// appearing verbatim as one such run.
pub fn pass_names_from_payload(payload: &[u8]) -> Result<Vec<String>> {
    let mut br = ByteReader::new(payload);
    let size = br.read_i32()?;
    if size < 0 || size as usize > br.remaining() {
        bail!(
            "bad effect blob size {size} (payload {} bytes)",
            payload.len()
        );
    }
    let blob = br.read_bytes(size as usize)?;
    Ok(pass_names_from_blob(blob))
}

/// ASCII-run scan of the effect blob, keeping pass/technique-name-shaped
/// identifiers. A compiled effect's string table holds the `u*` parameter
/// names, HLSL compiler strings (spaces/punctuation) and the CamelCase
/// technique/pass names — so a CamelCase identifier is a pass regardless of its
/// prefix: the screen filters (`Filter*`), but also `Default`/`WaterDebugDraw`
/// in `ScreenShader.xnb` (`SimpleOverlay.cs:23-27`, `DyeInitializer.cs:429`) and
/// the `PixelShader.xnb` families (`ForceField`, `WaterProcessor`, …,
/// `DyeInitializer.cs:426-427`).
fn pass_names_from_blob(blob: &[u8]) -> Vec<String> {
    let mut names = Vec::new();
    let mut push_run = |start: Option<usize>, end: usize| {
        if let Some(s) = start.and_then(|s| std::str::from_utf8(&blob[s..end]).ok()) {
            if is_pass_name(s) {
                names.push(s.to_owned());
            }
        }
    };
    let mut start: Option<usize> = None;
    let mut run = 0usize;
    for (i, b) in blob.iter().enumerate() {
        let printable = (0x20..=0x7e).contains(b);
        if printable {
            if run == 0 {
                start = Some(i);
            }
            run += 1;
        } else {
            if run >= 4 {
                push_run(start, i);
            }
            run = 0;
        }
    }
    // A printable run that reaches the end of the blob has no terminator to
    // trigger the `else` branch; flush it with the same checks.
    if run >= 4 {
        push_run(start, blob.len());
    }
    names
}

/// Pass/technique-name shape: a CamelCase identifier (`FilterGraveyard`,
/// `Default`, `WaterDebugDraw`, `ForceField`, …). Parameter names are lowercase
/// `u*` and compiler strings contain spaces/punctuation, so an uppercase first
/// letter + alphanumerics + at least one lowercase letter keeps the scan honest
/// without assuming the `Filter*` screen-filter prefix (non-filter passes such
/// as `Default` are real). A bare `Filter` is not a pass name.
fn is_pass_name(s: &str) -> bool {
    s.len() >= 4
        && s != "Filter"
        && s.chars().next().is_some_and(|c| c.is_ascii_uppercase())
        && s.chars().all(|c| c.is_ascii_alphanumeric())
        && s.chars().any(|c| c.is_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// DW-2.4: the pass names extracted from the retail `ScreenShader.xnb` carry
    /// every pass `ScreenEffectInitializer.Load` registers
    /// (`ScreenEffectInitializer.cs:14-48`). The XNB set is a strict superset: the
    /// extra `FilterColor` pass plus the non-`Filter` passes (`Default` via
    /// `SimpleOverlay.cs:23-27`; the others are real techniques compiled into the
    /// effect) exist in the blob but no initializer row uses them (c0479 F4).
    #[test]
    fn test_DW_2_4_xnb_pass_names_match_initializer() {
        // The 22 unique pass names handed to `new ScreenShaderData(..)` /
        // `MoonLordScreenShaderData(..)` / etc. in `ScreenEffectInitializer.cs:14-48`.
        const INITIALIZER_PASSES: [&str; 22] = [
            "FilterTower",
            "FilterMiniTower",
            "FilterMoonLord",
            "FilterMoonLordShake",
            "FilterGraveyard",
            "FilterInvert",
            "FilterBloodMoon",
            "FilterSepia",
            "FilterNoir",
            "FilterSandstormForeground",
            "FilterSandstormBackground",
            "FilterBlizzardForeground",
            "FilterBlizzardBackground",
            "FilterHeatDistortion",
            "FilterWaterDistortion",
            "FilterCrystalDestructionColor",
            "FilterCrystalDestructionVortex",
            "FilterCrystalWin",
            "FilterTest",
            "FilterTest2",
            "FilterTest3",
            "FilterCRT",
        ];
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/Content/ScreenShader.xnb"
        );
        // Skip only when the retail asset is absent; a present but corrupt or
        // unparseable asset must fail the test instead of being swallowed.
        if !std::path::Path::new(path).exists() {
            eprintln!("ScreenShader.xnb not present; skipping");
            return;
        }
        let names = load_effect_pass_names(path)
            .expect("ScreenShader.xnb is present but failed to load/parse");
        for pass in INITIALIZER_PASSES {
            assert!(
                names.iter().any(|n| n == pass),
                "pass {pass} missing from ScreenShader.xnb (found: {names:?})"
            );
        }
        // The XNB-only passes: `FilterColor` plus the five non-`Filter`
        // techniques the widened CamelCase scan now keeps.
        assert!(names.contains(&"FilterColor".to_owned()), "{names:?}");
        for pass in [
            "Default",
            "OverlayGlow",
            "MonoFix",
            "WaterDebugDraw",
            "Technique1",
        ] {
            assert!(names.contains(&pass.to_owned()), "{pass} missing: {names:?}");
        }
        // Pin the full extracted set by name in blob order — the 22 initializer
        // passes plus `FilterColor` and the five non-`Filter` techniques — not
        // by raw length, so a heuristic change that drops or admits an
        // identifier fails on the name instead of a brittle count.
        const PINNED_PASSES: [&str; 28] = [
            "Default",
            "OverlayGlow",
            "FilterColor",
            "FilterInvert",
            "FilterMoonLord",
            "FilterGraveyard",
            "FilterSepia",
            "FilterNoir",
            "FilterTower",
            "MonoFix",
            "FilterBloodMoon",
            "FilterMiniTower",
            "FilterMoonLordShake",
            "FilterSandstormForeground",
            "FilterSandstormBackground",
            "FilterBlizzardForeground",
            "FilterBlizzardBackground",
            "FilterHeatDistortion",
            "FilterWaterDistortion",
            "WaterDebugDraw",
            "FilterCrystalDestructionColor",
            "FilterCrystalDestructionVortex",
            "FilterCrystalWin",
            "FilterTest",
            "FilterTest2",
            "FilterTest3",
            "FilterCRT",
            "Technique1",
        ];
        assert_eq!(names, PINNED_PASSES, "{names:?}");
    }

    /// Pure scan on a synthetic payload: CamelCase identifiers are kept in
    /// order — the `Filter*` screen filters, but also non-prefixed passes
    /// such as `Default` (`SimpleOverlay.cs:23-27`); `u*` parameters, runs
    /// with punctuation/spaces, short runs and non-ASCII are not.
    #[test]
    fn test_pass_names_from_payload_pure() {
        // Correct "size" i32, then the blob: parameter, two passes, a stray short
        // "Fil" run and a non-identifier "Filter-Type".
        let blob: &[&[u8]] = &[
            b"uColor\0FilterGraveyard\0Default\0",
            b"FilterTower\0FilterTest2\0Fil\0",
            b"Filter-Type\0Microsoft HLSL\0",
        ];
        let size = blob.iter().map(|b| b.len()).sum::<usize>() as i32;
        let mut payload: Vec<u8> = size.to_le_bytes().to_vec();
        for b in blob {
            payload.extend_from_slice(b);
        }
        payload.extend_from_slice(b"FilterTower\0FilterTest2\0Fil\0");
        payload.extend_from_slice(b"Filter-Type\0Microsoft HLSL\0");
        let names = pass_names_from_payload(&payload).unwrap();
        // `Default` is a real pass name (non-`Filter` passes are kept); the
        // space-bearing `Microsoft HLSL` and the hyphenated `Filter-Type` are
        // compiler strings, and `Fil`/`uColor` fail the shape gate.
        assert_eq!(
            names,
            ["FilterGraveyard", "Default", "FilterTower", "FilterTest2"]
        );
    }

    /// A printable identifier run reaching the end of the blob without a
    /// terminator is still flushed and checked by the same length/shape gate
    /// (c2949).
    #[test]
    fn test_pass_names_from_blob_flushes_unterminated_trailing_run() {
        assert_eq!(
            pass_names_from_blob(b"uColor\0FilterGraveyard\0FilterTrailing"),
            ["FilterGraveyard", "FilterTrailing"]
        );
        // The flushed tail must pass the same `run >= 4` + `is_pass_name` gate.
        assert_eq!(
            pass_names_from_blob(b"uColor\0FilterGraveyard\0Fil"),
            ["FilterGraveyard"]
        );
        assert!(pass_names_from_blob(b"uColor\0filter").is_empty());
    }

    /// Malformed blobs are errors, not garbage lists.
    #[test]
    fn test_pass_names_from_payload_rejects_bad_size() {
        let payload = 0xFFFFi32.to_le_bytes().to_vec(); // size beyond the payload
        assert!(pass_names_from_payload(&payload).is_err());
        let payload = (-1i32).to_le_bytes().to_vec();
        assert!(pass_names_from_payload(&payload).is_err());
    }

    /// A SoundEffect XNB (`SoundEffectReader`) must not pass the Effect gate
    /// even though its reader type name contains the substring `EffectReader`.
    #[test]
    fn test_load_effect_pass_names_rejects_sound_effect_xnb() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/Content/Sounds/Coin_0.xnb"
        );
        if !std::path::Path::new(path).exists() {
            eprintln!("Coin_0.xnb not present; skipping");
            return;
        }
        let err = load_effect_pass_names(path).expect_err("SoundEffect XNB must be rejected");
        assert!(err.to_string().contains("not an Effect asset"), "{err}");
    }
}
