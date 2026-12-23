//! Resource packs — `Terraria.IO.ResourcePack` (`IO/ResourcePack.cs:14-157`)
//! and `ResourcePackList` (`IO/ResourcePackList.cs:12-200`), the data layer
//! behind `UIResourcePackSelectionMenu` / `UIResourcePackInfoMenu` /
//! `UIWorkshopSelectResourcePackToPublish` (W4-d84, research/18 rows 2/5/6).
//!
//! Deviations (docs/ANALYSIS.md "The Workshop/ResourcePack screens"):
//! - Zip packs are not enumerated (`CreatePacksFromZips`, `:137-155`): the
//!   port has no zip reader; directory packs and saved-json entries that
//!   point at directories are the whole list. `is_compressed` stays false.
//! - `SocialAPI.Workshop == null` (no Steam): the workshop-folder pass
//!   (`CreatePacksFromWorkshopFolders`, `:157-181`) and the saved-entry
//!   workshop fallback (`:94-99`) never run, so `Branding` is always `None`.
//! - The icon (`CreateIcon`, `:108-116`) is decoded on demand for the atlas
//!   (see [`icon_images`]); a pack without `icon.png` falls back to
//!   `Images/UI/DefaultResourcePackIcon`, exactly like the C#'s `:110-112`.
//!   [`ResourcePack::icon_image`] is the per-pack decode seam for reloading a
//!   changed `icon.png` when the selection screen opens
//!   (`Main.cs:53820-53824` builds a fresh list each time).
//! - Malformed saved entries (`CreatePackEntryListFromJson`, `:183-199`):
//!   the C# `ToObject<List<ResourcePackEntry>>` (`:190`) catches only
//!   `JsonReaderException` (`:193`); a JSON conversion failure (an explicit
//!   `null` for the non-nullable `Enabled`/`SortingOrder`, a non-object
//!   element, an unconvertible value) raises `JsonSerializationException` and
//!   propagates out of `FromJson`. The port cannot throw and keeps the UI
//!   alive: a malformed element voids the saved-entry list (the directory
//!   pass still runs) — a deliberate robustness deviation. Field conversion
//!   otherwise mirrors Json.NET: `FileName` numbers/booleans become text
//!   (`123` -> `"123"`, `true` -> `"True"`), `Enabled` accepts a bool, a
//!   number or `"true"`/`"false"`, and `SortingOrder` accepts a number or a
//!   numeric string.
//! - The content-source pipeline is not wired: `GetContentSource`
//!   (`ResourcePack.cs:87-106`) and `AssetSourceController.UseResourcePacks`
//!   (`GameContent/AssetSourceController.cs:38-63`) are represented by the
//!   path/order helpers [`ResourcePack::content_dir`] and
//!   [`ResourcePackList::content_source_dirs`]; the asset repository,
//!   `LanguageManager`, audio and `SoundEngine.Reload`/`changeTheTitle`
//!   consumers still need their app-side callers (see also
//!   `ui/resource_packs.rs`'s module comment).

use std::path::{Path, PathBuf};

/// `ResourcePackVersion` (`IO/ResourcePackVersion.cs:8-88`): the
/// `pack.json` `"Version": {"major": M, "minor": m}` pair.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct PackVersion {
    pub major: i32,
    pub minor: i32,
}

impl PackVersion {
    /// `GetFormattedVersion` (`ResourcePackVersion.cs:84-87`): `M.m`.
    pub(crate) fn formatted(&self) -> String {
        format!("{}.{}", self.major, self.minor)
    }
}

/// .NET `Convert.ToString(double, CultureInfo.InvariantCulture)` (`"G"`,
/// shortest round-trip): fixed notation inside `[1e-4, 1e15)` with no trailing
/// `.0` for integral values (`2.0` -> `"2"`, `123.0` -> `"123"`), otherwise
/// the `E` form with a sign and at least two exponent digits (`1e30` ->
/// `"1E+30"`, `1e-5` -> `"1E-05"`). Rust's `Display`/`LowerExp` already print
/// the shortest round-trip digits.
fn dotnet_double_text(f: f64) -> String {
    if !f.is_finite() {
        return if f.is_nan() {
            "NaN".to_string()
        } else if f < 0.0 {
            "-Infinity".to_string()
        } else {
            "Infinity".to_string()
        };
    }
    if f == 0.0 {
        return if f.is_sign_negative() { "-0".into() } else { "0".into() };
    }
    let abs = f.abs();
    if (1e-4..1e15).contains(&abs) {
        return format!("{f}");
    }
    let raw = format!("{f:e}");
    let Some((mantissa, exp)) = raw.split_once('e') else {
        return raw;
    };
    let Ok(exp) = exp.parse::<i32>() else {
        return raw;
    };
    let sign = if exp < 0 { '-' } else { '+' };
    format!("{mantissa}E{sign}{:02}", exp.abs())
}

/// Json.NET `Convert.ChangeType` number target -> text: integers as-is,
/// floats through [`dotnet_double_text`] (AUDIT 4 c21081 / c21082).
fn number_text(n: &serde_json::Number) -> String {
    if let Some(i) = n.as_i64() {
        return i.to_string();
    }
    if let Some(u) = n.as_u64() {
        return u.to_string();
    }
    match n.as_f64() {
        Some(f) => dotnet_double_text(f),
        None => n.to_string(),
    }
}

/// Json.NET `JToken.Value<string>()` (`ResourcePack.cs:130-132`): a string is
/// returned as-is; a number or boolean is its Json.NET text form (`123` ->
/// `"123"`, `2.0` -> `"2"`, `true` -> `"True"`). A non-primitive token yields
/// `None` (the C# cast raises, so the caller skips the pack).
fn json_text(v: &serde_json::Value) -> Option<String> {
    match v {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Bool(b) => Some(if *b { "True" } else { "False" }.to_string()),
        serde_json::Value::Number(n) => Some(number_text(n)),
        _ => None,
    }
}

