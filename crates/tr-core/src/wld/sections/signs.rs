//! Section 5 (pointer 4): signs — `WorldFile.cs:1704` (`SaveSigns`) /
//! `WorldFile.cs:2862` (`LoadSigns`).
//!
//! Wire shape: `i16 count` of the placed signs, then per sign **`string text,
//! i32 x, i32 y`** — the text comes before the position
//! (`WorldFile.cs:1721-1723`), over `Main.sign[0..31999]` filtered
//! `text != null`.
//!
//! The store is `World.signs`: a sparse slot array `Vec<Option<WldSign>>`
//! mirroring `Main.sign[0..31999]` (`Sign.cs:5`) — index = the C# array slot,
//! `None` = the C# null slot. Trailing nulls are trimmed (a slot past the
//! vector's end is null), holes below the last occupied slot are preserved.
//! The slot id is stable: `Sign.KillSign` (`Sign.cs:13-22`) and
//! `Sign.TextSign`'s dead-tile arm (`:63-68`) null the slot IN PLACE and
//! `Sign.ReadSign` (`:36-58`) claims the FIRST null slot in `0..32000`; the
//! slot index is the wire/save identity (`MessageBuffer.cs:2439-2481`). The
//! two halves below are the section's load fix-ups and save filter; they read
//! and write `World` directly, which is why this section needs no app-level
//! glue.
//!
//! **Save-side contract:** `write` reads [`SectionData`] (the frozen
//! `SAVE_DEFS` closure), so the caller materializes the bag with
//! [`from_world`] before invoking `wld::to_bytes`/`wld::save` — a world whose
//! signs were loaded from a `.wld` must not save an empty section.
//!
//! The file is untrusted input: a count above `Sign.maxSigns`, a sign whose
//! text prefix overruns, or any short read is refused rather than trusted,
//! and no record pre-allocates from a hostile length. A negative count is
//! **not** refused: the C# `for (i = 0; i < num; i++)` runs zero times for
//! it (`WorldFile.cs:2866`), i.e. "no signs", and the load continues.

use super::{SectionData, SectionPayload};
use crate::binio::{Reader, Writer};
use crate::world::World;

/// `Sign.maxSigns` (`Sign.cs:5`): the length of the `Main.sign[]` array
/// `SaveSigns`/`LoadSigns` count and walk. A file carrying more signs than
/// slots is not a vanilla file (`LoadSigns:2884` would throw
/// `IndexOutOfRangeException`).
pub const MAX_SIGNS: i16 = 32_000;

/// One sign record: `(string text, i32 x, i32 y)` — text first
/// (`WorldFile.cs:1721-1723`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WldSign {
    pub text: String,
    pub x: i32,
    pub y: i32,
}

/// `Main.tileSign` (`Main.cs:10367-10370`): the tile kinds a sign text may sit
/// on (55 Sign, 85 Tombstones, 425 Announcement Box, 573 Tattered Wood Sign).
/// Hand-transcribed exactly as `chest.rs:65-67`'s
/// `is_tile_container` — the set is not in the generated tables.
fn is_sign_tile(kind: u16) -> bool {
    matches!(kind, 55 | 85 | 425 | 573)
}

pub fn implemented() -> bool {
    true
}

/// `LoadSigns:2862-2884`: the count, then each record's text and position.
/// The per-record tile check and the duplicate/tail passes need the world and
/// live in [`apply_loaded`].
pub fn read(r: &mut Reader, _version: i32) -> Option<Vec<WldSign>> {
    let count = r.i16()?;
    if count > MAX_SIGNS {
        return None; // `Main.sign[i]` has 32 000 slots (`LoadSigns:2884`)
    }
    // A negative count is "no signs": `for (i = 0; i < num; i++)`
    // (`WorldFile.cs:2866`) runs zero times, then the tail pass nulls every
    // slot — the port's empty store.
    let mut signs: Vec<WldSign> = Vec::new();
    for _ in 0..count {
        signs.push(WldSign {
            text: r.cs_string_lossy()?,
            x: r.i32()?,
            y: r.i32()?,
        });
    }
    Some(signs)
}

