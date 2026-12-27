//! The tile-entity framework — `Terraria/DataStructures/TileEntity.cs` +
//! `TileEntitiesManager.cs` and the item-holding entity halves
//! (`GameContent/Tile_Entities/TEItemFrame.cs`, `TEWeaponsRack.cs`,
//! `TEFoodPlatter.cs`, `TEHatRack.cs`).
//!
//! Source map (line numbers into `decompiled/Terraria/`):
//! - registration order → the entity ids (`TileEntitiesManager.cs:26-39`):
//!   0 TrainingDummy, 1 ItemFrame, 2 LogicSensor, 3 DisplayDoll, 4
//!   WeaponsRack, 5 HatRack, 6 FoodPlatter, 7 TeleportationPylon, 8
//!   DeadCellsDisplayJar, 9 KiteAnchor, 10 CritterAnchor
//! - the `ByID`/`ByPosition` books (`TileEntity.cs:21-23`), the id assignment
//!   (`AssignNewID` `:39-42`)
//! - the per-TE `ValidTile` frame checks: ItemFrame (`TEItemFrame.cs:31-38`,
//!   tile 395, `frameY == 0 && frameX % 36 == 0`), WeaponsRack
//!   (`TEWeaponsRack.cs:33-36`, tile 471, `frameY == 0 && frameX % 54 == 0`),
//!   FoodPlatter (`TEFoodPlatter.cs:32-36`, tile 520, `frameY == 0`),
//!   HatRack (`TEHatRack.cs:407-411`, tile 475, `frameY == 0 &&
//!   frameX % 54 == 0`)
//! - the item wire/save shape: `short type, byte prefix, short stack`
//!   (`TEItemFrame.cs:47-56`), the HatRack presence bitsByte
//!   (`TEHatRack.cs:59-63`)
//! - the save/load record: `TileEntity.Write`/`Read` + `WriteInner`
//!   (`TileEntity.cs:173-197`) — the type byte, the StoredID, the position,
//!   then the TE's `WriteExtraData` — and the world-file section
//!   `SaveTileEntities`/`LoadTileEntities` (`WorldFile.cs:3364-3375` /
//!   `:3377-3419`)
//! - the save/load halves: the books' `ByID`-order iteration and the
//!   one-record insert (`SaveTileEntities:3368-3372` /
//!   `LoadTileEntities:3382-3391`), with the entity-level wire format itself in
//!   `crate::wld::sections::tile_entities`.
//!
//! Deviations (ANALYSIS "Tile entities (M7-TE-1)"): the behaviour halves —
//! the dummy hit tracking, the logic sensors, the pylon network, the display
//! doll rendering and the leashed anchors — are M7-TE-2; the food gate
//! (`ItemID.Sets.IsFood`) is applied by the caller; items here are the
//! `(type, prefix, stack)` triples the wire/save format carries, mapped to
//! the app's `ItemSlot`s at the UI layer. Two kinds ride the `.wld` without a
//! behaviour half: the display doll's payload is read and discarded (it has no
//! home in `TeData`, so its entity is not kept), and the kite/critter
//! anchors' `short itemType` is kept as `TeData::Anchor`.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::binio::{Reader, Writer};
use crate::world::World;

/// The `Item.Prefix(byte)` decode seam (`Item.cs:498-613`): every TE
/// `ReadExtraData` runs `item.netDefaults(short); item.Prefix(byte);
/// item.stack = short` (`TEItemFrame.cs:49-52` and its five twins). The
/// rollable-prefix tables and `TryGetPrefixStatMultipliersForItem` live in
/// `tr-app` (`prefix::roll_prefix` / `prefix::rollable_prefixes`), which
/// tr-core cannot depend on, so the app installs its validator once before
/// any world/network decode (`tr_core::tile_entities::set_te_prefix_validator`
/// is called by `tr_app::prefix::install_te_prefix_validator`). `None` (a
/// tr-core-only codec test) keeps only the type-0 clamp.
pub type TePrefixValidator = fn(u16, u8) -> u8;

static TE_PREFIX_VALIDATOR: OnceLock<TePrefixValidator> = OnceLock::new();

/// Installs tr-app's `Item.Prefix(byte)` validator for [`TeItem::read`] (the
/// first installed validator wins; calling it again with the same fn is a
/// no-op).
pub fn set_te_prefix_validator(validate: TePrefixValidator) {
    let _ = TE_PREFIX_VALIDATOR.set(validate);
}

/// The wire/save item triple (`TEItemFrame.WriteExtraData`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TeItem {
    pub kind: u16,
    pub prefix: u8,
    pub stack: u16,
}

impl TeItem {
    /// `Item.IsAir` (`Item.cs:379-389`): `type > 0 ? stack <= 0 : true`. The
    /// type is the signed wire `short`, so a negative type is air.
    pub fn is_air(&self) -> bool {
        (self.kind as i16) <= 0 || (self.stack as i16) <= 0
    }

    /// The exact all-zero triple — the port's "no item" (`new Item()`); an
    /// item with only a zero stack is *air* by [`Self::is_air`] but the C#
    /// `ReadExtraData` still stores its `type`/`prefix` verbatim
    /// (`TEItemFrame.cs:47-53`), so the C#-shape reads keep it as `Some`.
    fn is_zero(&self) -> bool {
        self.kind == 0 && self.prefix == 0 && self.stack == 0
    }

    /// `WriteExtraData`: `short type, byte prefix, short stack` little-endian.
    pub fn write(&self, w: &mut Writer) {
        w.i16(self.kind as i16);
        w.u8(self.prefix);
        w.i16(self.stack as i16);
    }

    pub fn read(r: &mut Reader<'_>) -> Option<Self> {
        let kind = net_defaults_kind(r.i16()?);
        let prefix = r.u8()?;
        let stack = r.i16()? as u16;
        // `ReadExtraData` runs `item.Prefix(prefix)` on the item after
        // `item.netDefaults(type)` (`TEItemFrame.cs:50-51`,
        // `Item.cs:498-613`): `Prefix(0)` returns false at once and a type-0
        // item has no rollable prefixes (`CanHavePrefixes` →
        // `GetRollablePrefixes() == null`, `Item.cs:487-490`, `:1096-1132`),
        // so a type clamped to air keeps the `ResetStats` prefix 0 instead of
        // the wire byte. Every other kind routes the byte through the
        // installed tr-app validator (`0` for a non-prefixable kind or a
        // prefix the kind's stat check rejects, `Item.cs:505-512`, `:558-562`).
        let prefix = if kind == 0 {
            0
        } else {
            TE_PREFIX_VALIDATOR
                .get()
                .map_or(prefix, |validate| validate(kind, prefix))
        };
        Some(Self {
            kind,
            prefix,
            stack,
        })
    }
}

/// `Item.netDefaults`'s negative-type remap (`Item.cs:1206-1362`): the
/// `-48..=-1` switch table. The Wire `short` is passed through
/// `item.netDefaults(reader.ReadInt16())` by every TE `ReadExtraData`
/// (`TEItemFrame.cs:50`, `TEWeaponsRack.cs:64`, `TEFoodPlatter.cs:51`,
/// `TEDeadCellsDisplayJar.cs:50`, `TEHatRack.cs:95/106`,
/// `TEDisplayDoll.cs:243/255/266/274`). The C# switch is NOT linear: `-1..=-18`
/// map 3521..3504, `-19..=-24` map 3764..3769, `-25..=-48` map 3503..3480. An
/// id below `-48` matches no case, so the item stays at its default (type 0).
/// A non-negative id goes through `SetDefaults(type)`: an id at or past
/// `ItemID.Count` (`6196`, `ItemID.cs:13936`) is forced to air (`type = 0`,
/// `Item.cs:40861-40864`), the same clamped 0.
fn net_defaults_kind(kind: i16) -> u16 {
    net_defaults_kind_i32(i32::from(kind))
}

/// [`net_defaults_kind`] over the raw `int` a legacy conversion carries
/// (`ConvertOldTileEntities:1147-1148`'s `frameX4 % 5000 - 100` fed to
/// `TEWeaponsRack.TryPlacing`'s `item.SetDefaults(type)`): the same legacy
/// switch (`-48..=-1` remapped), anything else `< 0` or `>= ItemID.Count`
/// folding to air 0 (`Item.cs:1206-1362`, `:40861-40864`).
pub(crate) fn net_defaults_kind_i32(kind: i32) -> u16 {
    const ITEM_ID_COUNT: i32 = 6196; // `ItemID.Count` (`ItemID.cs:13936`)
    const NEGATIVE: [u16; 48] = [
        // -1 .. -18
        3521, 3520, 3519, 3518, 3517, 3516, 3515, 3514, 3513, 3512, 3511, 3510, 3509, 3508, 3507,
        3506, 3505, 3504, // -19 .. -24
        3764, 3765, 3766, 3767, 3768, 3769, // -25 .. -48
        3503, 3502, 3501, 3500, 3499, 3498, 3497, 3496, 3495, 3494, 3493, 3492, 3491, 3490, 3489,
        3488, 3487, 3486, 3485, 3484, 3483, 3482, 3481, 3480,
    ];
    if kind < 0 {
        let idx = -i64::from(kind);
        if (1..=48).contains(&idx) {
            NEGATIVE[(idx - 1) as usize]
        } else {
            0
        }
    } else if kind >= ITEM_ID_COUNT {
        0
    } else {
        kind as u16
    }
}

/// The entity kinds in `TileEntitiesManager.RegisterAll` order — the enum
/// discriminant IS the network/save entity id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TeKind {
    TrainingDummy = 0,
    ItemFrame = 1,
    LogicSensor = 2,
    DisplayDoll = 3,
    WeaponsRack = 4,
    HatRack = 5,
    FoodPlatter = 6,
    TeleportationPylon = 7,
    DeadCellsDisplayJar = 8,
    KiteAnchor = 9,
    CritterAnchor = 10,
}

impl TeKind {
    pub fn from_id(id: u8) -> Option<Self> {
        Some(match id {
            0 => TeKind::TrainingDummy,
            1 => TeKind::ItemFrame,
            2 => TeKind::LogicSensor,
            3 => TeKind::DisplayDoll,
            4 => TeKind::WeaponsRack,
            5 => TeKind::HatRack,
            6 => TeKind::FoodPlatter,
            7 => TeKind::TeleportationPylon,
            8 => TeKind::DeadCellsDisplayJar,
            9 => TeKind::KiteAnchor,
            10 => TeKind::CritterAnchor,
            _ => return None,
        })
    }

    /// The tile type the entity anchors to (`TE*.ValidTile`).
    pub fn tile(self) -> u16 {
        match self {
            TeKind::ItemFrame => 395,
            TeKind::WeaponsRack => 471,
            TeKind::FoodPlatter => 520,
            TeKind::HatRack => 475,
            // The behaviour halves (`TETrainingDummy.cs:95`,
            // `TELogicSensor.cs:160`, `TEDisplayDoll.cs:302`,
            // `TETeleportationPylon.cs:167`, `TEDeadCellsDisplayJar.cs:33`,
            // `TEKiteAnchor.cs:26`).
            TeKind::TrainingDummy => 378,
            TeKind::LogicSensor => 423,
            TeKind::DisplayDoll => 470,
            TeKind::TeleportationPylon => 597,
            TeKind::DeadCellsDisplayJar => 698,
            TeKind::KiteAnchor => 723,
            // `TECritterAnchor.IsTileValidForEntity`'s `tile.type == 724`
            // (`TECritterAnchor.cs:24-32`, the check at `:26`) — the released
            // critters place the anchor on a Lady Bug tile.
            TeKind::CritterAnchor => 724,
        }
    }

    /// The per-TE `ValidTile` frame check on the anchor tile.
    pub fn is_tile_valid(self, world: &World, x: i32, y: i32) -> bool {
        let Some(t) = world.tile(x, y) else {
            return false;
        };
        if !t.active() || t.kind != self.tile() {
            return false;
        }
        match self {
            // `frameY != 0 || frameX % 36 != 0` (`TEItemFrame.cs:33`).
            TeKind::ItemFrame => t.frame_y == 0 && t.frame_x % 36 == 0,
            // `frameY != 0 || frameX % 54 != 0` (`TEWeaponsRack.cs:35`).
            TeKind::WeaponsRack => t.frame_y == 0 && t.frame_x % 54 == 0,
            // `frameY != 0` (`TEFoodPlatter.cs:34-35`).
            TeKind::FoodPlatter => t.frame_y == 0,
            // `frameY != 0 || frameX % 54 != 0` (`TEHatRack.cs:409-410`).
            TeKind::HatRack => t.frame_y == 0 && t.frame_x % 54 == 0,
            // `frameY != 0 || frameX % 36 != 0` (`TETrainingDummy.cs:95`).
            TeKind::TrainingDummy => t.frame_y == 0 && t.frame_x % 36 == 0,
            // `frameY % 18 != 0 || frameX % 18 != 0` (`TELogicSensor.cs:158-
            // 160`).
            TeKind::LogicSensor => t.frame_y % 18 == 0 && t.frame_x % 18 == 0,
            // `frameY == 0 && frameX % 18 == 0` (`TEDeadCellsDisplayJar.cs:
            // 33-36`).
            TeKind::DeadCellsDisplayJar => t.frame_y == 0 && t.frame_x % 18 == 0,
            // `frameY != 0 || frameX % 54 != 0` (`TETeleportationPylon.cs:
            // 135-139`).
            TeKind::TeleportationPylon => t.frame_y == 0 && t.frame_x % 54 == 0,
            // `frameY != 0 || frameX % 36 != 0` (`TEDisplayDoll.cs:863-870`,
            // `IsTileValidForEntity`).
            TeKind::DisplayDoll => t.frame_y == 0 && t.frame_x % 36 == 0,
            // The kite anchor's `IsTileValidForEntity` is the anchor kind
            // alone (`TEKiteAnchor.cs:24-30`: `tile.active() && tile.type ==
            // 723`), which the head check above already settles.
            TeKind::KiteAnchor => true,
            // The critter anchor's is the kind 724 alone
            // (`TECritterAnchor.cs:24-32`), likewise settled above — the
            // recreation-release behaviour is M7-TE-2.
            TeKind::CritterAnchor => true,
        }
    }

    /// Whether the entity holds an item slot (`TEItemFrame`/`TEWeaponsRack`/
    /// `TEFoodPlatter`/`TEDeadCellsDisplayJar` — one slot each; the HatRack
    /// pair via its own variant). The jar joined in W4-g51 id-149: its
    /// `TryPlacing` writes `result.item` exactly like the frame's
    /// (`TEDeadCellsDisplayJar.cs:69-86`).
    pub fn has_item_slot(self) -> bool {
        matches!(
            self,
            TeKind::ItemFrame
                | TeKind::WeaponsRack
                | TeKind::FoodPlatter
                | TeKind::DeadCellsDisplayJar
        )
    }
}

/// The entity's payload. The HatRack carries its two hat slots and two dye
/// slots; the dummy carries its tied NPC (`TETrainingDummy.npc`, −1 = none);
/// the logic sensor carries its check type, the LED state and the liquid
/// grace counter (`TELogicSensor.logicCheck`/`On`/`CountedData`).
#[derive(Clone, Debug, Default, PartialEq)]
pub enum TeData {
    #[default]
    None,
    Item(Option<TeItem>),
    HatRack([Option<TeItem>; 2], [Option<TeItem>; 2]),
    /// `TETrainingDummy.npc` (−1 = no dummy spawned).
    Dummy(i32),
    /// `TELogicSensor`: the check type (`LogicCheckType` 0-6), the LED state
    /// and the liquid grace counter.
    Logic {
        check: u8,
        on: bool,
        counted: i32,
    },
    /// `TELeashedEntityAnchorWithItem.itemType`
    /// (`TELeashedEntityAnchorWithItem.cs:12`): the kite/critter anchor's held
    /// item type (0 = none). The anchor behaviour halves are M7-TE-2; the
    /// field rides the `.wld` so a file round-trips byte-exactly.
    Anchor(i32),
    /// `TEDisplayDoll` (`TEDisplayDoll.cs:113-155`, `:157-213`): the nine
    /// equip slots, the nine dye slots, the misc slot and the pose byte. The
    /// C# writes the doll with its contents (`WriteExtraData`), so the port
    /// keeps them too (S1-L-7a).
    DisplayDoll {
        equip: [Option<TeItem>; 9],
        dye: [Option<TeItem>; 9],
        misc: Option<TeItem>,
        pose: u8,
    },
}

/// `TEDisplayDoll`'s payload write (`TEDisplayDoll.cs:157-213`): the two
/// presence bitsBytes over the equip and dye rows, the pose byte and the
/// third bitsByte over the misc slot and the ninth equip/dye slots; then the
/// present items in the equip, dye and misc order.
fn display_doll_write(
    equip: &[Option<TeItem>; 9],
    dye: &[Option<TeItem>; 9],
    misc: &Option<TeItem>,
    pose: u8,
    w: &mut Writer,
) {
    let mut equip_bits = 0u8;
    for bit in 0..8 {
        if equip[bit].is_some_and(|item| !item.is_air()) {
            equip_bits |= 1 << bit;
        }
    }
    let mut dye_bits = 0u8;
    for bit in 0..8 {
        if dye[bit].is_some_and(|item| !item.is_air()) {
            dye_bits |= 1 << bit;
        }
    }
    let mut misc_bits = 0u8;
    if misc.is_some_and(|item| !item.is_air()) {
        misc_bits |= 1;
    }
    if equip[8].is_some_and(|item| !item.is_air()) {
        misc_bits |= 1 << 1;
    }
    if dye[8].is_some_and(|item| !item.is_air()) {
        misc_bits |= 1 << 2;
    }
    w.u8(equip_bits);
    w.u8(dye_bits);
    w.u8(pose);
    w.u8(misc_bits);
    for item in equip
        .iter()
        .chain(dye.iter())
        .chain(std::iter::once(misc))
        .flatten()
        .filter(|item| !item.is_air())
    {
        item.write(w);
    }
}

/// `TEDisplayDoll`'s payload read (`TEDisplayDoll.cs:185-213`) — the inverse
/// of [`display_doll_write`].
fn display_doll_read(
    r: &mut Reader<'_>,
) -> Option<([Option<TeItem>; 9], [Option<TeItem>; 9], Option<TeItem>, u8)> {
    let equip_bits = r.u8()?;
    let dye_bits = r.u8()?;
    let pose = r.u8()?;
    let misc_bits = r.u8()?;
    let equip_mask = equip_bits as u32 | if misc_bits & (1 << 1) != 0 { 256 } else { 0 };
    let dye_mask = dye_bits as u32 | if misc_bits & (1 << 2) != 0 { 256 } else { 0 };
    let mut equip: [Option<TeItem>; 9] = [None; 9];
    for bit in 0..9 {
        if equip_mask & (1 << bit) != 0 {
            equip[bit] = Some(TeItem::read(r)?);
        }
    }
    let mut dye: [Option<TeItem>; 9] = [None; 9];
    for bit in 0..9 {
        if dye_mask & (1 << bit) != 0 {
            dye[bit] = Some(TeItem::read(r)?);
        }
    }
    let misc = if misc_bits & 1 != 0 {
        Some(TeItem::read(r)?)
    } else {
        None
    };
    Some((equip, dye, misc, pose))
}

impl TeData {
    /// `WriteExtraData` per variant — the base class writes nothing
    /// (`TileEntity.cs:209-211`), and the record's type byte is what selects
    /// the half that reads it back (`TileEntity.cs:179-185`).
    pub fn write(&self, w: &mut Writer) {
        match self {
            // `TEItemFrame.cs:40-45` / `TEWeaponsRack.cs:53-58` /
            // `TEFoodPlatter.cs:41-46`: `short type, byte prefix, short
            // stack`. The C# always carries a live `Item`; the port's
            // `Option<TeItem>` fronts it with a presence byte so an empty
            // slot (the frame's `new Item()`) stays distinct from a stored
            // item.
            TeData::Item(Some(item)) => {
                w.u8(1);
                item.write(w);
            }
            TeData::Item(None) => w.u8(0),
            // `TEHatRack.cs:56-84`: the presence bitsByte, then each present
            // slot's triple.
            TeData::HatRack(items, dyes) => hat_rack_write(items, dyes, w),
            // `TETrainingDummy.cs:119-122` writes `(short)this.npc`; the port
            // keeps the tie as the `i32` NPC slot and widens the field.
            TeData::Dummy(npc) => w.i32(*npc),
            // `TELogicSensor.cs:381-388` writes `logicCheck` + `On` only. The
            // liquid grace (`CountedData`) is runtime-only in the C# (never
            // written, a fresh instance starts at 0, `:37`/`:163-165`); the
            // port keeps the field in the record shape, but `TeData::read`
            // discards it and restarts the grace at 0 like the C# load.
            TeData::Logic { check, on, counted } => {
                w.u8(*check);
                w.boolean(*on);
                w.i32(*counted);
            }
            // `TELeashedEntityAnchorWithItem.cs:12-20` writes `short itemType`
            // (`TEItemFrame`'s item type without the prefix/stack); the port
            // widens the field to `i32` like the Dummy's NPC slot.
            TeData::Anchor(item) => w.i16(*item as i16),
            // `TEDisplayDoll.WriteExtraData` (`TEDisplayDoll.cs:157-213`):
            // the two presence bitsBytes, the pose byte and the third
            // bitsByte (the misc slot and the ninth equip/dye slots), then
            // the present items in the equip, dye and misc order.
            TeData::DisplayDoll {
                equip,
                dye,
                misc,
                pose,
            } => display_doll_write(equip, dye, misc, *pose, w),
            // `TileEntity.cs:209-211`: the pylon carries no extra data.
            TeData::None => {}
        }
    }