/// Json.NET `ConvertUtils.TryConvertInternal` -> `Convert.ChangeType` / `int.TryParse`:
/// a JSON number (an integral float such as `2.0`, or a fractional float that
/// `Convert.ToInt32` rounds to nearest even) that fits `i32`, a JSON bool
/// (`Convert.ToInt32(bool)` -> `0`/`1`), or a numeric string
/// (`NumberStyles.Integer`: surrounding whitespace and a leading sign).
/// Anything else makes the C# `ToObject` raise (skipping the pack / voiding the
/// saved list), so it maps to `None` here instead of wrapping like a bare `as`.
fn json_integer(v: &serde_json::Value) -> Option<i32> {
    match v {
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                return i32::try_from(i).ok();
            }
            if let Some(u) = n.as_u64() {
                return i32::try_from(u).ok();
            }
            let f = n.as_f64()?;
            let rounded = f.round_ties_even();
            if rounded >= i32::MIN as f64 && rounded <= i32::MAX as f64 {
                Some(rounded as i32)
            } else {
                None
            }
        }
        serde_json::Value::Bool(b) => Some(if *b { 1 } else { 0 }),
        serde_json::Value::String(s) => s.trim().parse::<i32>().ok(),
        _ => None,
    }
}

/// Json.NET `ToObject<bool>` (`ConvertUtils` / `bool.TryParse`): a JSON bool,
/// a number (`Convert.ToBoolean`: `0` -> false, any non-zero -> true) or the
/// strings `"true"`/`"false"` (case-insensitive, surrounding whitespace
/// allowed). Anything else — including an explicit `null` for the non-nullable
/// `ResourcePackEntry.Enabled` field — raises `JsonSerializationException`.
fn json_bool(v: &serde_json::Value) -> Option<bool> {
    match v {
        serde_json::Value::Bool(b) => Some(*b),
        serde_json::Value::Number(n) => Some(n.as_f64()? != 0.0),
        serde_json::Value::String(s) => {
            let text = s.trim();
            if text.eq_ignore_ascii_case("true") {
                Some(true)
            } else if text.eq_ignore_ascii_case("false") {
                Some(false)
            } else {
                None
            }
        }
        _ => None,
    }
}

/// One deserialised `ResourcePackEntry` (`ResourcePackList.cs:14-21`, read by
/// `ToObject<List<ResourcePackEntry>>` at `:190`).
struct SavedPackEntry {
    /// `null` when the member is `null`/missing — the C# skips the entry
    /// (`item.FileName == null`, `:85-88`).
    file_name: Option<String>,
    enabled: bool,
    sorting_order: i32,
}

/// Json.NET `JsonPropertyCollection.GetClosestMatchProperty`: an exact member
/// name wins, otherwise the first case-insensitive (`OrdinalIgnoreCase`) match.
/// Shared by [`saved_pack_entry`] and [`version_member`] (AUDIT 4 c21083-c21088).
fn closest_member<'a>(
    map: &'a serde_json::Map<String, serde_json::Value>,
    name: &str,
) -> Option<&'a serde_json::Value> {
    if let Some(v) = map.get(name) {
        return Some(v);
    }
    map.iter()
        .find(|(k, _)| k.as_str().eq_ignore_ascii_case(name))
        .map(|(_, v)| v)
}

/// Json.NET deserialisation of one saved entry (`ResourcePackList.cs:14-21`,
/// `:190`). Members are looked up through [`closest_member`] (Json.NET
/// `ToObject` matches fields exact-first, then case-insensitively). Missing
/// members keep the field defaults (`FileName = null`, `Enabled = false`,
/// `SortingOrder = 0`). `None` mirrors the
/// `JsonSerializationException` raised by a non-object element, an explicit
/// `null` in the non-nullable `Enabled`/`SortingOrder`, or a non-convertible
/// value; the C# propagates it out of `FromJson`, the port voids the saved
/// list instead (module-header robustness deviation).
fn saved_pack_entry(e: &serde_json::Value) -> Option<SavedPackEntry> {
    let obj = e.as_object()?;
    let file_name = match closest_member(obj, "FileName") {
        None | Some(serde_json::Value::Null) => None,
        // `string` target: Json.NET converts a primitive with
        // `Convert.ChangeType` (`123` -> `"123"`, `true` -> `"True"`); an
        // object/array raises.
        Some(v) => Some(json_text(v)?),
    };
    let enabled = match closest_member(obj, "Enabled") {
        None => false,
        Some(v) => json_bool(v)?,
    };
    let sorting_order = match closest_member(obj, "SortingOrder") {
        None => 0,
        Some(v) => json_integer(v)?,
    };
    Some(SavedPackEntry {
        file_name,
        enabled,
        sorting_order,
    })
}

/// One `ResourcePackVersion` member (`ResourcePackVersion.cs:10-14`).
/// Json.NET deserialises with `GetClosestMatchProperty`, which tries the exact
/// name and then case-insensitively ([`closest_member`]), and leaves a missing
/// member at the field's default `0` (`ResourcePack.cs:133`). An explicit
/// `null` or a non-convertible value in the non-nullable `int` member makes
/// `ToObject<ResourcePackVersion>` throw (`JsonSerializationException`), so
/// the caller skips the pack (`None`).
fn version_member(ver: &serde_json::Value, name: &str) -> Option<i32> {
    let map = ver.as_object()?;
    match closest_member(map, name) {
        None => Some(0),
        Some(value) => json_integer(value),
    }
}

/// `ResourcePack` (`IO/ResourcePack.cs:14-157`) — the manifest fields
/// `LoadManifest` reads (`:118-134`) plus the two mutable UI fields
/// (`IsEnabled`/`SortingOrder`, `:62-64`). `Branding` is always `None`
/// (no Steam, module-header deviation).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ResourcePack {
    /// `FileName` (`:24`) — the folder name under `ResourcePacks/`.
    pub file_name: String,
    /// `FullPath` (`:22`).
    pub full_path: PathBuf,
    /// `Name` (`pack.json["Name"]`, `:130`).
    pub name: String,
    /// `Description` (`:131`).
    pub description: String,
    /// `Author` (`:132`).
    pub author: String,
    /// `Version` (`:133`).
    pub version: PackVersion,
    /// `IsEnabled` (`:62`) — the selection menu's toggle writes it.
    pub is_enabled: bool,
    /// `SortingOrder` (`:64`) — the enabled-list priority.
    pub sorting_order: i32,
    /// `IsCompressed` (`:28`, set by the ctor `:68-71`) — always false (zip
    /// deviation).
    pub is_compressed: bool,
}

