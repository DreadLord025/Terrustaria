//! The scenario-test loadouts (`Testing/ScenarioTestLoadout.cs:12-279`) —
//! the `/saveloadout` / `/loadout` / `/loadouts` debug commands' data layer
//! (W4-d85 row 8's backend): the JSON record shape, the `Loadouts` directory
//! under `Main.SavePath`, and `Apply`'s player write.
//!
//! Deviations (docs/ANALYSIS.md "Debug lists (W4-d85)"): the JSON reader is
//! `serde_json::Value` walks rather than Newtonsoft's
//! `EasyDeserializationJsonContractResolver` (the shipped files carry the
//! plain PascalCase field names); the minion-respawn half's silent shot
//! ports the summon-staff spawn arms plus the Clay Pot's generic-tail
//! respawn (`respawn_minions`) — the rest of `ItemCheck_Shoot`'s per-item
//! tail stays on the use path.
//! `EquipmentLoadout` (`decompiled/Terraria/EquipmentLoadout.cs`) — the three
//! swappable armor/dye sets behind the loadout buttons (`Main.DrawLoadoutButtons`,
//! `Main.cs:41935-41991`).
//!
//! The port keeps the live equipment arrays on `App.equip` (`inv::EquipSlots`);
//! a loadout stores the *other two* sets plus their share flags. `Swap`
//! exchanges the live arrays with the stored ones exactly as the C# does
//! (`EquipmentLoadout.cs:63-80`), so `TrySwitchingLoadout`'s two-swap shape
//! (`Player.cs:5665-5666`) moves the current set into its slot and the target
//! set out. The per-item `favorited` flag doubles as the loadout-share flag in
//! the equip contexts (`ItemSlot.canLoadoutShareAt`, `ItemSlot.cs:395-399`);
//! the port's grid favorites ride `App.favorite_slots`, so the equip-side
//! flags get their own 30-bit word per loadout here.
use std::path::{Path, PathBuf};

use crate::inv;
use crate::item::ItemSlot;
use crate::itemdata;
use crate::lang_tables;
use crate::player::Player;
use crate::inv::{ARMOR, DYE};
use crate::item::EMPTY_SLOT;

/// `ScenarioTestLoadout.ItemRecord` (`ScenarioTestLoadout.cs:14-23`).
#[derive(Clone, Debug, PartialEq)]
pub struct ItemRecord {
    pub index: usize,
    /// `ItemID.Search.GetName(item.type)` — the const name.
    pub kind_name: String,
    /// `ItemRecord.Prefix` is a C# `int` (`ScenarioTestLoadout.cs:21`):
    /// negative values carry `Item.Prefix`'s `-1..-4` sentinels.
    pub prefix: i32,
    pub stack: i32,
}

/// `ScenarioTestLoadout.BuffRecord` (`:25-32`).
#[derive(Clone, Debug, PartialEq)]
pub struct BuffRecord {
    pub index: usize,
    pub kind_name: String,
    pub time: i32,
}

/// `ScenarioTestLoadout.MinionRecord` (`:34-39`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MinionRecord {
    pub item_type: i32,
    pub item_prefix: i32,
}

/// `ScenarioTestLoadout` (`:41-65`) — every field Newtonsoft serialises
/// (`DefaultValueHandling.Ignore` drops the defaults on write; the reader
/// tolerates their absence).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScenarioTestLoadout {
    pub day_time: bool,
    pub time_of_day: i32,
    /// `ScenarioTestLoadout.SelectedItem` (`ScenarioTestLoadout.cs:46`) is a
    /// C# `int` handed to `Select(int)` (`Player.cs:470-502`): a negative
    /// value is valid JSON and must not reject the file (`A01-0039`).
    pub selected_item: i32,
    pub life: i32,
    pub life_max: i32,
    pub mana: i32,
    pub mana_max: i32,
    pub minions: Vec<MinionRecord>,
    pub items_inventory: Vec<ItemRecord>,
    pub items_ammo: Vec<ItemRecord>,
    pub items_armor: Vec<ItemRecord>,
    pub items_equipment: Vec<ItemRecord>,
    pub buffs: Vec<BuffRecord>,
}

/// `ScenarioTestLoadout.LoadoutsPath` (`:271`): `Main.SavePath/Loadouts` —
/// the port's `Terrustaria/Loadouts` (`save.rs`'s mirror).
pub fn loadouts_dir() -> Option<PathBuf> {
    Some(tr_core::save::default_world_dir()?.parent()?.join("Loadouts"))
}

/// `ItemID.Search.TryGetId` (`ID/ItemID.cs`'s name→id reverse) over the
/// port's const-name table (`itemdata::NAMES`).
pub fn item_id_for_name(name: &str) -> Option<u16> {
    itemdata::NAMES
        .iter()
        .position(|&n| n == name)
        .map(|i| i as u16)
}

/// `BuffID.Search.GetId` over the port's const-name table
/// (`lang_tables::BUFF_ID`). An unknown name is the C# `GetId`'s throw:
/// `None` here, and [`deserialize`] rejects a file that carries one (as it
/// rejects an out-of-range record index, which the C# array writes throw on).
pub fn buff_id_for_name(name: &str) -> Option<i32> {
    lang_tables::BUFF_ID
        .iter()
        .find(|(_, n)| *n == name)
        .map(|(id, _)| *id)
}

/// Newtonsoft's member lookup (`DefaultContractResolver`'s
/// `JsonPropertyCollection.GetClosestMatchProperty`): an exact key wins,
/// otherwise the first key equal ignoring ASCII case.
fn get_ci<'a>(v: &'a serde_json::Value, key: &str) -> Option<&'a serde_json::Value> {
    let obj = v.as_object()?;
    obj.get(key).or_else(|| {
        obj.iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, x)| x)
    })
}

/// Newtonsoft's known list fields: a present value must be an array
/// (`ScenarioTestLoadout.cs:41-65`); absent or `null` keeps the empty list.
fn list_or_missing(v: &serde_json::Value, key: &str) -> bool {
    get_ci(v, key).is_none_or(|x| x.is_null() || x.is_array())
}

/// A known `string` field holding a container is the type mismatch
/// Newtonsoft aborts the whole file on (`:195`, caught by
/// `TryReadFromFilePath` `:234-237`); the walk below would skip it.
fn scalar_or_missing(v: &serde_json::Value, key: &str) -> bool {
    get_ci(v, key).is_none_or(|x| !x.is_array() && !x.is_object())
}

/// Newtonsoft's `string` binding (`ConvertUtils.ConvertOrCast`): a string
/// passes through, a number/bool coerces to its invariant string (`"5"`,
/// `"True"`/`"False"`); `null` and containers stay `None` (the record skip /
/// the C# throw). Used for buff `Type` so `"Type": 5` reaches the failed
/// `BuffID.Search.GetId` rejection instead of being silently skipped.
fn string_value_of(x: &serde_json::Value) -> Option<String> {
    match x {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Number(n) => Some(
            n.as_i64()
                .map(|i| i.to_string())
                .or_else(|| n.as_u64().map(|u| u.to_string()))
                .unwrap_or_else(|| format!("{}", n.as_f64().unwrap_or(0.0))),
        ),
        serde_json::Value::Bool(b) => Some(if *b { "True" } else { "False" }.to_string()),
        _ => None,
    }
}

/// `Convert.ToInt32(double)`: banker's rounding, rejecting NaN/∞ and
/// anything outside the `int` range (C# `OverflowException`).
fn int_from_f64(f: f64) -> Option<i32> {
    if !f.is_finite() {
        return None;
    }
    let r = f.round_ties_even();
    if r < f64::from(i32::MIN) || r > f64::from(i32::MAX) {
        return None;
    }
    Some(r as i32)
}

/// Newtonsoft's `int` binding (`ScenarioTestLoadout.cs:14-53`,
/// `ConvertUtils.ConvertOrCast`): a JSON integer, a float token rounded by
/// `Convert.ToInt32`, a bool (0/1) or a numeric string (trimmed,
/// `int.TryParse`). `null`, a container, a non-numeric string or a value
/// outside `Int32` is the mismatch the C# throws on (`:195`, caught by
/// `TryReadFromFilePath` `:234-237`).
fn int_value_of(x: &serde_json::Value) -> Option<i32> {
    match x {
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                i32::try_from(i).ok()
            } else if let Some(u) = n.as_u64() {
                i32::try_from(u).ok()
            } else {
                int_from_f64(n.as_f64()?)
            }
        }
        serde_json::Value::String(s) => s.trim().parse::<i32>().ok(),
        serde_json::Value::Bool(b) => Some(i32::from(*b)),
        _ => None,
    }
}

fn int_or_missing(v: &serde_json::Value, key: &str) -> bool {
    get_ci(v, key).is_none_or(|x| int_value_of(x).is_some())
}

/// The bound `int` value; `None` for an absent key (the field's default).
fn int_value(v: &serde_json::Value, key: &str) -> Option<i32> {
    get_ci(v, key).and_then(int_value_of)
}

/// Newtonsoft's `bool` binding (`ConvertUtils.ConvertOrCast`): a JSON bool,
/// a number (`Convert.ToBoolean`: 0 = false, any other value = true), or a
/// `"true"`/`"false"` string (trimmed, case-insensitive; `bool.TryParse`).
/// `null`, containers and other strings throw in the C# (`:195`).
fn bool_value_of(x: &serde_json::Value) -> Option<bool> {
    match x {
        serde_json::Value::Bool(b) => Some(*b),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Some(i != 0)
            } else if let Some(u) = n.as_u64() {
                Some(u != 0)
            } else {
                n.as_f64().map(|f| f != 0.0)
            }
        }
        serde_json::Value::String(s) => {
            let t = s.trim();
            if t.eq_ignore_ascii_case("true") {
                Some(true)
            } else if t.eq_ignore_ascii_case("false") {
                Some(false)
            } else {
                None
            }
        }
        _ => None,
    }
}

/// The bound `bool` value; `None` for an absent key (the field's default).
fn bool_value(v: &serde_json::Value, key: &str) -> Option<bool> {
    get_ci(v, key).and_then(bool_value_of)
}

/// A known `bool` field: absent passes (the default), a present value must
/// be Newtonsoft-coercible; `null` and containers throw in the C#.
fn bool_or_missing(v: &serde_json::Value, key: &str) -> bool {
    get_ci(v, key).is_none_or(|x| bool_value_of(x).is_some())
}

/// `ScenarioTestLoadout.Apply(Item[] items, List<ItemRecord>)` writes
/// `items[record.Index]` for each record whose type name resolves
/// (`ScenarioTestLoadout.cs:190-195`): a resolvable record whose index is
/// outside `0..slot_count` is the C# `IndexOutOfRangeException`. The port
/// surfaces that as a failed read (`None`) instead of silently dropping the
/// record later in [`apply_items`].
fn read_items(v: &serde_json::Value, key: &str, slot_count: usize) -> Option<Vec<ItemRecord>> {
    let mut out = Vec::new();
    if let Some(arr) = get_ci(v, key).and_then(|x| x.as_array()) {
        for e in arr {
            let ints = ["Index", "Prefix", "Stack"];
            if !e.is_object()
                || !ints.iter().all(|k| int_or_missing(e, k))
                || !scalar_or_missing(e, "Type")
            {
                return None; // a record the C# cannot bind
            }
            let Some(kind_name) = get_ci(e, "Type").and_then(|x| x.as_str()) else {
                continue;
            };
            let raw_index = int_value(e, "Index").unwrap_or(0);
            // A resolvable record's index must fit the target array (the C#
            // `items[record.Index]` write / `IndexOutOfRangeException`); an
            // unresolvable name skips the write in the C#, so its index is
            // never read.
            let index = if item_id_for_name(kind_name).is_some() {
                let idx = usize::try_from(raw_index).ok()?;
                if idx >= slot_count {
                    return None;
                }
                idx
            } else {
                usize::try_from(raw_index).unwrap_or(0)
            };
            out.push(ItemRecord {
                index,
                kind_name: kind_name.to_string(),
                prefix: int_value(e, "Prefix").unwrap_or(0),
                // `Item.stack` is a C# `int`; a negative stack is `IsAir`
                // (`Item.cs:385-388`), represented as the port's 0.
                stack: int_value(e, "Stack").unwrap_or(0).max(0),
            });
        }
    }
    Some(out)
}

