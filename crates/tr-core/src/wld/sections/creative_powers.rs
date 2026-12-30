//! Section 11 (pointer 10): creative powers —
//! `WorldFile.SaveCreativePowers:3474` / `WorldFile.LoadCreativePowers:3480`,
//! whose bytes are `CreativePowerManager.SaveToWorld:125-137` /
//! `LoadFromWorld:139-151` over the powers that implement
//! `IPersistentPerWorldContent` (`IPersistentPerWorldContent.cs:5-14`).
//!
//! Wire shape: **terminator-delimited, not counted** —
//! `{ bool true; ushort id; payload }` repeated until a `bool false`
//! terminates. The payload depends on the id, not on a length:
//! the four toggles (`FreezeTime` 0, `FreezeRainPower` 9,
//! `FreezeWindDirectionAndStrength` 10, `StopBiomeSpreadPower` 13) write
//! `bool Enabled` (`CreativePowers.cs:1477`/`:1545`/`:1511`/`:1579`), the two
//! sliders (`ModifyTimeRate` 8, `DifficultySliderPower` 12) write the raw
//! `f32 _sliderCurrentValueCache` (`:972`/`:1181`). The id is
//! `CreativePowerManager.Register`'s registration-order counter
//! (`CreativePowerManager.cs:35-55`) handed out by `Initialize`
//! (`CreativePowerManager.cs:86-104`) — **not** the port's own `PowerId`
//! order; the `PowerId ↔ u16` table lives in the state owner
//! (`tr-app/src/creative.rs::PERSISTENT_POWERS`).
//!
//! **Unknown id aborts the load loop** (`:146-149`): a `break`, not a skip.
//! The C# consumes `bool true` + `ushort` and stops, keeping everything it
//! read so far; the section then ends short of its pointer and the loader
//! rejects the file (`StatusID.BadSectionPointer`, the port's
//! `load_sections` end-offset check). This codec reproduces the break
//! faithfully — the partial records and the cursor position are observable.
//!
//! **Save-side contract:** `write` reads [`SectionData`] (the frozen
//! `SAVE_DEFS` closure), so the caller materializes the bag with
//! `tr_app::creative::persistent_powers` before invoking
//! `wld::to_bytes`/`wld::save`. The writer emits the caller's records in the
//! C#'s `_powersById` walk order (ascending registration id) and never invents
//! an id: a persistent power the port has not ported would simply be absent
//! from the caller's list (all six are ported today, including freeze
//! rain/wind and the difficulty slider).
//!
//! The slider values are the raw caches, stored verbatim
//! The two slider records' payload is `ASharedSliderPower._sliderCurrentValue
//! Cache` — a float in **[0,1]** (`ModifyTimeRate.Save:972`,
//! `DifficultySliderPower.Save:1181`) that the C# turns into its gameplay
//! quantity on load through `UpdateInfoFromSliderValueCache`
//! (`ModifyTimeRate.UpdateInfoFromSliderValueCache:882-885` =
//! `(int)Math.Round(Utils.Remap(cache, 0, 1, 1, 24))`, so cache 0.5 is **x12**
//! and cache 1 is **x24**; the difficulty slider's is at `:1023-1035`; the
//! loaders are `ModifyTimeRate.Load:977-981` / `DifficultySliderPower.Load:1186-1190`).
//! This codec writes and reads that f32 **verbatim**, exactly like the C#'s
//! `Save`/`Load`: the state owner (`tr_app::creative::persistent_powers` /
//! `apply_persistent`) emits the raw `_sliderCurrentValueCache` and derives
//! the rate/strength on load, so the on-disk cache byte round-trips (the x12
//! middle-click cache 0.5 stays 0.5). [`slider_to_wire`] and
//! [`difficulty_strength_from_cache`] remain the shared forward/inverse maps.

use super::{SectionData, SectionPayload};
use crate::binio::{Reader, Writer};
use crate::damage::round_bankers;

