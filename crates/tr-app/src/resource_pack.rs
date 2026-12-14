//! Resource packs — `Terraria.IO.ResourcePack` (`IO/ResourcePack.cs:13-152`)
//! and `ResourcePackList` (`IO/ResourcePackList.cs:12-197`), the data layer
//! behind `UIResourcePackSelectionMenu` / `UIResourcePackInfoMenu` /
//! `UIWorkshopSelectResourcePackToPublish` (W4-d84, research/18 rows 2/5/6).
//!
//! Deviations (docs/ANALYSIS.md "The Workshop/ResourcePack screens"):
//! - Zip packs are not enumerated (`CreatePacksFromZips`, `:136-154`): the
//!   port has no zip reader; directory packs and saved-json entries that
//!   point at directories are the whole list. `is_compressed` stays false.
//! - `SocialAPI.Workshop == null` (no Steam): the workshop-folder pass
//!   (`CreatePacksFromWorkshopFolders`, `:156-180`) and the saved-entry
//!   workshop fallback (`:94-99`) never run, so `Branding` is always `None`.
//! - The icon (`CreateIcon`, `:103-111`) is decoded on demand for the atlas
//!   (see [`icon_images`]); a pack without `icon.png` falls back to
//!   `Images/UI/DefaultResourcePackIcon`, exactly like the C#'s `:105-107`.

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