/// `ScenarioTestLoadout.Deserialize` (`:193-196`): the JSON object's fields.
/// A non-object or malformed JSON answers `None` (the `TryReadFromFilePath`
/// catch, `:234-237`), as does a known key whose JSON type Newtonsoft could
/// not bind (it would throw, `:195`), a resolvable record index outside its
/// target array and an unknown buff name (the `Apply` array writes /
/// `BuffID.Search.GetId` throws, `:165`/`:195`).
pub fn deserialize(json: &str) -> Option<ScenarioTestLoadout> {
    // `File.ReadAllText` strips a BOM before `JsonConvert` sees the text
    // (`ScenarioTestLoadout.cs:238`); callers passing a raw string strip it too.
    let json = json.strip_prefix('\u{feff}').unwrap_or(json);
    let v: serde_json::Value = serde_json::from_str(&json_lenient(json)).ok()?;
    if !v.is_object() {
        return None;
    }
    let scalar_keys = [
        "TimeOfDay",
        "SelectedItem",
        "Life",
        "LifeMax",
        "Mana",
        "ManaMax",
    ];
    if !bool_or_missing(&v, "DayTime") || !scalar_keys.iter().all(|k| int_or_missing(&v, k)) {
        return None;
    }
    let list_keys = [
        "Minions",
        "Items_Inventory",
        "Items_Ammo",
        "Items_Armor",
        "Items_Equipment",
        "Buffs",
    ];
    if !list_keys.iter().all(|k| list_or_missing(&v, k)) {
        return None;
    }
    let mut minions = Vec::new();
    if let Some(arr) = get_ci(&v, "Minions").and_then(|x| x.as_array()) {
        for e in arr {
            let known = ["ItemType", "ItemPrefix"];
            if !e.is_object() || !known.iter().all(|k| int_or_missing(e, k)) {
                return None;
            }
            minions.push(MinionRecord {
                item_type: int_value(e, "ItemType").unwrap_or(0),
                item_prefix: int_value(e, "ItemPrefix").unwrap_or(0),
            });
        }
    }
    let mut buffs = Vec::new();
    if let Some(arr) = get_ci(&v, "Buffs").and_then(|x| x.as_array()) {
        for e in arr {
            let ints = ["Index", "Time"];
            if !e.is_object()
                || !ints.iter().all(|k| int_or_missing(e, k))
                || !scalar_or_missing(e, "Type")
            {
                return None;
            }
            let Some(kind_name) = get_ci(e, "Type").and_then(string_value_of) else {
                continue;
            };
            let index = usize::try_from(int_value(e, "Index").unwrap_or(0)).ok()?;
            // `buffType[record.Index] = BuffID.Search.GetId(record.Type)`
            // (`:165`): an out-of-range index or an unknown name throws in the
            // C#; the port rejects the file (`None`) instead of skipping it or
            // storing id 0.
            if index >= crate::buffs::MAX_BUFFS || buff_id_for_name(&kind_name).is_none() {
                return None;
            }
            buffs.push(BuffRecord {
                index,
                kind_name,
                time: int_value(e, "Time").unwrap_or(0),
            });
        }
    }
    Some(ScenarioTestLoadout {
        day_time: bool_value(&v, "DayTime").unwrap_or(false),
        time_of_day: int_value(&v, "TimeOfDay").unwrap_or(0),
        selected_item: int_value(&v, "SelectedItem").unwrap_or(0),
        life: int_value(&v, "Life").unwrap_or(0),
        life_max: int_value(&v, "LifeMax").unwrap_or(0),
        mana: int_value(&v, "Mana").unwrap_or(0),
        mana_max: int_value(&v, "ManaMax").unwrap_or(0),
        minions,
        items_inventory: read_items(&v, "Items_Inventory", inv::INV_SLOTS + 1)?,
        items_ammo: read_items(&v, "Items_Ammo", inv::INV_SLOTS + 1)?,
        items_armor: read_items(&v, "Items_Armor", ARMOR)?,
        items_equipment: read_items(&v, "Items_Equipment", inv::MISC)?,
        buffs,
    })
}

/// Json.NET's reader accepts `//` and `/* */` comments and trailing commas
/// before `}`/`]` (`JsonTextReader`, reached through
/// `JsonConvert.DeserializeObject`, `ScenarioTestLoadout.cs:202`), which
/// `serde_json` rejects; strip both outside strings before the strict parse.
fn json_lenient(json: &str) -> String {
    let b = json.as_bytes();
    let mut out = String::with_capacity(json.len());
    let mut i = 0;
    let mut in_string = false;
    while i < b.len() {
        if in_string {
            let ch = json[i..].chars().next().unwrap_or('"');
            out.push(ch);
            i += ch.len_utf8();
            if ch == '\\' {
                if let Some(esc) = json[i..].chars().next() {
                    out.push(esc);
                    i += esc.len_utf8();
                }
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match b[i] {
            b'"' => {
                in_string = true;
                out.push('"');
                i += 1;
            }
            b'/' if i + 1 < b.len() && b[i + 1] == b'/' => {
                i += 2;
                while i < b.len() && b[i] != b'\n' && b[i] != b'\r' {
                    i += 1;
                }
            }
            b'/' if i + 1 < b.len() && b[i + 1] == b'*' => {
                i += 2;
                while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                    i += 1;
                }
                i = (i + 2).min(b.len());
            }
            b',' if {
                let j = skip_json_trivia(b, i + 1);
                j < b.len() && matches!(b[j], b'}' | b']')
            } => {
                i += 1;
            }
            _ => {
                let ch = json[i..].chars().next().unwrap_or(' ');
                out.push(ch);
                i += ch.len_utf8();
            }
        }
    }
    out
}

/// Skip whitespace and Json.NET comments from `i`.
fn skip_json_trivia(b: &[u8], mut i: usize) -> usize {
    loop {
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if i + 1 < b.len() && b[i] == b'/' && b[i + 1] == b'/' {
            i += 2;
            while i < b.len() && b[i] != b'\n' && b[i] != b'\r' {
                i += 1;
            }
        } else if i + 1 < b.len() && b[i] == b'/' && b[i + 1] == b'*' {
            i += 2;
            while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(b.len());
        } else {
            return i;
        }
    }
}

/// `File.ReadAllText`'s BOM detection (`StreamReader`): UTF-8 BOM, UTF-16
/// LE/BE, UTF-32 LE/BE, otherwise UTF-8 with replacement characters (the
/// default encoding does not throw on invalid bytes).
fn decode_file_text(bytes: &[u8]) -> String {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(rest).into_owned();
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        if rest.len() >= 2 && rest[0] == 0 && rest[1] == 0 {
            return decode_utf32(&rest[2..], true);
        }
        return decode_utf16(rest, u16::from_le_bytes);
    }
    if let Some(rest) = bytes.strip_prefix(&[0x00, 0x00, 0xFE, 0xFF]) {
        return decode_utf32(rest, false);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        return decode_utf16(rest, u16::from_be_bytes);
    }
    String::from_utf8_lossy(bytes).into_owned()
}

fn decode_utf16(rest: &[u8], to_u16: fn([u8; 2]) -> u16) -> String {
    let units: Vec<u16> = rest
        .chunks_exact(2)
        .map(|c| to_u16([c[0], c[1]]))
        .collect();
    String::from_utf16_lossy(&units)
}

fn decode_utf32(rest: &[u8], little_endian: bool) -> String {
    rest.chunks_exact(4)
        .filter_map(|c| {
            let raw = [c[0], c[1], c[2], c[3]];
            let unit = if little_endian {
                u32::from_le_bytes(raw)
            } else {
                u32::from_be_bytes(raw)
            };
            char::from_u32(unit)
        })
        .collect()
}

/// `ScenarioTestLoadout.TryReadFromFilePath` (`:222-238`): missing file or
/// any read/parse failure answers `None`. Reads bytes and decodes exactly like
/// `File.ReadAllText` (`:238`), BOMs included.
pub fn try_read_from_file_path(path: &Path) -> Option<ScenarioTestLoadout> {
    let bytes = std::fs::read(path).ok()?;
    deserialize(&decode_file_text(&bytes))
}

/// The `Directory.GetFiles(path, "*json")` pattern: the name ends with
/// `json`, case-insensitively (the Win32 search pattern is).
fn has_json_extension(path: &Path) -> bool {
    path.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
        n.get(n.len().saturating_sub(4)..)
            .is_some_and(|t| t.eq_ignore_ascii_case("json"))
    })
}

/// `ScenarioTestLoadout.FindAll` (`:260-267`): `Directory.GetFiles(path,
/// "*json")` — every `*json` file, in the OS directory order. The C# never
/// sorts (`UIDebugLoadoutsList.cs:136` iterates `FindAll()` directly), so
/// neither does the port.
pub fn find_all(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && has_json_extension(p))
        .collect()
}

/// `Item.Prefix(record.Prefix)` on the fresh item (`ScenarioTestLoadout.cs:
/// 193`): the full `Item.Prefix` loop (`Item.cs:498-613`), including the
/// invalid-prefix reroll on the caller's `Main.rand` stream and the `(byte)`
/// store (`:611`). The port's `prefix::roll_prefix` carries the same loop
/// (`-1..-4` sentinels, the 1/4 + reduced-chance gates, `RollAPrefix`, the
/// rejected-multiplier retry), so a negative sentinel is never wrapped and a
/// prefix with no visible effect is rerolled instead of kept.
fn record_slot(id: u16, record: &ItemRecord, rng: &mut tr_core::UnifiedRandom) -> ItemSlot {
    // A05 c0241: `new Item(type)` runs the `Item.SetDefaults` epilogue — the
    // 226/1803-1807 redirects map to the canonical target (`Item.cs:41107-
    // 41110`, `itemdata::canonical_type`) and an `ItemID.Sets.Deprecated` id
    // airs through `TurnToAir()` -> `SetDefaults(0)` (`:41112-41115`). The
    // prefix roll then runs on the canonical non-air kind (`CanHavePrefixes`
    // is false for air, so an aired record draws nothing).
    let id = itemdata::canonical_type(id);
    // `item.stack = record.Stack` (`:194`): a negative C# int stack is
    // `IsAir` (`Item.cs:385-388`), the port's 0.
    let count = u32::try_from(record.stack).unwrap_or(0);
    if crate::item_sorting::DEPRECATED_ITEMS.contains(&id) {
        return ItemSlot {
            kind: 0,
            name: "",
            count,
            prefix: 0,
        };
    }
    ItemSlot {
        kind: id,
        name: crate::registry::name(id),
        count,
        prefix: crate::prefix::roll_prefix(id, record.prefix, rng) as u8 as u16,
    }
}

/// `Apply(Item[] items, List<ItemRecord>)` (`:179-191`): a record whose
/// type name resolves writes a fresh item at its index (unknown names are
/// skipped, `TryGetId`'s false arm). `index_base` is subtracted from the
/// record's vanilla absolute index. `rng` is the caller's `Main.rand` stream
/// for `Item.Prefix`'s rerolls (`ScenarioTestLoadout.cs:193`).
pub fn apply_items(
    slots: &mut [ItemSlot],
    records: &[ItemRecord],
    index_base: usize,
    rng: &mut tr_core::UnifiedRandom,
) {
    for record in records {
        let Some(id) = item_id_for_name(&record.kind_name) else {
            continue; // `TryGetId` false (`:183`)
        };
        let Some(local) = record.index.checked_sub(index_base) else {
            continue;
        };
        if local < slots.len() {
            slots[local] = record_slot(id, record, rng);
        }
    }
}

/// The C# applies both item lists to the WHOLE 59-slot `player.inventory`
/// (`ScenarioTestLoadout.cs:100-101`; `Player.cs:1560`), so a record's
/// `Index` is absolute. The port's split arrays cover the same space: grid
/// `0..50` → `inventory`, coins `50..54` → `equip.coins`, ammo `54..58` →
/// `equip.ammo` (`inv::INV_SLOTS`), and the 59th slot `58` →
/// `Main.mouseItem` (`Player.cs:5125/5140`; A05 c0242) — NOT `equip.trash`,
/// the separate `Player.trashItem` (`Player.cs:1480`).
/// `Prepare` only fills 0..10 and 54..58
/// (`:87-88`), but `Apply` honours whatever a file carries.
/// `Apply(Item[] items, List<ItemRecord>)` (`ScenarioTestLoadout.cs:185-198`)
/// walks the list ONCE in JSON record order and writes `items[record.Index]`,
/// so the `Item.Prefix` rerolls (`record_slot`) draw from the caller's
/// `Main.rand` stream in list order, not in index-range order (`A01-0040`).
fn apply_inventory_records(
    records: &[ItemRecord],
    inventory: &mut [ItemSlot; crate::item::INV],
    equip: &mut inv::EquipSlots,
    mouse_item: &mut ItemSlot,
    rng: &mut tr_core::UnifiedRandom,
) {
    for record in records {
        let Some(id) = item_id_for_name(&record.kind_name) else {
            continue; // `TryGetId` false (`:190`)
        };
        let slot = record_slot(id, record, rng);
        match record.index {
            i if i < crate::item::INV => inventory[i] = slot,
            i if i < crate::item::INV + inv::COINS => equip.coins[i - crate::item::INV] = slot,
            i if i < inv::INV_SLOTS => {
                equip.ammo[i - crate::item::INV - inv::COINS] = slot
            }
            i if i == inv::INV_SLOTS => *mouse_item = slot,
            _ => {}
        }
    }
}

/// The row-preview twin of [`apply_items`] over a sparse `Option` array —
/// the `UIDebugLoadoutItem` ctor's `Item[]` starts all-null and only the
/// records' indices fill (`UIDebugLoadoutItem.cs:47-51`); a null cell draws
/// no icon (`:56`). The live [`apply_items`] writes onto the player's real
/// (non-null) slots instead. `rng` feeds `Item.Prefix`'s rerolls.
pub fn apply_items_sparse(
    slots: &mut [Option<ItemSlot>],
    records: &[ItemRecord],
    index_base: usize,
    rng: &mut tr_core::UnifiedRandom,
) {
    for record in records {
        let Some(id) = item_id_for_name(&record.kind_name) else {
            continue;
        };
        let Some(local) = record.index.checked_sub(index_base) else {
            continue;
        };
        if local < slots.len() {
            slots[local] = Some(record_slot(id, record, rng));
        }
    }
}

/// `Item.IsAir` (`Item.cs:385-388`): `type <= 0 || stack <= 0`, read at a
/// vanilla inventory index. The C# reads the whole 59-slot array
/// (`Player.cs:498`), so the port's split arrays answer by index: the
/// `inv::INV_SLOTS` carry slots then `mouse_item` for index 58 (A05 c0242);
/// an out-of-range index counts as air.
fn is_air_at(
    index: usize,
    inventory: &[ItemSlot; crate::item::INV],
    equip: &inv::EquipSlots,
    mouse_item: &ItemSlot,
) -> bool {
    let slot = match index {
        i if i < crate::item::INV => inventory.get(i).copied(),
        i if i < crate::item::INV + inv::COINS => {
            equip.coins.get(i - crate::item::INV).copied()
        }
        i if i < inv::INV_SLOTS => {
            equip.ammo.get(i - crate::item::INV - inv::COINS).copied()
        }
        i if i == inv::INV_SLOTS => Some(*mouse_item),
        _ => None,
    };
    slot.is_none_or(|s| s.kind == 0 || s.count == 0)
}