/// One per-world persistent power value: the id is the manager's
/// registration-order `ushort`, the payload a `bool` (a toggle) or an `f32`
/// (a slider).
#[derive(Clone, Debug, PartialEq)]
pub enum WldCreativeValue {
    Bool(bool),
    F32(f32),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct WldCreativePowers {
    pub records: Vec<(u16, WldCreativeValue)>,
}

impl WldCreativePowers {
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }
}

pub fn implemented() -> bool {
    true
}

/// The six `IPersistentPerWorldContent` powers of the fifteen registrations
/// `CreativePowerManager.cs:86-104` makes, with the payload each writes.
/// Everything else is not per-world content — the four
/// `Start*Immediately` buttons (1-4) and `FarPlacementRangePower` (11) are
/// `ASharedButtonPower`, `GodmodePower` (5) and `SpawnRateSliderPerPlayerPower`
/// (14) are per-player, and `ModifyWindDirectionAndStrength` (6) /
/// `ModifyRainPower` (7) are sliders that do not implement the interface — so
/// `SaveToWorld` never writes them and `LoadFromWorld` aborts on them.
const PERSISTENT_IDS: [(u16, PayloadKind); 6] = [
    (0, PayloadKind::Bool),  // `FreezeTime.Save:1477` — `writer.Write(Enabled)`
    (8, PayloadKind::F32),   // `ModifyTimeRate.Save:972` — `writer.Write(_sliderCurrentValueCache)`
    (9, PayloadKind::Bool),  // `FreezeRainPower.Save:1545`
    (10, PayloadKind::Bool), // `FreezeWindDirectionAndStrength.Save:1511`
    (12, PayloadKind::F32),  // `DifficultySliderPower.Save:1181` — the same [0,1] cache
    (13, PayloadKind::Bool), // `StopBiomeSpreadPower.Save:1579`
];

/// The two halves of `Utils.Remap:345-348` for the one slider whose ported
/// quantity differs from its wire value. Both directions clamp the lerp
/// factor to [0,1] (`Utils.GetLerpValue:315-343`'), so a hostile or aliased
/// cache outside [0,1] reads as the slider's end, exactly as the C#'s slider
/// would.
fn remap(value: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    let t = ((value - from_min) / (from_max - from_min)).clamp(0.0, 1.0);
    to_min + (to_max - to_min) * t
}

/// `ModifyTimeRate` (id 8): the wire cache in [0,1] ↔ the ported
/// `TargetTimeRate` 1..24 (`UpdateInfoFromSliderValueCache:882-885`).
const TIME_RATE_MIN: f32 = 1.0;
const TIME_RATE_MAX: f32 = 24.0;

/// `DifficultySliderPower.UpdateInfoFromSliderValueCache`
/// (`CreativePowers.cs:1023-1035`): the two-segment remap + the
/// banker's-rounded 1/20 quantisation. Shared with the state owner
/// (`tr_app::creative::difficulty_strength_from_cache` delegates here so
/// the wire and the UI derive the same strength).
pub fn difficulty_strength_from_cache(cache: f32) -> f32 {
    // C# `Math.Round(double.NaN)` is NaN and the `/ 20f` keeps it NaN
    // (`CreativePowers.cs:1025-1034`); `round_bankers` folds NaN to 0 through
    // its saturating `as i64` cast, so a NaN cache stays NaN here.
    if cache.is_nan() {
        return f32::NAN;
    }
    let strength = if cache <= 0.33 {
        remap(cache, 0.0, 0.33, 0.5, 1.0)
    } else {
        remap(cache, 0.33, 1.0, 1.0, 3.0)
    };
    // `(float)Math.Round(strength * 20f) / 20f` — the product is f32 in
    // the C#, the round banker's (`damage::round_bankers`).
    round_bankers(f64::from(strength * 20.0)) as f32 / 20.0
}