impl ResourcePack {
    /// The ctor + `LoadManifest` (`ResourcePack.cs:66-85`, `:118-134`) for a
    /// directory pack: `pack.json` must exist and parse, else the pack is
    /// rejected (the C# throws; the list catches and skips,
    /// `ResourcePackList.cs:110-113`/`:130-133`).
    pub(crate) fn from_dir(path: &Path) -> Option<Self> {
        // `StreamReader` (`ResourcePack.cs:125-128`) defaults to
        // `detectEncodingFromByteOrderMarks = true`: a UTF-8 BOM is stripped
        // and a UTF-16 LE/BE BOM selects that encoding, so `serde_json` (which
        // rejects a leading U+FEFF) sees the BOM-less text `JObject.Parse` does.
        fn utf16_text(bytes: &[u8], big_endian: bool) -> Option<String> {
            if bytes.len() % 2 != 0 {
                return None;
            }
            let units: Vec<u16> = bytes
                .chunks_exact(2)
                .map(|c| {
                    if big_endian {
                        u16::from_be_bytes([c[0], c[1]])
                    } else {
                        u16::from_le_bytes([c[0], c[1]])
                    }
                })
                .collect();
            String::from_utf16(&units).ok()
        }
        fn decode_manifest(bytes: &[u8]) -> Option<String> {
            let text = if let Some(rest) = bytes.strip_prefix(b"\xef\xbb\xbf") {
                String::from_utf8(rest.to_vec()).ok()?
            } else if let Some(rest) = bytes.strip_prefix(b"\xff\xfe") {
                utf16_text(rest, false)?
            } else if let Some(rest) = bytes.strip_prefix(b"\xfe\xff") {
                utf16_text(rest, true)?
            } else {
                String::from_utf8(bytes.to_vec()).ok()?
            };
            Some(text.strip_prefix('\u{feff}').unwrap_or(&text).to_string())
        }
        let bytes = std::fs::read(path.join("pack.json")).ok()?;
        let text = decode_manifest(&bytes)?;
        let v: serde_json::Value = serde_json::from_str(&text).ok()?;
        // `val["Name"].Value<string>()` etc. (`:130-133`): Newtonsoft's
        // `Extensions.Value<string>(IEnumerable<JToken>)` returns null for a
        // missing key and for an explicit JSON null, so the pack is still
        // constructed with null metadata (`ResourcePackList.cs:102`/`:127`);
        // empty string is the port's null. A primitive value is coerced to
        // text (`Value<string>`: `123` -> `"123"`, `true` -> `"True"`); a
        // non-scalar token makes the C# cast throw, so it still skips the pack.
        let field = |key: &str| match v.get(key) {
            None | Some(serde_json::Value::Null) => Some(String::new()),
            Some(token) => json_text(token),
        };
        let name = field("Name")?;
        let description = field("Description")?;
        let author = field("Author")?;
        let ver = v.get("Version")?;
        let version = PackVersion {
            major: version_member(ver, "major")?,
            minor: version_member(ver, "minor")?,
        };
        Some(Self {
            file_name: path.file_name()?.to_string_lossy().into_owned(),
            full_path: path.to_path_buf(),
            name,
            description,
            author,
            version,
            is_enabled: false,
            sorting_order: 0,
            is_compressed: false,
        })
    }

    /// `ResourcePack.GetContentSource`'s path (`IO/ResourcePack.cs:87-106`):
    /// an uncompressed pack's content source is
    /// `new FileSystemContentSource(Path.Combine(FullPath, "Content"))`
    /// (`:101`). The port has no `IContentSource` layer yet; these
    /// directories are the seam for the asset/localization/audio consumers
    /// (see [`ResourcePackList::content_source_dirs`]).
    #[allow(dead_code)] // app-side content consumers are the follow-up (c2267)
    pub(crate) fn content_dir(&self) -> PathBuf {
        self.full_path.join("Content")
    }

    /// `ResourcePack.Icon`'s lazy `CreateIcon` (`IO/ResourcePack.cs:42-52`,
    /// `:108-116`): decode `<FullPath>/icon.png` from disk on demand. `None`
    /// when the file is missing or unreadable — the UI falls back to
    /// `Images/UI/DefaultResourcePackIcon` (`:110-112`). The C# constructs
    /// fresh `ResourcePack` objects for every `OpenResourcePacksMenu`
    /// (`Main.cs:53820-53824`), so the lazy getter re-reads a changed
    /// `icon.png` on the next screen open; this per-pack decode is that seam.
    pub(crate) fn icon_image(&self) -> Option<tr_render::AtlasImage> {
        let icon = self.full_path.join("icon.png");
        if !icon.is_file() {
            return None;
        }
        let img = image::open(&icon).ok()?;
        let rgba = img.to_rgba8();
        Some(tr_render::AtlasImage {
            name: pack_icon_sheet_name(&self.file_name),
            width: rgba.width(),
            height: rgba.height(),
            rgba: rgba.into_raw(),
            layout: tr_render::SheetLayout::Raw,
        })
    }
}

/// `ResourcePack.CreateIcon` (`IO/ResourcePack.cs:108-116`): the atlas sheet
/// name for a pack's own `icon.png` (the screen draws it at 64x64 inside the
/// 72x72 border, `UIResourcePack.cs:109-114`). K9-13.
pub(crate) fn pack_icon_sheet_name(file_name: &str) -> String {
    format!("ResourcePackIcon/{file_name}")
}

/// The decoded `icon.png` images of every parsed directory pack, ready to pack
/// into the UI atlas (`CreateIcon`'s `Texture2D.FromStream`, `IO/ResourcePack.cs:
/// 108-116`). Only a folder whose `pack.json` parses contributes — `CreateIcon`
/// is reachable only from a live `ResourcePack` (`:66-85`). A pack without the
/// file keeps the fallback (`:110-112`). K9-13.
pub(crate) fn icon_images() -> Vec<tr_render::AtlasImage> {
    // The atlas path must not touch the filesystem beyond reading: use the
    // pure path builder and bail when the folder is absent, instead of
    // creating it here (that write belongs to the screen-open callers).
    let Some(dir) = resource_packs_path() else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.filter_map(|e| e.ok()) {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        // `CreateIcon` runs per `ResourcePack`, i.e. only for a folder whose
        // manifest parsed; a folder that failed its manifest (or is unrelated)
        // contributes no icon.
        let Some(pack) = ResourcePack::from_dir(&path) else {
            continue;
        };
        if let Some(img) = pack.icon_image() {
            out.push(img);
        }
    }
    out
}