/// `ScenarioTestLoadout.Apply(Player)` (`:88-106`) over the port's state:
/// the clock (single-player arm — `Main.netMode != 1`), the life/mana
/// stats, the selection request, then the four item groups, the minion
/// kill + respawn and the buffs. `inventory`/`equip` are the App's arrays
/// (the player's own `Player.inventory` in the C#); `world` carries the
/// clock. `cursor_world` is the screen-centre world point
/// (`MinionRespawner.RestoreMinionsFor` parks the mouse at
/// `screenWidth/2, screenHeight/2`, `MinionRespawner.cs:36-39` — the App
/// passes its camera, which IS that point); `rng` feeds the staff arms'
/// kind picks (the use path's `UpdatePlayers` stream convention).
#[allow(clippy::too_many_arguments)]
pub fn apply(
    loadout: &ScenarioTestLoadout,
    player: &mut Player,
    inventory: &mut [ItemSlot; crate::item::INV],
    equip: &mut inv::EquipSlots,
    world: &mut tr_core::World,
    projectiles: &mut crate::projectile::ProjectilePool,
    my_player: u8,
    selection: &mut crate::hotbar::SelectionState,
    selected: usize,
    is_client: bool,
    cursor_world: glam::Vec2,
    rng: &mut tr_core::UnifiedRandom,
) -> bool {
    // Compatibility wrapper for callers that do not thread `Main.mouseItem`
    // yet: index-58 records land in a scratch mirror instead of `equip.trash`
    // (A05 c0242). Callers holding the cursor slot (the App's `mouse_item`)
    // should call [`apply_with_mouse`] so inventory[58] updates persist.
    let mut mouse_item = ItemSlot { kind: 0, name: "", count: 0, prefix: 0 };
    apply_with_mouse(
        loadout,
        player,
        inventory,
        equip,
        &mut mouse_item,
        world,
        projectiles,
        my_player,
        selection,
        selected,
        is_client,
        cursor_world,
        rng,
    )
}