/// `SaveSigns:1704-1726` — the write half only. The C# writer walks
/// `Main.sign` in slot order and emits the non-null signs, which is what the
/// caller's `from_world` list holds (the dense store order — the recorded
/// deviation after a delete+add, see `docs/ANALYSIS.md` "Signs and plates").
/// The count is clamped to `MAX_SIGNS` (the C# fixed array can never exceed
/// it), so an oversized pub store cannot wrap the `i16` count negative.
pub fn write(w: &mut Writer, data: &SectionData, _version: i32) {
    let n = data.signs.len().min(MAX_SIGNS as usize);
    // `writer.Write(num)` (`WorldFile.cs:1715`) — the counted survivors.
    w.i16(n as i16);
    for sign in &data.signs[..n] {
        // `writer.Write(sign.text)` (`WorldFile.cs:1721`).
        w.cs_string(&sign.text);
        w.i32(sign.x);
        w.i32(sign.y);
    }
}

/// `Main.sign[slot]` (`Sign.cs:5`): the occupied record at a slot, `None` for
/// a null slot or an index past the store.
pub fn get(slots: &[Option<WldSign>], slot: usize) -> Option<&WldSign> {
    slots.get(slot).and_then(|s| s.as_ref())
}

/// Mutable twin of [`get`].
pub fn get_mut(slots: &mut [Option<WldSign>], slot: usize) -> Option<&mut WldSign> {
    slots.get_mut(slot).and_then(|s| s.as_mut())
}

/// `Sign.ReadSign`'s first scan (`Sign.cs:37-44`): the lowest slot holding the
/// record at `(x, y)`.
pub fn find_slot(slots: &[Option<WldSign>], x: i32, y: i32) -> Option<usize> {
    slots
        .iter()
        .position(|s| s.as_ref().is_some_and(|s| s.x == x && s.y == y))
}

/// `Sign.ReadSign`'s create slot (`Sign.cs:46-58`): the FIRST null slot in
/// `0..32000`, or `None` when the array is full. The caller fills the slot it
/// returns (it is left `None` here; appending keeps the no-trailing-null
/// invariant).
pub fn alloc_slot(slots: &mut Vec<Option<WldSign>>) -> Option<usize> {
    if let Some(i) = slots.iter().position(|s| s.is_none()) {
        return Some(i);
    }
    if slots.len() >= MAX_SIGNS as usize {
        return None;
    }
    slots.push(None);
    Some(slots.len() - 1)
}

/// Drop trailing null slots: in C# every slot past the last record is null
/// (`LoadSigns:2902-2905`), so trimming is the same observable state.
pub fn trim(slots: &mut Vec<Option<WldSign>>) {
    while slots.last().is_some_and(|s| s.is_none()) {
        slots.pop();
    }
}

/// `Sign.KillSign` (`Sign.cs:13-22`): null EVERY slot at `(x, y)` in place —
/// the slot index never shifts.
pub fn kill_at(slots: &mut Vec<Option<WldSign>>, x: i32, y: i32) {
    for s in slots.iter_mut() {
        if s.as_ref().is_some_and(|s| s.x == x && s.y == y) {
            *s = None;
        }
    }
    trim(slots);
}

/// Write a record at a fixed slot (`Main.sign[slot] = ...`), zero-filling the
/// gaps with null slots.
pub fn set_slot(slots: &mut Vec<Option<WldSign>>, slot: usize, sign: WldSign) {
    if slot >= MAX_SIGNS as usize {
        return;
    }
    if slots.len() <= slot {
        slots.resize_with(slot + 1, || None);
    }
    slots[slot] = Some(sign);
}

