//! Section 7 (pointer 6): tile entities - `WorldFile.cs:3364`
//! (`SaveTileEntities`) / `WorldFile.cs:3377` (`LoadTileEntities`).
//!
//! Wire shape: `i32 count`, then per entity `TileEntity.Write`
//! (`TileEntity.cs:173-175`): `byte type`, `i32 ID`, `i16 X`, `i16 Y`, then the
//! kind's `WriteExtraData`. **The stored ids are discarded on load** and
//! reassigned sequentially (`WorldFile.cs:3385`), which is why the record
//! carries an `id` the loader throws away; the writer emits the live book's
//! ids in ascending slot order. **Documented deviation:** the C# walks `ByID`
//! dictionary-slot order (`foreach (KeyValuePair<int, TileEntity> item in
//! TileEntity.ByID)`, `WorldFile.cs:3369-3372`), where `Remove` frees a slot
//! and the next `Add` reuses it (`TileEntity.cs:82`, `:118-133`). Slot order
//! equals ascending id order only for insertion-only histories; the port's
//! `by_id` book is a dense `Vec` with no free list (`tile_entities.rs`'s
//! `live_entities`), so a remove + re-place still writes ascending ids (see
//! `from_world_emits_ascending_ids_not_dictionary_slot_order`; recorded in
//! docs/ANALYSIS.md).
//!
//! The payload shapes (`TEItemFrame.cs:47-56`, `TEHatRack.cs:59-80`,
//! `TETrainingDummy.cs`, `TELogicSensor.cs`,
//! `TELeashedEntityAnchorWithItem.cs:12-21`) are read and written here over the
//! kinds the port models in `crate::tile_entities::TeData`. Every kind is
//! modelled: `TEDisplayDoll` (id 3) keeps its three presence bitsBytes, pose
//! byte and up to nineteen item triples (the 307/308 gates are read-side only),
//! the kite/critter anchors carry their single `short itemType`
//! (`TeData::Anchor`), and the pylon has no extra data at all.
//!
//! The load half ([`apply_loaded`]) writes `World` directly — the section has
//! no app-level glue — and the save half ([`from_world`]) reads it back.
//!
//! **Save-side contract:** `write` reads [`SectionData`] (the frozen
//! `SAVE_DEFS` closure), so the caller materializes the bag with
//! [`from_world`] before invoking `wld::to_bytes`/`wld::save`.
//!
//! The file is untrusted input: an unknown type byte (the C#'
//! `GenerateInstance` returns null and the read dies) or a short read anywhere
//! in a payload is refused rather than trusted, and nothing pre-allocates from
//! the file's count. A negative count runs zero iterations, exactly like the
//! C# `for (int i = 0; i < num; i++)`. **Documented deviation:** the C# then
//! stores that negative count in `TileEntities.TileEntitiesNextID = num`
//! (`WorldFile.cs:3392`), while the port's unsigned `next_id` stays 0 (the
//! wire shape carries no next-id and `read` returns only the records; see
//! `a_negative_count_reads_as_no_entities`; recorded in docs/ANALYSIS.md).

use super::{SectionData, SectionPayload};
use crate::binio::{Reader, Writer};
use crate::tile_entities::{hat_rack_read, TeData, TeItem, TeKind, TileEntities};
use crate::world::World;

/// The item-holder item triple: `(i16 type, u8 prefix, i16 stack)`, written
/// unconditionally for item frames / weapons racks / food platters / display
/// jars (`TEItemFrame.cs:47-56`; the port already round-trips it in
/// `tile_entities.rs:48-64`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WldTeItem {
    pub kind: i16,
    pub prefix: u8,
    pub stack: i16,
}

/// The extra payload of an entity kind, exactly the bytes `WriteExtraData`
/// emits. The display doll carries its contents (S1-L-7a): the read parses
/// them and the write emits them back.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum WldTeExtra {
    /// No extra data at all — `TETeleportationPylon` overrides neither
    /// `WriteExtraData` nor `ReadExtraData` (`TileEntity.cs:229-237`).
    #[default]
    None,
    /// Item holders: item frames, weapons racks, food platters, display jars.
    Item { item: WldTeItem },
    /// Hat rack: a presence bitsByte, then up to four triples — two items and
    /// two dyes (`TEHatRack.cs:59-80`).
    HatRack {
        items: [Option<WldTeItem>; 2],
        dyes: [Option<WldTeItem>; 2],
    },
    /// Training dummy: the tied npc id (`TETrainingDummy.npc`, on the wire as a
    /// `short`).
    Dummy { npc: i32 },
    /// Logic sensor: the check byte and the on flag (`TELogicSensor.cs`).
    Logic { check: u8, on: bool },
    /// Kite/critter anchor: the held item type
    /// (`TELeashedEntityAnchorWithItem.cs:12-21`, a bare `short`).
    Anchor { item_type: i16 },
    /// `TEDisplayDoll` (`TEDisplayDoll.cs:157-215`): the nine equip slots,
    /// the nine dye slots, the misc slot and the pose byte.
    DisplayDoll {
        equip: [Option<WldTeItem>; 9],
        dye: [Option<WldTeItem>; 9],
        misc: Option<WldTeItem>,
        pose: u8,
    },
}

/// One entity record head (`TileEntity.Write`, `SaveTileEntities:3371`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WldTileEntity {
    /// `TileEntity.ID` (`WriteInner:188-197`, the id write at `:190-193`) —
    /// discarded by the load, which reassigns 0..count-1.
    pub id: i32,
    /// `TileEntity.type`, the `TileEntitiesManager.cs:26-40` registration
    /// order.
    pub ty: u8,
    /// Position; stored x/y are i16 (`Point16`).
    pub x: i16,
    pub y: i16,
    pub extra: WldTeExtra,
}

pub fn implemented() -> bool {
    true
}

/// `LoadTileEntities:3377-3392`: the count and the records. `TileEntity.Clear`
/// and the post-loop passes need the world and live in [`apply_loaded`].
pub fn read(r: &mut Reader, version: i32) -> Option<Vec<WldTileEntity>> {
    // `LoadWorld_Version2:1822-1834`: a 116..121 file carries the legacy
    // Dummies section at pointer 6, not the modern record stream.
    if version < 122 {
        return read_dummies(r);
    }
    let count = r.i32()?;
    // `for (int i = 0; i < num; i++)` (`LoadTileEntities:3382`): a negative
    // count runs zero iterations and the load continues (the C# then stores
    // the negative value in `TileEntitiesNextID`, `WorldFile.cs:3392`; the
    // port's unsigned `next_id` cannot hold it — documented deviation).
    let mut entities: Vec<WldTileEntity> = Vec::new();
    for _ in 0..count.max(0) {
        entities.push(read_entity(r, version)?);
    }
    Some(entities)
}

/// `LoadDummies:2908-2916` (format 116..121): `i32 count`, then
/// `count × (i16 X, i16 Y)`. The C# reads the pairs into locals and lets them
/// fall out of scope — the legacy dummy book has no home in the modern
/// `TileEntity` store — so the section decodes to no records after consuming
/// the whole payload. The negative arm matches the C# `for (i = 0; i < num;
/// i++)`: a negative count simply runs zero iterations.
fn read_dummies(r: &mut Reader) -> Option<Vec<WldTileEntity>> {
    let count = r.i32()?;
    for _ in 0..count.max(0) {
        r.i16()?;
        r.i16()?;
    }
    Some(Vec::new())
}

/// One record: the head, then the kind's extra data
/// (`TileEntity.Read:179-186` → `ReadInner:199-207` → `ReadExtraData`).
fn read_entity(r: &mut Reader, version: i32) -> Option<WldTileEntity> {
    let ty = r.u8()?;
    let id = r.i32()?;
    let x = r.i16()?;
    let y = r.i16()?;
    let extra = read_extra(r, ty, version)?;
    Some(WldTileEntity {
        id,
        ty,
        x,
        y,
        extra,
    })
}

/// The per-kind `ReadExtraData`. An unknown type byte refuses the whole
/// section: `TileEntity.manager.GenerateInstance` returns null on one
/// (`TileEntitiesManager.cs:65-72`) and the C#'s `ReadInner` call on null dies.
fn read_extra(r: &mut Reader, ty: u8, version: i32) -> Option<WldTeExtra> {
    let kind = TeKind::from_id(ty)?;
    Some(match kind {
        // `TEItemFrame/TEWeaponsRack/TEFoodPlatter/TEDeadCellsDisplayJar.
        // WriteExtraData`: the triple, unconditional.
        TeKind::ItemFrame
        | TeKind::WeaponsRack
        | TeKind::FoodPlatter
        | TeKind::DeadCellsDisplayJar => WldTeExtra::Item {
            item: read_item(r)?,
        },
        // `TEHatRack.cs:59-80`: the presence bitsByte, then each present slot.
        TeKind::HatRack => {
            let (items, dyes) = hat_rack_read(r)?;
            WldTeExtra::HatRack {
                items: wire_slots_from(&items),
                dyes: wire_slots_from(&dyes),
            }
        }
        // `TETrainingDummy.WriteExtraData`: `(short)this.npc`.
        TeKind::TrainingDummy => WldTeExtra::Dummy {
            npc: r.i16()? as i32,
        },
        // `TELogicSensor.WriteExtraData`: `(byte)logicCheck`, then `On`.
        TeKind::LogicSensor => WldTeExtra::Logic {
            check: r.u8()?,
            on: r.boolean()?,
        },
        // `TELeashedEntityAnchorWithItem.WriteExtraData`: `(short)itemType`.
        TeKind::KiteAnchor | TeKind::CritterAnchor => WldTeExtra::Anchor {
            item_type: r.i16()?,
        },
        // The pylon carries no extra bytes at all.
        TeKind::TeleportationPylon => WldTeExtra::None,
        // `TEDisplayDoll.ReadExtraData` (`:217-278`): the shape and the
        // contents are both kept.
        TeKind::DisplayDoll => read_display_doll(r, version)?,
    })
}