/// `ResourcePackList` (`IO/ResourcePackList.cs:12-200`) — the flat
/// `_resourcePacks` store (`:23`) with the three sorted views.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ResourcePackList {
    pub packs: Vec<ResourcePack>,
}

/// The `Name, Version, FileName` tiebreak every view shares
/// (`ResourcePackList.cs:25-37`). The C# string keys use
/// `Comparer<string>.Default` (culture-sensitive); the port compares ordinal
/// bytes — a deliberate deviation for determinism (locale collation is not
/// available here; recorded in docs/ANALYSIS.md "The Workshop/ResourcePack
/// screens").
fn by_name_version_file(a: &ResourcePack, b: &ResourcePack) -> std::cmp::Ordering {
    a.name
        .cmp(&b.name)
        .then(a.version.cmp(&b.version))
        .then(a.file_name.cmp(&b.file_name))
}

impl ResourcePackList {
    /// `EnabledPacks` (`ResourcePackList.cs:25-28`): `IsEnabled`,
    /// `orderby SortingOrder, Name, Version, FileName`. Indices into `packs`.
    pub(crate) fn enabled_packs(&self) -> Vec<usize> {
        let mut idx: Vec<usize> = (0..self.packs.len())
            .filter(|&i| self.packs[i].is_enabled)
            .collect();
        idx.sort_by(|&a, &b| {
            self.packs[a]
                .sorting_order
                .cmp(&self.packs[b].sorting_order)
                .then(by_name_version_file(&self.packs[a], &self.packs[b]))
        });
        idx
    }

    /// `DisabledPacks` (`:30-33`): `!IsEnabled`, `orderby Name, Version,
    /// FileName`.
    pub(crate) fn disabled_packs(&self) -> Vec<usize> {
        let mut idx: Vec<usize> = (0..self.packs.len())
            .filter(|&i| !self.packs[i].is_enabled)
            .collect();
        idx.sort_by(|&a, &b| by_name_version_file(&self.packs[a], &self.packs[b]));
        idx
    }

    /// `AllPacks` (`:35-37`): `orderby Name, Version, FileName`.
    pub(crate) fn all_packs(&self) -> Vec<usize> {
        let mut idx: Vec<usize> = (0..self.packs.len()).collect();
        idx.sort_by(|&a, &b| by_name_version_file(&self.packs[a], &self.packs[b]));
        idx
    }

    /// `AssetSourceController.UseResourcePacks`'s source order
    /// (`GameContent/AssetSourceController.cs:38-63`): each enabled pack's
    /// `GetContentSource()` in `EnabledPacks` order — already
    /// `SortingOrder, Name, Version, FileName` (`ResourcePackList.cs:25-28`),
    /// so the C# `orderby pack.SortingOrder` (`AssetSourceController.cs:45-47`)
    /// is a stable no-op. The static sources are appended after these
    /// (`:48`); the asset repository takes that list as-is (`:58`), while
    /// `LanguageManager.Instance.UseSources` (`:59`) and
    /// `Main.audioSystem.UseSources` (`:60`) take the reversed copy
    /// (`:53-57`) so a higher-priority pack wins. `SoundEngine.Reload` (`:61`)
    /// and `Main.changeTheTitle = true` (`:62`) follow.
    ///
    /// The port has no `IContentSource` layer yet; these content directories
    /// are the seam for those consumers (`Main.cs:11094` at start-up,
    /// `UIResourcePackSelectionMenu.cs:275-278` after list changes).
    #[allow(dead_code)] // app-side content consumers are the follow-up (c2267)
    pub(crate) fn content_source_dirs(&self) -> Vec<PathBuf> {
        self.enabled_packs()
            .into_iter()
            .map(|i| self.packs[i].content_dir())
            .collect()
    }

    /// `ToJson` (`:48-53`): one `{FileName, Enabled, SortingOrder}` entry
    /// per pack, in store order (the C# `Select` keeps `_resourcePacks`
    /// order — the entry struct's fields, `:14-21`).
    pub(crate) fn to_json(&self) -> serde_json::Value {
        serde_json::Value::Array(
            self.packs
                .iter()
                .map(|p| {
                    serde_json::json!({
                        "FileName": p.file_name,
                        "Enabled": p.is_enabled,
                        "SortingOrder": p.sorting_order,
                    })
                })
                .collect(),
        )
    }

    /// `FromJson` (`:55-67`) minus the zip/workshop passes (module-header
    /// deviations): the saved entries first (`CreatePacksFromSavedJson`,
    /// `:81-115` — only entries whose path exists, carrying their
    /// `Enabled`/`SortingOrder`), then the directory pass
    /// (`CreatePacksFromDirectories`, `:117-135` — every folder not already
    /// listed, default state). A missing dir is the empty list (`:57-60`).
    pub(crate) fn from_config(saved: &serde_json::Value, search_path: &Path) -> Self {
        let mut out = Self::default();
        if !search_path.is_dir() {
            return out;
        }
        // `CreatePackEntryListFromJson` (`:183-199`): a non-array or empty
        // value is the empty entry list. Newtonsoft deserialises the whole
        // array as `List<ResourcePackEntry>` (`:190`); a non-object element,
        // an explicit `null` in the non-nullable `Enabled`/`SortingOrder` or
        // any other conversion failure raises `JsonSerializationException`,
        // which the C# does NOT catch here (`:193` catches only
        // `JsonReaderException`) — it propagates out of `FromJson`. The port
        // cannot throw: a malformed element voids the *entire* saved list
        // and the directory pass below still runs (module-header robustness
        // deviation). A missing member keeps its field default (`:14-21`).
        if let Some(entries) = saved.as_array() {
            let parsed: Option<Vec<SavedPackEntry>> =
                entries.iter().map(saved_pack_entry).collect();
            if let Some(entries) = parsed {
                for e in &entries {
                    let Some(file_name) = e.file_name.as_deref() else {
                        continue; // `item.FileName == null` (`:85-88`)
                    };
                    let path = search_path.join(file_name);
                    // `File.Exists || Directory.Exists` (`:92`) — directories
                    // only in the port (zip deviation).
                    if !path.is_dir() {
                        continue;
                    }
                    if let Some(mut pack) = ResourcePack::from_dir(&path) {
                        pack.is_enabled = e.enabled;
                        pack.sorting_order = e.sorting_order;
                        out.packs.push(pack);
                    }
                }
            }
        }
        // `CreatePacksFromDirectories` (`:117-135`): the C# appends in
        // `Directory.GetDirectories` filesystem order (not guaranteed
        // alphabetical); the port sorts for determinism, deduped by
        // `FileName` (`:125`).
        let Ok(entries) = std::fs::read_dir(search_path) else {
            return out;
        };
        let mut dirs: Vec<PathBuf> = entries
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        dirs.sort();
        for dir in dirs {
            let folder = dir.file_name().map(|n| n.to_string_lossy().into_owned());
            let Some(folder) = folder else { continue };
            if out.packs.iter().any(|p| p.file_name == folder) {
                continue;
            }
            if let Some(pack) = ResourcePack::from_dir(&dir) {
                out.packs.push(pack);
            }
        }
        out
    }