    /// `ReadExtraData` for the record's type byte — the inverse of
    /// [`TeData::write`]. An unknown kind never reaches here: `TileEntity::read`
    /// maps the byte through `TeKind::from_id` first.
    pub fn read(r: &mut Reader<'_>, kind: TeKind) -> Option<Self> {
        Some(match kind {
            // `TEItemFrame.cs:47-53` / `TEWeaponsRack.cs:60-66` /
            // `TEFoodPlatter.cs:48-54` / `TEDeadCellsDisplayJar.cs:47-53`:
            // the triple, behind the port's presence byte. The jar joined
            // in W4-g51 id-149 (its `TryPlacing` writes `result.item`).
            TeKind::ItemFrame
            | TeKind::WeaponsRack
            | TeKind::FoodPlatter
            | TeKind::DeadCellsDisplayJar => {
                if r.u8()? != 0 {
                    TeData::Item(Some(TeItem::read(r)?))
                } else {
                    TeData::Item(None)
                }
            }
            // `TEHatRack.cs:86-111`: the bitsByte, then the present triples.
            TeKind::HatRack => {
                let (items, dyes) = hat_rack_read(r)?;
                TeData::HatRack(items, dyes)
            }
            // `TETrainingDummy.cs:124-126`.
            TeKind::TrainingDummy => TeData::Dummy(r.i32()?),
            // `TELogicSensor.cs:390-397` reads `logicCheck` + `On`; the C#
            // `CountedData` is runtime-only, so the stored grace (the port's
            // extra `.trwld` field) is consumed and discarded — a loaded
            // sensor starts its 15-tick LED window from scratch (`:260-268`).
            TeKind::LogicSensor => {
                let check = r.u8()?;
                let on = r.boolean()?;
                let _runtime_only_grace = r.i32()?;
                TeData::Logic {
                    check,
                    on,
                    counted: 0,
                }
            }
            // `TELeashedEntityAnchorWithItem.cs:12-20` writes `short itemType`
            // — the kite (9) and critter (10) anchors carry it; the write arm
            // in `TeData::write` is the twin of this one.
            TeKind::KiteAnchor | TeKind::CritterAnchor => {
                TeData::Anchor(r.i16()? as i32)
            }
            // `TEDisplayDoll.ReadExtraData` (`TEDisplayDoll.cs:185-213`).
            TeKind::DisplayDoll => {
                let (equip, dye, misc, pose) = display_doll_read(r)?;
                TeData::DisplayDoll {
                    equip,
                    dye,
                    misc,
                    pose,
                }
            }
            // `TileEntity.cs:209-211`: TeleportationPylon 7 writes no extra
            // data (`TileEntitiesManager.cs:27-40`'s ids run 0..=10;
            // `TeKind::from_id` refuses anything past them).
            _ => TeData::None,
        })
    }

    /// `WriteExtraData(writer, networkSend: true)` (W4-g50, the `86`
    /// TileEntitySharing wire; lifted for the W4-g51 TE apply arms): the C#
    /// network shape differs from the save shape in three arms — the
    /// one-slot item kinds write the raw triple with NO presence byte (the
    /// C# always carries a live `Item`, an empty frame writes type 0), the
    /// dummy's npc is a `(short)` (not the save's widened int), and the
    /// logic sensor writes NOTHING (`TELogicSensor.cs:380-387`'s
    /// `!networkSend` gate). The HatRack, DisplayDoll and anchor arms are
    /// networkSend-independent.
    pub fn write_net(&self, w: &mut Writer) {
        match self {
            // `TEItemFrame.cs:40-45` / `TEWeaponsRack.cs:53-58` /
            // `TEFoodPlatter.cs:41-46` / `TEDeadCellsDisplayJar.cs:40-45`:
            // `short type, byte prefix, short stack` — an empty slot is the
            // air triple (0, 0, 0).
            TeData::Item(item) => item.unwrap_or_default().write(w),
            // `TETrainingDummy.cs:119-122`: `(short)this.npc`.
            TeData::Dummy(npc) => w.i16(*npc as i16),
            // `TELogicSensor.cs:380-387`: the network send writes nothing.
            TeData::Logic { .. } => {}
            // The networkSend-independent arms ride the save shape.
            _ => self.write(w),
        }
    }

    /// `ReadExtraData(reader, gameVersion, networkSend: true)` — the inverse
    /// of [`TeData::write_net`]. The one-slot kinds read the raw triple (the
    /// exact all-zero triple folds back to `None`; a `type>0, stack 0` triple
    /// is stored verbatim, as the C# keeps it), the dummy reads a `(short)`,
    /// and the logic sensor keeps its ctor state (`None` / off / counted 0 —
    /// the C# `GenerateInstance` default; the network send carries no check
    /// byte, `TELogicSensor.cs:389-396`).
    pub fn read_net(r: &mut Reader<'_>, kind: TeKind) -> Option<Self> {
        Some(match kind {
            TeKind::ItemFrame
            | TeKind::WeaponsRack
            | TeKind::FoodPlatter
            | TeKind::DeadCellsDisplayJar => {
                let item = TeItem::read(r)?;
                TeData::Item(if item.is_zero() { None } else { Some(item) })
            }
            TeKind::TrainingDummy => TeData::Dummy(r.i16()? as i32),
            TeKind::LogicSensor => TeData::Logic {
                check: SENSOR_NONE,
                on: false,
                counted: 0,
            },
            _ => Self::read(r, kind)?,
        })
    }

    /// `WriteExtraData(writer, networkSend: false)` — the C# SAVE shape,
    /// which is also what a `10` tile-block trailer writes
    /// (`NetMessage.cs:2229` passes no `networkSend`, so the default
    /// `false` applies) and what `TileEntity.Read(reader, 326)` reads back
    /// (`MessageBuffer.cs:2454`). Differs from the port's `.trwld`
    /// [`TeData::write`] in exactly three arms (R-L7-3):
    /// * the one-slot item kinds write the raw `short type, byte prefix,
    ///   short stack` triple with NO presence byte (`TEItemFrame.cs:40-45`;
    ///   an empty frame writes the air triple);
    /// * the training dummy's NPC slot is a `(short)` (`TETrainingDummy.cs:
    ///   119-122`), not the port's widened `i32`;
    /// * the logic sensor writes `(byte)check, bool On` and NOTHING else
    ///   (`TELogicSensor.cs:380-387`'s `!networkSend` arm — `CountedData`
    ///   is runtime-only in the C#). The byte is the C# enum value, so the
    ///   internal `0..=6` index is shifted by [`sensor_check_to_wire`].
    ///
    /// The HatRack, DisplayDoll, anchor and None arms are
    /// `networkSend`-independent and ride [`TeData::write`] unchanged.
    pub fn write_cs_save(&self, w: &mut Writer) {
        match self {
            TeData::Item(item) => item.unwrap_or_default().write(w),
            TeData::Dummy(npc) => w.i16(*npc as i16),
            TeData::Logic { check, on, .. } => {
                w.u8(sensor_check_to_wire(*check));
                w.boolean(*on);
            }
            _ => self.write(w),
        }
    }

    /// `ReadExtraData(reader, gameVersion, networkSend: false)` — the inverse
    /// of [`TeData::write_cs_save`]. The one-slot kinds read the raw triple
    /// (the exact all-zero triple folds back to `None`; a `type>0, stack 0`
    /// triple is kept verbatim), the dummy reads a `(short)`, the logic sensor
    /// reads the C# enum byte ([`sensor_check_from_wire`]) + `On` and keeps
    /// `counted = 0` (the C# ctor default).
    pub fn read_cs_save(r: &mut Reader<'_>, kind: TeKind) -> Option<Self> {
        Some(match kind {
            TeKind::ItemFrame
            | TeKind::WeaponsRack
            | TeKind::FoodPlatter
            | TeKind::DeadCellsDisplayJar => {
                let item = TeItem::read(r)?;
                TeData::Item(if item.is_zero() { None } else { Some(item) })
            }
            TeKind::TrainingDummy => TeData::Dummy(r.i16()? as i32),
            TeKind::LogicSensor => TeData::Logic {
                check: sensor_check_from_wire(r.u8()?),
                on: r.boolean()?,
                counted: 0,
            },
            _ => Self::read(r, kind)?,
        })
    }
}

/// One placed entity (`TileEntity.ID/Position/type`, `TileEntity.cs:11-17`).
#[derive(Clone, Debug, PartialEq)]
pub struct TileEntity {
    pub id: u32,
    pub x: i16,
    pub y: i16,
    pub kind: TeKind,
    pub data: TeData,
}

impl TileEntity {
    /// `TileEntity.Write` + `WriteInner` (`TileEntity.cs:173-197`): the type
    /// byte, the StoredID, the position, then the entity's extra data. The
    /// save path takes `WriteInner`'s `!networkSend` half, so the id rides
    /// (the network send omits it, `:190-192`).
    pub fn write(&self, w: &mut Writer) {
        w.u8(self.kind as u8);
        w.u32(self.id);
        w.i16(self.x);
        w.i16(self.y);
        self.data.write(w);
    }

    /// `TileEntity.Read` + `ReadInner` (`TileEntity.cs:179-186`): the type
    /// byte comes first and selects the payload shape — the C# manager fails
    /// to `GenerateInstance` an unknown type, the port returns `None` so the
    /// caller bails on the corrupt record. `None` also covers a truncated
    /// stream.
    pub fn read(r: &mut Reader<'_>) -> Option<Self> {
        // `TileEntity.cs:181`'s `reader.ReadByte()` → `from_id`; the ids run
        // 0..=10 (`TileEntitiesManager.cs:27-40`).
        let kind = TeKind::from_id(r.u8()?)?;
        let id = r.u32()?;
        let x = r.i16()?;
        let y = r.i16()?;
        let data = TeData::read(r, kind)?;
        Some(Self { id, x, y, kind, data })
    }

    /// `TileEntity.Write(writer, ent, networkSend: true)`
    /// (`TileEntity.cs:173-177` + `WriteInner`'s network half, `:188-197`):
    /// the type byte, the position, the extra data — NO id (the `86` body's
    /// leading int carries it instead, `NetMessage.cs:1216-1225`).
    /// W4-g50 seam, lifted for the W4-g51 TE apply arms.
    pub fn write_net(&self, w: &mut Writer) {
        w.u8(self.kind as u8);
        w.i16(self.x);
        w.i16(self.y);
        self.data.write_net(w);
    }

    /// `TileEntity.Read(reader, gameVersion, networkSend: true)`
    /// (`TileEntity.cs:179-186` + `ReadInner`'s network half, `:199-207`):
    /// the type byte, the position, the extra data — the id is assigned by
    /// the caller from the `86` body's leading int
    /// (`MessageBuffer.cs:3288-3289`).
    pub fn read_net(r: &mut Reader<'_>) -> Option<Self> {
        let kind = TeKind::from_id(r.u8()?)?;
        let x = r.i16()?;
        let y = r.i16()?;
        let data = TeData::read_net(r, kind)?;
        Some(Self {
            id: 0,
            x,
            y,
            kind,
            data,
        })
    }

    /// `TileEntity.Write(writer, ent, networkSend: false)` — the C# SAVE shape
    /// used by the `10` trailer (`NetMessage.cs:2226-2230`): the type byte,
    /// the StoredID, the position, then [`TeData::write_cs_save`]. This is the
    /// C#-compatible twin of [`TileEntity::write`] (which is the port's own
    /// `.trwld` shape). R-L7-3.
    pub fn write_cs_save(&self, w: &mut Writer) {
        w.u8(self.kind as u8);
        w.u32(self.id);
        w.i16(self.x);
        w.i16(self.y);
        self.data.write_cs_save(w);
    }

    /// `TileEntity.Read(reader, gameVersion, networkSend: false)` — the inverse
    /// of [`TileEntity::write_cs_save`], used by the `10` trailer's
    /// `DecompressTileBlock_Inner` tail (`MessageBuffer.cs:2454`).
    pub fn read_cs_save(r: &mut Reader<'_>) -> Option<Self> {
        let kind = TeKind::from_id(r.u8()?)?;
        let id = r.u32()?;
        let x = r.i16()?;
        let y = r.i16()?;
        let data = TeData::read_cs_save(r, kind)?;
        Some(Self { id, x, y, kind, data })
    }
}

/// The world's entity books — `TileEntity.ByID` / `ByPosition`
/// (`TileEntity.cs:15-16`).
#[derive(Clone, Debug, Default)]
pub struct TileEntities {
    by_id: Vec<TileEntity>,
    /// `ByID` entries whose id is at or above [`TILE_ENTITY_DENSE_LIMIT`]:
    /// the C# `ByID` is a `Dictionary<int, TileEntity>` storing any `int` id in
    /// O(1) (`TileEntity.cs:21,82`), so one `86` with a huge id lands as a
    /// single map entry instead of padding the dense vector with tombstones
    /// (A09-0395).
    by_id_high: HashMap<u32, TileEntity>,
    by_position: HashMap<(i16, i16), u32>,
    next_id: u32,
    /// The C# `Dictionary<int, TileEntity> ByID` entry-array slots: slot
    /// index -> id (`None` = a freed slot awaiting reuse).
    slots: Vec<Option<u32>>,
    /// `ByID`'s LIFO free list (last = most recently freed slot, reused first).
    free_slots: Vec<usize>,
    /// Live id -> its entry slot in `slots`.
    slot_of: HashMap<u32, usize>,
    /// `TileEntity.UpdateEntities` insertion order (`TileEntity.cs:19,84-87`,
    /// `:122-125`): ids in `Add` order, removed on `Remove`. A06-0099.
    update_order: Vec<u32>,
}

impl TileEntities {
    /// The `ByID` slot for any id: the dense vector under
    /// [`TILE_ENTITY_DENSE_LIMIT`], the sparse map at or above it (A09-0395).
    fn slot(&self, id: u32) -> Option<&TileEntity> {
        if (id as usize) < TILE_ENTITY_DENSE_LIMIT {
            self.by_id.get(id as usize)
        } else {
            self.by_id_high.get(&id)
        }
    }

    fn slot_mut(&mut self, id: u32) -> Option<&mut TileEntity> {
        if (id as usize) < TILE_ENTITY_DENSE_LIMIT {
            self.by_id.get_mut(id as usize)
        } else {
            self.by_id_high.get_mut(&id)
        }
    }

    /// `TileEntity.Add`'s `ByID[ent.ID] = ent` slot allocation
    /// (`TileEntity.cs:82`): a new id reuses the head of the dictionary's
    /// free list (the most recently removed slot) or appends a new entry.
    fn alloc_slot(&mut self, id: u32) {
        let slot = match self.free_slots.pop() {
            Some(slot) => {
                self.slots[slot] = Some(id);
                slot
            }
            None => {
                self.slots.push(Some(id));
                self.slots.len() - 1
            }
        };
        self.slot_of.insert(id, slot);
        // `UpdateEntities.Add(ent)` (`TileEntity.cs:84-87`): an append, so a
        // slot reused after a `Remove` sits last in the update walk (A06-0099).
        self.update_order.push(id);
    }

    /// `ByID.Remove(entity.ID)`'s slot release (`TileEntity.cs:126`): the
    /// slot joins the free list so the next new id reuses it in place.
    fn free_slot(&mut self, id: u32) {
        if let Some(slot) = self.slot_of.remove(&id) {
            self.slots[slot] = None;
            self.free_slots.push(slot);
            // `UpdateEntities.Remove(entity)` (`TileEntity.cs:122-125`).
            self.update_order.retain(|&live| live != id);
        }
    }

    /// The placed entities in C# `UpdateEntities` insertion order
    /// (`TileEntity.cs:19,55-58`: `Add` appends, `Remove` drops) — the order
    /// the `RequiresUpdates` update walks run (`scan_logic_sensors`,
    /// `update_training_dummies_full`). Save serialization keeps the `ByID`
    /// dictionary-slot order ([`Self::live_entities`]). Tombstoned slots are
    /// skipped: `TileEntity.Remove` deletes the entry from `ByID`
    /// (`TileEntity.cs:126`) and the pylon list walks `ByPosition.Values`
    /// (`TeleportPylonsSystem.cs:64-75`), so no reader ever sees a removed
    /// entity.
    pub fn entities(&self) -> impl Iterator<Item = &TileEntity> {
        self.update_order.iter().filter_map(move |&id| {
            let e = self.slot(id)?;
            (self.by_position.get(&(e.x, e.y)) == Some(&id)).then_some(e)
        })
    }

    /// The mutable entity by its id (the state pokes). A tombstoned slot
    /// (whose position book no longer maps its cell to this id) reads as
    /// absent, matching the C# `ByID.Remove` + `TryGet` (`TileEntity.cs:126`,
    /// `:159-167`).
    pub fn by_id_mut(&mut self, id: u32) -> Option<&mut TileEntity> {
        let e = self.slot(id)?;
        if self.by_position.get(&(e.x, e.y)) != Some(&id) {
            return None;
        }
        self.slot_mut(id)
    }

    pub fn get_by_id(&self, id: u32) -> Option<&TileEntity> {
        let e = self.slot(id)?;
        if self.by_position.get(&(e.x, e.y)) != Some(&id) {
            return None;
        }
        Some(e)
    }

    pub fn get_at(&self, x: i16, y: i16) -> Option<&TileEntity> {
        self.by_position
            .get(&(x, y))
            .and_then(|&id| self.slot(id))
    }

    /// The mutable entity at a position (the dummy's npc poke).
    pub fn get_at_mut(&mut self, x: i16, y: i16) -> Option<&mut TileEntity> {
        let &id = self.by_position.get(&(x, y))?;
        self.slot_mut(id)
    }

    /// `TileEntity.Add`'s books insert (`TileEntity.cs:78-89`):
    /// `ByID[id] = entity` + `ByPosition[pos] = entity`. The id is forced by
    /// the caller and `next_id` is independent (`TileEntitiesNextID` is only
    /// written by `AssignNewID` / `LoadTileEntities`), so the dense `by_id`
    /// vector is padded/overwritten at `id` rather than appended; ids at or
    /// above [`TILE_ENTITY_DENSE_LIMIT`] go to the sparse `by_id_high` map
    /// (A09-0395).
    fn put_entity(&mut self, entity: TileEntity) {
        let id = entity.id;
        let (new_x, new_y) = (entity.x, entity.y);
        let was_live = self.slot_of.contains_key(&id);
        // `ByPosition[ent.Position] = ent` overwrite: an overwritten slot
        // whose old record sat at a different cell drops that stale cell.
        if let Some((old_x, old_y)) = self.slot(id).map(|e| (e.x, e.y)) {
            if (old_x, old_y) != (new_x, new_y)
                && self.by_position.get(&(old_x, old_y)) == Some(&id)
            {
                self.by_position.remove(&(old_x, old_y));
            }
        }
        if (id as usize) < TILE_ENTITY_DENSE_LIMIT {
            while self.by_id.len() <= id as usize {
                let n = self.by_id.len() as u32;
                self.by_id.push(cleared_slot(n));
            }
            self.by_id[id as usize] = entity;
        } else {
            self.by_id_high.insert(id, entity);
        }
        self.by_position.insert((new_x, new_y), id);
        if !was_live {
            self.alloc_slot(id);
        }
    }

    /// The books' insert without the validity gate — the fixtures and the
    /// worldgen paths that pre-validate.
    pub fn place_unchecked(&mut self, kind: TeKind, x: i16, y: i16) -> u32 {
        let data = match kind {
            TeKind::ItemFrame
            | TeKind::WeaponsRack
            | TeKind::FoodPlatter
            | TeKind::DeadCellsDisplayJar => TeData::Item(None),
            TeKind::HatRack => TeData::HatRack([None, None], [None, None]),
            TeKind::TrainingDummy => TeData::Dummy(-1),
            // `TELogicSensor`'s ctor: `logicCheck = None, On = false`
            // (`:163-165`). `None` has no `frameY / 18` index, so it rides
            // [`SENSOR_NONE`]; the tile-derived check/`On` is written by
            // `figure_sensor_state` (the placement seam).
            TeKind::LogicSensor => TeData::Logic {
                check: SENSOR_NONE,
                on: false,
                counted: 0,
            },
            // `TELeashedEntityAnchorWithItem`'s ctor: no item held.
            TeKind::KiteAnchor | TeKind::CritterAnchor => TeData::Anchor(0),
            // `TEDisplayDoll`'s ctor: the empty arrays + pose 0
            // (`TEDisplayDoll.cs:113-155`, W4-g51 id-121).
            TeKind::DisplayDoll => TeData::DisplayDoll {
                equip: [None; 9],
                dye: [None; 9],
                misc: None,
                pose: 0,
            },
            _ => TeData::None,
        };
        let id = self.next_id;
        self.next_id += 1;
        self.put_entity(TileEntity {
            id,
            x,
            y,
            kind,
            data,
        });
        id
    }