/// `TEDisplayDoll.ReadExtraData` verbatim (`TEDisplayDoll.cs:217-278`): two
/// presence bitsBytes, the pose byte (`>= 307`), a third bitsByte (`>= 308`),
/// then the present slots of the nine-slot equip and dye arrays, the single
/// misc slot and — for version 311 exactly — the equip slot the third
/// bitsByte's bit 1 displaced to the tail (`:230-235`, `:271-277`).
fn read_display_doll(r: &mut Reader, version: i32) -> Option<WldTeExtra> {
    let equip_bits = r.u8()?;
    let dye_bits = r.u8()?;
    let pose = if version >= 307 { r.u8()? } else { 0 };
    let mut misc_bits = if version >= 308 { r.u8()? } else { 0 };
    // `gameVersion == 311`: bit 1 is lifted out of the misc mask and its triple
    // is read last.
    let tail_item = version == 311 && misc_bits & (1 << 1) != 0;
    if tail_item {
        misc_bits &= !(1 << 1);
    }
    // `(byte)bitsByte | (bitsByte3[1] ? 256 : 0)` / `(byte)bitsByte2 |
    // (bitsByte3[2] ? 256 : 0)` — the ninth slot's presence rides the third
    // bitsByte's bits 1 and 2, so the mask reaches 9 bits.
    let equip_mask = equip_bits as u32 | if misc_bits & (1 << 1) != 0 { 256 } else { 0 };
    let dye_mask = dye_bits as u32 | if misc_bits & (1 << 2) != 0 { 256 } else { 0 };
    let mut equip: [Option<WldTeItem>; 9] = std::array::from_fn(|_| None);
    for bit in 0..9 {
        if equip_mask & (1 << bit) != 0 {
            equip[bit] = Some(read_item(r)?);
        }
    }
    let mut dye: [Option<WldTeItem>; 9] = std::array::from_fn(|_| None);
    for bit in 0..9 {
        if dye_mask & (1 << bit) != 0 {
            dye[bit] = Some(read_item(r)?);
        }
    }
    // `this._misc` has one slot (`TEDisplayDoll.cs:113`).
    let mut misc = None;
    if misc_bits & 1 != 0 {
        misc = Some(read_item(r)?);
    }
    if tail_item {
        // The 311 layout put the ninth equip slot at the tail.
        equip[8] = Some(read_item(r)?);
    }
    Some(WldTeExtra::DisplayDoll {
        equip,
        dye,
        misc,
        pose,
    })
}

/// The triple's wire form (`TEItemFrame.cs:47-50`).
fn read_item(r: &mut Reader) -> Option<WldTeItem> {
    let item = TeItem::read(r)?;
    Some(WldTeItem {
        kind: item.kind as i16,
        prefix: item.prefix,
        stack: item.stack as i16,
    })
}

/// `SaveTileEntities:3364-3375` — the write half. The count is the live
/// `ByID` set the caller's `from_world` collected (the C# writes
/// `TileEntity.ByID.Count`).
pub fn write(w: &mut Writer, data: &SectionData, version: i32) {
    // Port-only legacy extension, NOT a C# save counterpart: C#
    // `SaveWorld_Version2` always calls `SaveTileEntities` and writes format
    // 329 (`WorldFile.cs:1167-1191`); only the reader `LoadDummies:2908-2916`
    // exists for 116..121. Production always writes 329
    // (`wld::FORMAT_VERSION`), so this branch is reachable only from the
    // legacy tests below.
    if version < 122 {
        write_dummies(w, data);
        return;
    }
    // `writer.Write(TileEntity.ByID.Count)` (`:3368`).
    w.i32(data.tile_entities.len() as i32);
    for entity in &data.tile_entities {
        // `TileEntity.Write` (`TileEntity.cs:173-175`).
        w.u8(entity.ty);
        w.i32(entity.id);
        w.i16(entity.x);
        w.i16(entity.y);
        write_extra(w, &entity.extra);
    }
}

/// Port-only legacy extension (no C# `SaveDummies` exists): writes the
/// training dummies' positions in the `i32 count` + `(i16 X, i16 Y)` shape
/// `LoadDummies:2908-2916` reads, so the legacy round-trip test can exercise
/// the reader. Only the modern `TrainingDummy` records map onto the old list;
/// the other kinds postdate the format and cannot be represented.
fn write_dummies(w: &mut Writer, data: &SectionData) {
    let dummies: Vec<&WldTileEntity> = data
        .tile_entities
        .iter()
        .filter(|e| e.ty == TeKind::TrainingDummy as u8)
        .collect();
    w.i32(dummies.len() as i32);
    for entity in dummies {
        w.i16(entity.x);
        w.i16(entity.y);
    }
}

/// `Item.IsAir` (`Item.cs:385-395`) on a wire triple: `type > 0 ? stack <= 0
/// : true`, i.e. a slot is empty when the kind or the stack is non-positive.
fn wire_air(item: &WldTeItem) -> bool {
    item.kind <= 0 || item.stack <= 0
}

/// The per-kind `WriteExtraData`, mirroring [`read_extra`] byte for byte.
fn write_extra(w: &mut Writer, extra: &WldTeExtra) {
    match extra {
        WldTeExtra::None => {}
        WldTeExtra::Item { item } => {
            w.i16(item.kind);
            w.u8(item.prefix);
            w.i16(item.stack);
        }
        WldTeExtra::HatRack { items, dyes } => {
            // `TEHatRack.cs:59-63`: one presence byte over the four slots,
            // then each non-air slot's triple.
            let mut bits = 0u8;
            for (bit, item) in items.iter().chain(dyes.iter()).enumerate() {
                if item.as_ref().is_some_and(|item| !wire_air(item)) {
                    bits |= 1 << bit;
                }
            }
            w.u8(bits);
            for item in items
                .iter()
                .chain(dyes.iter())
                .flatten()
                .filter(|item| !wire_air(*item))
            {
                w.i16(item.kind);
                w.u8(item.prefix);
                w.i16(item.stack);
            }
        }
        WldTeExtra::Dummy { npc } => w.i16(*npc as i16),
        WldTeExtra::Logic { check, on } => {
            w.u8(*check);
            w.boolean(*on);
        }
        WldTeExtra::Anchor { item_type } => w.i16(*item_type),
        // `TEDisplayDoll.WriteExtraData` (`TEDisplayDoll.cs:157-215`): the
        // two presence bitsBytes over the equip and dye rows, the pose byte
        // and the third bitsByte (the C# writer takes no gameVersion, so both
        // are unconditional); then the non-air items in the equip, dye and
        // misc order. The 307/308 gates exist only on the read side.
        WldTeExtra::DisplayDoll {
            equip,
            dye,
            misc,
            pose,
        } => {
            let mut equip_bits = 0u8;
            for bit in 0..8 {
                if equip[bit].as_ref().is_some_and(|item| !wire_air(item)) {
                    equip_bits |= 1 << bit;
                }
            }
            let mut dye_bits = 0u8;
            for bit in 0..8 {
                if dye[bit].as_ref().is_some_and(|item| !wire_air(item)) {
                    dye_bits |= 1 << bit;
                }
            }
            let mut misc_bits = 0u8;
            if misc.as_ref().is_some_and(|item| !wire_air(item)) {
                misc_bits |= 1;
            }
            if equip[8].as_ref().is_some_and(|item| !wire_air(item)) {
                misc_bits |= 1 << 1;
            }
            if dye[8].as_ref().is_some_and(|item| !wire_air(item)) {
                misc_bits |= 1 << 2;
            }
            w.u8(equip_bits);
            w.u8(dye_bits);
            w.u8(*pose);
            w.u8(misc_bits);
            for item in equip
                .iter()
                .chain(dye.iter())
                .chain(std::iter::once(misc))
                .flatten()
                .filter(|item| !wire_air(*item))
            {
                w.i16(item.kind);
                w.u8(item.prefix);
                w.i16(item.stack);
            }
        }
    }
}