    /// `Publishable` (`:69-79`) — the publish screen's list: zips +
    /// directories, no saved state. The port's zip deviation leaves the
    /// directory pass only; every pack keeps the default disabled state.
    pub(crate) fn publishable(search_path: &Path) -> Self {
        Self::from_config(&serde_json::Value::Array(vec![]), search_path)
    }

    /// `CleanUpResourcePackPriority` (`UIResourcePackSelectionMenu.cs:280-288`):
    /// the enabled packs renumber 0..n in `SortingOrder` order.
    pub(crate) fn clean_up_priority(&mut self) {
        for (n, i) in self.enabled_packs().into_iter().enumerate() {
            self.packs[i].sorting_order = n as i32;
        }
    }

    /// `SetResourcePackAsTopPriority` (`UIResourcePackSelectionMenu.cs:211-226`):
    /// a disabled pack is untouched; an enabled one lands at
    /// `max(other enabled SortingOrder) + 1` (the `-1` seed makes an empty
    /// neighbourhood order 0).
    pub(crate) fn set_top_priority(&mut self, index: usize) {
        if !self.packs[index].is_enabled {
            return;
        }
        let mut max = -1;
        for i in self.enabled_packs() {
            if i != index && max < self.packs[i].sorting_order {
                max = self.packs[i].sorting_order;
            }
        }
        self.packs[index].sorting_order = max + 1;
    }

    /// `OffsetResourcePackPriority` (`UIResourcePackSelectionMenu.cs:228-242`):
    /// swap `SortingOrder` with the neighbour at `clamp(pos + offset, 0,
    /// count - 1)` in the enabled view; a disabled pack or a clamped-to-self
    /// offset does nothing.
    pub(crate) fn offset_priority(&mut self, index: usize, offset: i32) {
        if !self.packs[index].is_enabled {
            return;
        }
        let enabled = self.enabled_packs();
        let Some(pos) = enabled.iter().position(|&i| i == index) else {
            return;
        };
        let target = (pos as i32 + offset).clamp(0, enabled.len() as i32 - 1) as usize;
        if target != pos {
            let (a, b) = (enabled[pos], enabled[target]);
            let order_a = self.packs[a].sorting_order;
            self.packs[a].sorting_order = self.packs[b].sorting_order;
            self.packs[b].sorting_order = order_a;
        }
    }
}

/// `Main.SavePath/ResourcePacks` (`AssetInitializer.cs:79`): the port's
/// `Terrustaria/ResourcePacks` beside `Worlds/` (`settings::path()`'s root).
/// Pure path builder — performs no I/O.
fn resource_packs_path() -> Option<PathBuf> {
    Some(
        tr_core::save::default_world_dir()?
            .parent()?
            .join("ResourcePacks"),
    )
}