    /// The live entities in `ByID` dictionary-slot order — the order the C#
    /// `foreach (KeyValuePair<int, TileEntity> item in TileEntity.ByID)`
    /// (`SaveTileEntities:3369-3372`, `WorldFile.cs:3415-3418`) enumerates:
    /// a `Remove` frees an entry slot and the next `Add` reuses it
    /// (`TileEntity.cs:82`, `:118-133`), which `slots`/`free_slots` mirror.
    /// The membership filter keeps the two books identical, so the writer's
    /// count and record set never claim an entity that is not placed.
    pub fn live_entities(&self) -> impl Iterator<Item = &TileEntity> {
        self.slots.iter().flatten().filter_map(move |&id| {
            let e = self.slot(id)?;
            (self.by_position.get(&(e.x, e.y)) == Some(&id)).then_some(e)
        })
    }

    /// The next free id slot — the C# `TileEntitiesNextID` counter
    /// (`TileEntity.cs:25`, `AssignNewID` returns and post-increments it),
    /// **not** `TileEntity.ByID.Count`: it never rewinds, so ids freed by
    /// `remove_at` (tombstones) and gaps left by `read_all` still hold their
    /// slots. The writer counts the live set instead
    /// (`SaveTileEntities`, `WorldFile.cs:3368`); `LoadTileEntities` stores
    /// the read count here (`WorldFile.cs:3392`). For the live count, use
    /// [`TileEntities::live_entities`].
    pub fn next_id(&self) -> u32 {
        self.next_id
    }

    /// One record landing in the books — `LoadTileEntities:3384-3390`: the
    /// stored id is discarded, the record takes the next sequential slot, and
    /// an entity already at the position is removed first
    /// (`TryGetAt` → `TileEntity.Remove`), which leaves the replaced slot as a
    /// tombstone so the id book stays dense.
    pub fn load_entity(&mut self, kind: TeKind, x: i16, y: i16, data: TeData) -> u32 {
        if self.by_position.contains_key(&(x, y)) {
            self.remove_at(x, y);
        }
        let id = self.next_id;
        self.next_id += 1;
        self.put_entity(TileEntity {
            id,
            x,
            y,
            kind,
            data,
        });
        id
    }

    /// The item holders' `IFixLoadedData.FixLoadedData` pass
    /// (`WorldFile.cs:1890-1902`), walked over the `ByID` book. The C#
    /// `LoadTileEntities` tail calls `value.OnWorldLoaded()` for every live
    /// entity (`WorldFile.cs:3415-3418`); its only overrides are the leashed
    /// anchors' `FitsItem` re-check (`TELeashedEntityAnchorWithItem.cs:38-45`,
    /// run app-side by `chest::on_world_loaded_anchors` on both load paths) and
    /// `RespawnLeashedEntity` (`TELeashedEntityAnchor.cs:31-34`, the unported
    /// M7-TE-2 leashed-entity system, a documented deviation in
    /// docs/ANALYSIS.md). This helper therefore covers only the
    /// `FixLoadedData` arms.
    pub fn on_world_loaded(world: &mut World) {
        // `foreach (TileEntity value in TileEntity.ByID.Values) if (value is
        // IFixLoadedData fixLoadedData) fixLoadedData.FixLoadedData();`
        // (`WorldFile.cs:1890-1897`): the item holders each run
        // `item.FixAgainstExploit()` per slot (`TEItemFrame.cs:172-175`,
        // `TEWeaponsRack.cs:235-238`, `TEFoodPlatter.cs:154-157`,
        // `TEDeadCellsDisplayJar.cs:172-175`, `TEHatRack.cs:441-453`,
        // `TEDisplayDoll.cs:966-983`).
        for e in world.tile_entities.by_id.iter_mut() {
            fix_loaded_data(&mut e.data);
        }
        for e in world.tile_entities.by_id_high.values_mut() {
            fix_loaded_data(&mut e.data);
        }
    }

    /// `TileEntitiesManager.CheckValidTile` + `Place` (`:51-60`): the
    /// entity's `ValidTile` must pass and the position must be free.
    /// `kind` selects the entity; the returned id is the `ByID` slot.
    pub fn place(&mut self, world: &World, kind: TeKind, x: i16, y: i16) -> Option<u32> {
        if self.by_position.contains_key(&(x, y)) {
            return None;
        }
        if !kind.is_tile_valid(world, x as i32, y as i32) {
            return None;
        }
        let data = match kind {
            TeKind::ItemFrame
            | TeKind::WeaponsRack
            | TeKind::FoodPlatter
            | TeKind::DeadCellsDisplayJar => TeData::Item(None),
            TeKind::HatRack => TeData::HatRack([None, None], [None, None]),
            // `TETrainingDummy`'s ctor: `npc = -1`.
            TeKind::TrainingDummy => TeData::Dummy(-1),
            // `TELogicSensor.OnPlaced` → `FigureCheckState`
            // (`TELogicSensor.cs:46-49`, `:277-281`): `TileEntity.Place` runs
            // `OnPlaced` after the insert (`TileEntity.cs:105-106`), so the
            // placed sensor's check type and initial `On` come from the anchor
            // tile's `frameY / 18`, not the ctor's `None`. `place` only holds
            // `&World`, so it derives `On` with no player boxes and cannot
            // write the LED/tile frames; `figure_check_state` is the
            // `OnPlaced`-complete half for a placement path that owns the
            // whole `&mut World`.
            TeKind::LogicSensor => {
                let (x32, y32) = (x as i32, y as i32);
                let check = world
                    .tile(x32, y32)
                    .map_or(SENSOR_NONE, |t| sensor_check_from_frame(t.frame_y));
                let on = figure_check_state_on(x32, y32, check, &[], world.day_time);
                TeData::Logic {
                    check,
                    on,
                    counted: 0,
                }
            }
            // `TELeashedEntityAnchorWithItem`'s ctor: no item held.
            TeKind::KiteAnchor | TeKind::CritterAnchor => TeData::Anchor(0),
            // `TEDisplayDoll`'s ctor: the empty arrays + pose 0
            // (`TEDisplayDoll.cs:113-155`, W4-g51 id-121).
            TeKind::DisplayDoll => TeData::DisplayDoll {
                equip: [None; 9],
                dye: [None; 9],
                misc: None,
                pose: 0,
            },
            _ => TeData::None,
        };
        let id = self.next_id;
        self.next_id += 1;
        self.put_entity(TileEntity {
            id,
            x,
            y,
            kind,
            data,
        });
        Some(id)
    }

    /// Removing the anchor tile: the entity is dropped from both books and
    /// its payload returned for the item drop (`TEItemFrame.DropItem` etc.).
    pub fn remove_at(&mut self, x: i16, y: i16) -> Option<(TeKind, TeData)> {
        let id = self.by_position.remove(&(x, y))?;
        let entity = self.slot(id)?;
        let out = (entity.kind, entity.data.clone());
        if (id as usize) < TILE_ENTITY_DENSE_LIMIT {
            self.by_id[id as usize].data = TeData::None;
        } else {
            // The sparse map is not indexed by slot, so the entry can go
            // outright like the C# `ByID.Remove` (`TileEntity.cs:126`).
            self.by_id_high.remove(&id);
        }
        self.free_slot(id);
        Some(out)
    }

    /// `TileEntity.Remove(entity)` by id (`TileEntity.cs:118-133`, the `86`
    /// reader's `!present` arm, `MessageBuffer.cs:3281-3284`; W4-g50 seam,
    /// lifted for the W4-g51 TE apply arms): the id book slot tombstones
    /// like [`Self::remove_at`] and the position book drops the cell only
    /// when it still maps to this id.
    pub fn remove_by_id(&mut self, id: u32) -> Option<(TeKind, TeData)> {
        let entity = self.slot(id)?;
        // A tombstoned slot is not a live entity (the C# `TryGet` fails on
        // the removed `ByID` entry).
        if self.by_position.get(&(entity.x, entity.y)) != Some(&id) {
            return None;
        }
        let (x, y) = (entity.x, entity.y);
        let out = (entity.kind, entity.data.clone());
        self.by_position.remove(&(x, y));
        if (id as usize) < TILE_ENTITY_DENSE_LIMIT {
            self.by_id[id as usize].data = TeData::None;
        } else {
            self.by_id_high.remove(&id);
        }
        self.free_slot(id);
        Some(out)
    }

    /// `TileEntity.Add(ent)` (`TileEntity.cs:78-89`) with the `86` reader's
    /// forced id (`MessageBuffer.cs:3382-3384`: `tileEntity.ID = num113`):
    /// the record lands at exactly that id and `next_id` is left untouched
    /// (the C# `Add` never writes `TileEntitiesNextID` — only `AssignNewID` /
    /// `LoadTileEntities` do). The position book maps the cell to the id.
    /// Any `int` id is accepted like the C# `Dictionary<int, TileEntity>`
    /// (`TileEntity.cs:21,82`): ids under [`TILE_ENTITY_DENSE_LIMIT`] take a
    /// dense slot, larger ids land in the sparse `by_id_high` map as one
    /// entry, so a remote `86` with a huge id neither gets dropped nor pads
    /// the dense vector with tombstones (A09-0395). W4-g50 seam, lifted for
    /// the W4-g51 TE apply arms.
    pub fn add_net(&mut self, entity: TileEntity) -> bool {
        self.put_entity(entity);
        true
    }

    /// The one-slot entities' item write (`TEItemFrame.item = …`). The
    /// liveness gate matches C# `TryGet<TEItemFrame>`: a removed id is not in
    /// `ByID` (`TileEntity.cs:126`, `:159-167`), so a tombstoned slot refuses
    /// the write instead of resurrecting.
    pub fn set_item(&mut self, id: u32, item: Option<TeItem>) -> bool {
        let Some(entity) = self.by_id_mut(id) else {
            return false;
        };
        if !entity.kind.has_item_slot() {
            return false;
        }
        entity.data = TeData::Item(item);
        true
    }

    pub fn item(&self, id: u32) -> Option<&Option<TeItem>> {
        let entity = self.get_by_id(id)?;
        match &entity.data {
            TeData::Item(item) => Some(item),
            _ => None,
        }
    }

    /// `SaveTileEntities` (`WorldFile.cs:3302-3313`): the entity count, then a
    /// record per entity in the `ByID` dictionary-slot order
    /// ([`TileEntities::live_entities`]; the C# walks `TileEntity.ByID`).
    ///
    /// `remove_at` tombstones the dense `by_id` slot (the C# `ByID.Remove`
    /// drops the entry from the dictionary), so the walk yields only the
    /// live entries: a removal never comes back from the save as a
    /// payload-less entity still holding the cell, and a duplicated cell's
    /// superseded half is skipped (see [`TileEntities::read_all`]).
    pub fn write_all(&self, w: &mut Writer) {
        let records: Vec<&TileEntity> = self.live_entities().collect();
        w.u32(records.len() as u32);
        for e in records {
            e.write(w);
        }
    }

    /// `LoadTileEntities` (`WorldFile.cs:3377-3419`): the count, a record per
    /// entity, then the re-validation pass — the C# drops the entities whose
    /// cell left the world (`WorldGen.InWorld(..., 1)`, `:3396`) or whose
    /// `CheckValidTile` fails (`:3400`), which the port reads as the bounds
    /// band plus [`TeKind::is_tile_valid`]. A truncated stream returns `None`
    /// so the caller bails instead of half-loading the books.
    ///
    /// The ids follow the C# load: every record in file order takes the next
    /// sequential id (`tileEntity.ID = num2++`, `:3385`) and `next_id` is set
    /// to the record count (`TileEntitiesNextID = num`, `:3392`); the stored
    /// id is discarded. A duplicate cell keeps the last record in file order:
    /// the C# removes the earlier entity from both books before the add
    /// (`:3386-3390`), so the port tombstones the earlier slot (payload
    /// cleared, cell taken by the new id). A record dropped by the validation
    /// pass keeps its slot with the payload emptied (`remove_at`'s shape) and
    /// never claims its cell.
    /// - the item holders get the `IFixLoadedData` pass on load (a banned kind
    ///   turns to air, as `on_world_loaded` does for the `.wld` path); the
    ///   stack/prefix arms still need the app's item tables.
    pub fn read_all(r: &mut Reader<'_>, world: &World) -> Option<Self> {
        let count = r.u32()?;
        // A09-0221 / `LoadTileEntities` (`WorldFile.cs:3380-3391`): a corrupt
        // count past the slot ceiling fails before any record is read (the
        // old staging `records` Vec let a huge count build up to ~1M
        // `TileEntity`s before the first short read); the conversion is folded
        // into the read loop below, so only `out`'s books hold the records.
        if count as usize > MAX_TILE_ENTITIES {
            return None;
        }
        let mut out = TileEntities::default();
        // `TileEntity.ByPosition`'s entry-slot order: the .NET dictionary
        // enumerates its entries array in slot order and a `Remove` frees a
        // slot the next `Add` reuses, and `LoadTileEntities` walks ByPosition
        // in the validation pass (`WorldFile.cs:3394-3404`). `by_position` is
        // a `HashMap` with no defined order, so this local mirror keeps the
        // C# walk order for the post-loop removals (A06-0101).
        let mut pos_slots: Vec<Option<(i16, i16)>> = Vec::new();
        let mut pos_free: Vec<usize> = Vec::new();
        let mut pos_slot_of: HashMap<(i16, i16), usize> = HashMap::new();
        for seq in 0..count {
            // A short read anywhere in the section is a corrupt file.
            let mut rec = TileEntity::read(r)?;
            let id = seq;
            // `LoadTileEntities` (`WorldFile.cs:3385`): the stored id is
            // discarded; the record takes the next sequential id.
            rec.id = id;
            let cell = (rec.x, rec.y);
            // `TryGetAt` -> `TileEntity.Remove` (`WorldFile.cs:3386-3389`):
            // the earlier entity at the cell is dropped from both books
            // before the add, so only the last record in file order owns the
            // cell. The port's id book cannot shrink, so the earlier slot is
            // tombstoned in `remove_at`'s shape (payload cleared, cell taken
            // by the new id).
            let dup = out.by_position.get(&cell).copied();
            if let Some(prev) = dup {
                if let Some(p) = out.slot_mut(prev) {
                    p.data = TeData::None;
                }
                // `TileEntity.Remove` drops the earlier entity from both
                // books (`TileEntity.cs:126`), freeing its `ByID` slot for
                // the new record's `Add` below (`WorldFile.cs:3386-3390`).
                out.by_position.remove(&cell);
                out.free_slot(prev);
                if let Some(slot) = pos_slot_of.remove(&cell) {
                    pos_slots[slot] = None;
                    pos_free.push(slot);
                }
            }
            // `TileEntity.Add` (`WorldFile.cs:3390`): every record enters both
            // books; the invalid ones are removed only by the post-loop pass
            // below, so their slots stay occupied while the records are read.
            if (id as usize) < TILE_ENTITY_DENSE_LIMIT {
                out.by_id.push(rec);
            } else {
                out.by_id_high.insert(id, rec);
            }
            out.alloc_slot(id);
            out.by_position.insert(cell, id);
            let slot = match pos_free.pop() {
                Some(slot) => {
                    pos_slots[slot] = Some(cell);
                    slot
                }
                None => {
                    pos_slots.push(Some(cell));
                    pos_slots.len() - 1
                }
            };
            pos_slot_of.insert(cell, slot);
        }
        // The re-validation pass (`WorldFile.cs:3393-3414`): walk `ByPosition`
        // in its entry-slot order, collect the cells outside the world
        // (`WorldGen.InWorld(x, y, 1)`, `:3396` → `WorldGen.cs:9640-9647`:
        // the one-tile border ring is outside the loadable world, unlike
        // `World::in_bounds`'s fluff 0) or failing `CheckValidTile` (`:3400`,
        // [`TeKind::is_tile_valid`]) first, then remove them all.
        let mut doomed: Vec<(i16, i16)> = Vec::new();
        for slot in &pos_slots {
            let Some(cell) = *slot else { continue };
            let Some(&id) = out.by_position.get(&cell) else {
                continue;
            };
            let rec = out.slot(id)?;
            let (x, y) = (rec.x as i32, rec.y as i32);
            let in_world = x >= 1 && y >= 1 && x < world.width - 1 && y < world.height - 1;
            if !(in_world && rec.kind.is_tile_valid(world, x, y)) {
                doomed.push(cell);
            }
        }
        for cell in doomed {
            let Some(id) = out.by_position.remove(&cell) else {
                continue;
            };
            // Dropped: the id keeps its slot with the payload emptied —
            // `remove_at`'s shape — and its `ByID` entry joins the free list
            // (`TileEntity.Remove`, `:126`).
            if (id as usize) < TILE_ENTITY_DENSE_LIMIT {
                out.by_id[id as usize] = cleared_slot(id);
            } else {
                out.by_id_high.remove(&id);
            }
            out.free_slot(id);
        }
        // `LoadWorld_LastMinuteFixes` → `FixAgainstExploits` (`WorldFile.cs:
        // 1890-1902`, `:3415-3418` `OnWorldLoaded`): the `.trwld` section is
        // a character-file trust boundary like the `.wld` load, so the
        // surviving item holders get the `FixAgainstExploit` pass (a banned
        // kind turns to air, as `on_world_loaded` does for the `.wld` path).
        for e in out.by_id.iter_mut() {
            fix_loaded_data(&mut e.data);
        }
        for e in out.by_id_high.values_mut() {
            fix_loaded_data(&mut e.data);
        }
        // `TileEntitiesNextID = num` (`WorldFile.cs:3392`).
        out.next_id = count;
        Some(out)
    }
}

/// The ceiling on the `.trwld` tile-entity record count — a guard so a corrupt
/// count cannot make [`TileEntities::read_all`] synthesize slots without end
/// (the C# `LoadTileEntities` streams each record straight into `ByID` and
/// stops at EOF, and keys `ByID` by id in a dictionary; the port's dense
/// `by_id` band is indexed by sequential id, so the count is bounded, A09-0221).
/// `MaxEntitiesPerChunk = 1000`
/// (`TileEntity.cs:14`) is the vanilla per-chunk hint — the largest vanilla
/// world (8400x2400 = 525 chunks) tops out near 525k ids, so this sits above
/// any real world's entity count.
const MAX_TILE_ENTITIES: usize = 1 << 20;

/// The dense-band ceiling for the `ByID` book: ids below it live in the
/// `by_id` vector (indexed by id), ids at or above it live in the sparse
/// `by_id_high` map (A09-0395). The C# `ByID` is a `Dictionary<int, TileEntity>`
/// storing any `int` id in O(1) (`TileEntity.cs:21,82`); the wire is remote
/// input, so keeping the dense band at 65 536 slots (≈11 MB worst case)
/// bounds one `86` packet's padding while still accepting any id a host sends
/// after more than 65 536 placements (the old cap rejected them, which broke
/// sync once a server's `AssignNewID` counter crossed the threshold).
const TILE_ENTITY_DENSE_LIMIT: usize = 1 << 16;

/// The cleared `ByID` slot an id with no live entity leaves behind — the shape
/// [`TileEntities::remove_at`] leaves: the id stays reserved, the payload is
/// empty and no cell is claimed, so the update walks (which match on the
/// `TeData` variants) and the position lookups skip it.
fn cleared_slot(id: u32) -> TileEntity {
    TileEntity {
        id,
        x: -1,
        y: -1,
        kind: TeKind::TeleportationPylon,
        data: TeData::None,
    }
}

/// `Item.FixAgainstExploit` (`Item.cs:41680-41695`) on one loaded slot, the arm
/// reachable from tr-core: a `ItemsThatShouldNotBeInInventory` kind turns to
/// air (`TurnToAir()`, the port's `None`). The `stack > maxStack` clamp and the
/// `prefix != 0 && !CanRollPrefix(prefix)` reset need the item max-stack and
/// prefix tables, which live in `tr-app` (tr-core cannot depend on it), so
/// those two arms stay the app's follow-up.
fn fix_loaded_item(slot: &mut Option<TeItem>) {
    let banned = slot.as_ref().is_some_and(|item| {
        crate::wiring::ITEMS_THAT_SHOULD_NOT_BE_IN_INVENTORY.contains(&item.kind)
    });
    if banned {
        *slot = None;
    }
}