/// [`apply`] with `Main.mouseItem` (`Player.inventory[58]`, `Player.cs:5125/
/// 5140`) threaded: index-58 records and the `SelectedItem == 58` air check
/// read/write `mouse_item`, never `equip.trash` (`Player.trashItem`,
/// `Player.cs:1480`; A05 c0242).
#[allow(clippy::too_many_arguments)]
pub fn apply_with_mouse(
    loadout: &ScenarioTestLoadout,
    player: &mut Player,
    inventory: &mut [ItemSlot; crate::item::INV],
    equip: &mut inv::EquipSlots,
    mouse_item: &mut ItemSlot,
    world: &mut tr_core::World,
    projectiles: &mut crate::projectile::ProjectilePool,
    my_player: u8,
    selection: &mut crate::hotbar::SelectionState,
    selected: usize,
    is_client: bool,
    cursor_world: glam::Vec2,
    rng: &mut tr_core::UnifiedRandom,
) -> bool {
    // `:90-94`: the clock writes only off-client.
    if !is_client {
        world.day_time = loadout.day_time;
        world.time = loadout.time_of_day as f64;
    }
    // `:101-104`: the C# writes `statLife`/`statLifeMax`/`statMana`/
    // `statManaMax` — the PERMANENT caps only. The port's `life_max_base`
    // and `max_hp` both mirror `statLifeMax`; `stat_life_max2` (the effective
    // `statLifeMax2`) and `mana_max` (the effective `statManaMax2`) are NOT
    // written: they keep their equipment/buff-adjusted values until the next
    // `ResetEffects` rebases them (`Player.cs:18489-18490`; `player.rs`).
    player.hp = loadout.life;
    player.life_max_base = loadout.life_max;
    player.max_hp = loadout.life_max;
    player.mana = loadout.mana;
    player.mana_max_base = loadout.mana_max;
    // `selectedItemState.Select(SelectedItem)` (`:99`): `SelectedItem` is a
    // C# `int`; a negative item has no air gate (`item >= 10` false), is
    // stored raw in `buffered` (so `HasBufferedChange` stays false) and
    // resets the afk counters (`Player.cs:470-502`; `A01-0039`).
    let item = loadout.selected_item;
    let air = item >= 0 && is_air_at(item as usize, inventory, equip, mouse_item);
    // `:506` — the answer is the `Menu_Tick` cue (`SoundEngine.PlaySound(12)`).
    // Returned to the caller (`App::apply_loadout`), which owns the audio handle.
    let plays_cue = selection.select(selected, item, air);
    // `:515-516` — an air slot at 10+ returns at `:498` before the reset;
    // anything else zeroes both counters (`hotbar::select` leaves the resets
    // to its caller).
    if item < 10 || !air {
        player.afk_counter = 0;
        player.afk_counter_for_kiting = 0;
    }
    // `:100-101`: both lists write the whole 59-slot `player.inventory`
    // (grid + coins + ammo + `mouseItem`[58]), then the armor/equip arrays
    // (`:102-103`).
    apply_inventory_records(&loadout.items_inventory, inventory, equip, mouse_item, rng);
    apply_inventory_records(&loadout.items_ammo, inventory, equip, mouse_item, rng);
    apply_items(&mut equip.armor, &loadout.items_armor, 0, rng);
    apply_items(&mut equip.misc_equips, &loadout.items_equipment, 0, rng);
    // `Apply(player, Minions)` (`:124-137`): every owned minion dies, then
    // `MinionRespawner.Replace` + `RestoreMinionsFor` respawns the recorded
    // ones from the matching inventory items.
    for i in 0..projectiles.slots().len() {
        let p = &projectiles.slots()[i];
        if p.active && p.owner == my_player && p.minion_slots > 0 {
            projectiles.kill(i);
        }
    }
    respawn_minions(
        &loadout.minions,
        player,
        inventory,
        world,
        projectiles,
        my_player,
        cursor_world,
        rng,
    );
    // `Apply(player, Buffs)` (`:155-162`): direct slot writes, no AddBuff.
    // `deserialize` already rejected unknown names / out-of-range indices
    // (the C# `:165` throw); the guards stay for hand-built records.
    for record in &loadout.buffs {
        if let Some(id) = buff_id_for_name(&record.kind_name) {
            if record.index < player.buffs.buff_type.len() {
                player.buffs.buff_type[record.index] = id;
                player.buffs.buff_time[record.index] = record.time;
            }
        }
    }
    plays_cue
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn respawn_minions(
    records: &[MinionRecord],
    player: &mut Player,
    inventory: &[ItemSlot; crate::item::INV],
    world: &tr_core::World,
    projectiles: &mut crate::projectile::ProjectilePool,
    my_player: u8,
    cursor_world: glam::Vec2,
    rng: &mut tr_core::UnifiedRandom,
) {
    for record in records {
        try_respawn(
            record,
            player,
            inventory,
            world,
            projectiles,
            my_player,
            cursor_world,
            rng,
        );
    }
}

/// `MinionSpawnFromInventoryItem.TryRespawn` (`MinionSpawnFromInventoryItem.
/// cs:30-47`): the FIRST inventory 0..49 slot whose type AND prefix match
/// (`FindMatchingItem` `:49-61`, `ItemMatches` `:21-28`); no match returns
/// silently. A matching item with `buffType > 0` grants `AddBuff(buffType,
/// buffTime == 0 ? 3600 : buffTime)` (`:37-45`), then `SilentlyShootItem`
/// (`Player.cs:47051-47054` — `ItemCheck_Shoot(whoAmI, item, 0,
/// withAudioVisualFeedback: false)`). The port routes the shot through
/// [`silently_shoot_summon`]; the rest of `ItemCheck_Shoot`'s per-item tail
/// stays on the use path (a loadout's `Minions` records are
/// `TrackMinionSpawnFromItemUse` spawns — summon staffs only).
#[allow(clippy::too_many_arguments)]
fn try_respawn(
    record: &MinionRecord,
    player: &mut Player,
    inventory: &[ItemSlot; crate::item::INV],
    world: &tr_core::World,
    projectiles: &mut crate::projectile::ProjectilePool,
    my_player: u8,
    cursor_world: glam::Vec2,
    rng: &mut tr_core::UnifiedRandom,
) {
    // `FindMatchingItem` (`:49-61`): inventory[0..50], type + prefix.
    let Some(item) = inventory[..50]
        .iter()
        .find(|s| {
            i32::from(s.kind) == record.item_type && i32::from(s.prefix) == record.item_prefix
        })
        .copied()
    else {
        return;
    };
    let Some(def) = crate::registry::item(item.kind) else {
        return;
    };
    // `:37-45`: the buff grant — `num = item.buffTime; if (num == 0) num =
    // 3600; player.AddBuff(item.buffType, num)`.
    if def.buff_type > 0 {
        let time = if def.buff_time == 0 { 3600 } else { def.buff_time };
        player.buffs.add_buff(def.buff_type, time);
    }
    silently_shoot_summon(
        &item,
        def,
        player,
        world,
        projectiles,
        my_player,
        cursor_world,
        rng,
    );
}

/// `Player.SilentlyShootItem`'s summon-staff half — `ItemCheck_Shoot(i,
/// sItem, 0, withAudioVisualFeedback: false)` (`Player.cs:47051-47054`)
/// over the `SpawnMinionOnCursor` arms (`:48436-48559`, the i25 use-path
/// census): weaponDamage 0 (`Damage` stays 0 through the arms — the
/// minion's own damage is the UNSCALED prefixed `sItem.damage`, the C#
/// local `damage` `:47060`), `GetWeaponKnockback`'s minionKB fold
/// (`:47151`), no `ApplyItemTime` (the false flag, `:47185`), the cursor
/// point + reach clamp (`SpawnMinionOnCursor` `:49575-49577`) and the
/// per-staff ai seeds (`:49582-49598`). The `Main.rand` kind picks draw
/// from the caller's stream (the use path's `UpdatePlayers` convention).
/// The Clay Pot (6161) has no `SpawnMinionOnCursor` arm, so it reaches
/// `ItemCheck_Shoot`'s generic tail instead (`:49437,49442-49445`) — the
/// last arm below ports that shape.
/// NO minion-slot-cap check runs here — `SpawnMinionOnCursor` has none,
/// and `FreeUpPetsAndMinions` rides the USE START (`Player.cs:42780`),
/// which `SilentlyShootItem` bypasses; an over-cap respawn dies on the
/// first pool tick (`Projectile.cs:16712`, the port's
/// `summon_tick_block`), exactly as the C#.
/// The Stardust Dragon chain (`Player.cs:49079-49138`): the Apply kill sweep
/// only kills `minionSlots > 0` (`ScenarioTestLoadout.cs:129`) and the dragon
/// HEAD (625) / TAIL (628) carry ZERO slots (`Projectile.cs:6731-6738`),
/// so a live head+tail SURVIVES the apply — the grow-existing-chain arm
/// (`:49119-49136`) is reachable and ported below; the fresh-chain arm
/// (`:49101-49118`) runs only when neither lives, and a half-chain
/// (head xor tail) spawns NOTHING (the C# has no third arm).
#[allow(clippy::too_many_arguments)]
fn silently_shoot_summon(
    item: &ItemSlot,
    def: &'static crate::registry::ItemDef,
    player: &mut Player,
    world: &tr_core::World,
    projectiles: &mut crate::projectile::ProjectilePool,
    my_player: u8,
    cursor_world: glam::Vec2,
    rng: &mut tr_core::UnifiedRandom,
) {
    let Some(proj) = def.projectile else {
        return; // `canShoot` false arm (`:47147`) — nothing to shoot
    };
    let Some(row) = crate::projectile::proj_data(proj) else {
        return;
    };
    let fx = crate::prefix::prefixed_stats(item.kind, item.prefix);
    let unscaled = fx.map_or(def.damage, |s| s.damage); // `damage` (`:47060`)
    let kb = fx.map_or(def.knock_back, |s| s.knock_back);
    let fx_kb = player.weapon_knockback(def, kb); // `:47151`
    // `:47692-47693` — `pointPosition = RotatedRelativePoint(MountedCenter)`.
    let point = {
        let (mcx, mcy) = player.mounted_center();
        player.rotated_relative_point(glam::Vec2::new(mcx, mcy), 0)
    };
    // `:47694-47722` — the shared aim-facing `ChangeDir` prologue (`flag`
    // false only for the Wire Kite 3611): `value = UnitX.RotatedBy(
    // fullRotation)`, `vector = MouseWorld - pointPosition` normalized
    // (zero stays zero), `Dot(value, vector) > 0` -> ChangeDir(1) else -1.
    if item.kind != 3611 {
        let unit_x = glam::Vec2::new(player.full_rotation.cos(), player.full_rotation.sin());
        let aim_vec = cursor_world - point;
        let aim_unit = if aim_vec != glam::Vec2::ZERO {
            aim_vec.normalize()
        } else {
            aim_vec
        };
        let dir_sign = if unit_x.dot(aim_unit) > 0.0 { 1 } else { -1 };
        player.change_dir(world, dir_sign);
    }
    let (pcx, pcy) = player.center();
    let cursor = crate::world_sim::editing::limit_point_to_player_reachable_area(
        glam::Vec2::new(pcx, pcy),
        cursor_world,
        world,
    );
    // `NewProjectile` centres the box; the port's seam takes the top-left.
    let spawn_minion = |projectiles: &mut crate::projectile::ProjectilePool,
                        kind: u16,
                        ai0: f32,
                        ai1: f32|
     -> Option<usize> {
        let row = crate::projectile::proj_data(kind)?;
        let slot = projectiles.spawn_with_data_ai_owned(
            kind,
            my_player,
            cursor.x - row.w * 0.5,
            cursor.y - row.h * 0.5,
            0.0,
            0.0,
            unscaled,
            fx_kb,
            ai0,
            ai1,
        )?;
        // `NewProjectile`'s `TrackMinionSpawnSource` (`Projectile.cs:10961`,
        // `:11077-11083`): the silent shot's `EntitySource_ItemUse` latches
        // the respawned minion's source item type + prefix.
        projectiles.track_minion_spawn_source(slot, item.kind, item.prefix);
        Some(slot)
    };
    if item.kind == 3531 {
        // The chain scan (`Player.cs:49081-49100`): the FIRST owned 625 head and the
        // FIRST owned 628 tail in pool order. The Apply kill sweep only
        // kills `minionSlots > 0` (`ScenarioTestLoadout.cs:129`); the head
        // and tail carry ZERO slots (`Projectile.cs:6731-6738` — only the
        // 626/627 bodies get 0.5), so a live chain's head+tail SURVIVE the
        // apply and the grow arm below is the reachable one.
        let mut head = None;
        let mut tail = None;
        for (i, s) in projectiles.slots().iter().enumerate() {
            if s.active && s.owner == my_player {
                if head.is_none() && s.kind == 625 {
                    head = Some(i);
                }
                if tail.is_none() && s.kind == 628 {
                    tail = Some(i);
                }
            }
        }
        if let (Some(_), Some(tail_slot)) = (head, tail) {
            // The grow-existing-chain arm (`Player.cs:49119-49136`): TWO new
            // bodies (626 + 627) at `pointPosition`
            // (`RotatedRelativePoint(MountedCenter)`, `:47196`; `gravDir` stays
            // 1 in the SP port) with the AIM
            // velocity (`num4/num5` — the aim normalized to `shootSpeed`,
            // `:47277-47307`; the zero aim falls back to the facing), NOT
            // the cursor/zero of the fresh arm. The first body's ai0 is the
            // TAIL's current ai0 (its previous link's key), the second's is
            // the first's key; `localAI[1]` links body1→body2→tail; the
            // tail's ai0 re-keys to body2; the TAIL's `netUpdate2 = true`
            // (`:49132`, folded onto the pool's `net_update`) and
            // `originalDamage` on all three (`:49133-49135`). No `ai[1]`
            // write: `NewProjectile` passes only the ai0 key (`:49126-49127`).
            // Spawn damage is `Damage` = 0 (the silent shot's weaponDamage).
            let aim = cursor_world - point;
            let speed = fx.map_or(def.shoot_speed, |s| s.shoot_speed);
            // The aim-dot `ChangeDir` prologue above already flipped the
            // facing; the zero-aim fallback below reads it.
            let (vx, vy) = if aim == glam::Vec2::ZERO {
                // `:47291-47296` — num4 = direction, num5 = 0, then ×speed.
                (player.facing as f32 * speed, 0.0)
            } else {
                let n = aim.normalize_or_zero() * speed;
                (n.x, n.y)
            };
            let tail_ai0 = projectiles.slots()[tail_slot].ai[0];
            // `Player.cs:49121-49125` — resolve `proj` (the chain's current
            // last segment) from the tail's `ai[0]` key through
            // `((ProjectileKey)tail.ai[0]).TryGetActive(ProjectileID.Sets.
            // StardustDragon)`: the key's active + owner + generation check
            // gated to the 625-628 set. A dead reference aborts the grow arm
            // BEFORE any spawn (`Invariant.Assert(false); return;`).
            let (key_owner, key_slot, key_gen) =
                crate::net::projectile_key_parts(tail_ai0.to_bits() as i32);
            let prev_seg = projectiles
                .slots()
                .get(key_slot)
                .filter(|p| {
                    p.active
                        && p.owner == key_owner
                        && p.generation == key_gen
                        && matches!(
                            p.kind,
                            crate::projectile::STARDUST_DRAGON_HEAD
                                | crate::projectile::STARDUST_DRAGON_BODY_1
                                | crate::projectile::STARDUST_DRAGON_BODY_2
                                | crate::projectile::STARDUST_DRAGON_TAIL
                        )
                        && crate::net::projectile_key(p.owner, key_slot, p.generation)
                            == tail_ai0.to_bits() as i32
                })
                .map(|_| key_slot);
            let Some(prev_seg) = prev_seg else {
                return;
            };
            let body_row = crate::projectile::proj_data(proj + 1);
            let Some(body_row) = body_row else {
                return;
            };
            let Some(body1) = projectiles.spawn_with_data_ai_owned(
                proj + 1,
                my_player,
                point.x - body_row.w * 0.5,
                point.y - body_row.h * 0.5,
                vx,
                vy,
                0,
                fx_kb,
                tail_ai0,
                0.0,
            ) else {
                return;
            };
            let body2_row = crate::projectile::proj_data(proj + 2);
            let Some(body2_row) = body2_row else {
                return;
            };
            let Some(body2) = projectiles.spawn_with_data_ai_owned(
                proj + 2,
                my_player,
                point.x - body2_row.w * 0.5,
                point.y - body2_row.h * 0.5,
                vx,
                vy,
                0,
                fx_kb,
                f32::from_bits(projectiles.key_of(body1) as u32),
                0.0,
            ) else {
                return;
            };
            projectiles.track_minion_spawn_source(body1, item.kind, item.prefix);
            projectiles.track_minion_spawn_source(body2, item.kind, item.prefix);
            // `Player.cs:49128-49131` — the `localAI[1]` relinks: the surviving
            // parent `proj` (resolved from the tail's `ai[0]` key) → new body1,
            // body1 → new body2, body2 → tail; the tail's `ai[0]` re-keys to
            // body2. No `ai[1]` write: the C# grow arm passes only the ai0 key
            // (`:49126-49127`) and touches no `ai[1]` on the three slots.
            projectiles.set_local_ai1(prev_seg, body1 as f32);
            projectiles.set_local_ai1(body1, body2 as f32);
            projectiles.set_local_ai1(body2, tail_slot as f32);
            projectiles.set_ai0(tail_slot, f32::from_bits(projectiles.key_of(body2) as u32));
            // `:49132` — `netUpdate2 = true` on the TAIL only (no port field;
            // the pool's `net_update` is the mirror, and `Projectile.cs:17225-
            // 17228` promotes `netUpdate2` to `netUpdate`).
            projectiles.slots_mut()[tail_slot].net_update = true;
            // `:49133-49135` — `originalDamage = damage` (UNSCALED) on all three.
            for slot in [body1, body2, tail_slot] {
                projectiles.set_original_damage(slot, unscaled);
            }
            return;
        }
        if head.is_some() || tail.is_some() {
            // A HALF chain (head xor tail): the C# has no third arm —
            // neither `:49101` nor `:49119` matches, nothing spawns.
            return;
        }
        // The Stardust Dragon's fresh-chain arm (`:49101-49118`): head
        // 625 + bodies 626/627 + tail 628 at the RAW cursor point (no reach
        // clamp — `:49105-49106` reads `Main.MouseWorld` directly), zero
        // velocity, the key chain through `localAI[1]`, `originalDamage`
        // on all four. The spawn damage is `Damage` — the weaponDamage
        // parameter, 0 for the silent shot (`:47053`); only
        // `originalDamage` carries the item damage.
        let mut slots = [usize::MAX; 4];
        for (k, kind) in [proj, proj + 1, proj + 2, proj + 3].iter().enumerate() {
            let Some(row) = crate::projectile::proj_data(*kind) else {
                return;
            };
            let Some(slot) = projectiles.spawn_with_data_ai_owned(
                *kind,
                my_player,
                cursor_world.x - row.w * 0.5,
                cursor_world.y - row.h * 0.5,
                0.0,
                0.0,
                0,
                fx_kb,
                0.0,
                0.0,
            ) else {
                return;
            };
            slots[k] = slot;
            projectiles.track_minion_spawn_source(slot, item.kind, item.prefix);
            // `ai0` carries the PARENT's key (`:49107-49110` — the head's
            // ai0 stays 0).
            if k > 0 {
                let key = projectiles.key_of(slots[k - 1]);
                projectiles.set_ai0(slot, f32::from_bits(key as u32));
            }
        }
        // `Player.cs:49111-49113` — the backlinks: head → body1 → body2 →
        // tail as raw SLOT INDICES (`localAI[1]` is read as `(int)` by
        // `TryGetNextStardustDragonSegment`, `Projectile.cs:43854`).
        projectiles.set_local_ai1(slots[0], slots[1] as f32);
        projectiles.set_local_ai1(slots[1], slots[2] as f32);
        projectiles.set_local_ai1(slots[2], slots[3] as f32);
        for slot in slots {
            projectiles.set_original_damage(slot, unscaled);
        }
    } else if item.kind == 1157 {
        // `:48436-48440` — the Pygmy Staff: one `Main.rand.Next(191, 195)`
        // kind pick, ai1 = 60 (`:49584-49585`), then `localAI[0] = 30`.
        let kind = rng.next_range(191, 195) as u16;
        if let Some(slot) = spawn_minion(projectiles, kind, 0.0, 60.0) {
            projectiles.set_local_ai0(slot, 30.0);
        }
    } else if item.kind == 2535 {
        // `Player.cs:49045-49055` — the Optic Staff spawns BOTH twins (387 +
        // 388), zero velocity (the `RotatedBy` of a zero vector), ai1 = 1,
        // then links the second twin's `localAI[1]` to the FIRST twin's
        // `ProjectileKey` (`Main.projectile[num146].localAI[1] =
        // Main.projectile[num145].key`; the 388 arm's `TryGetActive(387)`
        // reads it back at `Projectile.cs:30022`).
        let first = spawn_minion(projectiles, proj, 0.0, 1.0);
        let second = spawn_minion(projectiles, proj + 1, 0.0, 1.0);
        if let (Some(first), Some(second)) = (first, second) {
            let key = projectiles.key_of(first);
            projectiles.set_local_ai1(second, f32::from_bits(key as u32));
        }
    } else if item.kind == 2551 {
        // `:48476-48481` — the Spider Staff cycles 390/391/392 via
        // `nextCycledSpiderMinionType` (never reset), then increments mod 3.
        let kind = (proj as i32 + player.next_cycled_spider_minion_type) as u16;
        let _ = spawn_minion(projectiles, kind, 0.0, 0.0);
        player.next_cycled_spider_minion_type += 1;
        player.next_cycled_spider_minion_type %= 3;
    } else if item.kind == 2584 {
        // `:48483-48486` — the Pirate Staff: `Main.rand.Next(3)` onto
        // 393/394/395.
        let kind = proj + rng.next_range(0, 3) as u16;
        let _ = spawn_minion(projectiles, kind, 0.0, 0.0);
    } else if item.kind == 5664 || item.kind == 6149 {
        // `:48452-48456` — the Foxsparks staves: spawn, `localAI[0] = 30`.
        if let Some(slot) = spawn_minion(projectiles, proj, 0.0, 0.0) {
            projectiles.set_local_ai0(slot, 30.0);
        }
    } else if item.kind == 6161 {
        // No `SpawnMinionOnCursor` arm covers the Clay Pot, so
        // `ItemCheck_Shoot`'s generic tail runs (`:49437`): the projectile
        // spawns at `RotatedRelativePoint(MountedCenter)` (`pointPosition`,
        // `:47196`) with the AIM velocity (`num4/num5`,
        // `:47277-47307`: normalized to shootSpeed, a zero aim falling back
        // to the facing after the ChangeDir prologue), `Damage` = the silent
        // shot's weaponDamage 0 and `originalDamage` = the item damage
        // (`:49442-49445`).
        let aim = cursor_world - point;
        let speed = fx.map_or(def.shoot_speed, |s| s.shoot_speed);
        let (vx, vy) = if aim == glam::Vec2::ZERO {
            (player.facing as f32 * speed, 0.0)
        } else {
            let n = aim.normalize_or_zero() * speed;
            (n.x, n.y)
        };
        if let Some(slot) = projectiles.spawn_with_data_ai_owned(
            proj,
            my_player,
            point.x - row.w * 0.5,
            point.y - row.h * 0.5,
            vx,
            vy,
            0,
            fx_kb,
            0.0,
            0.0,
        ) {
            projectiles.set_original_damage(slot, unscaled);
            projectiles.track_minion_spawn_source(slot, item.kind, item.prefix);
        }
    } else if def.summon && row.minion {
        // The plain `SpawnMinionOnCursor` staves (`:49587-49596`): ai1 = 1
        // for 2364/2365/2535/2621/2749/3474, ai0 = 45 for 6164.
        let (ai0, ai1) = match item.kind {
            2364 | 2365 | 2535 | 2621 | 2749 | 3474 => (0.0, 1.0),
            6164 => (45.0, 0.0),
            _ => (0.0, 0.0),
        };
        let _ = spawn_minion(projectiles, proj, ai0, ai1);
    } else {
        // c6198 — `MinionSpawnFromInventoryItem.TryRespawn` fires
        // `SilentlyShootItem` for ANY matching inventory item (no
        // summon/minion gate); a non-summon / non-minion item reaches
        // `ItemCheck_Shoot`'s generic tail (`:50047`): spawn at
        // `pointPosition` with the aim velocity, `Damage` = 0 and
        // `originalDamage` = the item damage (`:50052-50055`) — the Clay
        // Pot shape above. (`Projectile.cs:49144-49166`'s pet-kill branch
        // is not ported.)
        let aim = cursor_world - point;
        let speed = fx.map_or(def.shoot_speed, |s| s.shoot_speed);
        let (vx, vy) = if aim == glam::Vec2::ZERO {
            (player.facing as f32 * speed, 0.0)
        } else {
            let n = aim.normalize_or_zero() * speed;
            (n.x, n.y)
        };
        if let Some(slot) = projectiles.spawn_with_data_ai_owned(
            proj,
            my_player,
            point.x - row.w * 0.5,
            point.y - row.h * 0.5,
            vx,
            vy,
            0,
            fx_kb,
            0.0,
            0.0,
        ) {
            projectiles.set_original_damage(slot, unscaled);
            projectiles.track_minion_spawn_source(slot, item.kind, item.prefix);
        }
    }
}

// --- W4-g55: the EquipmentLoadout model (the three swappable armor/dye sets) ---

/// `EquipmentLoadout.Hide` (`EquipmentLoadout.cs:12`, `new bool[10]` `:18`):
/// the per-accessory visual-hide flags stored with the set.
pub const HIDE: usize = 10;

/// One stored equipment set — `EquipmentLoadout`'s three arrays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EquipmentLoadout {
    /// `EquipmentLoadout.Armor` — `CreateItemArray(20)` (`:16`).
    pub armor: [ItemSlot; ARMOR],
    /// `EquipmentLoadout.Dye` — `CreateItemArray(10)` (`:17`).
    pub dye: [ItemSlot; DYE],
    /// `EquipmentLoadout.Hide` — `new bool[10]` (`:18`).
    pub hide: [bool; HIDE],
    /// The per-slot `Item.favorited` bits over `armor[0..20]` then
    /// `dye[0..10]` (bit `i` = armor slot `i`, bit `20 + j` = dye slot `j`).
    /// In the equip contexts the flag is the loadout-share toggle
    /// (`ItemSlot.ToggleLoadoutShare`, `ItemSlot.cs:851-861`), read by
    /// `GetEffectiveArmor`/`GetEffectiveDye` (`Player.cs:5690-5764`).
    pub favorited: u32,
}

