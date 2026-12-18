//! Section 4 (pointer 3): chests — `WorldFile.SaveChests:1632` (write) /
//! `WorldFile.LoadChests:2754` (read).
//!
//! Wire shape: `i16 count` of survivors, then per chest `(i32 x, i32 y,
//! string name, i32 maxItems)` (the `maxItems` field from version 294; older
//! files carry one shared slot-count `i16` before the loop), then per slot a
//! bare `i16 0` for air or a banned item, else `i16 stack` followed — only
//! when the stack is positive — by `(i32 type, u8 prefix)`.
//!
//! **Save-side contract:** `write` reads [`SectionData`], so the caller
//! materializes the bag from the app store with the tr-app `chest` module
//! (`crates/tr-app/src/chest.rs`: `chest::to_wld`) before invoking
//! `wld::to_bytes`/`wld::save`, and runs the anchor pre-pass
//! (`chest::destroy_invalid_anchors`) first — a world whose chests were loaded
//! from a `.wld` must not save an empty section.
//!
//! The file is untrusted input: nothing here pre-allocates from a hostile
//! count, a record count above [`MAX_CHESTS`] or a negative `maxItems` is
//! refused rather than trusted (a negative chest count reads as zero chests,
//! as the C# loop does), and every arm mirrors a C# branch so a crafted
//! stream cannot desynchronise the cursor.

use super::{SectionData, SectionPayload};
use crate::binio::{Reader, Writer};

/// `Chest.DefaultMaxItems` (`Chest.cs:58`): the per-chest slot count a chest
/// carries until the file says otherwise.
pub const DEFAULT_MAX_ITEMS: i32 = 40;
/// `Chest.AbsoluteMaxItemsWeCanEverReachInAChestForNow` (`Chest.cs:60`): the
/// vanilla ceiling on a `Resize` (`Chest.cs:114-126`). The reader accepts any
/// non-negative `maxItems` (the C# `Array.Resize` only refuses a negative
/// size); this is simply the size vanilla itself never exceeds.
pub const ABSOLUTE_MAX_ITEMS: i32 = 200;
/// `ItemID.Count` (`ItemID.cs:13936`): `Item.SetDefaults` folds any id at or
/// past this bound to type 0 (`Item.cs:40861-40864`).
pub const ITEM_COUNT: i32 = 6196;
/// `Main.maxChests` (`Main.cs:1116`) — the array `SaveChests`/`LoadChests`
/// index; a file claiming more chests than slots is not a vanilla file
/// (the C# would throw `IndexOutOfRangeException`).
pub const MAX_CHESTS: i16 = 8000;

/// One slot's wire form (`SaveChests:1681-1699`): an air or banned slot is the
/// bare `i16 0`; a stored item writes `stack` then, only when it is positive,
/// `(type, prefix)`. A negative stack is the legacy read path's shape
/// (`LoadChests:2797-2802`) and is clamped to 1 on write, exactly as the C#
/// mutates its `item.stack` (`SaveChests:1689-1692`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WldChestSlot {
    pub stack: i16,
    pub kind: i32,
    pub prefix: u8,
}

/// One chest record: the `(x, y, name, maxItems)` head plus its slots
/// (`SaveChests:1669-1699`). `max_items` is [`DEFAULT_MAX_ITEMS`] for the
/// pre-294 shape, which carries no per-chest field.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WldChest {
    pub x: i32,
    pub y: i32,
    pub name: String,
    pub max_items: i32,
    pub slots: Vec<WldChestSlot>,
}

pub fn implemented() -> bool {
    true
}

pub fn payload(value: Vec<WldChest>) -> SectionPayload {
    SectionPayload::Chests(value)
}