/// The per-slot `IFixLoadedData.FixLoadedData` walk over one payload — the
/// item holders (`TEItemFrame`, `TEWeaponsRack`, `TEFoodPlatter`,
/// `TEDeadCellsDisplayJar`, `TEHatRack`, `TEDisplayDoll`) run
/// `item.FixAgainstExploit()` on every slot they own; the C# drives it from
/// `LoadWorld_LastMinuteFixes` → `FixAgainstExploits`
/// (`WorldFile.cs:1877-1902`). Shared by [`TileEntities::on_world_loaded`]
/// (the `.wld` path) and [`TileEntities::read_all`] (the `.trwld` section).
fn fix_loaded_data(data: &mut TeData) {
    match data {
        TeData::Item(slot) => fix_loaded_item(slot),
        TeData::HatRack(items, dyes) => {
            for slot in items.iter_mut().chain(dyes.iter_mut()) {
                fix_loaded_item(slot);
            }
        }
        TeData::DisplayDoll {
            equip, dye, misc, ..
        } => {
            for slot in equip.iter_mut().chain(dye.iter_mut()) {
                fix_loaded_item(slot);
            }
            fix_loaded_item(misc);
        }
        _ => {}
    }
}

/// `TELogicSensor.LogicCheckType` (`TELogicSensor.cs:11-21`) as the port's
/// internal index: the value rides the tile's `frameY / 18`
/// (`FigureCheckType` `:181-204`), so Day..Liquid are `0..=6` and `None` is
/// the unused index 7.
///
/// The C# enum itself is one-based (`None=0, Day=1, Night=2, … Liquid=7`) and
/// the save/`10`-trailer byte is that enum value (`(byte)this.logicCheck`,
/// `:385`), not the `frameY / 18` index. [`sensor_check_to_wire`] /
/// [`sensor_check_from_wire`] are the boundary map; without them a vanilla
/// Day sensor reads as Night and a Liquid sensor drops out of the state match.
/// `None` has no `frameY / 18` value, so the port carries it as
/// [`SENSOR_NONE`] (7); corrupt enum save bytes 8..=255 are stored verbatim so
/// raw 255 round-trips as 255, not `None`.
pub const SENSOR_NONE: u8 = 7;
pub const SENSOR_DAY: u8 = 0;
pub const SENSOR_NIGHT: u8 = 1;
pub const SENSOR_PLAYER_ABOVE: u8 = 2;
pub const SENSOR_WATER: u8 = 3;
pub const SENSOR_LAVA: u8 = 4;
pub const SENSOR_HONEY: u8 = 5;
pub const SENSOR_LIQUID: u8 = 6;
/// The liquid grace (`TELogicSensor.cs:255-262`): the sensor stays On for 15
/// ticks after its liquid disappears.
const SENSOR_LIQUID_GRACE: i32 = 15;

/// The internal index → the C# save/`10`-trailer byte
/// (`(byte)this.logicCheck`, `TELogicSensor.cs:385`): the enum's `None` head
/// plus the `frameY / 18` index. [`SENSOR_NONE`] (the internal 7) writes 0;
/// an unknown enum byte kept from a save (8..=255) goes back verbatim, as the
/// C# casts the enum straight out with no range check. The map is a bijection
/// over all 256 values, so any save byte round-trips.
pub fn sensor_check_to_wire(check: u8) -> u8 {
    match check {
        SENSOR_DAY..=SENSOR_LIQUID => check + 1,
        8..=255 => check,
        _ => 0,
    }
}

/// The C# save byte → the internal index (`TELogicSensor.cs:394`): 1..=7 is
/// Day..Liquid, byte 0 is `None` ([`SENSOR_NONE`]). Any other enum byte is
/// corrupt but the C# keeps it as-is (`(LogicCheckType)reader.ReadByte()`, no
/// range check) and re-emits it, so it is stored verbatim — 255 included.
pub fn sensor_check_from_wire(byte: u8) -> u8 {
    match byte {
        0 => SENSOR_NONE,
        1..=7 => byte - 1,
        _ => byte,
    }
}

/// `FigureCheckType`'s `frameY / 18` switch (`TELogicSensor.cs:181-204`):
/// 0..=6 map to Day..Liquid; anything else leaves the pre-set
/// `LogicCheckType.None` (the C# `switch` has no default arm).
fn sensor_check_from_frame(frame_y: i16) -> u8 {
    match frame_y / 18 {
        0 => SENSOR_DAY,
        1 => SENSOR_NIGHT,
        2 => SENSOR_PLAYER_ABOVE,
        3 => SENSOR_WATER,
        4 => SENSOR_LAVA,
        5 => SENSOR_HONEY,
        6 => SENSOR_LIQUID,
        _ => SENSOR_NONE,
    }
}

/// `GetState(PlayerAbove)`'s box `(x*16 - 32 - 1, y*16 - 160 - 1, 82, 162)`
/// vs the live player hitboxes (`TELogicSensor.cs:219-232`).
fn player_above_box(x: i32, y: i32, player_boxes: &[(i32, i32, i32, i32)]) -> bool {
    let (bx, by) = (x * 16 - 32 - 1, y * 16 - 160 - 1);
    let (bw, bh) = (82, 162);
    player_boxes
        .iter()
        .any(|&(px, py, pw, ph)| bx < px + pw && bx + bw > px && by < py + ph && by + bh > py)
}

/// `FigureCheckType`'s initial `On` (`TELogicSensor.cs:205`): `GetState` is
/// called with its default `instance = null`, so every liquid kind is `false`
/// regardless of the cell's contents; `PlayerAbove` still reads the live
/// player boxes; `None` is `false` (`:272-273`).
fn figure_check_state_on(
    x: i32,
    y: i32,
    check: u8,
    player_boxes: &[(i32, i32, i32, i32)],
    day_time: bool,
) -> bool {
    match check {
        SENSOR_DAY => day_time,
        SENSOR_NIGHT => !day_time,
        SENSOR_PLAYER_ABOVE => player_above_box(x, y, player_boxes),
        _ => false,
    }
}

/// `TELogicSensor.GetState` (`:202-267`): the raw state for the sensor's
/// position and check type. `player_boxes` are the live players' hitboxes in
/// pixels `(x, y, w, h)`; the sensor's On state feeds the liquid grace.
fn sensor_state(
    world: &World,
    x: i32,
    y: i32,
    check: u8,
    on: bool,
    counted: &mut i32,
    player_boxes: &[(i32, i32, i32, i32)],
    day_time: bool,
) -> bool {
    match check {
        SENSOR_DAY => day_time,
        SENSOR_NIGHT => !day_time,
        SENSOR_PLAYER_ABOVE => player_above_box(x, y, player_boxes),
        SENSOR_WATER | SENSOR_LAVA | SENSOR_HONEY | SENSOR_LIQUID => {
            let mut flag = false;
            if let Some(t) = world.tile(x, y) {
                let lava = t.flags & crate::tile::FLAG_LIQUID_LAVA != 0;
                let honey = t.flags & crate::tile::FLAG_LIQUID_HONEY != 0;
                let shimmer = t.flags & crate::tile::FLAG_LIQUID_SHIMMER != 0;
                if t.liquid != 0 {
                    flag = true;
                }
                if !lava && check == SENSOR_LAVA {
                    flag = false;
                }
                if !honey && check == SENSOR_HONEY {
                    flag = false;
                }
                if (honey || lava || shimmer) && check == SENSOR_WATER {
                    flag = false;
                }
            }
            // `:253-262`: the grace keeps the On state for 15 ticks after
            // the liquid disappears.
            if !flag && on {
                if *counted == 0 {
                    *counted = SENSOR_LIQUID_GRACE;
                } else if *counted > 0 {
                    *counted -= 1;
                }
                flag = *counted > 0;
            }
            flag
        }
        _ => false,
    }
}

/// `TELogicSensor.SanityCheck` (`:315-323`): the sensor only survives while
/// its anchor cell is an active tile 423; the C# `Kill`s it otherwise.
fn sensor_sanity_check(world: &World, x: i16, y: i16) -> bool {
    world
        .tile(x as i32, y as i32)
        .is_some_and(|t| t.active() && t.kind == 423)
}

/// The deferred half of `TELogicSensor.Update`: the `tripPoints` the scan
/// queued and the `markedIDsForRemoval` ids, fired / removed by
/// `UpdateEndInternal` (`TELogicSensor.cs:82-104`) after every
/// `TileEntity.Update` has run (`TileEntity.cs:52-60` `PerformUpdates`:
/// `UpdateStart` → `foreach Update` → `UpdateEnd`).
pub struct LogicSensorPending {
    /// `tripPoints` (`TELogicSensor.cs:25`): `(anchor, PlayerAbove)` per
    /// tripped sensor, in scan order.
    pub trips: Vec<((i16, i16), bool)>,
    /// `markedIDsForRemoval` (`TELogicSensor.cs:27`): the `Kill`ed sensors
    /// the `UpdateEnd` pass removes (`:96-103`).
    pub doomed: Vec<u32>,
    /// A05-0083 — `(anchor)` per sensor whose `ChangeState` (`:135-149`)
    /// rewrote the LED/`On`; the host relays `SendTileSquare(-1, x, y)`
    /// (`:141-144`) for each.
    pub changed: Vec<(i16, i16)>,
    /// A05-0083 — `(anchor)` per `Kill`ed sensor that pulsed its switch
    /// (`:364-368`): the C# sends `59 HitSwitch` there too (unconditional
    /// `SendData`, so the app emits it on every role).
    pub kill_hits: Vec<(i16, i16)>,
}

/// `TELogicSensor.Update` (`TELogicSensor.cs:103-152`): the per-sensor state
/// scan — the Day/Night kinds trip the wire on the rising edge only, the rest
/// on every change — collecting the trips that `UpdateEndInternal` later
/// fires through `HitSwitch` (`:85-93`, with the PlayerAbove trips setting
/// `blockPlayerTeleportationForOneIteration` for their hit). A `Kill`'s own
/// `HitSwitch` (`:343-368`) still fires here, during `Update`, as in the C#.
/// `player_boxes` are the live players' pixel hitboxes; `day_time_in` is
/// `Main.dayTime`. Pair with [`flush_logic_sensor_trips`] after the rest of
/// the TE `Update`s (the `UpdateEnd` order).
pub fn scan_logic_sensors(
    world: &mut World,
    wiring: &mut crate::wiring::Wiring,
    day_time_in: bool,
    player_boxes: &[(i32, i32, i32, i32)],
) -> LogicSensorPending {
    let mut trips: Vec<((i16, i16), bool)> = Vec::new();
    let mut doomed: Vec<u32> = Vec::new();
    let mut changed: Vec<(i16, i16)> = Vec::new();
    let mut kill_hits: Vec<(i16, i16)> = Vec::new();
    let entities: Vec<(i16, i16, u8, bool, i32, u32)> = {
        let mut out = Vec::new();
        for e in world.tile_entities.entities() {
            if let TeData::Logic { check, on, counted } = &e.data {
                out.push((e.x, e.y, *check, *on, *counted, e.id));
            }
        }
        out
    };
    for (x, y, check, on, counted, id) in entities {
        // `TELogicSensor.Update`'s switch has no arm for `None` nor for an
        // unknown save byte (`:109-132`, the switch has no `default`): a
        // sensor whose check is not one of Day..Liquid does nothing.
        if check > SENSOR_LIQUID {
            continue;
        }
        let mut counted = counted;
        let state = sensor_state(
            world,
            x as i32,
            y as i32,
            check,
            on,
            &mut counted,
            player_boxes,
            day_time_in,
        );
        let trip = match check {
            SENSOR_DAY | SENSOR_NIGHT => !on && state,
            _ => on != state,
        };
        let changes = on != state;
        // `ChangeState` (`:135-150`): only an attempted state change runs
        // `SanityCheck`, and a sensor whose anchor tile is gone is killed
        // (`SanityCheck` → `Kill`, `:315-323`) instead of flipping the LED.
        if changes && !sensor_sanity_check(world, x, y) {
            // `Kill` (`:338-379`) is not a bare removal: a lit liquid /
            // player-above sensor pulses its switch once before the teardown —
            // `blockPlayerTeleportationForOneIteration` set for the
            // PlayerAbove kind (`:342`), `Wiring.HitSwitch` when the check is
            // PlayerAbove/Water/Lava/Honey/Liquid AND the stored `On` is set
            // (`:343-368`), then the flag reset (`:369`). The
            // `NetMessage.SendData(59)` half (`:367`) is collected in
            // `kill_hits` for the app's net layer. The removal
            // itself still rides `markedIDsForRemoval` (`:370-373`), i.e. the
            // post-scan `doomed` pass below.
            if on
                && matches!(
                    check,
                    SENSOR_PLAYER_ABOVE
                        | SENSOR_WATER
                        | SENSOR_LAVA
                        | SENSOR_HONEY
                        | SENSOR_LIQUID
                )
            {
                wiring.set_block_player_teleportation(check == SENSOR_PLAYER_ABOVE);
                wiring.hit_switch(world, x as i32, y as i32);
                kill_hits.push((x, y)); // `:364-368` SendData(59)
            }
            wiring.set_block_player_teleportation(false);
            doomed.push(id);
            continue;
        }
        if changes {
            // `ChangeState` (`:122-137`): the LED rides `frameX` 0/18.
            if let Some(t) = world.tile_mut(x as i32, y as i32) {
                t.frame_x = if state { 18 } else { 0 };
            }
            // A05-0083 — `ChangeState` sends `SendTileSquare(-1, Position.X,
            // Position.Y)` when `Main.netMode == 2` (`:141-144`); the app
            // relays one per changed cell.
            changed.push((x, y));
        }
        // The grace counter rides every scan (`CountedData` lives on the
        // instance, not on the change); the state change rewrites `On`.
        if let Some(e) = world.tile_entities.by_id_mut(id) {
            if let TeData::Logic {
                on: o, counted: c, ..
            } = &mut e.data
            {
                if changes {
                    *o = state;
                }
                *c = counted;
            }
        }
        if trip {
            trips.push(((x, y), check == SENSOR_PLAYER_ABOVE));
        }
    }
    LogicSensorPending {
        trips,
        doomed,
        changed,
        kill_hits,
    }
}

/// `TELogicSensor.UpdateEndInternal` (`TELogicSensor.cs:82-104`): the trips
/// queued by [`scan_logic_sensors`] fire first (`:85-95`, the PlayerAbove
/// trips setting `blockPlayerTeleportationForOneIteration` for their hit),
/// then the `Kill`s collected during the scan are removed (`:96-103`).
/// `after_trip` runs once per trip right after its `HitSwitch` returned —
/// the sound cues that call filled (the Mech-28 click, then the wired
/// flood's door cues) belong per trip, as every C# `HitSwitch` plays them
/// before the next `tripPoint` (`:85-93`). A05-0083: the callback also gets
/// the trip anchor so the app can emit the host's `59 HitSwitch` (`:89-92`)
/// for that trip.
pub fn flush_logic_sensor_trips(
    world: &mut World,
    wiring: &mut crate::wiring::Wiring,
    pending: LogicSensorPending,
    mut after_trip: impl FnMut(&mut crate::wiring::Wiring, i16, i16),
) {
    for ((tx, ty), player_above) in pending.trips {
        if player_above {
            wiring.set_block_player_teleportation(true);
        }
        wiring.hit_switch(world, tx as i32, ty as i32);
        wiring.set_block_player_teleportation(false);
        after_trip(wiring, tx, ty);
    }
    for id in pending.doomed {
        world.tile_entities.remove_by_id(id);
    }
}

/// `TELogicSensor.Update` + `UpdateEndInternal` (`TELogicSensor.cs:103-152`)
/// in one call: the scan then its flush. For callers that do not run the
/// rest of `TileEntity.PerformUpdates` between the two (the app's pass uses
/// [`scan_logic_sensors`] + [`flush_logic_sensor_trips`] around the training
/// dummies' `Update`, `TileEntity.cs:52-60`).
pub fn update_logic_sensors(
    world: &mut World,
    wiring: &mut crate::wiring::Wiring,
    day_time_in: bool,
    player_boxes: &[(i32, i32, i32, i32)],
) {
    let pending = scan_logic_sensors(world, wiring, day_time_in, player_boxes);
    flush_logic_sensor_trips(world, wiring, pending, |_, _, _| {});
}

/// `FigureCheckState` (`TELogicSensor.cs:277-281`): the check type rides the
/// tile's `frameY / 18` (0..=6 → Day..Liquid, else `None`), and the initial
/// `On` is `FigureCheckType`'s `GetState` call — with its default
/// `instance = null`, so every liquid kind starts `false` and only
/// `PlayerAbove` reads the live player boxes. No wire trip on placement.
///
/// The LED (`GetFrame`'s `frameX = On ? 18 : 0`) needs `&mut World`; the
/// production placement seam writes it after this call (see
/// `run_tile_object_after_placement`). `place` stores the same derived
/// check/`On` for the tile.
pub fn figure_sensor_state(
    tes: &mut TileEntities,
    world: &World,
    x: i16,
    y: i16,
    player_boxes: &[(i32, i32, i32, i32)],
    day_time: bool,
) -> bool {
    let Some(t) = world.tile(x as i32, y as i32) else {
        return false;
    };
    let check = sensor_check_from_frame(t.frame_y);
    let state = figure_check_state_on(x as i32, y as i32, check, player_boxes, day_time);
    let Some(e) = tes.get_at_mut(x, y) else {
        return false;
    };
    if e.kind != TeKind::LogicSensor {
        return false;
    }
    e.data = TeData::Logic {
        check,
        on: state,
        counted: 0,
    };
    state
}

/// `TELogicSensor.OnPlaced` → `FigureCheckState` → `FigureCheckType` +
/// `GetFrame` (`TELogicSensor.cs:46-49`, `:277-313`) over the world: the
/// check type rides the anchor tile's `frameY / 18` (0..=6 → Day..Liquid,
/// else `None`), the initial `On` comes from `FigureCheckType`'s `GetState`
/// with the live player boxes (every liquid kind starts `false`;
/// `PlayerAbove` reads the boxes; `None` is `false`), `GetFrame` writes the
/// LED `frameX = On ? 18 : 0` and the check's `frameY` row (default 0), and
/// the sensor entity stores the same state. `TileEntities::place` only holds
/// `&World`, so the placement paths that own a `&mut World` call this after
/// the insert to be `OnPlaced`-complete.
pub fn figure_check_state(
    world: &mut World,
    x: i16,
    y: i16,
    player_boxes: &[(i32, i32, i32, i32)],
    day_time: bool,
) -> bool {
    let Some(t) = world.tile(x as i32, y as i32) else {
        return false;
    };
    let check = sensor_check_from_frame(t.frame_y);
    let on = figure_check_state_on(x as i32, y as i32, check, player_boxes, day_time);
    // `GetFrame` (`:283-313`): `frameX = On ? 18 : 0`, `frameY` is the
    // check's row (`default: 0` for `None`).
    if let Some(t) = world.tile_mut(x as i32, y as i32) {
        t.frame_x = if on { 18 } else { 0 };
        t.frame_y = if check == SENSOR_NONE {
            0
        } else {
            check as i16 * 18
        };
    }
    if let Some(e) = world.tile_entities.get_at_mut(x, y) {
        if e.kind == TeKind::LogicSensor {
            e.data = TeData::Logic {
                check,
                on,
                counted: 0,
            };
        }
    }
    on
}

/// `TETrainingDummy.Update` (`TETrainingDummy.cs:43-75`): the tied NPC is
/// verified by `npc_tied` (the app knows its entity list); the free dummy
/// spawns when a player's hitbox intersects the 32×48 box inflated by 1600
/// px. Returns the spawn anchors in pixels `(x*16 + 16, y*16 + 48)`; the app
/// spawns the NPC and pokes the id back with `set_dummy_npc`.
///
/// The spawn-only wrapper. [`Self::update_training_dummies_full`] is the
/// faithful form: it also returns the tied NPC ids that `Deactivate` sets
/// `active = false` on (the C# `:147-153`), and honours the `npcSlotsFull`
/// short-circuit (`:54-57`).
pub fn update_training_dummies(
    world: &mut World,
    player_boxes: &[(i32, i32, i32, i32)],
    npc_tied: impl Fn(i32) -> bool,
) -> Vec<(i32, i32)> {
    update_training_dummies_full(world, player_boxes, npc_tied, false).0
}

/// The faithful `TETrainingDummy.Update` pass: returns the spawn anchors and
/// the tied NPC ids to deactivate (C# `Deactivate` sets
/// `Main.npc[npc].active = false`, `TETrainingDummy.cs:147-153`; tr-core has
/// no NPC book, so the app applies it). `npc_slots_full` is the C# static
/// `TETrainingDummy.npcSlotsFull` gate (`:54-57`): once a spawn fails on the
/// NPC cap, no free dummy in the pass scans for a player.
pub fn update_training_dummies_full(
    world: &mut World,
    player_boxes: &[(i32, i32, i32, i32)],
    npc_tied: impl Fn(i32) -> bool,
    npc_slots_full: bool,
) -> (Vec<(i32, i32)>, Vec<i32>) {
    let mut spawns = Vec::new();
    let mut deactivated = Vec::new();
    let entities: Vec<(i16, i16, i32)> = {
        let mut out = Vec::new();
        for e in world.tile_entities.entities() {
            if let TeData::Dummy(npc) = e.data {
                out.push((e.x, e.y, npc));
            }
        }
        out
    };
    for (x, y, npc) in entities {
        if npc != -1 {
            // `:45-53`: the lost tie deactivates — clear the dummy's tie and
            // tell the app which NPC to kill (`Deactivate`'s `active = false`).
            if !npc_tied(npc) {
                if let Some(e) = world.tile_entities.get_at_mut(x, y) {
                    e.data = TeData::Dummy(-1);
                }
                deactivated.push(npc);
            }
            continue;
        }
        // `:54-57`: the cap short-circuit is per-entity (`return` from this
        // dummy's `Update`), so the remaining dummies simply skip their scan.
        if npc_slots_full {
            continue;
        }
        // `:56-74`: the spawn scan — the 32×48 box inflated by 1600 px.
        let (bx, by) = (x as i32 * 16 - 1600, y as i32 * 16 - 1600);
        let (bw, bh) = (32 + 3200, 48 + 3200);
        let near = player_boxes
            .iter()
            .any(|&(px, py, pw, ph)| bx < px + pw && bx + bw > px && by < py + ph && by + bh > py);
        if near {
            spawns.push((x as i32 * 16 + 16, y as i32 * 16 + 48));
        }
    }
    (spawns, deactivated)
}