impl Default for EquipmentLoadout {
    /// The ctor (`EquipmentLoadout.cs:14-19`): 20 + 10 fresh `Item()`s (all
    /// air, `favorited` false) and `Hide[10]` false.
    fn default() -> Self {
        Self {
            armor: [EMPTY_SLOT; ARMOR],
            dye: [EMPTY_SLOT; DYE],
            hide: [false; HIDE],
            favorited: 0,
        }
    }
}

impl EquipmentLoadout {
    /// The share flag of one stored slot: `slot < 20` indexes `Armor`, else
    /// `Dye[slot - 20]` (the `PlayerItemSlotID.Loadout*_Armor_0/Dye_0` split).
    pub fn is_shared(&self, slot: usize) -> bool {
        slot < 30 && self.favorited & (1 << slot) != 0
    }

    /// `Item.favorited = value` on one stored slot (the toggle's write half).
    pub fn set_shared(&mut self, slot: usize, value: bool) {
        if slot >= 30 {
            return;
        }
        if value {
            self.favorited |= 1 << slot;
        } else {
            self.favorited &= !(1 << slot);
        }
    }

    /// The stored item at `slot` (`< 20` armor, else dye) — the
    /// `GetEffectiveArmor`/`GetEffectiveDye` scan reads this.
    pub fn item_at(&self, slot: usize) -> ItemSlot {
        if slot < ARMOR {
            self.armor[slot]
        } else if slot < ARMOR + DYE {
            self.dye[slot - ARMOR]
        } else {
            EMPTY_SLOT
        }
    }

    /// `EquipmentLoadout.Swap` (`EquipmentLoadout.cs:63-80`): `Utils.Swap`
    /// every armor slot, every dye slot and every `hideVisibleAccessory` flag
    /// with the player's live arrays. The share flags swap with their items
    /// (the C# `favorited` rides the `Item` instance through the swap).
    pub fn swap(
        &mut self,
        armor: &mut [ItemSlot; ARMOR],
        dye: &mut [ItemSlot; DYE],
        hide: &mut [bool; HIDE],
        live_favorited: &mut u32,
    ) {
        for i in 0..ARMOR {
            std::mem::swap(&mut armor[i], &mut self.armor[i]);
        }
        for j in 0..DYE {
            std::mem::swap(&mut dye[j], &mut self.dye[j]);
        }
        for k in 0..HIDE {
            std::mem::swap(&mut hide[k], &mut self.hide[k]);
        }
        std::mem::swap(live_favorited, &mut self.favorited);
    }
}

/// One item's net-state snapshot — `Player.clientCloneItem`
/// (`Player.cs:55237-55243`): `type`, `stack`, `prefix`, `favorited` (the four
/// fields `Item.IsNetStateDifferent` compares). The port's `ItemSlot` carries
/// kind/count/prefix; the share flag rides the loadout's 30-bit word, so the
/// clone takes it as a parameter (the c28 `item_net_state` convention).
pub type ClonedItem = (u16, u32, u16, bool);

/// `Player.clientCloneItemArray` (`Player.cs:55229-55235`): clone every slot's
/// net state, reading the per-slot `favorited` bit out of `share_word`.
fn clone_item_array(items: &[ItemSlot], share_word: u32, bit_base: usize) -> Vec<ClonedItem> {
    items
        .iter()
        .enumerate()
        .map(|(i, s)| {
            (
                s.kind,
                s.count,
                s.prefix,
                share_word & (1 << (bit_base + i)) != 0,
            )
        })
        .collect()
}

/// The `clientCloneLoadouts` snapshot (`Player.cs:55245-55254`) — the item-array
/// half of `Player.clientClone` (`:55184-55227`, the c28 `ClientClone` carries
/// the scalar half). It clones the LIVE armor + dye arrays and each of the
/// three stored loadouts' Armor + Dye (`clientCloneItemArray`, `:55247-55253`).
/// `Hide`/`CurrentLoadoutIndex` are NOT cloned by the C# (the stored sets'
/// `favorited` rides each item). The `TrySwitchingLoadout` tail calls it on
/// `Main.clientPlayer` (`:5667`) so the next `TrySyncingMyPlayer` array diff
/// (`Main.cs:17557-17575`) sees the swapped sets as already-synced.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LoadoutClone {
    /// `clientCloneItemArray(this.armor, clonePlayer.armor)` (`:55247`).
    pub armor: Vec<ClonedItem>,
    /// `clientCloneItemArray(this.dye, clonePlayer.dye)` (`:55248`).
    pub dye: Vec<ClonedItem>,
    /// `Loadouts[i].Armor` then `Loadouts[i].Dye` per set (`:55249-55253`),
    /// indexed `[loadout]` -> `(armor, dye)`.
    pub loadouts: [(Vec<ClonedItem>, Vec<ClonedItem>); 3],
}