/// `LoadChests:2754-2814`. Every value the C# reads lands in the wire struct;
/// the static item-type materialisation (`item.netDefaults` — the negative-id
/// switch and the `>= ItemID.Count` fold) runs in [`read_slot`]; the remaining
/// item-level fix-ups (`Chest.FixLoadedData`, `Item.FixAgainstExploit`, the
/// `Prefix(byte)` RNG re-roll) and the duplicate/tail/dresser passes need the
/// app's registry and tiles and live in the tr-app `chest` module
/// (`crates/tr-app/src/chest.rs`) — see `chest::from_wld` /
/// `fix_dresser_chests`.
pub fn read(r: &mut Reader, version: i32) -> Option<Vec<WldChest>> {
    let count = r.i16()?;
    // `Main.chest[i]` has 8000 slots (`LoadChests:2767`), so a larger count
    // indexes out of the array. A negative count is *not* refused: the C#
    // `for (i = 0; i < num; i++)` (`:2763`) runs zero iterations and the tail
    // removal (`:2831-2834`) leaves the chest table empty.
    if count > MAX_CHESTS {
        return None;
    }
    // Pre-294 files carry the shared slot count before the loop
    // (`LoadChests:2757-2760`); every later file's per-chest count replaces it
    // (`num2 = num3`, `:2773`). A negative shared count is *not* refused
    // either: C# reads it unchecked and `if (num2 < chest.maxItems)` (`:2777`)
    // makes both loops run zero times, so every chest loads with its 40
    // default empty slots (`Chest.Resize` never runs).
    let mut shared = DEFAULT_MAX_ITEMS;
    if version < 294 {
        shared = r.i16()?.into();
    }
    let mut chests: Vec<WldChest> = Vec::new();
    for _ in 0..count {
        chests.push(read_chest(r, version, &mut shared)?);
    }
    Some(chests)
}

/// One record (`LoadChests:2762-2813`): the head, the `Resize` and the slot
/// records. `shared` is the file's slot count — per-chest from 294 on, the
/// loop-wide one below it — and the read/skip split below follows it.
fn read_chest(r: &mut Reader, version: i32, shared: &mut i32) -> Option<WldChest> {
    let x = r.i32()?;
    let y = r.i32()?;
    let name = r.cs_string_lossy()?;
    // `chest.Resize(num3)` (`LoadChests:2770-2772`). The pre-294 shape carries
    // no per-chest field, so the chest keeps `CreateWorldChest`'s default
    // (`Chest.cs:187-196`) and the shared count alone drives the read below.
    let max_items = if version >= 294 {
        let n = r.i32()?;
        // `Chest.Resize(n)` (`Chest.cs:114-126`) accepts any non-negative size
        // (`Array.Resize`); only a negative size is impossible.
        if n < 0 {
            return None;
        }
        // `num2 = num3` (`LoadChests:2773`): the split below then works off the
        // per-chest count, so a modern file always reads exactly `maxItems`
        // records.
        *shared = n;
        n
    } else {
        DEFAULT_MAX_ITEMS
    };
    // `LoadChests:2777-2786`: the file's slot count may be below the chest's
    // size (`num4` records read) or above it (`num5` skipped).
    let (read_n, skip_n) = if *shared < max_items {
        (*shared, 0)
    } else {
        (max_items, *shared - max_items)
    };
    // A foreign `maxItems` may exceed the vanilla ceiling, so cap the
    // pre-allocation at the default and let the loop grow only for records
    // the stream actually carries.
    let mut slots: Vec<WldChestSlot> =
        Vec::with_capacity(read_n.clamp(0, DEFAULT_MAX_ITEMS) as usize);
    for _ in 0..read_n {
        slots.push(read_slot(r)?);
    }
    // `LoadChests:2805-2813`: the surplus is consumed without storing.
    for _ in 0..skip_n {
        let stack = r.i16()?;
        if stack > 0 {
            r.i32()?;
            r.u8()?;
        }
    }
    Some(WldChest {
        x,
        y,
        name,
        max_items,
        slots,
    })
}