/// Json.NET `JToken.Value<string>()` (`ResourcePack.cs:130-132`): a string is
/// returned as-is; a number or boolean is its Json.NET text form (`123` ->
/// `"123"`, `true` -> `"True"`). A non-primitive token yields `None` (the C#
/// cast raises, so the caller skips the pack).
fn json_text(v: &serde_json::Value) -> Option<String> {
    match v {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Bool(b) => Some(if *b { "True" } else { "False" }.to_string()),
        serde_json::Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// Json.NET `ToObject<int>` for one scalar: an integer, or an integral float
/// such as `2.0`, that fits `i32`. A non-numeric or out-of-range value makes
/// the C# `ToObject` raise (skipping the pack / voiding the saved list), so it
/// maps to `None` here instead of wrapping like a bare `as` cast.
fn json_integer(v: &serde_json::Value) -> Option<i32> {
    let serde_json::Value::Number(n) = v else {
        return None;
    };
    if let Some(i) = n.as_i64() {
        return i32::try_from(i).ok();
    }
    if let Some(u) = n.as_u64() {
        return i32::try_from(u).ok();
    }
    let f = n.as_f64()?;
    if f.fract() == 0.0 && f >= i32::MIN as f64 && f <= i32::MAX as f64 {
        Some(f as i32)
    } else {
        None
    }
}

/// `ResourcePackEntry.SortingOrder` (`ResourcePackList.cs:14-20`): Json.NET
/// reads the whole saved array as `List<ResourcePackEntry>`, so an
/// out-of-range or non-numeric `SortingOrder` raises and voids the saved list
/// (`CreatePackEntryListFromJson`, `:182-198`). A missing/null member is the
/// default `0`.
fn entry_sorting_order(e: &serde_json::Value) -> Option<i32> {
    match e.get("SortingOrder") {
        None | Some(serde_json::Value::Null) => Some(0),
        Some(v) => json_integer(v),
    }
}

/// One `ResourcePackVersion` member (`ResourcePackVersion.cs:10-14`).
/// Json.NET deserialises with `GetClosestMatchProperty`, which tries the exact
/// name and then case-insensitively, and leaves a missing/null member at the
/// field's default `0` (`ResourcePack.cs:128`). A present member that is not an
/// integer (or an integral float) or does not fit `int` makes
/// `ToObject<ResourcePackVersion>` throw, so the caller skips the pack (`None`).
fn version_member(ver: &serde_json::Value, name: &str) -> Option<i32> {
    let map = ver.as_object()?;
    match map.iter().find(|(k, _)| k.as_str().eq_ignore_ascii_case(name)) {
        None => Some(0),
        Some((_, value)) => {
            if value.is_null() {
                Some(0)
            } else {
                json_integer(value)
            }
        }
    }
}

/// `ResourcePack` (`IO/ResourcePack.cs:13-152`) — the manifest fields
/// `LoadManifest` reads (`:113-129`) plus the two mutable UI fields
/// (`IsEnabled`/`SortingOrder`, `:60-62`). `Branding` is always `None`
/// (no Steam, module-header deviation).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ResourcePack {
    /// `FileName` (`:69`) — the folder name under `ResourcePacks/`.
    pub file_name: String,
    /// `FullPath` (`:71`).
    pub full_path: PathBuf,
    /// `Name` (`pack.json["Name"]`, `:125`).
    pub name: String,
    /// `Description` (`:126`).
    pub description: String,
    /// `Author` (`:127`).
    pub author: String,
    /// `Version` (`:128`).
    pub version: PackVersion,
    /// `IsEnabled` (`:60`) — the selection menu's toggle writes it.
    pub is_enabled: bool,
    /// `SortingOrder` (`:62`) — the enabled-list priority.
    pub sorting_order: i32,
    /// `IsCompressed` (`:64-68`) — always false (zip deviation).
    pub is_compressed: bool,
}

impl ResourcePack {
    /// The ctor + `LoadManifest` (`ResourcePack.cs:64-84`, `:113-129`) for a
    /// directory pack: `pack.json` must exist and parse, else the pack is
    /// rejected (the C# throws; the list catches and skips, `:129-132`).
    pub(crate) fn from_dir(path: &Path) -> Option<Self> {
        let text = std::fs::read_to_string(path.join("pack.json")).ok()?;
        let v: serde_json::Value = serde_json::from_str(&text).ok()?;
        // `jObject["Name"].Value<string>()` etc. (`:125-128`) — a missing
        // key throws in the C# (NullReferenceException), caught by the
        // list's try/catch: the pack is skipped here too. A primitive value
        // is coerced to text (`Value<string>`: `123` -> `"123"`, `true` ->
        // `"True"`), not only a JSON string.
        let name = json_text(v.get("Name")?)?;
        let description = json_text(v.get("Description")?)?;
        let author = json_text(v.get("Author")?)?;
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
}

/// `ResourcePack.CreateIcon` (`IO/ResourcePack.cs:103-111`): the atlas sheet
/// name for a pack's own `icon.png` (the screen draws it at 64x64 inside the
/// 72x72 border, `UIResourcePack.cs:109-114`). K9-13.
pub(crate) fn pack_icon_sheet_name(file_name: &str) -> String {
    format!("ResourcePackIcon/{file_name}")
}

/// The decoded `icon.png` images of every parsed directory pack, ready to pack
/// into the UI atlas (`CreateIcon`'s `Texture2D.FromStream`, `IO/ResourcePack.cs:
/// 103-111`). Only a folder whose `pack.json` parses contributes — `CreateIcon`
/// is reachable only from a live `ResourcePack` (`:66-85`). A pack without the
/// file keeps the fallback (`:105-107`). K9-13.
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
        if ResourcePack::from_dir(&path).is_none() {
            continue;
        }
        let icon = path.join("icon.png");
        if !icon.is_file() {
            continue;
        }
        let Ok(img) = image::open(&icon) else {
            continue;
        };
        let rgba = img.to_rgba8();
        let Some(folder) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else {
            continue;
        };
        out.push(tr_render::AtlasImage {
            name: pack_icon_sheet_name(&folder),
            width: rgba.width(),
            height: rgba.height(),
            rgba: rgba.into_raw(),
            layout: tr_render::SheetLayout::Raw,
        });
    }
    out
}

/// `ResourcePackList` (`IO/ResourcePackList.cs:12-197`) — the flat
/// `_resourcePacks` store (`:22`) with the three sorted views.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ResourcePackList {
    pub packs: Vec<ResourcePack>,
}

/// The `Name, Version, FileName` tiebreak every view shares
/// (`ResourcePackList.cs:26-37`). The C# string keys use
/// `Comparer<string>.Default` (culture-sensitive); the port compares ordinal
/// bytes — a deliberate deviation for determinism (locale collation is not
/// available here).
fn by_name_version_file(a: &ResourcePack, b: &ResourcePack) -> std::cmp::Ordering {
    a.name
        .cmp(&b.name)
        .then(a.version.cmp(&b.version))
        .then(a.file_name.cmp(&b.file_name))
}

impl ResourcePackList {
    /// `EnabledPacks` (`ResourcePackList.cs:24-27`): `IsEnabled`,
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

    /// `DisabledPacks` (`:29-32`): `!IsEnabled`, `orderby Name, Version,
    /// FileName`.
    pub(crate) fn disabled_packs(&self) -> Vec<usize> {
        let mut idx: Vec<usize> = (0..self.packs.len())
            .filter(|&i| !self.packs[i].is_enabled)
            .collect();
        idx.sort_by(|&a, &b| by_name_version_file(&self.packs[a], &self.packs[b]));
        idx
    }