/// Pokes the tied NPC id back into the dummy entity (`Activate`'s
/// `this.npc = num`).
pub fn set_dummy_npc(world: &mut World, x: i16, y: i16, npc: i32) -> bool {
    let Some(e) = world.tile_entities.get_at_mut(x, y) else {
        return false;
    };
    if e.kind != TeKind::TrainingDummy {
        return false;
    }
    e.data = TeData::Dummy(npc);
    true
}

/// `TEHatRack.WriteExtraData` (`TEHatRack.cs:56-84`): the presence bitsByte
/// over `!Item.IsAir` (not merely a stored slot), then each non-air slot as
/// the item triple. An air slot (`type<=0 || stack<=0`) carries neither a bit
/// nor a triple.
pub fn hat_rack_write(items: &[Option<TeItem>; 2], dyes: &[Option<TeItem>; 2], w: &mut Writer) {
    let mut bits = 0u8;
    for (bit, item) in items.iter().chain(dyes.iter()).enumerate() {
        if item.is_some_and(|item| !item.is_air()) {
            bits |= 1 << bit;
        }
    }
    w.u8(bits);
    for item in items
        .iter()
        .chain(dyes.iter())
        .flatten()
        .filter(|item| !item.is_air())
    {
        item.write(w);
    }
}

pub fn hat_rack_read(r: &mut Reader<'_>) -> Option<([Option<TeItem>; 2], [Option<TeItem>; 2])> {
    let bits = r.u8()?;
    let mut slots: [Option<TeItem>; 4] = [None, None, None, None];
    for (bit, slot) in slots.iter_mut().enumerate() {
        if bits & (1 << bit) != 0 {
            *slot = Some(TeItem::read(r)?);
        }
    }
    Some((
        [slots[0].take(), slots[1].take()],
        [slots[2].take(), slots[3].take()],
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::{Tile, FLAG_ACTIVE};

    fn world_with_frame() -> World {
        let mut w = World::new("t".into(), 32, 32);
        // Item frame tile 395, 2×2: the anchor at (10,10) with frameX 0,
        // frameY 0; the rest of the frame at frameX 36/72... only the anchor
        // check runs here.
        let i = w.index(10, 10);
        w.tiles[i] = Tile {
            kind: 395,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        w
    }

    #[test]
    fn registration_order_matches_the_manager() {
        // `TileEntitiesManager.RegisterAll` (`:26-39`): the ids are the
        // registration order.
        assert_eq!(TeKind::TrainingDummy as u8, 0);
        assert_eq!(TeKind::ItemFrame as u8, 1);
        assert_eq!(TeKind::LogicSensor as u8, 2);
        assert_eq!(TeKind::DisplayDoll as u8, 3);
        assert_eq!(TeKind::WeaponsRack as u8, 4);
        assert_eq!(TeKind::HatRack as u8, 5);
        assert_eq!(TeKind::FoodPlatter as u8, 6);
        assert_eq!(TeKind::TeleportationPylon as u8, 7);
        assert_eq!(TeKind::DeadCellsDisplayJar as u8, 8);
        assert_eq!(TeKind::KiteAnchor as u8, 9);
        assert_eq!(TeKind::CritterAnchor as u8, 10);
        assert_eq!(TeKind::from_id(10), Some(TeKind::CritterAnchor));
        assert_eq!(TeKind::from_id(11), None);
    }

    // ---- W4-g51 (S1-I-1 final): the g50 86 networkSend seams ----
    // Lifted from origin/task/W4-g50-net-apply-arms-3 549819cb for the
    // TE-family apply arms (121/122/123/124/133/149/156).
    // WRITTEN NOT RUN (code-only swarm, no compiler).

    /// The `networkSend: true` shape differs from the save shape: the
    /// one-slot item kinds drop the presence byte, the dummy narrows to a
    /// short, the logic sensor writes nothing (`TELogicSensor.cs:381-397`).
    #[test]
    fn w4_g51_the_net_codec_differs_from_the_save_codec() {
        // Item frame: the raw triple, no presence byte. A sword with a
        // rollable prefix (1 = Keen, `PrefixLegacy.Prefixes.PrefixesForSwords`)
        // so the decode is unchanged by `Item.Prefix` validation
        // (`TEItemFrame.cs:51`).
        let e = TileEntity {
            id: 3,
            x: 10,
            y: 10,
            kind: TeKind::ItemFrame,
            data: TeData::Item(Some(TeItem {
                kind: 1909,
                prefix: 1,
                stack: 1,
            })),
        };
        let mut net = Writer::new();
        e.write_net(&mut net);
        let net = net.into_inner();
        // type 1 + x + y + triple = 1 + 2 + 2 + 5 = 10 bytes, no id.
        assert_eq!(net.len(), 10);
        assert_eq!(net[0], 1);
        // `short type` (1909), `byte prefix` (1), `short stack` (1).
        assert_eq!(&net[5..], &[0x75, 0x07, 1, 1, 0]);
        let back = TileEntity::read_net(&mut Reader::new(&net)).expect("decode");
        assert_eq!(back.data, e.data);
        // The port's native `.trwld` save shape (`TileEntity::write`) carries
        // the id + a presence byte before the triple; the C# `SaveTileEntities`
        // shape (no presence byte) is `write_cs_save`.
        let mut save = Writer::new();
        e.write(&mut save);
        assert_eq!(save.into_inner().len(), 15);
        // An empty frame writes the air triple, reads back as None.
        let empty = TileEntity {
            data: TeData::Item(None),
            ..e.clone()
        };
        let mut w = Writer::new();
        empty.write_net(&mut w);
        let bytes = w.into_inner();
        assert_eq!(&bytes[5..], &[0, 0, 0, 0, 0]);
        let back = TileEntity::read_net(&mut Reader::new(&bytes)).expect("decode");
        assert_eq!(back.data, TeData::Item(None));
        // The Dead Cells jar rides the same one-slot net shape
        // (`TEDeadCellsDisplayJar.cs:40-53`).
        let jar = TileEntity {
            id: 0,
            x: 4,
            y: 5,
            kind: TeKind::DeadCellsDisplayJar,
            data: TeData::Item(Some(TeItem {
                kind: 5334,
                prefix: 0,
                stack: 1,
            })),
        };
        let mut w = Writer::new();
        jar.write_net(&mut w);
        let bytes = w.into_inner();
        assert_eq!(bytes.len(), 10);
        let back = TileEntity::read_net(&mut Reader::new(&bytes)).expect("decode");
        assert_eq!(back.data, jar.data);
        // The dummy: a short on the wire, while the port's `.trwld` save
        // writes it as an i32 (`TETrainingDummy.WriteExtraData` writes a short
        // in both; the C# SaveTileEntities payload is 2 bytes).
        let dummy = TileEntity {
            id: 0,
            x: 4,
            y: 5,
            kind: TeKind::TrainingDummy,
            data: TeData::Dummy(17),
        };
        let mut w = Writer::new();
        dummy.write_net(&mut w);
        let bytes = w.into_inner();
        assert_eq!(bytes.len(), 1 + 2 + 2 + 2);
        assert_eq!(&bytes[5..], &17i16.to_le_bytes());
        let back = TileEntity::read_net(&mut Reader::new(&bytes)).expect("decode");
        assert_eq!(back.data, TeData::Dummy(17));
        // The logic sensor: nothing on the wire, the ctor state on read.
        let sensor = TileEntity {
            id: 1,
            x: 6,
            y: 7,
            kind: TeKind::LogicSensor,
            data: TeData::Logic {
                check: 3,
                on: true,
                counted: 9,
            },
        };
        let mut w = Writer::new();
        sensor.write_net(&mut w);
        let bytes = w.into_inner();
        assert_eq!(bytes.len(), 1 + 2 + 2);
        let back = TileEntity::read_net(&mut Reader::new(&bytes)).expect("decode");
        // The network send carries no check byte (`TELogicSensor.cs:381-388`),
        // so the decode keeps the ctor state: the port's internal `None`
        // sentinel (7; the internal 0..=6 index is Day..Liquid, mapped from
        // the C# save byte 1..=7 by `sensor_check_from_wire`).
        assert_eq!(
            back.data,
            TeData::Logic {
                check: crate::tile_entities::SENSOR_NONE,
                on: false,
                counted: 0
            }
        );
    }

    /// `add_net` lands the record at the forced id (`MessageBuffer.cs:3383`)
    /// without touching `next_id` (C# `TileEntity.Add`, `TileEntity.cs:78-89`,
    /// never writes `TileEntitiesNextID`), and `remove_by_id` tombstones it
    /// (`TileEntity.Remove`, `:118-133`).
    #[test]
    fn w4_g51_add_net_forces_the_id_and_remove_tombstones() {
        let mut book = TileEntities::default();
        let e = TileEntity {
            id: 5,
            x: 10,
            y: 10,
            kind: TeKind::ItemFrame,
            data: TeData::Item(Some(TeItem {
                kind: 29,
                prefix: 0,
                stack: 1,
            })),
        };
        assert!(book.add_net(e.clone()));
        assert_eq!(book.get_by_id(5).map(|x| x.kind), Some(TeKind::ItemFrame));
        assert_eq!(book.get_at(10, 10).map(|x| x.id), Some(5));
        // `TileEntity.Add` does not move `TileEntitiesNextID`: the counter
        // stays 0 after a foreign-id 86, so the next placement takes id 0.
        assert_eq!(book.next_id(), 0);
        // The removal drops both books; the id slot tombstones.
        let out = book.remove_by_id(5).expect("removed");
        assert_eq!(out.0, TeKind::ItemFrame);
        assert!(book.get_at(10, 10).is_none());
        assert_eq!(book.live_entities().count(), 0);
        // A removal of an unknown id is a no-op (the C# TryGet gate); the
        // tombstoned slot is no longer live either.
        assert!(book.remove_by_id(99).is_none());
        assert!(book.remove_by_id(5).is_none());
        // The next local placement writes its own `next_id` slot (0), even
        // though the dense book was padded up to the foreign id 5.
        let next = book.place_unchecked(TeKind::ItemFrame, 4, 4);
        assert_eq!(next, 0);
        assert_eq!(book.get_at(4, 4).map(|e| e.id), Some(0));
        assert_eq!(book.get_by_id(0).map(|e| (e.x, e.y)), Some((4, 4)));
    }

    /// c29093/c29103/c29105: a removed id reads as absent from both books like
    /// the C# `ByID.Remove` (`TileEntity.cs:126`) — `get_by_id`/`by_id_mut`
    /// fail and `set_item` refuses the stale write instead of resurrecting the
    /// tombstoned slot.
    #[test]
    fn tombstoned_ids_read_as_absent_and_refuse_set_item() {
        let mut book = TileEntities::default();
        let id = book.place_unchecked(TeKind::ItemFrame, 10, 10);
        assert!(book.set_item(id, Some(TeItem { kind: 42, prefix: 0, stack: 1 })));
        assert!(book.remove_by_id(id).is_some());
        assert!(book.get_by_id(id).is_none());
        assert!(book.by_id_mut(id).is_none());
        assert!(!book.set_item(id, Some(TeItem { kind: 42, prefix: 0, stack: 1 })));
        assert!(book.item(id).is_none());
        assert_eq!(book.live_entities().count(), 0);
    }

    /// A09-0395 / `TileEntity.Add` (`TileEntity.cs:78-89`): `ByID[ent.ID] = ent`
    /// stores any `int` id in its `Dictionary`, so an `86` whose id is past the
    /// dense band (a host's `AssignNewID` counter after 65 536 placements)
    /// must land instead of being dropped. The sparse `by_id_high` map keeps
    /// the dense `by_id` vector from padding up to the forced id.
    #[test]
    fn a09_0395_add_net_accepts_high_ids_without_dense_padding() {
        let mut book = TileEntities::default();
        let huge_id = TILE_ENTITY_DENSE_LIMIT as u32;
        let huge = TileEntity {
            id: huge_id,
            x: 10,
            y: 10,
            kind: TeKind::ItemFrame,
            data: TeData::Item(None),
        };
        assert!(book.add_net(huge));
        assert_eq!(book.next_id(), 0);
        assert_eq!(book.live_entities().count(), 1);
        assert_eq!(book.get_by_id(huge_id).map(|e| (e.x, e.y)), Some((10, 10)));
        assert_eq!(book.get_at(10, 10).map(|e| e.id), Some(huge_id));
        assert!(book.by_id_mut(huge_id).is_some());
        assert_eq!(book.entities().count(), 1);
        // The sparse insert does not pad the dense vector.
        assert!(book.by_id.is_empty());
        assert_eq!(book.by_id_high.len(), 1);
        // The save writer walks `ByID` and sees the high-id entity
        // (`SaveTileEntities`, `WorldFile.cs:3368-3372`).
        let mut save = Writer::new();
        book.write_all(&mut save);
        let saved = save.into_inner();
        assert_eq!(u32::from_le_bytes(saved[..4].try_into().unwrap()), 1);
        // `LoadTileEntities` discards the stored id and renumbers sequentially
        // (`WorldFile.cs:3385`), so the record round-trips as id 0.
        let world = world_with_frame();
        let mut r = Reader::new(&saved);
        let loaded = TileEntities::read_all(&mut r, &world).expect("the record parses");
        assert_eq!(loaded.get_by_id(0).map(|e| (e.x, e.y)), Some((10, 10)));
        assert_eq!(loaded.next_id(), 1);
        // Re-adding the same id at another cell drops the stale cell
        // (`ByPosition[ent.Position] = ent`).
        let moved = TileEntity {
            id: huge_id,
            x: 12,
            y: 12,
            kind: TeKind::ItemFrame,
            data: TeData::Item(None),
        };
        assert!(book.add_net(moved));
        assert!(book.get_at(10, 10).is_none());
        assert_eq!(book.get_at(12, 12).map(|e| e.id), Some(huge_id));
        assert_eq!(book.live_entities().count(), 1);
        // `Remove` drops it from both books and frees its `ByID` slot; the
        // next local placement still takes `next_id` 0 in the dense band.
        let out = book.remove_by_id(huge_id).expect("removed");
        assert_eq!(out.0, TeKind::ItemFrame);
        assert!(book.get_by_id(huge_id).is_none());
        assert!(book.get_at(12, 12).is_none());
        assert!(book.by_id_high.is_empty());
        assert_eq!(book.live_entities().count(), 0);
        let next = book.place_unchecked(TeKind::ItemFrame, 4, 4);
        assert_eq!(next, 0);
        assert_eq!(book.next_id(), 1);
        // A normal forced id still lands and pads only its small gap; like
        // the C# `TileEntity.Add`, it does not advance `next_id`.
        let ok = TileEntity {
            id: 3,
            x: 20,
            y: 20,
            kind: TeKind::ItemFrame,
            data: TeData::Item(None),
        };
        assert!(book.add_net(ok));
        assert_eq!(book.get_at(20, 20).map(|e| e.id), Some(3));
        assert_eq!(book.next_id(), 1);
        assert_eq!(book.by_id.len(), 4);
        // The save loader keeps its own wider record ceiling.
        assert!(TILE_ENTITY_DENSE_LIMIT < MAX_TILE_ENTITIES);
    }

    /// A09-0221 / `LoadTileEntities` (`WorldFile.cs:3380-3391`): a corrupt
    /// count past [`MAX_TILE_ENTITIES`] bails before reading any record (the
    /// old staging `Vec<TileEntity>` let a huge count allocate records up to
    /// the first short read), while a count at the ceiling still resolves
    /// through the read loop.
    #[test]
    fn a09_0221_read_all_rejects_count_past_ceiling() {
        let w = World::new("t".into(), 32, 32);
        let record = |buf: &mut Writer| {
            TileEntity {
                id: 0,
                x: 5,
                y: 5,
                kind: TeKind::TrainingDummy,
                data: TeData::Dummy(-1),
            }
            .write(buf);
        };
        // One valid record behind the count: with the guard only the u32
        // count is consumed (pos == 4); an unbounded loader would consume the
        // record bytes before failing on the missing second record.
        let mut buf = Writer::new();
        buf.u32((MAX_TILE_ENTITIES + 1) as u32);
        record(&mut buf);
        let bytes = buf.into_inner();
        let mut r = Reader::new(&bytes);
        assert!(TileEntities::read_all(&mut r, &w).is_none());
        assert_eq!(r.pos(), 4, "the count guard bails before any record");
        // `u32::MAX` (a negative C# `int`) is rejected the same way.
        let bytes = u32::MAX.to_le_bytes();
        let mut r = Reader::new(&bytes);
        assert!(TileEntities::read_all(&mut r, &w).is_none());
        assert_eq!(r.pos(), 4);
        // At the ceiling the loader still parses; the single record here is
        // followed by EOF, so the short read is the only failure.
        let mut buf = Writer::new();
        buf.u32(MAX_TILE_ENTITIES as u32);
        record(&mut buf);
        let bytes = buf.into_inner();
        let mut r = Reader::new(&bytes);
        assert!(TileEntities::read_all(&mut r, &w).is_none());
        assert!(r.pos() > 4, "a count within the ceiling enters the read loop");
        // The staging `records` Vec is gone: records convert as they are read.
        let src = include_str!("tile_entities.rs");
        let prod = src.split("#[cfg(test)]").next().unwrap_or(src);
        assert!(prod.contains("if count as usize > MAX_TILE_ENTITIES"));
        let staging = ["let mut records: Vec<", "TileEntity> = Vec::new();"].concat();
        assert!(!prod.contains(&staging));
    }

    #[test]
    fn item_frame_validity_checks_the_frames() {
        let mut w = world_with_frame();
        // `TEItemFrame.ValidTile` (`TEItemFrame.cs:31-38`: active, type 395,
        // `frameY == 0`, `frameX % 36 == 0`): the anchor cell is valid, an
        // empty neighbour cell is not (the `t.active()` arm).
        assert!(TeKind::ItemFrame.is_tile_valid(&w, 10, 10));
        assert!(!TeKind::ItemFrame.is_tile_valid(&w, 11, 10));
        // An inactive tile fails `t.active()` even with the right frames.
        w.tile_mut(10, 10).unwrap().flags &= !FLAG_ACTIVE;
        assert!(!TeKind::ItemFrame.is_tile_valid(&w, 10, 10));
        w.tile_mut(10, 10).unwrap().flags |= FLAG_ACTIVE;
        // frameX 36 (the second frame column) is valid too.
        w.tile_mut(10, 10).unwrap().frame_x = 36;
        assert!(TeKind::ItemFrame.is_tile_valid(&w, 10, 10));
        // frameX 18 is a non-anchor frame → invalid.
        w.tile_mut(10, 10).unwrap().frame_x = 18;
        assert!(!TeKind::ItemFrame.is_tile_valid(&w, 10, 10));
        w.tile_mut(10, 10).unwrap().frame_x = 0;
        // frameY 18 → invalid.
        w.tile_mut(10, 10).unwrap().frame_y = 18;
        assert!(!TeKind::ItemFrame.is_tile_valid(&w, 10, 10));
    }

    /// A world whose anchor cell (10,10) holds `kind` at the given frames.
    fn world_with_anchor(kind: u16, frame_x: i16, frame_y: i16) -> World {
        let mut w = World::new("t".into(), 32, 32);
        let i = w.index(10, 10);
        w.tiles[i] = Tile {
            kind,
            frame_x,
            frame_y,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        w
    }

    #[test]
    fn the_critter_anchor_requires_the_lady_bug_tile() {
        // F1 (Phase-5 review N1): `TECritterAnchor.IsTileValidForEntity`
        // (`TECritterAnchor.cs:24-32`) returns `tile.type == 724` — an
        // anchor on any other active tile is dropped by
        // `LoadTileEntities`'s removal pass, so it must not survive here.
        let on_anchor = world_with_anchor(724, 0, 0);
        assert!(TeKind::CritterAnchor.is_tile_valid(&on_anchor, 10, 10));
        let on_dirt = world_with_anchor(0, 0, 0);
        assert!(!TeKind::CritterAnchor.is_tile_valid(&on_dirt, 10, 10));
        let on_item_frame = world_with_anchor(395, 0, 0);
        assert!(!TeKind::CritterAnchor.is_tile_valid(&on_item_frame, 10, 10));
        // The kind alone decides — frames are not part of the check.
        let off_frame = world_with_anchor(724, 18, 18);
        assert!(TeKind::CritterAnchor.is_tile_valid(&off_frame, 10, 10));
        // An inactive cell has no anchor (`tile.active()`'s head check).
        let mut cleared = world_with_anchor(724, 0, 0);
        cleared.tile_mut(10, 10).unwrap().flags &= !FLAG_ACTIVE;
        assert!(!TeKind::CritterAnchor.is_tile_valid(&cleared, 10, 10));
        // The tile id the port now reports is the C# anchor tile.
        assert_eq!(TeKind::CritterAnchor.tile(), 724);
        // The kite anchor keeps its own kind (723) and is likewise kind-only.
        let on_kite = world_with_anchor(723, 18, 0);
        assert!(TeKind::KiteAnchor.is_tile_valid(&on_kite, 10, 10));
        assert!(!TeKind::KiteAnchor.is_tile_valid(&on_kite, 11, 10));
    }

    #[test]
    fn the_display_doll_validity_checks_the_frames() {
        // The same check the load path runs, asserted directly: the doll
        // needs the 470 anchor at frameY 0 / frameX % 36 == 0
        // (`TEDisplayDoll.cs:863-870`).
        let mut w = world_with_anchor(470, 0, 0);
        assert!(TeKind::DisplayDoll.is_tile_valid(&w, 10, 10));
        w.tile_mut(10, 10).unwrap().frame_x = 18;
        assert!(!TeKind::DisplayDoll.is_tile_valid(&w, 10, 10));
        w.tile_mut(10, 10).unwrap().frame_x = 36;
        assert!(TeKind::DisplayDoll.is_tile_valid(&w, 10, 10));
        w.tile_mut(10, 10).unwrap().frame_y = 36;
        assert!(!TeKind::DisplayDoll.is_tile_valid(&w, 10, 10));
    }

    #[test]
    fn place_and_remove_round_trip_the_books() {
        let w = world_with_frame();
        let mut tes = TileEntities::default();
        let id = tes.place(&w, TeKind::ItemFrame, 10, 10).unwrap();
        assert_eq!(id, 0);
        assert!(tes.get_at(10, 10).is_some());
        assert_eq!(tes.get_at(10, 11), None);
        // The same position is rejected (ByPosition).
        assert!(tes.place(&w, TeKind::ItemFrame, 10, 10).is_none());
        // The invalid frame is rejected (ValidTile).
        assert!(tes.place(&w, TeKind::ItemFrame, 12, 12).is_none());
        // Removal returns the payload and clears both books.
        assert!(tes.set_item(
            id,
            Some(TeItem {
                kind: 50,
                prefix: 0,
                stack: 1
            })
        ));
        let (kind, data) = tes.remove_at(10, 10).unwrap();
        assert_eq!(kind, TeKind::ItemFrame);
        assert_eq!(
            data,
            TeData::Item(Some(TeItem {
                kind: 50,
                prefix: 0,
                stack: 1
            }))
        );
        assert!(tes.get_at(10, 10).is_none());
    }

    #[test]
    fn weapon_rack_and_food_platter_frames() {
        let mut w = World::new("t".into(), 32, 32);
        let i = w.index(5, 5);
        w.tiles[i] = Tile {
            kind: 471,
            frame_x: 54,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        assert!(TeKind::WeaponsRack.is_tile_valid(&w, 5, 5));
        w.tiles[i].frame_x = 18;
        assert!(!TeKind::WeaponsRack.is_tile_valid(&w, 5, 5));

        let j = w.index(8, 8);
        w.tiles[j] = Tile {
            kind: 520,
            ..Default::default()
        };
        w.tiles[j].flags |= FLAG_ACTIVE;
        assert!(TeKind::FoodPlatter.is_tile_valid(&w, 8, 8));
        w.tiles[j].frame_y = 18;
        assert!(!TeKind::FoodPlatter.is_tile_valid(&w, 8, 8));
    }

    #[test]
    fn the_item_triple_round_trips_the_c_sharp_layout() {
        // Pure tr-core codec pass (the tr-app `Item.Prefix` validator hook is
        // not installed in this crate's unit tests), so the raw wire byte 42
        // on kind 75 survives as-is. With tr-app's `validate_te_prefix`
        // installed (`prefix.rs`), `Item.Prefix(byte)` (`Item.cs:505-512`)
        // resets a non-prefixable kind's prefix to 0; what this test pins is
        // the wire layout.
        let item = TeItem {
            kind: 75,
            prefix: 42,
            stack: 250,
        };
        let mut w = Writer::new();
        item.write(&mut w);
        let buf = w.into_inner();
        let mut r = Reader::new(&buf);
        assert_eq!(TeItem::read(&mut r), Some(item));
        // 2 + 1 + 2 = 5 bytes (`TEItemFrame.WriteExtraData`): `short type`
        // then `byte prefix` then `short stack`, all little-endian
        // (`TEItemFrame.cs:40-45`). A swapped field order fails here.
        assert_eq!(buf, [75u8, 0, 42, 250, 0]);
        assert_eq!(buf.len(), 5);
    }

    #[test]
    fn the_hat_rack_presence_bits_round_trip() {
        let items = [
            Some(TeItem {
                kind: 100,
                prefix: 1,
                stack: 1,
            }),
            None,
        ];
        let dyes = [
            None,
            Some(TeItem {
                kind: 3454,
                prefix: 0,
                stack: 1,
            }),
        ];
        let mut w = Writer::new();
        hat_rack_write(&items, &dyes, &mut w);
        let buf = w.into_inner();
        let mut r = Reader::new(&buf);
        let (items2, dyes2) = hat_rack_read(&mut r).unwrap();
        assert_eq!(items, items2);
        assert_eq!(dyes, dyes2);
        // bitsByte + 5 + 5 bytes. The bit pair is the C# layout
        // (`TEHatRack.cs:59-62`: bits 0-1 items, 2-3 dyes) and each triple is
        // `short type, byte prefix, short stack` (`:64-83`), so a swapped
        // pair/order fails here.
        assert_eq!(
            buf,
            [0x09u8, 100, 0, 1, 1, 0, 0x7E, 0x0D, 0, 1, 0]
        );
        assert_eq!(buf.len(), 11);
    }

    #[test]
    fn the_air_test_uses_the_signed_item_type() {
        // `Item.IsAir` (`Item.cs:379-389`): `type > 0 ? stack <= 0 : true`.
        // The on-disk type is a signed `short` (`TEItemFrame.cs:42`), so a
        // wire `-1` (read as 65535) is air like the C# — it carries neither a
        // hat-rack presence bit nor a triple.
        let negative_kind = TeItem {
            kind: (-1i16) as u16,
            prefix: 0,
            stack: 1,
        };
        assert!(negative_kind.is_air(), "a negative wire type is air");
        let live = TeItem {
            kind: 75,
            prefix: 0,
            stack: 1,
        };
        assert!(!live.is_air());
        let empty_stack = TeItem {
            kind: 75,
            prefix: 0,
            stack: 0,
        };
        assert!(empty_stack.is_air());
        let items = [Some(negative_kind), None];
        let mut w = Writer::new();
        hat_rack_write(&items, &[None, None], &mut w);
        assert_eq!(w.into_inner(), [0u8], "no bit, no triple");
    }

    #[test]
    fn an_item_type_past_item_id_count_clamps_to_air() {
        // `TEItemFrame.ReadExtraData` → `item.netDefaults(type)` →
        // `SetDefaults` (`Item.cs:40853-40878`): `type >= ItemID.Count`
        // (`6196`, `ItemID.cs:13936`) is forced to `type = 0`; the wire
        // `item.Prefix(prefix)` then leaves the prefix 0 on a type-0 item
        // (`CanHavePrefixes` → `GetRollablePrefixes() == null`,
        // `Item.cs:487-490`, `:1096-1132`), and the wire stack is assigned
        // afterwards (`TEItemFrame.cs:52`).
        let mut w = Writer::new();
        w.i16(6196);
        w.u8(42);
        w.i16(5);
        let item = TeItem::read(&mut Reader::new(&w.into_inner())).expect("triple");
        assert_eq!(
            item,
            TeItem {
                kind: 0,
                prefix: 0,
                stack: 5
            },
            "ItemID.Count (6196) is the first air id"
        );
        assert!(item.is_air());
        assert!(!item.is_zero(), "the wire stack still rides the triple");
        // The last valid id stays (6195 < Count).
        let mut w = Writer::new();
        w.i16(6195);
        w.u8(0);
        w.i16(5);
        let item = TeItem::read(&mut Reader::new(&w.into_inner())).expect("triple");
        assert_eq!(item.kind, 6195);
        // A wire type below the negative switch table matches no
        // `netDefaults` case, so the fresh item stays type 0 / prefix 0.
        let mut w = Writer::new();
        w.i16(-49);
        w.u8(7);
        w.i16(1);
        let item = TeItem::read(&mut Reader::new(&w.into_inner())).expect("triple");
        assert_eq!(
            item,
            TeItem {
                kind: 0,
                prefix: 0,
                stack: 1
            }
        );
        // A mapped negative id (-1 → 3521, `Item.cs:1212-1214`) keeps the
        // wire prefix: 3521 is prefixable and prefix 7 only changes size, so
        // `Item.Prefix(7)` accepts it (`Item.cs:558-562`, `:1058-1074`) — 7
        // with or without the tr-app decode hook installed.
        let mut w = Writer::new();
        w.i16(-1);
        w.u8(7);
        w.i16(1);
        let item = TeItem::read(&mut Reader::new(&w.into_inner())).expect("triple");
        assert_eq!(item.kind, 3521);
        assert_eq!(item.prefix, 7);
    }

    /// One valid anchor tile per kind the save layout covers, each entity
    /// placed through the gated `place` and given its payload.
    fn world_with_entities() -> World {
        let mut w = World::new("t".into(), 64, 64);
        // (x, y, tile kind, frameX, frameY, entity kind) — every frame pair
        // passes its `ValidTile` check (`TEItemFrame.cs:39-42`,
        // `TEHatRack.cs:409-410`, `TETrainingDummy.cs:95`,
        // `TELogicSensor.cs:158-160`, `TETeleportationPylon.cs:135-139`).
        let anchors = [
            (5i16, 5i16, 378u16, 0i16, 0i16, TeKind::TrainingDummy),
            (10, 10, 395, 0, 0, TeKind::ItemFrame),
            (15, 15, 423, 0, 18, TeKind::LogicSensor),
            (20, 20, 597, 54, 0, TeKind::TeleportationPylon),
            (25, 25, 475, 54, 0, TeKind::HatRack),
        ];
        for &(x, y, kind, frame_x, frame_y, _) in &anchors {
            let i = w.index(x as i32, y as i32);
            w.tiles[i] = Tile {
                kind,
                frame_x,
                frame_y,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        // `place` reads the world and the books at once — take them apart the
        // way `world_with_sensor` does.
        let mut tes = std::mem::take(&mut w.tile_entities);
        for &(x, y, _, _, _, te) in &anchors {
            assert!(tes.place(&w, te, x, y).is_some(), "{te:?} must place");
        }
        w.tile_entities = tes;
        // The payloads: the dummy's NPC tie, the frame's item, the sensor's
        // check/LED/grace, the pylon's nothing, the hat rack's slots.
        assert!(set_dummy_npc(&mut w, 5, 5, 7));
        let frame = w.tile_entities.get_at(10, 10).unwrap().id;
        // Prefixable sword (3507 Copper Shortsword) with its accepted
        // Legendary prefix 81 (`Item.Prefix`, `Item.cs:558-562`, `prefix.rs`
        // witness), so the loaded payload is unchanged with the tr-app
        // validator installed as well.
        assert!(w.tile_entities.set_item(frame, Some(TeItem { kind: 3507, prefix: 81, stack: 7 })));
        w.tile_entities.get_at_mut(15, 15).unwrap().data = TeData::Logic {
            check: SENSOR_NIGHT,
            on: true,
            counted: 3,
        };
        w.tile_entities.get_at_mut(25, 25).unwrap().data = TeData::HatRack(
            [Some(TeItem { kind: 100, prefix: 1, stack: 1 }), None],
            // Not a banned kind (`ITEMS_THAT_SHOULD_NOT_BE_IN_INVENTORY`):
            // the load now runs the `FixAgainstExploit` pass, which would
            // wipe a banned slot and break the round-trip assertion.
            [None, Some(TeItem { kind: 75, prefix: 0, stack: 1 })],
        );
        w
    }

    #[test]
    fn the_books_round_trip_the_save_layout() {
        let w = world_with_entities();
        let mut buf = Writer::new();
        w.tile_entities.write_all(&mut buf);
        let bytes = buf.into_inner();
        let mut r = Reader::new(&bytes);
        let loaded = TileEntities::read_all(&mut r, &w).expect("the records parse");
        assert_eq!(r.pos(), bytes.len(), "every byte is consumed");

        // ids, positions, kinds and payloads survive exactly.
        let before: Vec<&TileEntity> = w.tile_entities.entities().collect();
        let after: Vec<&TileEntity> = loaded.entities().collect();
        assert_eq!(before.len(), after.len());
        for (a, b) in before.iter().zip(&after) {
            assert_eq!((a.id, a.x, a.y, a.kind), (b.id, b.x, b.y, b.kind));
            // The logic sensor's grace is runtime-only in C# (`CountedData`,
            // `TELogicSensor.cs:381-397`; C# `SaveTileEntities` never writes
            // it): only the port's `.trwld` payload carries it, and the load
            // resets it, so that one payload is compared below instead.
            if !matches!(a.data, TeData::Logic { .. }) {
                assert_eq!(a.data, b.data);
            }
            // both books are rebuilt: the stored id and the cell.
            assert_eq!(loaded.get_at(b.x, b.y).map(|e| e.id), Some(b.id));
            assert_eq!(loaded.get_by_id(b.id).map(|e| (e.x, e.y)), Some((b.x, b.y)));
        }
        assert_eq!(loaded.next_id, w.tile_entities.next_id);

        // The payloads, per kind.
        assert_eq!(loaded.get_by_id(0).unwrap().data, TeData::Dummy(7));
        assert_eq!(
            loaded.get_by_id(1).unwrap().data,
            TeData::Item(Some(TeItem { kind: 3507, prefix: 81, stack: 7 }))
        );
        assert_eq!(
            loaded.get_by_id(2).unwrap().data,
            // The load restarts the liquid grace (`CountedData` is
            // runtime-only in C#, `TELogicSensor.cs:381-397`; only the port's
            // `.trwld` payload carries it); the LED rides `on`, so
            // `check`/`on` still survive exactly.
            TeData::Logic { check: SENSOR_NIGHT, on: true, counted: 0 }
        );
        assert_eq!(loaded.get_by_id(3).unwrap().data, TeData::None);
        assert_eq!(
            loaded.get_by_id(4).unwrap().data,
            TeData::HatRack(
                [Some(TeItem { kind: 100, prefix: 1, stack: 1 }), None],
                [None, Some(TeItem { kind: 75, prefix: 0, stack: 1 })]
            )
        );
    }

    #[test]
    fn write_all_is_deterministic_and_pins_the_trwld_layout() {
        let w = world_with_entities();
        let mut a = Writer::new();
        w.tile_entities.write_all(&mut a);
        let mut b = Writer::new();
        w.tile_entities.write_all(&mut b);
        let (a, b) = (a.into_inner(), b.into_inner());
        assert_eq!(a, b);

        // The port's own `.trwld` save layout (`TileEntity::write`, NOT the
        // C# `SaveTileEntities` shape, `WorldFile.cs:3364-3375`): u32 count,
        // then a record per entity — u8 kind, u32 id, i16 x, i16 y (9 bytes)
        // plus the port payload: dummy i32 4, item frame presence byte 1 +
        // triple 5, sensor check byte 1 + On byte 1 + CountedData i32 4,
        // pylon 0, hat rack bits 1 + triple 5 + triple 5. The C#-shape codec
        // is `write_cs_save`/`read_cs_save` (payloads dummy 2, frame 5 with
        // no presence byte, sensor 2 with no CountedData).
        assert_eq!(a.len(), 4 + (9 + 4) + (9 + 6) + (9 + 6) + 9 + (9 + 11));
        // The first record: the dummy — kind 0, id 0, (5, 5), npc 7.
        assert_eq!(&a[0..4], &5u32.to_le_bytes());
        assert_eq!(a[4], TeKind::TrainingDummy as u8);
        assert_eq!(&a[5..9], &0u32.to_le_bytes());
        assert_eq!(&a[9..11], &5i16.to_le_bytes());
        assert_eq!(&a[11..13], &5i16.to_le_bytes());
        assert_eq!(&a[13..17], &7i32.to_le_bytes());
    }

    #[test]
    fn the_load_drops_the_records_on_invalid_cells() {
        // `LoadTileEntities`' re-validation pass (`WorldFile.cs:3332-3342`):
        // a cell outside the world, a bare cell and a frame that fails its
        // `ValidTile` check are all dropped.
        let mut world = World::new("t".into(), 32, 32);
        let i = world.index(4, 4);
        world.tiles[i] = Tile { kind: 395, ..Default::default() };
        world.tiles[i].flags |= FLAG_ACTIVE;
        let j = world.index(12, 12);
        world.tiles[j] = Tile { kind: 395, frame_x: 18, ..Default::default() };
        world.tiles[j].flags |= FLAG_ACTIVE;
        assert!(!TeKind::ItemFrame.is_tile_valid(&world, 12, 12));

        let good = TileEntity {
            id: 0,
            x: 4,
            y: 4,
            kind: TeKind::ItemFrame,
            data: TeData::Item(Some(TeItem { kind: 50, prefix: 1, stack: 3 })),
        };
        let outside = TileEntity {
            id: 1,
            x: 900,
            y: 900,
            kind: TeKind::ItemFrame,
            data: TeData::Item(None),
        };
        let bare = TileEntity {
            id: 2,
            x: 8,
            y: 8,
            kind: TeKind::ItemFrame,
            data: TeData::Item(None),
        };
        let wrong_frame = TileEntity {
            id: 3,
            x: 12,
            y: 12,
            kind: TeKind::ItemFrame,
            data: TeData::Item(None),
        };
        let mut buf = Writer::new();
        buf.u32(4);
        for rec in [&good, &outside, &bare, &wrong_frame] {
            rec.write(&mut buf);
        }
        let bytes = buf.into_inner();

        let mut r = Reader::new(&bytes);
        let mut loaded = TileEntities::read_all(&mut r, &world).expect("the records parse");
        // The valid frame survives with its payload and its stored id.
        let frame = loaded.get_at(4, 4).expect("the valid frame stays");
        assert_eq!(frame.id, 0);
        assert_eq!(frame.data, TeData::Item(Some(TeItem { kind: 50, prefix: 1, stack: 3 })));
        // The dropped cells are free — no entity reaches them.
        assert!(loaded.get_at(900, 900).is_none());
        assert!(loaded.get_at(8, 8).is_none());
        assert!(loaded.get_at(12, 12).is_none());
        // Exactly one entity is reachable through the position book.
        let reachable = loaded
            .entities()
            .filter(|e| loaded.get_at(e.x, e.y) == Some(e))
            .count();
        assert_eq!(reachable, 1);
        // The dropped records keep their sequential slots, tombstoned like
        // `remove_at` (payload cleared, unclaimed cell); `get_by_id` treats
        // them as absent (`ByID.Remove` in C#, `TileEntity.cs:126`).
        for id in 1..4 {
            assert!(loaded.get_by_id(id).is_none());
            assert_eq!(loaded.by_id[id as usize].data, TeData::None);
        }
        // `next_id` is the record count (`TileEntitiesNextID = num`, `:3392`).
        assert_eq!(loaded.next_id, 4);
        // The books stay aligned: the next placement lands on its own id.
        let k = world.index(6, 6);
        world.tiles[k] = Tile { kind: 395, ..Default::default() };
        world.tiles[k].flags |= FLAG_ACTIVE;
        let id = loaded.place(&world, TeKind::ItemFrame, 6, 6).unwrap();
        assert_eq!(id, 4);
        assert!(loaded.get_at(6, 6).is_some());
        assert_eq!(loaded.get_by_id(id).map(|e| (e.x, e.y)), Some((6, 6)));
    }

    #[test]
    fn a_record_with_an_unknown_kind_byte_is_refused() {
        // A type byte the manager does not know is corrupt: the C# `Read`
        // calls `manager.GenerateInstance(id)` (`TileEntity.cs:181-182`),
        // which returns null for an invalid id (`TileEntitiesManager.cs:65-72`),
        // and dereferences it on the very next line (`TileEntity.cs:183`) — a
        // NullReferenceException. The port deliberately returns `None`
        // instead (corrupt/truncated records are refused, not fatal — the
        // same deviation as the truncation arms below); `TeKind::from_id`
        // stops at CritterAnchor 10 (`TileEntitiesManager.cs:27-40`).
        let w = World::new("t".into(), 32, 32);
        let mut buf = Writer::new();
        buf.u32(1);
        buf.u8(11); // no such entity kind
        buf.u32(0);
        buf.i16(1);
        buf.i16(1);
        let bytes = buf.into_inner();

        let mut r = Reader::new(&bytes);
        assert!(TileEntities::read_all(&mut r, &w).is_none());
        let mut rec = Reader::new(&bytes[4..]);
        assert!(TileEntity::read(&mut rec).is_none());
        // The valid kinds still map: the first and the last.
        assert_eq!(TeKind::from_id(0), Some(TeKind::TrainingDummy));
        assert_eq!(TeKind::from_id(10), Some(TeKind::CritterAnchor));
        assert_eq!(TeKind::from_id(11), None);

        // A truncated record stream bails instead of half-loading: one byte
        // short of the count, and one byte short of a full record.
        let mut short = bytes.clone();
        short.truncate(3);
        assert!(TileEntities::read_all(&mut Reader::new(&short), &w).is_none());
        let mut full = Writer::new();
        full.u32(1);
        good_dummy_record().write(&mut full);
        let mut full = full.into_inner();
        full.truncate(full.len() - 1);
        assert!(TileEntities::read_all(&mut Reader::new(&full), &w).is_none());
    }

    /// A well-formed dummy record (kind 0, id 0, (1, 1), npc -1) for the
    /// truncation checks.
    fn good_dummy_record() -> TileEntity {
        TileEntity {
            id: 0,
            x: 1,
            y: 1,
            kind: TeKind::TrainingDummy,
            data: TeData::Dummy(-1),
        }
    }

    #[test]
    fn a_duplicated_cell_tombstones_the_earlier_record() {
        // The C# load removes the earlier entity from both books before the
        // add (`WorldFile.cs:3324-3327`), so only the last record survives.
        // The port's id book cannot shrink, so the earlier slot is tombstoned
        // in `remove_at`'s shape (payload cleared, cell taken by the new id).
        let w = world_with_entities();
        let mut buf = Writer::new();
        buf.u32(w.tile_entities.entities().count() as u32 + 1);
        for e in w.tile_entities.entities() {
            e.write(&mut buf);
        }
        let dupe = TileEntity {
            id: 5,
            x: 10,
            y: 10,
            kind: TeKind::ItemFrame,
            data: TeData::Item(Some(TeItem { kind: 9, prefix: 0, stack: 1 })),
        };
        dupe.write(&mut buf);
        let bytes = buf.into_inner();

        let mut r = Reader::new(&bytes);
        let loaded = TileEntities::read_all(&mut r, &w).expect("the records parse");
        // The last record owns the cell.
        assert_eq!(loaded.get_at(10, 10).map(|e| e.id), Some(5));
        assert_eq!(
            loaded.get_at(10, 10).unwrap().data,
            TeData::Item(Some(TeItem { kind: 9, prefix: 0, stack: 1 }))
        );
        // The earlier one keeps its slot number but loses its payload, and
        // `get_by_id` reads it as absent like the C# `ByID.Remove`.
        assert!(loaded.get_by_id(1).is_none());
        assert_eq!(
            loaded.by_id[1].data,
            TeData::None,
            "the replaced record is tombstoned, not kept as a ghost"
        );
        assert_eq!(loaded.get_by_id(5).map(|e| (e.x, e.y)), Some((10, 10)));
        assert_eq!(
            loaded.get_by_id(5).map(|e| e.data.clone()),
            Some(TeData::Item(Some(TeItem {
                kind: 9,
                prefix: 0,
                stack: 1
            })))
        );
        assert_eq!(loaded.next_id, 6);
        // A re-save walks `ByID` in dictionary-slot order: id 5 reuses the
        // freed slot of id 1, so it is written second (C# `SaveTileEntities`
        // enumerates the dictionary entries) and the reload renumbers the
        // survivors sequentially (C# `LoadTileEntities`).
        let mut again = Writer::new();
        loaded.write_all(&mut again);
        let resaved = again.into_inner();
        let mut r2 = Reader::new(&resaved);
        let reloaded = TileEntities::read_all(&mut r2, &w).expect("the records parse");
        assert_eq!(reloaded.get_at(10, 10).map(|e| e.id), Some(1));
        assert_eq!(reloaded.next_id, 5);
    }

    #[test]
    fn stored_ids_are_renumbered_and_an_out_of_range_id_is_accepted() {
        // `LoadTileEntities` discards the stored id and assigns ids
        // sequentially in file order (`tileEntity.ID = num2++`,
        // `WorldFile.cs:3385`), so any stored id — including one past the
        // port's old save ceiling — is accepted as in C#, and the last record
        // for a cell (here the out-of-range id) wins it (`:3386-3390`).
        let mut w = World::new("t".into(), 32, 32);
        let i = w.index(5, 5);
        w.tiles[i] = Tile {
            kind: 378,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        let mut buf = Writer::new();
        buf.u32(2);
        TileEntity {
            id: 0,
            x: 5,
            y: 5,
            kind: TeKind::TrainingDummy,
            data: TeData::Dummy(-1),
        }
        .write(&mut buf);
        TileEntity {
            id: MAX_TILE_ENTITIES as u32,
            x: 5,
            y: 5,
            kind: TeKind::TrainingDummy,
            data: TeData::Dummy(3),
        }
        .write(&mut buf);
        let bytes = buf.into_inner();

        let loaded =
            TileEntities::read_all(&mut Reader::new(&bytes), &w).expect("the section loads");
        assert_eq!(loaded.entities().count(), 1);
        assert_eq!(loaded.get_at(5, 5).map(|e| e.id), Some(1));
        assert_eq!(loaded.get_by_id(1).unwrap().data, TeData::Dummy(3));
        assert!(loaded.get_by_id(0).is_none());
        assert_eq!(loaded.next_id, 2);
    }

    #[test]
    fn a_duplicated_cell_resolves_in_file_order_not_id_order() {
        // `LoadTileEntities` applies the duplicate-cell rule as it reads
        // (`TryGetAt` -> `Remove` -> `Add`, `WorldFile.cs:3382-3391`): the
        // LAST record in the FILE owns the cell, whatever its id. The port
        // sorts by id for the slot layout, so the pre-sort order decides the
        // winner (a03-TE1-11).
        let w = world_with_entities();
        let mut buf = Writer::new();
        buf.u32(2);
        // The earlier record carries the HIGHER id: an id-ordered winner would
        // take kind 9, the file order keeps the sword 3507.
        TileEntity {
            id: 5,
            x: 10,
            y: 10,
            kind: TeKind::ItemFrame,
            data: TeData::Item(Some(TeItem {
                kind: 9,
                prefix: 0,
                stack: 1,
            })),
        }
        .write(&mut buf);
        TileEntity {
            id: 1,
            x: 10,
            y: 10,
            kind: TeKind::ItemFrame,
            data: TeData::Item(Some(TeItem {
                kind: 3507,
                prefix: 81,
                stack: 7,
            })),
        }
        .write(&mut buf);
        let bytes = buf.into_inner();

        let loaded =
            TileEntities::read_all(&mut Reader::new(&bytes), &w).expect("the records parse");
        assert_eq!(loaded.get_at(10, 10).map(|e| e.id), Some(1));
        assert_eq!(
            loaded.get_at(10, 10).unwrap().data,
            TeData::Item(Some(TeItem {
                kind: 3507,
                prefix: 81,
                stack: 7
            }))
        );
        // The superseded half keeps its slot number with the payload cleared
        // and is absent from `get_by_id` (`ByID.Remove`).
        assert!(loaded.get_by_id(0).is_none());
        assert_eq!(loaded.by_id[0].data, TeData::None);
        assert_eq!(loaded.next_id, 2);
    }

    /// A06-0101: `LoadTileEntities` adds every record first and removes the
    /// invalid ones only after the read loop (`WorldFile.cs:3382-3414`), so an
    /// invalid record keeps its `ByID`/`ByPosition` slots while the later
    /// records are read: no slot is reused during the loop and the post-loop
    /// removals fill the free list in `ByPosition` order.
    #[test]
    fn a06_0101_load_frees_invalid_records_after_all_adds() {
        let mut w = World::new("t".into(), 32, 32);
        for (x, y) in [(4i32, 4i32), (12, 12), (6, 6)] {
            let i = w.index(x, y);
            w.tiles[i] = Tile { kind: 395, ..Default::default() };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        let frame = |x: i16, y: i16, data: TeData| TileEntity {
            id: 0,
            x,
            y,
            kind: TeKind::ItemFrame,
            data,
        };
        // Valid, invalid (bare cell at 8,8), valid.
        let mut buf = Writer::new();
        buf.u32(3);
        frame(4, 4, TeData::Item(Some(TeItem { kind: 50, prefix: 1, stack: 3 }))).write(&mut buf);
        frame(8, 8, TeData::Item(None)).write(&mut buf);
        frame(12, 12, TeData::Item(None)).write(&mut buf);
        let bytes = buf.into_inner();

        let mut loaded =
            TileEntities::read_all(&mut Reader::new(&bytes), &w).expect("the records parse");
        assert_eq!(loaded.by_id.len(), 3, "all three records were added");
        assert_eq!(loaded.get_at(4, 4).map(|e| e.id), Some(0));
        assert_eq!(loaded.get_at(12, 12).map(|e| e.id), Some(2));
        assert!(loaded.get_at(8, 8).is_none());
        assert_eq!(loaded.by_id[1].data, TeData::None);
        assert!(loaded.get_by_id(1).is_none());
        // The invalid record's slot stayed occupied during the loop, so the
        // third record took slot 2 (not 1); the post-loop removal frees slot 1.
        assert_eq!(loaded.slots, vec![Some(0), None, Some(2)]);
        assert_eq!(loaded.free_slots, vec![1]);
        assert_eq!(
            loaded.live_entities().map(|e| e.id).collect::<Vec<_>>(),
            vec![0, 2]
        );
        // The next Add reuses the freed slot 1 (LIFO) and lands between the
        // survivors in `ByID` slot order, while the update walk appends it.
        let id = loaded.place(&w, TeKind::ItemFrame, 6, 6).expect("anchor");
        assert_eq!(id, 3);
        assert_eq!(loaded.slots, vec![Some(0), Some(3), Some(2)]);
        assert_eq!(
            loaded.live_entities().map(|e| e.id).collect::<Vec<_>>(),
            vec![0, 3, 2]
        );
        assert_eq!(
            loaded.entities().map(|e| e.id).collect::<Vec<_>>(),
            vec![0, 2, 3]
        );

        // A duplicate cell resolves against an invalid earlier record too:
        // the invalid record is still in `ByPosition` at the cell (C#
        // `TryGetAt` finds and removes it; `TileEntity.Remove` frees its slot
        // for the new record's `Add`).
        let mut w = World::new("t".into(), 32, 32);
        let i = w.index(7, 7);
        w.tiles[i] = Tile { kind: 378, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
        let mut buf = Writer::new();
        buf.u32(2);
        // ItemFrame at a dummy anchor is invalid; behind it a valid dummy.
        frame(7, 7, TeData::Item(None)).write(&mut buf);
        TileEntity {
            id: 0,
            x: 7,
            y: 7,
            kind: TeKind::TrainingDummy,
            data: TeData::Dummy(-1),
        }
        .write(&mut buf);
        let bytes = buf.into_inner();
        let loaded =
            TileEntities::read_all(&mut Reader::new(&bytes), &w).expect("the records parse");
        assert_eq!(loaded.get_at(7, 7).map(|e| e.id), Some(1));
        assert_eq!(loaded.by_id[0].data, TeData::None);
        assert_eq!(loaded.slots, vec![Some(1)], "the freed slot 0 was reused");
        assert_eq!(loaded.free_slots, Vec::<usize>::new());
        assert_eq!(loaded.live_entities().count(), 1);
    }
}

#[cfg(test)]
mod behaviour_tests {
    //! The logic sensors (`TELogicSensor.cs`) and the training dummies
    //! (`TETrainingDummy.cs`) — the M7-TE-2 halves.

    use super::*;
    use crate::tile::{Tile, FLAG_ACTIVE, FLAG_LIQUID_LAVA};
    use crate::wiring::WireColor;

    fn world_with_sensor(check: u8) -> World {
        let mut w = World::new("t".into(), 64, 64);
        // The sensor tile 423 at (10, 20): the check rides `frameY / 18`,
        // the LED rides `frameX` (0 off / 18 on).
        let i = w.index(10, 20);
        w.tiles[i] = Tile {
            kind: 423,
            frame_y: (check as i16) * 18,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        let valid = TeKind::LogicSensor.is_tile_valid(&w, 10, 20);
        assert!(valid);
        w.tile_entities.place_unchecked(TeKind::LogicSensor, 10, 20);
        let mut tes = std::mem::take(&mut w.tile_entities);
        let initial = figure_sensor_state(&mut tes, &w, 10, 20, &[], true);
        w.tile_entities = tes;
        assert_eq!(
            initial,
            check == SENSOR_DAY,
            "only the day sensor starts On"
        );
        w
    }

    #[test]
    fn the_sensor_kinds_and_tiles_are_registered() {
        // `TETrainingDummy.cs:95` (tile 378, `frameY == 0 && frameX % 36 == 0`),
        // `TELogicSensor.cs:152-159` (the predicate at :154; tile 423, the 18 px
        // frames).
        assert_eq!(TeKind::TrainingDummy.tile(), 378);
        assert_eq!(TeKind::LogicSensor.tile(), 423);
        assert_eq!(TeKind::DisplayDoll.tile(), 470);
        assert_eq!(TeKind::TeleportationPylon.tile(), 597);
        assert_eq!(TeKind::DeadCellsDisplayJar.tile(), 698);
        assert_eq!(TeKind::KiteAnchor.tile(), 723);
        let mut w = World::new("t".into(), 32, 32);
        let i = w.index(8, 8);
        w.tiles[i] = Tile {
            kind: 378,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        assert!(TeKind::TrainingDummy.is_tile_valid(&w, 8, 8));
        w.tiles[i].frame_x = 18;
        assert!(!TeKind::TrainingDummy.is_tile_valid(&w, 8, 8));
    }

    #[test]
    fn the_day_sensor_trips_once_on_the_rising_edge() {
        // `:109-118`: the Day kind trips the wire when the day breaks
        // (`!On && state`), and only clears the LED on the dusk.
        let mut w = world_with_sensor(SENSOR_DAY);
        let mut wiring = crate::wiring::Wiring::new();
        // A lit lamp on the sensor's wire so the trip is observable.
        let i = w.index(10, 22);
        w.tiles[i] = Tile {
            kind: 422,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        w.wires.set(10, 22, WireColor::Red, true);
        w.wires.set(10, 21, WireColor::Red, true);
        w.wires.set(10, 20, WireColor::Red, true);
        // Day: the state is already On — no trip, but the LED settles.
        update_logic_sensors(&mut w, &mut wiring, true, &[]);
        assert!(matches!(
            w.tile_entities.get_at(10, 20).unwrap().data,
            TeData::Logic { on: true, .. }
        ));
        // Still day: no re-trip.
        update_logic_sensors(&mut w, &mut wiring, true, &[]);
        // Night: the LED clears without a trip.
        update_logic_sensors(&mut w, &mut wiring, false, &[]);
        assert!(matches!(
            w.tile_entities.get_at(10, 20).unwrap().data,
            TeData::Logic { on: false, .. }
        ));
        assert_eq!(w.tile(10, 22).unwrap().kind, 422, "no trip happened");
        // The dawn trips the wire: the lamp flips.
        update_logic_sensors(&mut w, &mut wiring, true, &[]);
        assert_eq!(
            w.tile(10, 22).unwrap().kind,
            421,
            "the dawn tripped the wire"
        );
    }

    #[test]
    fn the_liquid_sensor_keeps_the_grace() {
        // `:253-262`: the water sensor stays On for 15 ticks after the tile
        // dries.
        let mut w = world_with_sensor(SENSOR_WATER);
        let mut wiring = crate::wiring::Wiring::new();
        let i = w.index(10, 20);
        w.tiles[i].liquid = 200;
        update_logic_sensors(&mut w, &mut wiring, true, &[]);
        assert!(matches!(
            w.tile_entities.get_at(10, 20).unwrap().data,
            TeData::Logic { on: true, .. }
        ));
        // The tile dries: the grace holds the On state for 15 scans (the
        // first sets `CountedData = 15`, each of the next 14 decrements it).
        w.tiles[i].liquid = 0;
        for _ in 0..15 {
            update_logic_sensors(&mut w, &mut wiring, true, &[]);
            assert!(matches!(
                w.tile_entities.get_at(10, 20).unwrap().data,
                TeData::Logic { on: true, .. }
            ));
        }
        update_logic_sensors(&mut w, &mut wiring, true, &[]);
        assert!(
            matches!(
                w.tile_entities.get_at(10, 20).unwrap().data,
                TeData::Logic { on: false, .. }
            ),
            "the grace expired"
        );
    }

    #[test]
    fn the_lava_sensor_ignores_water() {
        let mut w = world_with_sensor(SENSOR_LAVA);
        let mut wiring = crate::wiring::Wiring::new();
        let i = w.index(10, 20);
        w.tiles[i].liquid = 200; // plain water — no lava flag
        update_logic_sensors(&mut w, &mut wiring, true, &[]);
        assert!(matches!(
            w.tile_entities.get_at(10, 20).unwrap().data,
            TeData::Logic { on: false, .. }
        ));
        // Lava arrives: the sensor trips.
        w.tiles[i].flags |= FLAG_LIQUID_LAVA;
        update_logic_sensors(&mut w, &mut wiring, true, &[]);
        assert!(matches!(
            w.tile_entities.get_at(10, 20).unwrap().data,
            TeData::Logic { on: true, .. }
        ));
    }

    #[test]
    fn the_player_above_sensor_scans_the_box() {
        // `:219-232`: the 82×162 box above the sensor vs the player
        // hitboxes.
        let mut w = world_with_sensor(SENSOR_PLAYER_ABOVE);
        let mut wiring = crate::wiring::Wiring::new();
        let sx = 10 * 16;
        let sy = 20 * 16;
        // A player well above: the box is y*16-161 .. y*16+1.
        let inside = (sx - 10, sy - 150, 20, 42);
        update_logic_sensors(&mut w, &mut wiring, true, &[inside]);
        assert!(matches!(
            w.tile_entities.get_at(10, 20).unwrap().data,
            TeData::Logic { on: true, .. }
        ));
        // The player leaves: the state clears and re-trips on the return.
        update_logic_sensors(&mut w, &mut wiring, true, &[]);
        assert!(matches!(
            w.tile_entities.get_at(10, 20).unwrap().data,
            TeData::Logic { on: false, .. }
        ));
        update_logic_sensors(&mut w, &mut wiring, true, &[inside]);
        assert!(matches!(
            w.tile_entities.get_at(10, 20).unwrap().data,
            TeData::Logic { on: true, .. }
        ));
    }

    #[test]
    fn figure_check_state_writes_the_led_and_live_player_state() {
        // `TELogicSensor.OnPlaced` → `FigureCheckState` → `FigureCheckType`
        // + `GetFrame` (`TELogicSensor.cs:46-49`, `:277-313`): the check
        // type rides `frameY / 18`, `On` reads the live player boxes, and
        // the LED is written `frameX = On ? 18 : 0`.
        let mut w = World::new("t".into(), 64, 64);
        let i = w.index(10, 20);
        w.tiles[i] = Tile {
            kind: 423,
            frame_y: SENSOR_PLAYER_ABOVE as i16 * 18,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        let mut tes = std::mem::take(&mut w.tile_entities);
        assert!(tes.place(&w, TeKind::LogicSensor, 10, 20).is_some());
        w.tile_entities = tes;
        // `place` derived with no player boxes: Off, LED untouched.
        assert!(matches!(
            w.tile_entities.get_at(10, 20).unwrap().data,
            TeData::Logic {
                check: SENSOR_PLAYER_ABOVE,
                on: false,
                ..
            }
        ));
        assert_eq!(w.tile(10, 20).unwrap().frame_x, 0);
        // A player in the 82×162 box above the sensor starts it On.
        let player = (10 * 16, 20 * 16 - 150, 20, 42);
        let on = figure_check_state(&mut w, 10, 20, &[player], true);
        assert!(on);
        assert_eq!(w.tile(10, 20).unwrap().frame_x, 18, "the LED is On");
        assert_eq!(w.tile(10, 20).unwrap().frame_y, 36);
        assert_eq!(
            w.tile_entities.get_at(10, 20).unwrap().data,
            TeData::Logic {
                check: SENSOR_PLAYER_ABOVE,
                on: true,
                counted: 0
            }
        );
        // No players: the state falls back Off and the LED clears.
        assert!(!figure_check_state(&mut w, 10, 20, &[], true));
        assert_eq!(w.tile(10, 20).unwrap().frame_x, 0);
        // A Day sensor placed in daylight starts On with the LED lit and
        // keeps its `frameY` row 0 (`GetFrame` `:288-290`).
        let j = w.index(30, 20);
        w.tiles[j] = Tile {
            kind: 423,
            ..Default::default()
        };
        w.tiles[j].flags |= FLAG_ACTIVE;
        let mut tes = std::mem::take(&mut w.tile_entities);
        assert!(tes.place(&w, TeKind::LogicSensor, 30, 20).is_some());
        w.tile_entities = tes;
        assert!(figure_check_state(&mut w, 30, 20, &[], true));
        assert_eq!(w.tile(30, 20).unwrap().frame_x, 18);
        assert_eq!(w.tile(30, 20).unwrap().frame_y, 0);
        assert_eq!(
            w.tile_entities.get_at(30, 20).unwrap().data,
            TeData::Logic {
                check: SENSOR_DAY,
                on: true,
                counted: 0
            }
        );
    }

    #[test]
    fn an_unknown_logic_check_byte_is_a_no_op() {
        // `TELogicSensor.Update`'s switch has no `default` arm (`:109-132`):
        // a corrupt save enum byte (8..=255, kept verbatim by
        // `sensor_check_from_wire`, `:390-397`) does nothing — no state
        // fall, no LED rewrite, no `ChangeState`, no trip, no `Kill`.
        let mut w = world_with_sensor(SENSOR_NIGHT);
        let i = w.index(10, 20);
        w.tiles[i].frame_x = 18; // the saved LED is On
        assert_eq!(sensor_check_from_wire(8), 8);
        w.tile_entities.get_at_mut(10, 20).unwrap().data = TeData::Logic {
            check: sensor_check_from_wire(8),
            on: true,
            counted: 0,
        };
        let mut wiring = crate::wiring::Wiring::new();
        update_logic_sensors(&mut w, &mut wiring, true, &[]);
        assert!(
            wiring.take_switch_clicks().is_empty(),
            "an unknown check must not trip the wire"
        );
        assert_eq!(
            w.tile(10, 20).unwrap().frame_x,
            18,
            "the LED is untouched"
        );
        assert_eq!(
            w.tile_entities.get_at(10, 20).unwrap().data,
            TeData::Logic {
                check: 8,
                on: true,
                counted: 0
            }
        );
    }

    #[test]
    fn the_sanity_kill_pulses_the_wire_before_the_teardown() {
        // `TELogicSensor.Kill` (`:338-379`): a lit PlayerAbove sensor whose
        // anchor cell is no longer tile 423 pulses `Wiring.HitSwitch` once
        // (`:343-368`) before the removal. The standard switch (135) now
        // sitting on the cell is the observation.
        let mut w = world_with_sensor(SENSOR_PLAYER_ABOVE);
        let mut wiring = crate::wiring::Wiring::new();
        let player = (10 * 16, 20 * 16 - 150, 20, 42);
        update_logic_sensors(&mut w, &mut wiring, true, &[player]);
        assert!(matches!(
            w.tile_entities.get_at(10, 20).unwrap().data,
            TeData::Logic { on: true, .. }
        ));
        // Drop the light trip's own click so the `Kill` pulse is alone.
        assert!(!wiring.take_switch_clicks().is_empty());
        let i = w.index(10, 20);
        w.tiles[i] = Tile {
            kind: 135,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        update_logic_sensors(&mut w, &mut wiring, true, &[]);
        assert_eq!(
            wiring.take_switch_clicks(),
            vec![(10 * 16, 20 * 16)],
            "the Kill hit the switch at the sensor's cell"
        );
        assert!(
            w.tile_entities.get_at(10, 20).is_none(),
            "the sensor is removed after its pulse"
        );
    }

    #[test]
    fn update_end_fires_trips_before_removing_doomed_sensors() {
        // `TELogicSensor.UpdateEndInternal` (`:82-104`): the `tripPoints`
        // `HitSwitch` pass (`:85-95`) runs before the
        // `markedIDsForRemoval` pass (`:96-103`), so a sensor doomed in the
        // same scan does not cut the tripping sensor's wire off.
        let mut w = World::new("t".into(), 64, 64);
        for (x, y, check) in [
            (10i16, 20i16, SENSOR_PLAYER_ABOVE),
            (30, 20, SENSOR_DAY),
        ] {
            let i = w.index(x as i32, y as i32);
            w.tiles[i] = Tile {
                kind: 423,
                frame_y: check as i16 * 18,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
            w.tile_entities.place_unchecked(TeKind::LogicSensor, x, y);
        }
        // Sensor A (10,20) is lit and loses its anchor tile: the scan's
        // `SanityCheck` kills it (`:315-323`, `:338-379`) and queues its id.
        w.tile_entities.get_at_mut(10, 20).unwrap().data = TeData::Logic {
            check: SENSOR_PLAYER_ABOVE,
            on: true,
            counted: 0,
        };
        let ia = w.index(10, 20);
        w.tiles[ia] = Tile {
            kind: 135,
            ..Default::default()
        };
        w.tiles[ia].flags |= FLAG_ACTIVE;
        // Sensor B (30,20) is a Day sensor saved Off while it is day: this
        // scan's change trips its wire in `UpdateEndInternal`.
        w.tile_entities.get_at_mut(30, 20).unwrap().data = TeData::Logic {
            check: SENSOR_DAY,
            on: false,
            counted: 0,
        };
        let mut wiring = crate::wiring::Wiring::new();
        update_logic_sensors(&mut w, &mut wiring, true, &[]);
        assert_eq!(
            wiring.take_switch_clicks(),
            vec![(10 * 16, 20 * 16), (30 * 16, 20 * 16)],
            "the Kill pulse and the trip both fire"
        );
        assert!(
            w.tile_entities.get_at(10, 20).is_none(),
            "the doomed sensor is removed after the trips"
        );
        assert!(matches!(
            w.tile_entities.get_at(30, 20).unwrap().data,
            TeData::Logic {
                check: SENSOR_DAY,
                on: true,
                ..
            }
        ));
    }

    #[test]
    fn the_dummy_spawns_near_players_and_deactivates_on_the_lost_tie() {
        // `TETrainingDummy.cs:43-75`: the spawn scan (the 32×48 box
        // inflated by 1600 px) and the deactivate on the lost tie.
        let mut w = World::new("t".into(), 64, 64);
        let i = w.index(20, 30);
        w.tiles[i] = Tile {
            kind: 378,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        w.tile_entities
            .place_unchecked(TeKind::TrainingDummy, 20, 30);
        // No player nearby: no spawn.
        let spawns = update_training_dummies(&mut w, &[], |_| false);
        assert!(spawns.is_empty());
        // The player walks in: the spawn anchor is the pixel front.
        let player = (20 * 16, 30 * 16, 20, 42);
        let spawns = update_training_dummies(&mut w, &[player], |_| false);
        assert_eq!(spawns, vec![(20 * 16 + 16, 30 * 16 + 48)]);
        // The tie pokes back; the alive tie holds.
        assert!(set_dummy_npc(&mut w, 20, 30, 7));
        let (spawns, deactivated) =
            update_training_dummies_full(&mut w, &[player], |npc| npc == 7, false);
        assert!(spawns.is_empty(), "the tied dummy stays quiet");
        assert!(deactivated.is_empty(), "a live tie is not deactivated");
        // A tie to a different NPC is a lost tie: `Deactivate` clears the
        // dummy's slot and returns the id the app must set `active = false`
        // on (`TETrainingDummy.cs:147-153`, `:45-50` for the type/ai check).
        let (spawns, deactivated) =
            update_training_dummies_full(&mut w, &[player], |npc| npc == 8, false);
        assert!(spawns.is_empty());
        assert_eq!(deactivated, vec![7]);
        assert!(matches!(
            w.tile_entities.get_at(20, 30).unwrap().data,
            TeData::Dummy(-1)
        ));
        // The freed dummy respawns when the player is just inside the
        // `inflate(1600)` edge and stays quiet just outside it
        // (`TETrainingDummy.cs:56-74`: x*16-1600 .. x*16+32+1600).
        let (edge_in, _) = update_training_dummies_full(
            &mut w,
            &[(20 * 16 - 1600, 30 * 16 - 1600, 1, 1)],
            |_| false,
            false,
        );
        assert_eq!(edge_in, vec![(20 * 16 + 16, 30 * 16 + 48)]);
        let (edge_out, _) = update_training_dummies_full(
            &mut w,
            &[(20 * 16 + 32 + 1600, 30 * 16, 1, 1)],
            |_| false,
            false,
        );
        assert!(edge_out.is_empty(), "one pixel outside the inflated box");
        // `npcSlotsFull` short-circuits the spawn scan (`:54-57`).
        let (capped, _) = update_training_dummies_full(&mut w, &[player], |_| false, true);
        assert!(capped.is_empty(), "a full NPC roster skips the scan");
    }
}

#[cfg(test)]
mod save_load_tests {
    //! The `.wld` book helpers (`TileEntities::live_entities`/`load_entity`/
    //! `next_id`/`on_world_loaded`) — the halves `SaveTileEntities:3364-3375`
    //! and `LoadTileEntities:3377-3419` stand on. The entity-level wire format
    //! itself is tested in `crate::wld::sections::tile_entities`.

    use super::*;
    use crate::tile::{Tile, FLAG_ACTIVE};

    /// A world with an item frame tile (395) at (10, 10) and a hat rack tile
    /// (475) at (5, 5), both on anchor frames.
    fn two_anchors() -> World {
        let mut w = World::new("t".into(), 32, 32);
        for (x, y, kind, frame_x) in [(10, 10, 395, 0), (5, 5, 475, 0)] {
            let i = w.index(x, y);
            w.tiles[i] = Tile {
                kind,
                frame_x,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        w
    }

    #[test]
    fn the_live_entities_walk_the_id_book_and_skip_tombstones() {
        // `remove_at` leaves the id book's slot behind (`TileEntity.Remove`
        // drops it from both C# dictionaries), so the save-side iterator is the
        // place the two books' membership is reconciled.
        let mut books = TileEntities::default();
        books.place_unchecked(TeKind::ItemFrame, 10, 10);
        books.place_unchecked(TeKind::HatRack, 5, 5);
        books.place_unchecked(TeKind::FoodPlatter, 20, 20);
        let ids: Vec<u32> = books.live_entities().map(|e| e.id).collect();
        assert_eq!(ids, vec![0, 1, 2], "the id book is walked in order");
        assert_eq!(books.live_entities().count(), 3);

        books.remove_at(5, 5);
        let ids: Vec<u32> = books.live_entities().map(|e| e.id).collect();
        assert_eq!(ids, vec![0, 2], "the tombstoned slot drops out");
        assert_eq!(books.next_id(), 3, "the counter keeps its place");
    }

    #[test]
    fn entities_walk_skips_tombstones() {
        // `TileEntity.Remove` drops the entry from `ByID` (`TileEntity.cs:126`)
        // and the pylon scan walks `ByPosition.Values`
        // (`TeleportPylonsSystem.cs:64-75`): every book reader sees only live
        // entities, while the port's dense `by_id` keeps a tombstone slot.
        let mut books = TileEntities::default();
        let pylon = books.place_unchecked(TeKind::TeleportationPylon, 1, 1);
        let dummy = books.place_unchecked(TeKind::TrainingDummy, 2, 2);
        let frame = books.place_unchecked(TeKind::ItemFrame, 3, 3);
        assert_eq!(
            books.entities().map(|e| e.id).collect::<Vec<_>>(),
            vec![pylon, dummy, frame]
        );
        books.remove_at(2, 2);
        assert_eq!(
            books.entities().map(|e| e.id).collect::<Vec<_>>(),
            vec![pylon, frame],
            "remove_at's tombstone drops out of entities()"
        );
        assert!(books.remove_by_id(pylon).is_some());
        assert_eq!(
            books.entities().map(|e| e.id).collect::<Vec<_>>(),
            vec![frame],
            "remove_by_id's tombstone drops out of entities()"
        );
        assert_eq!(
            books.entities().map(|e| e.id).collect::<Vec<_>>(),
            books.live_entities().map(|e| e.id).collect::<Vec<_>>(),
            "entities() and live_entities() walk the same membership"
        );
    }

    /// A06-0099: the update walk follows the C# `UpdateEntities` insertion
    /// order (`TileEntity.cs:19,55-58,84-87,122-125`), not the `ByID`
    /// dictionary-slot order (`live_entities` keeps the latter for the save
    /// writer).
    #[test]
    fn a06_0099_update_walk_uses_add_insertion_order_not_byid_slots() {
        let mut books = TileEntities::default();
        let a = books.place_unchecked(TeKind::LogicSensor, 1, 1);
        let b = books.place_unchecked(TeKind::LogicSensor, 2, 2);
        let c = books.place_unchecked(TeKind::TrainingDummy, 3, 3);
        assert_eq!(books.entities().map(|e| e.id).collect::<Vec<_>>(), vec![a, b, c]);
        // Remove the middle entity, then add a new one: C# `UpdateEntities`
        // drops b and appends d (`[a, c, d]`), while `ByID` reuses b's freed
        // slot (`[a, d, c]`).
        assert!(books.remove_at(2, 2).is_some());
        let d = books.place_unchecked(TeKind::LogicSensor, 4, 4);
        assert_eq!(d, 3);
        assert_eq!(
            books.entities().map(|e| e.id).collect::<Vec<_>>(),
            vec![a, c, d],
            "Add appends to UpdateEntities; Remove drops"
        );
        assert_eq!(
            books.live_entities().map(|e| e.id).collect::<Vec<_>>(),
            vec![a, d, c],
            "save walk stays in ByID slot order"
        );
        // A remove_by_id (86 tombstone) drops from the update walk too.
        assert!(books.remove_by_id(c).is_some());
        assert_eq!(books.entities().map(|e| e.id).collect::<Vec<_>>(), vec![a, d]);
    }

    #[test]
    fn load_entity_replaces_a_same_position_record() {
        // `LoadTileEntities:3385-3390`: the record lands in the next slot and
        // an entity already at the position is removed first.
        let world = two_anchors();
        let mut books = TileEntities::default();
        let first = books.load_entity(
            TeKind::ItemFrame,
            10,
            10,
            TeData::Item(Some(TeItem {
                kind: 75,
                prefix: 0,
                stack: 1,
            })),
        );
        let second = books.load_entity(
            TeKind::ItemFrame,
            10,
            10,
            TeData::Item(Some(TeItem {
                kind: 200,
                prefix: 3,
                stack: 4,
            })),
        );
        assert_eq!((first, second), (0, 1), "the slots are sequential");
        assert_eq!(books.live_entities().count(), 1, "one entity per position");
        assert_eq!(books.next_id(), 2, "both records consumed a slot");
        let kept = books.get_at(10, 10).expect("kept");
        assert_eq!(
            kept.data,
            TeData::Item(Some(TeItem {
                kind: 200,
                prefix: 3,
                stack: 4
            })),
            "the later record wins"
        );
        // The validity check is the caller's pass, not `load_entity`'s.
        assert!(TeKind::ItemFrame.is_tile_valid(&world, 10, 10));
    }

    #[test]
    fn the_id_book_is_dense_across_a_load_sequence() {
        // `tileEntity.ID = num2++` (`LoadTileEntities:3385`): every record
        // read takes a slot, so the ids are 0..count-1 even when a later one
        // replaces an earlier position.
        let mut books = TileEntities::default();
        for (kind, x, y) in [
            (TeKind::ItemFrame, 10, 10),
            (TeKind::HatRack, 5, 5),
            (TeKind::ItemFrame, 10, 10),
            (TeKind::HatRack, 5, 5),
        ] {
            books.load_entity(kind, x, y, TeData::None);
        }
        assert_eq!(books.next_id(), 4, "the counter ends at the record count");
        assert_eq!(
            books.live_entities().map(|e| e.id).collect::<Vec<_>>(),
            vec![2, 3],
            "only the two surviving records are live"
        );
    }

    #[test]
    fn the_world_loaded_hook_runs_the_fix_against_exploit_pass() {
        // `LoadWorld_LastMinuteFixes` → `FixAgainstExploits`
        // (`WorldFile.cs:1877-1902`) walks `TileEntity.ByID` and calls each
        // `IFixLoadedData.FixLoadedData`; the item holders run
        // `item.FixAgainstExploit()` per slot (`TEItemFrame.cs:172-175`,
        // `TEHatRack.cs:441-453`). A banned kind (58, the hearts) turns to air;
        // a legal slot is left alone; the leashed anchors' `FitsItem` re-check
        // is the separate M7-TE-2 hook.
        let mut world = two_anchors();
        let banned = TeItem {
            kind: 58,
            prefix: 0,
            stack: 1,
        };
        let legal = TeItem {
            kind: 75,
            prefix: 0,
            stack: 1,
        };
        world
            .tile_entities
            .load_entity(TeKind::ItemFrame, 10, 10, TeData::Item(Some(banned)));
        world.tile_entities.load_entity(
            TeKind::HatRack,
            5,
            5,
            TeData::HatRack([Some(banned), Some(legal)], [Some(banned), None]),
        );
        TileEntities::on_world_loaded(&mut world);
        assert_eq!(
            world.tile_entities.get_at(10, 10).unwrap().data,
            TeData::Item(None),
            "the banned frame item is air after the load"
        );
        assert_eq!(
            world.tile_entities.get_at(5, 5).unwrap().data,
            TeData::HatRack([None, Some(legal)], [None, None]),
            "each hat-rack slot is fixed on its own"
        );
    }
}

#[cfg(test)]
mod r_l7_te_save_tests {
    //! R-L7-3: the `10` trailer writes/reads the C# SAVE shape
    //! (`networkSend:false`), not the port's `.trwld` shape.

    use super::*;

    fn round(kind: TeKind, data: TeData) -> (Vec<u8>, TeData) {
        let e = TileEntity {
            id: 7,
            x: 1,
            y: 2,
            kind,
            data,
        };
        let mut w = Writer::new();
        e.write_cs_save(&mut w);
        let bytes = w.into_inner();
        let mut r = Reader::new(&bytes);
        let back = TileEntity::read_cs_save(&mut r).expect("cs save body");
        assert_eq!((back.id, back.x, back.y, back.kind), (7, 1, 2, kind));
        (bytes, back.data)
    }

    #[test]
    fn item_frame_cs_save_has_no_presence_byte() {
        let item = TeData::Item(Some(TeItem {
            kind: 22,
            prefix: 3,
            stack: 5,
        }));
        // header 9 (kind+id+x+y) + triple 5 — NO presence byte.
        let (bytes, back) = round(TeKind::ItemFrame, item.clone());
        assert_eq!(bytes.len(), 14);
        assert_eq!(back, item);
        // The port `.trwld` form adds the presence byte (header + 1 + triple).
        let mut w = Writer::new();
        TileEntity {
            id: 7,
            x: 1,
            y: 2,
            kind: TeKind::ItemFrame,
            data: item,
        }
        .write(&mut w);
        assert_eq!(w.into_inner().len(), 15);
        // An empty frame is the air triple in the C# save shape.
        let (bytes, back) = round(TeKind::ItemFrame, TeData::Item(None));
        assert_eq!(bytes.len(), 14);
        assert_eq!(back, TeData::Item(None));
    }

    #[test]
    fn dummy_and_logic_cs_save_shapes() {
        // `TETrainingDummy.cs:119-122`: `(short)npc`.
        let (bytes, back) = round(TeKind::TrainingDummy, TeData::Dummy(42));
        assert_eq!(bytes.len(), 11);
        assert_eq!(back, TeData::Dummy(42));
        // `TELogicSensor.cs:380-387` (`!networkSend`): `(byte)check, bool On`,
        // no `CountedData`.
        let (bytes, back) = round(
            TeKind::LogicSensor,
            TeData::Logic {
                check: 2,
                on: true,
                counted: 99,
            },
        );
        assert_eq!(bytes.len(), 11);
        assert_eq!(
            back,
            TeData::Logic {
                check: 2,
                on: true,
                counted: 0
            }
        );
        // A corrupt enum byte outside the 0..=7 range is kept verbatim and
        // re-emitted: `(LogicCheckType)reader.ReadByte()` with no range check
        // (`TELogicSensor.cs:390-397`), written back unchanged (`:381-387`).
        let (bytes, back) = round(
            TeKind::LogicSensor,
            TeData::Logic {
                check: 9,
                on: false,
                counted: 0,
            },
        );
        assert_eq!(
            (bytes[9], bytes[10]),
            (9u8, 0u8),
            "the raw enum byte rides the save"
        );
        assert_eq!(
            back,
            TeData::Logic {
                check: 9,
                on: false,
                counted: 0
            }
        );
        // Raw save byte 255 is outside the enum but the C# keeps it verbatim
        // (`(LogicCheckType)reader.ReadByte()`, no range check): it must stay
        // distinct from the `None` sentinel and re-emit as 255.
        let (bytes, back) = round(
            TeKind::LogicSensor,
            TeData::Logic {
                check: sensor_check_from_wire(255),
                on: true,
                counted: 0,
            },
        );
        assert_eq!(
            (bytes[9], bytes[10]),
            (255u8, 1u8),
            "raw 255 rides the save"
        );
        assert_eq!(
            back,
            TeData::Logic {
                check: 255,
                on: true,
                counted: 0
            }
        );
        // The boundary map is a bijection over all 256 save bytes.
        for byte in 0..=255u8 {
            assert_eq!(sensor_check_to_wire(sensor_check_from_wire(byte)), byte);
        }
    }
}
