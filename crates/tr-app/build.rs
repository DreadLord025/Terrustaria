// Build script: attaches the repo-root `app.ico` to the Windows executable and
// extracts its 256x256 PNG entry as the window icon (`OUT_DIR/icon.png`, decoded
// by `app/loop.rs`). The old path drew both from the game's `Logo.xnb`, which
// coupled the launcher icon to retail content; the icon now lives in the repo.

use std::path::PathBuf;

/// A 1x1 fully transparent RGBA PNG, written when `app.ico` is missing or
/// carries no PNG entry (the window icon is optional, the `include_bytes!`
/// in `app/loop.rs` is not).
const FALLBACK_PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00,
    0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE,
    0x42, 0x60, 0x82,
];

fn main() {
    // The game entry runs a deep Rust call chain (`main -> event loop -> click
    // -> swap_world -> App::new -> player-file load`) whose frames exceed the
    // 1 MiB Windows main-thread default, while `.cargo/config.toml` already
    // gives every spawned thread 8 MiB (`RUST_MIN_STACK`). Reserve the same
    // 8 MiB for the PE main thread (MSVC `/STACK:reserve`, MinGW
    // `-Wl,--stack,`); the commit grows on demand, so this changes no
    // behaviour beyond the ceiling. Each linker only gets its own flag.
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_os == "windows" {
        match target_env.as_str() {
            "msvc" => println!("cargo:rustc-link-arg-bins=/STACK:8388608"),
            "gnu" => println!("cargo:rustc-link-arg-bins=-Wl,--stack,8388608"),
            _ => {}
        }
    }
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let app_ico = manifest.join("../../app.ico");
    println!("cargo:rerun-if-changed={}", app_ico.display());
    // `src/main.rs` is read for `GAME_VERSION` and `find_rc` reads these env
    // vars; without the directives the cached build script output would not
    // be re-run when the version or the SDK location changes.
    println!(
        "cargo:rerun-if-changed={}",
        manifest.join("src/main.rs").display()
    );
    for var in ["WindowsSdkDir", "ProgramFiles(x86)", "ProgramFiles", "PATH"] {
        println!("cargo:rerun-if-env-changed={var}");
    }
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());

    // `app/loop.rs` `include_bytes!`s `OUT_DIR/icon.png`, so the file must exist
    // even when the icon cannot be read: a missing output would fail the build,
    // not just drop the icon. Fall back to a 1x1 transparent PNG.
    match std::fs::read(&app_ico) {
        Ok(bytes) => match largest_png(&bytes) {
            Some(png) => write_icon(&out, png),
            None => {
                println!("cargo:warning=app.ico has no PNG entry; using a blank window icon");
                write_icon(&out, FALLBACK_PNG);
            }
        },
        Err(e) => {
            println!(
                "cargo:warning=cannot read {} ({e}); using a blank window icon",
                app_ico.display()
            );
            write_icon(&out, FALLBACK_PNG);
        }
    }

    // Gate the resource on the *target*, not `cfg(target_os)`: a build script is
    // compiled for the host, so `cfg(target_os = "windows")` is true on a Windows
    // host even when cross-building for Linux, and the COFF `.res` then goes to an
    // ELF/Mach-O linker. `CARGO_CFG_TARGET_OS` is the target's cfg (Terraria.csproj:16).
    // `rc.exe` and the COFF `.res` it emits are MSVC-only (MinGW ld does not
    // accept a raw `.res`), so skip the resource on `*-windows-gnu`.
    if target_os == "windows" && target_env == "msvc" {
        if app_ico.is_file() {
            match find_rc() {
                Some(rc) => {
                    let rc_file = out.join("app.rc");
                    let ico_path = app_ico.display().to_string().replace('\\', "\\\\");
                    // The exe's version metadata comes from `GAME_VERSION` in
                    // `src/main.rs` (`1.4.6.2`), the same single source as the
                    // window title and the C# assembly metadata
                    // (`AssemblyInfo.cs:17-18`, `Main.cs:226`).
                    let ([v0, v1, v2, v3], ver) = game_version();
                    let rc_text = format!(
                        r#"#pragma code_page(65001)
1 ICON "{ico_path}"
1 VERSIONINFO
FILEVERSION {v0},{v1},{v2},{v3}
PRODUCTVERSION {v0},{v1},{v2},{v3}
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "CompanyName", "Terraria-Rust"
      VALUE "FileDescription", "Terraria {ver} (Rust port)"
      VALUE "FileVersion", "{ver}"
      VALUE "InternalName", "terraria-rust"
      VALUE "LegalCopyright", "Copyright © 2026 Re-Logic"
      VALUE "OriginalFilename", "terraria-rust.exe"
      VALUE "ProductName", "Terraria"
      VALUE "ProductVersion", "{ver}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
                    );
                    if let Err(e) = std::fs::write(&rc_file, rc_text) {
                        println!(
                            "cargo:warning=cannot write {} ({e}); the exe icon is skipped",
                            rc_file.display()
                        );
                    } else {
                        let res = out.join("app.res");
                        let ok = std::process::Command::new(&rc)
                            .arg("/nologo")
                            .arg("/fo")
                            .arg(&res)
                            .arg(&rc_file)
                            .status()
                            .map(|s| s.success())
                            .unwrap_or(false);
                        if ok {
                            println!("cargo:rustc-link-arg-bins={}", res.display());
                        } else {
                            println!("cargo:warning=rc.exe failed; the exe icon is skipped");
                        }
                    }
                }
                None => println!("cargo:warning=rc.exe not found; the exe icon is skipped"),
            }
        }
    }
}