/// `Item.netDefaults(reader.ReadInt32())` (`WorldFile.cs:2793`/`:2799`,
/// `Item.cs:1206-1362`): the negative legacy-id switch is non-linear —
/// `-1..=-18` map 3521..3504, `-19..=-24` map 3764..3769, `-25..=-48` map
/// 3503..3480 (the same table `tile_entities::net_defaults_kind` carries).
/// Any other negative matches no case and stays the fresh default type 0; a
/// non-negative id at or past `ItemID.Count` is folded to 0 by `SetDefaults`
/// (`Item.cs:40861-40864`).
fn net_defaults_kind(kind: i32) -> i32 {
    const NEGATIVE: [i32; 48] = [
        // -1 .. -18
        3521, 3520, 3519, 3518, 3517, 3516, 3515, 3514, 3513, 3512, 3511, 3510, 3509, 3508, 3507,
        3506, 3505, 3504, // -19 .. -24
        3764, 3765, 3766, 3767, 3768, 3769, // -25 .. -48
        3503, 3502, 3501, 3500, 3499, 3498, 3497, 3496, 3495, 3494, 3493, 3492, 3491, 3490, 3489,
        3488, 3487, 3486, 3485, 3484, 3483, 3482, 3481, 3480,
    ];
    if kind < 0 {
        let idx = -(kind as i64);
        if (1..=48).contains(&idx) {
            NEGATIVE[(idx - 1) as usize]
        } else {
            0
        }
    } else if kind >= ITEM_COUNT {
        0
    } else {
        kind
    }
}

/// `LoadChests:2787-2804`: a positive stack reads `(type, prefix)`; a negative
/// one is the legacy shape — the type and prefix are still there and the stack
/// becomes 1 (`item.stack = 1`). The type goes through `item.netDefaults`
/// (`:2793`/`:2799`) and the prefix through `item.Prefix(byte)` (`:2795`/
/// `:2800`): `SetDefaults` zeroes the prefix and a type-0 item cannot carry
/// one (`Item.cs:505-512`, `GetRollablePrefixes` is null for 0), so a type-0
/// slot stores `(stack, 0, 0)`. The stack/prefix exploit fix-ups and the
/// ineffective-prefix re-roll stay in the app `chest` module.
fn read_slot(r: &mut Reader) -> Option<WldChestSlot> {
    let stack = r.i16()?;
    if stack > 0 {
        let kind = net_defaults_kind(r.i32()?);
        let stored_prefix = r.u8()?;
        return Some(WldChestSlot {
            stack,
            kind,
            prefix: if kind == 0 { 0 } else { stored_prefix },
        });
    }
    if stack < 0 {
        let kind = net_defaults_kind(r.i32()?);
        let stored_prefix = r.u8()?;
        return Some(WldChestSlot {
            stack: 1,
            kind,
            prefix: if kind == 0 { 0 } else { stored_prefix },
        });
    }
    Some(WldChestSlot::default()) // bare `i16 0` — air (or a banned item)
}

/// `SaveChests:1669-1699` — the write half only. The pre-pass that destroys
/// chests with dead anchors (`SaveChests:1634-1667`) mutates the app store and
/// lives in the tr-app `chest` module (`crates/tr-app/src/chest.rs`:
/// `chest::destroy_invalid_anchors`); the caller runs it before
/// building [`SectionData`].
pub fn write(w: &mut Writer, data: &SectionData, _version: i32) {
    // The writer emits the current (`v326`) shape, as every other section's
    // write half does: the pre-294 shared-count form is a read-side concern.
    // `writer.Write(num)` (`SaveChests:1669`) — the survivors the pre-pass left.
    // Tombstones never reach here: `chest::to_wld` builds this list.
    w.i16(data.chests.len() as i16);
    for chest in &data.chests {
        w.i32(chest.x);
        w.i32(chest.y);
        w.cs_string(&chest.name);
        w.i32(chest.max_items);
        // `for (int l = 0; l < chest.maxItems; l++)` (`:1681`): the C# array is
        // `maxItems` long, so the section always carries exactly that many
        // records — a short wire list pads with air, or the reader could not
        // read the section back.
        for i in 0..chest.max_items.max(0) {
            let air = WldChestSlot::default();
            write_slot(w, chest.slots.get(i as usize).unwrap_or(&air));
        }
    }
}

/// `SaveChests:1681-1699`: an air slot (no stack and no stored item) writes the
/// bare `i16 0`; a negative stack is clamped to 1 first, and any positive
/// stack is followed by `(type, prefix)`.
fn write_slot(w: &mut Writer, slot: &WldChestSlot) {
    // `SaveChests:1684`: only a missing item OR any
    // `ItemsThatShouldNotBeInInventory[type]` writes the bare `i16 0` — there is
    // no `type == 0` term, so a stored slot keeps `stack` + `(type, prefix)`.
    if crate::wiring::ITEMS_THAT_SHOULD_NOT_BE_IN_INVENTORY.contains(&(slot.kind as u16)) {
        w.i16(0);
        return;
    }
    let stack = if slot.stack < 0 { 1 } else { slot.stack };
    w.i16(stack);
    if stack > 0 {
        w.i32(slot.kind);
        w.u8(slot.prefix);
    }
}