/// `LoadSigns:2866-2905`: the section's load fix-ups against the live world.
/// Three passes, mirroring the C# one for one:
/// 1. a record survives only if the tile at its position is active and is a
///    sign tile (`LoadSigns:2873`, `tile.active() && Main.tileSign[tile.type]`);
/// 2. the survivors are walked in slot order and a later sign on an already
///    seen position is nulled (`LoadSigns:2887-2901` — the first wins);
/// 3. the tail past the last record is cleared (`LoadSigns:2902-2905`).
/// The C# writes record `i` into `Main.sign[i]` (a dropped record leaves a
/// NULL HOLE at its index), so the store is rebuilt slot-for-slot and trimmed.
pub fn apply_loaded(world: &mut World, records: &[WldSign]) {
    let n = records.len().min(MAX_SIGNS as usize);
    let mut kept: Vec<Option<WldSign>> = Vec::with_capacity(n);
    let mut seen: Vec<(i32, i32)> = Vec::new();
    for sign in &records[..n] {
        // `Tile tile = Main.tile[num2, num3]` (`LoadSigns:2871`): a position
        // outside the world has no tile, so it drops like a removed one. The
        // C# would throw (IndexOutOfRangeException / NullReferenceException)
        // and fail the load (`loadFailed`); this is the recorded hardening
        // deviation — see `docs/ANALYSIS.md` "Signs and plates".
        let Some(tile) = world.tile(sign.x, sign.y) else {
            kept.push(None);
            continue;
        };
        if !tile.active() || !is_sign_tile(tile.kind) {
            kept.push(None);
            continue; // `sign = null` (`LoadSigns:2882`)
        }
        if seen.contains(&(sign.x, sign.y)) {
            kept.push(None);
            continue; // `Main.sign[j] = null` (`LoadSigns:2894`)
        }
        seen.push((sign.x, sign.y));
        kept.push(Some(sign.clone()));
    }
    trim(&mut kept);
    world.signs = kept;
}

/// `SaveSigns:1706-1719`'s filter over the live store: every stored sign is a
/// non-null `Sign` whose text is a string (an empty text still rides the file
/// — `Sign.ReadSign` creates signs with `text = ""`, `Sign.cs:52`). The store
/// is a slot array, so this emits the occupied slots in slot order
/// (`Main.sign[0..31999]` walk).
pub fn from_world(world: &World) -> Vec<WldSign> {
    world.signs.iter().flatten().cloned().collect()
}

pub fn empty(data: &SectionData) -> bool {
    data.signs.is_empty()
}