impl LoadoutClone {
    /// `Player.clientCloneLoadouts` (`Player.cs:55245-55254`): clone the live
    /// armor/dye (the live share word supplies their `favorited` bits) and the
    /// three stored sets (each set's own share word). `live_favorited` is
    /// `App.equip_share_flags`; bit `i` = armor[i], bit `20 + j` = dye[j].
    pub fn clone_from(
        armor: &[ItemSlot; ARMOR],
        dye: &[ItemSlot; DYE],
        live_favorited: u32,
        loadouts: &[EquipmentLoadout; 3],
    ) -> Self {
        Self {
            armor: clone_item_array(armor, live_favorited, 0),
            dye: clone_item_array(dye, live_favorited, ARMOR),
            loadouts: std::array::from_fn(|i| {
                (
                    clone_item_array(&loadouts[i].armor, loadouts[i].favorited, 0),
                    clone_item_array(&loadouts[i].dye, loadouts[i].favorited, ARMOR),
                )
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot(kind: u16) -> ItemSlot {
        ItemSlot {
            kind,
            name: crate::registry::name(kind),
            count: 1,
            prefix: 0,
        }
    }

    /// W4-g55 — the ctor is 20 + 10 air items, `Hide[10]` false, no shares
    /// (`EquipmentLoadout.cs:14-19`; the `.plr` fresh-default block is 310
    /// zero bytes per loadout, `player_file.rs`'s golden layout).
    #[test]
    fn w4_g55_the_fresh_loadout_is_all_air() {
        let l = EquipmentLoadout::default();
        assert!(l.armor.iter().all(|s| s.count == 0));
        assert!(l.dye.iter().all(|s| s.count == 0));
        assert_eq!(l.hide, [false; HIDE]);
        assert_eq!(l.favorited, 0);
    }

    /// W4-g55 — `Swap` exchanges all three arrays plus the share word, and a
    /// second swap restores the original state (`Utils.Swap` is symmetric).
    #[test]
    fn w4_g55_swap_exchanges_every_array_and_is_symmetric() {
        let mut live_armor = [EMPTY_SLOT; ARMOR];
        let mut live_dye = [EMPTY_SLOT; DYE];
        let mut live_hide = [false; HIDE];
        let mut live_fav = 0u32;
        live_armor[0] = slot(90); // Iron Helmet (`ItemID.cs:1863`)
        live_dye[0] = slot(1007); // Red Dye (`ItemID.cs:3697`)
        live_hide[3] = true;
        live_fav |= 1 << 0;

        let mut stored = EquipmentLoadout::default();
        stored.armor[1] = slot(954); // Ancient Iron Helmet (`ItemID.cs:3591`)
        stored.set_shared(21, true); // dye slot 1 shared

        let before = (live_armor, live_dye, live_hide, live_fav);
        stored.swap(&mut live_armor, &mut live_dye, &mut live_hide, &mut live_fav);
        assert_eq!(live_armor[0], EMPTY_SLOT, "the live head moved into storage");
        assert_eq!(stored.armor[0].kind, 90);
        assert_eq!(live_armor[1].kind, 954, "the stored head came out");
        assert_eq!(live_dye[0], EMPTY_SLOT);
        assert_eq!(stored.dye[0].kind, 1007);
        assert!(!live_hide[3], "the hide flags swapped");
        assert!(stored.hide[3]);
        assert_eq!(live_fav, 1 << 21, "the share word swapped");
        assert_eq!(stored.favorited, 1 << 0);

        stored.swap(&mut live_armor, &mut live_dye, &mut live_hide, &mut live_fav);
        assert_eq!((live_armor, live_dye, live_hide, live_fav), before);
    }

    /// W4-g55 — `clientCloneLoadouts` (`Player.cs:55245-55254`) clones the
    /// live armor/dye + the three stored sets' Armor/Dye, per-item
    /// type/stack/prefix/favorited (`clientCloneItem`, `:55237-55243`). The
    /// live share word supplies the live arrays' favorited bits; each stored
    /// set's own word supplies its own.
    #[test]
    fn w4_g55_the_loadout_clone_snapshots_every_array() {
        let mut armor = [EMPTY_SLOT; ARMOR];
        let mut dye = [EMPTY_SLOT; DYE];
        armor[0] = slot(90); // Iron Helmet, live + shared
        dye[1] = slot(1007); // Red Dye, live + unshared
        let live_fav = 1u32 << 0; // armor[0] shared, dye[1] not

        let mut loadouts = [EquipmentLoadout::default(); 3];
        loadouts[1].armor[2] = slot(954); // Ancient Iron Helmet, stored
        loadouts[1].set_shared(2, true); // armor[2] shared
        loadouts[2].dye[0] = slot(1007); // stored dye, unshared

        let c = LoadoutClone::clone_from(&armor, &dye, live_fav, &loadouts);
        // The live armor[0]: (90, 1, 0, true).
        assert_eq!(c.armor[0], (90, 1, 0, true));
        assert_eq!(c.armor[1], (0, 0, 0, false), "an air slot clones air");
        // The live dye[1]: (1007, 1, 0, false) — bit 20+1 not set.
        assert_eq!(c.dye[1], (1007, 1, 0, false));
        // Loadout 1's armor[2]: (954, 1, 0, true).
        assert_eq!(c.loadouts[1].0[2], (954, 1, 0, true));
        // Loadout 2's dye[0]: (1007, 1, 0, false).
        assert_eq!(c.loadouts[2].1[0], (1007, 1, 0, false));
        // Loadout 0 is all air.
        assert!(c.loadouts[0].0.iter().all(|&(k, _, _, _)| k == 0));
        // The array lengths match the C# (20 armor + 10 dye per set).
        assert_eq!(c.armor.len(), ARMOR);
        assert_eq!(c.dye.len(), DYE);
        assert_eq!(c.loadouts[1].0.len(), ARMOR);
        assert_eq!(c.loadouts[1].1.len(), DYE);
    }

    // --- W4-d85: the ScenarioTestLoadout debug-list witnesses ---


    /// The JSON shape round-trips the record fields (`Deserialize`,
    /// `ScenarioTestLoadout.cs:193-196`).
    #[test]
    fn the_json_fields_deserialize() {
        let json = r#"{
            "DayTime": true, "TimeOfDay": 27000, "SelectedItem": 2,
            "Life": 300, "LifeMax": 400, "Mana": 100, "ManaMax": 200,
            "Items_Inventory": [ { "Index": 0, "Type": "CopperShortsword", "Prefix": 81, "Stack": 1 } ],
            "Items_Ammo": [ { "Index": 54, "Type": "WoodenArrow", "Stack": 250 } ],
            "Items_Armor": [ { "Index": 0, "Type": "CopperHelmet", "Stack": 1 } ],
            "Buffs": [ { "Index": 0, "Type": "WellFed", "Time": 3600 } ],
            "Minions": [ { "ItemType": 3611, "ItemPrefix": 0 } ]
        }"#;
        let l = deserialize(json).unwrap();
        assert!(l.day_time);
        assert_eq!(l.time_of_day, 27000);
        assert_eq!(l.selected_item, 2);
        assert_eq!((l.life, l.life_max, l.mana, l.mana_max), (300, 400, 100, 200));
        assert_eq!(l.items_inventory[0].kind_name, "CopperShortsword");
        assert_eq!(l.items_inventory[0].prefix, 81);
        assert_eq!(l.items_ammo[0].index, 54);
        assert_eq!(l.buffs[0].time, 3600);
        assert_eq!(l.minions[0].item_type, 3611);
        // Absent fields keep the defaults (`DefaultValueHandling.Ignore`).
        let bare = deserialize("{}").unwrap();
        assert_eq!(bare, ScenarioTestLoadout::default());
        assert!(deserialize("not json").is_none());
        assert!(deserialize("[1,2]").is_none());
    }

    /// c6168-c6178 — Newtonsoft binding: float/bool/string coercions, case-
    /// insensitive member names, Int32 range rejection, BOM + comment +
    /// trailing-comma leniency, and `File.ReadAllText` UTF-8/UTF-16 decoding.
    #[test]
    fn c6168_json_matches_newtonsoft_coercions_case_and_encoding() {
        // `Convert.ToInt32(double)`: banker's rounding on a float token.
        let l = deserialize(r#"{ "Life": 300.0, "LifeMax": 300.5, "Mana": 301.5 }"#).unwrap();
        assert_eq!((l.life, l.life_max, l.mana), (300, 300, 302));
        // Bool coercion: "true"/"false" strings and 0/1 numbers.
        assert!(deserialize(r#"{ "DayTime": "true" }"#).unwrap().day_time);
        assert!(deserialize(r#"{ "DayTime": 1 }"#).unwrap().day_time);
        assert!(!deserialize(r#"{ "DayTime": " False " }"#).unwrap().day_time);
        assert!(deserialize(r#"{ "DayTime": "maybe" }"#).is_none());
        assert!(deserialize(r#"{ "DayTime": null }"#).is_none());
        // Newtonsoft's member lookup ignores case; item records too.
        let l = deserialize(
            r#"{ "daytime": true, "life": 42,
                 "items_inventory": [ { "index": 0, "type": "CopperShortsword", "stack": 1 } ] }"#,
        )
        .unwrap();
        assert!(l.day_time);
        assert_eq!(l.life, 42);
        assert_eq!(l.items_inventory[0].kind_name, "CopperShortsword");
        // Int32 range: out-of-range / non-numeric / null reject the file
        // (Newtonsoft throws, `TryReadFromFilePath` catches).
        assert!(deserialize(r#"{ "Life": 2147483648 }"#).is_none());
        assert!(deserialize(r#"{ "Life": -2147483649 }"#).is_none());
        assert!(deserialize(r#"{ "Life": "x" }"#).is_none());
        assert!(deserialize(r#"{ "Life": null }"#).is_none());
        assert!(
            deserialize(r#"{ "Items_Inventory": [ { "Index": 0, "Type": "CopperShortsword", "Prefix": -1, "Stack": 1 } ] }"#)
                .unwrap()
                .items_inventory[0]
                .prefix
                == -1,
            "a negative Prefix sentinel is kept as an int"
        );
        // Minion int fields are C# ints: a non-u16 value never matches.
        let l = deserialize(r#"{ "Minions": [ { "ItemType": 65536, "ItemPrefix": -1 } ] }"#).unwrap();
        assert_eq!((l.minions[0].item_type, l.minions[0].item_prefix), (65536, -1));
        // UTF-8 BOM in the text, Json.NET comments, trailing commas.
        assert_eq!(deserialize("\u{feff}{ \"Life\": 12 }").unwrap().life, 12);
        let l = deserialize("{ /* c */ \"Life\": 13, // x\n \"LifeMax\": 14, }").unwrap();
        assert_eq!((l.life, l.life_max), (13, 14));
        // `File.ReadAllText` decoding: UTF-8 BOM and UTF-16 LE BOM files.
        let path = std::env::temp_dir().join(format!("tr_p01438_bom_{}.json", std::process::id()));
        let mut utf8 = vec![0xEF, 0xBB, 0xBF];
        utf8.extend_from_slice(br#"{ "Life": 21 }"#);
        std::fs::write(&path, &utf8).unwrap();
        assert_eq!(try_read_from_file_path(&path).unwrap().life, 21);
        let mut utf16 = vec![0xFF, 0xFE];
        for u in "{ \"Life\": 22 }".encode_utf16() {
            utf16.extend_from_slice(&u.to_le_bytes());
        }
        std::fs::write(&path, &utf16).unwrap();
        assert_eq!(try_read_from_file_path(&path).unwrap().life, 22);
        let _ = std::fs::remove_file(&path);
    }

    /// c6179-c6185 — `Item.Prefix(record.Prefix)` (`Item.cs:498-613`): the
    /// loadout applies the full roll loop on the caller's stream, keeps the
    /// `-3` no-op, rerolls a rejected/negative prefix, and stores `(byte)`.
    #[test]
    fn c6179_loadout_prefix_rerolls_like_item_prefix() {
        let kind = item_id_for_name("CopperShortsword").unwrap();
        let mut rng = tr_core::UnifiedRandom::new(7);
        let mut twin = tr_core::UnifiedRandom::new(7);
        let want = crate::prefix::roll_prefix(kind, -1, &mut twin) as u8 as u16;
        let records = vec![ItemRecord {
            index: 0,
            kind_name: "CopperShortsword".into(),
            prefix: -1,
            stack: 1,
        }];
        let mut inv = [crate::item::EMPTY_SLOT; crate::item::INV];
        apply_items(&mut inv, &records, 0, &mut rng);
        assert_eq!(inv[0].prefix, want, "the -1 sentinel rerolls, not wraps");
        assert_eq!(rng.peek(), twin.peek(), "same draws on the caller stream");
        // `-3` keeps the fresh item's zero prefix with no draw.
        let before = rng.peek();
        let records = vec![ItemRecord {
            index: 1,
            kind_name: "CopperShortsword".into(),
            prefix: -3,
            stack: 1,
        }];
        apply_items(&mut inv, &records, 0, &mut rng);
        assert_eq!(inv[1].prefix, 0);
        assert_eq!(rng.peek(), before, "no draw for -3");
        // `(byte)rolledPrefix` (`Item.cs:611`): 300 truncates to 44.
        let records = vec![ItemRecord {
            index: 2,
            kind_name: "CopperShortsword".into(),
            prefix: 300,
            stack: 1,
        }];
        apply_items(&mut inv, &records, 0, &mut rng);
        let expected =
            (crate::prefix::roll_prefix(kind, 300, &mut tr_core::UnifiedRandom::new(7)) as u8) as u16;
        assert_eq!(inv[2].prefix, expected);
    }

    /// `Apply(items, records)` writes only resolvable names at their index
    /// (`:179-191`); the ammo group's indices are the vanilla 54..57.
    #[test]
    fn apply_items_resolves_names_and_skips_unknown() {
        let mut inv = [crate::item::EMPTY_SLOT; crate::item::INV];
        let records = vec![
            ItemRecord { index: 3, kind_name: "CopperShortsword".into(), prefix: 0, stack: 1 },
            ItemRecord { index: 4, kind_name: "NoSuchItem".into(), prefix: 0, stack: 1 },
        ];
        apply_items(&mut inv, &records, 0, &mut tr_core::UnifiedRandom::new(1));
        assert_eq!(inv[3].kind, item_id_for_name("CopperShortsword").unwrap());
        assert_eq!(inv[4], crate::item::EMPTY_SLOT);
        let mut ammo = [crate::item::EMPTY_SLOT; inv::AMMO];
        let ammo_records = vec![ItemRecord { index: 55, kind_name: "WoodenArrow".into(), prefix: 0, stack: 99 }];
        apply_items(&mut ammo, &ammo_records, 54, &mut tr_core::UnifiedRandom::new(1));
        assert_eq!(ammo[1].count, 99, "index 55 is ammo cell 1");
        assert_eq!(ammo[0], crate::item::EMPTY_SLOT);
    }

    /// `buff_id_for_name` reverses the const table (`BuffID.Search.GetId`);
    /// an unknown name is `None` (the C# `GetId` throw).
    #[test]
    fn the_buff_name_reverse_matches_the_table() {
        assert_eq!(buff_id_for_name("WellFed"), Some(26));
        assert_eq!(buff_id_for_name("NotABuff"), None);
    }

    /// A05 c0242 — the 59th `player.inventory` slot (absolute index 58,
    /// `Player.cs:1560`) mirrors `Main.mouseItem` (`Player.cs:5125/5140`),
    /// NOT `Player.trashItem` (`Player.cs:1480`, `equip.trash`). An
    /// `Items_Inventory`/`Items_Ammo` record at 58 writes the mouse item and
    /// `is_air_at(58)` reads it, leaving `equip.trash` untouched.
    #[test]
    fn a5_c0242_index_58_writes_mouse_item_not_trash() {
        let sword = item_id_for_name("CopperShortsword").unwrap();
        let mut inv = [crate::item::EMPTY_SLOT; crate::item::INV];
        let mut equip = inv::EquipSlots::empty();
        let mut mouse = crate::item::EMPTY_SLOT;
        equip.trash = ItemSlot { kind: sword, name: crate::registry::name(sword), count: 1, prefix: 0 };
        // `is_air_at(58)` reads the mouse item, not `equip.trash`.
        assert!(is_air_at(58, &inv, &equip, &mouse), "an empty mouse slot is air even with trash filled");
        let records = vec![ItemRecord {
            index: 58,
            kind_name: "CopperShortsword".into(),
            prefix: 0,
            stack: 1,
        }];
        apply_inventory_records(
            &records,
            &mut inv,
            &mut equip,
            &mut mouse,
            &mut tr_core::UnifiedRandom::new(1),
        );
        assert_eq!(mouse.kind, sword, "index 58 writes Main.mouseItem (inventory[58])");
        assert_eq!(equip.trash.kind, sword, "equip.trash is not rewritten by index 58");
        equip.trash = crate::item::EMPTY_SLOT;
        assert_eq!(equip.trash, crate::item::EMPTY_SLOT, "trash stays empty after clearing");
        assert!(!is_air_at(58, &inv, &equip, &mouse), "the mouse slot now holds an item");
        assert_eq!(inv[0], crate::item::EMPTY_SLOT, "the grid is untouched");
    }

    /// A05 c0241 — `new Item(type)` in `Apply` runs the `Item.SetDefaults`
    /// epilogue: redirected ids (226->227, 1803-1807 key moulds -> 1533-1537)
    /// become the canonical kind and deprecated ids (`ItemID.Sets.Deprecated`,
    /// e.g. 6160) air without rolling a prefix.
    #[test]
    fn a5_c0241_loadout_applies_set_defaults_redirect_and_deprecated() {
        assert_eq!(item_id_for_name("LesserRestorationPotion"), Some(226));
        let mut rng = tr_core::UnifiedRandom::new(7);
        let mut want_rng = rng.clone();
        let redirected = vec![ItemRecord {
            index: 0,
            kind_name: "LesserRestorationPotion".into(),
            prefix: -1,
            stack: 3,
        }];
        let mut inv = [crate::item::EMPTY_SLOT; crate::item::INV];
        apply_items(&mut inv, &redirected, 0, &mut rng);
        let want_prefix = crate::prefix::roll_prefix(227, -1, &mut want_rng) as u8 as u16;
        assert_eq!(inv[0].kind, 227, "226 redirects to 227 (Item.cs:3747-3749)");
        assert_eq!(inv[0].name, crate::registry::name(227));
        assert_eq!(inv[0].prefix, want_prefix, "prefix rolls on the canonical id");
        assert_eq!(rng.peek(), want_rng.peek());
        // 1803 key mould -> 1533.
        let mould_name = itemdata::NAMES[1803];
        let mould = vec![ItemRecord {
            index: 1,
            kind_name: mould_name.into(),
            prefix: 0,
            stack: 1,
        }];
        apply_items(&mut inv, &mould, 0, &mut rng);
        assert_eq!(inv[1].kind, 1533, "1803 redirects to 1533");
        // 6160 (deprecated) -> air, no prefix draw.
        let dep_name = itemdata::NAMES[6160];
        assert!(crate::item_sorting::DEPRECATED_ITEMS.contains(&6160));
        let before = rng.peek();
        let dep = vec![ItemRecord {
            index: 2,
            kind_name: dep_name.into(),
            prefix: -1,
            stack: 5,
        }];
        apply_items(&mut inv, &dep, 0, &mut rng);
        assert_eq!(inv[2].kind, 0, "deprecated id turns to air (Item.cs:41112-41115)");
        assert_eq!(inv[2].prefix, 0, "air keeps no prefix");
        assert_eq!(rng.peek(), before, "air does not roll a prefix");
    }

    /// A05 c0758 — Newtonsoft coerces a numeric/bool `Type` to a string and
    /// `BuffID.Search.GetId` then fails (`ScenarioTestLoadout.cs:165`), so a
    /// buff record with `"Type": 5` / `true` rejects the file like `"Type": "5"`
    /// instead of silently dropping the buff.
    #[test]
    fn a5_c0758_buff_type_numeric_or_bool_is_rejected_not_skipped() {
        for ty in ["5", "0", "true"] {
            let json = format!(r#"{{ "Buffs": [ {{ "Index": 0, "Type": {ty}, "Time": 10 }} ] }}"#);
            assert!(
                deserialize(&json).is_none(),
                "non-string buff Type {ty} must reject the loadout"
            );
        }
        assert!(
            deserialize(r#"{ "Buffs": [ { "Index": 0, "Type": "WellFed", "Time": 10 } ] }"#)
                .is_some(),
            "a valid named buff still parses"
        );
    }

    /// c6186 — a resolvable record index outside its C# array (inventory
    /// 0..=58, armor 0..20, equipment 0..5) or an unknown buff name is
    /// rejected at read (`None`) rather than silently skipped/zeroed; an
    /// unknown ITEM name still skips (the C# `TryGetId` false arm).
    #[test]
    fn deserialize_rejects_out_of_range_indices_and_unknown_buff_names() {
        let ok_slot_58 = r#"{ "Items_Inventory": [ { "Index": 58, "Type": "CopperShortsword", "Stack": 1 } ],
            "Buffs": [ { "Index": 43, "Type": "WellFed", "Time": 10 } ] }"#;
        assert!(deserialize(ok_slot_58).is_some(), "index 58 and buff 43 are valid");
        let bad_inv = r#"{ "Items_Inventory": [ { "Index": 59, "Type": "CopperShortsword", "Stack": 1 } ] }"#;
        assert!(deserialize(bad_inv).is_none(), "inventory index 59 is out of range");
        let bad_neg = r#"{ "Items_Inventory": [ { "Index": -1, "Type": "CopperShortsword", "Stack": 1 } ] }"#;
        assert!(deserialize(bad_neg).is_none(), "a negative index is out of range");
        let bad_armor = r#"{ "Items_Armor": [ { "Index": 20, "Type": "CopperHelmet", "Stack": 1 } ] }"#;
        assert!(deserialize(bad_armor).is_none(), "armor index 20 is out of range");
        let bad_equip = r#"{ "Items_Equipment": [ { "Index": 5, "Type": "CopperHelmet", "Stack": 1 } ] }"#;
        assert!(deserialize(bad_equip).is_none(), "misc-equip index 5 is out of range");
        let bad_buff_idx = r#"{ "Buffs": [ { "Index": 44, "Type": "WellFed", "Time": 10 } ] }"#;
        assert!(deserialize(bad_buff_idx).is_none(), "buff index 44 is out of range");
        let bad_buff_name = r#"{ "Buffs": [ { "Index": 0, "Type": "NotABuff", "Time": 10 } ] }"#;
        assert!(deserialize(bad_buff_name).is_none(), "an unknown buff name is rejected");
        let unknown_item = r#"{ "Items_Inventory": [ { "Index": 99, "Type": "NoSuchItem", "Stack": 1 } ] }"#;
        assert!(deserialize(unknown_item).is_some(), "unknown item names skip the write, index unchecked");
    }

    /// A staged player + world for the respawn witnesses — the
    /// `use_loop_tests::app_with_staff` shape without the App. The cursor
    /// rides through the reach clamp like the use path (the witnesses
    /// assert kinds/damage/ai, not the clamped position).
    fn respawn_fixture(kind: u16, prefix: u16) -> (Player, [ItemSlot; crate::item::INV], tr_core::World) {
        let mut w = tr_core::World::new("t".into(), 64, 800);
        for x in 0..64 {
            let i = w.index(x, 300);
            w.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let mut player = Player::spawn(&w);
        player.x = 33.0 * 16.0;
        player.y = 297.0 * 16.0;
        player.max_minions = 5;
        let mut inventory = [crate::item::EMPTY_SLOT; crate::item::INV];
        inventory[0] = ItemSlot { kind, name: crate::registry::name(kind), count: 1, prefix };
        (player, inventory, w)
    }

    /// `TryRespawn` (`MinionSpawnFromInventoryItem.cs:30-47`): the matching
    /// inventory item's buff grants (`buffTime == 0` → 3600) and the
    /// `SpawnMinionOnCursor` spawn lands at the cursor with the UNSCALED
    /// prefixed damage + the minionKB knockback fold; no matching item
    /// answers silently.
    #[test]
    fn the_respawn_grants_the_buff_and_spawns_at_the_cursor() {
        // The Slime Staff 1309 — shoot 266, buff 64, buffTime 0.
        let (mut player, inventory, w) = respawn_fixture(1309, 0);
        let mut projectiles = crate::projectile::ProjectilePool::new();
        let mut rng = tr_core::UnifiedRandom::new(7);
        let (pcx, pcy) = player.center();
        let cursor = glam::Vec2::new(pcx + 32.0, pcy);
        respawn_minions(
            &[MinionRecord { item_type: 1309, item_prefix: 0 }],
            &mut player,
            &inventory,
            &w,
            &mut projectiles,
            0,
            cursor,
            &mut rng,
        );
        let slot = projectiles
            .slots()
            .iter()
            .position(|s| s.active && s.kind == 266)
            .expect("the Slime minion respawned");
        let p = &projectiles.slots()[slot];
        let def = crate::registry::item(1309).unwrap();
        assert_eq!(p.damage, def.damage, "the UNSCALED item damage");
        assert_eq!((p.vel.x, p.vel.y), (0.0, 0.0), "zero spawn velocity");
        // The buff grant: buffTime 0 → 3600 (`:40-43`).
        let b = player.buffs.find_buff_index(64).expect("buff 64 granted");
        assert!(player.buffs.buff_time[b] >= 3600, "the 3600 default grant");
        // A record with no matching item answers silently (`:33-36`).
        let before = projectiles.slots().iter().filter(|s| s.active).count();
        respawn_minions(
            &[MinionRecord { item_type: 2364, item_prefix: 0 }],
            &mut player,
            &inventory,
            &w,
            &mut projectiles,
            0,
            cursor,
            &mut rng,
        );
        assert_eq!(
            projectiles.slots().iter().filter(|s| s.active).count(),
            before,
            "no Hornet Staff in the inventory — no spawn"
        );
        // A prefix mismatch also fails `ItemMatches` (`:21-28`).
        respawn_minions(
            &[MinionRecord { item_type: 1309, item_prefix: 81 }],
            &mut player,
            &inventory,
            &w,
            &mut projectiles,
            0,
            cursor,
            &mut rng,
        );
        assert_eq!(
            projectiles.slots().iter().filter(|s| s.active).count(),
            before,
            "the prefix must match too"
        );
    }

    /// The Optic Staff's record respawns BOTH twins (`:48468-48474`), the
    /// Spider Staff's cycle advances mod 3 (`:48476-48481`), and the
    /// Pygmy's kind pick draws the caller's stream (`:48436-48440`).
    #[test]
    fn the_staff_arms_respawn_their_kinds() {
        // Optic 2535 — shoot 387, both twins.
        let (mut player, inventory, w) = respawn_fixture(2535, 0);
        let mut projectiles = crate::projectile::ProjectilePool::new();
        let mut rng = tr_core::UnifiedRandom::new(7);
        let (pcx, pcy) = player.center();
        let cursor = glam::Vec2::new(pcx + 32.0, pcy);
        respawn_minions(
            &[MinionRecord { item_type: 2535, item_prefix: 0 }],
            &mut player,
            &inventory,
            &w,
            &mut projectiles,
            0,
            cursor,
            &mut rng,
        );
        let kinds: Vec<u16> = projectiles.slots().iter().filter(|s| s.active).map(|s| s.kind).collect();
        assert_eq!(kinds, vec![387, 388], "both twins, ai1 = 1");
        assert!(projectiles.slots().iter().filter(|s| s.active).all(|s| s.ai[1] == 1.0));
        // `Player.cs:49054` — the 388 twin's `localAI[1]` carries the 387
        // twin's `ProjectileKey` (raw float bit pattern; the 388 arm's
        // `TryGetActive(387)` reads it back at `Projectile.cs:30022`).
        let twin_slots: Vec<usize> = projectiles
            .slots()
            .iter()
            .enumerate()
            .filter(|(_, s)| s.active)
            .map(|(i, _)| i)
            .collect();
        assert_eq!(twin_slots.len(), 2);
        assert_eq!(
            projectiles.slots()[twin_slots[1]].local_ai[1],
            f32::from_bits(projectiles.key_of(twin_slots[0]) as u32),
            "the 388 twin's localAI[1] is the 387 twin's key (Player.cs:49054)"
        );
        // Spider 2551 — the cycle counter advances on every respawn.
        let (mut player, inventory, w) = respawn_fixture(2551, 0);
        let mut projectiles = crate::projectile::ProjectilePool::new();
        respawn_minions(
            &[
                MinionRecord { item_type: 2551, item_prefix: 0 },
                MinionRecord { item_type: 2551, item_prefix: 0 },
                MinionRecord { item_type: 2551, item_prefix: 0 },
                MinionRecord { item_type: 2551, item_prefix: 0 },
            ],
            &mut player,
            &inventory,
            &w,
            &mut projectiles,
            0,
            cursor,
            &mut rng,
        );
        let kinds: Vec<u16> = projectiles.slots().iter().filter(|s| s.active).map(|s| s.kind).collect();
        assert_eq!(kinds, vec![390, 391, 392, 390], "the mod-3 cycle");
        assert_eq!(player.next_cycled_spider_minion_type, 1);
        // Pygmy 1157 — the kind pick is a stream draw in [191, 195).
        let (mut player, inventory, w) = respawn_fixture(1157, 0);
        let mut projectiles = crate::projectile::ProjectilePool::new();
        let mut probe = tr_core::UnifiedRandom::new(7);
        let want = probe.next_range(191, 195) as u16;
        respawn_minions(
            &[MinionRecord { item_type: 1157, item_prefix: 0 }],
            &mut player,
            &inventory,
            &w,
            &mut projectiles,
            0,
            cursor,
            &mut rng,
        );
        let p = projectiles.slots().iter().find(|s| s.active).expect("a pygmy");
        assert_eq!(p.kind, want, "the stream's kind pick");
        assert_eq!(p.ai[1], 60.0, "the Pygmy ai1 seed");
        assert_eq!(p.local_ai[0], 30.0, "the localAI[0] = 30 payload");
    }

    /// The Stardust Dragon's GROW arm (`Player.cs:49119-49136`) — the Apply
    /// kill sweep only kills `minionSlots > 0` (`ScenarioTestLoadout.cs:129`)
    /// and the head 625 / tail 628 carry ZERO slots (`Projectile.cs:
    /// 6731-6738`), so a live head+tail survives and the respawn GROWS the
    /// chain: two bodies at the player centre with the aim velocity, the
    /// key relink, tail `netUpdate2` (folded onto `net_update`) and
    /// `originalDamage` on all three; no `ai[1]` write (`:49126-49135`).
    #[test]
    fn the_dragon_grow_arm_relinks_the_surviving_chain() {
        let (mut player, inventory, w) = respawn_fixture(3531, 0);
        let mut projectiles = crate::projectile::ProjectilePool::new();
        let mut rng = tr_core::UnifiedRandom::new(7);
        let (pcx, pcy) = player.center();
        // A surviving head + tail (the Apply kill leaves them — 0 slots).
        let head = projectiles
            .spawn_with_data_ai_owned(625, 0, 100.0, 100.0, 0.0, 0.0, 0, 2.0, 0.0, 0.0)
            .expect("the head row");
        let tail = projectiles
            .spawn_with_data_ai_owned(628, 0, 124.0, 100.0, 0.0, 0.0, 0, 2.0, 0.0, 0.0)
            .expect("the tail row");
        let tail_key_before = projectiles.key_of(head);
        projectiles.set_ai0(tail, f32::from_bits(tail_key_before as u32));
        let cursor = glam::Vec2::new(pcx + 32.0, pcy);
        respawn_minions(
            &[MinionRecord { item_type: 3531, item_prefix: 0 }],
            &mut player,
            &inventory,
            &w,
            &mut projectiles,
            0,
            cursor,
            &mut rng,
        );
        let kinds: Vec<u16> = projectiles.slots().iter().filter(|s| s.active).map(|s| s.kind).collect();
        assert_eq!(kinds, vec![625, 628, 626, 627], "the grow arm adds ONLY two bodies");
        let (b1, b2) = (2, 3);
        // The player-centre spawn (24x24 rows, `:6739-6740`).
        for slot in [b1, b2] {
            let p = &projectiles.slots()[slot];
            assert_eq!(p.pos.x, pcx - 12.0, "the centre X minus half the box");
            assert_eq!(p.pos.y, pcy - 12.0, "the centre Y minus half the box");
            // The aim velocity at shootSpeed 10 (`:47277-47307`), NOT zero.
            assert_eq!((p.vel.x, p.vel.y), (10.0, 0.0), "the aim normalized to shootSpeed");
            assert_eq!(p.damage, 0, "Damage = weaponDamage = 0 (the silent shot)");
            // `Player.cs:49126-49135` — the grow arm writes NO `ai[1]` on the
            // new bodies (`NewProjectile` passes only the ai0 key) and does
            // not dirty their `netUpdate`; only the tail is flagged.
            assert_eq!(p.ai[1], 0.0, "no ai[1] = 1 write in the grow arm");
            assert!(!p.net_update, "only the tail's netUpdate2 marks the sync");
            assert_eq!(
                p.original_damage, 40,
                "the UNSCALED item damage (`:49133-49134`)"
            );
        }
        // The key chain: body1.ai0 = the tail's OLD ai0 (the head's key),
        // body2.ai0 = body1's key, tail.ai0 = body2's key (`:49126-49131`).
        assert_eq!(projectiles.slots()[b1].ai[0], f32::from_bits(tail_key_before as u32));
        assert_eq!(
            projectiles.slots()[b2].ai[0],
            f32::from_bits(projectiles.key_of(b1) as u32)
        );
        assert_eq!(
            projectiles.slots()[tail].ai[0],
            f32::from_bits(projectiles.key_of(b2) as u32)
        );
        // The localAI[1] backlinks (`Player.cs:49128-49130`): the surviving
        // parent `proj` (resolved from the tail's ai[0] key — here the head)
        // → body1, body1 → body2, body2 → tail.
        assert_eq!(projectiles.slots()[head].local_ai[1], b1 as f32);
        assert_eq!(projectiles.slots()[b1].local_ai[1], b2 as f32);
        assert_eq!(projectiles.slots()[b2].local_ai[1], tail as f32);
        assert_eq!(projectiles.slots()[tail].ai[1], 0.0, "no ai[1] write on the tail");
        assert!(
            projectiles.slots()[tail].net_update,
            "the tail's netUpdate2 (:49132) folds to net_update"
        );
        assert_eq!(projectiles.slots()[tail].original_damage, 40, "`:49135`");
        // The head's ai[1] / netUpdate stay untouched by the grow arm.
        assert_eq!(projectiles.slots()[head].ai[1], 0.0);
        assert!(!projectiles.slots()[head].net_update);
    }

    /// `Player.cs:49121-49131` — the grow arm resolves `proj` from the
    /// tail's `ai[0]` key (`TryGetActive(StardustDragon)`), which in a
    /// well-formed chain is the last body (627), so the `proj.localAI[1] =
    /// num154` rewrite lands on that body, not on the head.
    #[test]
    fn the_dragon_grow_arm_resolves_proj_from_tail_ai0() {
        let (mut player, inventory, w) = respawn_fixture(3531, 0);
        let mut projectiles = crate::projectile::ProjectilePool::new();
        let mut rng = tr_core::UnifiedRandom::new(7);
        let (pcx, pcy) = player.center();
        let head = projectiles
            .spawn_with_data_ai_owned(625, 0, 100.0, 100.0, 0.0, 0.0, 0, 2.0, 0.0, 0.0)
            .expect("the head row");
        let body1 = projectiles
            .spawn_with_data_ai_owned(626, 0, 112.0, 100.0, 0.0, 0.0, 0, 2.0, 0.0, 0.0)
            .expect("the body1 row");
        let body2 = projectiles
            .spawn_with_data_ai_owned(627, 0, 124.0, 100.0, 0.0, 0.0, 0, 2.0, 0.0, 0.0)
            .expect("the body2 row");
        let tail = projectiles
            .spawn_with_data_ai_owned(628, 0, 136.0, 100.0, 0.0, 0.0, 0, 2.0, 0.0, 0.0)
            .expect("the tail row");
        // A complete surviving chain: each segment's ai[0] names its parent;
        // the tail's ai[0] names the last body (627).
        let hk = projectiles.key_of(head);
        let b1k = projectiles.key_of(body1);
        let b2k = projectiles.key_of(body2);
        projectiles.set_ai0(body1, f32::from_bits(hk as u32));
        projectiles.set_ai0(body2, f32::from_bits(b1k as u32));
        projectiles.set_ai0(tail, f32::from_bits(b2k as u32));
        let cursor = glam::Vec2::new(pcx + 32.0, pcy);
        respawn_minions(
            &[MinionRecord { item_type: 3531, item_prefix: 0 }],
            &mut player,
            &inventory,
            &w,
            &mut projectiles,
            0,
            cursor,
            &mut rng,
        );
        assert_eq!(projectiles.slots().iter().filter(|s| s.active).count(), 6);
        // The two new bodies land on the first free slots 4 and 5.
        let (new1, new2) = (4, 5);
        assert_eq!(projectiles.slots()[new1].kind, 626);
        assert_eq!(projectiles.slots()[new2].kind, 627);
        // The rewrite lands on the tail's ai[0] target (body2, not the head).
        assert_eq!(projectiles.slots()[body2].local_ai[1], new1 as f32);
        assert_eq!(projectiles.slots()[new1].local_ai[1], new2 as f32);
        assert_eq!(projectiles.slots()[new2].local_ai[1], tail as f32);
        assert_eq!(projectiles.slots()[head].local_ai[1], 0.0);
        assert_eq!(
            projectiles.slots()[tail].ai[0],
            f32::from_bits(projectiles.key_of(new2) as u32)
        );
        // `Player.cs:49132-49135`: only the tail is dirtied for sync; the two
        // new bodies carry ai[1] = 0 and net_update = false.
        for slot in [new1, new2] {
            assert_eq!(projectiles.slots()[slot].ai[1], 0.0);
            assert!(!projectiles.slots()[slot].net_update);
        }
        assert!(
            projectiles.slots()[tail].net_update,
            "the tail's netUpdate2 (:49132) folds to net_update"
        );
    }

    /// The fresh-chain arm runs only when NEITHER head nor tail lives; a
    /// HALF chain (head xor tail) spawns nothing — the C# has no third arm
    /// (`Player.cs:49101`/`:49119` are the only two).
    #[test]
    fn the_dragon_half_chain_spawns_nothing_and_the_fresh_arm_needs_both_dead() {
        // Half chain: a lone head.
        let (mut player, inventory, w) = respawn_fixture(3531, 0);
        let mut projectiles = crate::projectile::ProjectilePool::new();
        let mut rng = tr_core::UnifiedRandom::new(7);
        let (pcx, pcy) = player.center();
        projectiles
            .spawn_with_data_ai_owned(625, 0, 100.0, 100.0, 0.0, 0.0, 0, 2.0, 0.0, 0.0)
            .expect("the head row");
        let cursor = glam::Vec2::new(pcx + 32.0, pcy);
        respawn_minions(
            &[MinionRecord { item_type: 3531, item_prefix: 0 }],
            &mut player,
            &inventory,
            &w,
            &mut projectiles,
            0,
            cursor,
            &mut rng,
        );
        assert_eq!(
            projectiles.slots().iter().filter(|s| s.active).count(),
            1,
            "the half chain spawns nothing"
        );
        // Fresh chain: no head, no tail — head+bodies+tail at the RAW cursor.
        let (mut player, inventory, w) = respawn_fixture(3531, 0);
        let mut projectiles = crate::projectile::ProjectilePool::new();
        respawn_minions(
            &[MinionRecord { item_type: 3531, item_prefix: 0 }],
            &mut player,
            &inventory,
            &w,
            &mut projectiles,
            0,
            cursor,
            &mut rng,
        );
        let kinds: Vec<u16> = projectiles.slots().iter().filter(|s| s.active).map(|s| s.kind).collect();
        assert_eq!(kinds, vec![625, 626, 627, 628], "the fresh four-part chain");
        // `Player.cs:49111-49113` — all three `localAI[1]` links:
        // head → body1, body1 → body2, body2 → tail (raw slot indices).
        let find = |kind: u16| {
            projectiles
                .slots()
                .iter()
                .position(|s| s.active && s.kind == kind)
                .expect("each fresh-chain segment is active")
        };
        let (h, b1, b2, t) = (find(625), find(626), find(627), find(628));
        assert_eq!(projectiles.slots()[h].local_ai[1], b1 as f32, "head → body1 (:49111)");
        assert_eq!(projectiles.slots()[b1].local_ai[1], b2 as f32, "body1 → body2 (:49112)");
        assert_eq!(projectiles.slots()[b2].local_ai[1], t as f32, "body2 → tail (:49113)");
        for s in projectiles.slots().iter().filter(|s| s.active) {
            assert_eq!((s.vel.x, s.vel.y), (0.0, 0.0), "the fresh arm's zero velocity");
            assert_eq!(s.damage, 0, "the fresh arm spawns Damage = 0");
            assert_eq!(s.original_damage, 40, "originalDamage carries the item damage");
        }
    }

    /// c6200-c6205 — the shared `ItemCheck_Shoot` ChangeDir prologue
    /// (`Player.cs:47694-47722`) turns the player toward the cursor on every
    /// silent respawn staff arm, not only the dragon grow / Clay Pot arms.
    #[test]
    fn the_respawn_change_dir_prologue_flips_the_facing_on_every_staff_arm() {
        let (mut player, inventory, w) = respawn_fixture(2535, 0);
        player.facing = 1;
        let mut projectiles = crate::projectile::ProjectilePool::new();
        let mut rng = tr_core::UnifiedRandom::new(7);
        let (pcx, pcy) = player.center();
        let cursor = glam::Vec2::new(pcx - 32.0, pcy);
        respawn_minions(
            &[MinionRecord { item_type: 2535, item_prefix: 0 }],
            &mut player,
            &inventory,
            &w,
            &mut projectiles,
            0,
            cursor,
            &mut rng,
        );
        assert_eq!(player.facing, -1, "the aim-facing ChangeDir flips toward the cursor");
    }

    /// A01-0039 / `ScenarioTestLoadout.cs:46,105` + `Player.cs:470-502`:
    /// `SelectedItem` is a C# `int`; a negative value must deserialize and
    /// apply everything. `Select(-1)` matches the `-1` overridden/buffered
    /// sentinels (no cue), `Select(-2)` chimes, neither buffers a change
    /// (`buffered >= 0` is `HasBufferedChange`), both zero the afk counters.
    #[test]
    fn a01_0039_negative_selected_item_deserializes_and_applies() {
        let json = r#"{ "SelectedItem": -1, "Life": 90, "LifeMax": 120, "Mana": 30, "ManaMax": 60,
            "Items_Inventory": [ { "Index": 3, "Type": "CopperShortsword", "Stack": 1 } ],
            "Buffs": [ { "Index": 0, "Type": "WellFed", "Time": 120 } ] }"#;
        let loadout = deserialize(json).expect("a negative SelectedItem is a valid C# int");
        assert_eq!(loadout.selected_item, -1);
        let w = tr_core::World::new("loadout".into(), 64, 800);
        let mut player = Player::spawn(&w);
        player.afk_counter = 77;
        player.afk_counter_for_kiting = 5;
        let mut inventory = [crate::item::EMPTY_SLOT; crate::item::INV];
        let mut equip = inv::EquipSlots::empty();
        let mut world = w;
        let mut projectiles = crate::projectile::ProjectilePool::new();
        let mut selection = crate::hotbar::SelectionState::new();
        selection.hotbar = 4;
        let mut rng = tr_core::UnifiedRandom::new(1);
        let cue = apply(
            &loadout,
            &mut player,
            &mut inventory,
            &mut equip,
            &mut world,
            &mut projectiles,
            0,
            &mut selection,
            2,
            false,
            glam::Vec2::ZERO,
            &mut rng,
        );
        assert!(!cue, "-1 equals the -1 overridden/buffered sentinels: no Menu_Tick");
        assert_eq!(selection.hotbar, 0, "C# hotbar = -1; the port's usize latch clamps to 0");
        assert_eq!(selection.buffered, -1, "buffered stores the raw -1 sentinel");
        assert!(!selection.has_buffered_change());
        assert_eq!((player.afk_counter, player.afk_counter_for_kiting), (0, 0));
        assert_eq!(inventory[3].kind, item_id_for_name("CopperShortsword").unwrap());
        assert_eq!(player.buffs.buff_type[0], 26, "WellFed applied");
        assert_eq!((player.hp, player.max_hp), (90, 120));
        // `-2`: not a sentinel, so the cue plays; still no buffered change.
        let json2 = json
            .replace("\"SelectedItem\": -1", "\"SelectedItem\": -2")
            .replace("\"Index\": 3", "\"Index\": 4");
        let l2 = deserialize(&json2).unwrap();
        let cue2 = apply(
            &l2,
            &mut player,
            &mut inventory,
            &mut equip,
            &mut world,
            &mut projectiles,
            0,
            &mut selection,
            2,
            false,
            glam::Vec2::ZERO,
            &mut rng,
        );
        assert!(cue2, "-2 differs from the -1 sentinels: Menu_Tick plays");
        assert_eq!(selection.buffered, -2);
        assert!(!selection.has_buffered_change());
        assert_eq!(player.afk_counter, 0);
        assert_eq!(inventory[4].kind, item_id_for_name("CopperShortsword").unwrap());
        // The negative buffer is inert on the next update: selected stays 2.
        assert!(selection.update(2, true, &inventory, None).is_none());
    }

    /// A01-0040 / `ScenarioTestLoadout.cs:185-198`: `Apply(Item[], records)`
    /// walks the list once in JSON order over the whole 59-slot inventory;
    /// each record's `Item.Prefix` reroll draws from `Main.rand` at that
    /// moment. A descending-index list must therefore assign the first roll
    /// to the first record (index 55, ammo), not to the lower index.
    #[test]
    fn a01_0040_inventory_records_apply_in_list_order_for_prefix_rng() {
        let sword = item_id_for_name("CopperShortsword").unwrap();
        let arrow = item_id_for_name("WoodenArrow").unwrap();
        let mut twin = tr_core::UnifiedRandom::new(7);
        let want_sword = crate::prefix::roll_prefix(sword, -1, &mut twin) as u8 as u16;
        let want_arrow = crate::prefix::roll_prefix(arrow, -1, &mut twin) as u8 as u16;
        let records = vec![
            ItemRecord { index: 55, kind_name: "CopperShortsword".into(), prefix: -1, stack: 1 },
            ItemRecord { index: 0, kind_name: "WoodenArrow".into(), prefix: -1, stack: 1 },
        ];
        let mut rng = tr_core::UnifiedRandom::new(7);
        let mut inv = [crate::item::EMPTY_SLOT; crate::item::INV];
        let mut equip = inv::EquipSlots::empty();
        let mut mouse = crate::item::EMPTY_SLOT;
        apply_inventory_records(&records, &mut inv, &mut equip, &mut mouse, &mut rng);
        assert_eq!(equip.ammo[1].prefix, want_sword, "the first list record (index 55) draws first");
        assert_eq!(inv[0].prefix, want_arrow, "the second list record (index 0) draws second");
        assert_eq!(equip.ammo[1].kind, sword);
        assert_eq!(inv[0].kind, arrow);
        assert_eq!(rng.peek(), twin.peek(), "the Main.rand stream ends in C# order");
    }

    /// A01-0041 / `ScenarioTestLoadout.cs:101-104`: `Apply` writes only the
    /// permanent `statLifeMax`/`statManaMax` (`life_max_base`+`max_hp` /
    /// `mana_max_base`); the effective `statLifeMax2` (`stat_life_max2`) and
    /// `statManaMax2` (`mana_max`) keep their old bonus-adjusted values until
    /// the next `ResetEffects` (`Player.cs:18489-18490`).
    #[test]
    fn a01_0041_apply_keeps_the_effective_life_and_mana_caps() {
        let w = tr_core::World::new("loadout".into(), 64, 800);
        let mut player = Player::spawn(&w);
        player.life_max_base = 100;
        player.max_hp = 100;
        player.stat_life_max2 = 120; // old effective statLifeMax2 (bonus +20)
        player.mana_max_base = 20;
        player.mana_max = 60; // old effective statManaMax2 (Arcane +20 etc.)
        let loadout = ScenarioTestLoadout {
            life: 90,
            life_max: 200,
            mana: 40,
            mana_max: 100,
            ..Default::default()
        };
        let mut inventory = [crate::item::EMPTY_SLOT; crate::item::INV];
        let mut equip = inv::EquipSlots::empty();
        let mut world = w;
        let mut projectiles = crate::projectile::ProjectilePool::new();
        let mut selection = crate::hotbar::SelectionState::new();
        let mut rng = tr_core::UnifiedRandom::new(1);
        apply(
            &loadout,
            &mut player,
            &mut inventory,
            &mut equip,
            &mut world,
            &mut projectiles,
            0,
            &mut selection,
            0,
            false,
            glam::Vec2::ZERO,
            &mut rng,
        );
        assert_eq!((player.hp, player.life_max_base, player.max_hp), (90, 200, 200));
        assert_eq!(player.stat_life_max2, 120, "statLifeMax2 is not written by Apply");
        assert_eq!((player.mana, player.mana_max_base), (40, 100));
        assert_eq!(player.mana_max, 60, "statManaMax2 is not written by Apply");
    }
}