/// `LoadTileEntities:3377-3419`: the section's load fix-ups against the live
/// world. `TileEntity.Clear` is the fresh books; the loop is every record
/// landing in them with the next sequential id and a same-position record
/// replacing its predecessor; the removal pass then drops what the C#'s two
/// reasons (`WorldGen.InWorld(x, y, 1)`, `TileEntitiesManager.CheckValidTile`)
/// drop, and the survivors get their `IFixLoadedData` walk, in `ByID` order
/// (the C# `OnWorldLoaded` tail; see the call-site note below).
pub fn apply_loaded(world: &mut World, records: &[WldTileEntity]) {
    let mut books = TileEntities::default(); // `TileEntity.Clear()` (`:3379`)
    for record in records {
        let Some(kind) = TeKind::from_id(record.ty) else {
            continue; // `read` already refused; defensive on a hand-built list
        };
        // `tileEntity.ID = num2++` (`:3385`): the stored id is discarded,
        // the slot is sequential. `TryGetAt` → `Remove` inside `load_entity`.
        books.load_entity(kind, record.x, record.y, store_data(&record.extra));
    }
    drop_unstorable(world, &mut books);
    world.tile_entities = books;
    // `LoadTileEntities` ends with `foreach (TileEntity value in
    // TileEntity.ByID.Values) value.OnWorldLoaded();` (`WorldFile.cs:3415-3418`).
    // The core helper runs the item holders' `IFixLoadedData.FixLoadedData`
    // walk (`WorldFile.cs:1890-1902`); the leashed anchors' `FitsItem` re-check
    // runs app-side on both load paths (`chest::on_world_loaded_anchors`) and
    // the `RespawnLeashedEntity` half stay the documented M7-TE-2 deviation
    // (docs/ANALYSIS.md).
    TileEntities::on_world_loaded(world);
}

/// `LoadTileEntities:3393-3404`: the removal pass, in the C#'s order (the
/// `ByPosition` walk, each failure collected before any removal). The port
/// walks the id book instead of `by_position` (a `HashMap` whose iteration
/// order is not defined); the set removed is the same, because a position
/// holds exactly one entity and a removal never renumbers a slot.
fn drop_unstorable(world: &World, books: &mut TileEntities) {
    let doomed: Vec<(i16, i16)> = books
        .live_entities()
        .filter(|e| {
            !in_world(world, e.x, e.y) || !e.kind.is_tile_valid(world, e.x as i32, e.y as i32)
        })
        .map(|e| (e.x, e.y))
        .collect();
    for (x, y) in doomed {
        books.remove_at(x, y);
    }
}

/// `WorldGen.InWorld(x, y, fluff: 1)` (`WorldGen.cs:9640-9647`, called from
/// `LoadTileEntities:3396`): the one-tile margin a loadable entity needs. The
/// port has no fluff variant, so the margin is spelled out here.
fn in_world(world: &World, x: i16, y: i16) -> bool {
    let (x, y) = (x as i32, y as i32);
    x >= 1 && y >= 1 && x < world.width - 1 && y < world.height - 1
}

/// The raw out-of-range logic-check save byte 255: the C# casts the byte
/// straight to the enum with no range check (`logicCheck =
/// (LogicCheckType)reader.ReadByte()`, `TELogicSensor.cs:394`) and writes it
/// back verbatim (`writer.Write((byte)logicCheck)`, `:385`). `SENSOR_NONE`
/// is `u8::MAX`, the port's sentinel for the valid wire byte 0 (`None`), so
/// raw 255 cannot share it. It rides the otherwise-unused internal index 7
/// so the two wire bytes stay distinct across a `.wld` load/save (the shared
/// `sensor_check_to_wire` maps both 7 and `SENSOR_NONE` to 0; only this
/// section's boundary keeps them apart — a crate-wide fix belongs beside the
/// shared helpers in `tile_entities.rs`).
const SENSOR_RAW_255: u8 = 7;

/// The save byte → the stored check index, keeping raw 255 distinct from
/// wire 0 (`None` → `SENSOR_NONE`). Every other byte follows the shared
/// [`crate::tile_entities::sensor_check_from_wire`] table.
fn store_check(byte: u8) -> u8 {
    if byte == u8::MAX {
        SENSOR_RAW_255
    } else {
        crate::tile_entities::sensor_check_from_wire(byte)
    }
}

/// The stored check index → the save byte: the inverse of [`store_check`].
fn wire_check(check: u8) -> u8 {
    if check == SENSOR_RAW_255 {
        u8::MAX
    } else {
        crate::tile_entities::sensor_check_to_wire(check)
    }
}

/// The wire payload → the stored payload. The one-slot item holders' triple is
/// unconditional on the wire, so an all-zero triple is the port's air
/// (`TeData::Item(None)`) and every other triple is stored verbatim — a
/// bijection, so any vanilla file round-trips byte-exactly. The hat-rack and
/// display-doll slots are presence-gated instead: the C# rebuilds each bit
/// from `!Item.IsAir` (`Item.cs:385-395`), so [`store_slot`] folds an air
/// triple to `None` even when the file carried its bytes. [`store_item`]'s
/// banned-kind wipe (`FixAgainstExploit`) applies to every slot.
fn store_data(extra: &WldTeExtra) -> TeData {
    match extra {
        WldTeExtra::None => TeData::None,
        WldTeExtra::DisplayDoll {
            equip,
            dye,
            misc,
            pose,
        } => TeData::DisplayDoll {
            equip: store_slots(equip),
            dye: store_slots(dye),
            misc: misc.as_ref().and_then(store_slot),
            pose: *pose,
        },
        WldTeExtra::Item { item } => TeData::Item(store_item(item)),
        WldTeExtra::HatRack { items, dyes } => {
            TeData::HatRack(store_slots(items), store_slots(dyes))
        }
        WldTeExtra::Dummy { npc } => TeData::Dummy(*npc),
        WldTeExtra::Logic { check, on } => TeData::Logic {
            // The wire byte is the C# `LogicCheckType` enum value (1..=7 for
            // Day..Liquid, 0 = None); the store's index is `frameY / 18`
            // (0..=6), so remap at the boundary. Raw 255 is kept distinct
            // from wire 0 (see [`store_check`]).
            check: store_check(*check),
            on: *on,
            // `TELogicSensor`'s liquid grace is runtime state, reset on load.
            counted: 0,
        },
        WldTeExtra::Anchor { item_type } => TeData::Anchor(*item_type as i32),
    }
}

fn store_item(item: &WldTeItem) -> Option<TeItem> {
    if item.kind == 0 && item.prefix == 0 && item.stack == 0 {
        return None; // `item.netDefaults(0)` — the air item
    }
    // `Item.FixAgainstExploit`'s banned arm (`Item.cs:41682`), run per
    // slot by `LoadWorld_LastMinuteFixes` → `FixAgainstExploits`
    // (`WorldFile.cs:1890-1902`): a `ItemsThatShouldNotBeInInventory` kind is
    // air on load (and thus on the next save). The stack-clamp and
    // prefix-reset arms need the tr-app `registry`/`prefix` tables, which
    // tr-core cannot depend on; `chest::fix_loaded_tile_entities` runs them
    // over the loaded world right after `apply_loaded` (the app-side twin).
    if crate::wiring::ITEMS_THAT_SHOULD_NOT_BE_IN_INVENTORY.contains(&(item.kind as u16)) {
        return None;
    }
    Some(TeItem {
        kind: item.kind as u16,
        prefix: item.prefix,
        stack: item.stack as u16,
    })
}

/// A presence-gated slot (hat rack, display doll). Unlike an item holder's
/// unconditional triple, the C# decides both the bit and the triple with
/// `Item.IsAir` — `type > 0 ? stack <= 0 : true` (`Item.cs:385-395`) — so a
/// non-positive kind or stack is air even when the file carried its bytes.
fn store_slot(item: &WldTeItem) -> Option<TeItem> {
    if wire_air(item) {
        return None;
    }
    store_item(item)
}

/// The hat rack's and display doll's arrays, presence per slot. The C# keeps a
/// slot's bit only while `!Item.IsAir`, so an air triple folds to `None` here
/// and the writer's rebuilt bit drops with it.
fn store_slots<const N: usize>(slots: &[Option<WldTeItem>; N]) -> [Option<TeItem>; N] {
    let mut out = [None; N];
    for (i, slot) in slots.iter().enumerate() {
        out[i] = slot.as_ref().and_then(store_slot);
    }
    out
}

/// `SaveTileEntities:3369-3372`: the live books in ascending id order (see
/// `TileEntities::live_entities` for the ordering note), each entity's
/// payload mapped back to its wire form.
pub fn from_world(world: &World) -> Vec<WldTileEntity> {
    world
        .tile_entities
        .live_entities()
        .map(|entity| WldTileEntity {
            id: entity.id as i32,
            ty: entity.kind as u8,
            x: entity.x,
            y: entity.y,
            extra: wire_data(&entity.data),
        })
        .collect()
}

fn wire_data(data: &TeData) -> WldTeExtra {
    match data {
        TeData::None => WldTeExtra::None,
        TeData::Item(item) => WldTeExtra::Item {
            item: item.as_ref().map_or(WldTeItem::default(), wire_item),
        },
        TeData::HatRack(items, dyes) => WldTeExtra::HatRack {
            items: wire_slots_from(items),
            dyes: wire_slots_from(dyes),
        },
        TeData::Dummy(npc) => WldTeExtra::Dummy { npc: *npc },
        TeData::Logic { check, on, .. } => WldTeExtra::Logic {
            // Store index (`frameY / 18`) → the C# enum byte, restoring raw
            // 255 from its internal sentinel (see [`wire_check`]).
            check: wire_check(*check),
            on: *on,
        },
        TeData::Anchor(item_type) => WldTeExtra::Anchor {
            item_type: *item_type as i16,
        },
        TeData::DisplayDoll {
            equip,
            dye,
            misc,
            pose,
        } => WldTeExtra::DisplayDoll {
            equip: wire_slots_from(equip),
            dye: wire_slots_from(dye),
            misc: misc.as_ref().filter(|item| !item.is_air()).map(wire_item),
            pose: *pose,
        },
    }
}

