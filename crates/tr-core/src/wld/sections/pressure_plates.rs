//! Section 8 (pointer 7): weighted pressure plates —
//! `WorldFile.cs:3421` (`SaveWeightedPressurePlates`) /
//! `WorldFile.cs:3435` (`LoadWeightedPressurePlates`).
//!
//! Wire shape: `i32 count`, then per pressed plate **only `i32 X, i32 Y`** —
//! the pressure arrays never persist (`WorldFile.cs:3439-3444` rebuilds a fresh
//! `bool[255]` per plate), so the section is a point list.
//!
//! The store is `World.pressure_plates`: the pressed points in the order the
//! port holds them — appended on press, removed by `retain` on release — so a
//! re-press lands at the tail. That is not always the C# writer's order: C#
//! serializes `PressurePlateHelper.PressurePlatesPressed`
//! (`SaveWeightedPressurePlates:3425-3430`), a `Dictionary<Point, bool[]>`
//! (`PressurePlateHelper.cs:11`), whose `Remove` (`PressurePlateHelper.cs:150`)
//! frees the entry's slot for reuse by the next insert (`:124`); after
//! press A, B -> release A -> press C the C# enumerates C, B while the port
//! emits B, C. Reproducing that slot order needs the live press/release store
//! in `tr-core/src/wiring.rs`, not this section (documented deviation, c3213).
//! The load half below only replaces `World.pressure_plates`; the app loader
//! calls it (`tr-app/src/app/mod.rs:8416-8419`), and the wiring's live pressed
//! set (`Wiring::plate_is_pressed`) is not populated there yet (c3214).
//!
//! **Save-side contract:** `write` reads [`SectionData`] (the frozen
//! `SAVE_DEFS` closure), so the caller materializes the bag with
//! [`from_world`] before invoking `wld::to_bytes`/`wld::save`.

use super::{SectionData, SectionPayload};
use crate::binio::{Reader, Writer};
use crate::world::World;

/// One pressed plate: just its tile position (`WorldFile.cs:3428-3429`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WldPressurePlate {
    pub x: i32,
    pub y: i32,
}

pub fn implemented() -> bool {
    true
}

/// `LoadWeightedPressurePlates:3435-3445`: `Reset()` (the caller's fresh
/// store replaces any earlier one — see [`apply_loaded`]) and
/// `NeedsFirstUpdate = true` are load-time state the port has no system for,
/// so this half is the count and the points.
///
/// A repeated point is refused: the C#'s `PressurePlatesPressed.Add` would
/// throw `ArgumentException` on the duplicate key (`:3443`), so a stream
/// carrying one is not a stream the vanilla reader finishes.
pub fn read(r: &mut Reader, _version: i32) -> Option<Vec<WldPressurePlate>> {
    // `for (int i = 0; i < num; i++)` (`:3440`) — a negative count is an empty
    // range, not an error; the C# loop simply runs zero times.
    let count = r.i32()?;
    let mut plates: Vec<WldPressurePlate> = Vec::new();
    // `PressurePlatesPressed.Add` is a dictionary insert — an O(1) hash probe that
    // throws on a repeated key (`WorldFile.cs:3443`) — so the duplicate check is a
    // set lookup, not a scan of the ordered output.
    let mut seen: std::collections::HashSet<(i32, i32)> = std::collections::HashSet::new();
    for _ in 0..count {
        let plate = WldPressurePlate {
            x: r.i32()?,
            y: r.i32()?,
        };
        if !seen.insert((plate.x, plate.y)) {
            return None;
        }
        plates.push(plate);
    }
    Some(plates)
}

/// `SaveWeightedPressurePlates:3421-3433` — the write half. The C# writer
/// iterates the dictionary under `EntityCreationLock` and writes every key's
/// `X` then `Y`.
pub fn write(w: &mut Writer, data: &SectionData, _version: i32) {
    // `writer.Write(PressurePlateHelper.PressurePlatesPressed.Count)` (`:3425`).
    w.i32(data.pressure_plates.len() as i32);
    for plate in &data.pressure_plates {
        // `writer.Write(item.Key.X)` / `.Y` (`:3428-3429`).
        w.i32(plate.x);
        w.i32(plate.y);
    }
}

/// `LoadWeightedPressurePlates:3435-3445`'s store half: `Reset()` followed by
/// one `Add(key, new bool[255])` per record. The pressure arrays (`bool[255]`
/// per-plate player weights) are runtime state the port does not carry (the
/// mechanic itself is a follow-up), so the store is the points alone and the
/// replace is the whole of `Reset()`. The C# writes the one
/// `PressurePlateHelper.PressurePlatesPressed` dictionary (`WorldFile.cs:3443`)
/// that `TileDrawing` case 428 reads
/// (`PressurePlateHelper.PressurePlatesPressed.ContainsKey(...)`,
/// `TileDrawing.cs:5713-5718`); here `apply_loaded` has no `Wiring` handle, so
/// this only fills the serialized store and cannot seed
/// `Wiring::plate_is_pressed` (c3214).
pub fn apply_loaded(world: &mut World, records: &[WldPressurePlate]) {
    world.pressure_plates = records.to_vec();
}