pub fn payload(value: Vec<WldSign>) -> SectionPayload {
    SectionPayload::Signs(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::{Tile, FLAG_ACTIVE};

    /// Format version the current C# writes (`SaveFileFormatHeader:1187-1191`).
    const VER: i32 = 329;

    /// A `.NET`-style string: 7-bit length prefix + UTF-8 payload (the
    /// production encoder — a hand-rolled single-byte prefix mis-encodes
    /// any 128+ byte text, `a15-sec05-6`).
    fn cs_string(s: &str) -> Vec<u8> {
        let mut w = Writer::new();
        w.cs_string(s);
        w.into_inner()
    }

    fn sign(text: &str, x: i32, y: i32) -> WldSign {
        WldSign {
            text: text.into(),
            x,
            y,
        }
    }

    fn data(signs: Vec<WldSign>) -> SectionData {
        SectionData {
            signs,
            ..Default::default()
        }
    }

    fn section(signs: &[WldSign]) -> Vec<u8> {
        let mut w = Writer::new();
        write(&mut w, &data(signs.to_vec()), VER);
        w.into_inner()
    }

    fn read_at(bytes: &[u8]) -> (Option<Vec<WldSign>>, usize) {
        let mut r = Reader::new(bytes);
        (read(&mut r, VER), r.pos())
    }

    /// A world with a tile at (x, y): sign kind 55 when `sign_tile`, plain
    /// rock (kind 0) otherwise.
    fn world_with(x: i32, y: i32, sign_tile: bool) -> World {
        let mut w = World::new("t".into(), 32, 32);
        let i = w.index(x, y);
        w.tiles[i] = Tile {
            kind: if sign_tile { 55 } else { 0 },
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        w
    }

    // --- the stub lane ----------------------------------------------------

    #[test]
    fn test_DW_5_5_the_section_is_implemented() {
        assert!(implemented(), "phase 5 replaces the stub in place");
        assert!(empty(&data(Vec::new())));
        assert!(!empty(&data(vec![sign("hi", 1, 1)])));
    }

    // --- DW-5.1: the round-trip and the load fix-ups ----------------------

    #[test]
    fn test_DW_5_1_the_section_round_trips_byte_equal() {
        let signs = vec![sign("Entering the caves", 12, 30), sign("", 4, 4)];
        let bytes = section(&signs);
        // `i16 count` + per record `(string, i32, i32)`.
        assert_eq!(bytes[..2], 2i16.to_le_bytes());
        let (read_back, pos) = read_at(&bytes);
        assert_eq!(read_back.as_ref(), Some(&signs), "the struct survives");
        assert_eq!(pos, bytes.len(), "the read consumes every byte");
    }

    #[test]
    fn test_DW_5_1_the_hand_computed_record_bytes() {
        // Hand-computed `SaveSigns:1715-1723`: count 2, then the two records
        // with the text before the position.
        let want = [
            &2i16.to_le_bytes()[..],
            &cs_string("hi")[..],
            &7i32.to_le_bytes()[..],
            &9i32.to_le_bytes()[..],
            &cs_string("")[..],
            &1i32.to_le_bytes()[..],
            &2i32.to_le_bytes()[..],
        ]
        .concat();
        assert_eq!(section(&[sign("hi", 7, 9), sign("", 1, 2)]), want);
        // The record's field order is the one thing the stub warned about:
        // text first, so the two i32s behind it are x and y in that order.
        let fresh = section(&[sign("hi", 7, 9)]);
        let text_len = fresh[2] as usize;
        assert_eq!(&fresh[3 + text_len..], &[7, 0, 0, 0, 9, 0, 0, 0]);
    }

    #[test]
    fn test_DW_5_1_a_sign_on_a_non_sign_tile_is_dropped_on_load() {
        // `LoadSigns:2873`: only an active sign tile keeps its record.
        let mut world = world_with(5, 5, false);
        apply_loaded(&mut world, &[sign("x", 5, 5)]);
        assert!(world.signs.is_empty(), "a rock tile holds no sign text");
        let mut world = world_with(5, 5, true);
        apply_loaded(&mut world, &[sign("x", 5, 5)]);
        assert_eq!(world.signs.len(), 1, "the sign tile keeps it");
    }

    #[test]
    fn test_DW_5_1_a_sign_whose_tile_was_removed_is_dropped_on_load() {
        // An inactive tile of the right kind is still no anchor
        // (`tile.active() && Main.tileSign[tile.type]` — both must hold).
        let mut world = world_with(6, 6, true);
        let i = world.index(6, 6);
        world.tiles[i].flags &= !FLAG_ACTIVE;
        apply_loaded(&mut world, &[sign("x", 6, 6)]);
        assert!(world.signs.is_empty());
    }

    #[test]
    fn test_DW_5_1_a_later_duplicate_position_is_nulled() {
        // `LoadSigns:2887-2901`: the ascending walk keeps the first sign on a
        // position and nulls the later ones.
        let mut world = world_with(3, 3, true);
        apply_loaded(
            &mut world,
            &[
                sign("first", 3, 3),
                sign("second", 3, 3),
                sign("third", 3, 3),
                sign("", 9, 9),
            ],
        );
        assert_eq!(
            world.signs,
            vec![Some(sign("first", 3, 3))],
            "the first record on a position wins; (9,9) is not a sign tile"
        );
    }

    #[test]
    fn test_DW_5_1_the_duplicate_walk_keeps_distinct_positions() {
        // Two records on different positions both survive; the third is a
        // repeat of the first.
        let mut world = World::new("t".into(), 32, 32);
        for (x, y) in [(3, 3), (4, 3)] {
            let i = world.index(x, y);
            world.tiles[i] = Tile {
                kind: 55,
                ..Default::default()
            };
            world.tiles[i].flags |= FLAG_ACTIVE;
        }
        apply_loaded(
            &mut world,
            &[
                sign("first", 3, 3),
                sign("second", 4, 3),
                sign("third", 3, 3),
            ],
        );
        assert_eq!(
            world.signs,
            vec![Some(sign("first", 3, 3)), Some(sign("second", 4, 3))],
            "the first record on a position wins"
        );
    }

    #[test]
    fn test_DW_5_1_the_tail_is_cleared_and_the_store_replaced() {
        // `LoadSigns:2902-2905` nulls every slot past the record count, so a
        // store already holding signs is replaced, not merged.
        let mut world = world_with(3, 3, true);
        let i = world.index(20, 20);
        world.tiles[i] = Tile {
            kind: 55,
            ..Default::default()
        };
        world.tiles[i].flags |= FLAG_ACTIVE;
        world.signs = vec![Some(sign("stale", 20, 20))];
        apply_loaded(&mut world, &[sign("fresh", 3, 3)]);
        assert_eq!(world.signs, vec![Some(sign("fresh", 3, 3))]);
    }

    #[test]
    fn test_DW_5_1_the_store_survives_a_whole_wld_round_trip() {
        // The registry flip end to end: the section bytes land back in the bag
        // through `load_sections`' end-offset check.
        let mut world = World::new("S".into(), 8, 6);
        let i = world.index(2, 2);
        world.tiles[i] = Tile {
            kind: 55,
            ..Default::default()
        };
        world.tiles[i].flags |= FLAG_ACTIVE;
        apply_loaded(&mut world, &[sign("hello", 2, 2)]);
        let file = crate::wld::to_bytes(&world, &data(from_world(&world)), 1).expect("writes");
        let table = crate::wld::SectionTable::open(&file).expect("opens");
        let loaded = crate::wld::load_sections(&table).expect("walks its sections");
        assert_eq!(loaded.signs, vec![sign("hello", 2, 2)]);
        // …and the same store writes back out again unchanged. The revision
        // rides the 20-byte metadata, so both writes take the same one to keep
        // the comparison on the sections.
        let file2 = crate::wld::to_bytes(&world, &data(loaded.signs), 1).expect("writes");
        assert_eq!(file, file2, "the round-trip is byte-stable");
    }

    // --- the defensive arms -----------------------------------------------

    #[test]
    fn a_sign_count_past_the_array_is_refused() {
        // `Main.sign[i]` has 32 000 slots; a count past it is not a vanilla
        // file (`LoadSigns:2884` would index past the array).
        let mut bytes = 32_001i16.to_le_bytes().to_vec();
        bytes.extend_from_slice(&vec![0u8; 32_001 * 8]);
        assert!(read_at(&bytes).0.is_none());
        // A negative count is "no signs", NOT a refusal: the C# loop is
        // `for (i = 0; i < num; i++)` (`WorldFile.cs:2866`), so it runs zero
        // times and the load continues (c1135 B3). The port returns the empty
        // store the whole-store tail replace would leave.
        assert_eq!(read_at(&(-1i16).to_le_bytes()).0, Some(Vec::new()));
    }

    #[test]
    fn a_truncated_record_is_refused() {
        let mut bytes = 1i16.to_le_bytes().to_vec();
        bytes.extend_from_slice(&cs_string("half"));
        assert!(read_at(&bytes).0.is_none(), "the position is missing");
    }

    #[test]
    fn a_hostile_string_prefix_does_not_allocate() {
        // A 5-byte 7-bit length prefix asks for ~2^28 bytes; the read must
        // refuse (and must not pre-allocate) inside a 5-byte buffer.
        let mut bytes = 1i16.to_le_bytes().to_vec();
        bytes.extend_from_slice(&[0xff, 0xff, 0xff, 0xff, 0x7f]);
        assert!(read_at(&bytes).0.is_none());
    }

    #[test]
    fn a_sign_outside_the_world_is_dropped_on_load() {
        // `Main.tile[num2, num3]` throws out of bounds in the C# (the load
        // fails via `loadFailed`); the port's tile probe drops the record
        // instead — the recorded hardening deviation in `docs/ANALYSIS.md`
        // ("Signs and plates", audit4 c29836/c29838/c29839).
        let mut world = World::new("t".into(), 8, 8);
        apply_loaded(&mut world, &[sign("far", -5, 3), sign("far", 3, 99)]);
        assert!(world.signs.is_empty());
    }

    #[test]
    fn a_store_past_the_array_is_clamped_to_max_signs() {
        // `Main.sign` has 32 000 slots (`Sign.cs:5`), so the C# count can
        // never exceed it. The pub store has no cap: `write` clamps the count
        // instead of wrapping the `i16` negative (c29835).
        let signs = vec![sign("", 1, 2); MAX_SIGNS as usize + 1];
        let bytes = section(&signs);
        assert_eq!(bytes[..2], MAX_SIGNS.to_le_bytes());
        let (read_back, pos) = read_at(&bytes);
        assert_eq!(read_back.map(|v| v.len()), Some(MAX_SIGNS as usize));
        assert_eq!(pos, bytes.len());
    }

    #[test]
    fn a_null_hole_from_a_dropped_record_keeps_its_slot_on_load() {
        // `LoadSigns:2866-2884` writes record `i` into `Main.sign[i]`: a
        // dropped record leaves a NULL HOLE, later records keep their index.
        let mut world = world_with(3, 3, true);
        apply_loaded(&mut world, &[sign("dropped", 9, 9), sign("kept", 3, 3)]);
        assert_eq!(world.signs, vec![None, Some(sign("kept", 3, 3))]);
        assert_eq!(find_slot(&world.signs, 3, 3), Some(1), "slot 1 survives");
    }

    #[test]
    fn the_store_keeps_stable_slots_after_delete_and_add() {
        // C# `Main.sign` slots stay stable (`KillSign` nulls in place,
        // `ReadSign` reuses the lowest null slot): A,B,C -> delete B ->
        // create D -> D claims slot 1, C stays slot 2, the writer emits
        // A,D,C in slot order (audit4 c21259/c21260).
        let mut world = World::new("t".into(), 8, 8);
        world.signs = vec![
            Some(sign("A", 1, 1)),
            Some(sign("B", 2, 1)),
            Some(sign("C", 3, 1)),
        ];
        kill_at(&mut world.signs, 2, 1); // Sign.KillSign nulls slot 1 in place
        assert_eq!(world.signs, vec![Some(sign("A", 1, 1)), None, Some(sign("C", 3, 1))]);
        let slot = alloc_slot(&mut world.signs).expect("a free slot");
        assert_eq!(slot, 1, "Sign.ReadSign reuses the first null slot");
        world.signs[slot] = Some(sign("D", 4, 1));
        assert_eq!(from_world(&world), vec![
            sign("A", 1, 1),
            sign("D", 4, 1),
            sign("C", 3, 1),
        ]);
        assert_eq!(find_slot(&world.signs, 3, 1), Some(2), "C never shifted");
    }

    #[test]
    fn an_empty_text_sign_still_rides_the_file() {
        // `Sign.ReadSign` creates signs with `text = ""` (`Sign.cs:52`) and
        // `SaveSigns` filters on `text != null`, so an empty text is written
        // and read back.
        let (read_back, pos) = read_at(&section(&[sign("", 1, 2)]));
        assert_eq!(read_back, Some(vec![sign("", 1, 2)]));
        assert_eq!(pos, 2 + 1 + 8);
    }

    #[test]
    fn a_long_sign_text_uses_the_seven_bit_length_prefix() {
        // `BinaryWriter.Write(string)` is a 7-bit encoded length (`binio`),
        // so 130 bytes needs TWO prefix bytes (0x82 0x01) — the hand-rolled
        // single-byte helper encoded `0x82` alone and desynced the reader.
        let text = "x".repeat(130);
        let bytes = section(&[sign(&text, 1, 2)]);
        assert_eq!(&bytes[..2], &[1, 0], "the count");
        assert_eq!(&bytes[2..4], &[0x82, 0x01], "130 = 0x82 0x01");
        let (back, inst) = read_at(&bytes);
        assert_eq!(back.unwrap()[0].text, text);
        assert_eq!(inst, bytes.len(), "the cursor lands past the text");
    }

    /// The house rule's citation probe: the source carries the anchors the
    /// golden rule demands for every ported block.
    #[test]
    fn test_DW_5_5_the_citations_are_present() {
        let src = include_str!("signs.rs");
        // The DW item's named anchors, in the house style.
        assert!(src.contains("WorldFile.cs:1704"), "the writer's anchor");
        assert!(src.contains("WorldFile.cs:2862"), "the reader's anchor");
        for anchor in [
            "// `LoadSigns:2862-2884`",
            "// `SaveSigns:1704-1726`",
            "// `LoadSigns:2866-2905`",
            "// `LoadSigns:2887-2901`",
            "// `SaveSigns:1706-1719`'s filter",
            "// `Main.tileSign` (`Main.cs:10367-10370`)",
        ] {
            assert!(src.contains(anchor), "missing {anchor}");
        }
    }
}