pub fn empty(data: &SectionData) -> bool {
    data.chests.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Format version the current C# writes (`SaveFileFormatHeader:1174`).
    const VER: i32 = 326;

    /// A `.NET`-style string: 7-bit length prefix + UTF-8 payload (the
    /// production encoder, `binio::Writer::cs_string`).
    fn cs_string(s: &str) -> Vec<u8> {
        let mut w = Writer::new();
        w.cs_string(s);
        w.into_inner()
    }

    fn slot(kind: i32, stack: i16, prefix: u8) -> WldChestSlot {
        WldChestSlot {
            stack,
            kind,
            prefix,
        }
    }

    fn chest(x: i32, y: i32, name: &str, max: i32, slots: Vec<WldChestSlot>) -> WldChest {
        WldChest {
            x,
            y,
            name: name.into(),
            max_items: max,
            slots,
        }
    }

    fn section(data: &SectionData) -> Vec<u8> {
        let mut w = Writer::new();
        write(&mut w, data, VER);
        w.into_inner()
    }

    fn data(chests: Vec<WldChest>) -> SectionData {
        SectionData {
            chests,
            ..Default::default()
        }
    }

    /// The empty encoding: the current form is `i16 0`; a pre-294 reader also
    /// consumes the shared slot count (`LoadChests:2757-2760`), which is the
    /// shape the P1 fixture's legacy files carry.
    #[test]
    fn the_empty_section_is_the_count_only() {
        assert_eq!(section(&data(Vec::new())), vec![0, 0]);
        assert_eq!(
            read(&mut Reader::new(&[0, 0, 0, 0]), 293),
            Some(Vec::new()),
            "the 4-byte legacy empty section reads"
        );
    }

    // --- DW-3.1 -----------------------------------------------------------

    #[test]
    fn test_DW_3_1_a_multi_chest_store_round_trips_byte_equal() {
        // Two chests: a full 40-slot one with an empty name, airs and a
        // prefixed item, and a non-40 chest with a named slot layout.
        let mut full = Vec::new();
        full.push(slot(9, 6, 0)); // wood
        full.push(EMPTYish());
        full.push(slot(619, 4, 1)); // prefixed
        full.push(slot(619, 4, 0)); // same kind, no prefix — a distinct slot
        full.resize(40, EMPTYish());
        let small = vec![slot(71, 99, 0), slot(72, 1, 0)];
        let store = data(vec![
            chest(10, 18, "", 40, full.clone()),
            chest(30, 40, "Loot", 2, small.clone()),
        ]);
        let bytes = section(&store);
        let mut r = Reader::new(&bytes);
        let back = read(&mut r, VER).expect("reads back");
        assert_eq!(r.pos(), bytes.len(), "the section is fully consumed");
        assert_eq!(
            back,
            vec![
                chest(10, 18, "", 40, full.clone()),
                chest(30, 40, "Loot", 2, small.clone())
            ],
            "every field of every record survives"
        );
        // The writer is a pure function of the decoded store: re-encoding the
        // read-back value reproduces the identical bytes (byte-equal both ways).
        let mut w = Writer::new();
        write(&mut w, &data(back), VER);
        assert_eq!(w.into_inner(), bytes, "re-encode is byte-equal");
    }

    #[test]
    fn test_DW_3_1_the_wire_bytes_are_hand_computed() {
        // Hand-computed from `SaveChests:1669-1699`: one chest at (10, 18)
        // named "" with 40 slots — slot 0 a prefixed 619×4, the rest air.
        let mut slots = vec![slot(619, 4, 1)];
        slots.resize(40, EMPTYish());
        let bytes = section(&data(vec![chest(10, 18, "", 40, slots)]));
        let mut want = Vec::new();
        want.extend_from_slice(&1i16.to_le_bytes()); // count
        want.extend_from_slice(&10i32.to_le_bytes()); // x
        want.extend_from_slice(&18i32.to_le_bytes()); // y
        want.extend(cs_string("")); // name (the empty string: one 0 byte)
        want.extend_from_slice(&40i32.to_le_bytes()); // maxItems
        want.extend_from_slice(&4i16.to_le_bytes()); // slot 0: stack
        want.extend_from_slice(&619i32.to_le_bytes()); // type
        want.push(1); // prefix
        want.extend_from_slice(&[0u8; 2 * 39]); // 39 air slots
        assert_eq!(bytes, want);
    }

    // --- DW-3.2: the hostile read paths ------------------------------------

    #[test]
    fn test_DW_3_2_the_legacy_shared_count_skips_the_surplus_byte_exact() {
        // A pre-294 file: one shared slot count of 50 for one chest of 40.
        // `LoadChests:2777-2813` reads 40 records and skips 10.
        let mut b = Vec::new();
        b.extend_from_slice(&1i16.to_le_bytes()); // chest count
        b.extend_from_slice(&50i16.to_le_bytes()); // the shared slot count
        b.extend_from_slice(&10i32.to_le_bytes());
        b.extend_from_slice(&18i32.to_le_bytes());
        b.extend(cs_string("Old"));
        // 40 stored slots + 10 air records to skip.
        for i in 0..50 {
            if i % 5 == 0 {
                b.extend_from_slice(&7i16.to_le_bytes());
                b.extend_from_slice(&9i32.to_le_bytes());
                b.push(0);
            } else {
                b.extend_from_slice(&0i16.to_le_bytes());
            }
        }
        let mut r = Reader::new(&b);
        let back = read(&mut r, 293).expect("a legacy file reads");
        assert_eq!(r.pos(), b.len(), "the surplus is consumed byte-exact");
        assert_eq!(
            back[0].max_items, 40,
            "the C# default carries the pre-294 shape"
        );
        assert_eq!(back[0].slots.len(), 40, "only the chest's size is stored");
        assert_eq!(back[0].slots[0].kind, 9);
        assert_eq!(back[0].slots[1].stack, 0, "the air slot is the bare 0");
    }

    #[test]
    fn test_DW_3_2_a_legacy_negative_stack_reads_as_one() {
        // `LoadChests:2797-2802`: the type and prefix are still written for a
        // negative stack, and the loaded stack is 1. (A pre-294 file, where
        // the shape is the legacy one: the shared count drives the loop.)
        let mut b = Vec::new();
        b.extend_from_slice(&1i16.to_le_bytes()); // chest count
        b.extend_from_slice(&2i16.to_le_bytes()); // the shared slot count
        b.extend_from_slice(&10i32.to_le_bytes());
        b.extend_from_slice(&18i32.to_le_bytes());
        b.extend(cs_string("Old"));
        b.extend_from_slice(&(-5i16).to_le_bytes()); // the legacy negative stack
        b.extend_from_slice(&9i32.to_le_bytes()); // the type is still there
        b.push(0); // and the prefix
        b.extend_from_slice(&0i16.to_le_bytes()); // one air slot
        let mut r = Reader::new(&b);
        let back = read(&mut r, 293).expect("reads");
        assert_eq!(
            back[0].max_items, 40,
            "the C# default carries the pre-294 shape"
        );
        assert_eq!(back[0].slots[0].stack, 1, "`item.stack = 1`");
        assert_eq!(back[0].slots[0].kind, 9);
        assert_eq!(r.pos(), b.len());
    }

    #[test]
    fn a_legacy_negative_shared_count_loads_default_chests() {
        // `LoadChests:2757-2760` reads the shared count unchecked; a negative
        // one makes both loops (`num4`/`num5`, `:2774-2812`) run zero times, so
        // the chest keeps its default size and LoadChests returns normally.
        let mut b = Vec::new();
        b.extend_from_slice(&1i16.to_le_bytes()); // chest count
        b.extend_from_slice(&(-3i16).to_le_bytes()); // the shared slot count
        b.extend_from_slice(&10i32.to_le_bytes());
        b.extend_from_slice(&18i32.to_le_bytes());
        b.extend(cs_string(""));
        let mut r = Reader::new(&b);
        let back = read(&mut r, 293).expect("a negative shared count is not refused");
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].max_items, DEFAULT_MAX_ITEMS);
        assert!(back[0].slots.is_empty());
        assert_eq!(r.pos(), b.len(), "nothing else is consumed");
    }

    #[test]
    fn test_DW_3_2_a_short_or_implausible_record_refuses() {
        // No pre-allocation from a hostile count: every malformed shape is a
        // clean `None`, never a panic (the section's untrusted entry).
        //
        // A maxItems above `ABSOLUTE_MAX_ITEMS` is NOT refused — `Chest.Resize`
        // (`Chest.cs:114-126`) is a plain `Array.Resize` with no ceiling — so a
        // fully backed 201-slot record loads intact.
        let mut b = Vec::new();
        b.extend_from_slice(&1i16.to_le_bytes());
        b.extend_from_slice(&10i32.to_le_bytes());
        b.extend_from_slice(&18i32.to_le_bytes());
        b.extend(cs_string(""));
        b.extend_from_slice(&(ABSOLUTE_MAX_ITEMS + 1).to_le_bytes()); // a maxItems past the vanilla default
        for _ in 0..=ABSOLUTE_MAX_ITEMS {
            b.extend_from_slice(&0i16.to_le_bytes()); // 201 air slots
        }
        let back = read(&mut Reader::new(&b), VER).expect("no ceiling: the record loads");
        assert_eq!(back[0].max_items, ABSOLUTE_MAX_ITEMS + 1);
        assert_eq!(back[0].slots.len() as i32, ABSOLUTE_MAX_ITEMS + 1);
        // The same maxItems the stream cannot back is a clean `None`.
        let short = &b[..b.len() - 1];
        assert!(
            read(&mut Reader::new(short), VER).is_none(),
            "a truncated maxItems record"
        );
        // A negative maxItems is impossible (`Array.Resize`), refused.
        let mut b = Vec::new();
        b.extend_from_slice(&1i16.to_le_bytes());
        b.extend_from_slice(&10i32.to_le_bytes());
        b.extend_from_slice(&18i32.to_le_bytes());
        b.extend(cs_string(""));
        b.extend_from_slice(&(-1i32).to_le_bytes()); // a negative maxItems
        assert!(read(&mut Reader::new(&b), VER).is_none());
        let mut b = Vec::new();
        b.extend_from_slice(&(MAX_CHESTS + 1).to_le_bytes()); // more chests than slots
        assert!(read(&mut Reader::new(&b), VER).is_none());
        assert!(
            read(&mut Reader::new(&[1, 0]), VER).is_none(),
            "a truncated record"
        );
    }

    // --- DW-3.3 -----------------------------------------------------------

    #[test]
    fn test_DW_3_3_a_negative_stack_writes_as_one() {
        // `SaveChests:1689-1692`: the mutation fires before the write, so the
        // file carries stack 1 *and* the type/prefix pair (1 > 0).
        let bytes = section(&data(vec![chest(10, 18, "", 40, vec![slot(9, -5, 3)])]));
        let mut want = Vec::new();
        want.extend_from_slice(&1i16.to_le_bytes());
        want.extend_from_slice(&10i32.to_le_bytes());
        want.extend_from_slice(&18i32.to_le_bytes());
        want.extend(cs_string(""));
        want.extend_from_slice(&40i32.to_le_bytes());
        want.extend_from_slice(&1i16.to_le_bytes()); // the clamped stack
        want.extend_from_slice(&9i32.to_le_bytes());
        want.push(3);
        want.extend_from_slice(&[0u8; 2 * 39]); // the 39 remaining air records
        assert_eq!(bytes, want);
    }

    #[test]
    fn a_stack_over_a_zero_type_survives_the_round_trip() {
        // `SaveChests:1684` gates only on `item == null` / the banned set, so a
        // stored slot whose type is 0 keeps `stack` + `(type, prefix)` instead
        // of collapsing to the bare `i16 0`.
        let store = data(vec![chest(1, 2, "", 1, vec![slot(0, 5, 0)])]);
        let bytes = section(&store);
        let back = read(&mut Reader::new(&bytes), VER).expect("reads back");
        assert_eq!(back[0].slots[0], slot(0, 5, 0));
    }

    /// c3201 (a20-106) — `SaveChests` (`WorldFile.cs:1684-1687`): `item ==
    /// null || ItemID.Sets.ItemsThatShouldNotBeInInventory[item.type]` writes
    /// the bare `(short)0` and `continue`s — the stack/type/prefix pair is
    /// never emitted for a banned slot (`ItemID.Sets.ItemsThatShouldNotBeInInventory`,
    /// the port's `crate::wiring::ITEMS_THAT_SHOULD_NOT_BE_IN_INVENTORY`). The
    /// write-side arm had no witness driving `write` with a banned kind.
    #[test]
    fn c3201_save_chests_writes_the_bare_zero_for_banned_items() {
        // Banned: 58 (Heart) and 6136; control: 9 (Wood) with a prefix.
        assert!(
            crate::wiring::ITEMS_THAT_SHOULD_NOT_BE_IN_INVENTORY.contains(&58),
            "58 is a C# ItemsThatShouldNotBeInInventory member"
        );
        assert!(
            crate::wiring::ITEMS_THAT_SHOULD_NOT_BE_IN_INVENTORY.contains(&6136),
            "6136 is a C# ItemsThatShouldNotBeInInventory member"
        );
        let store = data(vec![chest(
            10,
            18,
            "",
            4,
            vec![
                slot(58, 99, 0),
                slot(9, 6, 2),
                slot(6136, 5, 1),
                EMPTYish(),
            ],
        )]);
        let bytes = section(&store);
        let mut want = Vec::new();
        want.extend_from_slice(&1i16.to_le_bytes()); // count
        want.extend_from_slice(&10i32.to_le_bytes()); // x
        want.extend_from_slice(&18i32.to_le_bytes()); // y
        want.extend(cs_string("")); // name
        want.extend_from_slice(&4i32.to_le_bytes()); // maxItems
        want.extend_from_slice(&0i16.to_le_bytes()); // slot 0: banned 58 -> bare 0
        want.extend_from_slice(&6i16.to_le_bytes()); // slot 1: control stack
        want.extend_from_slice(&9i32.to_le_bytes()); // control type
        want.push(2); // control prefix
        want.extend_from_slice(&0i16.to_le_bytes()); // slot 2: banned 6136 -> bare 0
        want.extend_from_slice(&0i16.to_le_bytes()); // slot 3: air
        assert_eq!(bytes, want, "banned slots are the bare i16 0, not stack+item");
        let mut r = Reader::new(&bytes);
        let back = read(&mut r, VER).expect("reads back");
        assert_eq!(r.pos(), bytes.len(), "the section is fully consumed");
        assert_eq!(
            back[0].slots[0],
            WldChestSlot::default(),
            "banned 58 decodes as an air slot (never clamped to stack 1)"
        );
        assert_eq!(back[0].slots[1], slot(9, 6, 2), "the control slot survives");
        assert_eq!(
            back[0].slots[2],
            WldChestSlot::default(),
            "banned 6136 decodes as an air slot"
        );
    }

    /// c3200 (a20-103/a20-104, `WorldFile.cs:2791-2801`, `Item.cs:1206-1362`,
    /// `Item.cs:40861-40864`): the read materialises the item type like
    /// `item.netDefaults` — legacy negative ids -1..-48 map to their real
    /// items, a type at/past `ItemID.Count` (or an unmatched negative) folds
    /// to type 0 with the loaded stack kept, and a type-0 slot cannot carry a
    /// prefix (`Item.Prefix(byte)` returns false on `CanHavePrefixes`).
    #[test]
    fn c3200_chest_slot_types_materialize_like_net_defaults() {
        let mut b = Vec::new();
        b.extend_from_slice(&1i16.to_le_bytes()); // chest count
        b.extend_from_slice(&10i32.to_le_bytes());
        b.extend_from_slice(&18i32.to_le_bytes());
        b.extend(cs_string(""));
        b.extend_from_slice(&5i32.to_le_bytes()); // maxItems
        // slot 0: stack 5, type -1 -> 3521 (Gold Pickaxe)
        b.extend_from_slice(&5i16.to_le_bytes());
        b.extend_from_slice(&(-1i32).to_le_bytes());
        b.push(0);
        // slot 1: stack 2, type -48 -> 3480 (Platinum Bow)
        b.extend_from_slice(&2i16.to_le_bytes());
        b.extend_from_slice(&(-48i32).to_le_bytes());
        b.push(0);
        // slot 2: stack 3, type ItemID.Count -> type 0, stored prefix 9 dropped
        b.extend_from_slice(&3i16.to_le_bytes());
        b.extend_from_slice(&ITEM_COUNT.to_le_bytes());
        b.push(9);
        // slot 3: stack 4, type -49 (no netDefaults case) -> type 0, prefix 0
        b.extend_from_slice(&4i16.to_le_bytes());
        b.extend_from_slice(&(-49i32).to_le_bytes());
        b.push(7);
        // slot 4: bare air
        b.extend_from_slice(&0i16.to_le_bytes());
        let mut r = Reader::new(&b);
        let back = read(&mut r, VER).expect("reads");
        assert_eq!(r.pos(), b.len());
        let s = &back[0].slots;
        assert_eq!(s[0], slot(3521, 5, 0), "-1 maps to 3521");
        assert_eq!(s[1], slot(3480, 2, 0), "-48 maps to 3480");
        assert_eq!(
            s[2],
            slot(0, 3, 0),
            "ItemID.Count folds to type 0, stack kept, prefix dropped"
        );
        assert_eq!(
            s[3],
            slot(0, 4, 0),
            "an unmatched negative stays type 0 with the stack kept"
        );
        assert_eq!(s[4], WldChestSlot::default(), "the bare air slot");
    }

    #[test]
    fn a_short_wire_list_pads_to_max_items() {
        // The C# `for l < maxItems` loop writes `maxItems` records whatever the
        // list carries, so a chest that claims 3 slots but stores 1 still emits
        // a section the reader can consume (`LoadChests:2787`'s `num4` loop).
        let bytes = section(&data(vec![chest(1, 2, "", 3, vec![slot(9, 6, 0)])]));
        let back = read(&mut Reader::new(&bytes), VER).expect("the padded section reads");
        assert_eq!(back[0].slots.len(), 3);
        assert_eq!(back[0].slots[0].kind, 9);
        assert_eq!(back[0].slots[1], EMPTYish());
    }

    // --- the framing both directions -----------------------------------------

    #[test]
    fn test_DW_3_4_a_framed_file_carries_the_chests_section() {
        // The whole-file cycle (`SaveWorld_Version2:1167` /
        // `LoadWorld_Version2:1786`): the section's end offset is written
        // into pointer 3 and the loader verifies it after reading every record.
        let world = crate::world::World::new("C".into(), 8, 6);
        // The C# array shape the writer emits: exactly `maxItems` records per
        // chest (the app-side `chest::to_wld` builds this same shape).
        let mut full = vec![slot(9, 6, 0)];
        full.resize(40, EMPTYish());
        let small = vec![EMPTYish(), slot(619, 4, 1), EMPTYish()];
        let store = data(vec![
            chest(10, 18, "", 40, full.clone()),
            chest(30, 40, "Vault", 3, small.clone()),
        ]);
        let buf = crate::wld::to_bytes(&world, &store, 1).expect("writes");
        let table = crate::wld::SectionTable::open(&buf).expect("opens");
        let back = crate::wld::load_sections(&table).expect("the framed file walks");
        assert_eq!(back.chests, store.chests);
        // Pointer 3 records the section's end, and the tiles' pointer already
        // bounds its start: the section is exactly the bytes between them.
        let start = table_pointers(&buf, 2);
        let end = table_pointers(&buf, 3);
        let mut r = Reader::new(&buf[start..end]);
        assert_eq!(read(&mut r, VER), Some(store.chests.clone()));
        assert_eq!(r.pos(), end - start);
    }

    /// Pointer `i` of an assembled file (the prologue's table).
    fn table_pointers(buf: &[u8], i: usize) -> usize {
        let at = 26 + 4 * i;
        i32::from_le_bytes(buf[at..at + 4].try_into().unwrap()) as usize
    }

    /// An air slot's wire form (the C#'s `item == null` / zero-stack slot).
    fn EMPTYish() -> WldChestSlot {
        WldChestSlot::default()
    }
}