fn wire_item(item: &TeItem) -> WldTeItem {
    WldTeItem {
        kind: item.kind as i16,
        prefix: item.prefix,
        stack: item.stack as i16,
    }
}

/// The store's hat-rack/doll arrays → the wire's, one record per non-air slot.
/// `Item.IsAir` slots carry neither a presence bit nor a triple in the C#
/// (`TEHatRack.cs:59-83`, `TEDisplayDoll.cs:157-215`), so they fold to `None`.
fn wire_slots_from<const N: usize>(slots: &[Option<TeItem>; N]) -> [Option<WldTeItem>; N] {
    let mut out: [Option<WldTeItem>; N] = std::array::from_fn(|_| None);
    for (i, slot) in slots.iter().enumerate() {
        out[i] = slot.as_ref().filter(|item| !item.is_air()).map(wire_item);
    }
    out
}

pub fn empty(data: &SectionData) -> bool {
    data.tile_entities.is_empty()
}

pub fn payload(value: Vec<WldTileEntity>) -> SectionPayload {
    SectionPayload::TileEntities(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::{Tile, FLAG_ACTIVE};

    /// Format version the current C# writes (`SaveFileFormatHeader:1174`).
    const VER: i32 = 326;

    /// `i16` little-endian.
    fn i16_bytes(v: i16) -> Vec<u8> {
        v.to_le_bytes().to_vec()
    }

    fn item(kind: i16, prefix: u8, stack: i16) -> WldTeItem {
        WldTeItem {
            kind,
            prefix,
            stack,
        }
    }

    /// One record's head: `byte type, i32 ID, i16 X, i16 Y`.
    fn head(ty: u8, id: i32, x: i16, y: i16) -> Vec<u8> {
        [
            &[ty][..],
            &id.to_le_bytes()[..],
            &x.to_le_bytes()[..],
            &y.to_le_bytes()[..],
        ]
        .concat()
    }

    fn entity(ty: u8, id: i32, x: i16, y: i16, extra: WldTeExtra) -> WldTileEntity {
        WldTileEntity {
            id,
            ty,
            x,
            y,
            extra,
        }
    }

    fn data(entities: Vec<WldTileEntity>) -> SectionData {
        SectionData {
            tile_entities: entities,
            ..Default::default()
        }
    }

    fn section(entities: &[WldTileEntity]) -> Vec<u8> {
        let mut w = Writer::new();
        write(&mut w, &data(entities.to_vec()), VER);
        w.into_inner()
    }

    fn read_at(bytes: &[u8], version: i32) -> (Option<Vec<WldTileEntity>>, usize) {
        let mut r = Reader::new(bytes);
        (read(&mut r, version), r.pos())
    }

    /// D1-3 / D2-1 — `WorldFile.cs:1796-1805` → `LoadDummies:2908-2916`:
    /// format 116..121 stores `i32 count` + `count × (i16 X, i16 Y)` at
    /// pointer 6. A non-empty list must consume exactly (the old port fed
    /// these bytes to the modern reader and failed the end-offset check).
    #[test]
    fn legacy_116_121_sections_carry_dummies_not_tile_entities() {
        let bytes = [
            &2i32.to_le_bytes()[..],
            &10i16.to_le_bytes()[..],
            &20i16.to_le_bytes()[..],
            &30i16.to_le_bytes()[..],
            &40i16.to_le_bytes()[..],
        ]
        .concat();
        for version in [116, 117, 118, 119, 120, 121] {
            let (parsed, pos) = read_at(&bytes, version);
            assert_eq!(parsed.map(|v| v.len()), Some(0), "v{version} discards dummies");
            assert_eq!(pos, bytes.len(), "v{version} consumes the whole dummies payload");
        }
        // 122 is the split version (`:1798`): the modern record reader.
        let modern = section(&[entity(0, 0, 10, 20, WldTeExtra::Dummy { npc: -1 })]);
        let (parsed, pos) = read_at(&modern, 122);
        assert_eq!(pos, modern.len(), "v122 reads a modern record, not dummies");
        assert_eq!(parsed.map(|v| v.len()), Some(1), "v122 is the modern side");
    }

    /// The port-only legacy write extension (no C# save counterpart: the C#
    /// always writes format 329/`SaveTileEntities` and has only `LoadDummies`):
    /// a legacy write emits only the training dummies' positions, and the
    /// matching read consumes every byte (discarding them, like `LoadDummies`).
    #[test]
    fn legacy_116_121_dummy_write_matches_its_read() {
        let entities = vec![
            entity(0, 0, 10, 20, WldTeExtra::Dummy { npc: -1 }),
            entity(1, 1, 3, 4, WldTeExtra::None), // an item frame is not a dummy
            entity(0, 2, 30, 40, WldTeExtra::Dummy { npc: -1 }),
        ];
        let expected = [
            &2i32.to_le_bytes()[..],
            &10i16.to_le_bytes()[..],
            &20i16.to_le_bytes()[..],
            &30i16.to_le_bytes()[..],
            &40i16.to_le_bytes()[..],
        ]
        .concat();
        for version in [116, 121] {
            let mut w = Writer::new();
            write(&mut w, &data(entities.clone()), version);
            let bytes = w.into_inner();
            assert_eq!(bytes, expected, "v{version} writes the two dummies' positions");
            let (parsed, pos) = read_at(&bytes, version);
            assert_eq!(parsed.map(|v| v.len()), Some(0), "the read discards them (C#)");
            assert_eq!(pos, bytes.len(), "the write/read lengths agree at v{version}");
        }
    }

    /// A 32×32 world with an item frame tile (395) at (10, 10) whose anchor
    /// frames pass `TEItemFrame.ValidTile` (frameX 0, frameY 0). The tile at
    /// (10, 11) is the 2×2 frame's second column, so `frameX 36` is an anchor
    /// there too.
    fn frame_world() -> World {
        let mut w = World::new("t".into(), 32, 32);
        for (x, y, frame_x) in [(10, 10, 0), (10, 11, 36)] {
            let i = w.index(x, y);
            w.tiles[i] = Tile {
                kind: 395,
                frame_x,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        w
    }

    /// A display doll tile (470) at (10, 10) — `frameY == 0 && frameX % 36 ==
    /// 0` (`TEDisplayDoll.cs:863-870`) — and an item frame at (10, 11).
    fn doll_world() -> World {
        let mut w = World::new("t".into(), 32, 32);
        let i = w.index(10, 10);
        w.tiles[i] = Tile {
            kind: 470,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        let j = w.index(10, 11);
        w.tiles[j] = Tile {
            kind: 395,
            ..Default::default()
        };
        w.tiles[j].flags |= FLAG_ACTIVE;
        w
    }

    /// A hat rack tile (475) at (5, 5): `frameY == 0 && frameX % 54 == 0`.
    fn hat_rack_world() -> World {
        let mut w = frame_world();
        let i = w.index(5, 5);
        w.tiles[i] = Tile {
            kind: 475,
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
        assert!(!empty(&data(vec![entity(1, 0, 1, 1, WldTeExtra::None)])));
    }

    // --- DW-5.3: the round-trip and the id reassignment -------------------

    #[test]
    fn test_DW_5_3_the_records_round_trip_byte_equal() {
        // One of every ported payload shape, each on a record of its own.
        let records = vec![
            entity(
                1,
                0,
                10,
                10,
                WldTeExtra::Item {
                    item: item(75, 42, 250),
                },
            ),
            entity(
                5,
                1,
                5,
                5,
                WldTeExtra::HatRack {
                    items: [Some(item(100, 1, 1)), None],
                    dyes: [None, Some(item(3454, 0, 1))],
                },
            ),
            entity(0, 2, 7, 8, WldTeExtra::Dummy { npc: 7 }),
            entity(2, 3, 9, 10, WldTeExtra::Logic { check: 2, on: true }),
            entity(9, 4, 11, 12, WldTeExtra::Anchor { item_type: 4743 }),
            entity(7, 5, 13, 14, WldTeExtra::None),
        ];
        let bytes = section(&records);
        let (read_back, pos) = read_at(&bytes, VER);
        assert_eq!(read_back.as_ref(), Some(&records), "the structs survive");
        assert_eq!(pos, bytes.len(), "the read consumes every byte");
    }

    /// S1-L-7a — the display doll's payload survives the `.wld`
    /// (`TEDisplayDoll.WriteExtraData` `TEDisplayDoll.cs:157-215` /
    /// `ReadExtraData` `:217-278`): the nine equip slots, the nine dye slots,
    /// the misc slot and the pose byte.
    #[test]
    fn the_display_doll_payload_round_trips() {
        let mut equip: [Option<WldTeItem>; 9] = std::array::from_fn(|_| None);
        equip[0] = Some(item(75, 42, 250));
        equip[8] = Some(item(1000, 0, 1));
        let mut dye: [Option<WldTeItem>; 9] = std::array::from_fn(|_| None);
        dye[3] = Some(item(3454, 0, 1));
        let records = vec![entity(
            3,
            0,
            10,
            10,
            WldTeExtra::DisplayDoll {
                equip,
                dye,
                misc: Some(item(24, 0, 1)),
                pose: 200,
            },
        )];
        let bytes = section(&records);
        let (read_back, pos) = read_at(&bytes, VER);
        assert_eq!(read_back.as_ref(), Some(&records), "the doll survives");
        assert_eq!(pos, bytes.len(), "the payload length matches");
    }

    /// S1-L-7a — the doll's byte layout is the C#'s: the equip and dye
    /// presence bitsBytes, the pose byte and the third bitsByte (the misc
    /// slot, the ninth equip and the ninth dye), then the present items.
    #[test]
    fn the_display_doll_payload_is_hand_computed() {
        let mut equip: [Option<WldTeItem>; 9] = std::array::from_fn(|_| None);
        equip[0] = Some(item(75, 42, 250));
        equip[8] = Some(item(1000, 0, 1));
        let mut dye: [Option<WldTeItem>; 9] = std::array::from_fn(|_| None);
        dye[3] = Some(item(3454, 0, 1));
        let records = vec![entity(
            3,
            0,
            10,
            10,
            WldTeExtra::DisplayDoll {
                equip,
                dye,
                misc: Some(item(24, 0, 1)),
                pose: 200,
            },
        )];
        let bytes = section(&records);
        // The section's count (4 bytes) and the record head (9 bytes) come
        // first; the payload follows.
        let payload = &bytes[13..];
        assert_eq!(payload[0], 0b0000_0001, "the equip presence byte");
        assert_eq!(payload[1], 0b0000_1000, "the dye presence byte");
        assert_eq!(payload[2], 200, "the pose byte");
        assert_eq!(
            payload[3],
            0b0000_0011,
            "the misc bitsByte: the misc slot and the ninth equip (the ninth dye is empty)"
        );
        // The present items (`short type, byte prefix, short stack`): the
        // equip 0, the equip 8, the dye 3 and the misc.
        assert_eq!(&payload[4..6], &i16_bytes(75));
        assert_eq!(payload[6], 42);
        assert_eq!(&payload[7..9], &i16_bytes(250));
        assert_eq!(&payload[9..11], &i16_bytes(1000));
        assert_eq!(payload[11], 0);
        assert_eq!(&payload[12..14], &i16_bytes(1));
        assert_eq!(&payload[14..16], &i16_bytes(3454));
        assert_eq!(payload[16], 0);
        assert_eq!(&payload[17..19], &i16_bytes(1));
        assert_eq!(&payload[19..21], &i16_bytes(24));
        assert_eq!(payload[21], 0);
        assert_eq!(&payload[22..24], &i16_bytes(1));
        assert_eq!(payload.len(), 24, "the payload length");
    }

    #[test]
    fn test_DW_5_3_a_record_head_is_hand_computed() {
        // `TileEntity.Write` + `WriteInner` (`TileEntity.cs:173-197`): type,
        // id, x, y — then the kind's payload. The head is 9 bytes.
        let want = [
            &[1u8][..],
            &0i32.to_le_bytes()[..],
            &10i16.to_le_bytes()[..],
            &11i16.to_le_bytes()[..],
            &75i16.to_le_bytes()[..],
            &[42u8][..],
            &250i16.to_le_bytes()[..],
        ]
        .concat();
        let bytes = section(&[entity(
            1,
            0,
            10,
            11,
            WldTeExtra::Item {
                item: item(75, 42, 250),
            },
        )]);
        assert_eq!(&bytes[..4], &1i32.to_le_bytes()[..], "`i32 count` first");
        assert_eq!(&bytes[4..], want, "then the record");
    }

    #[test]
    fn test_DW_5_3_the_stored_ids_are_discarded_and_reassigned() {
        // `LoadTileEntities:3385`: a file's ids are read, dropped and
        // replaced by 0..count-1 in file order.
        let mut world = frame_world();
        let bytes = [
            &2i32.to_le_bytes()[..],
            &head(1, 7, 10, 10)[..],
            &75i16.to_le_bytes()[..],
            &[0u8][..],
            &1i16.to_le_bytes()[..],
            // The second record's anchor is frameX 36 on the same tile kind,
            // so it stays in the books (`TEItemFrame.ValidTile`).
            &head(1, 42, 10, 11)[..],
            &76i16.to_le_bytes()[..],
            &[1u8][..],
            &2i16.to_le_bytes()[..],
        ]
        .concat();
        let (records, pos) = read_at(&bytes, VER);
        assert_eq!(pos, bytes.len());
        let records = records.expect("reads");
        assert_eq!(records[0].id, 7, "the codec keeps what the file carried");
        assert_eq!(records[1].id, 42);
        apply_loaded(&mut world, &records);
        let ids: Vec<u32> = world.tile_entities.live_entities().map(|e| e.id).collect();
        assert_eq!(ids, vec![0, 1], "the load reassigns sequentially");
        // Both anchors are valid tiles here, so both survive — and the counter
        // still ends at the record count.
        assert_eq!(world.tile_entities.live_entities().count(), 2);
        assert_eq!(world.tile_entities.next_id(), 2);
    }

    #[test]
    fn test_DW_5_3_next_id_is_the_record_count_after_load() {
        // `TileEntity.TileEntitiesNextID = num` (`LoadTileEntities:3392`): the
        // counter ends at the record count, not at the survivor count.
        let mut world = frame_world();
        let records = vec![
            entity(
                1,
                0,
                10,
                10,
                WldTeExtra::Item {
                    item: item(75, 0, 1),
                },
            ),
            // (30, 30) is air: the anchor check drops this one.
            entity(
                1,
                1,
                30,
                30,
                WldTeExtra::Item {
                    item: item(75, 0, 1),
                },
            ),
        ];
        apply_loaded(&mut world, &records);
        assert_eq!(world.tile_entities.live_entities().count(), 1);
        assert_eq!(
            world.tile_entities.next_id(),
            2,
            "the counter keeps the count"
        );
    }

    #[test]
    fn test_DW_5_3_the_hat_rack_and_item_frame_payloads_survive() {
        // The two ported payload shapes ride the record, not just the stub's
        // standalone helpers: bitsByte + 5 + 5 for the rack, the unconditional
        // triple for the frame.
        let rack = entity(
            5,
            0,
            5,
            5,
            WldTeExtra::HatRack {
                items: [Some(item(100, 1, 1)), Some(item(200, 2, 2))],
                dyes: [Some(item(3454, 0, 1)), None],
            },
        );
        let frame = entity(
            1,
            1,
            10,
            10,
            WldTeExtra::Item {
                item: item(75, 42, 250),
            },
        );
        let bytes = section(&[rack.clone(), frame.clone()]);
        let (back, pos) = read_at(&bytes, VER);
        assert_eq!(back, Some(vec![rack, frame]));
        assert_eq!(pos, bytes.len());
        // The air item holder still writes its triple (5 bytes after the
        // 9-byte head): `TEItemFrame.WriteExtraData` is unconditional.
        let air = section(&[entity(
            1,
            0,
            10,
            10,
            WldTeExtra::Item {
                item: item(0, 0, 0),
            },
        )]);
        let want = [
            &[1u8][..],
            &0i32.to_le_bytes()[..],
            &10i16.to_le_bytes()[..],
            &10i16.to_le_bytes()[..],
            &0i16.to_le_bytes()[..],
            &[0u8][..],
            &0i16.to_le_bytes()[..],
        ]
        .concat();
        assert_eq!(&air[4..], want);
        assert_eq!(air.len(), 4 + 14);
    }

    #[test]
    fn test_DW_5_3_an_invalid_anchor_tile_drops_the_entity() {
        // `LoadTileEntities:3400-3403`: `CheckValidTile` failures are removed.
        // A hat rack tile at a non-anchor frame (frameX 18) is not its own
        // anchor, and a bare rock tile is not a frame tile at all.
        let mut world = hat_rack_world();
        world.tile_mut(5, 5).unwrap().frame_x = 18;
        let records = vec![entity(
            5,
            0,
            5,
            5,
            WldTeExtra::HatRack {
                items: [None, None],
                dyes: [None, None],
            },
        )];
        apply_loaded(&mut world, &records);
        assert!(world.tile_entities.get_at(5, 5).is_none(), "frameX 18");

        let mut world = frame_world();
        let records = vec![entity(
            1,
            0,
            2,
            2,
            WldTeExtra::Item {
                item: item(75, 0, 1),
            },
        )];
        apply_loaded(&mut world, &records);
        assert!(world.tile_entities.get_at(2, 2).is_none(), "no frame tile");
    }

    #[test]
    fn test_DW_5_3_an_entity_outside_the_world_is_dropped() {
        // `WorldGen.InWorld(x, y, 1)` (`LoadTileEntities:3396`): the one-tile
        // margin. (0, 0) fails it; so does (31, 31) on a 32-wide world.
        let mut world = frame_world();
        let records = vec![
            entity(
                1,
                0,
                0,
                0,
                WldTeExtra::Item {
                    item: item(75, 0, 1),
                },
            ),
            entity(
                1,
                1,
                31,
                31,
                WldTeExtra::Item {
                    item: item(75, 0, 1),
                },
            ),
            // Inside the margin but not on a frame tile — dropped below.
            entity(
                1,
                2,
                10,
                10,
                WldTeExtra::Item {
                    item: item(75, 0, 1),
                },
            ),
        ];
        apply_loaded(&mut world, &records);
        let live: Vec<(i16, i16)> = world
            .tile_entities
            .live_entities()
            .map(|e| (e.x, e.y))
            .collect();
        assert_eq!(live, vec![(10, 10)]);
    }

    #[test]
    fn test_DW_5_3_a_same_position_record_replaces_the_earlier_one() {
        // `LoadTileEntities:3386-3389`: `TryGetAt` finds the earlier entity and
        // `Remove` takes it out before the new one lands, so the position holds
        // exactly one entity and the id book keeps both slots.
        let mut world = frame_world();
        let first = entity(
            1,
            0,
            10,
            10,
            WldTeExtra::Item {
                item: item(75, 0, 1),
            },
        );
        let second = entity(
            1,
            1,
            10,
            10,
            WldTeExtra::Item {
                item: item(200, 3, 4),
            },
        );
        apply_loaded(&mut world, &[first, second.clone()]);
        assert_eq!(world.tile_entities.live_entities().count(), 1);
        assert_eq!(world.tile_entities.next_id(), 2);
        let kept = world.tile_entities.get_at(10, 10).expect("kept");
        assert_eq!(kept.data, second_extra_data(), "the later record wins");
    }

    /// `second`'s payload as the store holds it.
    fn second_extra_data() -> TeData {
        TeData::Item(Some(TeItem {
            kind: 200,
            prefix: 3,
            stack: 4,
        }))
    }

    #[test]
    fn test_DW_5_3_the_written_section_reads_back_itself() {
        // The save half over the live store: `from_world` → `write` → `read`.
        let mut world = hat_rack_world();
        apply_loaded(
            &mut world,
            &[
                entity(
                    5,
                    0,
                    5,
                    5,
                    WldTeExtra::HatRack {
                        items: [Some(item(100, 1, 1)), None],
                        dyes: [None, Some(item(3454, 0, 1))],
                    },
                ),
                entity(
                    1,
                    1,
                    10,
                    10,
                    WldTeExtra::Item {
                        item: item(75, 42, 250),
                    },
                ),
            ],
        );
        let records = from_world(&world);
        let bytes = section(&records);
        let (back, pos) = read_at(&bytes, VER);
        assert_eq!(back, Some(records));
        assert_eq!(pos, bytes.len());
    }

    /// Documented deviation: `SaveTileEntities:3369-3372` walks
    /// `Dictionary<int, TileEntity> ByID` in slot order; a `Remove` frees a
    /// slot and the next `Add` reuses it (`TileEntity.cs:82`, `:118-133`).
    /// The port's `by_id` is a dense `Vec` indexed by id, so `live_entities`
    /// (and hence `from_world`) emits ascending ids even after a remove +
    /// re-place. This pins the order so the deviation stays explicit: the
    /// live ids are 1 and 2, emitted [1, 2], where the C# would enumerate
    /// [2, 1] (id 2 in the freed slot of id 0).
    #[test]
    fn from_world_emits_ascending_ids_not_dictionary_slot_order() {
        let mut world = frame_world();
        apply_loaded(
            &mut world,
            &[
                entity(1, 0, 10, 10, WldTeExtra::Item { item: item(0, 0, 0) }),
                entity(1, 1, 10, 11, WldTeExtra::Item { item: item(0, 0, 0) }),
            ],
        );
        // Free id 0's slot, then re-place at the same position: the next id
        // is 2 (`AssignNewID`), the freed slot is not reused by the port.
        assert!(world.tile_entities.remove_at(10, 10).is_some());
        let new_id = world
            .tile_entities
            .place_unchecked(TeKind::ItemFrame, 10, 10);
        assert_eq!(new_id, 2);
        let ids: Vec<i32> = from_world(&world).iter().map(|r| r.id).collect();
        assert_eq!(ids, vec![1, 2], "ascending id order, not ByID slot order");
    }

    // --- DW-5.4: the parse-and-discard skip-reads -------------------------

    #[test]
    fn test_DW_5_4_a_display_doll_record_is_skipped_and_the_cursor_lands_on_the_next_record() {
        // A hand-coded `TEDisplayDoll` record (`ReadExtraData:217-278`) with a
        // trailer behind it: the reader consumes exactly the doll's bytes, so
        // the cursor lands on the next record — the byte-offset assertion the
        // `tile_entities.rs:726` precedent sets.
        //
        // Presence: equip bits 0 and 2, dye bits 1 and (through the third
        // bitsByte's bit 2) 8, misc slot 0 → five triples.
        let mut stream = Vec::new();
        stream.extend_from_slice(&2i32.to_le_bytes());
        stream.extend_from_slice(&head(3, 11, 5, 6));
        stream.push(0b0000_0101); // equip presence
        stream.push(0b0000_0010); // dye presence
        stream.push(3); // the pose byte (`>= 307`)
        stream.push(0b0000_0101); // misc presence: bit 0 and bit 2
        for (kind, prefix, stack) in [
            (75i16, 1u8, 1i16),
            (76, 2, 2),   // equip slots 0 and 2
            (3454, 0, 1), // dye slot 1
            (3460, 1, 1), // dye slot 8 (the third bitsByte's bit 2)
            (150, 0, 5),  // misc slot 0
        ] {
            stream.extend_from_slice(&kind.to_le_bytes());
            stream.push(prefix);
            stream.extend_from_slice(&stack.to_le_bytes());
        }
        // A second record behind the doll proves where the cursor stopped.
        stream.extend_from_slice(&head(0, 12, 7, 8));
        stream.extend_from_slice(&7i16.to_le_bytes());
        let doll_end = stream.len();
        let trailer = b"TRAILER";
        stream.extend_from_slice(trailer);

        let (records, pos) = read_at(&stream, VER);
        let records = records.expect("reads");
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].ty, 3);
        // S1-L-7a: the doll keeps its contents (the C# writes them back).
        match &records[0].extra {
            WldTeExtra::DisplayDoll { equip, dye, misc, pose } => {
                assert_eq!(*pose, 3);
                assert_eq!(equip[0].as_ref().map(|i| (i.kind, i.prefix, i.stack)), Some((75, 1, 1)));
                assert_eq!(equip[2].as_ref().map(|i| (i.kind, i.prefix, i.stack)), Some((76, 2, 2)));
                assert_eq!(dye[1].as_ref().map(|i| (i.kind, i.prefix, i.stack)), Some((3454, 0, 1)));
                assert_eq!(dye[8].as_ref().map(|i| (i.kind, i.prefix, i.stack)), Some((3460, 1, 1)));
                assert_eq!(misc.as_ref().map(|i| (i.kind, i.prefix, i.stack)), Some((150, 0, 5)));
            }
            other => panic!("the doll's payload: {other:?}"),
        }
        assert_eq!(records[1].ty, 0, "the dummy behind it parsed");
        assert_eq!(records[1].extra, WldTeExtra::Dummy { npc: 7 });
        assert_eq!(pos, doll_end, "the cursor lands on the next record");
        assert_eq!(&stream[pos..], trailer);
    }

    #[test]
    fn test_DW_5_4_the_doll_skip_is_version_gated() {
        // `gameVersion >= 307` reads the pose byte and `>= 308` the third
        // bitsByte (`TEDisplayDoll.cs:221-229`), so an older file's record is
        // shorter by exactly those bytes — the skip must follow the same gates.
        fn doll_stream(version: i32) -> Vec<u8> {
            let mut v = Vec::new();
            v.extend_from_slice(&1i32.to_le_bytes());
            v.extend_from_slice(&head(3, 0, 1, 1));
            v.push(0b0000_0001); // equip slot 0 present
            v.push(0); // no dyes
            if version >= 307 {
                v.push(3); // the pose byte
            }
            if version >= 308 {
                v.push(0); // no misc slots
            }
            v.extend_from_slice(&75i16.to_le_bytes());
            v.push(0);
            v.extend_from_slice(&1i16.to_le_bytes());
            v.push(9); // a marker the reader must land on
            v
        }
        // The payload is 7 bytes below 307 (two presence bytes + one triple),
        // 8 from 307 (the pose byte) and 9 from 308 (the third bitsByte) —
        // the skip must consume exactly that, and then land on the marker.
        for (version, payload_len) in [(306, 7), (307, 8), (VER, 9)] {
            let stream = doll_stream(version);
            let (records, pos) = read_at(&stream, version);
            let records = records.expect("reads");
            assert_eq!(records.len(), 1, "version {version}");
            assert!(matches!(
                records[0].extra,
                WldTeExtra::DisplayDoll { .. }
            ));
            assert_eq!(
                pos,
                4 + 9 + payload_len,
                "version {version} consumes its own payload"
            );
            assert_eq!(stream[pos], 9, "version {version} lands on the marker");
        }
    }

    /// `gameVersion == 311`'s displaced ninth equip slot
    /// (`TEDisplayDoll.cs:230-235`: `flag = bitsByte3[1]; bitsByte3[1] = false;`
    /// and `:271-277`: the tail read of `_equip[8]`). The same bytes mean the
    /// other thing on 326, where bit 1 is equip slot 8 read in the equip loop —
    /// so this pins the version gate, not just the payload length.
    #[test]
    fn test_DW_5_4_the_311_doll_reads_the_displaced_equip_slot() {
        let mut stream = Vec::new();
        stream.extend_from_slice(&1i32.to_le_bytes());
        stream.extend_from_slice(&head(3, 0, 1, 1));
        stream.push(0); // `bitsByte`: no equip slot below 8
        stream.push(0); // `bitsByte2`: no dye slot below 8
        stream.push(3); // the pose byte (`>= 307`)
        stream.push(0b0000_0011); // bit 0 = `_misc[0]`, bit 1 = the displaced equip
        stream.extend_from_slice(&triple(150, 0, 5)); // `_misc[0]`
        stream.extend_from_slice(&triple(75, 1, 1)); // the displaced `_equip[8]`
        stream.push(9); // a marker the reader must land on
        let doll_end = stream.len() - 1;

        let (records, pos) = read_at(&stream, 311);
        let records = records.expect("reads");
        assert_eq!(records.len(), 1);
        match &records[0].extra {
            WldTeExtra::DisplayDoll {
                equip, dye, misc, pose,
            } => {
                assert_eq!(*pose, 3);
                assert!(
                    equip[..8].iter().all(|slot| slot.is_none()),
                    "311 keeps bits 0..7 of the equip mask"
                );
                assert_eq!(
                    equip[8].as_ref().map(|i| (i.kind, i.prefix, i.stack)),
                    Some((75, 1, 1)),
                    "the ninth equip slot comes from the tail"
                );
                assert!(dye.iter().all(|slot| slot.is_none()));
                assert_eq!(
                    misc.as_ref().map(|i| (i.kind, i.prefix, i.stack)),
                    Some((150, 0, 5)),
                    "the misc slot is read before the tail item"
                );
            }
            other => panic!("the doll's payload: {other:?}"),
        }
        // Two presence bytes + pose + third bitsByte + the two triples.
        assert_eq!(pos, 4 + 9 + 4 + 5 + 5, "the cursor is past the tail triple");
        assert_eq!(pos, doll_end);
        assert_eq!(stream[pos], 9, "lands on the marker");

        // The control: on 326 bit 1 is equip slot 8 (the `256` arm of
        // `num = (byte)bitsByte | (bitsByte3[1] ? 256 : 0)`), so the triples
        // swap owners — same bytes, same length, other parse.
        let (records, pos326) = read_at(&stream, VER);
        let records = records.expect("reads");
        match &records[0].extra {
            WldTeExtra::DisplayDoll { equip, misc, .. } => {
                assert_eq!(
                    equip[8].as_ref().map(|i| (i.kind, i.prefix, i.stack)),
                    Some((150, 0, 5)),
                    "326 reads the first triple into the equip row"
                );
                assert_eq!(
                    misc.as_ref().map(|i| (i.kind, i.prefix, i.stack)),
                    Some((75, 1, 1))
                );
            }
            other => panic!("the doll's payload: {other:?}"),
        }
        assert_eq!(pos326, doll_end);
    }

    #[test]
    fn test_DW_5_4_a_dummy_and_a_sensor_record_ride_the_same_stream() {
        // The plan names the dummy and the sensor beside the doll: their
        // payloads are ported, so they ride the same stream and the cursor
        // still lands exactly at the end.
        let mut stream = Vec::new();
        stream.extend_from_slice(&3i32.to_le_bytes());
        // The doll first: three cleared bitsBytes and the pose.
        stream.extend_from_slice(&head(3, 4, 1, 1));
        stream.extend_from_slice(&[0, 0, 0, 0]);
        // Then the dummy (`short npc`) and the sensor (`byte check, bool on`).
        stream.extend_from_slice(&head(0, 5, 2, 2));
        stream.extend_from_slice(&(-1i16).to_le_bytes());
        stream.extend_from_slice(&head(2, 6, 3, 3));
        stream.push(4); // the wire byte for Water (store index SENSOR_WATER = 3; the enum's Lava is 5)
        stream.push(1); // On
        let trailer = b"END";
        stream.extend_from_slice(trailer);

        let (records, pos) = read_at(&stream, VER);
        let records = records.expect("reads");
        assert_eq!(
            records.iter().map(|r| r.ty).collect::<Vec<_>>(),
            vec![3, 0, 2]
        );
        assert_eq!(
            records[1].extra,
            WldTeExtra::Dummy { npc: -1 },
            "−1 = no dummy spawned"
        );
        assert_eq!(records[2].extra, WldTeExtra::Logic { check: 4, on: true });
        assert_eq!(pos, stream.len() - trailer.len());
        assert_eq!(&stream[pos..], trailer);
    }

    /// A raw out-of-range logic-check save byte 255 survives a `.wld`
    /// load/save round trip: the C# casts the byte straight to the enum and
    /// writes it back with no range check (`logicCheck =
    /// (LogicCheckType)reader.ReadByte()`, `TELogicSensor.cs:394`;
    /// `writer.Write((byte)logicCheck)`, `:385`). Wire 0 (`None`) must stay 0
    /// and must not collapse into 255 or vice versa.
    #[test]
    fn a_raw_255_logic_check_survives_a_wld_resave() {
        let mut world = World::new("t".into(), 32, 32);
        for x in [5i32, 6] {
            let i = world.index(x, 5);
            world.tiles[i] = Tile {
                kind: 423,
                ..Default::default()
            };
            world.tiles[i].flags |= FLAG_ACTIVE;
        }
        let records = vec![
            entity(2, 0, 5, 5, WldTeExtra::Logic { check: 255, on: true }),
            entity(2, 1, 6, 5, WldTeExtra::Logic { check: 0, on: false }),
        ];
        apply_loaded(&mut world, &records);
        let saved = from_world(&world);
        assert_eq!(saved, records, "both check bytes round-trip through the books");
        let bytes = section(&saved);
        // Count (4) + first record head (9) → the first payload's check byte.
        assert_eq!(bytes[13], 255, "raw 255 is written back verbatim");
        // Second record: 4 + 9 + check/on (2) + head (9) = its payload byte.
        assert_eq!(bytes[24], 0, "wire 0 (None) stays 0");
        let (back, pos) = read_at(&bytes, VER);
        assert_eq!(back, Some(saved));
        assert_eq!(pos, bytes.len());
    }

    #[test]
    fn test_DW_5_4_the_skipped_doll_leaves_the_books_on_load() {
        // S1-L-7a: the doll's entity is kept — the C# writes the doll with
        // its contents (`TEDisplayDoll.WriteExtraData` `:157-215`).
        let mut world = doll_world();
        let mut equip: [Option<WldTeItem>; 9] = std::array::from_fn(|_| None);
        equip[0] = Some(item(75, 0, 1));
        apply_loaded(
            &mut world,
            &[
                entity(
                    3,
                    0,
                    10,
                    10,
                    WldTeExtra::DisplayDoll {
                        equip,
                        dye: std::array::from_fn(|_| None),
                        misc: None,
                        pose: 200,
                    },
                ),
                entity(
                    1,
                    1,
                    10,
                    11,
                    WldTeExtra::Item {
                        item: item(75, 0, 1),
                    },
                ),
            ],
        );
        assert_eq!(world.tile_entities.live_entities().count(), 2);
        assert_eq!(
            world.tile_entities.get_at(10, 10).map(|e| e.kind),
            Some(TeKind::DisplayDoll)
        );
        // The id slots still count every record read.
        assert_eq!(world.tile_entities.next_id(), 2);
    }

    #[test]
    fn test_DW_5_4_the_empty_doll_form_stays_parseable() {
        // S1-L-7a: the empty doll re-emits the cleared bitsBytes and the
        // pose byte, so the stream stays in step.
        let bytes = section(&[entity(
            3,
            0,
            1,
            1,
            WldTeExtra::DisplayDoll {
                equip: std::array::from_fn(|_| None),
                dye: std::array::from_fn(|_| None),
                misc: None,
                pose: 0,
            },
        )]);
        let want = [
            &[3u8][..],
            &0i32.to_le_bytes()[..],
            &1i16.to_le_bytes()[..],
            &1i16.to_le_bytes()[..],
            &[0u8, 0, 0, 0][..], // two cleared presence bytes, the pose, the misc
        ]
        .concat();
        assert_eq!(&bytes[4..], want);
        let (back, pos) = read_at(&bytes, VER);
        assert!(matches!(
            back.map(|v| v[0].extra.clone()),
            Some(WldTeExtra::DisplayDoll { .. })
        ));
        assert_eq!(pos, bytes.len());
    }

    #[test]
    fn test_DW_5_4_an_unknown_type_byte_refuses_the_section() {
        // `GenerateInstance(id)` returns null outside 0..10
        // (`TileEntitiesManager.cs:65-72`) and the C# dies on the null.
        let mut stream = Vec::new();
        stream.extend_from_slice(&1i32.to_le_bytes());
        stream.extend_from_slice(&head(11, 0, 1, 1));
        assert!(read_at(&stream, VER).0.is_none());
        let mut stream = Vec::new();
        stream.extend_from_slice(&1i32.to_le_bytes());
        stream.extend_from_slice(&head(255, 0, 1, 1));
        assert!(read_at(&stream, VER).0.is_none());
    }

    // --- the defensive arms -----------------------------------------------

    #[test]
    fn a_negative_count_reads_as_no_entities() {
        // `for (int i = 0; i < num; i++)` (`WorldFile.cs:3382`) runs zero times
        // for a negative count, and the load continues. The C# then stores the
        // negative value itself in `TileEntity.TileEntitiesNextID = num`
        // (`WorldFile.cs:3392`), so its next `AssignNewID()` returns -1.
        // Documented deviation: the port's `TileEntities::next_id` is an
        // unsigned counter and the count is not carried past `read`, so
        // `apply_loaded` leaves `next_id` at 0. The zero iterations and the
        // continued load match the C#; the counter value does not.
        assert_eq!(read_at(&(-1i32).to_le_bytes(), VER).0, Some(Vec::new()));
        let mut world = World::new("t".into(), 32, 32);
        apply_loaded(&mut world, &[]);
        assert_eq!(world.tile_entities.next_id(), 0, "the port's u32 counter stays 0");
    }

    /// The item triple's five wire bytes (`short type, byte prefix, short stack`).
    fn triple(kind: i16, prefix: u8, stack: i16) -> Vec<u8> {
        [
            &kind.to_le_bytes()[..],
            &[prefix][..],
            &stack.to_le_bytes()[..],
        ]
        .concat()
    }

    /// The smallest valid `WriteExtraData` payload per kind — exactly the shapes
    /// [`read_extra`] parses, so dropping its last byte leaves a payload that is
    /// short by one and otherwise well formed.
    fn minimal_payload(ty: u8) -> Vec<u8> {
        match ty {
            // `TETrainingDummy`: `(short)npc`.
            0 => (-1i16).to_le_bytes().to_vec(),
            // The one-triple item holders (item frame, rack, platter, jar).
            1 | 4 | 6 | 8 => triple(75, 0, 1),
            // `TELogicSensor`: `(byte)logicCheck`, then `On`.
            2 => vec![4, 1],
            // `TEDisplayDoll` on `VER`: two cleared presence bytes, the pose and
            // a cleared third bitsByte.
            3 => vec![0, 0, 3, 0],
            // `TEHatRack`: a presence byte with no slot set.
            5 => vec![0],
            // The leashed anchors' `(short)itemType`.
            9 | 10 => 4743i16.to_le_bytes().to_vec(),
            // `TETeleportationPylon`: no extra data at all.
            _ => Vec::new(),
        }
    }

    #[test]
    fn a_truncated_payload_is_refused_at_every_kind() {
        // A record head followed by its kind's payload cut short by one byte:
        // every kind that has a payload refuses at its own short read, and the
        // pylon — which has none — reads. The untruncated fixture is checked
        // first, so a refusal is the truncation's and not a bad fixture's.
        for ty in 0..=10u8 {
            let full = minimal_payload(ty);
            let mut whole = Vec::new();
            whole.extend_from_slice(&1i32.to_le_bytes());
            whole.extend_from_slice(&head(ty, 0, 1, 1));
            whole.extend_from_slice(&full);
            assert_eq!(
                read_at(&whole, VER).0.map(|v| v.len()),
                Some(1),
                "type {ty}: the untruncated fixture parses"
            );

            let mut short = full;
            short.pop(); // drop the record's last payload byte
            let mut stream = Vec::new();
            stream.extend_from_slice(&1i32.to_le_bytes());
            stream.extend_from_slice(&head(ty, 0, 1, 1));
            stream.extend_from_slice(&short);
            let (records, _) = read_at(&stream, VER);
            if ty == 7 {
                assert_eq!(
                    records.map(|v| v.len()),
                    Some(1),
                    "the pylon carries no extra data"
                );
            } else {
                assert!(records.is_none(), "type {ty} short read");
            }
        }
    }

    #[test]
    fn a_hostile_count_does_not_allocate() {
        assert!(read_at(&i32::MAX.to_le_bytes(), VER).0.is_none());
    }

    #[test]
    fn the_anchor_item_type_round_trips_as_a_short() {
        // `TELeashedEntityAnchorWithItem.cs:12-21` writes a bare `short`, and
        // the store carries it as the wider `Anchor(i32)` — the file decides
        // the width.
        let bytes = section(&[entity(9, 0, 1, 1, WldTeExtra::Anchor { item_type: 4743 })]);
        let want = [
            &[9u8][..],
            &0i32.to_le_bytes()[..],
            &1i16.to_le_bytes()[..],
            &1i16.to_le_bytes()[..],
            &4743i16.to_le_bytes()[..],
        ]
        .concat();
        assert_eq!(&bytes[4..], want);
        let (back, pos) = read_at(&bytes, VER);
        assert_eq!(
            back.map(|v| v[0].extra.clone()),
            Some(WldTeExtra::Anchor { item_type: 4743 })
        );
        assert_eq!(pos, bytes.len());
    }

    #[test]
    fn the_air_triple_maps_to_the_stores_air_item() {
        // The bijection: an all-zero triple is the port's air, and every other
        // triple is kept verbatim — so any file round-trips byte-exactly.
        let mut world = frame_world();
        // A weapons rack tile (471) at (5, 5): `frameY == 0 && frameX % 54 == 0`.
        let i = world.index(5, 5);
        world.tiles[i] = Tile {
            kind: 471,
            frame_x: 54,
            ..Default::default()
        };
        world.tiles[i].flags |= FLAG_ACTIVE;
        apply_loaded(
            &mut world,
            &[
                entity(
                    1,
                    0,
                    10,
                    10,
                    WldTeExtra::Item {
                        item: item(0, 0, 0),
                    },
                ),
                entity(
                    4,
                    1,
                    5,
                    5,
                    WldTeExtra::Item {
                        item: item(500, 0, 0),
                    },
                ),
            ],
        );
        // A weapons rack tile (471) at (5, 5): `frameY == 0 && frameX % 54 == 0`.
        let air = world.tile_entities.get_at(10, 10).expect("kept");
        assert_eq!(air.data, TeData::Item(None));
        let kept = world.tile_entities.get_at(5, 5).expect("kept");
        assert_eq!(
            kept.data,
            TeData::Item(Some(TeItem {
                kind: 500,
                prefix: 0,
                stack: 0
            }))
        );
        // Both write their triple back out unchanged.
        let bytes = section(&from_world(&world));
        let (back, pos) = read_at(&bytes, VER);
        assert_eq!(back, Some(from_world(&world)));
        assert_eq!(pos, bytes.len());
    }

    // --- DW-5.7: the registry flip in one framed file ---------------------

    #[test]
    fn test_DW_5_7_all_four_sections_participate_in_one_framed_file() {
        // The four sections of this phase, plus the two landed before them, in
        // one `.wld`: `to_bytes` writes them all and `load_sections` reads them
        // all back through the end-offset check.
        let mut world = frame_world();
        // A sign tile at (2, 2) so the sign survives its load fix-up.
        let i = world.index(2, 2);
        world.tiles[i] = Tile {
            kind: 55,
            ..Default::default()
        };
        world.tiles[i].flags |= FLAG_ACTIVE;
        crate::wld::sections::signs::apply_loaded(
            &mut world,
            &[crate::wld::sections::WldSign {
                text: "hi".into(),
                x: 2,
                y: 2,
            }],
        );
        crate::wld::sections::pressure_plates::apply_loaded(
            &mut world,
            &[crate::wld::sections::WldPressurePlate { x: 3, y: 4 }],
        );
        crate::wld::sections::tile_entities::apply_loaded(
            &mut world,
            &[entity(
                1,
                0,
                10,
                10,
                WldTeExtra::Item {
                    item: item(75, 0, 1),
                },
            )],
        );
        let mut bag = SectionData::default();
        bag.signs = crate::wld::sections::signs::from_world(&world);
        bag.pressure_plates = crate::wld::sections::pressure_plates::from_world(&world);
        bag.tile_entities = crate::wld::sections::tile_entities::from_world(&world);
        bag.town_rooms = vec![crate::wld::sections::WldTownRoom {
            npc_id: 17,
            x: 40,
            y: 41,
        }];
        let file = crate::wld::to_bytes(&world, &bag, 1).expect("writes");
        let table = crate::wld::SectionTable::open(&file).expect("opens");
        let loaded = crate::wld::load_sections(&table).expect("walks its sections");
        assert_eq!(loaded.signs, bag.signs);
        assert_eq!(loaded.pressure_plates, bag.pressure_plates);
        assert_eq!(loaded.tile_entities, bag.tile_entities);
        assert_eq!(loaded.town_rooms, bag.town_rooms);

        // …and the flip is visible: pointers 3..8 are real codecs, and Phase 6
        // (bestiary/creative powers) flipped 9..10, so every section's codec
        // has landed.
        for def in crate::wld::sections::DEFS {
            assert!(
                (def.implemented)(),
                "pointer {} ({}) has no reader",
                def.pointer,
                def.name
            );
        }
        for def in crate::wld::sections::SAVE_DEFS {
            assert!(
                (def.implemented)() || (def.empty)(&bag),
                "pointer {} has no writer but carries data",
                def.pointer
            );
        }
    }

    /// The house rule's citation probe.
    #[test]
    fn test_DW_5_5_the_citations_are_present() {
        let src = include_str!("tile_entities.rs");
        assert!(src.contains("WorldFile.cs:3364"), "the writer's anchor");
        assert!(src.contains("WorldFile.cs:3377"), "the reader's anchor");
        for anchor in [
            "// `LoadTileEntities:3377-3392`",
            "// `SaveTileEntities:3364-3375`",
            "// `LoadTileEntities:3377-3419`",
            "// `LoadTileEntities:3393-3404`",
            "// `LoadTileEntities:3396`",
            "// `TileEntity.Write` (`TileEntity.cs:173-175`)",
            "// `TEDisplayDoll.ReadExtraData` (`:217-278`)",
        ] {
            assert!(src.contains(anchor), "missing {anchor}");
        }
    }
}