/// `AssetInitializer.GetResourcePacksFolderPathAndConfirmItExists`
/// (`Initializers/AssetInitializer.cs:74-81`): `Main.SavePath/ResourcePacks`,
/// created on demand (`Utils.TryCreatingDirectory`). A creation failure is
/// logged (the C# swallows it silently); the screen-open callers still get the
/// path so the UI keeps working.
pub(crate) fn resource_packs_dir() -> Option<PathBuf> {
    let dir = resource_packs_path()?;
    if let Err(e) = std::fs::create_dir_all(&dir) {
        log::warn!("failed to create the ResourcePacks folder {dir:?}: {e}");
    }
    Some(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack(name: &str, file: &str, enabled: bool, order: i32) -> ResourcePack {
        ResourcePack {
            file_name: file.into(),
            full_path: PathBuf::from(file),
            name: name.into(),
            description: String::new(),
            author: String::new(),
            version: PackVersion { major: 1, minor: 0 },
            is_enabled: enabled,
            sorting_order: order,
            is_compressed: false,
        }
    }

    /// `EnabledPacks`/`DisabledPacks`/`AllPacks` (`ResourcePackList.cs:25-37`):
    /// the enabled view sorts by order first, the other two by name; the
    /// version tiebreak precedes the file name.
    #[test]
    fn the_three_views_sort_like_the_source() {
        let mut list = ResourcePackList::default();
        list.packs = vec![
            pack("Beta", "b", true, 5),
            pack("Alpha", "a", true, 9),
            pack("Alpha", "a2", false, 0),
            pack("Gamma", "g", true, 1),
        ];
        // Enabled: order 1 (Gamma), 5 (Beta), 9 (Alpha).
        assert_eq!(list.enabled_packs(), vec![3, 0, 1]);
        // Disabled: only Alpha/a2.
        assert_eq!(list.disabled_packs(), vec![2]);
        // All: Alpha/a (name tie -> file name), Alpha/a2, Beta, Gamma.
        assert_eq!(list.all_packs(), vec![1, 2, 0, 3]);
        // The version tiebreak: same name, higher version sorts later.
        list.packs[2].version = PackVersion { major: 2, minor: 0 };
        assert_eq!(list.all_packs(), vec![1, 2, 0, 3]);
        list.packs[2].version = PackVersion { major: 0, minor: 5 };
        assert_eq!(list.all_packs(), vec![2, 1, 0, 3]);
    }

    /// `CleanUpResourcePackPriority` (`:280-288`): renumber in order.
    #[test]
    fn clean_up_renumbers_the_enabled_orders() {
        let mut list = ResourcePackList::default();
        list.packs = vec![
            pack("A", "a", true, 40),
            pack("B", "b", false, 7),
            pack("C", "c", true, 10),
        ];
        list.clean_up_priority();
        assert_eq!(list.packs[0].sorting_order, 1);
        assert_eq!(list.packs[1].sorting_order, 7, "disabled untouched");
        assert_eq!(list.packs[2].sorting_order, 0);
    }

    /// `SetResourcePackAsTopPriority` (`:211-226`): max-of-others + 1; the
    /// disabled early return; the empty-neighbourhood 0.
    #[test]
    fn top_priority_lands_above_every_other_enabled_pack() {
        let mut list = ResourcePackList::default();
        list.packs = vec![
            pack("A", "a", true, 3),
            pack("B", "b", true, 8),
            pack("C", "c", false, 100),
        ];
        list.set_top_priority(0);
        assert_eq!(list.packs[0].sorting_order, 9);
        list.set_top_priority(2);
        assert_eq!(list.packs[2].sorting_order, 100, "disabled untouched");
        let mut solo = ResourcePackList::default();
        solo.packs = vec![pack("S", "s", true, 50)];
        solo.set_top_priority(0);
        assert_eq!(solo.packs[0].sorting_order, 0, "the -1 seed + 1");
    }

    /// `OffsetResourcePackPriority` (`:228-242`): the neighbour swap, the
    /// clamp at both ends, the disabled no-op.
    #[test]
    fn offset_swaps_with_the_clamped_neighbour() {
        let mut list = ResourcePackList::default();
        list.packs = vec![
            pack("A", "a", true, 0),
            pack("B", "b", true, 1),
            pack("C", "c", true, 2),
            pack("D", "d", false, 3),
        ];
        list.offset_priority(1, 1); // B <-> C
        assert_eq!(list.packs[1].sorting_order, 2);
        assert_eq!(list.packs[2].sorting_order, 1);
        list.offset_priority(0, -1); // clamped to self: no change
        assert_eq!(list.packs[0].sorting_order, 0);
        list.offset_priority(3, -1); // disabled: no change
        assert_eq!(list.packs[3].sorting_order, 3);
    }

    /// `ToJson` (`:48-53`): store order, the three entry fields.
    #[test]
    fn to_json_keeps_store_order_and_the_entry_fields() {
        let mut list = ResourcePackList::default();
        list.packs = vec![pack("Z", "z", true, 2), pack("A", "a", false, 0)];
        let j = list.to_json();
        assert_eq!(j[0]["FileName"], "z");
        assert_eq!(j[0]["Enabled"], true);
        assert_eq!(j[0]["SortingOrder"], 2);
        assert_eq!(j[1]["FileName"], "a");
        assert_eq!(j[1]["Enabled"], false);
    }

    /// `FromJson` (`:55-67`): saved entries carry their state, the directory
    /// pass appends the rest deduped, a missing dir is empty, a broken
    /// manifest is skipped (the try/catch, `:110-113`).
    #[test]
    fn from_config_merges_saved_entries_and_directories() {
        let root = std::env::temp_dir().join(format!("tr_packs_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (dir, name) in [("saved", "Saved Pack"), ("fresh", "Fresh Pack")] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
            std::fs::write(
                root.join(dir).join("pack.json"),
                format!(
                    "{{\"Name\":\"{name}\",\"Description\":\"d\",\"Author\":\"a\",\
                     \"Version\":{{\"major\":1,\"minor\":2}}}}"
                ),
            )
            .unwrap();
        }
        std::fs::create_dir_all(root.join("broken")).unwrap(); // no pack.json
        let saved = serde_json::json!([
            {"FileName": "saved", "Enabled": true, "SortingOrder": 4},
            {"FileName": "ghost", "Enabled": true, "SortingOrder": 0},
        ]);
        let list = ResourcePackList::from_config(&saved, &root);
        assert_eq!(list.packs.len(), 2, "ghost missing, broken skipped");
        assert_eq!(list.packs[0].file_name, "saved");
        assert!(list.packs[0].is_enabled);
        assert_eq!(list.packs[0].sorting_order, 4);
        assert_eq!(list.packs[0].version.formatted(), "1.2");
        assert_eq!(list.packs[1].file_name, "fresh");
        assert!(!list.packs[1].is_enabled);
        // A missing directory is the empty list (`:57-60`).
        assert!(ResourcePackList::from_config(&saved, &root.join("nope")).packs.is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    fn temp_root(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("tr_packs_test_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        root
    }

    fn write_pack(root: &Path, dir: &str, name: &str) {
        std::fs::create_dir_all(root.join(dir)).unwrap();
        std::fs::write(
            root.join(dir).join("pack.json"),
            format!(
                "{{\"Name\":\"{name}\",\"Description\":\"d\",\"Author\":\"a\",\
                 \"Version\":{{\"major\":1,\"minor\":0}}}}"
            ),
        )
        .unwrap();
    }

    /// `CreatePackEntryListFromJson` (`:183-199`) / `ToObject<List<ResourcePackEntry>>`
    /// (`:190`): Json.NET coerces primitives to the `ResourcePackEntry` fields
    /// (`ResourcePackList.cs:14-21`) — `FileName` number/bool -> text via
    /// `Convert.ChangeType` (`123` -> `"123"`, `true` -> `"True"`), `Enabled`
    /// `"true"`/`"False"`/`1` -> bool, `SortingOrder` numeric string / float
    /// -> int (`Convert.ToInt32`, ties-to-even); missing members keep the
    /// field defaults (`FileName = null`, `Enabled = false`, `SortingOrder = 0`).
    /// The `{}` entry is skipped by the `FileName == null` gate (`:85-88`).
    #[test]
    fn saved_entries_convert_fields_like_json_net() {
        let root = temp_root("coerce");
        for (dir, name) in [("123", "Num"), ("flag", "Flag"), ("plain", "Plain")] {
            write_pack(&root, dir, name);
        }
        let saved = serde_json::json!([
            {"FileName": 123, "Enabled": "true", "SortingOrder": "7"},
            {"FileName": true, "Enabled": 1, "SortingOrder": 2.0},
            {"FileName": "plain", "Enabled": "False", "SortingOrder": 3.5},
            {},
        ]);
        let list = ResourcePackList::from_config(&saved, &root);
        // `true` -> "True": no such folder, so that entry is skipped like any
        // missing path; "123" and "plain" resolve, "flag" is fresh.
        assert_eq!(list.packs.len(), 3, "the bool FileName coercion is \"True\"");
        let num = list.packs.iter().find(|p| p.file_name == "123").unwrap();
        assert!(num.is_enabled, "\"true\" -> true");
        assert_eq!(num.sorting_order, 7, "\"7\" -> 7");
        let plain = list.packs.iter().find(|p| p.file_name == "plain").unwrap();
        assert!(!plain.is_enabled, "\"False\" -> false");
        assert_eq!(plain.sorting_order, 4, "3.5 rounds ties-to-even to 4");
        let flag = list.packs.iter().find(|p| p.file_name == "flag").unwrap();
        assert!(!flag.is_enabled, "fresh directory pack keeps the default state");
        assert_eq!(flag.sorting_order, 0);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The non-nullable `ResourcePackEntry` fields (`ResourcePackList.cs:14-21`)
    /// reject an explicit `null` through Json.NET (`JsonSerializationException`
    /// from `ToObject` at `:190`, which `:193` does not catch). The port's
    /// robustness deviation voids the whole saved list; the directory pass
    /// still runs with the default disabled state.
    #[test]
    fn explicit_null_in_saved_entry_voids_the_saved_list() {
        let root = temp_root("null");
        write_pack(&root, "a", "A");
        write_pack(&root, "b", "B");
        let bad_lists = [
            serde_json::json!([
                {"FileName": "a", "Enabled": true, "SortingOrder": 4},
                {"FileName": "b", "Enabled": null, "SortingOrder": 1},
            ]),
            serde_json::json!([
                {"FileName": "a", "Enabled": true, "SortingOrder": 4},
                {"FileName": "b", "Enabled": true, "SortingOrder": null},
            ]),
            serde_json::json!([
                {"FileName": "a", "Enabled": "not-a-bool", "SortingOrder": 4},
            ]),
            serde_json::json!([
                {"FileName": {"nested": true}, "Enabled": true, "SortingOrder": 4},
            ]),
        ];
        for bad in bad_lists {
            let list = ResourcePackList::from_config(&bad, &root);
            assert_eq!(list.packs.len(), 2, "both dirs come from the directory pass");
            assert!(
                list.packs
                    .iter()
                    .all(|p| !p.is_enabled && p.sorting_order == 0),
                "the saved entries were voided"
            );
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `ResourcePackVersion` is a struct of non-nullable `int` members
    /// (`ResourcePackVersion.cs:8-14`): Json.NET converts numeric strings and
    /// fractional floats, and raises on an explicit `null` member, so the
    /// pack is skipped (`ResourcePack.cs:133`, list try/catch
    /// `ResourcePackList.cs:130-133`).
    #[test]
    fn manifest_version_members_convert_like_json_net() {
        let root = temp_root("version");
        std::fs::create_dir_all(root.join("ok")).unwrap();
        std::fs::write(
            root.join("ok").join("pack.json"),
            r#"{"Name":"Ok","Description":"d","Author":"a","Version":{"major":"1","minor":2.6}}"#,
        )
        .unwrap();
        let pack = ResourcePack::from_dir(&root.join("ok")).expect("numeric strings convert");
        assert_eq!(pack.version.formatted(), "1.3", "2.6 rounds ties-to-even to 3");
        std::fs::create_dir_all(root.join("bad")).unwrap();
        std::fs::write(
            root.join("bad").join("pack.json"),
            r#"{"Name":"Bad","Description":"d","Author":"a","Version":{"major":null,"minor":2}}"#,
        )
        .unwrap();
        assert!(
            ResourcePack::from_dir(&root.join("bad")).is_none(),
            "an explicit null in a non-nullable int member raises"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `LoadManifest` (`ResourcePack.cs:125-128`): `StreamReader` detects and
    /// strips a UTF-8/UTF-16 BOM and decodes UTF-16 before `JObject.Parse`;
    /// `serde_json::from_str` would reject a leading U+FEFF (AUDIT 4 c21089 /
    /// c21090).
    #[test]
    fn manifest_with_a_bom_loads() {
        let root = temp_root("bom");
        let json =
            r#"{"Name":"Bom","Description":"d","Author":"a","Version":{"major":1,"minor":0}}"#;
        let mut utf8 = vec![0xEF, 0xBB, 0xBF];
        utf8.extend_from_slice(json.as_bytes());
        let mut utf16le = vec![0xFF, 0xFE];
        for u in json.encode_utf16() {
            utf16le.extend_from_slice(&u.to_le_bytes());
        }
        let mut utf16be = vec![0xFE, 0xFF];
        for u in json.encode_utf16() {
            utf16be.extend_from_slice(&u.to_be_bytes());
        }
        for (dir, bytes) in [("utf8", utf8), ("le", utf16le), ("be", utf16be)] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
            std::fs::write(root.join(dir).join("pack.json"), &bytes).unwrap();
            let pack = ResourcePack::from_dir(&root.join(dir))
                .unwrap_or_else(|| panic!("{dir} BOM manifest should load"));
            assert_eq!(pack.name, "Bom");
            assert_eq!((pack.version.major, pack.version.minor), (1, 0));
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `Extensions.Value<string>` (`ResourcePack.cs:130-132`): a missing key
    /// or an explicit JSON null yields null without an exception, so the pack
    /// loads with empty metadata; a non-scalar token still skips it (AUDIT 4
    /// c21091 / c21092 / c21093).
    #[test]
    fn manifest_with_missing_or_null_metadata_still_loads() {
        let root = temp_root("meta");
        std::fs::create_dir_all(root.join("missing")).unwrap();
        std::fs::write(
            root.join("missing").join("pack.json"),
            r#"{"Version":{"major":2,"minor":3}}"#,
        )
        .unwrap();
        let p = ResourcePack::from_dir(&root.join("missing")).expect("missing metadata loads");
        assert_eq!(
            (p.name.as_str(), p.description.as_str(), p.author.as_str()),
            ("", "", "")
        );
        assert_eq!(p.version.formatted(), "2.3");
        std::fs::create_dir_all(root.join("null")).unwrap();
        std::fs::write(
            root.join("null").join("pack.json"),
            r#"{"Name":null,"Description":null,"Author":null,"Version":{"major":1,"minor":0}}"#,
        )
        .unwrap();
        let p = ResourcePack::from_dir(&root.join("null")).expect("null metadata loads");
        assert_eq!(
            (p.name.as_str(), p.description.as_str(), p.author.as_str()),
            ("", "", "")
        );
        std::fs::create_dir_all(root.join("object")).unwrap();
        std::fs::write(
            root.join("object").join("pack.json"),
            r#"{"Name":{"x":1},"Version":{"major":1,"minor":0}}"#,
        )
        .unwrap();
        assert!(ResourcePack::from_dir(&root.join("object")).is_none());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// AUDIT 4 c21081-c21088: Json.NET member/coercion witnesses — lowercase
    /// saved-entry keys bind, `SortingOrder: true` -> 1, float text loses the
    /// `.0` (`2.0` -> `"2"`), and an exact `major` key beats a case variant.
    #[test]
    fn json_net_member_matching_and_number_text_witnesses() {
        let root = temp_root("audit4");
        write_pack(&root, "2", "Num");
        write_pack(&root, "plain", "Plain");
        let saved = serde_json::json!([
            {"filename": "2", "enabled": true, "sortingorder": true},
        ]);
        let list = ResourcePackList::from_config(&saved, &root);
        let num = list.packs.iter().find(|p| p.file_name == "2").unwrap();
        assert!(num.is_enabled, "lowercase keys bind");
        assert_eq!(num.sorting_order, 1, "JSON bool SortingOrder -> 1");
        assert!(list.packs.iter().any(|p| p.file_name == "plain"));
        assert_eq!(json_text(&serde_json::json!(2.0)), Some("2".to_string()));
        assert_eq!(json_text(&serde_json::json!(123.0)), Some("123".to_string()));
        assert_eq!(json_text(&serde_json::json!(1e30)), Some("1E+30".to_string()));
        assert_eq!(json_integer(&serde_json::json!(true)), Some(1));
        let v = serde_json::json!({"Major": 1, "major": 2});
        assert_eq!(version_member(&v, "major"), Some(2), "exact key wins");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// `ResourcePack.GetContentSource` (`IO/ResourcePack.cs:87-106`, `:101`):
    /// the content source of an uncompressed pack is `<FullPath>/Content`.
    #[test]
    fn content_dir_is_the_pack_content_subfolder() {
        let p = pack("A", "a", true, 0);
        assert_eq!(p.content_dir(), PathBuf::from("a").join("Content"));
    }

    /// `AssetSourceController.UseResourcePacks` (`AssetSourceController.cs:38-63`):
    /// the enabled packs' content sources in `EnabledPacks` order (`:45-47`) —
    /// `SortingOrder` first (`ResourcePackList.cs:25-28`), disabled excluded;
    /// the static sources follow (`:48`) and LanguageManager/audio take the
    /// reversed copy (`:53-60`).
    #[test]
    fn content_source_dirs_follow_enabled_packs_order() {
        let mut list = ResourcePackList::default();
        list.packs = vec![
            pack("Beta", "b", true, 5),
            pack("Alpha", "a", true, 9),
            pack("Hidden", "h", false, 0),
            pack("Gamma", "g", true, 1),
        ];
        assert_eq!(
            list.content_source_dirs(),
            vec![
                PathBuf::from("g").join("Content"),
                PathBuf::from("b").join("Content"),
                PathBuf::from("a").join("Content"),
            ]
        );
        let mut reversed = list.content_source_dirs();
        reversed.reverse();
        assert_eq!(
            reversed,
            vec![
                PathBuf::from("a").join("Content"),
                PathBuf::from("b").join("Content"),
                PathBuf::from("g").join("Content"),
            ],
            "the reversed copy LanguageManager/audio receive (:53-60)"
        );
    }

    /// `ResourcePack.Icon`'s lazy getter (`IO/ResourcePack.cs:42-52`,
    /// `:108-116`): each decode reads `icon.png` from disk (`image::open`),
    /// so a pack object created on a later menu open (`Main.cs:53823`) sees
    /// a changed icon; a missing file yields `None` (the UI fallback,
    /// `:110-112`).
    #[test]
    fn icon_image_decodes_the_pack_icon_on_demand() {
        let root = temp_root("icon");
        write_pack(&root, "pix", "Pix");
        let pack = ResourcePack::from_dir(&root.join("pix")).unwrap();
        assert!(pack.icon_image().is_none(), "no icon.png -> atlas fallback");
        image::save_buffer(
            root.join("pix").join("icon.png"),
            &[10u8, 20, 30, 255, 40, 50, 60, 128],
            2,
            1,
            image::ColorType::Rgba8,
        )
        .unwrap();
        let img = pack.icon_image().expect("icon.png decoded on demand");
        assert_eq!(img.name, pack_icon_sheet_name("pix"));
        assert_eq!((img.width, img.height), (2, 1));
        assert_eq!(img.rgba, vec![10, 20, 30, 255, 40, 50, 60, 128]);
        assert_eq!(img.layout, tr_render::SheetLayout::Raw);
        // Re-read on the next decode: swapping the file is visible to a fresh
        // `ResourcePack` (the C# list is rebuilt on every menu open).
        image::save_buffer(
            root.join("pix").join("icon.png"),
            &[1u8, 2, 3, 255],
            1,
            1,
            image::ColorType::Rgba8,
        )
        .unwrap();
        let fresh = ResourcePack::from_dir(&root.join("pix")).unwrap();
        assert_eq!(fresh.icon_image().unwrap().rgba, vec![1, 2, 3, 255]);
        let _ = std::fs::remove_dir_all(&root);
    }
}