/// `SaveWeightedPressurePlates:3421-3433`'s input: the live store, in the
/// port's append/`retain` order (see the module docs for the remove+add
/// enumeration-order deviation from the C# `Dictionary`).
pub fn from_world(world: &World) -> Vec<WldPressurePlate> {
    world.pressure_plates.clone()
}

pub fn empty(data: &SectionData) -> bool {
    data.pressure_plates.is_empty()
}

pub fn payload(value: Vec<WldPressurePlate>) -> SectionPayload {
    SectionPayload::PressurePlates(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Format version the current 1.4.6.2 C# writes: `SaveFileFormatHeader`
    /// (`WorldFile.cs:1187-1191`) ends with `writer.Write(329);` (line 1174 is
    /// `SaveChests(writer),` inside `SaveWorld_Version2`). Matches
    /// `wld::FORMAT_VERSION` (`wld/mod.rs:29`, also 329; the old 326 was
    /// 1.4.5.8).
    const VER: i32 = 329;

    fn plate(x: i32, y: i32) -> WldPressurePlate {
        WldPressurePlate { x, y }
    }

    fn data(plates: Vec<WldPressurePlate>) -> SectionData {
        SectionData {
            pressure_plates: plates,
            ..Default::default()
        }
    }

    fn section(plates: &[WldPressurePlate]) -> Vec<u8> {
        let mut w = Writer::new();
        write(&mut w, &data(plates.to_vec()), VER);
        w.into_inner()
    }

    fn read_at(bytes: &[u8]) -> (Option<Vec<WldPressurePlate>>, usize) {
        let mut r = Reader::new(bytes);
        (read(&mut r, VER), r.pos())
    }

    // --- the stub lane ----------------------------------------------------

    #[test]
    fn test_DW_5_5_the_section_is_implemented() {
        assert!(implemented(), "phase 5 replaces the stub in place");
        assert!(empty(&data(Vec::new())));
        assert!(!empty(&data(vec![plate(1, 1)])));
    }

    // --- DW-5.2: the round-trip -------------------------------------------

    #[test]
    fn test_DW_5_2_the_section_round_trips_byte_equal() {
        let plates = vec![plate(10, 20), plate(300, 2), plate(-5, -5)];
        let bytes = section(&plates);
        let (read_back, pos) = read_at(&bytes);
        assert_eq!(read_back.as_ref(), Some(&plates), "the struct survives");
        assert_eq!(pos, bytes.len(), "the read consumes every byte");
    }

    #[test]
    fn test_DW_5_2_the_hand_computed_points_match_the_c_sharp_layout() {
        // Hand-computed `SaveWeightedPressurePlates:3428-3429`: count 2 then
        // the two points, x before y, nothing else.
        let want = [
            &2i32.to_le_bytes()[..],
            &10i32.to_le_bytes()[..],
            &20i32.to_le_bytes()[..],
            &30i32.to_le_bytes()[..],
            &40i32.to_le_bytes()[..],
        ]
        .concat();
        assert_eq!(section(&[plate(10, 20), plate(30, 40)]), want);
        // Each point is 8 bytes: the pressure arrays never persist.
        assert_eq!(section(&[plate(0, 0)]).len(), 12);
    }

    #[test]
    fn test_DW_5_2_the_empty_section_is_the_count_only() {
        // `writer.Write(0)` — the empty encoding the whole file relies on.
        assert_eq!(section(&[]), 0i32.to_le_bytes().to_vec());
        assert_eq!(read_at(&0i32.to_le_bytes()).0, Some(Vec::new()));
    }

    #[test]
    fn test_DW_5_2_the_store_is_the_points_alone() {
        // The load half is a replace: whatever the world held is gone, and the
        // store carries no pressure state (the arrays are rebuilt on load, and
        // nothing here allocates 255 bools per plate).
        let mut world = World::new("t".into(), 16, 16);
        world.pressure_plates = vec![plate(1, 1)];
        apply_loaded(&mut world, &[plate(4, 5), plate(6, 7)]);
        assert_eq!(world.pressure_plates, vec![plate(4, 5), plate(6, 7)]);
        apply_loaded(&mut world, &[]);
        assert!(world.pressure_plates.is_empty());
        assert_eq!(from_world(&world), Vec::new());
    }

    // --- the defensive arms -----------------------------------------------

    #[test]
    fn a_duplicate_point_is_refused() {
        // `PressurePlatesPressed.Add` throws on an existing key (`:3443`), so
        // the reader refuses rather than silently dropping the second point.
        let bytes = [
            &2i32.to_le_bytes()[..],
            &1i32.to_le_bytes()[..],
            &2i32.to_le_bytes()[..],
            &1i32.to_le_bytes()[..],
            &2i32.to_le_bytes()[..],
        ]
        .concat();
        assert!(read_at(&bytes).0.is_none());
    }

    #[test]
    fn a_negative_count_is_an_empty_section() {
        // `for (int i = 0; i < num; i++)` (`:3440`) runs zero times for num < 0:
        // the section reads clean and the world loads with no pressed plates.
        let (plates, pos) = read_at(&(-1i32).to_le_bytes());
        assert_eq!(plates, Some(Vec::new()));
        assert_eq!(pos, 4, "only the count was consumed");
    }

    #[test]
    fn a_truncated_point_is_refused() {
        let bytes = [&1i32.to_le_bytes()[..], &1i32.to_le_bytes()[..]].concat();
        assert!(read_at(&bytes).0.is_none(), "y is missing");
    }

    #[test]
    fn a_hostile_count_does_not_allocate() {
        // 2^31-1 points at 8 bytes each: the first short read refuses, and the
        // empty `Vec::new` never reserves anything.
        assert!(read_at(&i32::MAX.to_le_bytes()).0.is_none());
    }

    /// The house rule's citation probe.
    #[test]
    fn test_DW_5_5_the_citations_are_present() {
        let src = include_str!("pressure_plates.rs");
        assert!(src.contains("WorldFile.cs:3421"), "the writer's anchor");
        assert!(src.contains("WorldFile.cs:3435"), "the reader's anchor");
        for anchor in [
            "// `SaveWeightedPressurePlates:3421-3433`",
            "// `LoadWeightedPressurePlates:3435-3445`",
        ] {
            assert!(src.contains(anchor), "missing {anchor}");
        }
        // c3215: the 1.4.6.2 format-version anchor (assembled so the probe
        // cannot match this test's own source line).
        assert!(
            src.contains(concat!("WorldFile.cs:", "1187-1191")),
            "the format-version anchor"
        );
    }

    /// c3215: `SaveFileFormatHeader` (`WorldFile.cs` lines 1187-1191) writes
    /// 329; the port's `wld::FORMAT_VERSION` (`wld/mod.rs:29`) is 329 too.
    #[test]
    fn c3215_the_test_version_is_the_1462_format_version() {
        assert_eq!(VER, 329);
        assert_eq!(VER, crate::wld::FORMAT_VERSION);
    }

    /// c3213: the store is a `Vec` maintained by `wiring.rs` (`press_plate`
    /// pushes, `wiring.rs:796-800`; `release_plate` retains, `:812`), so a
    /// release-then-re-press of an earlier point keeps the surviving entry
    /// first and appends the new one. The C# `Dictionary<Point, bool[]>`
    /// (`PressurePlateHelper.cs:11`) frees the removed slot (`Remove`, `:150`)
    /// for the next insert (`:124`) and would enumerate the re-pressed point
    /// first. `write` emits the stored order verbatim
    /// (`SaveWeightedPressurePlates:3425-3430`); the divergence is documented
    /// in the module docs.
    #[test]
    fn c3213_the_store_keeps_append_order_after_release_and_repress() {
        let mut store = vec![plate(1, 1), plate(2, 2)];
        store.retain(|p| p.x != 1 || p.y != 1);
        store.push(plate(3, 3));
        let bytes = section(&store);
        let (round_trip, pos) = read_at(&bytes);
        assert_eq!(round_trip, Some(vec![plate(2, 2), plate(3, 3)]));
        assert_eq!(pos, bytes.len());
    }

    /// c3214: `LoadWeightedPressurePlates` adds every saved point to the one
    /// live `PressurePlatesPressed` dictionary (`WorldFile.cs:3443`) that
    /// `TileDrawing.cs:5715` reads; the port's live set is
    /// `Wiring::pressure_plates_pressed` (`wiring.rs:346`), which
    /// `apply_loaded` cannot reach (no `Wiring` handle). The loaded points
    /// therefore only reach `World.pressure_plates` and `plate_is_pressed`
    /// stays false until the load glue seeds the wiring set (cross-file).
    #[test]
    fn c3214_apply_loaded_does_not_seed_the_live_pressed_set() {
        let mut world = World::new("t".into(), 16, 16);
        apply_loaded(&mut world, &[plate(4, 5)]);
        let wiring = crate::wiring::Wiring::new();
        assert!(!wiring.plate_is_pressed(4, 5));
        assert_eq!(world.pressure_plates, vec![plate(4, 5)]);
    }
}