    /// `AllPacks` (`:34-37`): `orderby Name, Version, FileName`.
    pub(crate) fn all_packs(&self) -> Vec<usize> {
        let mut idx: Vec<usize> = (0..self.packs.len()).collect();
        idx.sort_by(|&a, &b| by_name_version_file(&self.packs[a], &self.packs[b]));
        idx
    }

    /// `ToJson` (`:47-53`): one `{FileName, Enabled, SortingOrder}` entry
    /// per pack, in store order (the C# `Select` keeps `_resourcePacks`
    /// order — the entry struct's fields, `:14-20`).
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

    /// `FromJson` (`:55-66`) minus the zip/workshop passes (module-header
    /// deviations): the saved entries first (`CreatePacksFromSavedJson`,
    /// `:81-114` — only entries whose path exists, carrying their
    /// `Enabled`/`SortingOrder`), then the directory pass
    /// (`CreatePacksFromDirectories`, `:116-134` — every folder not already
    /// listed, default state). A missing dir is the empty list (`:57-60`).
    pub(crate) fn from_config(saved: &serde_json::Value, search_path: &Path) -> Self {
        let mut out = Self::default();
        if !search_path.is_dir() {
            return out;
        }
        // `CreatePackEntryListFromJson` (`:182-198`): a non-array or empty
        // value is the empty entry list. Newtonsoft deserialises the whole
        // array as `List<ResourcePackEntry>`; an element that is not an object
        // or whose `SortingOrder` overflows `int` throws and drops the
        // *entire* saved list (the directory pass below still runs). Mirror
        // that: a malformed element voids all saved entries instead of
        // skipping only the bad one.
        if let Some(entries) = saved
            .as_array()
            .filter(|a| a.iter().all(|e| e.is_object() && entry_sorting_order(e).is_some()))
        {
            for e in entries {
                let Some(file_name) = e.get("FileName").and_then(|v| v.as_str()) else {
                    continue; // `item.FileName == null` (`:86-89`)
                };
                let path = search_path.join(file_name);
                // `File.Exists || Directory.Exists` (`:92`) — directories
                // only in the port (zip deviation).
                if !path.is_dir() {
                    continue;
                }
                if let Some(mut pack) = ResourcePack::from_dir(&path) {
                    pack.is_enabled = e.get("Enabled").and_then(|v| v.as_bool()).unwrap_or(false);
                    pack.sorting_order = entry_sorting_order(e).unwrap_or(0);
                    out.packs.push(pack);
                }
            }
        }
        // `CreatePacksFromDirectories` (`:116-134`): the C# appends in
        // `Directory.GetDirectories` filesystem order (not guaranteed
        // alphabetical); the port sorts for determinism, deduped by
        // `FileName` (`:124`).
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

    /// `Publishable` (`:68-79`) — the publish screen's list: zips +
    /// directories, no saved state. The port's zip deviation leaves the
    /// directory pass only; every pack keeps the default disabled state.
    pub(crate) fn publishable(search_path: &Path) -> Self {
        Self::from_config(&serde_json::Value::Array(vec![]), search_path)
    }

    /// `CleanUpResourcePackPriority` (`UIResourcePackSelectionMenu.cs:277-285`):
    /// the enabled packs renumber 0..n in `SortingOrder` order.
    pub(crate) fn clean_up_priority(&mut self) {
        for (n, i) in self.enabled_packs().into_iter().enumerate() {
            self.packs[i].sorting_order = n as i32;
        }
    }

    /// `SetResourcePackAsTopPriority` (`UIResourcePackSelectionMenu.cs:209-224`):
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

    /// `OffsetResourcePackPriority` (`UIResourcePackSelectionMenu.cs:226-240`):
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

    /// `EnabledPacks`/`DisabledPacks`/`AllPacks` (`ResourcePackList.cs:24-37`):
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

    /// `CleanUpResourcePackPriority` (`:277-285`): renumber in order.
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

    /// `SetResourcePackAsTopPriority` (`:209-224`): max-of-others + 1; the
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

    /// `OffsetResourcePackPriority` (`:226-240`): the neighbour swap, the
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

    /// `ToJson` (`:47-53`): store order, the three entry fields.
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

    /// `FromJson` (`:55-66`): saved entries carry their state, the directory
    /// pass appends the rest deduped, a missing dir is empty, a broken
    /// manifest is skipped (the try/catch, `:109-112`).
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
}