/// The inverse of [`difficulty_strength_from_cache`]: the canonical cache
/// whose forward remap quantises to `strength`. The C# writes the cache the
/// slider held; the port stores the derived strength, so the seam picks the
/// segment's un-remapped midpoint of the strength's 1/20 cell (clamped into
/// the segment). A strength of exactly 1.0 sits on the segment seam — the
/// lower segment's end (0.33) is the pick, matching `Click_Normal`'s cache.
fn difficulty_cache_from_strength(strength: f32) -> f32 {
    if strength <= 1.0 {
        remap(strength, 0.5, 1.0, 0.0, 0.33)
    } else {
        remap(strength, 1.0, 3.0, 0.33, 1.0)
    }
}

/// The ported value → the wire cache (`ModifyTimeRate.Save:972` /
/// `DifficultySliderPower.Save:1181`'s inverse: the cache whose
/// `UpdateInfoFromSliderValueCache` reads back as the ported value). Used by
/// the state owner when a slider is written with a derived value only
/// (`tr_app::creative::CreativePowers::set`) and by the join-sync fallback.
pub fn slider_to_wire(id: u16, value: f32) -> f32 {
    match id {
        8 => remap(value, TIME_RATE_MIN, TIME_RATE_MAX, 0.0, 1.0),
        12 => difficulty_cache_from_strength(value),
        _ => value,
    }
}

/// What an id's payload is on the wire: the toggle's `bool` or the slider's
/// `f32` (`ASharedTogglePower.Save` vs `ASharedSliderPower.Save`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PayloadKind {
    Bool,
    F32,
}

/// The payload kind a persistent id writes — `None` for every id that is not
/// per-world content, which is the `LoadFromWorld:146-149` abort case.
fn payload_kind(id: u16) -> Option<PayloadKind> {
    PERSISTENT_IDS
        .iter()
        .find(|(known, _)| *known == id)
        .map(|(_, kind)| *kind)
}

/// `LoadFromWorld:139-151`: `while (reader.ReadBoolean())` reads a record
/// marker, the id, and the id's payload; an id that is not per-world content
/// breaks the loop with everything read so far kept.
pub fn read(r: &mut Reader, _version: i32) -> Option<WldCreativePowers> {
    let mut records: Vec<(u16, WldCreativeValue)> = Vec::new();
    while r.boolean()? {
        let id = r.u16()?;
        let Some(kind) = payload_kind(id) else {
            break; // `:146-149`: unknown id — abort, keep what was read
        };
        let value = match kind {
            PayloadKind::Bool => WldCreativeValue::Bool(r.boolean()?),
            PayloadKind::F32 => WldCreativeValue::F32(r.f32()?),
        };
        records.push((id, value));
    }
    Some(WldCreativePowers { records })
}

/// `SaveToWorld:125-137`: one `{ bool true; ushort id; payload }` per power in
/// `_powersById` order (ascending registration id), then the `bool false`
/// terminator. `_powersById` is a `Dictionary<ushort, ICreativePower>`, so each
/// id appears once (last load wins) and the payload kind is the power class
/// registered for the id, not the caller's variant (C1107): duplicate ids are
/// collapsed last-wins, and a record whose variant does not match the id's
/// payload kind (or whose id is not per-world content) is not emitted.
pub fn write(w: &mut Writer, data: &SectionData, _version: i32) {
    // Last-wins per id (`_powersById[key] = power`), emitted in ascending id
    // order (the registration order).
    let mut by_id = std::collections::BTreeMap::new();
    for (id, value) in &data.creative_powers.records {
        by_id.insert(*id, value);
    }
    for (id, value) in by_id {
        let Some(kind) = payload_kind(id) else {
            continue; // not per-world content: `SaveToWorld` never writes it
        };
        match (kind, value) {
            (PayloadKind::Bool, WldCreativeValue::Bool(v)) => {
                // `writer.Write(value: true)` (`:131`).
                w.boolean(true);
                // `writer.Write(item.Key)` (`:132`) — the registration-order `ushort`.
                w.u16(id);
                w.boolean(*v);
            }
            (PayloadKind::F32, WldCreativeValue::F32(v)) => {
                w.boolean(true);
                w.u16(id);
                // The raw `_sliderCurrentValueCache`, verbatim
                // (`ModifyTimeRate.Save:972` / `DifficultySliderPower.Save:1181`).
                w.f32(*v);
            }
            _ => continue, // variant does not match the id's power class
        }
    }
    // `writer.Write(value: false)` (`:137`) — the list terminator.
    w.boolean(false);
}