/// Writes the mandatory `OUT_DIR/icon.png`. The build script cannot return an
/// error, and `app/loop.rs` `include_bytes!`s this file, so a failed write must
/// fail the build here rather than surface later as a missing input.
fn write_icon(out: &std::path::Path, png: &[u8]) {
    let path = out.join("icon.png");
    if let Err(e) = std::fs::write(&path, png) {
        panic!("failed to write {} ({e})", path.display());
    }
}

/// The 4-part game version parsed from `GAME_VERSION` in `src/main.rs`, the
/// single user-visible source (`"1.4.6.2"` -> `[1, 4, 6, 2]`), mirroring the
/// C# reference (`AssemblyInfo.cs:17-18`, `Main.cs:226`).
fn game_version() -> ([u32; 4], String) {
    let main_rs = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("src/main.rs");
    let source = std::fs::read_to_string(&main_rs).unwrap_or_default();
    let mut nums = [0u32; 4];
    if let Some(rest) = source
        .split("pub const GAME_VERSION: &str = \"")
        .nth(1)
        && let Some(value) = rest.split('"').next()
    {
        for (slot, part) in nums.iter_mut().zip(value.split('.')) {
            *slot = part.parse().unwrap_or(0);
        }
    }
    if nums == [0, 0, 0, 0] {
        nums = [1, 4, 6, 2];
    }
    let text = format!("{}.{}.{}.{}", nums[0], nums[1], nums[2], nums[3]);
    (nums, text)
}

/// The largest PNG-compressed image inside an `.ico` container (the ICO's
/// `ICONDIR` + 16-byte entries; a PNG entry starts with the PNG signature).
fn largest_png(ico: &[u8]) -> Option<&[u8]> {
    if ico.len() < 6 {
        return None;
    }
    let count = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    let mut best: Option<(u32, &[u8])> = None;
    for i in 0..count {
        let o = 6 + i * 16;
        if o + 16 > ico.len() {
            break;
        }
        let w = if ico[o] == 0 { 256 } else { u32::from(ico[o]) };
        let h = if ico[o + 1] == 0 { 256 } else { u32::from(ico[o + 1]) };
        let size = u32::from_le_bytes(ico[o + 8..o + 12].try_into().ok()?) as usize;
        let off = u32::from_le_bytes(ico[o + 12..o + 16].try_into().ok()?) as usize;
        if size < 8 || off.checked_add(size).is_none_or(|end| end > ico.len()) {
            continue;
        }
        let data = &ico[off..off + size];
        if data.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A])
            && best.is_none_or(|(area, _)| w * h > area)
        {
            best = Some((w * h, data));
        }
    }
    best.map(|(_, png)| png)
}

/// Finds the newest `rc.exe` of the installed Windows SDK. The build tools are
/// usually x64, but some SDK SKUs install only x86, so both are tried.
fn find_rc() -> Option<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(dir) = std::env::var_os("WindowsSdkDir") {
        // `WindowsSdkDir` points at the SDK root (…\Windows Kits\10); the
        // version directories live directly under its `bin`.
        roots.push(PathBuf::from(dir).join("bin"));
    }
    for var in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Some(pf) = std::env::var_os(var) {
            roots.push(
                PathBuf::from(pf)
                    .join("Windows Kits")
                    .join("10")
                    .join("bin"),
            );
        }
    }
    // The historical fixed location, kept as a last resort for shells that do
    // not export the SDK environment variables.
    roots.push(PathBuf::from("C:/Program Files (x86)/Windows Kits/10/bin"));

    for bin in roots {
        let Ok(entries) = std::fs::read_dir(&bin) else {
            continue;
        };
        let mut versions: Vec<PathBuf> = entries
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        // Numeric, not lexicographic: `10.0.9999.0` sorts below `10.0.26100.0`.
        versions.sort_by(|a, b| version_key(b).cmp(&version_key(a)));
        for version in &versions {
            for arch in ["x64", "x86"] {
                let rc = version.join(arch).join("rc.exe");
                if rc.is_file() {
                    return Some(rc);
                }
            }
        }
    }

    // Last resort before dropping the icon: an `rc.exe` on `PATH` (a VS developer
    // prompt and some non-default SDK installs expose it only there). C# embeds the
    // icon unconditionally, so any reachable `rc.exe` should be used (Terraria.csproj:16).
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            let rc = dir.join("rc.exe");
            if rc.is_file() {
                return Some(rc);
            }
        }
    }
    None
}

/// The numeric sort key of an SDK version directory
/// (`10.0.26100.0` -> `[10, 0, 26100, 0]`); non-numeric names sort as `[0]`.
fn version_key(dir: &std::path::Path) -> Vec<u32> {
    dir.file_name()
        .and_then(|name| name.to_str())
        .map(|name| name.split('.').map(|p| p.parse().unwrap_or(0)).collect())
        .unwrap_or_default()
}