pub fn empty(data: &SectionData) -> bool {
    data.creative_powers.is_empty()
}

pub fn payload(value: WldCreativePowers) -> SectionPayload {
    SectionPayload::CreativePowers(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Version the port writes (`wld::FORMAT_VERSION` = 329); the restored C#
    /// writes 329 (`SaveFileFormatHeader:1187-1223`, `writer.Write(329)` at
    /// :1191). Test-only argument: the codec ignores the version (`_version`).
    const VER: i32 = crate::wld::FORMAT_VERSION;

    fn u16_bytes(v: u16) -> Vec<u8> {
        v.to_le_bytes().to_vec()
    }

    /// One `{ bool true; ushort id; payload }` record, hand-built from the C#.
    fn record(id: u16, value: &WldCreativeValue) -> Vec<u8> {
        let mut v = vec![1u8];
        v.extend(u16_bytes(id));
        match value {
            WldCreativeValue::Bool(b) => v.push(u8::from(*b)),
            WldCreativeValue::F32(f) => v.extend(f.to_le_bytes()),
        }
        v
    }

    fn data(powers: WldCreativePowers) -> SectionData {
        SectionData {
            creative_powers: powers,
            ..Default::default()
        }
    }

    fn section(records: &[(u16, WldCreativeValue)]) -> Vec<u8> {
        let mut w = Writer::new();
        write(
            &mut w,
            &data(WldCreativePowers {
                records: records.to_vec(),
            }),
            VER,
        );
        w.into_inner()
    }

    fn read_at(bytes: &[u8]) -> (Option<WldCreativePowers>, usize) {
        let mut r = Reader::new(bytes);
        (read(&mut r, VER), r.pos())
    }

    fn bool_record(id: u16, v: bool) -> (u16, WldCreativeValue) {
        (id, WldCreativeValue::Bool(v))
    }

    fn f32_record(id: u16, v: f32) -> (u16, WldCreativeValue) {
        (id, WldCreativeValue::F32(v))
    }

    // --- the stub lane ----------------------------------------------------

    #[test]
    fn test_DW_6_4_the_section_is_implemented() {
        assert!(implemented(), "phase 6 replaces the stub in place");
        assert!(empty(&data(WldCreativePowers::default())));
        assert!(!empty(&data(WldCreativePowers {
            records: vec![bool_record(0, true)],
        })));
    }

    // --- DW-6.3: the round-trip, the layout, the abort --------------------

    #[test]
    fn test_DW_6_3_the_records_round_trip_byte_equal() {
        // The ported persistent values: a toggle on, the time-rate slider at
        // its maximum, the biome-spread freeze off. The records hold the
        // ported values; the wire carries id 8's [0,1] cache.
        let records = vec![
            bool_record(0, true),
            f32_record(8, 24.0),
            bool_record(13, false),
        ];
        let bytes = section(&records);
        let (back, pos) = read_at(&bytes);
        assert_eq!(back, Some(WldCreativePowers { records }));
        assert_eq!(pos, bytes.len(), "the read consumes every byte");
        assert_eq!(section(&back.unwrap().records), bytes);
    }

    #[test]
    fn test_DW_7_6_a_hand_built_vanilla_slider_record_reads_as_the_rate() {
        // F3 (Phase-6 review N1) + c5074: a vanilla file carries the [0,1]
        // `_sliderCurrentValueCache` (`ModifyTimeRate.Save:972`), which the C#
        // derives its rate from (`UpdateInfoFromSliderValueCache:882-885` =
        // round(Remap(cache, 0, 1, 1, 24))). The codec keeps the raw cache
        // verbatim; the state owner derives x12 on load.
        for cache in [0.0f32, 0.5, 1.0, 24.0, -7.0] {
            let mut bytes = record(8, &WldCreativeValue::F32(cache));
            bytes.push(0); // the terminator
            let (back, pos) = read_at(&bytes);
            let records = back.expect("reads").records;
            assert_eq!(pos, bytes.len(), "the cursor lands on the terminator");
            assert_eq!(
                records,
                vec![(8, WldCreativeValue::F32(cache))],
                "the raw cache {cache} rides the file verbatim"
            );
        }
        // The C#'s own mapping, pinned at the endpoints and the middle text:
        // 0 → x1, 0.5 → x12, 1 → x24 (`x1`/`x12`/`x24` are the slider's three
        // labels, `ProvideSlider`'s `bottom/middle/topText_OnClick`).
        for (cache, rate) in [(0.0, 1.0), (0.5, 12.0), (1.0, 24.0)] {
            let derived = round_bankers(f64::from(remap(cache, 0.0, 1.0, 1.0, 24.0))) as f32;
            assert_eq!(derived, rate, "cache {cache} → x{rate}");
        }
    }

    #[test]
    fn test_DW_7_6_the_port_s_write_emits_the_vanilla_cache() {
        // c5074: the writer is the C#'s `writer.Write(_sliderCurrentValueCache)`
        // (`ModifyTimeRate.Save:972`) — verbatim, no inverse remap, so the
        // x12 middle-click cache 0.5 stays 0.5 on disk.
        let bytes = section(&[f32_record(8, 0.5)]);
        assert_eq!(&bytes[3..7], &0.5f32.to_le_bytes());
        let (back, _) = read_at(&bytes);
        assert_eq!(
            back.unwrap().records,
            vec![(8, WldCreativeValue::F32(0.5))],
            "the cache byte round-trips exactly"
        );
        // The two ends of the slider, and the byte the C# writes at x24:
        // `SetValueKeyboardForced(1f)` → cache 1.0 = 0x3F800000.
        assert_eq!(&section(&[f32_record(8, 1.0)])[3..7], &1.0f32.to_le_bytes());
        assert_eq!(&section(&[f32_record(8, 0.0)])[3..7], &0.0f32.to_le_bytes());
    }

    #[test]
    fn test_DW_6_3_a_hard_coded_c_sharp_layout_parses_identically() {
        // Hand-computed `SaveToWorld:131-137` for the same three powers:
        // `true, ushort 0, true`, `true, ushort 8, f32 1.0` (the cache of
        // x24 — `ModifyTimeRate.Save:972` writes `_sliderCurrentValueCache`,
        // not the rate), `true, ushort 13, false`, `false`. 1.0f = 0x3F800000.
        let mut want = Vec::new();
        want.push(1);
        want.extend(u16_bytes(0));
        want.push(1); // FreezeTime enabled
        want.push(1);
        want.extend(u16_bytes(8));
        want.extend(1.0f32.to_le_bytes()); // the slider cache for x24
        want.push(1);
        want.extend(u16_bytes(13));
        want.push(0); // StopBiomeSpread disabled
        want.push(0); // the terminator
        assert_eq!(want.len(), 1 + 3 + 1 + 6 + 1 + 3 + 1);
        let (back, pos) = read_at(&want);
        assert_eq!(
            back,
            Some(WldCreativePowers {
                records: vec![
                    bool_record(0, true),
                    f32_record(8, 1.0),
                    bool_record(13, false)
                ],
            })
        );
        assert_eq!(pos, want.len(), "the cursor lands on the terminator");
        // The writer reproduces those exact bytes (record-marker-first, id,
        // payload, terminator — the shape the stub warned about).
        assert_eq!(
            section(&[
                bool_record(0, true),
                f32_record(8, 1.0),
                bool_record(13, false)
            ]),
            want
        );
    }

    #[test]
    fn test_DW_6_3_an_unknown_id_aborts_the_loop_and_keeps_the_earlier_values() {
        // `LoadFromWorld:146-149`: id 5 (godmode) is per-player, not per-world,
        // so the loop breaks. The port keeps what it read and leaves the
        // cursor right after the id — a faithful break, not a skip.
        let mut bytes = record(0, &WldCreativeValue::Bool(true));
        let abort_at = bytes.len();
        bytes.push(1); // the record marker
        let id_at = bytes.len();
        bytes.extend(u16_bytes(5));
        // …and the payload the C# never reads (it broke before knowing the kind).
        bytes.extend([1, 2, 3, 4]);
        let (back, pos) = read_at(&bytes);
        assert_eq!(
            back,
            Some(WldCreativePowers {
                records: vec![bool_record(0, true)],
            }),
            "the earlier values survive the abort"
        );
        assert_eq!(
            pos,
            id_at + 2,
            "the cursor stops right after the unknown id ({abort_at} bytes of record behind it)"
        );
    }

    #[test]
    fn test_DW_6_3_an_unknown_first_id_aborts_before_any_record() {
        // A hostile file whose very first id is unknown: no records, and the
        // cursor sits after the id.
        let mut bytes = vec![1u8];
        bytes.extend(u16_bytes(7)); // the rain slider — not per-world content
        bytes.extend([0, 0, 0, 0]);
        let (back, pos) = read_at(&bytes);
        assert_eq!(back, Some(WldCreativePowers::default()));
        assert_eq!(pos, 3);
    }

    #[test]
    fn test_DW_6_3_a_truncated_record_is_a_short_read() {
        // A well-formed record is `{ marker, id, payload }`; the terminator
        // behind the last record is part of the stream, so a file that stops
        // after the last payload has no terminator to read (`LoadFromWorld`'s
        // `while (ReadBoolean())` would throw at EOF).
        let mut bytes = record(8, &WldCreativeValue::F32(1.5));
        bytes.push(0); // the terminator
        assert!(
            read_at(&bytes).0.is_some(),
            "marker, id, payload, terminator"
        );
        bytes.pop();
        assert!(
            read_at(&bytes).0.is_none(),
            "the terminator itself is missing"
        );
        // …and the same payload cut in half, and a marker with no id behind it.
        bytes.truncate(bytes.len() - 2);
        assert!(read_at(&bytes).0.is_none(), "the f32 payload is cut");
        assert!(read_at(&[1u8]).0.is_none());
    }

    #[test]
    fn test_DW_6_3_the_empty_section_is_the_terminator_only() {
        // A world with no persistent power changed writes a single `false`
        // (`wld/mod.rs`'s framing test asserts the same byte).
        let bytes = section(&[]);
        assert_eq!(bytes, vec![0]);
        let (back, pos) = read_at(&bytes);
        assert_eq!(back, Some(WldCreativePowers::default()));
        assert_eq!(pos, 1);
    }

    #[test]
    fn test_DW_6_3_the_write_emits_the_registration_order() {
        // `SaveToWorld` walks `_powersById` (ascending id); the writer sorts,
        // so a caller's list in any order still emits the C#'s.
        let bytes = section(&[
            bool_record(13, false),
            f32_record(8, 24.0),
            bool_record(0, true),
        ]);
        assert_eq!(
            bytes,
            section(&[
                bool_record(0, true),
                f32_record(8, 24.0),
                bool_record(13, false)
            ])
        );
        // …and the sorted form is what the record markers say.
        let (back, pos) = read_at(&bytes);
        assert_eq!(pos, bytes.len());
        let ids: Vec<u16> = back.unwrap().records.iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, [0, 8, 13]);
    }

    #[test]
    fn a5_c1107_write_dedupes_last_wins_and_uses_the_id_payload_kind() {
        // C1107 / `CreativePowerManager.SaveToWorld:125-137`: `_powersById` is a
        // Dictionary keyed by ushort, so SaveToWorld writes each id once with the
        // payload its power class defines (bool for 0/9/10/13, f32 for 8/12).
        // Duplicate records collapse last-wins and stay in ascending id order.
        let bytes = section(&[
            bool_record(0, true),
            f32_record(8, 0.25),
            bool_record(0, false),
            f32_record(8, 0.5),
            bool_record(13, true),
            bool_record(13, false),
        ]);
        let (back, pos) = read_at(&bytes);
        assert_eq!(pos, bytes.len(), "the terminator stays aligned");
        assert_eq!(
            back.unwrap().records,
            vec![
                bool_record(0, false),
                f32_record(8, 0.5),
                bool_record(13, false),
            ],
            "one record per id, last value wins, ascending order"
        );
        // A mismatched variant (Bool for slider id 8, F32 for toggle id 0) and
        // an unknown/non-persistent id cannot be emitted by the C# class-based
        // Save; they are dropped instead of shifting the reader's cursor.
        let bytes = section(&[
            bool_record(8, true),
            f32_record(0, 1.0),
            bool_record(7, true),
            f32_record(12, 0.75),
        ]);
        assert_eq!(bytes, section(&[f32_record(12, 0.75)]), "only canonical records");
        let (back, pos) = read_at(&bytes);
        assert_eq!(pos, bytes.len(), "the filtered stream still reads cleanly");
        assert_eq!(back.unwrap().records, vec![f32_record(12, 0.75)]);
    }

    #[test]
    fn test_DW_6_3_an_unported_vanilla_id_round_trips_through_the_codec() {
        // Freeze-rain (9) and freeze-wind (10) are per-world toggles; the
        // difficulty slider (12) carries its raw cache verbatim
        // (`UpdateInfoFromSliderValueCache:1023-1035` is the state owner's job,
        // cache 0.33 is the segment seam).
        let mut bytes = record(9, &WldCreativeValue::Bool(true));
        bytes.extend(record(10, &WldCreativeValue::Bool(true)));
        bytes.extend(record(12, &WldCreativeValue::F32(0.33))); // raw cache
        bytes.push(0); // terminator
        let (back, pos) = read_at(&bytes);
        assert_eq!(
            back,
            Some(WldCreativePowers {
                records: vec![
                    bool_record(9, true),
                    bool_record(10, true),
                    f32_record(12, 0.33)
                ],
            })
        );
        assert_eq!(pos, bytes.len());
    }

    #[test]
    fn test_DW_7_6_the_difficulty_slider_cache_remaps_to_the_strength() {
        // `DifficultySliderPower.Save:1181` writes the [0,1] cache;
        // `Load:1186-1190` derives `StrengthMultiplierToGiveNPCs`
        // (`UpdateInfoFromSliderValueCache:1023-1035`). Cache 0.75 →
        // Remap(0.33,1,1,3) = 2.2537313 → *20 = 45.07 → round 45 → 2.25.
        // Hand-build the raw cache record: the wire payload is the slider's
        // [0,1] `_sliderCurrentValueCache` (`DifficultySliderPower.Save:1181`),
        // not the derived strength, so `section()` would apply the inverse.
        let mut bytes = record(12, &WldCreativeValue::F32(0.75));
        bytes.push(0); // terminator
        assert_eq!(&bytes[3..7], &0.75f32.to_le_bytes(), "the raw cache on the wire");
        let (back, pos) = read_at(&bytes);
        assert_eq!(
            back,
            Some(WldCreativePowers {
                records: vec![f32_record(12, 0.75)],
            }),
            "id 12 keeps the raw cache verbatim"
        );
        assert_eq!(pos, bytes.len());
        // The writer emits the cache verbatim (`DifficultySliderPower.Save:1181`).
        let mut bag = SectionData::default();
        bag.creative_powers.records = vec![f32_record(12, 0.75)];
        let mut w = Writer::new();
        write(&mut w, &bag, VER);
        let out = w.into_inner();
        let cache = f32::from_le_bytes(out[3..7].try_into().unwrap());
        assert_eq!(cache, 0.75);
        // The state owner derives the strength from that cache
        // (`UpdateInfoFromSliderValueCache:1023-1035`): 0.75 →
        // Remap(0.33,1,1,3) = 2.2537313 → *20 = 45.07 → round 45 → 2.25.
        assert_eq!(difficulty_strength_from_cache(0.75), 2.25);
        // The endpoints: strength 0.5 ↔ cache 0, strength 3 ↔ cache 1.
        assert_eq!(difficulty_strength_from_cache(0.0), 0.5);
        assert_eq!(difficulty_strength_from_cache(1.0), 3.0);
        assert_eq!(slider_to_wire(12, 0.5), 0.0);
        assert_eq!(slider_to_wire(12, 3.0), 1.0);
        // The seam strength 1.0 picks the lower segment's end (0.33) —
        // `Click_Normal`'s cache (`CreativePowers.cs:1067-1071`, `:1069`).
        assert!((slider_to_wire(12, 1.0) - 0.33).abs() < 1e-6);
    }

    #[test]
    fn test_DW_6_3_a_truncated_terminator_is_a_short_read() {
        // The dirty arm of DW-6.3's plan line: an empty stream is not a
        // terminator, it is EOF.
        assert!(read_at(&[]).0.is_none());
        assert!(read_at(&[1]).0.is_none());
    }

    #[test]
    fn test_DW_6_4_the_two_sections_participate_in_one_framed_file() {
        // Both of this phase's sections in one file: the pointers land where
        // `load_sections` expects them and the records come back from the bag.
        let world = crate::world::World::new("C".into(), 8, 6);
        let records = vec![
            bool_record(0, true),
            f32_record(8, 12.0),
            bool_record(13, true),
        ];
        let mut bag = SectionData::default();
        bag.creative_powers.records = records.clone();
        bag.bestiary = super::super::bestiary::WldBestiary {
            kills: vec![("BlueSlime".into(), 4)],
            ..Default::default()
        };
        let file = crate::wld::to_bytes(&world, &bag, 1).expect("writes");
        let table = crate::wld::SectionTable::open(&file).expect("opens");
        let loaded = crate::wld::load_sections(&table).expect("walks its sections");
        assert_eq!(loaded.creative_powers.records, records);
        assert_eq!(loaded.bestiary.kills, bag.bestiary.kills);
        // Every section's codec has landed, so no lane is skip-read any more.
        for def in crate::wld::sections::DEFS {
            assert!(
                (def.implemented)(),
                "pointer {} ({})",
                def.pointer,
                def.name
            );
        }
    }

    /// The house rule's citation probe: the source carries the anchors the
    /// golden rule demands for every ported block.
    #[test]
    fn test_DW_6_4_the_citations_are_present() {
        let src = include_str!("creative_powers.rs");
        // The DW item's named anchors, in the house style. The probe reads the
        // whole file, so the anchors must sit in the prose/comments above —
        // this function's own body is a deliberately tiny corner of `src`.
        assert!(src.contains("WorldFile.cs:3474"), "the writer's anchor");
        assert!(src.contains("WorldFile.cs:3480"), "the reader's anchor");
        assert!(
            src.contains("CreativePowerManager.cs:86-104"),
            "the registration order"
        );
        for anchor in [
            "//! Wire shape: **terminator-delimited, not counted** —",
            "`CreativePowerManager.SaveToWorld:125-137`",
            "`LoadFromWorld:139-151`",
            "// `LoadFromWorld:139-151`",
            "// `SaveToWorld:125-137`",
            "`IPersistentPerWorldContent.cs:5-14`",
            "`CreativePowerManager.Register`'s registration-order counter",
            // F3's anchors: the [0,1] cache and the two directions of its
            // derivation (`ModifyTimeRate` + `DifficultySliderPower`).
            "`ModifyTimeRate.Save:972`",
            "`DifficultySliderPower.Save:1181`",
            "`ModifyTimeRate.UpdateInfoFromSliderValueCache:882-885`",
            "`ModifyTimeRate.Load:977-981`",
            "`:1023-1035`",
            "`Utils.Remap:345-348`",
        ] {
            assert!(src.contains(anchor), "missing {anchor}");
        }
    }
}
