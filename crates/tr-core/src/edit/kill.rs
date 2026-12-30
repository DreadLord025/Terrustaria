//! The KillTile destruction cascade (S1-K-4 round 3): `WorldGen.KillTile` /
//! `SquareTileFrame` and the per-object `Check*` routines, the `CanKillTile`
//! break refusals and the `KillTile_PlaySounds` cue table. Moved verbatim from
//! `edit.rs`; behaviour frozen. The shared edit helpers (`touch`, `after_edit`,
//! `liquid_flags`, `is_locked_door`, `ALCH_SOILS`, `WALL_UNBREAKABLE`) stay in
//! the parent module; a child module sees its parent's private items, so the
//! only seams are the `pub(super)` test helpers and the re-exports at `edit::`.

use super::{is_locked_door, liquid_flags, touch, ALCH_SOILS, WALL_UNBREAKABLE};
use crate::tile::{LiquidKind, Tile, FLAG_ACTIVE, FLAG_ACTUATOR, FLAG_HALF_BRICK};
use crate::tile_entities::{
    TeData, TeKind, SENSOR_DAY, SENSOR_HONEY, SENSOR_LAVA, SENSOR_LIQUID, SENSOR_NIGHT,
    SENSOR_PLAYER_ABOVE, SENSOR_WATER,
};
use crate::tiledata as td;
use crate::unified_random::UnifiedRandom;
use crate::world::World;

/// One object destruction the kill cascade performed — the world-state effect
/// of a `WorldGen.Check*` routine (`WorldGen.cs:58511/:87933/:88027/:43770/
/// :47433/:49678`): the whole object was removed and vanilla would spawn
/// `Item.NewItem` with the rect TOP-LEFT at `(x, y)` (tile coordinates).
/// `tile_kind` is the object's tile id; `item` carries the id only when the
/// `Check*` body spawns the item itself — the sunflower's `Item.NewItem(…, 63)`
/// (`WorldGen.cs:54332`); `None` resolves app-side through
/// `registry::tile_drop` (style-0 drops: door 25, table 32, chair 34, bench
/// 36, chest 48 — `WorldGen.cs:69204/:42194/:42635/:42447/:41677`).
///
/// W4-g34 (the g78 centre-gap FIX-ONCE): the rect enters `Item.NewItem` ONLY
/// through the centre conversion (`Item.cs:49651` — `center = (X + Width/2,
/// Y + Height/2)`); [`ObjectDrop::spawn_center_px`] resolves it once for every
/// consumer instead of per-check.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct ObjectDrop {
    pub tile_kind: u16,
    pub x: i32,
    pub y: i32,
    /// The item the check spawned with the destruction, if any (see above).
    pub item: Option<i32>,
    /// Explicit `Item.NewItem` prefix the drop carries (`None` = the default
    /// `-1` natural roll). The tile-entity arms' `DropItem()` (`TEItemFrame.cs:64`
    /// etc.) and the old weapons rack 334 (`WorldGen.cs:64264`) pass the stored
    /// item's `prefix`; every other check leaves it `None`.
    pub prefix: Option<i32>,
    /// The object's style index (`frameX / 36` for chests/benches,
    /// `frameY / 54 + frameX / (54|72) * 36` for doors, `frameX / 54` for
    /// tables, the style row for lanterns/lamps) - the
    /// argument the C# `GetItemDrop_*`/`GetDoorItem` tables read when `item`
    /// is `None` (`registry::object_drop`). 0 is the default for fixed drops
    /// and the tile entities.
    pub style: i32,
}

/// One broken Plantera bulb's summon request — `CheckJunglePlant`'s 238 arm
/// (`WorldGen.cs:48473-48492`): the nearest player (Manhattan distance, the
/// 255-slot scan) within `dist / 16 < 50` tiles triggers
/// `NPC.SpawnOnPlayer(plr, 262)`. The core has no NPC roster, so the check
/// records the request and the app resolves the spawn (`break_tile`'s
/// `bulb_summons` seam). Not `noItem`-gated — the C# arm sits outside the
/// drop switch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct BulbSummonEvent {
    pub x: i32,
    pub y: i32,
}

/// One broken armour mannequin's stored piece - `WorldGen.KillTile`'s
/// 128/269 arm (`WorldGen.cs:64190-64233`): `frameX >= 100` encodes the
/// armour slot in its hundreds digit and `frameY / 18` (0/1/2) the part. The
/// app maps `(part, slot)` to the item id (`Item.headType`/`bodyType`/
/// `legType`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct MannequinDropEvent {
    /// The hit cell (the C# `Item.NewItem(i*16, j*16, 16, 16)` rect origin).
    pub x: i32,
    pub y: i32,
    /// `ArmorIDs` slot index (`frameX` hundreds digit).
    pub slot: i32,
    /// 0 = head, 1 = body, 2 = legs (`frameY / 18`).
    pub part: i32,
}

impl ObjectDrop {
    /// The `Item.NewItem` spawn CENTRE in pixels — the rect top-left
    /// `(x*16, y*16)` plus half the rect (`Item.cs:49649-49651`). The rect is
    /// the C# check's own: 32x32 for the furniture/cage/object checks (every
    /// `Check*` `Item.NewItem` in `WorldGen.cs:37855-57984` reads `32, 32`
    /// except the arms below), 16x16 for the door drops (`DropDoorItem`,
    /// `WorldGen.cs:69414`) and the `CheckOnTable1x1` single-cell kill's
    /// per-cell drop (`KillTile_DropItems`, `:64584` — the on-table 1x1 group
    /// 13/33/49/50/78/174/372/646/707), 16x32 for the 1x2 390 (`:43461`) and
    /// the hanging lamp 453 (`:37860`), and
    /// 48x32 for the two wide echo arms (`case 705` the oasis echo
    /// `:49454`, `case 391-394` the worm cages `:49481`).
    ///
    /// Batch-H keep-one (g78 research/375 §2 × g34 research/204 §7.4): the
    /// g34 superset is the ONE fn — it carries the g78 rect census PLUS the
    /// 48×32 wide arms; the g78 `spawn_center_px` twin dropped, its callers
    /// re-pointed here. The C# `WorldItem` box is 16×16 (`WorldItem.cs:138`);
    /// the app spawns the 16×16 box (`item::SIZE`) at `centre − SIZE/2` (14 px
    /// is only the draw visual; the same box-centre convention,
    /// `spawn_item_drop_centre`).
    pub fn spawn_center_px(&self) -> (f32, f32) {
        let (hw, hh) = match self.tile_kind {
            // `DropDoorItem` (:69414) + the on-table 1x1 per-cell drop
            // (:64584): 16x16 → centre +8. The torch `CheckTorch` kill
            // (`:87772` → `KillTile_DropItems` `:64584`, 16x16) rides the same
            // rect: the actuation cascade records it as tile_kind 4.
            4 | 10 | 11 | 13 | 33 | 49 | 50 | 78 | 174 | 372 | 646 | 707 => (8.0, 8.0),
            // `TELeashedEntityAnchorWithItem.DropItemForTileBreak`
            // (`TELeashedEntityAnchorWithItem.cs:26`): `Item.NewItem(…,
            // Position.X * 16, Position.Y * 16, 16, 16, itemType)` — the 16x16
            // rect at the anchor → centre +8 x, +8 y.
            723 | 724 => (8.0, 8.0),
            // The 16x32 rects: the Check1x2 390 (:43461), the hanging lamp
            // 453 (:37860), the gnome 567 (`:54520`) and the stalactite echo
            // 693/694 (`:39352`) → centre +8 x, +16 y.
            390 | 453 | 567 | 693 | 694 => (8.0, 16.0),
            // `Check4x4`'s 699 (`WorldGen.cs:53587`): the 40x32 rect at
            // `(i * 16, j * 16)` → centre +20 x, +16 y.
            699 => (20.0, 16.0),
            // `CheckSuper`'s 376/443 (`WorldGen.cs:48853`): the drop rect is
            // the TileObjectData full frame size at `(num * 16, num2 * 16)`:
            // 376 2x2 → 36x38 (+18/+19); 443 2x1 → 36x18 (+18/+9).
            376 => (18.0, 19.0),
            443 => (18.0, 9.0),
            // `CheckTrapDoor`'s closed 387 (`WorldGen.cs:52178`): the 2x1
            // `num * 16, num2 * 16` rect → 32x16, centre +16/+8. The open 386
            // is 2x2 → the default 32x32 (+16/+16).
            387 => (16.0, 8.0),
            // `CheckTallGate` (`WorldGen.cs:52242`): the 1x5 gate's 16x80
            // rect at `(x * 16, y * 16)` → centre +8/+40.
            388 | 389 => (8.0, 40.0),
            // The 48x32 rects (:49454/:49481): centre +24 x, +16 y.
            391..=394 | 705 => (24.0, 16.0),
            // `TEFoodPlatter.DropItem` (`TEFoodPlatter.cs` `DropItem`): the
            // platter's 16x16 rect at its 1x1 anchor → centre +8.
            520 => (8.0, 8.0),
            // `TEWeaponsRack.Framing_CheckTile` (`TEWeaponsRack.cs:122`): the
            // furniture 2699 reads the rack's 48x48 rect → centre +24/+24.
            // The SAME tile kind 471 carries the rack's held-item `DropItem`
            // (`TEWeaponsRack.cs:126-128`, 32x32 → +16 via the default arm),
            // so the item id is the discriminator between the two rects.
            471 if self.item == Some(2699) => (24.0, 24.0),
            // `TEDisplayDoll.Framing_CheckTile` (`TEDisplayDoll.cs:319`/
            // `:323`): the doll item's 32x48 rect → centre +16 x, +24 y.
            470 => (16.0, 24.0),
            // `TEHatRack.Framing_CheckTile` (`TEHatRack.cs:150`): the rack
            // item's 48x64 rect → centre +24 x, +32 y.
            475 => (24.0, 32.0),
            // `TETeleportationPylon.Framing_CheckTile` (`TETeleportationPylon.cs:96`):
            // the pylon item's 48x64 rect at the origin → centre +24 x, +32 y.
            597 => (24.0, 32.0),
            // `Check2xX`'s training-dummy arm (`WorldGen.cs:38704`): the
            // 32x48 rect at `(num * 16, j * 16)` → centre +16/+24.
            378 => (16.0, 24.0),
            // `CheckWeaponsRack`'s furniture 2699 (`WorldGen.cs:46909`): the
            // 48x48 rect at the trigger cell → centre +24/+24.
            334 if self.item == Some(2699) => (24.0, 24.0),
            // The same kind 334 carries the old rack's stored weapon
            // (`KillTile` `:64267`: `Item.NewItem(..., i * 16, j * 16, 16, 16,
            // num10, ...)`) → 16x16 at the hit cell, centre +8/+8.
            334 => (8.0, 8.0),
            _ => (16.0, 16.0),
        };
        (
            self.x as f32 * crate::TILE_PX + hw,
            self.y as f32 * crate::TILE_PX + hh,
        )
    }
}

/// One cell a nested `KillTile` removed during the cascade (ED-09): the C#
/// every nested `KillTile` runs its own `KillTile_DropItems`
/// (`WorldGen.cs:64489-64493`), so a plant killed when its ground breaks (or a
/// door/validate cleanup kill) still drops its per-cell item. The core cannot
/// roll the drop (it needs the app's `Main.rand` stream and the `DropCtx`
/// flags), so it records the pre-kill cell; the app resolves it through the
/// same `cell_drops` table it uses for the hit cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct CellKillEvent {
    pub x: i32,
    pub y: i32,
    pub kind: u16,
    pub frame_x: i16,
    pub frame_y: i16,
}

/// One broken loot pot — `CheckPot`'s tail (`WorldGen.cs:57567-57569`): after
/// the 2x2 dies, vanilla runs `SpawnThingsFromPot(i, j, num, num2, num4)` at
/// the check's trigger cell with the pot's style row (`frameY / 36`). The app
/// resolves the loot rolls (phase 3) and plays the break sound
/// ([`pot_break_sound`]) from `style`; gated by `netMode != 1` only, so the
/// event ignores `kill_tile`'s `no_item`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct PotEvent {
    pub style: i32,
    pub x: i32,
    pub y: i32,
    /// The 2x2 pot origin `(x2, y2)` (`CheckPot`'s `num`/`num2`,
    /// `WorldGen.cs:57361-57373`): `SpawnThingsFromPot(i, j, x2, y2, style)`
    /// anchors the remix-pot slimes on it (`x2 * 16 + 16, y2 * 16 + 32`,
    /// `WorldGen.cs:57767`).
    pub x2: i32,
    pub y2: i32,
}

/// One cascade-killed herb cell — `CheckAlch`'s `KillTile` call (`WorldGen.cs:46541-46543`)
/// whose `KillTile` runs the per-cell `KillTile_DropItems` herb rolls
/// (`KillTile_GetItemDrops`, `WorldGen.cs:66310-66334`: the herb `313 + frameX / 18`
/// plus the seed stack behind `IsHarvestableHerbWithSeed`). The app resolves the
/// RNG rolls (phase 3); `noItem`-gated like the records (the C# drop is a
/// `KillTile_DropItems` drop).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct HerbEvent {
    pub kind: u16,
    /// `frameX / 18` — the herb style (0 Daybloom … 6 Shiverthorn).
    pub style: i32,
    pub x: i32,
    pub y: i32,
}

/// One broken pile's loot block — a `Check*`-level `Item.NewItem` whose count
/// or item needs an RNG roll the core defers to the app (phase 3). Not
/// `noItem`-gated (the C# spawns it inside the check, not `KillTile_DropItems`).
/// `kind` disambiguates the loot blocks:
/// * 185 — the 2x1 coin/ore table (`Check2x1`, `WorldGen.cs:47130-47245`),
///   keyed on the origin cell's `frameX` (the right cell's when the origin
///   already died); the app rolls the `genRand` coin/ore counts.
/// * 187 — the sword-in-stone roll (`Check3x2`'s `case 187`,
///   `WorldGen.cs:49828-49839`); the app rolls `Main.rand.Next(30)`.
/// * 488 — the fallen log's wood stack (`Check3x2`'s `case 488`,
///   `WorldGen.cs:49553`): `Item.NewItem(…, 9, genRand.Next(10, 21))`; the app
///   rolls the `genRand` stack count.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct PileLootEvent {
    pub kind: u16,
    pub frame_x: i32,
    pub x: i32,
    pub y: i32,
}

/// One broken Pigronata's loot block — `CheckChand`'s `type == 454` arm
/// (`WorldGen.cs:52880-52963`): `Main.rand.Next(9)` picks the outcome —
/// 0/1 nothing, 2/3/4 silver rain, 5/6 silver rain + Flask of Party,
/// 7 silver rain + one gold, 8 the jackpot (100 silver + 30-90 Party
/// Bullets + Flask of Party + one gold). The app resolves the rolls on
/// `Main.rand` (the break's stage stream) in the C# order; a `Check*`-level
/// `Item.NewItem` block, so it is NOT `noItem`-gated (the pot/pile
/// convention). The loot spawns at the TRIGGER cell `(i, j)`, not the
/// decoded origin.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct PigronataEvent {
    pub x: i32,
    pub y: i32,
}

/// One killed tree cell's drop record — `WorldGen.KillTile_GetTreeDrops`
/// (`WorldGen.cs:66826-66898`) for the trunk kinds (5/596/616/634) and the
/// `case 323` palm arm of `KillTile_GetItemDrops` (`:65864-65898`). The C#
/// rolls its RNG inside the drop; the core has no stream, so the event carries
/// everything the rolls need and the app resolves them in the C# order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeDropEvent {
    /// A trunk cell — `KillTile_GetTreeDrops`.
    Trunk {
        x: i32,
        y: i32,
        /// The killed cell's `frameX`/`frameY` — the canopy marker test
        /// (`frameX >= 22 && frameY >= 198`, `:66828`).
        frame_x: i16,
        frame_y: i16,
        /// `WorldGen.GetTreeTypeAndTreeBottom` — the family of the ground
        /// under the tree and the trunk column's ground cell.
        tree_type: crate::tree::TreeType,
        bottom_x: i32,
        bottom_y: i32,
    },
    /// A palm cell — `KillTile_GetItemDrops`'s `case 323`.
    Palm {
        x: i32,
        y: i32,
        /// The killed cell's `frameX` — the acorn marker (`88..=132`).
        frame_x: i16,
        /// The wood the ground names (2504 by default, 911/621/619 on the
        /// crimson/hallow/ebon sand).
        item: u16,
    },
    /// A gem-tree cell (583-589) — `KillTile_GetItemDrops`'s gem cases
    /// (`WorldGen.cs:66335-66383`) through `SetGemTreeDrops` (`:66730-66744`).
    /// All rolls are `Main.rand` (no `genRand`): the gem-or-stone `Next(10)`,
    /// the canopy marker's seed `Next(2)`, then the stone stack `Next(1, 3)`
    /// — in that order (the stack roll sits in the case body AFTER
    /// `SetGemTreeDrops` returns).
    Gem {
        x: i32,
        y: i32,
        /// The killed cell's frames — the canopy marker test
        /// (`frameX >= 22 && frameY >= 198`, `:66104`).
        frame_x: i16,
        frame_y: i16,
        /// The gem the 1-in-10 roll mints (`SetGemTreeDrops`'s `gemType`).
        gem: u16,
        /// The gemcorn seed the canopy marker's 1-in-2 roll mints
        /// (`seedType`).
        seed: u16,
    },
    /// A mushroom-tree cell (72) OR glowing-mushroom plant (71) —
    /// `KillTile_GetItemDrops`'s `case 71: case 72:` (`WorldGen.cs:65642-
    /// 65652`). `Main.rand` only: `Next(40) == 0` mints the Mushroom Grass
    /// Seeds 194, else `Next(2) == 0` mints the Glowing Mushroom 183, else
    /// nothing.
    Mushroom { x: i32, y: i32 },
    /// A cactus cell (80) — `KillTile_GetItemDrops`'s `case 80`
    /// (`WorldGen.cs:64717-64719`): a flat Cactus 276, no RNG. Recorded per
    /// cell so the `CheckCactus` cascade drops every collapsing segment (the
    /// hit cell's `cell_drops` is suppressed for 80 to avoid a double spawn).
    Cactus { x: i32, y: i32 },
}

/// The result of `kill_tile`: the kind of the hit cell plus every object
/// destruction the cascade performed, in `SquareTileFrame` visit order, every
/// loot pot the cascade broke, every cascade-killed herb cell and every broken
/// 2x1 pile's loot block.
#[derive(Clone, Debug, Default)]
pub struct TileKill {
    /// Tile kind of the killed (hit) cell.
    pub kind: u16,
    /// The hit cell's tile was NOT removed — the C# `KillTile` TE arms
    /// (`WorldGen.cs:64284-64319`, the item frame/rack/platter/jar with a
    /// stored item) and the 470/475 `CheckTileBreakability2_ShouldTileSurvive`
    /// early return after dropping/refusing (`:64324-64327`), before the dust
    /// (`:64328-64332`) and the cell clear (`:64514`). The app suppresses its
    /// removal-only side effects (dust, edit broadcast, liquids wake, the
    /// falling check) for such a break; the cascade records still resolve.
    /// Only the TOP-LEVEL hit cell's early return sets it — the inner
    /// `kill_tile_cascading` calls inside `kill_plan_cells` are a different
    /// cell that really dies, so their records stay non-survived (do not
    /// propagate the flag into the cascade).
    pub survived: bool,
    /// The survival return happened BEFORE `KillTile`'s dust loop
    /// (`WorldGen.cs:64328-64332`): the TE item-frame/rack/platter/jar arms
    /// (`:64284-64319`) and the 470/475 `ShouldTileSurvive` arm
    /// (`:64324-64327`). The chest (21/467) / dresser (88) survival return is
    /// LATER (`:64481`), so its dust (and the fossil-shatter probe at `:64337`)
    /// still runs. Only meaningful when [`Self::survived`] is true.
    pub survived_before_dust: bool,
    pub object_drops: Vec<ObjectDrop>,
    pub events: Vec<PotEvent>,
    pub herb_events: Vec<HerbEvent>,
    pub pile_events: Vec<PileLootEvent>,
    /// Every broken Pigronata's loot block (`CheckChand`'s 454 arm).
    pub pigronata_events: Vec<PigronataEvent>,
    /// The cracked-dungeon-brick debris projectiles (`WorldGen.KillTile`
    /// `:64468-64479`): `(tile x, tile y, projectile type 736..=738)`, spawned
    /// at `(i*16+8, j*16+8)` with velocity `(0, 0.41)` and damage 20. The
    /// goodWorld 57-thorn arm also pushes `type 40` (damage 15,
    /// `WorldGen.cs:64413`), so the channel is `40 | 736..=738` with damage
    /// 15 / 20 respectively. The core records them; the app spawns through the
    /// projectile pool.
    pub brick_debris: Vec<(i32, i32, u16)>,
    /// B3-3 - the armour mannequin (128) / womannequin (269) decoded contents:
    /// `(hit x, hit y, armour slot, part)` where part 0 = head, 1 = body,
    /// 2 = legs (`WorldGen.cs:64190-64233`).
    pub mannequin_drops: Vec<MannequinDropEvent>,
    /// B3-5 - the cobweb 51 on wall 62 3-in-4 suppression
    /// (`WorldGen.cs:64485-64488`): `noItem` for THIS cell's
    /// `KillTile_DropItems` only; nested/object drops still spawn.
    pub suppress_cell_drop: bool,
    /// `WorldGen.stopDrops` was true for this kill (`WorldGen.cs:6367`/
    /// `:6488`, the meteor body): the hit-cell `KillTile_PlaySounds`
    /// (`:64178`) and every `KillTile_DropItems`/`DropBait` (`:64489`, the
    /// hit cell AND the nested cascade cells / herb drops) are suppressed;
    /// the `Check*`-level `Item.NewItem` drops (`object_drops`, pot/pile
    /// events) are not gated by `stopDrops` and stay live.
    pub stop_drops: bool,
    /// Every killed tree cell's drop record.
    pub tree_events: Vec<TreeDropEvent>,
    /// Every broken Plantera bulb's `NPC.SpawnOnPlayer(plr, 262)` request
    /// (`WorldGen.cs:48473-48492`) — the app resolves the nearest-player
    /// distance gate + the spawn.
    pub bulb_summons: Vec<BulbSummonEvent>,
    /// The `Check*` routines' own break sounds (W4-c14): the `CheckOrb`
    /// tail (`WorldGen.cs:54335-54342` - the crimson Heart plays the
    /// killed sound 4, everything else Shatter 13) and `Check2x1`'s
    /// piggy-bank arm (`:47235` - Shatter 13). `(legacy id, style, x, y)`
    /// in play order; the app plays them through the pitched kill paths
    /// AFTER the hit cell's `KillTile_PlaySounds` cue (the C# order:
    /// `KillTile`'s entry sound precedes the `SquareTileFrame` cascade).
    pub check_sounds: Vec<(u16, u16, i32, i32)>,
    /// The `Check*`-level cue tails (W4-g24): `(legacy id, style, x, y)` at
    /// the cell whose `TileFrame` ran the check — the SURVIVING object cell
    /// the cascade frames (the C# `KillTile` clears the hit cell to type 0
    /// before `SquareTileFrame`, so the check fires on the neighbour that
    /// still stands), NOT the snapped origin `num`. `Check2x1`'s piggy/bowl
    /// Shatter (`WorldGen.cs:47235`/:47255, `PlaySound(13, i * 16, y * 16)`)
    /// and `CheckOrb`'s crimson-4 / shadow-13 tail (`:54337`/:54341, at
    /// `(i, j)`). Recorded AFTER the check's kill loop — the C# plays the
    /// tails at the check's end, so they land after the nested kills' own
    /// cues in play order (the c14 keep-one, research/106 §5). The tails sit
    /// OUTSIDE the `netMode != 1 && !generatingWorld` drop gate (`:54335`
    /// follows the gate's close at `:54334`) and are not `noItem`-gated —
    /// the app plays them regardless of the drop flags.
    pub check_cues: Vec<(u16, u16, i32, i32)>,
    /// B3-419 - the `tile.type == 419` logic-lamp tail (`WorldGen.cs:64538-64541`):
    /// `Wiring.PokeLogicGate(i, j + 1)` runs BEFORE the type is cleared. The
    /// core records the lamp's cell; the app drains it through its wiring
    /// pool (`Wiring::poke_logic_gate`).
    pub poke_gates: Vec<(i32, i32)>,
    /// c27563-c27566 — the lit logic sensors (423) torn down by
    /// `TELogicSensor.Kill` (`TELogicSensor.cs:338-379`, called from
    /// `WorldGen.cs:64498-64501`): when the check is PlayerAbove/Water/Lava/
    /// Honey/Liquid and the stored `On` is set, the C# runs `Wiring.HitSwitch`
    /// + `NetMessage.SendData(59)` with `blockPlayerTeleportationForOneIteration`
    /// set for the PlayerAbove kind (`:342`/`:369`). `(x, y, player_above)` in
    /// play order; the app drains it through its wiring pool + `59` send.
    pub sensor_pulses: Vec<(i32, i32, bool)>,
    /// ED-09 — every nested `KillTile` cell's per-cell drop source (the
    /// cascade's `KillTile_DropItems`, `WorldGen.cs:64489-64493`). Also carries
    /// the torches `CheckTorch` removed while re-framing (`:86178`) — ED-06.
    pub cell_kills: Vec<CellKillEvent>,
    /// c2997 — the tombstone (85) ghost roll requests: `CheckSign`'s case 85
    /// tail (`WorldGen.cs:44146-44181`) draws `genRand.Next(num13)` (num13 =
    /// 8 Classic / 4 Expert / 2 Master) and, on a 0, spawns NPC 316 when
    /// `NPC.CountNPCS(316) < 2`. The core consumes the draw inline in the
    /// active stream; a successful roll records the trigger cell here for the
    /// app's spawn drain (`SpawnOnPlayer(316)`).
    pub ghost_summons: Vec<(i32, i32)>,
    /// `CheckSuper`'s 485 arm (`WorldGen.cs:48831-48846`): the broken Antlion
    /// Eggs spawns NPC 582 (Larvae Antlion) at the object origin's bottom,
    /// `(ox*16, oy*16+32)`. `(origin tile x, origin tile y, npc kind)`; the
    /// app resolves the available-slot count and the spawn fields.
    pub super_npc_spawns: Vec<(i32, i32, u16)>,
    /// `CheckSuper`'s 444 arm (`WorldGen.cs:48847-48850`): the broken Bee Hive
    /// spawns projectile 655 at `(ox*16+16, oy*16+16)` when no body cell held
    /// liquid (the C# `flag6`, lifted at `:48704-48707`). `(origin tile x,
    /// origin tile y, projectile kind)`.
    pub super_projectile_spawns: Vec<(i32, i32, u16)>,
    /// `Check2x2`'s boulder-family break tail (`WorldGen.cs:49228-49266`): the
    /// 11 boulder-trap kinds `138/484/654/664/665/711..=716` spawn their
    /// rolling-boulder projectile under `!isGeneratingOrLoadingWorld &&
    /// Main.netMode != 1` instead of an item drop (`Item.NewItem` never runs
    /// for them). `(projectile kind, x px, y px, damage)` — velocity `(0, 0)`,
    /// knockback `10f`; 654 sits at the 2x2 centre `(ox*16+8, oy*16+8)`, the
    /// other ten at `(ox*16+15.5, oy*16+16)`. Recorded by
    /// `square_tile_frame_ordered` when `Check2x2` breaks; the app drains it
    /// through the projectile pool (`break_tile_inner` / `replicated_break`).
    pub boulder_projectiles: Vec<(u16, f32, f32, i32)>,
    /// c24269 — the hit-cell `KillTile_PlaySounds` + dust inputs of every real
    /// `kill_tile_cascading` death folded into this record: `(hit x, hit y,
    /// pre-kill Tile)`, the top-level cell first then the cascade's nested
    /// kills (`merge_cascade_record`). Empty for survived/fail/synthetic
    /// records. `resolve_edit_kills_on_stream` replays the hit-cell sound and
    /// dust loop from it (liquid/growth/placement `KillTile` calls run the
    /// same `WorldGen.KillTile` body as the player break).
    pub hit_cells: Vec<(i32, i32, Tile)>,
    /// c27571 — the per-cell `TileFrame` liquid wakes the C# runs inline
    /// (`WorldGen.cs:82853-82856`: `if (tile.liquid > 0 && Main.netMode != 1
    /// && !generatingWorld) Liquid.AddWater(i, j);`) in `SquareTileFrame`
    /// visit order. The core records each framed cell that held liquid when no
    /// hook is installed; the app drains them through `LiquidSystem::add_water`
    /// in the kill resolvers.
    pub liquid_wakes: Vec<(i32, i32)>,
}

impl TileKill {
    /// True when no channel recorded anything (a framing sweep's empty
    /// per-cell records can be skipped by a caller collecting a drop sink).
    pub fn is_blank(&self) -> bool {
        self.object_drops.is_empty()
            && self.events.is_empty()
            && self.herb_events.is_empty()
            && self.pile_events.is_empty()
            && self.pigronata_events.is_empty()
            && self.brick_debris.is_empty()
            && self.mannequin_drops.is_empty()
            && self.tree_events.is_empty()
            && self.bulb_summons.is_empty()
            && self.check_sounds.is_empty()
            && self.check_cues.is_empty()
            && self.poke_gates.is_empty()
            && self.sensor_pulses.is_empty()
            && self.cell_kills.is_empty()
            && self.ghost_summons.is_empty()
            && self.super_npc_spawns.is_empty()
            && self.super_projectile_spawns.is_empty()
            && self.boulder_projectiles.is_empty()
            && self.hit_cells.is_empty()
            && self.liquid_wakes.is_empty()
    }
}

// The ring walk's re-entrancy cap (`square_tile_frame` → the check → the
// sweep → the ring → `square_tile_frame` — the vanilla terminates through
// the objects dying; the cap guards the port's pathologies).
thread_local! {
    static RING_DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

// c27567/c27569 — the `Framing_CheckTile`/`CheckSign`/`CheckWeaponsRack`
// teardown kill loop's re-entrancy guard: each nested per-cell `KillTile` of
// the same furniture reaches `anchor_teardown` again while the outer loop is
// still clearing the region. C#'s `if (WorldGen.destroyObject) return;`
// (`TEDisplayDoll.cs:287-290`, `TEHatRack.cs:120-123`) suppresses those.
thread_local! {
    static ANCHOR_TEARDOWN_DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// RAII reset for the re-entrancy caps. A `Drop` restores the previous depth
/// even while a panic unwinds, so a panicking cascade cannot leave the
/// thread's cap permanently elevated (B9).
struct DepthGuard(&'static std::thread::LocalKey<std::cell::Cell<u32>>, u32);

impl Drop for DepthGuard {
    fn drop(&mut self) {
        self.0.with(|d| d.set(self.1));
    }
}

/// Enter one nesting level of a capped recursion. Returns `None` when the cap
/// is reached (the caller must then skip the nested walk); otherwise the
/// returned guard decrements the counter on drop, panic included.
fn enter_depth(
    key: &'static std::thread::LocalKey<std::cell::Cell<u32>>,
    cap: u32,
) -> Option<DepthGuard> {
    key.with(|d| {
        let depth = d.get();
        if depth >= cap {
            None
        } else {
            d.set(depth + 1);
            Some(DepthGuard(key, depth))
        }
    })
}

// `WorldGen.isGeneratingOrLoadingWorld` for the framing cascade: set by
// `square_tile_frame_gen_legacy` (the worldgen-pass entry). The `Check*`
// routines have no generating parameter, so the two worldgen-only arms read
// this depth counter: `Check3x2`'s broken-488 repair (`WorldGen.cs:49886-
// 49903`) and `Check3x3`'s type-231 exception (`:53680-53683`).
thread_local! {
    static GEN_OR_LOADING_DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// `WorldGen.isGeneratingOrLoadingWorld` inside a framing cascade.
pub(crate) fn generating_or_loading_frame() -> bool {
    GEN_OR_LOADING_DEPTH.with(|d| d.get() > 0)
}

/// Runs `f` under `WorldGen.isGeneratingOrLoadingWorld`
/// (`GEN_OR_LOADING_DEPTH`) — for framing calls made inside a
/// generating/loading settle (the load-time liquid settle) that do not enter
/// through the legacy worldgen seam.
pub(crate) fn with_generating_or_loading<R>(f: impl FnOnce() -> R) -> R {
    let _gen = enter_depth(&GEN_OR_LOADING_DEPTH, 64);
    f()
}

/// `SquareTileFrame`'s `TileFrame` visit order (`WorldGen.cs:81694-81705`):
/// grouped by dx (outer), dy ascending (inner) — the C# `TileFrame(i + dx,
/// j + dy)` order; self is the middle entry of its group.
const SQUARE_FRAME_ORDER: [(i32, i32); 9] = [
    (-1, -1),
    (-1, 0),
    (-1, 1),
    (0, -1),
    (0, 0),
    (0, 1),
    (1, -1),
    (1, 0),
    (1, 1),
];

/// One `TileFrame(i, j)` cell — the single-cell entry the tree/palm tails call
/// on their four neighbours (`WorldGen.cs:54773-54779`, `:54393-54399`,
/// `:55115-55121`).
const SINGLE_FRAME_ORDER: [(i32, i32); 1] = [(0, 0)];

// `FixExploitManEaters` (`GameContent/FixExploitManEaters.cs:5-28`): the
// per-tick man-eater anchor-tile protection registry. C# keeps a static
// `List<int> IndexesProtected` of `((x & 0xFFFF) << 16) | (y & 0xFFFF)`
// packed cells; `Main.Update` clears it (`Main.cs:18191`), every active
// aiStyle-13 anchor re-registers each tick (`NPC.cs:22760`), and
// `WorldGen.KillTile` (`:64180`) refuses a protected hit cell before the
// sounds, the arms and the drop. The sim is single-threaded, so the
// process-wide C# static maps to a thread-local set here.
thread_local! {
    static PROTECTED_SPOTS: std::cell::RefCell<Vec<i32>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

fn protected_spot_key(x: i32, y: i32) -> i32 {
    ((x & 0xFFFF) << 16) | (y & 0xFFFF)
}

/// `FixExploitManEaters.ProtectSpot` (`FixExploitManEaters.cs:14-21`) —
/// called from the aiStyle-13 arm (`NPC.cs:22760`) for the live anchor.
pub fn protect_spot(x: i32, y: i32) {
    let item = protected_spot_key(x, y);
    PROTECTED_SPOTS.with(|s| {
        let mut s = s.borrow_mut();
        if !s.contains(&item) {
            s.push(item);
        }
    });
}

/// `FixExploitManEaters.SpotProtected` (`FixExploitManEaters.cs:23-27`).
pub fn spot_protected(x: i32, y: i32) -> bool {
    let item = protected_spot_key(x, y);
    PROTECTED_SPOTS.with(|s| s.borrow().contains(&item))
}

/// `FixExploitManEaters.Update` (`FixExploitManEaters.cs:9-12`, called from
/// `Main.Update` at `Main.cs:18191`): the per-tick clear before the NPC AI
/// pass re-registers the live anchor tiles.
pub fn clear_protected_spots() {
    PROTECTED_SPOTS.with(|s| s.borrow_mut().clear());
}

/// `WorldGen.KillTile` (`WorldGen.cs:64145`): kills the active tile at
/// `(x, y)`, keeping its background wall, then runs the destruction cascade —
/// `SquareTileFrame(i, j)` (:64548 → :81694) frames the 3x3 neighbourhood in
/// fixed order and the per-object `Check*` routines destroy any object that
/// lost a cell or its support, dropping its item. `no_item` mirrors the C#
/// `noItem` flag (worldgen/replication suppress the drop reporting; the
/// cascade itself still runs). Returns `None` when the hit cell was not a
/// killable active tile (out of bounds/inactive); a refused break (stocked
/// TE/container) returns `Some` with `survived = true` — the C# TE arms
/// (:64284-64319) and the stocked-container gate return before the clear.
///
/// `rng` is the ACTIVE `genRand` (`Main.rand`) stream of the caller's context
/// (the W4-g83 contract §2 threading — the cascade's framing dispatch runs
/// `CheckUnderwaterPlant`'s tip re-rolls on it; the growth tick passes the
/// same stream it handed `update_world_*`).
pub fn kill_tile(
    world: &mut World,
    x: i32,
    y: i32,
    no_item: bool,
    rng: &mut UnifiedRandom,
) -> Option<TileKill> {
    kill_tile_with_chests(world, x, y, no_item, rng, |_, _| false)
}

/// [`kill_tile`] with the `Chest.CanDestroyChest` registry seam
/// (`Chest.cs:609-623`): `chest_holds_items(anchor_x, anchor_y)` answers
/// `true` for a chest 21/467 whose 2x2 anchor holds a real stack, which makes
/// `CheckChest`'s support arm refuse the destruction (`WorldGen.cs:58549`) so
/// the stocked chest keeps floating instead of vanishing with its contents.
/// The app injects its in-memory chest store; sources without one call
/// [`kill_tile`] (the empty-store answer, exactly `CanDestroyChest`'s
/// `TryGetValue` miss).
pub fn kill_tile_with_chests(
    world: &mut World,
    x: i32,
    y: i32,
    no_item: bool,
    rng: &mut UnifiedRandom,
    chest_holds_items: impl Fn(i32, i32) -> bool,
) -> Option<TileKill> {
    let mut destroy_object = false;
    kill_tile_cascading(
        world,
        x,
        y,
        no_item,
        &mut destroy_object,
        rng,
        &chest_holds_items,
        None,
    )
}

/// [`kill_tile`] with an observer for every nested 481-483 cascade cell: the
/// hook fires at the C# nested `KillTile(nx, ny)` entry position
/// (`WorldGen.cs:64460-64461`), i.e. after the parent's `genRand.Next(num16)`
/// roll and the source deactivation, BEFORE the child's own dust loop, sound
/// and chain. The app uses it to run the per-cell `KillTile_MakeTileDust`
/// (3× for 481-483) and `KillTile_PlaySounds` inline, keeping the dust RNG
/// draws interleaved with the cascade rolls exactly as in C#.
pub fn kill_tile_with_cascade_hook(
    world: &mut World,
    x: i32,
    y: i32,
    no_item: bool,
    rng: &mut UnifiedRandom,
    hook: &mut dyn FnMut(&World, &mut UnifiedRandom, i32, i32, &Tile),
) -> Option<TileKill> {
    let mut destroy_object = false;
    kill_tile_cascading(
        world,
        x,
        y,
        no_item,
        &mut destroy_object,
        rng,
        &|_, _| false,
        Some(hook),
    )
}

thread_local! {
    /// `Main.netMode == 1` for the `KillTile` cascade on this thread: set by
    /// [`kill_tile_with_chests_net`] for the `17` reader's client arm so the
    /// `57` (`WorldGen.cs:64367`) and `481-483` (`:64418`) chains skip, matching
    /// the C# `Main.netMode != 1` gates (c24262).
    static NET_CLIENT_KILL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn net_client_kill() -> bool {
    NET_CLIENT_KILL.with(|f| f.get())
}

thread_local! {
    /// `WorldGen.stopDrops` (`WorldGen.cs:4134`) on this thread: set by
    /// [`with_stop_drops`] for the whole `WorldGen.meteor` body
    /// (`:6367`-`:6488`). Gates the hit-cell `KillTile_PlaySounds`/`SpotProtected`
    /// guard (`:64178`-`:64187`) and every `KillTile_DropItems`/`DropBait`
    /// (`:64489`-`:64493`), the nested cascade cells included.
    static STOP_DROPS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn stop_drops() -> bool {
    STOP_DROPS.with(|f| f.get())
}

/// Runs `f` with the `WorldGen.stopDrops` global flag set (RAII-restores the
/// previous value on exit).
pub fn with_stop_drops<T>(f: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            STOP_DROPS.with(|c| c.set(self.0));
        }
    }
    let prev = STOP_DROPS.with(|c| c.replace(true));
    let _restore = Restore(prev);
    f()
}

/// [`kill_tile_with_chests`] with the `Main.netMode == 1` (client) gate that
/// `WorldGen.KillTile` carries for the `57` goodWorld thorn chain (`:64367`)
/// and the `481-483` cracked-brick chain (`:64418`): on a client neither the
/// nested kills nor the `genRand` rolls nor the debris projectile run (the
/// server's `17`/`20` replies deliver them). `net_client == false` keeps the
/// single-player/host behaviour (the [`kill_tile_with_chests`] seam).
pub fn kill_tile_with_chests_net(
    world: &mut World,
    x: i32,
    y: i32,
    no_item: bool,
    rng: &mut UnifiedRandom,
    chest_holds_items: impl Fn(i32, i32) -> bool,
    net_client: bool,
) -> Option<TileKill> {
    let prev = NET_CLIENT_KILL.with(|f| f.replace(net_client));
    let result = kill_tile_with_chests(world, x, y, no_item, rng, chest_holds_items);
    NET_CLIENT_KILL.with(|f| f.set(prev));
    result
}

/// Runs `f` with the `Main.netMode == 1` kill gate set (c27644): the
/// replicated client edit replay (`S2c::Edit` / `apply_edit_styled`) runs the
/// `Check*` side effects under `Main.netMode == 1`, so the arms inside the C#
/// `netMode != 1 && !generatingWorld` block (CheckOrb's case-31 flags/notify)
/// stay silent. RAII-restores the previous value on exit.
pub fn with_net_client_kill<T>(net_client: bool, f: impl FnOnce() -> T) -> T {
    struct Restore(bool);
    impl Drop for Restore {
        fn drop(&mut self) {
            NET_CLIENT_KILL.with(|c| c.set(self.0));
        }
    }
    let prev = NET_CLIENT_KILL.with(|c| c.replace(net_client));
    let _restore = Restore(prev);
    f()
}

/// `WorldGen.KillTile(i, j, fail: true, effectOnly: true)`'s record half
/// (`WorldGen.cs:64165-64173`, `:64189-64232`, `:64233-64282`,
/// `:64284-64319`, `:64333-64336`): a fail hit runs `CheckTileBreakability`
/// (the `num == 2` silent refusal returns before anything), then the armour
/// mannequin 128/269 arm, the old weapons rack 334 arm and the storing-TE
/// `DropItem` arms (item frame 395, dead-cells jar 698, weapons rack 471,
/// food platter 520 — the held item is handed back and the slot emptied)
/// before the dust loop and the `effectOnly` return, and NEVER removes the
/// cell. The app's fail tick (`play_kill_fail_cue`) plays the sound/dust and
/// calls this for the drop (a18-k03-1). The 723/724 anchor teardown is
/// `!fail`-gated in the C# (`:64320`), so it is not part of this half.
pub fn kill_tile_effect_only(world: &mut World, x: i32, y: i32) -> Option<TileKill> {
    let head = *world.tile(x, y)?;
    if !head.active() {
        return None;
    }
    // `:64165-64173` — `num == 2` returns before the mannequin/334/TE arms
    // (the app's fail tick already gates on `can_kill_tile`; this is the
    // faithful `CheckTileBreakability` gate the effectOnly entry needs too).
    if check_tile_breakability(world, x, y) == 2 {
        return None;
    }
    let mut kill = TileKill {
        kind: head.kind,
        survived: true,
        survived_before_dust: true,
        ..Default::default()
    };
    // `:64189-64232` — the mannequin arm runs before the TE arms and does
    // not return (it clears the anchor's armour flag and records the piece).
    if let Some(m) = mannequin_drop_event(world, &head, x, y) {
        kill.mannequin_drops.push(m);
    }
    // `:64233-64282` — the old weapons rack 334 drops its stored weapon and
    // resets the rack's frameX pair; still no cell removal.
    if let Some(drop) = weapons_rack_334_break(world, &head, x, y) {
        kill.object_drops.push(drop);
    }
    if let Some(drop) = te_item_break(world, &head, x, y) {
        kill.object_drops.push(drop);
    }
    Some(kill)
}

/// `WorldGen.SquareTileFrame(i, j, resetFrame: false)` (`Wiring.cs:3212`,
/// `:3229` — the `DeActive`/`ReActive` tails): the 3×3 `TileFrame` walk with
/// the frame kept. Returns the object drops the support checks produced (a
/// torch or a piece of furniture whose anchor actuated away pops, exactly
/// like the C# `TileFrame` → `Check*` → `destroyObject` chain). The actuated
/// tile itself stays "active" (the inactive state is a separate bit), so the
/// cascade treats it as a normal cell.
///
/// `rng` is the active `genRand` (`Main.rand`) stream the caller runs under —
/// the wiring stream for the `DeActive`/`ReActive` tails (`Wiring.cs:3212`/
/// `:3229` run inside the wiring tick). The W4-g83 seaweed tip re-roll
/// (`CheckUnderwaterPlant`, contract §2) consumes it, never `frame_rng`.
pub fn actuation_square_frame(
    world: &mut World,
    x: i32,
    y: i32,
    rng: &mut UnifiedRandom,
) -> Vec<ObjectDrop> {
    actuation_square_frame_record(world, x, y, rng).object_drops
}

/// A06-0032 — [`actuation_square_frame`] returning the WHOLE `TileKill`
/// record instead of only `object_drops`: the `Check*` dispatch's nested
/// `KillTile`s (`cell_kills`, check-level `events`, `liquid_wakes`, ...) in
/// C# spawn/branch inline (`WorldGen.cs:64489-64492`, `:82853-82856`).
pub fn actuation_square_frame_record(
    world: &mut World,
    x: i32,
    y: i32,
    rng: &mut UnifiedRandom,
) -> TileKill {
    let mut destroy_object = false;
    let mut kill = TileKill {
        kind: world.tile(x, y).map(|t| t.kind).unwrap_or(0),
        ..Default::default()
    };
    square_tile_frame(world, x, y, &mut destroy_object, &mut kill, rng, &|_, _| false, false);
    // B3-13 - `Wiring.cs:3217`/`:3228` and the lily-pad move tails
    // (`WorldGen.cs:59262`/`:59286`) pass `resetFrame: false`: the centre
    // tile/wall variant is reused, never re-rolled.
    //
    // ED-06 / a18-e4-1: the `SquareTileFrame` tail's `CheckTorch` removes a
    // support-less torch with a full `KillTile`; its `KillTile_DropItems` item
    // must not be lost. The `TorchKill`s ride back as `ObjectDrop`s (the app
    // resolves `registry::object_drop(4, frame_y / 22)` -> the style torch).
    for tk in after_edit_3x3_refresh(world, x, y, false) {
        kill.object_drops.push(ObjectDrop { prefix: None,
            tile_kind: tk.kind,
            x: tk.x,
            y: tk.y,
            item: None,
            style: i32::from(tk.frame_y) / 22,
        });
    }
    kill
}

/// `WorldGen.SquareTileFrame(i, j)` (`WorldGen.cs:81694-81705`) — the 3×3
/// `TileFrame` walk over `resetFrame: true` with no start-up `destroyObject`,
/// the kills' events discarded (the growth/worldgen callers carry no loot
/// record for this entry: none of their contracts report the destroyed
/// objects).
///
/// Runtime callers (`!generating_or_loading_frame()`: `GrowSpike`,
/// `GrowCactus`, `GeneratePlanteraBulbOnAllMechsDefeated`,
/// [`square_tile_frame_gen_legacy_runtime`]) run the full C# tail — the nine
/// `TileFrame` visits plus the `TileFrameCosmetic` half of every non-important
/// cell (`WorldGen.cs:82889-82891`: the centre `genRand.Next(0, 3)` variant
/// roll on `rng` (`:83215-83218`), the frame recompute and generic neighbour
/// reframe, plus the `CheckTorch` arm `:86490-86494`) — via
/// [`crate::framing::reframe_tiles_area_with_rng`], the same tail as
/// [`square_tile_frame_record`] (A06-0003).
///
/// Worldgen callers ([`square_tile_frame_gen_worldgen`] /
/// [`square_tile_frame_gen_legacy`]) run under
/// `WorldGen.isGeneratingOrLoadingWorld`: the C# `generatingWorld` skips ONLY
/// `TileFrameCosmetic` (`:82889`), never `TileFrameImportant`'s `CheckTorch`
/// (`:86490-86494`), which the check walk supplies (the cosmetic tail is
/// skipped so worldgen RNG streams and frames stay untouched).
///
/// `rng` is the ACTIVE `genRand` stand-in for the calling context (the W4-g83
/// contract §2 threading): growth callers pass the same stream they handed
/// `update_world_*`, the temple passes pass `world.frame_rng` (the worldgen
/// genRand stand-in — their xorshift pass streams are a different generator,
/// recorded in ANALYSIS). Both the seaweed tip re-rolls and the runtime centre
/// variant roll draw it.
pub(crate) fn square_tile_frame_gen(world: &mut World, x: i32, y: i32, rng: &mut UnifiedRandom) {
    let mut destroy_object = false;
    let mut kill = TileKill::default();
    // C0627: the runtime tail's centre `genRand.Next(0, 3)` roll must be the
    // 5th visit's TileFrameCosmetic draw (`WorldGen.cs:81694-81705`,
    // `:83215-83218`), before the (0,1)/(1,*) checks consume the same
    // stream; the pre-roll wrapper draws it there and the trailing pass
    // frames from the stored variant (`reset = false`). The worldgen wrappers
    // skip the cosmetic tail entirely.
    let runtime = !generating_or_loading_frame();
    if runtime {
        square_tile_frame_pre_roll(
            world,
            x,
            y,
            &mut destroy_object,
            &mut kill,
            rng,
            &|_, _| false,
            true,
        );
    } else {
        square_tile_frame(
            world,
            x,
            y,
            &mut destroy_object,
            &mut kill,
            rng,
            &|_, _| false,
            true,
        );
    }
    // A06-0003 / `WorldGen.cs:81694-81705`, `:82889-82891`, `:83215-83218`:
    // only `generatingWorld` skips `TileFrameCosmetic`; at runtime the centre
    // `genRand.Next(0, 3)` roll, the generic neighbour reframe and the tail
    // `CheckTorch` kills run on the caller's `rng` stream, exactly like
    // [`square_tile_frame_record`]. CheckTorch itself is `TileFrameImportant`'s
    // (`:86490-86494`) and runs regardless of `generatingWorld` (the check
    // walk's arm covers the worldgen wrappers).
    if runtime {
        // C0626: incremental column-surface refresh instead of a full
        // O(height) scan per SquareTileFrame/KillTile.
        let _ = crate::framing::reframe_tiles_area_with_rng(world, x, y, 1, false, rng);
        refresh_column_surface_after_edit(world, x, y);
    }
}

/// [`square_tile_frame_gen`] with the caller's live `genRand` stream under
/// `WorldGen.isGeneratingOrLoadingWorld` (`GEN_OR_LOADING_DEPTH`) — for the
/// worldgen passes that post-date the legacy stand-in. The `Check*` arms read
/// the depth flag (e.g. `CheckCatTail`'s `isGeneratingOrLoadingWorld ||`
/// short-circuit, `WorldGen.cs:59444`/`:59448`).
pub(crate) fn square_tile_frame_gen_worldgen(
    world: &mut World,
    x: i32,
    y: i32,
    rng: &mut UnifiedRandom,
) {
    let _gen = enter_depth(&GEN_OR_LOADING_DEPTH, 64);
    square_tile_frame_gen(world, x, y, rng);
}

/// `WorldGen.SquareTileFrame(i, j)` with the default `resetFrame: true`
/// (`WorldGen.cs:81694-81705`) — the wiring devices' post-toggle wake
/// (`Wiring.cs:1009`, `:1045`, `:1641`-area, `:2385`-area): the 3×3
/// `TileFrame` walk whose `Check*` chain may pop the tile's object, the
/// produced drops handed to the app layer.
///
/// `rng` is the ACTIVE `genRand` (`Main.rand`) stream of the caller's context
/// (the W4-g83 contract 2 threading): growth callers pass the same stream
/// they handed `update_world_*` (`UpdateWorldGen`), edit callers the edit
/// stream (`UpdatePlayers`), net replays the bare stream. The seaweed tip
/// re-roll (`CheckUnderwaterPlant`) consumes it - never `world.frame_rng`,
/// which stays the variant-reset stream only.
pub fn square_tile_frame_default(
    world: &mut World,
    x: i32,
    y: i32,
    rng: &mut UnifiedRandom,
) -> Vec<ObjectDrop> {
    // A06-0032: drops-only facade; callers that need the nested `Check*` →
    // `KillTile` channels (`cell_kills`, `events`, `liquid_wakes`, ...) use
    // [`square_tile_frame_record`], which returns the whole `TileKill`.
    square_tile_frame_record(world, x, y, rng).object_drops
}

/// The `genRand` stand-in for a legacy call path that enters the W4-g83
/// threaded cascade without a live stream: a fresh `UnifiedRandom(world.seed)`
/// — the worldgen convention `temple`/`finish_seeds`/`micro_finish` already
/// use. Only the `CheckUnderwaterPlant` tip re-roll draws it, so a legacy
/// caller stays deterministic without touching `world.frame_rng` (ANALYSIS:
/// legacy-path stand-in).
pub(crate) fn legacy_gen_rng(world: &World) -> UnifiedRandom {
    UnifiedRandom::new(world.seed as i32)
}

/// [`kill_tile`] with the [`legacy_gen_rng`] stand-in — for call sites that
/// predate the W4-g83 stream threading.
pub fn kill_tile_legacy(world: &mut World, x: i32, y: i32, no_item: bool) -> Option<TileKill> {
    let mut rng = legacy_gen_rng(world);
    kill_tile(world, x, y, no_item, &mut rng)
}

/// [`square_tile_frame_gen`] with the [`legacy_gen_rng`] stand-in — the
/// worldgen-pass entry. Runs under `WorldGen.isGeneratingOrLoadingWorld`
/// (`GEN_OR_LOADING_DEPTH`), so `Check3x2`'s broken-488 repair and `Check3x3`'s
/// type-231 exception fire as in C#. Runtime callers that predate the stream
/// threading use [`square_tile_frame_gen_legacy_runtime`] instead.
pub(crate) fn square_tile_frame_gen_legacy(world: &mut World, x: i32, y: i32) {
    let _gen = enter_depth(&GEN_OR_LOADING_DEPTH, 64);
    let mut rng = legacy_gen_rng(world);
    square_tile_frame_gen(world, x, y, &mut rng);
}

/// Single-cell `WorldGen.TileFrame(i, j)` (`WorldGen.cs:82837-82897`) with the
/// [`legacy_gen_rng`] stand-in and the worldgen generating flag — for
/// worldgen-pass call sites whose C# calls the single-cell form (e.g.
/// `DungeonGlobalPlatforms.cs:168/181`), NOT the 3x3 `SquareTileFrame`.
pub(crate) fn tile_frame_gen_legacy(world: &mut World, x: i32, y: i32) {
    let _gen = enter_depth(&GEN_OR_LOADING_DEPTH, 64);
    let mut rng = legacy_gen_rng(world);
    let mut destroy_object = false;
    let mut kill = TileKill::default();
    tile_frame_single(world, x, y, &mut destroy_object, &mut kill, &mut rng);
}

/// [`square_tile_frame_gen_legacy`] WITHOUT the generating/loading flag — the
/// runtime callers (Plantera bulb creation, the minecart fail tick) where
/// `isGeneratingOrLoadingWorld` is false.
pub(crate) fn square_tile_frame_gen_legacy_runtime(world: &mut World, x: i32, y: i32) {
    let mut rng = legacy_gen_rng(world);
    square_tile_frame_gen(world, x, y, &mut rng);
}

/// [`square_tile_frame_default`] with the [`legacy_gen_rng`] stand-in.
pub fn square_tile_frame_default_legacy(world: &mut World, x: i32, y: i32) -> Vec<ObjectDrop> {
    let mut rng = legacy_gen_rng(world);
    square_tile_frame_default(world, x, y, &mut rng)
}

/// [`actuation_square_frame`] with the [`legacy_gen_rng`] stand-in.
pub fn actuation_square_frame_legacy(world: &mut World, x: i32, y: i32) -> Vec<ObjectDrop> {
    let mut rng = legacy_gen_rng(world);
    actuation_square_frame(world, x, y, &mut rng)
}

/// [`actuation_square_frame`] restricted to the C# `SquareTileFrame`'s 3×3
/// (`WorldGen.cs:81694-81705`, nine `TileFrame` calls): the same
/// `square_tile_frame` cascade, but the tail is [`super::after_edit_3x3`]
/// rather than the radius-2 superset — `paintCoatTile`'s 0/2 arms
/// (`WorldGen.cs:44591`/`:44606`) must not clear paint/invisible flags on
/// the ring the source never visits (a18-ptx1-2).
pub fn actuation_square_frame_3x3(
    world: &mut World,
    x: i32,
    y: i32,
    rng: &mut UnifiedRandom,
) -> Vec<ObjectDrop> {
    actuation_square_frame_3x3_record(world, x, y, rng).object_drops
}

/// A06-0032 — [`actuation_square_frame_3x3`] returning the WHOLE `TileKill`
/// record (`cell_kills`, check-level `events`, `liquid_wakes`, ... — the
/// nested `Check*` → `KillTile` channels `WorldGen.cs:64489-64492`/
/// `:82853-82856` spawns inline).
pub fn actuation_square_frame_3x3_record(
    world: &mut World,
    x: i32,
    y: i32,
    rng: &mut UnifiedRandom,
) -> TileKill {
    let mut destroy_object = false;
    let mut kill = TileKill {
        kind: world.tile(x, y).map(|t| t.kind).unwrap_or(0),
        ..Default::default()
    };
    square_tile_frame(world, x, y, &mut destroy_object, &mut kill, rng, &|_, _| false, false);
    // ED-06 / a18-e4-1: the 3x3 `SquareTileFrame` tail's `CheckTorch` removes
    // a support-less torch with a full `KillTile` (`WorldGen.cs:87772` ->
    // `KillTile_DropItems` `:64584`); its item must not be lost. Mirror
    // [`actuation_square_frame`]: the `TorchKill`s ride back as `ObjectDrop`s
    // (the app resolves `registry::object_drop(4, frame_y / 22)` -> the style
    // torch).
    for tk in after_edit_3x3_refresh(world, x, y, false) {
        kill.object_drops.push(ObjectDrop { prefix: None,
            tile_kind: tk.kind,
            x: tk.x,
            y: tk.y,
            item: None,
            style: i32::from(tk.frame_y) / 22,
        });
    }
    kill
}

/// [`actuation_square_frame_3x3`] with the [`legacy_gen_rng`] stand-in.
pub fn actuation_square_frame_3x3_legacy(world: &mut World, x: i32, y: i32) -> Vec<ObjectDrop> {
    let mut rng = legacy_gen_rng(world);
    actuation_square_frame_3x3(world, x, y, &mut rng)
}

/// The same `SquareTileFrame` walk, returning the WHOLE kill record - the
/// `Liquid.DelWater` tail's reframe arms (`Liquid.cs:1544`/`:1553`/`:1592`)
/// need the cascade's pots/herbs/piles too, not just the object drops
/// (W4-g46's seam, adopted by the g47 keep-one - research/69 row 1: the
/// g47 `square_tile_frame_default` call discarded the loot). The `rng`
/// threading is W4-g83 contract 2 (the liquid tick passes its UpdateLiquid
/// stream; the DelWater tail rides the same pass).
pub fn square_tile_frame_record(
    world: &mut World,
    x: i32,
    y: i32,
    rng: &mut UnifiedRandom,
) -> TileKill {
    let mut destroy_object = false;
    let mut kill = TileKill {
        kind: world.tile(x, y).map(|t| t.kind).unwrap_or(0),
        ..Default::default()
    };
    square_tile_frame_pre_roll(
        world,
        x,
        y,
        &mut destroy_object,
        &mut kill,
        rng,
        &|_, _| false,
        true,
    );
    // ED-06: the `SquareTileFrame` tail's `CheckTorch` removes a
    // support-less torch with a full `KillTile`; its `KillTile_DropItems`
    // item must not be lost, so the removed cells ride `cell_kills` (the
    // `kill_tile_cascading` fold, a18-e4-1). The generic 3x3 reframe's centre
    // reset roll (`TileFrameCosmetic` `genRand.Next(0, 3)`, `:83217`) draws the
    // caller's `genRand` stream `rng`, never `world.frame_rng` (c3285); C0627
    // pre-rolls it at the centre visit inside `square_tile_frame_ordered`, so
    // the trailing pass runs with `reset = false` (no second draw).
    let reframed = crate::framing::reframe_tiles_area_with_rng(world, x, y, 1, false, rng);
    // C0626: incremental column-surface refresh (no full-column scan).
    refresh_column_surface_after_edit(world, x, y);
    for tk in reframed {
        kill.cell_kills.push(CellKillEvent {
            x: tk.x,
            y: tk.y,
            kind: tk.kind,
            frame_x: tk.frame_x,
            frame_y: tk.frame_y,
        });
    }
    kill
}

/// Single-cell `WorldGen.TileFrame(i, j)` (`WorldGen.cs:82837-82897`,
/// `resetFrame: false`, `noBreak: false`) returning the kill record: the
/// `FramesOnKillWall` tail of `WorldGen.KillWall` (`:61001-61004`). Unlike
/// [`square_tile_frame_record`] it walks ONLY the cell (no 3x3 ring, no
/// centre variant re-roll, no `after_edit_3x3` area tail) and draws nothing
/// from `world.frame_rng`; `rng` is the caller's active `genRand` stream.
pub(crate) fn tile_frame_single_record(
    world: &mut World,
    x: i32,
    y: i32,
    rng: &mut UnifiedRandom,
) -> TileKill {
    let mut destroy_object = false;
    let mut kill = TileKill {
        kind: world.tile(x, y).map(|t| t.kind).unwrap_or(0),
        ..Default::default()
    };
    tile_frame_single(world, x, y, &mut destroy_object, &mut kill, rng);
    kill
}

/// `WorldGen.SquareTileFrame(i, j, resetFrame)` (`WorldGen.cs:81694-81705`) with
/// the per-cell `TileFrame` hook called at the C# `Liquid.AddWater` point
/// (`WorldGen.cs:82853-82856`): `hook(world, rng, cx, cy)` runs after the
/// inactive-cell cleanup and BEFORE the active-cell framing of each of the
/// nine visits in column-major order (`SQUARE_FRAME_ORDER`) — the bucket arm's
/// per-cell liquid wake (audit 4 c24912-c24916). Returns the `Check*` kills'
/// `ObjectDrop`s, plus the tail `CheckTorch` drops for `reset_frame == false`
/// (the same shape as [`actuation_square_frame`] / [`square_tile_frame_default`]).
pub fn square_tile_frame_with_hook(
    world: &mut World,
    x: i32,
    y: i32,
    rng: &mut UnifiedRandom,
    reset_frame: bool,
    hook: &mut dyn FnMut(&mut World, &mut UnifiedRandom, i32, i32),
) -> Vec<ObjectDrop> {
    square_tile_frame_with_hook_record(world, x, y, rng, reset_frame, hook).object_drops
}

/// A06-0032 — [`square_tile_frame_with_hook`] returning the WHOLE `TileKill`
/// record (the nested `Check*` → `KillTile` channels: `cell_kills`, `events`,
/// `liquid_wakes`, ...).
pub fn square_tile_frame_with_hook_record(
    world: &mut World,
    x: i32,
    y: i32,
    rng: &mut UnifiedRandom,
    reset_frame: bool,
    hook: &mut dyn FnMut(&mut World, &mut UnifiedRandom, i32, i32),
) -> TileKill {
    let mut destroy_object = false;
    let mut kill = TileKill {
        kind: world.tile(x, y).map(|t| t.kind).unwrap_or(0),
        ..Default::default()
    };
    square_tile_frame_ordered(
        world,
        x,
        y,
        &mut destroy_object,
        &mut kill,
        rng,
        &|_, _| false,
        reset_frame,
        false,
        false,
        Some(hook),
    );
    if reset_frame {
        for tk in after_edit_3x3_refresh(world, x, y, true) {
            kill.cell_kills.push(CellKillEvent {
                x: tk.x,
                y: tk.y,
                kind: tk.kind,
                frame_x: tk.frame_x,
                frame_y: tk.frame_y,
            });
        }
    } else {
        for tk in after_edit_3x3_refresh(world, x, y, false) {
            kill.object_drops.push(ObjectDrop { prefix: None,
                tile_kind: tk.kind,
                x: tk.x,
                y: tk.y,
                item: None,
                style: i32::from(tk.frame_y) / 22,
            });
        }
    }
    kill
}

/// The body of `KillTile` plus the shared `WorldGen.destroyObject` flag
/// (:4140). The guarded checks re-entered through the cascade's own `KillTile`
/// calls early-return while the flag is set; the unguarded `CheckAlch`,
/// `CheckOnTable1x1` and `CheckPile`-1x1 run and kill straight through it —
/// exactly like the C# static.
fn kill_tile_cascading(
    world: &mut World,
    x: i32,
    y: i32,
    no_item: bool,
    destroy_object: &mut bool,
    rng: &mut UnifiedRandom,
    chest_holds_items: &dyn Fn(i32, i32) -> bool,
    mut hook: Option<&mut dyn FnMut(&World, &mut UnifiedRandom, i32, i32, &Tile)>,
) -> Option<TileKill> {
    // :64147-64150 (bounds) and :64157-64160 (inactive) — `remove_tile`
    // covers both; the cell keeps its wall and liquid (:64514-64550 clear
    // everything but wall/liquid state on the C# side). The pre-clear tile
    // is captured for the arms that read its frames (the TE anchors) and
    // for the 470/475 survival gate.
    let head = *world.tile(x, y)?;
    if !head.active() {
        return None;
    }
    let kind = head.kind;
    // `:64165-64173` — `CheckTileBreakability` gates EVERY `KillTile` (the
    // nested 57/481 cascade calls included): `2` is the silent refusal,
    // `1` turns the hit into the fail tick (`fail = true`, handled after the
    // 470/475 survival gate below, `:64338-64365`).
    let breakability = check_tile_breakability(world, x, y);
    if breakability == 2 {
        return None;
    }
    // A06-0075 / `WorldGen.cs:64174-64177` — `if (isGeneratingOrLoadingWorld)
    // noItem = true;`: every kill inside a worldgen pass or the load settle
    // records no cell drop (and skips the SpotProtected refusal below).
    let no_item = no_item || generating_or_loading_frame();
    // `:64178-64183` — the `FixExploitManEaters.SpotProtected(i, j)` guard:
    // an aiStyle-13 anchor tile the current tick registered (`NPC.cs:22760`)
    // returns here, before the mannequin/TE arms, the fail arm, the dust
    // loop, the sounds and the drops. `!effectOnly && !stopDrops` folds
    // (this entry is the full kill; `kill_tile_effect_only` stays
    // unguarded), and `!noItem &&` is kept.
    if !no_item && !stop_drops() && spot_protected(x, y) {
        return None;
    }
    // `:64190-64233` - the armour mannequin/womannequin stored piece. The
    // C# arm runs before the TE arms and does NOT return (the tile still
    // breaks); the item id is resolved app-side from the armour slot.
    let mannequin = mannequin_drop_event(world, &head, x, y);
    // `:64233-64282` - the old weapons rack 334: drop the stored weapon and
    // reset the rack's frameX pair before the hit cell clears.
    let weapons_rack = weapons_rack_334_break(world, &head, x, y);
    // `KillTile`'s storing-TE arms (`WorldGen.cs:64284-64319`): an item
    // frame 395, dead-cells jar 698, weapons rack 471 or food platter 520
    // whose entity holds a real stack drops the item (`DropItem`), empties
    // the slot and RETURNS — the tile and the entity stay. The C# also pokes
    // `Player.InterruptItemUsageIfOverTile` (`:64289`); the port keeps no
    // "using an item over this tile" state (the use path re-reads its target
    // every tick), so the poke has no counterpart here. The drop rides
    // `object_drops`, and `survived` tells the app the cell stands.
    if let Some(drop) = te_item_break(world, &head, x, y) {
        return Some(TileKill {
            kind,
            survived: true,
            survived_before_dust: true,
            object_drops: vec![drop],
            ..Default::default()
        });
    }
    // `:64324-64327` — ONLY the display doll (470) and hat rack (475) survive
    // a DIRECT break here, before the dust loop:
    // `CheckTileBreakability2_ShouldTileSurvive` (`:63096-63137`, the two TEs
    // `TEDisplayDoll.IsBreakable` `:879-892` / `TEHatRack.IsBreakable`
    // `:414-424`). A stocked chest (21/467) or dresser (88) returns LATER at
    // `:64481-64483` (see the second gate after the 57/481 chains).
    if matches!(kind, 470 | 475)
        && should_tile_survive(world, &head, x, y, kind, chest_holds_items)
    {
        return Some(TileKill {
            kind,
            survived: true,
            survived_before_dust: true,
            ..Default::default()
        });
    }
    // `:64338-64365` — the `fail` branch (`CheckTileBreakability == 1`, or a
    // caller's `fail: true`): the hit cell is NOT removed. The grass/moss
    // kinds convert in place (2/23/109/199/477/492 → 0, 633 → 57,
    // 60/661/662/70 → 59, moss → 1, moss brick → 38), then
    // `SquareTileFrame(i, j)` runs and the hit returns. The C# `ShakeTree`
    // arm (`:64340-64343`, `IsShakeable` types) is unreachable through this
    // gate: the only `num == 1` kinds are the locked door 10 and the boulders
    // (`:63038-63048`), none of them shakeable.
    if breakability == 1 {
        let converted = if matches!(kind, 2 | 23 | 109 | 199 | 477 | 492) {
            0
        } else if kind == 633 {
            57
        } else if matches!(kind, 60 | 661 | 662 | 70) {
            59
        } else if td::TILE_MOSS.has(kind) {
            1
        } else if td::SET_TILE_MOSS_BRICK.has(kind) {
            38
        } else {
            kind
        };
        if converted != kind {
            if let Some(t) = world.tile_mut(x, y) {
                t.kind = converted;
            }
            touch(world, x, y);
        }
        let mut kill = TileKill {
            kind,
            survived: true,
            // 470/475 return before the dust (`ShouldTileSurvive | fail`).
            survived_before_dust: matches!(kind, 470 | 475),
            ..Default::default()
        };
        if let Some(m) = mannequin {
            kill.mannequin_drops.push(m);
        }
        if let Some(drop) = weapons_rack {
            kill.object_drops.push(drop);
        }
        // `:64364` — `SquareTileFrame(i, j)` (3×3, `resetFrame: true`).
        square_tile_frame(world, x, y, destroy_object, &mut kill, rng, chest_holds_items, true);
        for tk in after_edit_3x3_refresh(world, x, y, true) {
            kill.cell_kills.push(CellKillEvent {
                x: tk.x,
                y: tk.y,
                kind: tk.kind,
                frame_x: tk.frame_x,
                frame_y: tk.frame_y,
            });
        }
        return Some(kill);
    }
    // The tree drop record is read BEFORE the cell is cleared: the C# drops
    // the wood while the tile is still active (`KillTile_DropItems` at
    // :64492 runs before the clear at :64514), and `GetTreeBottom` walks the
    // still-standing trunk column.
    let tree_drop = if no_item || stop_drops() {
        None
    } else {
        tree_drop_record(world, x, y)
    };
    // W4-d16 residual 9 — the leashed-anchor tile-entity teardown
    // (`WorldGen.cs:64322-64325` `DropItemForTileBreak` + `:64502-64509`
    // `TEKiteAnchor.Kill`/`TECritterAnchor.Kill`): a broken 723/724 anchor
    // drops its stored item and removes the entity. The port folds the
    // pre-clear drop and the post-`KillTile_DropItems` entity kill into one
    // `anchor_teardown` call at the cell clear below. The drop rides
    // `object_drops`; the despawn is M7-TE-2 (documented).
    // `:64367-64417` — the goodWorld thorn (57) spread runs BEFORE the hit
    // cell is cleared (`:64514`): the nested `KillTile(num13, num14)` still
    // sees the SOURCE cell active, so the nested kill's own 57 arm draws
    // `genRand.Next(2)` again for that neighbour — the C# order consumes at
    // least two draws per spread step (the B3-5 witness pins the two-draw
    // seed case). The record is built first so the nested folds have a sink.
    let mut kill = TileKill {
        kind,
        hit_cells: vec![(x, y, head)],
        ..Default::default()
    };
    // `:63860` — the C# `noItem` gate suppresses only THIS cell's
    // `KillTile_DropItems`; record it so the app's edit-kill resolver (which
    // replays the top-level cell drop from `hit_cells`, c24271) keeps it.
    if no_item {
        kill.suppress_cell_drop = true;
    }
    // `:64178`/`:64489` — the global `WorldGen.stopDrops` suppresses the
    // hit-cell sound and every `KillTile_DropItems`/`DropBait` in this body.
    if stop_drops() {
        kill.stop_drops = true;
        kill.suppress_cell_drop = true;
    }
    if let Some(event) = tree_drop {
        kill.tree_events.push(event);
    }
    if let Some(m) = mannequin {
        kill.mannequin_drops.push(m);
    }
    if let Some(drop) = weapons_rack {
        kill.object_drops.push(drop);
    }
    let good_world = world
        .seeds
        .contains(crate::seeds::SeedFlags::FOR_THE_WORTHY);
    // `:64367-64417` - the goodWorld thorn (57) spread: 8 neighbours, each
    // consuming `genRand.Next(2)` only when the neighbour is active; a
    // qualifying thorn without solid ground dies (`noItem: true`) and throws
    // a debris projectile type 40.
    if kind == 57 && good_world && !net_client_kill() {
        for (dx, dy) in [
            (-1, 0),
            (1, 0),
            (0, -1),
            (0, 1),
            (-1, -1),
            (1, -1),
            (-1, 1),
            (1, 1),
        ] {
            let (nx, ny) = (x + dx, y + dy);
            let Some(neighbour) = world.tile(nx, ny).copied() else {
                continue;
            };
            if !neighbour.active() {
                continue;
            }
            // The C# short-circuit: the draw happens for any ACTIVE
            // neighbour, before the type/solid gates.
            if rng.next_range(0, 2) == 0
                && neighbour.kind == 57
                && !solid_tile(world, nx, ny + 1)
            {
                if let Some(inner) = kill_tile_cascading(
                    world,
                    nx,
                    ny,
                    true,
                    destroy_object,
                    rng,
                    chest_holds_items,
                    None,
                ) {
                    merge_cascade_record(&mut kill, inner);
                }
                kill.brick_debris.push((nx, ny, 40));
            }
        }
    }
    // `:64418-64480` — the cracked dungeon bricks 481-483 chain runs BEFORE
    // the hit cell's clear (`:64514`), exactly like the C#: a triggered
    // neighbour deactivates the SOURCE cell first (`:64460`
    // `tile.active(false)`) while keeping its kind/frames until the clear.
    // `num15 = 6` (halved to 3 for the above arm), the draw only for an
    // active neighbour, then the 481-483 range gate. The hit cell's own
    // debris projectile is `type - 481 + 736`.
    let mut source_deactivated = false;
    // Reborrow the observer once for the whole loop body: calling `hook` (or
    // recursing with it) through a `&mut` created inside the loop trips the
    // borrowck loop-back-edge rule. The no-op closure keeps the reference
    // non-optional for the duration of the chain.
    let mut hook_noop = |_: &World, _: &mut UnifiedRandom, _: i32, _: i32, _: &Tile| {};
    let mut hook_ref: &mut dyn FnMut(&World, &mut UnifiedRandom, i32, i32, &Tile) =
        match hook.as_mut() {
            Some(h) => &mut **h,
            None => &mut hook_noop,
        };
    if !net_client_kill() && (481..=483).contains(&kind) {
        for (idx, (dx, dy)) in [
            (-1, 0),
            (1, 0),
            (0, -1),
            (0, 1),
            (-1, -1),
            (1, -1),
            (-1, 1),
            (1, 1),
        ]
        .into_iter()
        .enumerate()
        {
            let (nx, ny) = (x + dx, y + dy);
            let Some(neighbour) = world.tile(nx, ny).copied() else {
                continue;
            };
            if !neighbour.active() {
                continue;
            }
            let max_value = if idx == 2 { 3 } else { 6 };
            if rng.next_range(0, max_value) == 0 && (481..=483).contains(&neighbour.kind) {
                // `:64460` — only the SOURCE is deactivated before the nested
                // `KillTile`; its kind/frames stay until the clear below
                // (`:64514-64518`/`:64546`).
                if let Some(t) = world.tile_mut(x, y) {
                    t.flags &= !FLAG_ACTIVE;
                }
                touch(world, x, y);
                source_deactivated = true;
                // Nested `KillTile(nx, ny)` entry (`:64165-64173`): a `2`
                // breakability refusal returns before its sound/dust/chain.
                if check_tile_breakability(world, nx, ny) == 2 {
                    continue;
                }
                // Observer at the child's `KillTile` entry position:
                // `KillTile_PlaySounds` + the child's dust loop run here,
                // before the child's own chain rolls (the C# order).
                hook_ref(&*world, &mut *rng, nx, ny, &neighbour);
                if let Some(inner) = kill_tile_cascading(
                    world,
                    nx,
                    ny,
                    true,
                    destroy_object,
                    rng,
                    chest_holds_items,
                    Some(&mut *hook_ref),
                ) {
                    merge_cascade_record(&mut kill, inner);
                }
            }
        }
        kill.brick_debris.push((x, y, kind - 481 + 736));
    }
    // `:64481-64483` — the second `CheckTileBreakability2_ShouldTileSurvive`
    // gate: a stocked chest (21/467) or dresser (88) survives AFTER the dust
    // loop (and the no-op AttemptFossilShattering for these kinds) and the
    // 57/481 chains, but BEFORE the clear and drops. Unlike the 470/475 early
    // return the hit cell is recorded (`hit_cells`) so the app's resolver
    // still plays the break's sound/dust for direct `KillTile` calls. C1073.
    if should_tile_survive(world, &head, x, y, kind, chest_holds_items) {
        kill.survived = true;
        kill.survived_before_dust = matches!(kind, 470 | 475);
        return Some(kill);
    }
    // `:64580` — `KillTile_DropItems` skips the source drop when
    // `getGoodWorld` and the source tile is inactive: the `:64460`
    // deactivation suppresses THIS cell's drop under For the Worthy only.
    if source_deactivated && good_world {
        kill.suppress_cell_drop = true;
    }
    // `:64514-64519` — the C# clears the hit cell AFTER both chains. A nested
    // 57/481 kill may already have cleared this cell; the records above still
    // stand, so a missing tile is not an error. When the 481 chain
    // deactivated the source (`:64460`) the clear still runs: `remove_tile`
    // refuses an inactive cell, so call the clear directly while the source
    // still carries its kind/frames.
    let cleared = if source_deactivated
        && world
            .tile(x, y)
            .is_some_and(|t| !t.active() && t.kind == kind)
    {
        clear_tile_cell(world, x, y)
    } else {
        remove_tile(world, x, y)
    };
    if let Some(k) = cleared {
        kill.kind = k;
        if let Some(drop) = anchor_teardown(
            world,
            x,
            y,
            k,
            &head,
            &mut kill,
            destroy_object,
            rng,
            chest_holds_items,
        ) {
            kill.object_drops.push(drop);
        }
    }
    // `:64485-64488` - a cobweb (51) in front of a dungeon wall (62) drops
    // its item in only one of four breaks (`genRand.Next(4) != 0` sets the
    // local `noItem`).
    if kind == 51 && head.wall == 62 && rng.next_range(0, 4) != 0 {
        kill.suppress_cell_drop = true;
    }
    // A06-0001 / `:64520` — `if (Main.netMode != 1)`: a client skips the whole
    // liquid arm including its `Next(2)` draws.
    // `:64520-64536` - Hellstone (58) below the underworld layer leaves lava;
    // Crispy Honey (230) does the same on a goodWorld half the time.
    if !net_client_kill() {
        if kind == 58 && y > world.height as i32 - 200 {
            if let Some(t) = world.tile_mut(x, y) {
                t.liquid = 128;
                t.set_liquid_kind(LiquidKind::Lava);
            }
        } else if kind == 230 && good_world && rng.next_range(0, 2) == 0 {
            if let Some(t) = world.tile_mut(x, y) {
                t.liquid = 128;
                t.set_liquid_kind(LiquidKind::Lava);
            }
        } else if kind != 0
            && (kind as usize) < crate::tiledata::TILE_COUNT
            && (kind == 147 || kind == 224 || td::SET_ICES.has(kind))
            && good_world
            && world.seeds.contains(crate::seeds::SeedFlags::REMIX)
            && !world.seeds.contains(crate::seeds::SeedFlags::DRUNK)
            && rng.next_range(0, 2) == 0
        {
            // `:64532-64536` - the goodWorld remix ice melt leaves a half water
            // cell.
            if let Some(t) = world.tile_mut(x, y) {
                t.liquid = 64;
                t.set_liquid_kind(LiquidKind::Water);
            }
        }
    }
    // B3-419 - `WorldGen.cs:64538-64541`: a broken logic lamp (419) pokes
    // its gate at `(i, j + 1)` BEFORE the type is cleared. The poke itself
    // is app-side (the wiring pool lives there); the record carries it.
    if kind == 419 {
        kill.poke_gates.push((x, y + 1));
    } else if td::SET_TRUNCATES_WALLS.has(kind) {
        // `:64542-64545` — `else if (TileID.Sets.TruncatesWalls[tile.type])
        // SquareWallFrame(i, j);` on Glass 54 / Confetti 328 / SnowFallBlock
        // 459 / WaterBlock 748. `SquareWallFrame` (`:81707-81718`) is nine
        // `Framing.WallFrame` calls, i.e. the radius-1 wall pass with the
        // centre reset roll (`resetFrame: true` default). A06-0006 /
        // `Framing.cs:390`: the reset roll rides the active `genRand` stream,
        // not `world.frame_rng`.
        let _ = crate::framing::reframe_walls_area_with_rng(world, x, y, 1, true, rng);
    }
    square_tile_frame(world, x, y, destroy_object, &mut kill, rng, chest_holds_items, true);

    // The reframing half of the C# `TileFrame` calls: neighbours re-derive
    // their frames; `frame_important` kinds keep theirs and unsupported
    // torches fall (`reframe_area` = the non-object arm of `TileFrame`).
    // ED-06: the removed torches are recorded so the app spawns their
    // `KillTile_DropItems` item instead of silently losing it.
    for tk in after_edit_3x3_refresh(world, x, y, true) {
        kill.cell_kills.push(CellKillEvent {
            x: tk.x,
            y: tk.y,
            kind: tk.kind,
            frame_x: tk.frame_x,
            frame_y: tk.frame_y,
        });
    }
    Some(kill)
}

/// Fold a nested `kill_tile_cascading` record into the outer one (the 57/481
/// chain's recursive `KillTile` calls).
pub(crate) fn merge_cascade_record(kill: &mut TileKill, inner: TileKill) {
    kill.object_drops.extend(inner.object_drops);
    kill.events.extend(inner.events);
    kill.herb_events.extend(inner.herb_events);
    kill.pile_events.extend(inner.pile_events);
    kill.pigronata_events.extend(inner.pigronata_events);
    kill.tree_events.extend(inner.tree_events);
    kill.bulb_summons.extend(inner.bulb_summons);
    kill.brick_debris.extend(inner.brick_debris);
    kill.mannequin_drops.extend(inner.mannequin_drops);
    kill.check_sounds.extend(inner.check_sounds);
    kill.check_cues.extend(inner.check_cues);
    kill.poke_gates.extend(inner.poke_gates);
    kill.sensor_pulses.extend(inner.sensor_pulses);
    kill.cell_kills.extend(inner.cell_kills);
    kill.ghost_summons.extend(inner.ghost_summons);
    kill.super_npc_spawns.extend(inner.super_npc_spawns);
    kill.super_projectile_spawns.extend(inner.super_projectile_spawns);
    kill.boulder_projectiles.extend(inner.boulder_projectiles);
    kill.hit_cells.extend(inner.hit_cells);
    kill.liquid_wakes.extend(inner.liquid_wakes);
    kill.stop_drops |= inner.stop_drops;
}

/// The `KillTile` TE item arms' anchor decode (`WorldGen.cs:64284-64319`):
/// the tile entity's position from the hit cell's frames.
fn te_break_origin(kind: u16, x: i32, y: i32, frame_x: i16, frame_y: i16) -> Option<(i32, i32, TeKind)> {
    let (dx, dy, te) = match kind {
        // `i - frameX % 36 / 18`, `j - frameY % 36 / 18` (`TEItemFrame`).
        395 => (
            i32::from(frame_x) % 36 / 18,
            i32::from(frame_y) % 36 / 18,
            TeKind::ItemFrame,
        ),
        // `i - frameX % 18 / 18`, `j - frameY % 32 / 18` (the jar).
        698 => (
            i32::from(frame_x) % 18 / 18,
            i32::from(frame_y) % 32 / 18,
            TeKind::DeadCellsDisplayJar,
        ),
        // `i - frameX % 54 / 18`, `j - frameY % 54 / 18` (`TEWeaponsRack`).
        471 => (
            i32::from(frame_x) % 54 / 18,
            i32::from(frame_y) % 54 / 18,
            TeKind::WeaponsRack,
        ),
        // `TryGetAt<TEFoodPlatter>(i, j)` — the 1x1 platter.
        520 => (0, 0, TeKind::FoodPlatter),
        // `Framing_CheckTile`: `frameX / 18 % 2` / `frameY / 18 % 3`.
        470 => (
            i32::from(frame_x) / 18 % 2,
            i32::from(frame_y) / 18 % 3,
            TeKind::DisplayDoll,
        ),
        // `Framing_CheckTile`: `frameX / 18 % 3` / `frameY / 18 % 4`.
        475 => (
            i32::from(frame_x) / 18 % 3,
            i32::from(frame_y) / 18 % 4,
            TeKind::HatRack,
        ),
        _ => return None,
    };
    Some((x - dx, y - dy, te))
}

/// The `:64284-64319` arm: an item-holding frame/rack/platter/jar drops its
/// stored item and CLEARS THE SLOT (`this.item = new Item()`,
/// `TEItemFrame.cs:57-66` / `TEFoodPlatter.cs:58-67` /
/// `TEWeaponsRack.cs:126-133` / `TEDeadCellsDisplayJar.cs:55-67`) — the
/// entity itself stays, so the emptied frame accepts its next item
/// (`host_try_placing` requires the live entity). The caller returns without
/// breaking the tile; the C# `InterruptItemUsageIfOverTile` poke has no port
/// (see the call site), and nothing here is a world drop beyond the item.
fn te_item_break(world: &mut World, head: &Tile, x: i32, y: i32) -> Option<ObjectDrop> {
    let (ox, oy, te) = te_break_origin(head.kind, x, y, head.frame_x, head.frame_y)?;
    let entity = world.tile_entities.get_at_mut(ox as i16, oy as i16)?;
    // `TryGetAt<T>` requires the type match; a stale other-kind entity must
    // not be dropped or cleared.
    if entity.kind != te {
        return None;
    }
    let item = match &entity.data {
        TeData::Item(Some(item)) if !item.is_air() => *item,
        _ => return None,
    };
    // `DropItem()`'s tail: the slot is emptied, the entity survives.
    entity.data = TeData::Item(None);
    Some(ObjectDrop {
        style: 0, tile_kind: head.kind,
        x: ox,
        y: oy,
        item: Some(i32::from(item.kind)),
        prefix: Some(i32::from(item.prefix)),
    })
}

/// `KillTile`'s old weapons rack 334 arm (`WorldGen.cs:64233-64282`): the
/// stored weapon is encoded in the rack's `frameX` (`5000*style + 100 +
/// itemType`, with the prefix in the second cell's `frameX`, `Player.cs:54842-
/// 54850`). When the anchor cell carries `frameX >= 5000`, the item id is
/// `frameX % 5000 - 100` and the rack's two-cell `frameX` pair is reset to its
/// empty column (`(n-1)*18` / `+18`). The C# passes the prefix (the second
/// cell's `frameX - 10000`/`- 25000`, `:64263-64264`) to `Item.NewItem`;
/// [`ObjectDrop::prefix`] carries it. Returns `None` for an empty rack (the
/// frames are untouched).
fn weapons_rack_334_break(world: &mut World, head: &Tile, x: i32, y: i32) -> Option<ObjectDrop> {
    if head.kind != 334 {
        return None;
    }
    // `:64235-64258` — the hit cell's column (`num8 %= 54`) redirects to the
    // rack's left anchor cell; the style blocks (`>= 5000`) fold to the column
    // of the rack body (`(n-1)*18`).
    let mut origin_x = x;
    let hit_frame_x = i32::from(head.frame_x);
    let mut num8 = hit_frame_x;
    let mut num9 = 0;
    while num8 >= 5000 {
        num8 -= 5000;
        num9 += 1;
    }
    if num9 != 0 {
        num8 = (num9 - 1) * 18;
    }
    num8 %= 54;
    let mut anchor_frame_x = hit_frame_x;
    if num8 == 18 {
        anchor_frame_x = i32::from(world.tile(x - 1, y)?.frame_x);
        origin_x -= 1;
    }
    if num8 == 36 {
        anchor_frame_x = i32::from(world.tile(x - 2, y)?.frame_x);
        origin_x -= 2;
    }
    if anchor_frame_x < 5000 {
        return None;
    }
    // `:64259-64268` — the stored item id and the drop rect `(i*16, j*16,
    // 16, 16)` at the HIT cell.
    let item = anchor_frame_x % 5000 - 100;
    // `:64263-64264` — the stored prefix rides the second rack cell's frameX.
    let next_frame_x = world
        .tile(origin_x + 1, y)
        .map_or(0, |t| i32::from(t.frame_x));
    let prefix = if next_frame_x < 25000 {
        next_frame_x - 10000
    } else {
        next_frame_x - 25000
    };
    // `:64269-64281` — strip the style blocks off the anchor frame and write
    // the empty two-cell pair (`(n-1)*18`, `+18`).
    let mut new_frame = anchor_frame_x;
    let mut num11 = 0;
    while new_frame >= 5000 {
        new_frame -= 5000;
        num11 += 1;
    }
    if num11 != 0 {
        new_frame = (num11 - 1) * 18;
    }
    if let Some(t) = world.tile_mut(origin_x, y) {
        t.frame_x = new_frame as i16;
    }
    if let Some(t) = world.tile_mut(origin_x + 1, y) {
        t.frame_x = (new_frame + 18) as i16;
    }
    Some(ObjectDrop {
        style: 0,
        tile_kind: 334,
        x,
        y,
        item: Some(item),
        prefix: Some(prefix),
    })
}

/// `CheckTileBreakability2_ShouldTileSurvive` (`WorldGen.cs:63096-63137`): a
/// direct break of a stocked basic chest (21/467), a stocked dresser (88), a
/// display doll (470) or a hat rack (475) refuses — the cell keeps standing.
/// `Main.netMode == 1` returns false up front (`:63094-63097`): a client's
/// local `KillTile` never refuses the break, the server decides (A06-0001).
fn should_tile_survive(
    world: &World,
    head: &Tile,
    x: i32,
    y: i32,
    kind: u16,
    chest_holds_items: &dyn Fn(i32, i32) -> bool,
) -> bool {
    // A06-0001 / `WorldGen.cs:63094-63097` — `if (Main.netMode == 1) return false;`.
    if net_client_kill() {
        return false;
    }
    // `:62498-62510` — `TileID.Sets.BasicChest`: the 2x2 anchor is
    // (`frameX / 18` reduced mod 2, `frameY / 18` up).
    if td::SET_BASIC_CHEST.has(kind) {
        let ax = x - i32::from(head.frame_x) / 18 % 2;
        let ay = y - i32::from(head.frame_y) / 18;
        if chest_holds_items(ax, ay) || world.stocked_chests.contains(&(ax, ay)) {
            return true;
        }
    }
    // `:62511-62518` — the 3-wide dresser (88): `frameX / 18 % 3`.
    if kind == 88 {
        let ax = x - i32::from(head.frame_x) / 18 % 3;
        let ay = y - i32::from(head.frame_y) / 18;
        if chest_holds_items(ax, ay) || world.stocked_chests.contains(&(ax, ay)) {
            return true;
        }
    }
    // `:63092-63137` — 470/475: `!IsBreakable` = holds any real item.
    if kind != 470 && kind != 475 {
        return false;
    }
    let Some((ox, oy, te)) = te_break_origin(kind, x, y, head.frame_x, head.frame_y) else {
        return false;
    };
    let Some(entity) = world.tile_entities.get_at(ox as i16, oy as i16) else {
        return false;
    };
    if entity.kind != te {
        return false;
    }
    match &entity.data {
        TeData::DisplayDoll {
            equip, dye, misc, ..
        } => equip
            .iter()
            .chain(dye.iter())
            .chain(std::iter::once(misc))
            .any(|slot| slot.is_some_and(|item| !item.is_air())),
        TeData::HatRack(items, dyes) => items
            .iter()
            .chain(dyes.iter())
            .any(|slot| slot.is_some_and(|item| !item.is_air())),
        _ => false,
    }
}

/// `CheckTileBreakability2_ShouldTileSurvive`'s 470/475 arm (`WorldGen.cs:
/// 63092-63137`): a display doll (470) or hat rack (475) that still holds any
/// item survives a direct break. Exposed so the app's `KillTile` seam can
/// evaluate the gate BEFORE the dust loop (`WorldGen.cs:64324-64327`).
pub fn tile_470_475_survives(world: &World, x: i32, y: i32) -> bool {
    let Some(head) = world.tile(x, y) else {
        return false;
    };
    if !head.active() || (head.kind != 470 && head.kind != 475) {
        return false;
    }
    should_tile_survive(world, head, x, y, head.kind, &|_, _| false)
}

/// `CheckTileBreakability2_ShouldTileSurvive` (`WorldGen.cs:63092-63137`) for
/// the gen-time `KillTile` tail (A06-0118): same gate as
/// [`tile_470_475_survives`], also covering the stocked 21/467/88 chests.
pub(crate) fn tile_survives_break(world: &World, x: i32, y: i32) -> bool {
    let Some(head) = world.tile(x, y) else {
        return false;
    };
    if !head.active() {
        return false;
    }
    should_tile_survive(world, head, x, y, head.kind, &|_, _| false)
}

/// `KillTile`'s 128/269 armour mannequin arm (`WorldGen.cs:64189-64232`):
/// consume the stored armour piece's record before the dust/cascade so the app
/// can spawn its `Item.NewItem` at the C# position (right after the sound).
pub fn take_mannequin_drop(
    world: &mut World,
    x: i32,
    y: i32,
) -> Option<MannequinDropEvent> {
    let head = *world.tile(x, y)?;
    if !head.active() {
        return None;
    }
    mannequin_drop_event(world, &head, x, y)
}

/// `KillTile`'s armour mannequin arm (`WorldGen.cs:64190-64233`): decode the
/// stored armour piece from the mannequin's frames. `frameX >= 100` carries
/// the armour slot in its hundreds digit (`num5`); the column `frameX % 36`
/// chooses the left cell when `== 18`; `frameY / 18` is the part (0 head,
/// 1 body, 2 legs). Returns `None` when the frame carries no armour.
fn mannequin_drop_event(
    world: &mut World,
    head: &Tile,
    x: i32,
    y: i32,
) -> Option<MannequinDropEvent> {
    if head.kind != 128 && head.kind != 269 {
        return None;
    }
    let mut num4 = i32::from(head.frame_x);
    while num4 >= 100 {
        num4 -= 100;
    }
    while num4 >= 36 {
        num4 -= 36;
    }
    let mut anchor_x = x;
    let mut frame_x = i32::from(head.frame_x);
    if num4 == 18 {
        frame_x = world.tile(x - 1, y).map(|t| i32::from(t.frame_x))?;
        anchor_x = x - 1;
    }
    if frame_x < 100 {
        return None;
    }
    let mut slot = 0;
    let mut n = frame_x;
    while n >= 100 {
        n -= 100;
        slot += 1;
    }
    let part = world
        .tile(anchor_x, y)
        .map(|t| i32::from(t.frame_y) / 18)
        .unwrap_or(-1);
    // `:64228-64231` — the C# clears the armour flag off the anchor cell
    // (`Main.tile[num2, j].frameX = num3` where `num3` is the <100 remainder)
    // for every `frameX >= 100` read, BEFORE the part test, so a corrupted
    // part (`num6` outside 0..2) still loses the stored-piece flag and cannot
    // hand the same piece out again when the half is broken later.
    if let Some(t) = world.tile_mut(anchor_x, y) {
        t.frame_x = (frame_x % 100) as i16;
    }
    if !(0..=2).contains(&part) {
        return None;
    }
    Some(MannequinDropEvent { x, y, slot, part })
}

/// W4-d16 residual 9 — the tile-entity teardown behind the `KillTile` arms:
/// a broken 723/724 anchor drops its stored item
/// (`TELeashedEntityAnchorWithItem.DropItemForTileBreak`,
/// `TELeashedEntityAnchorWithItem.cs:20-30`) and removes the entity; the
/// empty 395/471/520/698/423/470/475 kinds lose their entity too, so a dead tile
/// never leaves an orphan in `ByID`/`ByPosition`. The 470/475 furniture item
/// is the `Framing_CheckTile` drop (`TEDisplayDoll.cs:316-323`,
/// `TEHatRack.cs:149-150`) the port's reframe dispatch has no arm for, so
/// this teardown hands it back (together with the 395/471 items 3270/2699).
///
/// One teardown call = one object: the 395/471/470/475 arms clear their WHOLE
/// region here (the C# `CheckSign`/`Framing_CheckTile` `destroyObject` kill
/// loop), so a later hit on a leftover cell cannot happen and the furniture
/// drop fires exactly once per object.
fn anchor_teardown(
    world: &mut World,
    x: i32,
    y: i32,
    kind: u16,
    head: &Tile,
    kill: &mut TileKill,
    destroy_object: &mut bool,
    rng: &mut UnifiedRandom,
    chest_holds_items: &dyn Fn(i32, i32) -> bool,
) -> Option<ObjectDrop> {
    let in_teardown_loop = ANCHOR_TEARDOWN_DEPTH.with(|d| d.get() > 0);
    match kind {
        // The C# arms gate on the PRE-clear `tile.type` (`:64324`/`:64502`/
        // `:64506`) — the removed kind carries it.
        723 | 724 => {
            // `TileEntity.Kill`'s type match (`TileEntity.cs:112`): a 723 cell
            // kills only the KiteAnchor entity, a 724 only the CritterAnchor —
            // a mismatch leaves the entity untouched.
            let te_kind = world.tile_entities.get_at(x as i16, y as i16)?.kind;
            if te_kind.tile() != kind {
                return None;
            }
            let (te_kind, data) = world.tile_entities.remove_at(x as i16, y as i16)?;
            match (te_kind, data) {
                (TeKind::KiteAnchor | TeKind::CritterAnchor, TeData::Anchor(item_type))
                    if item_type > 0 =>
                {
                    Some(ObjectDrop { prefix: None,
                        style: 0, tile_kind: te_kind.tile(),
                        x,
                        y,
                        item: Some(item_type),
                    })
                }
                _ => None,
            }
        }
        // The item frame 395 (2x2) and weapons rack 471 (3x3): the port has no
        // `CheckSign` 395 / `TEWeaponsRack.Framing_CheckTile` 471 dispatch
        // arm, so this teardown reproduces their tail — kill every active
        // cell of the object's own kind, hand back ONE furniture item at the
        // origin (`WorldGen.cs:43675-43685` kill loop + `:44184-44187`
        // `NewItem(..., 3270)`; `TEWeaponsRack.cs:110-123` loop + `:121`
        // `NewItem(..., 2699)`), then kill the entity. The region must be
        // cleared in the same call: otherwise each remaining cell would be a
        // fresh hit and drop the furniture again (the dup this arm fixes).
        // Deviation: the C# loop runs `WorldGen.KillTile` per cell under the
        // `destroyObject` flag (per-cell dust/sound/reframe, no drops); the
        // port's `remove_tile` clears the cells only and leaves those
        // per-cell effects to the outer kill.
        395 | 471 => {
            if in_teardown_loop {
                return None;
            }
            let (ox, oy, te) = te_break_origin(kind, x, y, head.frame_x, head.frame_y)?;
            if world
                .tile_entities
                .get_at(ox as i16, oy as i16)
                .is_some_and(|e| e.kind == te)
            {
                world.tile_entities.remove_at(ox as i16, oy as i16);
            }
            // c27567/c27569 — `WorldGen.cs:43680-43686` (`num..num+2` ×
            // `num3..num4`) / `TEWeaponsRack.cs:110-123` (`num3..num3+3` ×
            // `num4..num4+3`): C# runs a full `WorldGen.KillTile` per cell
            // inside `destroyObject = true ... false` (`WorldGen.cs:44113-
            // 44123` / `TEWeaponsRack.cs:111-124`), so replay each cell
            // through the cascading kill under the flag instead of bare
            // `remove_tile` (per-cell sound/dust/reframe records).
            // The guarded `CheckSign`/`TEWeaponsRack` framing plan already
            // carries the furniture drop (after its loop) and holds
            // `destroyObject`; the C# `Framing_CheckTile` early return
            // (`TEWeaponsRack.cs:78-81`) keeps this arm from racing it. Only
            // a direct hit (flag false) runs C#'s `destroyObject = true; loop;
            // destroyObject = false` here.
            if *destroy_object {
                return None;
            }
            let (wdt, hgt) = if kind == 395 { (2, 2) } else { (3, 3) };
            *destroy_object = true;
            let _depth = enter_depth(&ANCHOR_TEARDOWN_DEPTH, 1);
            for cx in ox..ox + wdt {
                for cy in oy..oy + hgt {
                    if world
                        .tile(cx, cy)
                        .is_some_and(|t| t.active() && t.kind == kind)
                    {
                        if let Some(inner) = kill_tile_cascading(
                            world,
                            cx,
                            cy,
                            false,
                            destroy_object,
                            rng,
                            chest_holds_items,
                            None,
                        ) {
                            merge_cascade_record(kill, inner);
                        }
                    }
                }
            }
            drop(_depth);
            *destroy_object = false;
            let item = if kind == 395 { 3270 } else { 2699 };
            Some(ObjectDrop { prefix: None,
                style: 0, tile_kind: kind,
                x: ox,
                y: oy,
                item: Some(item),
            })
        }
        // The 1x1 food platter 520 and 1x2 dead-cells jar 698: the entity is
        // removed when the tile dies empty (`te_item_break` cleared the slot
        // and kept it for a stocked hit); their furniture rides the per-cell /
        // `check_1x2_top` paths.
        520 | 698 => {
            let (ox, oy, te) = te_break_origin(kind, x, y, head.frame_x, head.frame_y)?;
            if world
                .tile_entities
                .get_at(ox as i16, oy as i16)
                .is_some_and(|e| e.kind == te)
            {
                world.tile_entities.remove_at(ox as i16, oy as i16);
            }
            None
        }
        // `WorldGen.cs:64498-64501` — `if (tile.type == 423) TELogicSensor.Kill(i, j)`.
        // `TELogicSensor.cs:338-379`: a lit PlayerAbove/Water/Lava/Honey/Liquid
        // sensor pulses `Wiring.HitSwitch(result.Position.X, result.Position.Y)`
        // + `NetMessage.SendData(59)` with
        // `blockPlayerTeleportationForOneIteration` set for the PlayerAbove check
        // (`:342`/`:366-369`), then the entity is removed. The core has no wiring
        // handle: record the pulse in `sensor_pulses` for the app to replay.
        423 => {
            if let Some(e) = world.tile_entities.get_at(x as i16, y as i16) {
                if e.kind == TeKind::LogicSensor {
                    if let TeData::Logic { check, on, .. } = &e.data {
                        if *on
                            && matches!(
                                *check,
                                SENSOR_PLAYER_ABOVE
                                    | SENSOR_WATER
                                    | SENSOR_LAVA
                                    | SENSOR_HONEY
                                    | SENSOR_LIQUID
                            )
                        {
                            kill.sensor_pulses
                                .push((x, y, *check == SENSOR_PLAYER_ABOVE));
                        }
                    }
                    world.tile_entities.remove_at(x as i16, y as i16);
                }
            }
            None
        }
        // `TEDisplayDoll.Framing_CheckTile` `:316-335` / `TEHatRack.cs:149-161`:
        // the TE kill, the 498/1989 (or 3977) furniture drop, then the whole
        // 2x3 / 3x4 kill loop. The drop is unconditional — the C# `Kill` is a
        // no-op when the entity is already gone.
        //
        // The C# `Framing_CheckTile` opens with `if (WorldGen.destroyObject)
        // return` (`TEDisplayDoll.cs:287-290`): the port has no 470/475
        // `Check*` arm and 470/475 appear in no `CheckPlan`, so this arm is
        // reachable only from a top-level `KillTile` (a pick, bomb, liquid,
        // …) and a nested re-entry cannot happen — no guard is needed today
        // (add one if a future 470/475 dispatch arm lands). Deviation: the C#
        // region loop runs `WorldGen.KillTile` per cell (dust/sound/reframe
        // under the `destroyObject` flag); the port's `remove_tile` clears
        // the cells only.
        470 | 475 => {
            if in_teardown_loop {
                return None;
            }
            let (ox, oy, te) = te_break_origin(kind, x, y, head.frame_x, head.frame_y)?;
            if world
                .tile_entities
                .get_at(ox as i16, oy as i16)
                .is_some_and(|e| e.kind == te)
            {
                world.tile_entities.remove_at(ox as i16, oy as i16);
            }
            // The guarded `Framing_CheckTile` framing plan (`check_te_framing`)
            // carries the 498/1989/3977 drop before its loop and holds
            // `destroyObject`; C#'s entry guard (`TEDisplayDoll.cs:287-290`)
            // stops a second teardown. Direct hits (flag false) drop + loop
            // here.
            if *destroy_object {
                return None;
            }
            let item = if kind == 470 {
                if i32::from(head.frame_x) / 72 != 1 {
                    498
                } else {
                    1989
                }
            } else {
                3977
            };
            // C# `Framing_CheckTile` drops the furniture item BEFORE the kill
            // loop (`TEDisplayDoll.cs:317-324`, `TEHatRack.cs:150`).
            kill.object_drops.push(ObjectDrop { prefix: None,
                style: 0, tile_kind: kind,
                x: ox,
                y: oy,
                item: Some(item),
            });
            // c27567 — `TEDisplayDoll.cs:325-336` (`num..num+2` ×
            // `num2..num2+3`) / `TEHatRack.cs:151-162` (`num..num+3` ×
            // `num2..num2+4`): C# runs a full `WorldGen.KillTile` per cell
            // under `destroyObject = true ... false`; replay each cell
            // through the cascading kill under the flag (no bare
            // `remove_tile`; the re-entered teardown is suppressed above).
            let (wdt, hgt) = if kind == 470 { (2, 3) } else { (3, 4) };
            *destroy_object = true;
            let _depth = enter_depth(&ANCHOR_TEARDOWN_DEPTH, 1);
            for cx in ox..ox + wdt {
                for cy in oy..oy + hgt {
                    if world
                        .tile(cx, cy)
                        .is_some_and(|t| t.active() && t.kind == kind)
                    {
                        if let Some(inner) = kill_tile_cascading(
                            world,
                            cx,
                            cy,
                            false,
                            destroy_object,
                            rng,
                            chest_holds_items,
                            None,
                        ) {
                            merge_cascade_record(kill, inner);
                        }
                    }
                }
            }
            drop(_depth);
            *destroy_object = false;
            None
        }
        // `TETeleportationPylon.Framing_CheckTile` (`TETeleportationPylon.cs:
        // 58-109`): the 3x4 pylon's origin is `frameX/18 % 3` / `frameY/18 % 4`
        // back from the hit cell; the entity dies and the style's pylon item
        // (`GetPylonItemTypeFromTileStyle`) drops at the origin.
        597 => {
            if in_teardown_loop {
                return None;
            }
            let ox = x - i32::from(head.frame_x) / 18 % 3;
            let oy = y - i32::from(head.frame_y) / 18 % 4;
            if world
                .tile_entities
                .get_at(ox as i16, oy as i16)
                .is_some_and(|e| e.kind == TeKind::TeleportationPylon)
            {
                world.tile_entities.remove_at(ox as i16, oy as i16);
            }
            // The guarded `Framing_CheckTile` plan (`check_te_framing`) carries
            // the pylon item drop before its loop and holds `destroyObject`;
            // C#'s entry guard (`TETeleportationPylon.cs:58-67`) stops a second
            // teardown. Direct hits (flag false) drop + loop here.
            if *destroy_object {
                return None;
            }
            let style = i32::from(head.frame_x) / 54;
            let item = match style {
                1 => 4875,
                2 => 4916,
                3 => 4917,
                4 => 4918,
                5 => 4919,
                6 => 4920,
                7 => 4921,
                8 => 4951,
                9 => 5652,
                10 => 5653,
                _ => 4876,
            };
            // `TETeleportationPylon.cs:96` — the pylon item drops BEFORE the
            // 3x4 kill loop.
            kill.object_drops.push(ObjectDrop { prefix: None,
                style, tile_kind: 597,
                x: ox,
                y: oy,
                item: Some(item),
            });
            // c27569 — `TETeleportationPylon.cs:97-108`: full `WorldGen.KillTile`
            // per cell inside `destroyObject = true ... false`; replay each cell
            // through the cascading kill under the flag (no bare `remove_tile`).
            *destroy_object = true;
            let _depth = enter_depth(&ANCHOR_TEARDOWN_DEPTH, 1);
            for cx in ox..ox + 3 {
                for cy in oy..oy + 4 {
                    if world
                        .tile(cx, cy)
                        .is_some_and(|t| t.active() && t.kind == 597)
                    {
                        if let Some(inner) = kill_tile_cascading(
                            world,
                            cx,
                            cy,
                            false,
                            destroy_object,
                            rng,
                            chest_holds_items,
                            None,
                        ) {
                            merge_cascade_record(kill, inner);
                        }
                    }
                }
            }
            drop(_depth);
            *destroy_object = false;
            None
        }
        _ => None,
    }
}

/// The tree drop record of the cell about to die — `KillTile_GetItemDrops`'s
/// tree arms (`WorldGen.cs:65846-65898`).
///
/// The trunk kinds (5/596/616/634) run `KillTile_GetTreeDrops`
/// (`:66826-66898`): the family comes from `GetTreeTypeAndTreeBottom` (the
/// ground under the trunk column), the acorn marker is the canopy cell's
/// frame. The palm (323) walks down to the first solid ground and takes the
/// biome wood (`:65881-65893`).
fn tree_drop_record(world: &World, x: i32, y: i32) -> Option<TreeDropEvent> {
    let cell = world.tile(x, y)?;
    if !cell.active() {
        return None;
    }
    let kind = cell.kind;
    match kind {
        5 | 596 | 616 | 634 => {
            let (tree_type, bottom_x, bottom_y) = crate::tree::tree_type_and_bottom(world, x, y);
            Some(TreeDropEvent::Trunk {
                x,
                y,
                frame_x: cell.frame_x,
                frame_y: cell.frame_y,
                tree_type,
                bottom_x,
                bottom_y,
            })
        }
        323 => {
            // `case 323` (`:65864-65898`): the palm wood, then the ground
            // walk down to the first solid tile (`:65881-65893`).
            let mut item = 2504u16;
            let mut j = y;
            while j < world.height as i32 - 1 {
                let Some(t) = world.tile(x, j) else {
                    break;
                };
                if t.active() && td::TILE_SOLID.has(t.kind) {
                    break;
                }
                j += 1;
            }
            if let Some(t) = world.tile(x, j) {
                if t.active() {
                    item = match t.kind {
                        234 => 911, // the crimson sand → Shadewood
                        116 => 621, // the hallow sand → Pearlwood
                        112 => 619, // the ebon sand → Ebonwood
                        _ => item,
                    };
                }
            }
            Some(TreeDropEvent::Palm {
                x,
                y,
                frame_x: cell.frame_x,
                item,
            })
        }
        // The gem trees — `case 589/584/583/586/585/587/588`
        // (`WorldGen.cs:66335-66383`): `SetGemTreeDrops(gemType, seedType, …)`
        // (`:66730-66744`). The gem/seed pair per kind is the C# call site's.
        583..=589 => {
            let (gem, seed) = match kind {
                583 => (180, 4851), // Topaz
                584 => (181, 4852), // Amethyst
                585 => (177, 4853), // Sapphire
                586 => (179, 4854), // Emerald
                587 => (178, 4855), // Ruby
                588 => (182, 4856), // Diamond
                _ => (999, 4857),   // 589 Amber
            };
            Some(TreeDropEvent::Gem {
                x,
                y,
                frame_x: cell.frame_x,
                frame_y: cell.frame_y,
                gem,
                seed,
            })
        }
        // The mushroom tree AND plant — `case 71: case 72:` (`:66278-66288`).
        // The tree 72 reaches the axe arm (`Main.tileAxe[72]`, `Main.cs:7209`);
        // the glowing-mushroom PLANT 71 dies through its support check / a
        // direct break and shares the SAME drop arm (W4-g42 tail D1: the old
        // port recorded only 72, and `by_tile(71)` is None — item 183 places
        // the potted 190 — so a broken 71 plant dropped nothing).
        71 | 72 => Some(TreeDropEvent::Mushroom { x, y }),
        // The cactus — `case 80` (`:65348-65350`): the flat Cactus 276.
        // Recorded per cell (like the trunk kinds) so the `CheckCactus`
        // cascade's kills drop too; the app's `cell_drops` suppresses 80.
        80 => Some(TreeDropEvent::Cactus { x, y }),
        _ => None,
    }
}

/// C0626: a tile that counts toward [`World::column_surface`] — the same
/// predicate `World::compute_column_surface` / `recompute_column_surface`
/// use (`active`, solid kind, not the leaf block 192).
#[inline]
fn counts_for_column_surface(t: &Tile) -> bool {
    t.active()
        && (t.kind as usize) < td::TILE_COUNT
        && td::TILE_SOLID.has(t.kind)
        && t.kind != 192
}

/// C0626: incremental replacement for `World::recompute_column_surface(x)`
/// on the SquareTileFrame / KillTile paths. A `SquareTileFrame`/`KillTile`
/// around `(x, y)` only touches the columns `x-1..=x+1` and rows within one
/// tile object's vertical reach of `y`; the old surface row is kept unless a
/// tainted row above it became solid (the new top) or the old surface row was
/// cleared (scan down to the next solid / `height`). Avoids the O(height)
/// full-column scan per cell the audit flagged.
fn refresh_column_surface_after_edit(world: &mut World, x: i32, y: i32) {
    const TAINT: i32 = 8;
    if world.height <= 0 {
        return;
    }
    let lo = y.saturating_sub(TAINT).max(0);
    let hi = y.saturating_add(TAINT).min(world.height - 1);
    if lo > hi {
        return;
    }
    for cx in (x - 1)..=(x + 1) {
        if cx < 0 || cx >= world.width {
            continue;
        }
        let old = world.surface_of(cx);
        // 1. A newly solid row strictly above the old surface lowers it.
        let above_end = hi.min(old - 1);
        let mut yy = lo;
        while yy <= above_end {
            if world.tile(cx, yy).is_some_and(counts_for_column_surface) {
                if let Some(slot) = world.column_surface.get_mut(cx as usize) {
                    *slot = yy;
                }
                break;
            }
            yy += 1;
        }
        if yy <= above_end {
            continue;
        }
        // 2. The old surface row is still solid: unchanged.
        if old < world.height && world.tile(cx, old).is_some_and(counts_for_column_surface)
        {
            continue;
        }
        // 3. The old surface row is gone (or the column had none): scan down
        // from the next row to the next solid (or the bottom).
        if old >= world.height {
            continue;
        }
        let mut top = world.height;
        let mut yy = old + 1;
        while yy < world.height {
            if world.tile(cx, yy).is_some_and(counts_for_column_surface) {
                top = yy;
                break;
            }
            yy += 1;
        }
        if let Some(slot) = world.column_surface.get_mut(cx as usize) {
            *slot = top;
        }
    }
}

/// C0626: `super::after_edit_3x3_with` without the full-column
/// `recompute_column_surface` scan: the 3x3 tile reframe plus the incremental
/// surface refresh above.
fn after_edit_3x3_refresh(
    world: &mut World,
    x: i32,
    y: i32,
    reset: bool,
) -> Vec<crate::torch::TorchKill> {
    let kills = crate::framing::reframe_tiles_area(world, x, y, 1, reset);
    refresh_column_surface_after_edit(world, x, y);
    kills
}

/// C0627 / `WorldGen.cs:81694-81705`, `:82889-82891`, `:83214-83223`: the
/// centre visit's `TileFrameCosmetic` reset roll (`genRand.Next(0, 3)`),
/// drawn right after the centre's check dispatch, before the (0,1)/(1,*)
/// cell checks consume the same stream. Stores the rolled `frameNumber`; the
/// trailing reframe pass (called with `reset = false`) then writes the frame
/// from it.
fn pre_roll_square_centre_frame(world: &mut World, x: i32, y: i32, rng: &mut UnifiedRandom) {
    if x <= 5 || y <= 5 || x >= world.width - 5 || y >= world.height - 5 {
        return;
    }
    let Some(t) = world.tile(x, y).copied() else {
        return;
    };
    if !t.active() || td::SET_IS_A_DRIP_TILE.has(t.kind) {
        return;
    }
    let important = world
        .frame_important
        .get(t.kind as usize)
        .copied()
        .unwrap_or(false)
        || crate::tileobject::frame_important(t.kind);
    if important || crate::framing::generating_world() || t.kind == 80 {
        return;
    }
    let idx = world.index(x, y);
    let rolled = rng.next_range(0, 3) as usize;
    world.set_frame_number(idx, rolled as u8);
}

/// C0627: [`square_tile_frame`] with the centre reset roll pre-drawn at the
/// C# visit-5 position inside [`square_tile_frame_ordered`] (see
/// [`pre_roll_square_centre_frame`]).
#[allow(clippy::too_many_arguments)]
fn square_tile_frame_pre_roll(
    world: &mut World,
    x: i32,
    y: i32,
    destroy_object: &mut bool,
    kill: &mut TileKill,
    rng: &mut UnifiedRandom,
    chest_holds_items: &dyn Fn(i32, i32) -> bool,
    reset_frame: bool,
) {
    square_tile_frame_ordered(
        world,
        x,
        y,
        destroy_object,
        kill,
        rng,
        chest_holds_items,
        reset_frame,
        false,
        true,
        None,
    );
}

/// `WorldGen.SquareTileFrame` (`WorldGen.cs:81694-81705`) with the
/// `TileFrame` guards inline: cells within 5 of the world edge are never
/// framed (:82839), inactive cells return early (:82847-82852), and
/// frame-important object kinds reach `TileFrameImportant`'s `Check*`
/// routines (:82862-82868, dispatch :86473+). Kills found here run their own
/// recursive `KillTile` (vanilla's inner `SquareTileFrame` chain).
///
/// `rng` is the ACTIVE `genRand` (`Main.rand`) stream of the caller's context
/// (W4-g83 contract §2): `CheckUnderwaterPlant`'s tip re-rolls (`:58601`/
/// `:58612`) draw it — the growth tick's `UpdateWorldGen` stream when reached
/// via a vine/seaweed write, the edit stream via a player edit. The
/// variant-reset rolls stay on `world.frame_rng` (`reframe_area`).
fn square_tile_frame(
    world: &mut World,
    x: i32,
    y: i32,
    destroy_object: &mut bool,
    kill: &mut TileKill,
    rng: &mut UnifiedRandom,
    chest_holds_items: &dyn Fn(i32, i32) -> bool,
    reset_frame: bool,
) {
    square_tile_frame_ordered(
        world,
        x,
        y,
        destroy_object,
        kill,
        rng,
        chest_holds_items,
        reset_frame,
        false,
        false,
        None,
    );
}

/// The single-cell `WorldGen.TileFrame(i, j)` (`WorldGen.cs:82837-82897`) the
/// tree/palm tails call on each of their four neighbours
/// (`:54773-54779`, `:54393-54399`, `:55115-55121`): the SAME per-cell
/// dispatch as one entry of the `SquareTileFrame` 3x3 walk (edge guard,
/// inactive cleanup, `TileFrameImportant`/`Check*` dispatch), not the nine
/// cells of `SquareTileFrame` around each neighbour (`:81694-81705`).
fn tile_frame_single(
    world: &mut World,
    x: i32,
    y: i32,
    destroy_object: &mut bool,
    kill: &mut TileKill,
    rng: &mut UnifiedRandom,
) {
    square_tile_frame_ordered(
        world,
        x,
        y,
        destroy_object,
        kill,
        rng,
        &|_, _| false,
        false,
        true,
        false,
        None,
    );
}

/// [`tile_frame_single`] exposed to the sibling shift module: the per-cell
/// `WorldGen.TileFrame` dispatcher (`TileFrameImportant` → `Check*`, incl.
/// `CheckTrapDoor` / `CheckTallGate`) the trailing `ShiftTrapdoor` /
/// `ShiftTallGate` loops walk (`WorldGen.cs:52015-52021`, `:52054-52060`,
/// `:52116-52122`, `:52299-52305`). `rng` is the caller's active `genRand`.
pub(crate) fn tile_frame_at(
    world: &mut World,
    x: i32,
    y: i32,
    destroy_object: &mut bool,
    kill: &mut TileKill,
    rng: &mut UnifiedRandom,
) {
    tile_frame_single(world, x, y, destroy_object, kill, rng);
}

/// [`tile_frame_at`] with the C# per-cell `resetFrame` flag — the centre cell
/// of a `SquareTileFrame(i, j, resetFrame)` carries it (`WorldGen.cs:81700`),
/// the ring cells default to `false` (`:82837`).
pub(crate) fn tile_frame_at_reset(
    world: &mut World,
    x: i32,
    y: i32,
    reset_frame: bool,
    destroy_object: &mut bool,
    kill: &mut TileKill,
    rng: &mut UnifiedRandom,
) {
    square_tile_frame_ordered(
        world,
        x,
        y,
        destroy_object,
        kill,
        rng,
        &|_, _| false,
        reset_frame,
        true,
        false,
        None,
    );
}

/// Single-cell `WorldGen.TileFrame(i, j, resetFrame)` for worldgen callers
/// (the Micro Biomes track tail, `WorldGen.cs:82837-82896`): the same
/// dispatch as [`tile_frame_at`] with the C# `resetFrame` forwarded to the
/// centre `TileFrameImportant` visit and the generating/loading depth set
/// (`WorldGen.generatingWorld` is true for the whole worldgen chain). The
/// `TileFrameCosmetic` arm stays skipped (the dispatch never runs it), which
/// is the C# `!generatingWorld` guard (`:82889`).
pub(crate) fn tile_frame_at_gen(
    world: &mut World,
    x: i32,
    y: i32,
    reset_frame: bool,
    destroy_object: &mut bool,
    kill: &mut TileKill,
    rng: &mut UnifiedRandom,
) {
    let _gen = enter_depth(&GEN_OR_LOADING_DEPTH, 64);
    square_tile_frame_ordered(
        world,
        x,
        y,
        destroy_object,
        kill,
        rng,
        &|_, _| false,
        reset_frame,
        true,
        false,
        None,
    );
}

fn square_tile_frame_ordered(
    world: &mut World,
    x: i32,
    y: i32,
    destroy_object: &mut bool,
    kill: &mut TileKill,
    rng: &mut UnifiedRandom,
    chest_holds_items: &dyn Fn(i32, i32) -> bool,
    reset_frame: bool,
    single_cell: bool,
    pre_roll_centre: bool,
    mut hook: Option<&mut dyn FnMut(&mut World, &mut UnifiedRandom, i32, i32)>,
) {
    // A4-F4 — `WorldGen.SquareTileFrame`/`TileFrame` carry no `noItem`
    // parameter: the nested `Check*` kills run with the C# default
    // `noItem: false` (`CheckTree` :54645, `PlantCheck` :80574/:80580,
    // `CheckAlch` :46543), while `noItem` gates only the hit cell's own
    // `KillTile_DropItems` (:64489-64493 — that hit-cell gate stays in
    // `kill_tile_cascading`). Threading the hit cell's flag into this framing
    // walk suppressed the nested tree/herb loot the C# spawns, so the walk is
    // always no-item-free.
    let no_item = false;
    let order: &[(i32, i32)] = if single_cell {
        &SINGLE_FRAME_ORDER
    } else {
        &SQUARE_FRAME_ORDER
    };
    for &(dx, dy) in order {
        // C0627: the visit right after the centre (0,1) starts after the
        // centre (0,0) check dispatch has finished — draw the centre's
        // `TileFrameCosmetic` reset roll here (the C# 5th visit's
        // `genRand.Next(0, 3)`), before the (0,1)/(1,*) cells' `Check*`
        // routines consume the same `rng` stream.
        if pre_roll_centre && dx == 0 && dy == 1 {
            pre_roll_square_centre_frame(world, x, y, rng);
        }
        let (cx, cy) = (x + dx, y + dy);
        // `SquareTileFrame(i, j, resetFrame)` passes its flag only to the
        // centre `TileFrame(i, j, resetFrame)` (`WorldGen.cs:81700`); every
        // other entry and the single-cell `TileFrame` calls keep the default
        // `resetFrame: false` (`:82837`).
        let cell_reset = reset_frame && dx == 0 && dy == 0;
        // `TileFrame` guard (:82839) — no framing within 5 tiles of the edge,
        // so no cascade either (objects cannot legitimately stand there:
        // `CanPlace`'s 5-tile margin, `TileObject.cs:215`).
        if cx <= 5 || cy <= 5 || cx >= world.width - 5 || cy >= world.height - 5 {
            continue;
        }
        let Some(cell) = world.tile(cx, cy).copied() else {
            continue;
        };
        // B3-23 — `WorldGen.cs:82847-82860`: an INACTIVE cell still runs the
        // cleanup (`halfBrick(false)`, `ClearBlockPaintAndCoating`, `slope(0)`)
        // BEFORE the `return`; the port used to `continue` first, leaving
        // stale half-brick/slope/paint on every empty cell a break square
        // touched. (The `Liquid.AddWater` arm is the caller's `hook` below —
        // the C# `TileFrame` runs it at `:82853-82856`, after this cleanup
        // and before the `!tile.active()` return.)
        if !cell.active() {
            if let Some(t) = world.tile_mut(cx, cy) {
                t.flags &= !crate::tile::FLAG_HALF_BRICK;
                t.flags &= !crate::tile::FLAG_FULLBRIGHT;
                t.set_paint(0);
                t.set_slope(0);
            }
            world.set_invisible_block(cx, cy, false);
        }
        // `WorldGen.cs:82853-82856` — the per-cell `TileFrame` hook runs at
        // the C# `Liquid.AddWater` point: after the inactive cleanup, before
        // the active-cell framing (`:82857` `!tile.active()` return and
        // `:82862` `TileFrameImportant`). `Liquid.AddWater` kills a
        // liquid-death object INLINE (`Liquid.cs:1210`), so the tile is
        // re-read below: the C# `tile` is a reference and `:82857` sees the
        // kill.
        if let Some(h) = hook.as_mut() {
            let f: &mut dyn FnMut(&mut World, &mut UnifiedRandom, i32, i32) = &mut **h;
            f(world, rng, cx, cy);
        } else if !net_client_kill() && !crate::framing::generating_world() && cell.liquid > 0 {
            // c27571 — `WorldGen.cs:82853-82856` (the per-cell
            // `Liquid.AddWater(cx, cy)` at the `TileFrame` entry): the core
            // has no `LiquidSystem` handle here, so record the cell in
            // `SQUARE_FRAME_ORDER` visit order for the app's kill drains
            // (`TileKill::liquid_wakes`). A06-0075 — the C# gate is
            // `!generatingWorld`, not `!isGeneratingOrLoadingWorld`: the load
            // settle still wakes liquid cells.
            kill.liquid_wakes.push((cx, cy));
        }
        let Some(cell) = world.tile(cx, cy).copied() else {
            continue;
        };
        if !cell.active() {
            continue;
        }
        // `TileFrameImportant`'s `case 314` (`WorldGen.cs:86801-86806`):
        // `Minecart.FrameTrack(i, j, pound: false)` + `HandleRopeEndFraming`,
        // after which the C# `TileFrame` returns for every frame-important
        // kind (`:82862-82868`). The refit is order-independent (it reads
        // only the neighbour KINDS, `GetNearbyTilesSetLookupIndex`
        // `:1185-1213`).
        if cell.kind == 314 {
            let _ = crate::minecart::frame_track(world, cx, cy, false, false);
            crate::worldgen::pipeline::track_handle_rope_end_framing(world, cx, cy, rng);
            continue;
        }
        // A06-0029 / `WorldGen.cs:86807-86886` — `TileFrameImportant`'s
        // planter-box 380 arm: `frameX` from the left/right solid kinds (after
        // the `tileStone` fold and the echo merge cull): 18 both 380, 36 left
        // only, 54 right only/left open, 0 otherwise; then the rope-end tail.
        if cell.kind == 380 {
            if world.tile(cx, cy - 1).is_none()
                || world.tile(cx, cy + 1).is_none()
                || world.tile(cx - 1, cy).is_none()
                || world.tile(cx + 1, cy).is_none()
                || world.tile(cx - 1, cy + 1).is_none()
                || world.tile(cx + 1, cy + 1).is_none()
                || world.tile(cx - 1, cy - 1).is_none()
                || world.tile(cx + 1, cy - 1).is_none()
            {
                continue;
            }
            let show_hidden = crate::framing::show_invisible_blocks_and_walls();
            let centre_hidden = world.invisible_block(cx, cy);
            let cull = |nx: i32, ny: i32| {
                !show_hidden && world.invisible_block(nx, ny) != centre_hidden
            };
            let left = world.tile(cx - 1, cy).copied().unwrap();
            let right = world.tile(cx + 1, cy).copied().unwrap();
            let mut num6 = -1i32;
            let mut num5 = -1i32;
            if left.active() {
                num6 = if td::TILE_STONE.has(left.kind) {
                    1
                } else {
                    i32::from(left.kind)
                };
            }
            if right.active() {
                num5 = if td::TILE_STONE.has(right.kind) {
                    1
                } else {
                    i32::from(right.kind)
                };
            }
            if num5 >= 0 && cull(cx + 1, cy) {
                num5 = -1;
            }
            if num6 >= 0 && cull(cx - 1, cy) {
                num6 = -1;
            }
            if num5 >= 0 && !td::TILE_SOLID.has(num5 as u16) {
                num5 = -1;
            }
            if num6 >= 0 && !td::TILE_SOLID.has(num6 as u16) {
                num6 = -1;
            }
            let t = 380i32;
            let frame_x = if num6 == t && num5 == t {
                18
            } else if num6 == t && num5 != t {
                36
            } else if num6 == t || num5 != t {
                54
            } else {
                0
            };
            if let Some(cell) = world.tile_mut(cx, cy) {
                cell.frame_x = frame_x as i16;
            }
            touch(world, cx, cy);
            crate::worldgen::pipeline::track_handle_rope_end_framing(world, cx, cy, rng);
            continue;
        }
        // `TileFrameImportant`'s platform arm (`WorldGen.cs:86888-87065`):
        // any platform kind writes `frameX` from the neighbour kinds/slopes/
        // half-bricks and runs the `HandleRopeEndFraming(i, j)` tail
        // (`:87063`). Book placement (`PlaceTile(50)` -> `SquareTileFrame`)
        // reframes neighbouring shelves through this arm.
        if td::SET_PLATFORMS.has(cell.kind) {
            crate::worldgen::dungeon_room_content::tile_frame_platform(world, cx, cy);
            crate::worldgen::pipeline::track_handle_rope_end_framing(world, cx, cy, rng);
            continue;
        }
        // A06-0003 / `WorldGen.cs:86490-86494` — `TileFrameImportant`'s
        // `TileID.Sets.Torches[type]` arm: `CheckTorch(i, j)` (torches are the
        // single kind 4, `tiledata/sets.rs:950`) runs for every cell of the
        // 3x3 walk regardless of `generatingWorld` — the only
        // `generatingWorld` gate in `TileFrame` sits on the `TileFrameCosmetic`
        // arm (`:82889`). Runtime callers get CheckTorch from the cosmetic
        // tail (`framing.rs::reframe_area_inner_rng`); the worldgen wrappers
        // (`square_tile_frame_gen_worldgen`/`_legacy`, `tile_frame_gen_legacy`,
        // `tile_frame_at_gen`) skip that tail, so this arm supplies the check
        // there (the kill recorded like the tail's `cell_kills`).
        if generating_or_loading_frame() && td::SET_TORCHES.has(cell.kind) {
            if let Some(tk) = crate::torch::check_torch(world, cx, cy) {
                kill.cell_kills.push(CellKillEvent {
                    x: tk.x,
                    y: tk.y,
                    kind: tk.kind,
                    frame_x: tk.frame_x,
                    frame_y: tk.frame_y,
                });
            }
            continue;
        }
        // The vanilla's `TileFrameImportant` runs off `Main.tileFrameImportant`
        // alone (`WorldGen.cs:82862-82868`) — the frame-important kinds
        // (the orbs 12/31/639, the altars 26) need no `TileObject` def.
        let important = world
            .frame_important
            .get(cell.kind as usize)
            .copied()
            .unwrap_or(false);
        // The 11 `PlantCheck` kinds (`WorldGen.cs:86740-86751`) are
        // frame-important in `Main.tileFrameImportant`, but a fixture world
        // may carry an empty flag table - admit the set explicitly so the
        // cascade still runs (the 549 precedent below).
        let plant = matches!(
            cell.kind,
            3 | 24 | 61 | 71 | 73 | 74 | 110 | 113 | 201 | 637 | 703
        );
        // B3-23 — the inactive arm returned above (`continue`), so a
        // `!cell.active()` disjunct here could never be true (dead clause).
        if crate::tileobject::def_for_tile(cell.kind).is_none()
            && !important
            && !plant
            // The cactus rides `TileFrame`'s non-solid arm, not the
            // frame-important dispatch (`WorldGen.cs:82870-82888`).
            && cell.kind != 80
            // W4-g83: the 8 vine kinds ride the SAME non-solid arm
            // (`IsVine` → `CheckVines`, `:82884-82887`) — none is
            // frame-important in C#, so generated vines (no def, no
            // flag) must still reach the check.
            && !crate::tileobject::is_vine(cell.kind)
            // W4-g83: the seaweed 549 IS frame-important
            // (`Main.cs:7373`) but carries no `TileObjectDef`; a world
            // whose flag table lacks the bit (pre-boot fixtures) still
            // routes it to `TileFrameImportant`'s case 549 (`:86483`).
            && cell.kind != 549
        {
            continue;
        }
        // W4-g83: `TileFrameImportant`'s `case 549` (`WorldGen.cs:86483-86485`)
        // — `CheckUnderwaterPlant` runs BEFORE the non-solid arm (the
        // frame-important dispatch precedes it, `:82862-82868`) and the C#
        // `return`s after the case. The tip re-rolls draw the caller's ACTIVE
        // `genRand` stream (`:58601`/`:58612`), threaded per contract §2.
        if cell.kind == 549 {
            // The nested `KillTile` + `SquareTileFrame` spawn their drop/cue
            // inline in the C# (`WorldGen.cs:59174`/`:59179`), which has no
            // accumulator — fold the records into this cascade's `kill`
            // (a03-V1-01) instead of dropping them.
            for inner in
                crate::vine_checks::check_underwater_plant_record(world, 549, cx, cy, rng)
            {
                merge_cascade_record(kill, inner);
            }
            continue;
        }
        // `TileFrameImportant`'s tree arms (`WorldGen.cs:87470-87505`):
        // `CheckTree` (the forest tree 5), `CheckTreeWithSettings` (the
        // variant kinds 583-589/596/616/634) and `CheckPalmTree` (323). The
        // routines kill the tree cells that lost their support and carry no
        // `WorldGen.destroyObject` guard — the C#'s `TileFrameImportant` does
        // not read the flag for them.
        if let Some(variant) = crate::tree::TreeVariant::of(cell.kind) {
            match variant {
                crate::tree::TreeVariant::Palm => {
                    check_palm_tree(world, cx, cy, no_item, destroy_object, kill, rng)
                }
                _ => check_tree(world, cx, cy, variant, no_item, destroy_object, kill, rng),
            }
            continue;
        }
        // `TileFrameImportant`'s `case 72` (`WorldGen.cs:87431-87469`): the
        // mushroom tree's support check + the top-cell canopy re-roll.
        if cell.kind == 72 {
            check_mushroom_tree(world, cx, cy, no_item, destroy_object, kill, rng);
            continue;
        }
        // `TileFrameImportant`'s `case 518` (`WorldGen.cs:86477-86479`): the
        // lily pad's settle check (W4-g46's dispatch arm, kept through the
        // g47 base swap — research/252 gate 2). Like the tree arms it carries
        // no `destroyObject` guard and `return`s from `TileFrameImportant` —
        // the pad's kills fold into the record, no plan/kill-loop machinery.
        // The support walk reads the stock raw table (no liquid pass is
        // running inside a `TileFrame` cascade).
        if cell.kind == 518 {
            if let Some(inner) = check_lily_pad(world, cx, cy, |k| {
                (k as usize) < td::TILE_COUNT && td::TILE_SOLID.has(k)
            }, rng) {
                // c2987 — fold the WHOLE nested `KillTile` record: the hand
                // copy lost pigronata_events, bulb_summons, brick_debris,
                // mannequin_drops, check_sounds, check_cues, cell_kills and
                // ghost_summons.
                merge_cascade_record(kill, inner);
            }
            continue;
        }
        // `TileFrameImportant`'s `case 184` (`WorldGen.cs:86660-86724`,
        // W4-f25 C8 wiring): the loose moss re-picks its colour column from
        // the moss neighbours (`GetTileMossColor`) or dies. Like the tree
        // arms it carries no `destroyObject` guard (a switch arm, not a
        // `Check*` routine).
        if cell.kind == 184 {
            check_long_moss(world, cx, cy, no_item, destroy_object, kill, rng);
            continue;
        }
        // `TileFrameImportant`'s surface-plant arm (`WorldGen.cs:86740-86751`):
        // `case 3: case 24: case 61: case 71: case 73: case 74: case 110:
        // case 113: case 201: case 637: case 703: PlantCheck(i, j)`. The
        // routine kills (or re-flavours) a plant whose ground no longer
        // matches, so breaking the dirt under a tuft/grass/flower takes the
        // plant with it — the reported floating-plant fix.
        if matches!(cell.kind, 3 | 24 | 61 | 71 | 73 | 74 | 110 | 113 | 201 | 637 | 703) {
            check_plant(world, cx, cy, no_item, destroy_object, kill, rng);
            continue;
        }
        // ED-08 — `TileFrameImportant`'s previously-unported arms
        // (`WorldGen.cs:86473-86766`): without a `Check*` the object floats
        // when its support dies (the 549/184/518 class).
        match cell.kind {
            // `:86480-86481` — `CheckCatTail` (the routine kills the whole
            // stalk on an invalid water/ground run, `:58744-58930`).
            519 => {
                // `:86480-86481` — `CheckCatTail(i, j)`: the kills' records fold
                // into this cascade's `kill` (the nested `KillTile`s spawn their
                // `KillTile_DropItems` and `SquareTileFrame` cascade in C#,
                // `:59483`/`:59488`).
                let mut inner_kills = Vec::new();
                crate::growth::check_cat_tail(
                    world,
                    cx,
                    cy,
                    rng,
                    Some(crate::growth::kill_queue_sink(&mut inner_kills)),
                );
                for inner in inner_kills {
                    merge_cascade_record(kill, inner);
                }
                continue;
            }
            // `:86486-86487` — `CheckBamboo`.
            571 => {
                check_bamboo(
                    world, cx, cy, no_item, destroy_object, kill, rng, chest_holds_items,
                );
                continue;
            }
            // `:86725-86739` — TileFrameImportant's case 529 (floor + sand support).
            529 => {
                check_sea_oat(world, cx, cy, no_item, destroy_object, kill, rng);
                continue;
            }
            // `:86497-86498` — `CheckProjectilePressurePad`.
            442 => {
                check_projectile_pressure_pad(world, cx, cy, no_item, destroy_object, kill, rng);
                continue;
            }
            // `:86500-86570` — the tattered-wood-sign attachment check.
            136 => {
                check_tattered_sign(world, cx, cy, no_item, destroy_object, kill, rng);
                continue;
            }
            // `:86765-86766` + `:39461-39608` — `CheckStalactite`: the
            // worldgen helper computes the style/support flags and removes the
            // failing cells with `remove_tile`. The C# kills are real
            // `KillTile(x, num)` calls inside `destroyObject = true/false`
            // (`:39463-39468`, `:39501-39507`, `:39551-39560`, `:39599-39608`),
            // so replay each cell the helper cleared as a full kill record
            // (c2988). The helper only touches column `x` (rows `y-1..=y+1`).
            165 => {
                let mut before: Vec<(i32, Option<Tile>)> = Vec::with_capacity(5);
                for row in (cy - 2)..=(cy + 2) {
                    before.push((row, world.tile(cx, row).copied()));
                }
                crate::worldgen::spider_gem_moss::check_stalactite(world, rng, cx, cy);
                // c27572-c27575 — `WorldGen.CheckStalactite` has no entry
                // guard and mutates the SINGLE static `destroyObject`: each
                // kill branch wraps its `KillTile` pair in
                // `destroyObject = true; ... destroyObject = false;`
                // (`WorldGen.cs:39463-39468`, `:39501-39507`, `:39551-39560`,
                // `:39599-39608`), i.e. it always leaves the flag false. Drive
                // the caller's flag through the parameter instead of a shadow.
                // c2988 — only the cells THIS `CheckStalactite` call cleared are
                // replayed. A sibling hanging cell the call left active is
                // killed by the replayed `KillTile`'s own `SquareTileFrame` ->
                // `CheckStalactite` (`:39599-39608` -> `:64514` ring walk) and
                // recorded there; replaying the stale snapshot cell again would
                // record (and drop) the same cell twice.
                let cleared_by_check: Vec<bool> = before
                    .iter()
                    .map(|(row, pre)| {
                        pre.is_some_and(|p| p.active() && p.kind == 165)
                            && world.tile(cx, *row).is_some_and(|t| !t.active())
                    })
                    .collect();
                for ((row, pre), cleared) in before.into_iter().zip(cleared_by_check) {
                    if !cleared {
                        continue;
                    }
                    let Some(pre) = pre else { continue };
                    if !pre.active() || pre.kind != 165 {
                        continue;
                    }
                    {
                        let idx = world.index(cx, row);
                        world.tiles[idx] = pre;
                        touch(world, cx, row);
                        *destroy_object = true;
                        let replayed = kill_tile_cascading(
                            world,
                            cx,
                            row,
                            false,
                            destroy_object,
                            rng,
                            &|_, _| false,
                            None,
                        );
                        *destroy_object = false;
                        if let Some(inner) = replayed {
                            if !inner.survived {
                                kill.cell_kills.push(CellKillEvent {
                                    x: cx,
                                    y: row,
                                    kind: pre.kind,
                                    frame_x: pre.frame_x,
                                    frame_y: pre.frame_y,
                                });
                            }
                            merge_cascade_record(kill, inner);
                        }
                    }
                }
                continue;
            }
            // `:87181-87188` — the logic family dispatches to `CheckLogicTiles`
            // (the gate/lamp support + the 18-grid frame check).
            419 | 420 | 423 | 424 | 429 | 445 => {
                check_logic_tiles(world, cx, cy, no_item, destroy_object, kill, rng);
                continue;
            }
            _ => {}
        }
        // `TileFrame`'s non-solid arm (`WorldGen.cs:82870-82888`): the cactus
        // 80 is NOT frame-important, but its `CheckCactus` runs before the
        // cosmetic framing — a cactus that lost its sand dies (and the kill
        // ring reaches its neighbours, so the whole plant collapses).
        if cell.kind == 80 {
            if !check_cactus(world, cx, cy, no_item, destroy_object, kill, rng) {
                // `TileFrameCosmetic`'s `case 80` (`WorldGen.cs:82912-82914`)
                // -> `CactusFrame` (`:56899`): the middle/connection
                // sprite pieces the single-tile draw was missing.
                // A06-0076 / `WorldGen.cs:82889-82891`: `TileFrameCosmetic`
                // (hence `CactusFrame`) is gated on `!generatingWorld`; during
                // the worldgen passes only `CheckCactus` runs.
                if !generating_or_loading_frame() {
                    cactus_frame(world, cx, cy);
                }
            }
            continue;
        }
        // W4-g83: `TileFrame`'s non-solid `IsVine` arm
        // (`WorldGen.cs:82884-82887`) — after the cactus-80 switch arm, before
        // `TileFrameCosmetic`. `CheckVines` draws NO RNG; a `false` return
        // (converted or killed) skips the cosmetic framing — the loop's
        // `continue` is the C# `return`. The conversion's inner
        // `SquareTileFrame` and the support `KillTile` ride the same caller
        // stream and their records fold into `kill`
        // (`vine_checks::check_vines_record`, a03-V1-01).
        if crate::tileobject::is_vine(cell.kind) {
            // `CheckVines`' conversion `SquareTileFrame` (`WorldGen.cs:86429`)
            // and support `KillTile` (`:86467`) spawn their drop/cue inline in
            // the C#, so fold the nested records into this cascade's `kill`
            // (a03-V1-01).
            let (unchanged, records) =
                crate::vine_checks::check_vines_record(world, cx, cy, cell.kind, rng);
            for inner in records {
                merge_cascade_record(kill, inner);
            }
            if !unchanged {
                continue;
            }
        }
        // `Check*` re-entrancy guard (`WorldGen.destroyObject`, read at
        // :43770/:47433/:49678/:54270/:57352/:58511/:87933/:88027): only the
        // multi-tile object checks carry the entry guard. `CheckAlch`
        // (:46425-46545), `CheckOnTable1x1` (:43941-43984) and `CheckPile`'s
        // 1x1 body (:47335) have none — they run and kill while another
        // object's kill loop is in flight.
        let guarded = destroy_object_guarded(&cell);
        // The ring-walk shape reads the kind after the mutable check/kill
        // calls below — copy it out before the `cell` borrow ends (NLL).
        let cell_kind = cell.kind;
        if *destroy_object && guarded {
            continue;
        }
        let Some(plan) = check_object(world, cx, cy, rng, cell_reset, chest_holds_items) else {
            continue;
        };
        // `CheckSuper`'s break side effects (`WorldGen.cs:48831-48850`): the
        // 485 NPC-582 and dry 444 projectile-655 spawns. Recorded BEFORE the
        // kill loop below clears the body cells (the 444 `flag6` liquid probe
        // reads them).
        if matches!(cell_kind, 444 | 485) {
            if let Some(((rx0, ry0), (rx1, ry1))) = plan.ring {
                super_break_spawns(world, cell_kind, (rx0 + 1, ry0 + 1), (rx1, ry1), kill);
            }
        }
        // `Check2x2`'s boulder-trap tail (`WorldGen.cs:49228-49266`): breaking
        // one of the 11 boulder-family kinds spawns its rolling-boulder
        // projectile instead of an item drop (see `boulder_trap_projectile`).
        if matches!(cell_kind, 138 | 484 | 654 | 664 | 665 | 711..=716) {
            if let Some(((rx0, ry0), _)) = plan.ring {
                boulder_trap_projectile(cell_kind, rx0 + 1, ry0 + 1, kill);
            }
        }
        // B3-19 — the `Check*`-level `Item.NewItem` drop is NOT `noItem`
        // gated: the C# `noItem` only gates `KillTile_DropItems` for the hit
        // cell (`WorldGen.cs:64178`/`:64489-64493`). The piggy/bowl/lantern drops
        // therefore still spawn under a `noItem` cascade break.
        //
        // A4-F1 — the guarded checks' check-level `Item.NewItem` runs AFTER
        // the destroy loop (`Check2x1` :47108-47116 then the workbench
        // :47128-47131; `Check3x2` :49418-49431 then the table :49432-49435).
        // Hold the drop and the pile loot and push them at the C# position
        // below; the unguarded checks keep their pre-loop order.
        let mut check_drop = plan.drop;
        let check_pile = plan.pile_event;
        // A4-F4 — a herb killed by this framing walk is a nested `KillTile`
        // with the C# default `noItem: false` (`CheckAlch` :46543), so it is
        // never suppressed by the hit cell's `noItem`. Its `KillTile_DropItems`
        // IS gated by the global `WorldGen.stopDrops` (`:64489`), so the
        // meteor body drops no herb loot.
        if !stop_drops() {
            if let Some(herb) = plan.herb_event {
                kill.herb_events.push(herb);
            }
        }
        // `CheckChand`'s Pigronata loot block is likewise a `Check*`-level
        // `Item.NewItem` family (:52880-52963) — not `noItem`-gated.
        if let Some(pig) = plan.pigronata_event {
            kill.pigronata_events.push(pig);
        }
        // `CheckJunglePlant`'s 238 arm (:48473-48492) runs BEFORE the kill
        // loop and outside the `noItem` gate — the summon request passes
        // through unchanged (the `SpawnThingsFromPot` precedent).
        if let Some(summon) = plan.bulb_summon {
            kill.bulb_summons.push(summon);
        }
        // `SpawnThingsFromPot`'s only gate is `Main.netMode != 1`
        // (:57567-57569) — the `noItem` flag never suppresses pot loot, so
        // the event passes through unchanged.
        if let Some(event) = plan.pot_event {
            kill.events.push(event);
        }
        // The guarded checks' shared tail: `destroyObject = true`, kill every
        // object cell of the type (`WorldGen.cs:57941-57952`, :86414-86428,
        // :86494-86502, :43466-43472, :47108-47115, :49416-49423),
        // `destroyObject = false`. Each `KillTile` is a full recursive kill
        // (inner `SquareTileFrame`), but the flag keeps the re-entered
        // guarded checks silent until the loop ends — a supported object
        // whose support died inside the loop stays put until a later break
        // near it (`WorldGen.cs:50362` resets the flag last in `Check3x2`).
        // The unguarded checks call `KillTile` plainly (:43948-43983, :46543,
        // :47360): the flag passes through unchanged, so a herb or a clay pot
        // dies inside another object's loop while that loop's own silence
        // holds.
        //
        // `CheckStalactiteEcho` (:39309-39348) has no entry gate but still sets
        // `destroyObject = true` before its kill loop and `false` after
        // (:39340/:39348) — 693/694 skip the entry guard yet take the wrapped
        // path, so a nested echo kill inside another loop resets the flag.
        if guarded || matches!(cell_kind, 693 | 694) {
            // c2999 — `CheckDoorOpen` drops the door BEFORE its 2x3 kill loop
            // (`WorldGen.cs:88009-88010`: `destroyObject = true;
            // DropDoorItem(i, j, num4);`, then the loop `:88011-88021`).
            // `CheckJunglePlant` 236/702 likewise spawns the Life Fruit 1291
            // BEFORE `destroyObject = true` and its 2x2 kill loop
            // (`WorldGen.cs:48493-48517`). The Check2x1/Check3x2 families and
            // `CheckDoorClosed` (`:88091-88104`) drop AFTER their loop.
            let drop_before_cells = drop_precedes_cells(cell_kind);
            if drop_before_cells {
                if let Some(drop) = check_drop {
                    kill.object_drops.push(drop);
                }
            }
            *destroy_object = true;
            kill_plan_cells(
                world,
                &plan.cells,
                destroy_object,
                kill,
                rng,
                chest_holds_items,
            );
            *destroy_object = false;
            // `CheckOrb`'s case-31 drop roll (`WorldGen.cs:54762-54771` kill
            // loop → `:54788`/`:54818` `Main.rand.Next(5)`): drawn here, AFTER
            // the 2x2 cells are killed, not inside `check_object` (c27642).
            // c27644 — the whole case-31 drop switch sits inside
            // `if (Main.netMode != 1 && !generatingWorld)` (`:54772`): no
            // roll on a client / during worldgen (A06-0075: `generatingWorld`).
            if cell_kind == 31 && !net_client_kill() && !crate::framing::generating_world() {
                let crimson = i32::from(cell.frame_x) >= 36;
                if let Some(drop) = check_drop.as_mut() {
                    drop.item = Some(orb_case31_item(crimson, !world.shadow_orb_smashed, rng));
                }
            }
            // A4-F1 — the guarded check's own `Item.NewItem` follows the
            // destroy loop in C# (`Check2x1` :47128-47131, `Check3x2`
            // :49432-49435, `CheckDoorClosed` :88104), so the table/bench/
            // pile-loot/door-closed spawn lands after the nested kills' drops.
            // The checks whose drop precedes the loop (door 11 — `CheckDoorOpen`
            // :88010; jungle 236/702 — `:48493-48500`) already went in before
            // the loop (`drop_before_cells`).
            if !drop_before_cells {
                if let Some(drop) = check_drop {
                    kill.object_drops.push(drop);
                }
                // `Check3x3Wall` 440 (`WorldGen.cs:44992-44999`): after the kill
                // loop + num7, a style-row-1 painting spawns the second item
                // num8 (`1526/1524/1525/1523/1522/1527/3643`) at the same cell.
                if cell_kind == 440 {
                    if let Some((item, style)) = painting_3x3_440_second_item(cell) {
                        kill.object_drops.push(ObjectDrop {
                            prefix: None,
                            style,
                            tile_kind: cell_kind,
                            x: cx,
                            y: cy,
                            item: Some(item),
                        });
                    }
                }
            }
            // `CheckOrb`'s case-31 flags (`WorldGen.cs:54846-54847`): set
            // AFTER the drop switch; the summon-half selector (`:54296-54318`)
            // and the SMASHING_POPPET notify (`:54885`) ride the same arm.
            // c27644 — the flags sit inside `if (Main.netMode != 1 &&
            // !generatingWorld)` (`:54772`): a replicated client break
            // (`net_client_kill`) or a worldgen pass must not touch them.
            // A06-0075: the C# gate is `generatingWorld`, not
            // `isGeneratingOrLoadingWorld`.
            if cell_kind == 31 && !net_client_kill() && !crate::framing::generating_world() {
                let flag = i32::from(cell.frame_x) >= 36;
                world.shadow_orb_smashed = true;
                world.shadow_orb_count += 1;
                world.orb_smash_crimson = flag;
                world.orb_smash_notify_pending = true;
                // Audit 4 c25857/c25858/c25859/c25860 — `CheckOrb`'s summon
                // edge (`WorldGen.cs:54846-54884`): queue THIS smash's own
                // `frameX >= 36` flag (`:54721-54724`) + the decoded anchor
                // `(num, num2)` (`:54731-54732`), so the app resolves each
                // smash in order instead of polling the shared counter.
                let orb_x = if i32::from(cell.frame_x) != 0 && i32::from(cell.frame_x) != 36 {
                    cx - 1
                } else {
                    cx
                };
                let orb_y = if i32::from(cell.frame_y) != 0 { cy - 1 } else { cy };
                world.orb_smash_queue.push((flag, orb_x, orb_y));
            }
            // c2997 / c27578 — `CheckSign`'s case 85 tail (`WorldGen.cs:44146-
            // 44181`): after the 2x2 kill loop + `Item.NewItem`, the tombstone
            // draws `genRand.Next(num13)` (8 Classic / 4 Expert / 2 Master,
            // FTW raises Difficulty one step; Journey's spawn-rate slider can
            // zero or scale num13) and on a 0 requests `NPC.SpawnOnPlayer(plr,
            // 316)` while fewer than two 316s live. The draw runs inline on
            // the active stream (same position as C#); the spawn request rides
            // `kill.ghost_summons`. The client (`Main.netMode == 1`) breaks
            // before the roll (`:44142-44145`).
            if cell_kind == 85
                && plan.drop.is_some_and(|d| d.tile_kind == 85)
                && !net_client_kill()
            {
                // c27581 — `Main.Difficulty` (`Main.cs:2702-2726`): GameMode
                // 1 = Expert, 2 = Master (`GameDifficultyLevel` 2/3), then
                // `if (getGoodWorld) num++` (`:2721-2724`, `FOR_THE_WORTHY`).
                // `_gameModeDifficultyOverride` (Journey) stays unmodelled.
                let mut difficulty_level = match world.game_mode {
                    1 => 1,
                    2 => 2,
                    _ => 0,
                };
                if world.seeds.contains(crate::seeds::SeedFlags::FOR_THE_WORTHY) {
                    difficulty_level += 1;
                }
                let mut num13 = if difficulty_level >= 2 {
                    2
                } else if difficulty_level >= 1 {
                    4
                } else {
                    8
                };
                // c27578 — `WorldGen.cs:44156-44171`: Journey
                // `SpawnRateSliderPerPlayerPower` for the nearest player:
                // disable → `num13 = 0` (skips the draw), else
                // `Math.Max(1, (int)((float)num13 / value))`.
                if let Some((disabled, multiplier)) = world.journey_spawn_rate {
                    num13 = if disabled {
                        0
                    } else {
                        std::cmp::max(1, (num13 as f32 / multiplier) as i32)
                    };
                }
                if num13 > 0 && rng.next_range(0, num13) == 0 {
                    kill.ghost_summons.push((cx, cy));
                }
            }
            if let Some(pile) = check_pile {
                kill.pile_events.push(pile);
            }
        } else {
            // The unguarded checks kill their single cell directly; their
            // check-level record (if any) keeps the pre-loop order.
            if let Some(drop) = check_drop {
                kill.object_drops.push(drop);
            }
            if let Some(pile) = check_pile {
                kill.pile_events.push(pile);
            }
            kill_plan_cells(
                world,
                &plan.cells,
                destroy_object,
                kill,
                rng,
                chest_holds_items,
            );
        }
        // The check's own tail sound (W4-c14): played at the CHECKED cell
        // after the kill loop (`CheckOrb` `WorldGen.cs:54335-54342`,
        // `Check2x1`'s piggy arm `:47235`). The app drains it through the
        // pitched kill paths on the break's stream.
        if let Some((id, style)) = plan.sound {
            kill.check_sounds.push((id, style, cx, cy));
        }
        // The `Check*`-level cue tails (`WorldGen.cs:47235`/:47255/:54337/
        // :54341), recorded AFTER the kill loop — the C# plays them at the
        // check's tail (`Check2x1`'s `:47235`/:47255 follow the `:47108-
        // :47116` kill block; `CheckOrb`'s `:54335-54342` follows the
        // `:54214-54223` loop), so the tail's cue lands after the nested
        // kills' own cues in play order (W4-g24 doc-sweep — the c14
        // keep-one: c14's `check_sounds` records at this same position,
        // research/106 §5). OUTSIDE the drop gates — the piggy/bowl
        // Shatter plays even under `noItem` (the C# tail has no gate), and
        // the orb tail follows the netMode/generatingWorld block. Not
        // `no_item`-gated.
        kill.check_cues.extend(plan.cues);
        // The `Check*` tail's `TileFrame` ring (`WorldGen.cs:50362-50370`,
        // :50161-50168, :47499-47506): walked with `destroyObject` reset so a
        // neighbouring piece whose anchor died inside this sweep reaches its
        // own `Check*`. The port caps the recursion depth — the vanilla's
        // ring is a bounded per-check walk and the port's sweep re-enters
        // through `kill_tile_cascading`, so the cap only guards the
        // pathological nests.
        if let Some(((rx0, ry0), (rx1, ry1))) = plan.ring {
            // The guard restores the depth on drop (panic included — B9).
            if let Some(_depth) = enter_depth(&RING_DEPTH, 8) {
                if matches!(cell_kind, 16 | 18 | 29 | 103 | 134 | 185 | 462 | 649) {
                    // `Check2x1` closes with `SquareTileFrame(num, y);
                    // SquareTileFrame(num + 1, y)` (`WorldGen.cs:47827-47828`)
                    // — two 3x3 square frames on the object's two cells, not a
                    // box of single-cell frames. The stored ring is the 2x1
                    // region expanded by one, so the body cells are its centre
                    // row (`rx0 + 1`, `rx0 + 2` at `ry0 + 1`).
                    let ox = rx0 + 1;
                    let oy = ry0 + 1;
                    square_tile_frame(
                        world,
                        ox,
                        oy,
                        destroy_object,
                        kill,
                        rng,
                        chest_holds_items,
                        true,
                    );
                    square_tile_frame(
                        world,
                        ox + 1,
                        oy,
                        destroy_object,
                        kill,
                        rng,
                        chest_holds_items,
                        true,
                    );
                } else {
                    // Audit-v2 k04-2 — the C# closing ring walks EVERY cell of
                    // the box calling the single-cell `TileFrame(mx, my)`
                    // (`WorldGen.cs:49268-49274`, Check3x2 :50363-50369, Check6x3
                    // :50982-50988, Check3x3 :53809-53814, Check2x5 :53894-53900,
                    // Check2x2Style :52968-52974, Check4x2 :47499-47506, CheckMB
                    // :51802, CheckChand :52969-52975, Check3x4 :50161-50168,
                    // CheckOrb :54860-54866, Check5x4 :50759-50765, Check4x4
                    // :53590-53596), not a 3x3 `SquareTileFrame` around each
                    // cell. x is the outer loop, matching the C#.
                    for mx in rx0..=rx1 {
                        for my in ry0..=ry1 {
                            tile_frame_single(world, mx, my, destroy_object, kill, rng);
                        }
                    }
                }
            }
        }
    }
}

/// Whether the `Check*` routine's own `Item.NewItem` drop runs BEFORE its
/// `destroyObject` kill loop in C# (c2999). `CheckDoorOpen` drops the door at
/// `WorldGen.cs:88009-88010` (`destroyObject = true; DropDoorItem(i, j,
/// num4);`) ahead of the six-cell `KillTile` loop (`:88011-88021`); the
/// jungle 236/702 branch spawns its Life Fruit 1291 at `:48493-48500` before
/// `destroyObject = true` and the 2x2 loop (`:48502-48517`); `Check3x1` (235)
/// drops 1263 at `:49652-49656` before its 3-cell loop (`:49657-49667`);
/// `CheckMan` (128) drops 498 at `:47029-47030` and `CheckWoman` (269) drops
/// 1989 at `:47092-47093` ahead of their 2x3 loops; `CheckWeaponsRack` (334)
/// drops 2699 at `:46908-46909` ahead of its 3x3 loop (`:46911-46922`).
/// `CheckDoorClosed` drops AFTER its loop (`:88091-88104`), like
/// `Check2x1`/`Check3x2`. The app's `break_drop_events_with`
/// (`world_sim/editing.rs`) drains the records flagged here before
/// `cell_kills` (c27584).
pub fn drop_precedes_cells(cell_kind: u16) -> bool {
    // 470/475/597 (`TEDisplayDoll.cs:317-325`, `TEHatRack.cs:150-151`,
    // `TETeleportationPylon.cs:95-97`) spawn the furniture before the kill loop.
    matches!(cell_kind, 11 | 128 | 235 | 236 | 269 | 334 | 470 | 475 | 597 | 702)
}

/// Whether the cell's `Check*` routine carries the `WorldGen.destroyObject`
/// entry guard and wraps its kill loop in the flag. The multi-tile object
/// checks do (`Check1x2` :43770, `Check2x1` :47433, `Check3x2` :49678,
/// `CheckSunflower` :54270, `CheckPot` :57352, `CheckChest` :58511,
/// `CheckDoorOpen` :87933, `CheckDoorClosed` :88027); `CheckAlch` :46425,
/// `CheckOnTable1x1` :43941 and `CheckPile`'s 1x1 body (:47335) have neither. `CheckPile` hands its
/// 2x1 variant (`frameY == 18` - the echo 649 is not in the
/// registry) to the guarded `Check2x1`, so only the 1x1 pile runs unwrapped.
fn destroy_object_guarded(cell: &Tile) -> bool {
    match cell.kind {
        // The 1x1 checks and inline arms carry no `if (destroyObject) return;`
        // entry gate (`Check1x1` :45675, `CheckGolf1x1` :45698, `CheckDye`
        // :54336, `CheckRockGolemHead` :54361, 324 :86772, 81 :87397) — they
        // run even inside another check's destroy loop.
        13 | 33 | 49 | 50 | 78 | 82 | 83 | 84 | 174 | 372 | 646 | 707 | 36 | 135 | 141 | 210
        | 239 | 428 | 593 | 624 | 650 | 656 | 700 | 701 | 476 | 494 | 227 | 579 | 324 | 81
        // Inline `TileFrameImportant` arms carry no `destroyObject` entry
        // gate: the multi-directional 129/149/178, the drip family
        // (`IsADripTile`), the 630/631 blocker and the 723/724 anchor.
        // `CheckStalactiteEcho` (:39309-39348) also has no entry gate; it
        // wraps only its own kill loop in the flag (handled at the call site).
        | 129 | 149 | 178 | 373 | 374 | 375 | 461 | 709 | 630 | 631 | 723 | 724 | 693 | 694 => false,
        185 => cell.frame_y == 18,
        _ => true,
    }
}

/// Kills a plan's cells — one recursive `KillTile` per cell — and folds every
/// nested record into `kill`: a nested `KillTile` runs the full cascade in the
/// C#, so its drops, pot loot, herb rolls and pile loot all surface.
fn kill_plan_cells(
    world: &mut World,
    cells: &[(i32, i32)],
    destroy_object: &mut bool,
    kill: &mut TileKill,
    rng: &mut UnifiedRandom,
    chest_holds_items: &dyn Fn(i32, i32) -> bool,
) {
    for &(mx, my) in cells {
        // B3-19 — the kill loop's nested `KillTile` calls run with the C#
        // default `noItem: false` (the `Check*` destroy loops pass no
        // suppression), so a `noItem` break still drops the object cells'
        // own loot.
        //
        // ED-09 — the pre-kill cell (kind + frames) is recorded so the app can
        // resolve this nested `KillTile`'s `KillTile_DropItems` arm; plants
        // killed by a support break previously dropped nothing.
        let pre = world.tile(mx, my).filter(|t| t.active()).copied();
        // `CheckSign` / `Check1x2Top` pre-drop a STOCKING tile entity's item
        // BEFORE their `KillTile` loop (`WorldGen.cs:44105-44112` /
        // `:47228-47235`): the nested `KillTile` then sees `stack == 0`, skips
        // its own `te_item_break` early return and destroys the cell (the C#
        // TE arm `:64284-64301`). Without this the first stocked cell reaches
        // `te_item_break`, returns `survived` and the rest of the object stays
        // standing.
        if *destroy_object {
            if let Some(pre) = pre {
                if matches!(pre.kind, 395 | 471 | 520 | 698) {
                    if let Some(drop) = te_item_break(world, &pre, mx, my) {
                        kill.object_drops.push(drop);
                    }
                }
            }
        }
        if let Some(inner) = kill_tile_cascading(
            world,
            mx,
            my,
            false,
            destroy_object,
            rng,
            chest_holds_items,
            None,
        ) {
            if !inner.survived {
                if let Some(pre) = pre {
                    kill.cell_kills.push(CellKillEvent {
                        x: mx,
                        y: my,
                        kind: pre.kind,
                        frame_x: pre.frame_x,
                        frame_y: pre.frame_y,
                    });
                }
            }
            // c2987 (same defect class): fold every channel, not the 15-field
            // hand copy (which lost `ghost_summons`).
            merge_cascade_record(kill, inner);
        }
    }
}

/// `WorldGen.SetBoulderSolidity`'s tile set (`WorldGen.cs:11035-11046`) — the
/// nine boulder kinds `Liquid.tilesIgnoreWater` (`Liquid.cs:69-73`) strips
/// alongside the grate 546 (the pass-local copy of `liquid.rs`'s set).
const BOULDER_SOLIDS: [u16; 9] = [138, 484, 664, 711, 712, 713, 714, 715, 716];

/// `WorldGen.SolidTile(Tile)` (`WorldGen.cs:70717-70734`, the indexed
/// overload :70872-70893): an `nactive` (active, non-actuated), solid,
/// non-solidTop, non-halfBrick, slopeless tile. Out-of-world cells are not
/// solid (the C# try/catch turns the OOB into `false`).
pub fn solid_tile(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    // The open `Liquid.tilesIgnoreWater(ignoreSolids: true)` window
    // (`Liquid.cs:69-73`): the grate 546 and the nine boulder kinds are
    // `Main.tileSolid = false` for its duration (the ShimmerCleanUp
    // Shimmerator, `WorldGen.cs:35162`/`:35205`).
    if world.ignore_solids && (t.kind == 546 || BOULDER_SOLIDS.contains(&t.kind)) {
        return false;
    }
    // `Main.tileSolid[484]` live slot (`World::tile_solid_484`): the gen
    // settle tails clear the RollingCactus 484 (`WorldGen.cs:16303`/`:21484`).
    if t.kind == 484 && !world.tile_solid_484 {
        return false;
    }
    // `Main.tileSolid[137]` live slot (`World::tile_solid_137`): the
    // JungleShrines tail clears it (`WorldGen.cs:16223`) and SmoothWorld
    // restores it (`:16706`).
    if t.kind == 137 && !world.tile_solid_137 {
        return false;
    }
    // `Main.tileSolid[190]`/`[192]` live slots: SmoothWorld clears both
    // (`:16707-16708`), Piles restores both (`:19608-19609`).
    // `Main.tileSolid[10]`/`[191]` live slots (`A06-0037`):
    // `Liquid.worldGenTilesIgnoreWater` clears both for the gen settle pass
    // (`Liquid.cs:75-81`), restored by the `:16302`/`:21483` tail.
    // `Main.tileSolid[659]` live slot (`World::tile_solid_659`): Reset clears
    // ShimmerBlock for the whole pass loop (`:11511`).
    if (t.kind == 10 && !world.tile_solid_10)
        || (t.kind == 191 && !world.tile_solid_191)
        || (t.kind == 190 && !world.tile_solid_190)
        || (t.kind == 192 && !world.tile_solid_192)
        || (t.kind == 659 && !world.tile_solid_659)
    {
        return false;
    }
    t.active()
        && !t.inactive()
        && td::TILE_SOLID.has(t.kind)
        && !td::TILE_SOLID_TOP.has(t.kind)
        && !t.half_brick()
        && t.slope() == 0
}

/// `WorldGen.SolidTileAllowBottomSlope` (`WorldGen.cs:70928`): an
/// active, non-actuated, solid or solidTop, non-halfBrick tile whose top is
/// not a slope — except a platform whose frame is a proper top
/// (`PlatformProperTopFrame`). Out-of-world and never-initialized cells count
/// as solid (`InWorld`/null → `true` — vanilla quirk, kept 1:1).
pub(crate) fn solid_tile_allow_bottom_slope(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return true;
    };
    // The `Liquid.tilesIgnoreWater` window strips the grate/boulders from
    // `Main.tileSolid` (`Liquid.cs:69-73`), so this overload sees them too.
    if world.ignore_solids && (t.kind == 546 || BOULDER_SOLIDS.contains(&t.kind)) {
        return false;
    }
    // `Main.tileSolid[484]` live slot (`World::tile_solid_484`): the gen
    // settle tails clear the RollingCactus 484 (`WorldGen.cs:16303`/`:21484`).
    if t.kind == 484 && !world.tile_solid_484 {
        return false;
    }
    // `Main.tileSolid[137]` live slot (`World::tile_solid_137`): the
    // JungleShrines tail clears it (`WorldGen.cs:16223`) and SmoothWorld
    // restores it (`:16706`).
    if t.kind == 137 && !world.tile_solid_137 {
        return false;
    }
    // `Main.tileSolid[190]`/`[192]` live slots: SmoothWorld clears both
    // (`:16707-16708`), Piles restores both (`:19608-19609`).
    // `Main.tileSolid[10]`/`[191]` live slots (`A06-0037`):
    // `Liquid.worldGenTilesIgnoreWater` clears both for the gen settle pass
    // (`Liquid.cs:75-81`), restored by the `:16302`/`:21483` tail.
    // `Main.tileSolid[659]` live slot (`World::tile_solid_659`): Reset clears
    // ShimmerBlock for the whole pass loop (`:11511`).
    if (t.kind == 10 && !world.tile_solid_10)
        || (t.kind == 191 && !world.tile_solid_191)
        || (t.kind == 190 && !world.tile_solid_190)
        || (t.kind == 192 && !world.tile_solid_192)
        || (t.kind == 659 && !world.tile_solid_659)
    {
        return false;
    }
    t.active()
        && (td::TILE_SOLID.has(t.kind) || td::TILE_SOLID_TOP.has(t.kind))
        && (!t.top_slope()
            || (td::SET_PLATFORMS.has(t.kind)
                && crate::torch::platform_proper_top_frame(t.frame_x)))
        && !t.half_brick()
        && !t.inactive()
}

/// `WorldGen.SolidTileAllowTopSlope` (`WorldGen.cs:71081-71099`): an active,
/// non-actuated solid (or planter-box 380) tile whose BOTTOM is not a slope —
/// a platform passes only as a half-brick. An out-of-range read throws into
/// the `catch` → false (no `InWorld` guard here, unlike the bottom-slope
/// variant); the port's dense array has no in-world null case.
pub(crate) fn solid_tile_allow_top_slope(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    // c2990 — the `Liquid.tilesIgnoreWater` window strips the grate 546 and
    // the boulders from `Main.tileSolid` (`Liquid.cs:69-73`), and the C# reads
    // `Main.tileSolid[tile.type]` (`WorldGen.cs:71090`).
    if world.ignore_solids && (t.kind == 546 || BOULDER_SOLIDS.contains(&t.kind)) {
        return false;
    }
    // `Main.tileSolid[484]` live slot (`World::tile_solid_484`): the gen
    // settle tails clear the RollingCactus 484 (`WorldGen.cs:16303`/`:21484`).
    if t.kind == 484 && !world.tile_solid_484 {
        return false;
    }
    // `Main.tileSolid[137]` live slot (`World::tile_solid_137`): the
    // JungleShrines tail clears it (`WorldGen.cs:16223`) and SmoothWorld
    // restores it (`:16706`).
    if t.kind == 137 && !world.tile_solid_137 {
        return false;
    }
    // `Main.tileSolid[190]`/`[192]` live slots: SmoothWorld clears both
    // (`:16707-16708`), Piles restores both (`:19608-19609`).
    // `Main.tileSolid[10]`/`[191]` live slots (`A06-0037`):
    // `Liquid.worldGenTilesIgnoreWater` clears both for the gen settle pass
    // (`Liquid.cs:75-81`), restored by the `:16302`/`:21483` tail.
    // `Main.tileSolid[659]` live slot (`World::tile_solid_659`): Reset clears
    // ShimmerBlock for the whole pass loop (`:11511`).
    if (t.kind == 10 && !world.tile_solid_10)
        || (t.kind == 191 && !world.tile_solid_191)
        || (t.kind == 190 && !world.tile_solid_190)
        || (t.kind == 192 && !world.tile_solid_192)
        || (t.kind == 659 && !world.tile_solid_659)
    {
        return false;
    }
    t.active()
        && (td::TILE_SOLID.has(t.kind) || t.kind == 380)
        && ((!td::SET_PLATFORMS.has(t.kind) && !t.bottom_slope())
            || (td::SET_PLATFORMS.has(t.kind) && t.half_brick()))
        && !t.inactive()
}

/// `WorldGen.SolidTileAllowLeftSlope` (`WorldGen.cs:71101-71119`): an active,
/// non-actuated solid, non-platform, non-halfBrick tile whose RIGHT is not a
/// slope (`rightSlope` = slope 1 or 3, `Tile.cs:320-328`). OOB → false (the
/// `catch`).
pub(crate) fn solid_tile_allow_left_slope(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    // c2990 — `Main.tileSolid` is stripped by `Liquid.tilesIgnoreWater`
    // (`Liquid.cs:69-73`); the C# reads `Main.tileSolid[tile.type]`
    // (`WorldGen.cs:71110`).
    if world.ignore_solids && (t.kind == 546 || BOULDER_SOLIDS.contains(&t.kind)) {
        return false;
    }
    // `Main.tileSolid[484]` live slot (`World::tile_solid_484`): the gen
    // settle tails clear the RollingCactus 484 (`WorldGen.cs:16303`/`:21484`).
    if t.kind == 484 && !world.tile_solid_484 {
        return false;
    }
    // `Main.tileSolid[137]` live slot (`World::tile_solid_137`): the
    // JungleShrines tail clears it (`WorldGen.cs:16223`) and SmoothWorld
    // restores it (`:16706`).
    if t.kind == 137 && !world.tile_solid_137 {
        return false;
    }
    // `Main.tileSolid[190]`/`[192]` live slots: SmoothWorld clears both
    // (`:16707-16708`), Piles restores both (`:19608-19609`).
    // `Main.tileSolid[10]`/`[191]` live slots (`A06-0037`):
    // `Liquid.worldGenTilesIgnoreWater` clears both for the gen settle pass
    // (`Liquid.cs:75-81`), restored by the `:16302`/`:21483` tail.
    // `Main.tileSolid[659]` live slot (`World::tile_solid_659`): Reset clears
    // ShimmerBlock for the whole pass loop (`:11511`).
    if (t.kind == 10 && !world.tile_solid_10)
        || (t.kind == 191 && !world.tile_solid_191)
        || (t.kind == 190 && !world.tile_solid_190)
        || (t.kind == 192 && !world.tile_solid_192)
        || (t.kind == 659 && !world.tile_solid_659)
    {
        return false;
    }
    t.active()
        && td::TILE_SOLID.has(t.kind)
        && !t.half_brick()
        && !matches!(t.slope(), 1 | 3)
        && !td::SET_PLATFORMS.has(t.kind)
        && !t.inactive()
}

/// `WorldGen.SolidTileAllowRightSlope` (`WorldGen.cs:71121-71139`): the mirror
/// of [`solid_tile_allow_left_slope`] — the LEFT side must not be a slope
/// (`leftSlope` = slope 2 or 4, `Tile.cs:310-318`).
pub(crate) fn solid_tile_allow_right_slope(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    // c2990 — `Main.tileSolid` is stripped by `Liquid.tilesIgnoreWater`
    // (`Liquid.cs:69-73`); the C# reads `Main.tileSolid[tile.type]`
    // (`WorldGen.cs:71130`).
    if world.ignore_solids && (t.kind == 546 || BOULDER_SOLIDS.contains(&t.kind)) {
        return false;
    }
    // `Main.tileSolid[484]` live slot (`World::tile_solid_484`): the gen
    // settle tails clear the RollingCactus 484 (`WorldGen.cs:16303`/`:21484`).
    if t.kind == 484 && !world.tile_solid_484 {
        return false;
    }
    // `Main.tileSolid[137]` live slot (`World::tile_solid_137`): the
    // JungleShrines tail clears it (`WorldGen.cs:16223`) and SmoothWorld
    // restores it (`:16706`).
    if t.kind == 137 && !world.tile_solid_137 {
        return false;
    }
    // `Main.tileSolid[190]`/`[192]` live slots: SmoothWorld clears both
    // (`:16707-16708`), Piles restores both (`:19608-19609`).
    // `Main.tileSolid[10]`/`[191]` live slots (`A06-0037`):
    // `Liquid.worldGenTilesIgnoreWater` clears both for the gen settle pass
    // (`Liquid.cs:75-81`), restored by the `:16302`/`:21483` tail.
    // `Main.tileSolid[659]` live slot (`World::tile_solid_659`): Reset clears
    // ShimmerBlock for the whole pass loop (`:11511`).
    if (t.kind == 10 && !world.tile_solid_10)
        || (t.kind == 191 && !world.tile_solid_191)
        || (t.kind == 190 && !world.tile_solid_190)
        || (t.kind == 192 && !world.tile_solid_192)
        || (t.kind == 659 && !world.tile_solid_659)
    {
        return false;
    }
    t.active()
        && td::TILE_SOLID.has(t.kind)
        && !t.half_brick()
        && !matches!(t.slope(), 2 | 4)
        && !td::SET_PLATFORMS.has(t.kind)
        && !t.inactive()
}

/// The destruction plan of one `Check*` routine: the object cells to
/// `KillTile` (active cells of the object's type — the exact cell guard each
/// C# kill loop applies), the drop vanilla would spawn (`None` for checks
/// whose loot is per-cell `KillTile_GetItemDrops`, an event, or RNG-deferred —
/// `check_alch`/`check_pot`/`check_pile*`/the piles) and the pot-loot event.
struct CheckPlan {
    drop: Option<ObjectDrop>,
    cells: Vec<(i32, i32)>,
    pot_event: Option<PotEvent>,
    herb_event: Option<HerbEvent>,
    pile_event: Option<PileLootEvent>,
    /// `CheckChand`'s Pigronata loot block (`WorldGen.cs:52880-52963`) — a
    /// `Check*`-level `Item.NewItem` family, at the trigger cell and NOT
    /// `noItem`-gated (the pot/pile convention). W4-f41.
    pigronata_event: Option<PigronataEvent>,
    /// `CheckJunglePlant`'s 238 arm (`WorldGen.cs:48473-48492`) — the
    /// Plantera summon request, recorded before the kill loop.
    bulb_summon: Option<BulbSummonEvent>,
    /// The `Check*` tail's `TileFrame` ring — only the checks that CLOSE with
    /// one in C# (`Check3x2` `WorldGen.cs:50362-50370`, `Check3x4`
    /// :50161-50168, `Check4x2` :47499-47506, `Check2x2` :49268-49274,
    /// `CheckChand` :52969-52975; the others — CheckOnTable1x1, Check1xX,
    /// Check2xX, Check1x2Top, Check3x3, CheckChest — have no tail, so their
    /// remainders float until a later break, the vanilla deferred-pop
    /// semantics).
    ring: Option<((i32, i32), (i32, i32))>,
    /// The check's own break sound (W4-c14): `(legacy id, style)` played at
    /// the CHECKED cell after the kill loop - `CheckOrb`'s tail
    /// (`WorldGen.cs:54335-54342`) and `Check2x1`'s piggy arm (`:47235`).
    sound: Option<(u16, u16)>,
    /// The check's own cue tails — `(legacy id, style, x, y)` at the C#
    /// play's trigger cell (`TileKill::check_cues`). `Default::default()`
    /// (empty) on every check that plays nothing.
    cues: Vec<(u16, u16, i32, i32)>,
}

/// The `TileFrameImportant` object dispatch (`WorldGen.cs:84962`): runs the
/// `Check*` routine for the cell's registry kind and returns its destruction
/// plan. Cell routines: 10 → `CheckDoorClosed` (:88027), 11 →
/// `CheckDoorOpen` (:87933), 13/33/49/50/78/174/372/646/707 → `CheckOnTable1x1`
/// (:43941, the group at :85604-85614), 15 → `Check1x2`
/// (:43770), 18 → `Check2x1` (:47433), 21 → `CheckChest` (:58511, via
/// `TileID.Sets.BasicChest` :85616-85619), 27 → `CheckSunflower` (:85639),
/// 28 → `CheckPot` (:85643), 34/454 → `CheckChand` (:85510-85512, decl
/// :53333), 79/90 → `Check4x2` (:47871), 82/83/84 → `CheckAlch` (the
/// `Main.tileAlch` default arm, :85830-85832), 93 → `Check1xX` (:38204),
/// 101 → `Check3x4` (:50597), 104 → `Check2xX` (:38418), 185 → `CheckPile`
/// (:85275), 219/642 → `Check3x3`'s bottom-support arm (:53599
/// — the M7-EXTRACT-1 extractinators).
///
/// W4-g34 (the cage break-drop cascade, research/204 §2): `Check3x2` (:49678)
/// now covers all 53 kinds — the table family 14/87/88/186/187, the 23 small
/// cages, the 17 furniture kinds and the echo piles / fallen log / sandcastle;
/// `Check6x3` (:50768) covers the 41 big cages; `Check1x2Top` (:47163) covers
/// the lantern + bottles + soul bottles + jar (42/270/271/572/581/660/698);
/// `Check2x2`'s default (:48397) covers the candelabra/sink + the 28 water
/// cages. Together these wire the full 92-kind cage union's break-drop.
fn check_object(
    world: &mut World,
    x: i32,
    y: i32,
    rng: &mut UnifiedRandom,
    reset_frame: bool,
    chest_holds_items: &dyn Fn(i32, i32) -> bool,
) -> Option<CheckPlan> {
    let kind = world.tile(x, y)?.kind;
    match kind {
        10 => check_door_closed(world, x, y),
        11 => check_door_open(world, x, y),
        13 | 33 | 49 | 50 | 78 | 174 | 372 | 646 | 707 => check_on_table_1x1(world, x, y),
        // `TileFrameImportant`'s sign group (`WorldGen.cs:85762-85772`):
        // `case 55/85/395/425/510/511/573: CheckSign(i, j, type)`. The 395
        // item frame is NOT routed here: its 2x2 body and the `NewItem(...,
        // 3270)` tail (`CheckSign` :43986, drop :44184) ride
        // `anchor_teardown`'s 395 arm, which a direct hit reaches; the
        // framing walk that
        // lands on a 395 cell gets `None` (routing it here without the
        // `TEItemFrame` drop would double or lose the frame item). Tombstones
        // (85) are the reported 2x2 object.
        // c2991 — `CheckSign`'s dispatch arm includes the item frame 395
        // (`WorldGen.cs:87355-87363`); its stocked-slot pre-drop rides
        // `kill_plan_cells`, the 3270 furniture drop and TE teardown ride
        // `anchor_teardown`'s 395 arm.
        55 | 85 | 395 | 425 | 510 | 511 | 573 => check_sign(world, x, y),
        29 => check_piggy(world, x, y),
        // `WorldGen.cs:85248-85252`'s TileFrameImportant arm: 12 (the
        // Heart / Life Crystal object), 31 (Shadow Orb — the crimson
        // heart is its frameX >= 36 half), 639 (Mana Crystal), 696 (the
        // placeable replica, W4-g85).
        12 | 31 | 639 | 696 => check_orb(world, x, y, rng),
        14 | 87 | 88 | 186 | 187 => check_3x2(world, x, y, kind),
        // `Check3x2`'s small-cage group (`WorldGen.cs:49234`'s support group,
        // dispatch :85976-85989 + the 391-394 range guard :85543): the 3x2
        // cages drop their cage item (:49460-49524).
        285 | 286 | 298 | 299 | 310 | 339 | 361..=364 | 391..=394 | 532 | 533 | 538 | 544 | 555
        | 556 | 582 | 619 | 629 => check_3x2(world, x, y, kind),
        // `Check3x2`'s furniture family (`WorldGen.cs:49432-49706`, dispatch
        // :85959-85989): the fixed-drop kinds (17/77/86/114/217/218/237/244/
        // 377/405/486), the style-dependent kinds (89/133/215/469/695) and the
        // altar 26 (drops nothing here — its SmashAltar ore-seeding is
        // app-wired through break_tile). The echo piles 647/648/651, the
        // fallen log 488 and the sandcastle 552 ride their own arms below.
        17 | 26 | 77 | 86 | 89 | 114 | 133 | 215 | 217 | 218 | 237 | 244 | 377 | 405 | 469 | 486
        | 695 => check_3x2(world, x, y, kind),
        // `Check3x2`'s echo piles / echo objects / fallen log / sandcastle
        // (`WorldGen.cs:49252-49269` support, :49552-49678 drops): the
        // rubblemaker/large-pile/plant-detritus echoes (647/648/651), the
        // fallen log 488 + its echo 704, the oasis echo 705, the terragrim-
        // shrine echo 706, and the sandcastle 552 (sweeps, drops nothing).
        488 | 552 | 647 | 648 | 651 | 704 | 705 | 706 => check_3x2(world, x, y, kind),
        // `Check6x3` (`WorldGen.cs:50768`, dispatch :86019-86026 + the
        // :85278 type-guard fall-through): the 41 cage kinds — 275-281
        // listed at the case, the rest routed by the default's
        // `type != 296 && …` guard falling to `goto case 275`.
        275..=281 | 296 | 297 | 309 | 358 | 359 | 413 | 414 | 542 | 550 | 551 | 553 | 554
        | 558 | 559 | 599..=612 | 632 | 640 | 643..=645 | 710 => check_6x3(world, x, y, kind),
        15 => check_chair(world, x, y),
        18 => check_bench(world, x, y),
        // B3-7: the `Check2x1` group's remaining members (16 Anvil, 134
        // Mythril Anvil, 462, 649) - `WorldGen.cs:85595-85602`.
        16 | 134 | 462 | 649 => check_2x1_generic(world, x, y, kind),
        // `Check1x2` (`WorldGen.cs:43770`, dispatch :85717-85733): the
        // saplings 20 + the other 2-tall kinds.
        20 | 216 | 338 | 390 | 493 | 497 | 590 | 595 | 615 => {
            check_1x2(world, x, y, kind, rng)
        }
        // W4-g24: the bowls (103) join the `Check2x1` dispatch group
        // (`WorldGen.cs:85595-85602` — 16/18/29/103/134/462/649). 103 rides
        // `check_bowl` (its Shatter tail `:47255` + the style drop); 16/134/
        // 462/649 are ported through `check_2x1_generic` (drops 5373-5384,
        // the anvil/safe/2x1 arms).
        103 => check_bowl(world, x, y),
        // `TileID.Sets.BasicChest` (`TileID.cs:570`): 21 and 467 both ride
        // `CheckChest` (`WorldGen.cs:85616-85619`).
        21 | 467 => check_chest(world, x, y, kind, chest_holds_items),
        27 => check_sunflower(world, x, y),
        // `:87235-87237` — `case 28: case 653: CheckPot(i, j, type)`: the
        // echo pot 653 is the same 2x2 frame with its own ground rule
        // (`SolidTileAllowBottomSlope`, :57395-57405); its style loot switch
        // (:57511-57566) stays a documented gap (no `Item.NewItem` in the
        // port's 653 path yet).
        28 | 653 => check_pot(world, x, y, kind),
        // `WorldGen.cs:85475-85480`'s TileFrameImportant arm: the 233
        // detritus + the 236/238/702 Life Fruit / bulb family ride
        // `CheckJunglePlant` (:48412).
        233 | 236 | 238 | 702 => check_jungle_plant(world, x, y, kind),
        // `:85510-85512` — `case 34: case 454: CheckChand(i, j, type)`: the
        // chandelier 34 and the Pigronata 454 share the routine (454's width
        // is 4, `:52803-52807`).
        34 | 454 => check_chandelier(world, x, y, kind),
        // M7-EXTRACT-1: the extractinators ride `Check3x3`'s bottom-support
        // arm; W4-c31: the larva 231 rides the same group. B3-11: the C#
        // group is the full `WorldGen.cs:53654-53668` literal list — the other 24
        // members (106/212/220/228/243/247/283, 300-308, 354/355, 499,
        // 406/412/452/455/491, 733) previously fell through to `None` and
        // floated when their floor broke. The break records `item: None` for
        // 231 (the `:53230-53257` case spawns gore + the Queen Bee app-side).
        // c2992: 753 (`goto case 106` at `:87120`/`:87588` → `Check3x3(753)`)
        // has the special support rule (`:53639-53653` — solid bottom slope
        // OR a non-actuated 753 below) and drops 6147 (`:53802-53804`).
        106 | 212 | 219 | 220 | 228 | 231 | 243 | 247 | 283 | 300..=308 | 354 | 355 | 499
        | 406 | 412 | 452 | 455 | 491 | 642 | 733 | 753 => {
            check_3x3_bottom(world, x, y, kind)
        }
        // `Check1x2Top` (`WorldGen.cs:47163`, dispatch :85752-85759): the
        // hanging lantern 42, the critter bottles 270/271/581/660, the soul
        // bottles 572 and the Dead-Cells display jar 698.
        42 | 270 | 271 | 572 | 581 | 660 | 698 => check_1x2_top(world, x, y),
        79 | 90 | 487 => check_bed_bathtub(world, x, y),
        82 | 83 | 84 => check_alch_plan(world, x, y),
        92 | 93 | 453 => check_lamp(world, x, y),
        // `Check2x2`'s default branch (`WorldGen.cs:48397`, dispatch
        // :85653-85659 + :85784-85798 + the 316-318 range guard :85662): the
        // candelabra 100, the sink 172 and the 28 water-cage kinds (fish bowls
        // 282/505/543/598, fairy jars 568-570, butterflies 288-295/360/580/620,
        // dragonflies 521-527, jellyfish 316-318).
        100 | 172 | 282 | 505 | 543 | 598 | 568..=570 | 288..=295 | 360 | 580 | 620 | 521..=527
        | 316..=318 => check_2x2(world, x, y),
        // B3-7: the Check2x2 default group's remaining kinds (94/95/97/98/99
        // kegs/safes/trash, 125/126, 173, 287, 319, 621/622).
        94 | 95 | 97 | 98 | 99 | 125 | 126 | 173 | 287 | 319 | 621 | 622 => {
            check_2x2(world, x, y)
        }
        // W4-g34 — the Palworld crossover 2x2 eggs (`WorldGen.cs:48573-48578`):
        // the Digtoise 751 (item 5667) and the Chillet Egg 752 (item 6142).
        // Dispatch: the inner switch lists 751/752 as a PLAIN break
        // (:85689-85691) — it falls out through the nested defaults to
        // `goto case 132` (:85927) → `Check2x2` (verified by interpreting the
        // ILSpy goto-fallthrough; the same route the 316-318 guard takes).
        // Neither kind places through an item (`itemdata` tile:None), so the
        // explicit check drop is the ONLY drop (the per-cell `by_tile`
        // fallback finds nothing — 751/752 are NOT in the empty case group).
        751 | 752 => check_2x2(world, x, y),
        // W4-f41: the party present (457) rides `Check2x2Style` (the
        // `type != 457` gate `:85649` falls through to `goto case 254`
        // `:85950-85952`, drop `case 457` -> 3749 `:52934-52935`). c27655 —
        // the pumpkin 254 is the `goto case 254` target itself (`:87545-
        // 87547` `case 254: Check2x2Style(i, j, type)`).
        254 | 457 | 96 | 441 | 468 => check_2x2_style(world, x, y, kind),
        // c2993 — the Check2x2 groups the dispatcher omitted:
        // 335/411/490/564/565/594 (`:87247-87254`) and the `goto case 132`
        // family 132/138/142/143/484/664/665/711/712 + 652/654/713-716
        // (`:87522-87546`).
        335 | 411 | 490 | 564 | 565 | 594 | 132 | 138 | 142 | 143 | 484 | 664 | 665 | 711 | 712
        | 652 | 654 | 713..=716 => check_2x2(world, x, y),
        101 | 102 | 463 | 617 => check_bookcase(world, x, y),
        // `Check2xX` (`WorldGen.cs:38418-38722`, dispatch `:87312-87339`) — the
        // full height/width family routes 378 here as well (`TileFrameImportant`
        // → `Check2xX(i, j, 378)`); the dummy support check breaks the 2x3 body
        // when a cell or its floor is gone (`:38702-38706`).
        378 => check_training_dummy(world, x, y),
        // `WorldGen.cs:87098-87100` — `case 334: CheckWeaponsRack(i, j)` for the
        // old 3x3 weapons rack (pre-1.4 tile; its stored weapon lives in
        // `frameX`, see `weapons_rack_334_break`).
        334 => check_weapons_rack(world, x, y),
        // c2991 — the Check1x1 / CheckGolf1x1 / CheckDye / CheckRockGolemHead
        // dispatch arms (`TileFrameImportant` `WorldGen.cs:87161-87177`,
        // `:86753-86784`, `:87301-87423`).
        36 | 135 | 141 | 210 | 239 | 428 | 593 | 624 | 650 | 656 | 700 | 701 => {
            check_1x1(world, x, y, kind)
        }
        476 | 494 => check_golf_1x1(world, x, y),
        227 => check_dye(world, x, y),
        579 => check_rock_golem_head(world, x, y),
        324 => check_bottom_slope_echo(world, x, y),
        // `:87397-87422` — the 81 inline arm (nothing above, solid non-half
        // brick/top-slope below).
        81 => check_81(world, x, y),
        // `:86782-86784` → `Check3x1` (:49602-49676).
        235 => check_3x1(world, x, y),
        // `:87506-87508` → `CheckGnome` (:54479-54523).
        567 => check_gnome(world, x, y),
        // `:86768-86771` → `CheckStalactiteEcho` (:39309-39354).
        693 | 694 => check_stalactite_echo(world, x, y, kind),
        // `:87375-87377` → `Check4x4` (:53518-53597).
        699 => check_4x4(world, x, y),
        // `:87094-87097` → `Check5x4` (:50696-50766).
        464 | 466 => check_5x4(world, x, y, kind),
        // `:87108-87118` → `Check2x5` (:53818-53901), `Check3x5`
        // (:53903-53981), `Check3x6` (:53983-54072).
        547 | 623 => check_2x5(world, x, y, kind),
        613 => check_3x5(world, x, y),
        548 | 614 => check_3x6(world, x, y, kind),
        // c2994 — the full `Check2xX` dispatch group (`WorldGen.cs:87312-87339`):
        // 378 keeps its dedicated dummy arm (TE kill); the other 25 kinds
        // share the height-parametrised `Check2xX` port.
        104 | 105 | 207 | 320 | 337 | 349 | 356 | 410 | 456 | 465 | 480 | 489 | 506 | 509
        | 531 | 545 | 560 | 591 | 592 | 657 | 658 | 663 | 720 | 721 | 725 => {
            check_2xx(world, x, y)
        }
        // `CheckMB` (`WorldGen.cs:51728`, dispatch :85845-85848): 35/139.
        35 | 139 => check_music_box(world, x, y, kind),
        185 => check_pile(world, x, y),
        // c2991 — the remaining `TileFrameImportant` arms.
        129 | 149 => check_multi_directional(world, x, y),
        178 => check_multi_directional_178(world, x, y, rng, reset_frame),
        373 | 374 | 375 | 461 | 709 => check_drip_tile(world, x, y),
        91 => check_banner(world, x, y),
        386 | 387 => check_trapdoor(world, x, y, kind),
        388 | 389 => check_tall_gate(world, x, y, kind),
        520 => check_food_platter(world, x, y),
        209 => check_cannon(world, x, y),
        128 | 269 => check_mannequin_frame(world, x, y, kind),
        470 | 475 | 597 => check_te_framing(world, x, y, kind),
        471 => check_weapons_rack_471(world, x, y),
        171 => check_xmas_tree(world, x, y),
        530 => check_oasis_plant(world, x, y),
        240 | 440 => check_painting_3x3(world, x, y, kind),
        245 => check_painting_2x3(world, x, y),
        246 => check_painting_3x2(world, x, y),
        241 => check_painting_4x3(world, x, y),
        242 => check_painting_6x4(world, x, y),
        376 | 443 | 444 | 485 => check_super(world, x, y, kind),
        630 | 631 => check_stinkbug_blocker(world, x, y),
        723 | 724 => check_anchor(world, x, y),
        _ => None,
    }
}

/// A bare `Check*` destruction plan: no check-level drop/event/ring/sound —
/// the uniform shape of the small c2991 checks (`Check1x1`, `CheckGolf1x1`,
/// `CheckDye`, `CheckRockGolemHead`, the 324/81 inline arms).
fn simple_plan(
    drop: Option<ObjectDrop>,
    cells: Vec<(i32, i32)>,
    ring: Option<((i32, i32), (i32, i32))>,
) -> CheckPlan {
    CheckPlan {
        drop,
        cells,
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        bulb_summon: None,
        ring,
        sound: None,
        cues: Vec::new(),
    }
}

/// `WorldGen.Check1x1` (`WorldGen.cs:45675-45696`): the 1x1 needs
/// `SolidTileAllowBottomSlope` below (`:45681`); 624 additionally needs the
/// Abigail's-flower ground (`HasValidGroundForAbigailsFlowerBelowSpot`,
/// `:45686`); a boulder below kills it (`:45692`). The destruction itself is
/// the single `KillTile` (no check-level `Item.NewItem` — `drop: None`).
fn check_1x1(world: &mut World, x: i32, y: i32, kind: u16) -> Option<CheckPlan> {
    let below = *world.tile(x, y + 1)?;
    let mut broken = !solid_tile_allow_bottom_slope(world, x, y + 1);
    if !broken && kind == 624 {
        // `HasValidGroundForAbigailsFlowerBelowSpot` (`:73846-73863`): in
        // world with the 2-tile margin, the below cell active mushroom grass
        // 70 / ash grass 633 / Conversion.Grass and a bottom slope.
        let in_world = x >= 2 && x <= world.width - 3 && y >= 2 && y <= world.height - 3;
        let ground_ok = in_world
            && below.active()
            && (below.kind == 70 || below.kind == 633 || td::SET_GRASS.has(below.kind))
            && solid_tile_allow_bottom_slope(world, x, y + 1);
        if !ground_ok {
            broken = true;
        }
    }
    if !broken && td::SET_BOULDERS.has(below.kind) {
        broken = true;
    }
    if !broken {
        return None;
    }
    let cells = killable_cells(world, &[(x, y)], kind);
    Some(simple_plan(None, cells, None))
}

/// `WorldGen.CheckGolf1x1` (`WorldGen.cs:45698-45718`): the golf ball/tee
/// 476/494 must sit on a bottom slope with `frameX % 18 == 0` and
/// `frameY % 18 == 0`; otherwise `KillTile(x, y)` (no check-level drop).
fn check_golf_1x1(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let t = *world.tile(x, y)?;
    let broken = i32::from(t.frame_x) % 18 != 0
        || i32::from(t.frame_y) % 18 != 0
        || !solid_tile_allow_bottom_slope(world, x, y + 1);
    if !broken {
        return None;
    }
    let cells = killable_cells(world, &[(x, y)], t.kind);
    Some(simple_plan(None, cells, None))
}

/// `WorldGen.CheckDye` (`WorldGen.cs:54336-54359`): style 7 (hanging) needs
/// `SolidTile` above; style 6 needs a non-actuated cactus 80 below; every
/// other style needs `SolidTile` below.
fn check_dye(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let t = *world.tile(x, y)?;
    let broken = match i32::from(t.frame_x) / 34 {
        7 => !solid_tile(world, x, y - 1),
        6 => !world
            .tile(x, y + 1)
            .is_some_and(|c| crate::tileobject::nactive(c) && c.kind == 80),
        _ => !solid_tile(world, x, y + 1),
    };
    if !broken {
        return None;
    }
    let cells = killable_cells(world, &[(x, y)], t.kind);
    Some(simple_plan(None, cells, None))
}

/// `WorldGen.CheckRockGolemHead` (`WorldGen.cs:54361-54367`) — the 579 head
/// needs `SolidTileAllowBottomSlope` below.
fn check_rock_golem_head(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    if solid_tile_allow_bottom_slope(world, x, y + 1) {
        return None;
    }
    let kind = world.tile(x, y)?.kind;
    let cells = killable_cells(world, &[(x, y)], kind);
    Some(simple_plan(None, cells, None))
}

/// `TileFrameImportant`'s 324 arm (`WorldGen.cs:86772-86781`): the cell
/// breaks when the floor fails `SolidTileAllowBottomSlope` or is a boulder
/// (`InvalidTileForPilesOrSpeleothems`, `:39414-39430`).
fn check_bottom_slope_echo(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    if solid_tile_allow_bottom_slope(world, x, y + 1)
        && !invalid_tile_for_piles(world, x, y + 1)
    {
        return None;
    }
    let kind = world.tile(x, y)?.kind;
    let cells = killable_cells(world, &[(x, y)], kind);
    Some(simple_plan(None, cells, None))
}

/// `TileFrameImportant`'s 81 arm (`WorldGen.cs:87397-87422`): nothing active
/// above, and the cell below must be an active solid non-half-brick,
/// non-top-slope tile.
fn check_81(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let above_active = world.tile(x, y - 1).is_some_and(|t| t.active());
    let below = world.tile(x, y + 1).filter(|t| t.active());
    let floor_ok = below
        .is_some_and(|b| td::TILE_SOLID.has(b.kind) && !b.half_brick() && !b.top_slope());
    if !above_active && floor_ok {
        return None;
    }
    let kind = world.tile(x, y)?.kind;
    let cells = killable_cells(world, &[(x, y)], kind);
    Some(simple_plan(None, cells, None))
}

/// `WorldGen.Check3x1` (`WorldGen.cs:49602-49676`) for 235: the three cells
/// carry the style frames (`frameY == 0`), need `SolidTileAllowBottomSlope`
/// below each column, the 235 `CheckTileBreakability` veto (`:49637-49646`)
/// and drop 1263 at the trigger cell (`:49653-49656`).
fn check_3x1(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let t = *world.tile(x, y)?;
    let kind = t.kind;
    let mut rem = i32::from(t.frame_x) / 18;
    let mut style = 0;
    while rem > 2 {
        rem -= 3;
        style += 1;
    }
    let ox = x - rem;
    let style_x = style * 54;
    let mut broken = false;
    let mut region = Vec::with_capacity(3);
    for k in ox..ox + 3 {
        region.push((k, y));
        let intact = world.tile(k, y).is_some_and(|c| {
            c.active()
                && c.kind == kind
                && i32::from(c.frame_x) == (k - ox) * 18 + style_x
                && c.frame_y == 0
        });
        if !intact || !solid_tile_allow_bottom_slope(world, k, y + 1) {
            broken = true;
        }
    }
    // `:49637-49646` — the 235 veto: any cell with nonzero breakability
    // clears the flag (the C# loop assigns `flag = false` without a break).
    if broken
        && kind == 235
        && (ox..ox + 3).any(|l| check_tile_breakability(world, l, y) != 0)
    {
        broken = false;
    }
    if !broken {
        return None;
    }
    Some(simple_plan(
        Some(ObjectDrop { prefix: None,
            style,
            tile_kind: kind,
            x,
            y,
            item: Some(1263),
        }),
        killable_cells(world, &region, kind),
        Some(((ox - 1, y - 1), (ox + 3, y + 1))),
    ))
}

/// `WorldGen.CheckGnome` (`WorldGen.cs:54479-54523`): the 2-tall gnome 567
/// (frameY 0 / 20) on `SolidTileAllowBottomSlope` or a platform; a broken
/// gnome kills its 567 cells and drops the 16x32 item 4609 at `(x, num2)`.
fn check_gnome(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let mut num2 = y;
    let mut top = *world.tile(x, y)?;
    if top.frame_y > 0 {
        num2 -= 1;
        top = *world.tile(x, num2)?;
    }
    let kind = 567u16;
    let bottom = world.tile(x, num2 + 1).copied().unwrap_or_default();
    let mut flag = !(top.frame_y == 0
        && bottom.frame_y == 20
        && top.kind == kind
        && bottom.kind == kind);
    let floor_ok = solid_tile_allow_bottom_slope(world, x, num2 + 2)
        || world
            .tile(x, num2 + 2)
            .is_some_and(|t| td::SET_PLATFORMS.has(t.kind));
    if !floor_ok {
        flag = true;
    }
    if !flag {
        return None;
    }
    let mut cells = Vec::with_capacity(2);
    if world.tile(x, num2).is_some_and(|t| t.kind == kind) {
        cells.push((x, num2));
    }
    if world.tile(x, num2 + 1).is_some_and(|t| t.kind == kind) {
        cells.push((x, num2 + 1));
    }
    Some(simple_plan(
        Some(ObjectDrop { prefix: None,
            style: 0,
            tile_kind: kind,
            x,
            y: num2,
            item: Some(4609),
        }),
        cells,
        None,
    ))
}

/// `WorldGen.GetStalactiteEchoDrop` (`WorldGen.cs:39356-39412`): the
/// style-band table for the echo stalactites 693/694 (`frameX / 18`).
fn stalactite_echo_drop(style: i32) -> i32 {
    if style < 3 {
        664
    } else if style < 6 {
        3
    } else if style < 9 {
        150
    } else if style < 12 {
        1124
    } else if style < 15 {
        409
    } else if style < 18 {
        61
    } else if style < 21 {
        836
    } else if style < 24 {
        3271
    } else if style < 27 {
        3086
    } else if style < 30 {
        3081
    } else if style < 33 {
        834
    } else if style < 36 {
        833
    } else if style < 39 {
        835
    } else {
        0
    }
}

/// `WorldGen.CheckStalactiteEcho` (`WorldGen.cs:39309-39354`) for 693/694:
/// the `num = (type != 694) ? 1 : 2` column with `frameY < num * 18` being
/// the hanging (top-support, `SolidTileAllowTopSlope`) variant and the rest
/// the rising (bottom-support) one; the cells must agree on kind/frameX and
/// carry `num3 + 18*k` frameY; a broken echo kills its cells inside
/// `destroyObject` and drops the 16x32 style item at the trigger cell.
fn check_stalactite_echo(world: &mut World, x: i32, y: i32, kind: u16) -> Option<CheckPlan> {
    let tile = *world.tile(x, y)?;
    let num = if kind == 694 { 2 } else { 1 };
    let flag = i32::from(tile.frame_y) < num * 18;
    let style = i32::from(tile.frame_x) / 18;
    let num2 = y - (i32::from(tile.frame_y) % (num * 18)) / 18;
    let num3 = if flag { 0 } else { 18 * num };
    let j2 = if flag { num2 - 1 } else { num2 + num };
    let mut broken = if flag {
        !solid_tile_allow_top_slope(world, x, j2)
    } else {
        !solid_tile_allow_bottom_slope(world, x, j2)
    };
    if !broken {
        let mut num5 = 0;
        for num4 in num2..num2 + num {
            let ok = world.tile(x, num4).is_some_and(|t| {
                t.kind == kind
                    && t.frame_x == tile.frame_x
                    && i32::from(t.frame_y) == num3 + num5
            });
            if !ok {
                broken = true;
                break;
            }
            num5 += 18;
        }
    }
    if !broken {
        return None;
    }
    let region: Vec<(i32, i32)> = (num2..num2 + num).map(|row| (x, row)).collect();
    let drop = stalactite_echo_drop(style);
    Some(simple_plan(
        (drop != 0).then(|| ObjectDrop { prefix: None,
            style,
            tile_kind: kind,
            x,
            y,
            item: Some(drop),
        }),
        killable_cells(world, &region, kind),
        None,
    ))
}

/// One `CheckWxH`-style grid object: the origin/style decode
/// (`frameX / 18` reduced mod `width`; `frameY` wrap/row), the full grid
/// frame check, the `SolidTileAllowBottomSlope` floor row and the
/// `(width+2) x (height+2)` single-cell `TileFrame` ring share one shape
/// across `Check2x5` (:53818), `Check3x5` (:53903), `Check3x6` (:53983),
/// `Check4x4` (:53518) and `Check5x4` (:50696). `frame_y_wrap > 0` reduces
/// the origin row by `% wrap / 18`; `style_in_frame_y` adds the
/// `frameY / wrap * wrap` style band (Check4x4). `drop_item` is the
/// check-level `Item.NewItem` at the trigger cell.
fn check_grid_object(
    world: &mut World,
    x: i32,
    y: i32,
    kind: u16,
    width: i32,
    height: i32,
    frame_y_wrap: i32,
    style_in_frame_y: bool,
    drop_item: Option<i32>,
) -> Option<CheckPlan> {
    let t = *world.tile(x, y)?;
    let frame_x = i32::from(t.frame_x);
    let frame_y = i32::from(t.frame_y);
    let mut rem = frame_x / 18;
    let mut style = 0;
    while rem >= width {
        rem -= width;
        style += 1;
    }
    let ox = x - rem;
    let style_x = style * width * 18;
    let style_y = if style_in_frame_y && frame_y_wrap > 0 {
        frame_y / frame_y_wrap * frame_y_wrap
    } else {
        0
    };
    let oy = if frame_y_wrap > 0 {
        y - (frame_y % frame_y_wrap) / 18
    } else {
        y - frame_y / 18
    };
    let mut broken = false;
    let mut region = Vec::with_capacity((width * height) as usize);
    for k in ox..ox + width {
        for l in oy..oy + height {
            region.push((k, l));
            let expected = (
                ((k - ox) * 18 + style_x) as i16,
                ((l - oy) * 18 + style_y) as i16,
            );
            let intact = world
                .tile(k, l)
                .is_some_and(|c| c.active() && c.kind == kind && (c.frame_x, c.frame_y) == expected);
            if !intact {
                broken = true;
            }
        }
        if !solid_tile_allow_bottom_slope(world, k, oy + height) {
            broken = true;
        }
    }
    if !broken {
        return None;
    }
    Some(simple_plan(
        drop_item.map(|item| ObjectDrop { prefix: None,
            style,
            tile_kind: kind,
            x,
            y,
            item: Some(item),
        }),
        killable_cells(world, &region, kind),
        Some(((ox - 1, oy - 1), (ox + width, oy + height))),
    ))
}

/// `WorldGen.Check4x4` (`WorldGen.cs:53518-53597`) for 699: the 4x4 with the
/// `frameY / 72` style row, drops the 40x32 item 5482 at the trigger cell.
fn check_4x4(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let kind = world.tile(x, y)?.kind;
    check_grid_object(world, x, y, kind, 4, 4, 72, true, Some(5482))
}

/// `WorldGen.Check5x4` (`WorldGen.cs:50696-50766`) for 464/466: the 5x4
/// style-grid (`frameX` style stride 90, `frameY / 18` row) dropping 3814 /
/// 3816 at the trigger cell.
fn check_5x4(world: &mut World, x: i32, y: i32, kind: u16) -> Option<CheckPlan> {
    let item = match kind {
        464 => Some(3814),
        466 => Some(3816),
        _ => None,
    };
    check_grid_object(world, x, y, kind, 5, 4, 0, false, item)
}

/// `WorldGen.Check2x5` (`WorldGen.cs:53818-53901`) for 547/623: the 2x5
/// with the `frameY % 80` origin row; drops `4430 + style` / `5081 + style`.
fn check_2x5(world: &mut World, x: i32, y: i32, kind: u16) -> Option<CheckPlan> {
    let t = *world.tile(x, y)?;
    let style = (i32::from(t.frame_x) / 18) / 2;
    let item = match kind {
        547 => Some(4430 + style),
        623 => Some(5081 + style),
        _ => None,
    };
    check_grid_object(world, x, y, kind, 2, 5, 80, false, item)
}

/// `WorldGen.Check3x5` (`WorldGen.cs:53903-53981`) for 613: the 3x5 with the
/// `frameY % 90` origin row; drops `4904 + style`.
fn check_3x5(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let kind = world.tile(x, y)?.kind;
    let t = *world.tile(x, y)?;
    let style = (i32::from(t.frame_x) / 18) / 3;
    check_grid_object(world, x, y, kind, 3, 5, 90, false, Some(4904 + style))
}

/// `WorldGen.Check3x6` (`WorldGen.cs:53983-54072`) for 548/614: the 3x6 with
/// the `frameY % 96` origin row; 548 drops `4902 + style - 7` for style >= 7
/// else `4435 + style`, 614 drops 4906.
fn check_3x6(world: &mut World, x: i32, y: i32, kind: u16) -> Option<CheckPlan> {
    let t = *world.tile(x, y)?;
    let style = (i32::from(t.frame_x) / 18) / 3;
    let item = match kind {
        548 => Some(if style >= 7 {
            4902 + style - 7
        } else {
            4435 + style
        }),
        614 => Some(4906),
        _ => None,
    };
    check_grid_object(world, x, y, kind, 3, 6, 96, false, item)
}

/// `AnchorType` bit flags (`AnchorType.cs:6-21`).
const A_SOLID_TILE: u32 = 1;
const A_SOLID_WITH_TOP: u32 = 2;
const A_SOLID_SIDE: u32 = 8;
const A_EMPTY_TILE: u32 = 0x40;
const A_SOLID_BOTTOM: u32 = 0x80;

/// `WorldGen.AnchorValid` (`WorldGen.cs:52373-52419`): the anchor tile test
/// for `CheckTileAnchors` (SolidTile/SolidBottom/SolidWithTop/Table/
/// SolidSide/EmptyTile).
fn anchor_valid(t: Tile, anchor: u32) -> bool {
    let mut flag = false;
    if crate::tileobject::nactive(&t) {
        if anchor & A_SOLID_TILE != 0
            && td::TILE_SOLID.has(t.kind)
            && !td::TILE_SOLID_TOP.has(t.kind)
            && !crate::torch::no_attach_pub(t.kind)
            && crate::tileobject::block_type(&t) == 0
        {
            flag = true;
        }
        if anchor & A_SOLID_BOTTOM != 0
            && ((td::TILE_SOLID.has(t.kind)
                && (!td::TILE_SOLID_TOP.has(t.kind)
                    || (td::SET_PLATFORMS.has(t.kind) && (t.half_brick() || t.top_slope()))))
                || t.top_slope()
                || t.half_brick())
            && !td::SET_NOT_REALLY_SOLID.has(t.kind)
            && !t.bottom_slope()
        {
            flag = true;
        }
        if !flag && (anchor & A_SOLID_WITH_TOP != 0 || anchor & 4 != 0) {
            if td::SET_PLATFORMS.has(t.kind) {
                let n = i32::from(t.frame_x) / crate::torch::PLATFORM_FRAME_WIDTH;
                if (!t.half_brick() && (0..=7).contains(&n))
                    || (12..=16).contains(&n)
                    || (25..=26).contains(&n)
                {
                    flag = true;
                }
            } else if td::TILE_SOLID.has(t.kind) && td::TILE_SOLID_TOP.has(t.kind) {
                flag = true;
            }
        }
        if !flag
            && anchor & 4 != 0
            && !td::SET_PLATFORMS.has(t.kind)
            && crate::tileobject::is_table(t.kind)
            && crate::tileobject::block_type(&t) == 0
        {
            flag = true;
        }
        if !flag
            && anchor & A_SOLID_SIDE != 0
            && td::TILE_SOLID.has(t.kind)
            && !td::TILE_SOLID_TOP.has(t.kind)
        {
            let bt = crate::tileobject::block_type(&t);
            if bt == 4 || bt == 5 {
                flag = true;
            }
        }
    } else if !flag && anchor & A_EMPTY_TILE != 0 {
        flag = true;
    }
    flag
}

/// `WorldGen.CheckTileAnchors` (`WorldGen.cs:52340-52371`): mode 1 checks
/// the left/right anchor columns, mode 2 the top/bottom anchor rows.
fn check_tile_anchors(
    world: &World,
    sx: i32,
    sy: i32,
    w: i32,
    h: i32,
    mode: i32,
    anchor: u32,
) -> bool {
    if mode & 1 == 1 {
        for i in sy..sy + h {
            for ax in [sx - 1, sx + w] {
                if !anchor_valid(world.tile(ax, i).copied().unwrap_or_default(), anchor) {
                    return false;
                }
            }
        }
    }
    if mode & 2 == 2 {
        for j in sx..sx + w {
            for ay in [sy - 1, sy + h] {
                if !anchor_valid(world.tile(j, ay).copied().unwrap_or_default(), anchor) {
                    return false;
                }
            }
        }
    }
    true
}

/// `WorldGen.CheckTileFrames` (`WorldGen.cs:52324-52338`): every grid cell
/// active, of `kind`, with the style/column/row frames.
#[allow(clippy::too_many_arguments)]
fn check_tile_frames(
    world: &World,
    kind: u16,
    sx: i32,
    sy: i32,
    w: i32,
    h: i32,
    style_x: i32,
    frame_xinc: i32,
    style_y: i32,
    frame_yinc: i32,
) -> bool {
    for i in 0..w {
        for j in 0..h {
            let ok = world.tile(sx + i, sy + j).is_some_and(|c| {
                c.active()
                    && c.kind == kind
                    && i32::from(c.frame_x) == style_x * w * frame_xinc + i * frame_xinc
                    && i32::from(c.frame_y) == style_y * h * frame_yinc + j * frame_yinc
            });
            if !ok {
                return false;
            }
        }
    }
    true
}

/// `WorldGen.ValidAnchorForMultiDirectionalTile` (`WorldGen.cs:60894-60909`).
fn valid_anchor_for_multi_directional_tile(
    world: &World,
    x: i32,
    y: i32,
    direction: i32,
) -> Option<u16> {
    let t = world.tile(x, y)?;
    if td::SET_BOULDERS.has(t.kind) || t.kind == 10 {
        return None;
    }
    let ok = match direction {
        0 => solid_tile_allow_top_slope(world, x, y),
        1 => solid_tile_allow_bottom_slope(world, x, y),
        2 => solid_tile_allow_left_slope(world, x, y),
        3 => solid_tile_allow_right_slope(world, x, y),
        _ => false,
    };
    ok.then_some(t.kind)
}

/// `WorldGen.CheckAndAdjustMultiDirectionalTile` (`WorldGen.cs:60911-60963`):
/// the direction whose neighbour is a solid, non-solid-top anchor.
fn check_and_adjust_multi_directional(world: &World, x: i32, y: i32) -> Option<i32> {
    if x < 2 || y < 2 || x >= world.width - 2 || y >= world.height - 2 {
        return None;
    }
    let below = valid_anchor_for_multi_directional_tile(world, x, y + 1, 1);
    let above = valid_anchor_for_multi_directional_tile(world, x, y - 1, 0);
    let left = valid_anchor_for_multi_directional_tile(world, x - 1, y, 2);
    let right = valid_anchor_for_multi_directional_tile(world, x + 1, y, 3);
    let solid_anchor = |k: Option<u16>| {
        k.is_some_and(|k| td::TILE_SOLID.has(k) && !td::TILE_SOLID_TOP.has(k))
    };
    if solid_anchor(below) {
        return Some(0);
    }
    if solid_anchor(left) {
        return Some(2);
    }
    if solid_anchor(right) {
        return Some(3);
    }
    if solid_anchor(above) {
        return Some(1);
    }
    None
}

/// `TileFrameImportant`'s 129/149 arm (`WorldGen.cs:86571-86601`): re-orient
/// the frameY band to the supported direction or kill the cell.
fn check_multi_directional(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let t = *world.tile(x, y)?;
    if let Some(dir) = check_and_adjust_multi_directional(world, x, y) {
        let fy = match dir {
            0 => 0,
            1 => 18,
            2 => 54,
            3 => 36,
            _ => i32::from(t.frame_y),
        };
        if let Some(c) = world.tile_mut(x, y) {
            c.frame_y = fy as i16;
        }
        None
    } else {
        Some(simple_plan(None, killable_cells(world, &[(x, y)], t.kind), None))
    }
}

/// `TileFrameImportant`'s 178 arm (`WorldGen.cs:86614-86659`): re-orient the
/// frameY band or kill; a centre `resetFrame` visit redraws the `Next(3)*18`
/// variation band, a neighbour visit keeps `frameY % 54`.
fn check_multi_directional_178(
    world: &mut World,
    x: i32,
    y: i32,
    rng: &mut UnifiedRandom,
    reset_frame: bool,
) -> Option<CheckPlan> {
    let t = *world.tile(x, y)?;
    let old_fy = i32::from(t.frame_y);
    if let Some(dir) = check_and_adjust_multi_directional(world, x, y) {
        let num21 = if reset_frame {
            rng.next_max(3) * 18
        } else {
            old_fy % 54
        };
        let num22 = match dir {
            0 if old_fy < 0 || old_fy > 36 => 0,
            1 if old_fy < 54 || old_fy > 90 => 54,
            2 if old_fy < 108 || old_fy > 144 => 108,
            3 if old_fy < 162 || old_fy > 198 => 162,
            _ => -1,
        };
        if num22 > -1 {
            if let Some(c) = world.tile_mut(x, y) {
                c.frame_y = (num22 + num21) as i16;
            }
        }
        None
    } else {
        Some(simple_plan(None, killable_cells(world, &[(x, y)], t.kind), None))
    }
}

/// `TileFrameImportant`'s `IsADripTile` arm (`WorldGen.cs:86603-86611`): the
/// drip 373-375/461/709 needs an active solid non-solidTop, non-bottom-slope
/// tile above; otherwise it is killed.
fn check_drip_tile(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let kind = world.tile(x, y)?.kind;
    let above = world.tile(x, y - 1).copied().unwrap_or_default();
    let ok = above.active()
        && !above.bottom_slope()
        && td::TILE_SOLID.has(above.kind)
        && !td::TILE_SOLID_TOP.has(above.kind);
    if ok {
        None
    } else {
        Some(simple_plan(None, killable_cells(world, &[(x, y)], kind), None))
    }
}

/// `WorldGen.CheckBanner` (`WorldGen.cs:46547-46712`) for the 3-tall banner
/// 91: cell frames, the ceiling support rule (`:46586-46605`) and the
/// style-keyed item table.
fn check_banner(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let t = *world.tile(x, y)?;
    let kind = t.kind;
    let mut row = i32::from(t.frame_y) / 18;
    let mut style_row = 0i32;
    while row >= 3 {
        row -= 3;
        style_row += 1;
    }
    let oy = y - row;
    let frame_x = i32::from(t.frame_x);
    let mut broken = false;
    let mut region = Vec::with_capacity(3);
    for i in 0..3 {
        region.push((x, oy + i));
        let ok = world.tile(x, oy + i).is_some_and(|c| {
            c.active()
                && c.kind == kind
                && i32::from(c.frame_y) == i * 18 + style_row * 18 * 3
                && i32::from(c.frame_x) == frame_x
        });
        if !ok {
            broken = true;
        }
    }
    let above = world.tile(x, oy - 1).copied().unwrap_or_default();
    if !crate::tileobject::nactive(&above) {
        broken = true;
    }
    let solidish = above.top_slope() || above.half_brick() || td::TILE_SOLID.has(above.kind);
    let top_gate = !td::TILE_SOLID_TOP.has(above.kind)
        || (td::SET_PLATFORMS.has(above.kind) && (above.half_brick() || above.top_slope()));
    let mut supported =
        solidish && top_gate && !td::SET_NOT_REALLY_SOLID.has(above.kind) && !above.bottom_slope();
    if td::SET_PLATFORMS.has(above.kind) || above.kind == 380 {
        supported = true;
    }
    if !supported {
        broken = true;
    }
    if !broken {
        return None;
    }
    let num4 = frame_x / 18 + style_row * 111;
    let item = if num4 == 315 {
        5673
    } else if num4 == 314 {
        5672
    } else if num4 == 313 {
        5651
    } else if num4 == 312 {
        5498
    } else if num4 == 311 {
        5497
    } else if num4 == 310 {
        5352
    } else if num4 >= 297 {
        4668 + num4
    } else if num4 >= 295 {
        4392 + num4
    } else if num4 >= 294 {
        4602
    } else if num4 >= 288 {
        4253 + num4
    } else if num4 >= 278 {
        3559 + num4
    } else if num4 >= 273 {
        3516 + num4
    } else if num4 >= 272 {
        3780
    } else if num4 >= 270 {
        3323 + num4
    } else if num4 >= 207 {
        3183 + num4
    } else if num4 >= 109 {
        2788 + num4
    } else if num4 >= 22 {
        1593 + num4
    } else if (10..=15).contains(&num4) {
        1441 + num4
    } else if (16..=21).contains(&num4) {
        1448 + num4
    } else if (7..=9).contains(&num4) {
        838 + num4
    } else if (4..=6).contains(&num4) {
        785 + num4
    } else {
        337 + num4
    };
    Some(CheckPlan {
        drop: Some(ObjectDrop { prefix: None,
            style: style_row,
            tile_kind: kind,
            x,
            y: oy + 1,
            item: Some(item),
        }),
        cells: killable_cells(world, &region, kind),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        ring: None,
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
    })
}

/// `WorldGen.CheckTrapDoor` (`WorldGen.cs:52129-52188`) for the open 386 and
/// closed 387: frame grid + `AnchorType.SolidTile` side anchors, whole-body
/// kill, the constant 3239 drop at the origin and the expanded single-cell
/// `TileFrame` ring.
fn check_trapdoor(world: &mut World, x: i32, y: i32, kind: u16) -> Option<CheckPlan> {
    let (w, h) = match kind {
        387 => (2, 1),
        386 => (2, 2),
        _ => return None,
    };
    let t = *world.tile(x, y)?;
    let frame_x = i32::from(t.frame_x);
    let frame_y = i32::from(t.frame_y);
    let style_x = frame_x / (w * 18);
    let style_y = frame_y / (h * 18);
    let ox = x - frame_x / 18 % w;
    let oy = y - frame_y / 18 % h;
    let mut broken =
        !check_tile_frames(world, kind, ox, oy, w, h, style_x, 18, style_y, 18);
    if kind == 387 {
        if !check_tile_anchors(world, ox, oy, w, h, 1, A_SOLID_TILE) {
            broken = true;
        }
    } else if style_x == 0 {
        if !check_tile_anchors(world, ox, oy + 1, w, 1, 1, A_SOLID_TILE) {
            broken = true;
        }
    } else if style_x == 1 && !check_tile_anchors(world, ox, oy, w, 1, 1, A_SOLID_TILE) {
        broken = true;
    }
    if !broken {
        return None;
    }
    let mut region = Vec::with_capacity((w * h) as usize);
    for i in ox..ox + w {
        for j in oy..oy + h {
            region.push((i, j));
        }
    }
    Some(CheckPlan {
        drop: Some(ObjectDrop { prefix: None,
            style: 0,
            tile_kind: kind,
            x: ox,
            y: oy,
            item: Some(3239),
        }),
        // `WorldGen.cs:52166-52171` — the C# trapdoor loop calls `KillTile(i, j)`
        // on every cell of the 2x1/2x2 rectangle with NO type guard (`KillTile`
        // only early-returns on an inactive cell, :64157-64160), so any active
        // tile inside the footprint dies, not just cells of the trapdoor kind.
        cells: region
            .iter()
            .copied()
            .filter(|&(i, j)| world.tile(i, j).is_some_and(|t| t.active()))
            .collect(),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        ring: Some(region_ring(&region)),
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
    })
}

/// `WorldGen.CheckTallGate` (`WorldGen.cs:52190-52252`) for the 1x5 tall gate
/// 388/389: the TileObjectData coordinate walk, the frame column/row test,
/// the top+bottom `SolidTile` anchors, the 3240 drop at the origin and the
/// expanded `TileFrame` ring.
fn check_tall_gate(world: &mut World, x: i32, y: i32, kind: u16) -> Option<CheckPlan> {
    let t = *world.tile(x, y)?;
    let style = i32::from(t.frame_x) / 18;
    let base = crate::tileobject::def_for_tile(kind)?;
    let def = crate::tileobject::get_tile_data(base, style, 0)?;
    let width = def.width;
    let height = def.height;
    let full_w = def.coordinate_full_width();
    let full_h = def.coordinate_full_height();
    if width <= 0 || height <= 0 || full_w <= 0 || full_h <= 0 {
        return None;
    }
    let point_y = i32::from(t.frame_y) / full_h;
    let mut i = 0i32;
    let mut num = i32::from(t.frame_y) % full_h;
    while i < height {
        let Some(hj) = def.coordinate_heights.get(i as usize).copied() else {
            break;
        };
        if num - hj >= 0 {
            num -= hj;
            i += 1;
        } else {
            break;
        }
    }
    let oy = y - i;
    let mut num2 = point_y * full_h;
    let mut broken = false;
    for j in 0..height {
        let ok = world.tile(x, oy + j).is_some_and(|c| {
            i32::from(c.frame_x) == style * full_w && i32::from(c.frame_y) == num2
        });
        if !ok {
            broken = true;
            break;
        }
        let hj = def.coordinate_heights.get(j as usize).copied().unwrap_or(16);
        num2 += hj + def.coordinate_padding;
    }
    if !broken && check_tile_anchors(world, x, oy, width, height, 2, A_SOLID_TILE) {
        return None;
    }
    let mut region = Vec::with_capacity((width * height) as usize);
    for k in x..x + width {
        for l in oy..oy + height {
            region.push((k, l));
        }
    }
    Some(CheckPlan {
        drop: Some(ObjectDrop { prefix: None,
            style,
            tile_kind: kind,
            x,
            y: oy,
            item: Some(3240),
        }),
        cells: killable_cells(world, &region, kind),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        ring: Some(region_ring(&region)),
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
    })
}

/// `WorldGen.CheckFoodPlatter` (`WorldGen.cs:82766-82790`) for 520: the
/// platter falls when the floor fails `SolidTileAllowBottomSlope`; the stocked
/// item pre-drop rides `kill_plan_cells` and the TE teardown rides
/// `anchor_teardown`'s 520 arm.
fn check_food_platter(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let kind = world.tile(x, y)?.kind;
    if solid_tile_allow_bottom_slope(world, x, y + 1) {
        return None;
    }
    Some(simple_plan(None, killable_cells(world, &[(x, y)], kind), None))
}

/// `WorldGen.CheckCannon` (`WorldGen.cs:51311-51398`) for 209: a 4x3 grid
/// whose style lives in `frameX / 72` and the frameY band in `54` steps; only
/// the two inner columns need floor support; the body is re-framed with
/// single-cell `TileFrame` walks.
fn check_cannon(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let t = *world.tile(x, y)?;
    let kind = t.kind;
    let mut col = i32::from(t.frame_x) / 18;
    let mut style_x = 0i32;
    while col >= 4 {
        style_x += 1;
        col -= 4;
    }
    let ox = x - col;
    let mut row = i32::from(t.frame_y) / 18;
    let mut style_y = 0i32;
    while row >= 3 {
        style_y += 54;
        row -= 3;
    }
    let oy = y - row;
    let mut broken = false;
    let mut region = Vec::with_capacity(12);
    for k in ox..ox + 4 {
        let fx = 72 * style_x + (k - ox) * 18;
        for l in oy..oy + 3 {
            region.push((k, l));
            let expected_fy = style_y + (l - oy) * 18;
            if world.tile(k, l).is_none_or(|c| {
                !c.active()
                    || c.kind != kind
                    || i32::from(c.frame_x) != fx
                    || i32::from(c.frame_y) != expected_fy
            }) {
                broken = true;
            }
        }
        if !solid_tile_allow_bottom_slope(world, k, oy + 3) && k != ox && k != ox + 3 {
            broken = true;
        }
    }
    if !broken {
        return None;
    }
    let item = match style_x {
        1 => 1337,
        2 => 3369,
        3 | 4 => 3664,
        _ => 928,
    };
    Some(CheckPlan {
        drop: Some(ObjectDrop { prefix: None,
            style: style_x,
            tile_kind: kind,
            x,
            y,
            item: Some(item),
        }),
        cells: killable_cells(world, &region, kind),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        ring: Some(((ox, oy), (ox + 3, oy + 2))),
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
    })
}

/// `WorldGen.CheckMan` / `CheckWoman` (`WorldGen.cs:46983-47105`) for the
/// 2x3 armour mannequins 128/269: the frameX prefix blocks (>=100) are
/// stripped, the origin decoded, the 2x3 grid frame-checked and the floor
/// under both columns tested; a break drops 498/1989 at the trigger cell.
fn check_mannequin_frame(world: &mut World, x: i32, y: i32, kind: u16) -> Option<CheckPlan> {
    let t = *world.tile(x, y)?;
    let mut col_val = i32::from(t.frame_x);
    while col_val >= 100 {
        col_val -= 100;
    }
    while col_val >= 36 {
        col_val -= 36;
    }
    let ox = x - col_val / 18;
    let oy = y - i32::from(t.frame_y) / 18;
    let mut broken = false;
    let mut region = Vec::with_capacity(6);
    for k in 0..2 {
        for l in 0..3 {
            let cx = ox + k;
            let cy = oy + l;
            region.push((cx, cy));
            let ok = world.tile(cx, cy).is_some_and(|c| {
                if !c.active() || c.kind != kind || i32::from(c.frame_y) != l * 18 {
                    return false;
                }
                let mut mx = i32::from(c.frame_x);
                while mx >= 100 {
                    mx -= 100;
                }
                if mx >= 36 {
                    mx -= 36;
                }
                mx == k * 18
            });
            if !ok {
                broken = true;
            }
        }
    }
    if !solid_tile_allow_bottom_slope(world, ox, oy + 3)
        || !solid_tile_allow_bottom_slope(world, ox + 1, oy + 3)
    {
        broken = true;
    }
    if !broken {
        return None;
    }
    let item = if kind == 128 { 498 } else { 1989 };
    Some(CheckPlan {
        drop: Some(ObjectDrop { prefix: None,
            style: 0,
            tile_kind: kind,
            x,
            y,
            item: Some(item),
        }),
        cells: killable_cells(world, &region, kind),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        ring: None,
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
    })
}

/// `TEDisplayDoll.Framing_CheckTile` (`TEDisplayDoll.cs:285-337`),
/// `TEHatRack.Framing_CheckTile` (`TEHatRack.cs:118-163`) and
/// `TETeleportationPylon.Framing_CheckTile` (`TETeleportationPylon.cs:58-109`)
/// for 470/475/597: the grid must be active of the kind and the bottom row
/// `SolidTileAllowBottomSlope`; the TE is killed in the check and the whole
/// grid dies via the plan. The furniture drop (498/1989, 3977 or the pylon
/// item) and the remaining entity teardown ride `anchor_teardown`'s arms.
fn check_te_framing(world: &mut World, x: i32, y: i32, kind: u16) -> Option<CheckPlan> {
    let t = *world.tile(x, y)?;
    let (dx, dy, w, h, te_kind) = match kind {
        470 => (
            i32::from(t.frame_x) / 18 % 2,
            i32::from(t.frame_y) / 18 % 3,
            2,
            3,
            TeKind::DisplayDoll,
        ),
        475 => (
            i32::from(t.frame_x) / 18 % 3,
            i32::from(t.frame_y) / 18 % 4,
            3,
            4,
            TeKind::HatRack,
        ),
        597 => (
            i32::from(t.frame_x) / 18 % 3,
            i32::from(t.frame_y) / 18 % 4,
            3,
            4,
            TeKind::TeleportationPylon,
        ),
        _ => return None,
    };
    let ox = x - dx;
    let oy = y - dy;
    let mut broken = false;
    let mut region = Vec::with_capacity((w * h) as usize);
    for i in ox..ox + w {
        for j in oy..oy + h {
            region.push((i, j));
            let ok = world
                .tile(i, j)
                .is_some_and(|c| c.active() && c.kind == kind);
            if !ok {
                broken = true;
            }
        }
    }
    for k in ox..ox + w {
        if !solid_tile_allow_bottom_slope(world, k, oy + h) {
            broken = true;
        }
    }
    if !broken {
        return None;
    }
    if world
        .tile_entities
        .get_at(ox as i16, oy as i16)
        .is_some_and(|e| e.kind == te_kind)
    {
        world.tile_entities.remove_at(ox as i16, oy as i16);
    }
    // c27567/c27569 — the furniture drop the C# `Framing_CheckTile` spawns
    // BEFORE its `destroyObject` kill loop: `TEDisplayDoll.cs:317-324`
    // (tile at the CHECKED cell decides 498 vs 1989), `TEHatRack.cs:150`
    // (3977), `TETeleportationPylon.cs:95-96` (style item at the origin).
    // The plan carries it (`drop_precedes_cells` true for 470/475/597) so it
    // precedes the nested cell kills.
    let drop = match kind {
        470 => Some(ObjectDrop { prefix: None,
            style: 0,
            tile_kind: 470,
            x: ox,
            y: oy,
            item: Some(if i32::from(t.frame_x) / 72 != 1 { 498 } else { 1989 }),
        }),
        475 => Some(ObjectDrop { prefix: None,
            style: 0,
            tile_kind: 475,
            x: ox,
            y: oy,
            item: Some(3977),
        }),
        _ => {
            let style = i32::from(t.frame_x) / 54;
            let item = match style {
                1 => 4875,
                2 => 4916,
                3 => 4917,
                4 => 4918,
                5 => 4919,
                6 => 4920,
                7 => 4921,
                8 => 4951,
                9 => 5652,
                10 => 5653,
                _ => 4876,
            };
            Some(ObjectDrop { prefix: None,
                style,
                tile_kind: 597,
                x: ox,
                y: oy,
                item: Some(item),
            })
        }
    };
    Some(simple_plan(
        drop,
        killable_cells(world, &region, kind),
        // No `region_ring`: C# `Framing_CheckTile` ends at `destroyObject = false`
        // (`TEDisplayDoll.cs:325-337`, `TEHatRack.cs:151-163`,
        // `TETeleportationPylon.cs:97-109`); neighbour framing comes only from
        // each inner `KillTile`'s `SquareTileFrame` while the flag is set.
        None,
    ))
}

/// `TEWeaponsRack.Framing_CheckTile` (`TEWeaponsRack.cs:74-125`) for the 3x3
/// weapons rack 471: every cell active kind 471 with a wall; the stocked
/// weapon pre-drop rides `kill_plan_cells` (`te_item_break`), the 2699
/// furniture drop + TE kill ride `anchor_teardown`'s 471 arm.
fn check_weapons_rack_471(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let t = *world.tile(x, y)?;
    let ox = x - i32::from(t.frame_x) / 18 % 3;
    let oy = y - i32::from(t.frame_y) / 18 % 3;
    let mut broken = false;
    let mut region = Vec::with_capacity(9);
    for i in ox..ox + 3 {
        for j in oy..oy + 3 {
            region.push((i, j));
            let ok = world.tile(i, j).is_some_and(|c| {
                c.active() && c.kind == 471 && c.wall > 0
            });
            if !ok {
                broken = true;
            }
        }
    }
    if !broken {
        return None;
    }
    // `TEWeaponsRack.cs:122-123` — the 2699 furniture drop (48x48 at the
    // origin) and TE kill follow the destroy loop; the plan carries the drop
    // (`drop_precedes_cells` false for 471 → after the loop) and
    // `anchor_teardown`'s 471 arm tears the entity down.
    Some(simple_plan(
        Some(ObjectDrop { prefix: None,
            style: 0,
            tile_kind: 471,
            x: ox,
            y: oy,
            item: Some(2699),
        }),
        killable_cells(world, &region, 471),
        // No `region_ring`: `TEWeaponsRack.Framing_CheckTile` ends at
        // `destroyObject = false` (`TEWeaponsRack.cs:111-125`) with no TileFrame tail.
        None,
    ))
}

/// `WorldGen.CheckXmasTree` (`WorldGen.cs:40040-40096`) for 171: the 4x8
/// raw-index frame grid, the three middle-column ground cells (`SolidTile2`),
/// the whole-tree kill and the 1873 drop at the trigger cell.
fn check_xmas_tree(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let t = *world.tile(x, y)?;
    let kind = t.kind;
    let (ox, oy) = if i32::from(t.frame_x) < 10 {
        (x - i32::from(t.frame_x), y - i32::from(t.frame_y))
    } else {
        (x, y)
    };
    let mut broken = false;
    let mut region = Vec::with_capacity(32);
    let mut col = 0i32;
    for i in ox..ox + 4 {
        let mut row = 0i32;
        for j in oy..oy + 8 {
            region.push((i, j));
            let ok_cell = match world.tile(i, j) {
                Some(c) if c.active() && c.kind == kind => {
                    !(col != 0
                        && row != 0
                        && i32::from(c.frame_x) != col
                        && i32::from(c.frame_y) != row)
                }
                _ => false,
            };
            if !ok_cell {
                broken = true;
            }
            row += 1;
        }
        col += 1;
        if i > ox && i < ox + 3 && !solid_tile2(world, i, oy + 8) {
            broken = true;
        }
    }
    if !broken {
        return None;
    }
    Some(CheckPlan {
        drop: Some(ObjectDrop { prefix: None,
            style: 0,
            tile_kind: kind,
            x,
            y,
            item: Some(1873),
        }),
        cells: killable_cells(world, &region, kind),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        ring: None,
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
    })
}

/// `WorldGen.CheckOasisPlant` (`WorldGen.cs:48080-48151`) for 530: the 3x2
/// grid needs solid sand below every column (`SolidTile` + Conversion.Sand),
/// then dies with the expanded `TileFrame` ring (no check-level drop).
fn check_oasis_plant(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let t = *world.tile(x, y)?;
    let kind = t.kind;
    let oy = y - (i32::from(t.frame_y) % 36) / 18;
    let mut col = i32::from(t.frame_x) / 18;
    let mut style = 0i32;
    while col > 2 {
        col -= 3;
        style += 1;
    }
    let ox = x - col;
    let style_x = style * 54;
    let mut broken = false;
    let mut region = Vec::with_capacity(6);
    for k in ox..ox + 3 {
        for l in oy..oy + 2 {
            region.push((k, l));
            let expected_fx = (k - ox) * 18 + style_x;
            let expected_fy = (l - oy) * 18;
            if world.tile(k, l).is_none_or(|c| {
                !c.active()
                    || c.kind != kind
                    || i32::from(c.frame_x) != expected_fx
                    || i32::from(c.frame_y) != expected_fy
            }) {
                broken = true;
            }
        }
        let floor_ok = solid_tile(world, k, oy + 2)
            && world
                .tile(k, oy + 2)
                .is_some_and(|c| td::SET_CONVERSION_SAND.has(c.kind));
        if !floor_ok {
            broken = true;
        }
    }
    if !broken {
        return None;
    }
    Some(CheckPlan {
        drop: None,
        cells: killable_cells(world, &region, kind),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        ring: Some(region_ring(&region)),
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
    })
}

/// `WorldGen.Check3x3Wall` (`WorldGen.cs:44732-45004`) for the 240/440 3x3
/// wall paintings: wall-backed 3x3 frame grid, whole-body kill and the style
/// item table. The 440 style-row-1 second item (num8) is emitted after this
/// plan's drop by `square_tile_frame_ordered` via [`painting_3x3_440_second_item`].
fn check_painting_3x3(world: &mut World, x: i32, y: i32, kind: u16) -> Option<CheckPlan> {
    let t = *world.tile(x, y)?;
    let mut col = i32::from(t.frame_x) / 18;
    let mut style_col = 0i32;
    while col >= 3 {
        col -= 3;
        style_col += 1;
    }
    let ox = x - col;
    let mut row = i32::from(t.frame_y) / 18;
    let mut style_row = 0i32;
    while row >= 3 {
        row -= 3;
        style_row += 1;
    }
    let oy = y - row;
    let style_x = style_col * 54;
    let style_y = style_row * 54;
    let mut broken = false;
    let mut region = Vec::with_capacity(9);
    for i in ox..ox + 3 {
        for j in oy..oy + 3 {
            region.push((i, j));
            let ok = world.tile(i, j).is_some_and(|c| {
                c.active()
                    && c.kind == kind
                    && c.wall > 0
                    && i32::from(c.frame_x) == style_x + (i - ox) * 18
                    && i32::from(c.frame_y) == style_y + (j - oy) * 18
            });
            if !ok {
                broken = true;
            }
        }
    }
    if !broken {
        return None;
    }
    let item = if kind == 240 {
        painting_3x3_240_item(style_col + style_row * 36)
    } else {
        let num7 = match style_col {
            0 => 3644,
            1 => 3645,
            2 => 3646,
            3 => 3647,
            4 => 3648,
            5 => 3649,
            6 => 3650,
            _ => -1,
        };
        num7
    };
    Some(CheckPlan {
        drop: (item != -1).then(|| ObjectDrop { prefix: None,
            style: style_col + style_row * 36,
            tile_kind: kind,
            x,
            y,
            item: Some(item),
        }),
        cells: killable_cells(world, &region, kind),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        ring: None,
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
    })
}

/// `Check3x3Wall`'s 440 second (`num8`) item (`WorldGen.cs:44959-44999`):
/// when the style row `num2 == 1`, the painting spawns a second item after
/// num7 from the style-column gem table. Returns `(item, style)` with the
/// plan's `style_col + style_row * 36` style convention.
fn painting_3x3_440_second_item(cell: Tile) -> Option<(i32, i32)> {
    let mut col = i32::from(cell.frame_x) / 18;
    let mut style_col = 0i32;
    while col >= 3 {
        col -= 3;
        style_col += 1;
    }
    let mut row = i32::from(cell.frame_y) / 18;
    let mut style_row = 0i32;
    while row >= 3 {
        row -= 3;
        style_row += 1;
    }
    if style_row != 1 {
        return None;
    }
    let num8 = match style_col {
        0 => 1526,
        1 => 1524,
        2 => 1525,
        3 => 1523,
        4 => 1522,
        5 => 1527,
        6 => 3643,
        _ => return None,
    };
    Some((num8, style_col + style_row * 36))
}

/// `Check3x3Wall`'s 240 item table (`WorldGen.cs:44792-44956`).
fn painting_3x3_240_item(n: i32) -> i32 {
    match n {
        37 => 1856,
        36 => 1855,
        38 => 1960,
        39 => 1961,
        40 => 1962,
        33 => 1574,
        34 => 1575,
        35 => 1576,
        18 => 1419,
        19 => 1420,
        20 => 1427,
        21 => 1428,
        54 => 2489,
        55 => 2589,
        56 => 3357,
        57 => 3358,
        58 => 3359,
        59 => 3595,
        60 => 3867,
        61 => 3866,
        62 => 3868,
        69 => 4660,
        70 => 4723,
        71 => 4724,
        72 => 4783,
        73 => 4958,
        74 => 5087,
        75 => 5108,
        94 => 5527,
        95 => 5528,
        96 => 5529,
        97 => 5632,
        98 => 5631,
        99 => 5633,
        100 => 5929,
        93 => 5490,
        92 => 5388,
        76..=91 => 5218 + n - 76,
        _ => {
            if (63..=68).contains(&n) {
                4626 + n - 63
            } else if (41..=45).contains(&n) {
                2114 + n - 41
            } else if (46..=53).contains(&n) {
                2442 + n - 46
            } else if (22..=25).contains(&n) {
                1440 + n - 22
            } else if (26..=29).contains(&n) {
                1496 + n - 26
            } else if (30..=32).contains(&n) {
                1538 + n - 30
            } else {
                1360 + n
            }
        }
    }
}

/// `WorldGen.Check2x3Wall` (`WorldGen.cs:45039-45161`) for 245.
fn check_painting_2x3(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let t = *world.tile(x, y)?;
    let kind = t.kind;
    let mut col = i32::from(t.frame_x) / 18;
    let mut style = 0i32;
    while col >= 2 {
        col -= 2;
        style += 1;
    }
    let ox = x - col;
    let oy = y - i32::from(t.frame_y) / 18;
    let style_x = style * 36;
    let mut broken = false;
    let mut region = Vec::with_capacity(6);
    for i in ox..ox + 2 {
        for j in oy..oy + 3 {
            region.push((i, j));
            let ok = world.tile(i, j).is_some_and(|c| {
                c.active()
                    && c.kind == kind
                    && c.wall > 0
                    && i32::from(c.frame_x) == style_x + (i - ox) * 18
                    && i32::from(c.frame_y) == (j - oy) * 18
            });
            if !ok {
                broken = true;
            }
        }
    }
    if !broken {
        return None;
    }
    let item = match style {
        31 => 5634,
        30 => 5530,
        29 => 5488,
        19..=28 => 5248 + style - 19,
        15..=18 => 5247,
        14 => 5246,
        13 => 5086,
        12 => 4728,
        11 => 4727,
        10 => 4726,
        9 => 4659,
        8 => 4639,
        7 => 4638,
        6 => 1577,
        5 => 1495,
        _ => 1474 + style,
    };
    Some(CheckPlan {
        drop: Some(ObjectDrop { prefix: None,
            style,
            tile_kind: kind,
            x,
            y,
            item: Some(item),
        }),
        cells: killable_cells(world, &region, kind),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        ring: None,
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
    })
}

/// `WorldGen.Check3x2Wall` (`WorldGen.cs:45196-45290`) for 246.
fn check_painting_3x2(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let t = *world.tile(x, y)?;
    let kind = t.kind;
    let mut row = i32::from(t.frame_y) / 18;
    let mut style = 0i32;
    while row >= 2 {
        row -= 2;
        style += 1;
    }
    let oy = y - row;
    let ox = x - i32::from(t.frame_x) / 18;
    let style_y = style * 36;
    let mut broken = false;
    let mut region = Vec::with_capacity(6);
    for i in ox..ox + 3 {
        for j in oy..oy + 2 {
            region.push((i, j));
            let ok = world.tile(i, j).is_some_and(|c| {
                c.active()
                    && c.kind == kind
                    && c.wall > 0
                    && i32::from(c.frame_x) == (i - ox) * 18
                    && i32::from(c.frame_y) == style_y + (j - oy) * 18
            });
            if !ok {
                broken = true;
            }
        }
    }
    if !broken {
        return None;
    }
    let item = match style {
        16 => 1541,
        17 => 1542,
        18 => 1908,
        19 => 4661,
        20 => 4729,
        21..=36 => 5258 + style - 21,
        _ => 1479 + style,
    };
    Some(CheckPlan {
        drop: Some(ObjectDrop { prefix: None,
            style,
            tile_kind: kind,
            x,
            y,
            item: Some(item),
        }),
        cells: killable_cells(world, &region, kind),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        ring: None,
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
    })
}

/// `WorldGen.Check4x3Wall` (`WorldGen.cs:45326-45382`) for 241.
fn check_painting_4x3(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let t = *world.tile(x, y)?;
    let kind = t.kind;
    let mut row = i32::from(t.frame_y) / 18;
    let mut style = 0i32;
    while row >= 3 {
        row -= 3;
        style += 1;
    }
    let oy = y - row;
    let ox = x - i32::from(t.frame_x) / 18;
    let style_y = style * 54;
    let mut broken = false;
    let mut region = Vec::with_capacity(12);
    for i in ox..ox + 4 {
        for j in oy..oy + 3 {
            region.push((i, j));
            let ok = world.tile(i, j).is_some_and(|c| {
                c.active()
                    && c.kind == kind
                    && c.wall > 0
                    && i32::from(c.frame_x) == (i - ox) * 18
                    && i32::from(c.frame_y) == style_y + (j - oy) * 18
            });
            if !ok {
                broken = true;
            }
        }
    }
    if !broken {
        return None;
    }
    Some(CheckPlan {
        drop: Some(ObjectDrop { prefix: None,
            style,
            tile_kind: kind,
            x,
            y,
            item: Some(1417),
        }),
        cells: killable_cells(world, &region, kind),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        ring: None,
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
    })
}

/// `WorldGen.Check6x4Wall` (`WorldGen.cs:45419-45606`) for 242.
fn check_painting_6x4(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let t = *world.tile(x, y)?;
    let kind = t.kind;
    let frame_x = i32::from(t.frame_x);
    let frame_y = i32::from(t.frame_y);
    let num2 = frame_y / 18;
    let num3 = frame_x / 18;
    let style = 27 * (num3 / 6) + (num2 >> 2);
    let row = num2 % 4;
    let oy = y - row;
    let ox = x - frame_x / 18 % 6;
    let style_y = (style % 27) * 72;
    let style_x = (style / 27) * 108;
    let mut broken = false;
    let mut region = Vec::with_capacity(24);
    for i in ox..ox + 6 {
        for j in oy..oy + 4 {
            region.push((i, j));
            let ok = world.tile(i, j).is_some_and(|c| {
                c.active()
                    && c.kind == kind
                    && c.wall > 0
                    && i32::from(c.frame_x) == style_x + (i - ox) * 18
                    && i32::from(c.frame_y) == style_y + (j - oy) * 18
            });
            if !ok {
                broken = true;
            }
        }
    }
    if !broken {
        return None;
    }
    Some(CheckPlan {
        drop: Some(ObjectDrop { prefix: None,
            style,
            tile_kind: kind,
            x,
            y,
            item: Some(painting_6x4_item(style)),
        }),
        cells: killable_cells(world, &region, kind),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        ring: None,
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
    })
}

/// `Check6x4Wall`'s 242 item table (`WorldGen.cs:45472-45600`).
fn painting_6x4_item(num: i32) -> i32 {
    match num {
        30 => 2995,
        74 => 5636,
        73 => 5630,
        72 => 5635,
        71 => 5531,
        70 => 5491,
        69 => 5489,
        68 => 5487,
        67 => 5486,
        66 => 5483,
        65 => 5389,
        64 => 5310,
        63 => 5308,
        62 => 5274,
        50..=61 => 5234 + num - 50,
        46..=49 => 5121 + num - 46,
        45 => 5085,
        44 => 4725,
        43 => 4658,
        37..=42 => 4632 + num - 37,
        _ => {
            if (31..=35).contains(&num) {
                3055 + num - 31
            } else if (27..=29).contains(&num) {
                2865 + num - 27
            } else if num == 36 {
                3596
            } else if num == 26 {
                2497
            } else if num == 25 {
                2495
            } else if num >= 22 {
                2281 + num - 22
            } else if num >= 17 {
                1846 + num - 17
            } else if num == 16 {
                1573
            } else if num >= 13 {
                1500 + num - 13
            } else if num >= 6 {
                1433 + num - 6
            } else {
                1421 + num
            }
        }
    }
}

/// `WorldGen.CheckSuper` (`WorldGen.cs:48577-48863`) for the 376/443/444/485
/// super-objects: the TileObjectData-declared grid/frame check, the per-kind
/// anchor rules (376 floor, 443 ground/ceiling re-orient, 444 ceiling + water
/// break, 485 floor), the kill loop, the 376 table / 443 item 3722 drop and
/// the expanded ring. The 444 body's liquid probe (the C# `flag6`,
/// `WorldGen.cs:48704-48707`) is re-read by [`super_break_spawns`] before the
/// kill loop, which records the 485 NPC-582 and dry 444 projectile-655 spawn
/// requests on `TileKill` (`:48831-48850`).
fn check_super(world: &mut World, x: i32, y: i32, kind: u16) -> Option<CheckPlan> {
    let t = *world.tile(x, y)?;
    let style = match kind {
        376 | 443 | 485 => i32::from(t.frame_x) / 36,
        _ => 0,
    };
    let base = crate::tileobject::def_for_tile(kind)?;
    let def = crate::tileobject::get_tile_data(base, style, 0)?;
    let width = def.width;
    let height = def.height;
    let full_w = def.coordinate_full_width();
    let full_h = def.coordinate_full_height();
    if width <= 0 || height <= 0 || full_w <= 0 || full_h <= 0 {
        return None;
    }
    let coord_w = def.coordinate_width;
    let coord_h0 = def.coordinate_heights.first().copied().unwrap_or(16);
    let ox = x - i32::from(t.frame_x) / 18 % width;
    let oy = y - i32::from(t.frame_y) / 18 % height;
    let style_x = if def.style_horizontal {
        i32::from(t.frame_x) / full_w
    } else {
        0
    };
    let style_y = if def.style_horizontal {
        0
    } else {
        i32::from(t.frame_y) / full_h
    };
    let mut broken = false;
    let mut region = Vec::with_capacity((width * height) as usize);
    for i in 0..width {
        for j in 0..height {
            region.push((ox + i, oy + j));
            let expected_fx = style_x * full_w + i * (coord_w + 2);
            let expected_fy = style_y * full_h + j * (coord_h0 + 2);
            let ok = world.tile(ox + i, oy + j).is_some_and(|c| {
                c.active()
                    && c.kind == kind
                    && i32::from(c.frame_x) == expected_fx
                    && i32::from(c.frame_y) == expected_fy
            });
            if !ok {
                broken = true;
            }
        }
    }
    match kind {
        376 => {
            for k in 0..width {
                let ok = world.tile(ox + k, oy + height).is_some_and(|f| {
                    f.active()
                        && (td::TILE_SOLID.has(f.kind) || crate::tileobject::is_tile_table(f.kind))
                        && !f.half_brick()
                });
                if !ok {
                    broken = true;
                }
            }
        }
        443 => {
            let mut flag7 = true;
            let mut flag8 = true;
            for l in 0..width {
                if !anchor_valid(
                    world.tile(ox + l, oy + height).copied().unwrap_or_default(),
                    A_SOLID_TILE | A_SOLID_WITH_TOP | A_SOLID_SIDE,
                ) {
                    flag8 = false;
                }
                if !anchor_valid(
                    world.tile(ox + l, oy - 1).copied().unwrap_or_default(),
                    A_SOLID_BOTTOM,
                ) {
                    flag7 = false;
                }
            }
            if !flag7 && !flag8 {
                broken = true;
            }
            if !broken {
                for m in 0..width {
                    let fx = if flag8 {
                        m * 18 + style / 2 * 36
                    } else {
                        m * 18 + (style - 2) / 2 * 36 + 72
                    };
                    if let Some(c) = world.tile_mut(ox + m, oy) {
                        c.frame_x = fx as i16;
                    }
                }
            }
        }
        444 => {
            for num7 in 0..width {
                if !anchor_valid(
                    world.tile(ox + num7, oy - 1).copied().unwrap_or_default(),
                    A_SOLID_TILE,
                ) {
                    broken = true;
                }
            }
            for num8 in 0..width {
                for num9 in 0..height {
                    if world
                        .tile(ox + num8, oy + num9)
                        .is_some_and(|c| c.liquid > 0)
                    {
                        broken = true;
                    }
                }
            }
        }
        485 => {
            for num10 in 0..width {
                if !anchor_valid(
                    world.tile(ox + num10, oy + height).copied().unwrap_or_default(),
                    A_SOLID_TILE,
                ) {
                    broken = true;
                }
            }
        }
        _ => return None,
    }
    if !broken {
        return None;
    }
    let item = match kind {
        376 => super_376_drop(style),
        443 => Some(3722),
        _ => None,
    };
    Some(CheckPlan {
        drop: item.map(|item| ObjectDrop { prefix: None,
            style,
            tile_kind: kind,
            x: ox,
            y: oy,
            item: Some(item),
        }),
        cells: killable_cells(world, &region, kind),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        ring: Some(region_ring(&region)),
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
    })
}

/// `WorldGen.CheckSuper`'s break side effects (`WorldGen.cs:48831-48850`):
/// 485 records the NPC 582 (Larvae Antlion) request at the object origin (the
/// app resolves `NPC.GetAvailableAmountOfNPCsToSpawnUpToSlot(1)` and the
/// spawn fields); 444 records the projectile 655 request unless a body cell
/// held liquid (the C# `flag6`, lifted at `:48704-48707`). `ring_end` is the
/// expanded `region_ring`'s far corner, so the body is
/// `origin.0..ring_end.0` × `origin.1..ring_end.1`.
fn super_break_spawns(
    world: &World,
    kind: u16,
    origin: (i32, i32),
    ring_end: (i32, i32),
    kill: &mut TileKill,
) {
    let (ox, oy) = origin;
    // A06-0001 / `WorldGen.cs:48831` / `:48847` — both spawns are
    // `Main.netMode != 1` gated; a client records neither.
    if net_client_kill() {
        return;
    }
    match kind {
        485 => kill.super_npc_spawns.push((ox, oy, 582)),
        444 => {
            let liquid = (ox..ring_end.0).any(|gx| {
                (oy..ring_end.1)
                    .any(|gy| world.tile(gx, gy).is_some_and(|c| c.liquid > 0))
            });
            if !liquid {
                kill.super_projectile_spawns.push((ox, oy, 655));
            }
        }
        _ => {}
    }
}

/// `CheckSuper`'s 376 item table (`WorldGen.cs:48743-48826`).
fn super_376_drop(style: i32) -> Option<i32> {
    let item = match style {
        0 => 2334,
        1 => 2335,
        2 => 2336,
        3 => 3203,
        4 => 3204,
        5 => 3205,
        6 => 3206,
        7 => 3207,
        8 => 3208,
        9 => 3979,
        10 => 3980,
        11 => 3981,
        12 => 3982,
        13 => 3983,
        14 => 3984,
        15 => 3985,
        16 => 3986,
        17 => 3987,
        18 => 4405,
        19 => 4406,
        20 => 4407,
        21 => 4408,
        22 => 4877,
        23 => 4878,
        24 => 5002,
        25 => 5003,
        _ => 0,
    };
    (item != 0).then_some(item)
}

/// `WorldGen.ConsideredSolidTileForAnchor` (`WorldGen.cs:54429-54450`): a
/// tree trunk (not a branch) or palm trunk, not a leafy top, anchors the
/// hanging 723/724/630/631 objects.
fn considered_solid_tile_for_anchor(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return true;
    };
    if !t.active() {
        return false;
    }
    (t.kind == 323
        || (crate::tree::is_tree_trunk(t.kind)
            && crate::tree::is_tile_a_tree_branch(world, x, y).is_none()))
        && !crate::tree::is_tile_a_leafy_tree_top(world, x, y)
}

/// `WorldGen.ValidateOrAttemptReorientingAnchor` (`WorldGen.cs:54380-54427`).
fn validate_or_attempt_reorienting_anchor(
    world: &World,
    x: i32,
    y: i32,
    wall: i32,
    style: &mut i32,
    switch_to_wall_if_invalid: bool,
) -> bool {
    if *style == 0
        && !solid_tile_allow_bottom_slope(world, x, y + 1)
        && !considered_solid_tile_for_anchor(world, x, y + 1)
    {
        *style = -1;
    }
    if *style == 1
        && !solid_tile_allow_top_slope(world, x, y - 1)
        && !considered_solid_tile_for_anchor(world, x, y - 1)
    {
        *style = -1;
    }
    if *style == 2
        && !solid_tile_allow_left_slope(world, x - 1, y)
        && !considered_solid_tile_for_anchor(world, x - 1, y)
    {
        *style = -1;
    }
    if *style == 3
        && !solid_tile_allow_right_slope(world, x + 1, y)
        && !considered_solid_tile_for_anchor(world, x + 1, y)
    {
        *style = -1;
    }
    if *style == 4 && wall <= 0 {
        *style = -1;
    }
    if *style == -1
        && (solid_tile_allow_bottom_slope(world, x, y + 1)
            || considered_solid_tile_for_anchor(world, x, y + 1))
    {
        *style = 0;
    }
    if *style == -1
        && (solid_tile_allow_top_slope(world, x, y - 1)
            || considered_solid_tile_for_anchor(world, x, y - 1))
    {
        *style = 1;
    }
    if *style == -1
        && (solid_tile_allow_left_slope(world, x - 1, y)
            || considered_solid_tile_for_anchor(world, x - 1, y))
    {
        *style = 2;
    }
    if *style == -1
        && (solid_tile_allow_right_slope(world, x + 1, y)
            || considered_solid_tile_for_anchor(world, x + 1, y))
    {
        *style = 3;
    }
    if *style == -1 && wall > 0 {
        *style = 4;
    }
    if switch_to_wall_if_invalid && *style == -1 {
        *style = 4;
    }
    *style > -1
}

/// `WorldGen.CheckStinkbugBlocker` (`WorldGen.cs:54452-54477`) for 630/631:
/// re-orient the 2/3 columns from the anchor, or kill the cell when no
/// support exists.
fn check_stinkbug_blocker(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let tile = *world.tile(x, y)?;
    let num = i32::from(tile.frame_x) / 18;
    let mut style = num;
    let wall = i32::from(tile.wall);
    if validate_or_attempt_reorienting_anchor(world, x, y, wall, &mut style, false) {
        let swapped = match num {
            2 => 3,
            3 => 2,
            _ => num,
        };
        if style != swapped {
            if let Some(t) = world.tile_mut(x, y) {
                t.frame_x = (style * 18) as i16;
            }
        }
        None
    } else {
        Some(simple_plan(
            None,
            killable_cells(world, &[(x, y)], tile.kind),
            None,
        ))
    }
}

/// `WorldGen.CheckAnchor` (`WorldGen.cs:54369-54378`) for 723/724: re-orient
/// the anchor frame (wall style 4 when nothing else holds); it never kills.
fn check_anchor(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let tile = *world.tile(x, y)?;
    let num = i32::from(tile.frame_x) / 18;
    let mut style = num;
    let wall = i32::from(tile.wall);
    if validate_or_attempt_reorienting_anchor(world, x, y, wall, &mut style, true) && style != num {
        if let Some(t) = world.tile_mut(x, y) {
            t.frame_x = (style * 18) as i16;
        }
    }
    None
}

/// The type of a cell, or `-1` when the cell is empty (the C#'s
/// `Main.tile[x, y] != null && Main.tile[x, y].active()` probe).
fn type_at(world: &World, x: i32, y: i32) -> i32 {
    match world.tile(x, y) {
        Some(t) if t.active() => i32::from(t.kind),
        _ => -1,
    }
}

// The recursion cap of the tree cascade: `CheckTree`'s `KillTile` chain walks
// up the trunk column, so the depth is the tree's height (the vanilla's trees
// are ≤ 30 tall). The C# has no cap; the port keeps a high guard only against
// pathological nests (c27623).
thread_local! {
    static TREE_DEPTH: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// `WorldGen.CheckTree` (the forest tree, `WorldGen.cs:55124-55334`) and
/// `WorldGen.CheckTreeWithSettings` (the variant kinds, `:54956-55122`).
///
/// The two routines are the same machine with a different ground test: the
/// forest tree folds the grass family onto plain dirt (`:55165-55196`), the
/// variants use `GemTreeGroundTest` (`:30606`), `VanityTreeGroundTest`
/// (`:30619`) and `AshTreeGroundTest` (`:30632`). The port keeps one body and
/// parameterises the ground test.
///
/// The routine's kills are the vanilla's `WorldGen.KillTile(i, j)` — a real
/// kill that drops the cell's wood and re-frames the neighbours, which is what
/// makes the whole trunk collapse when its base goes.
fn check_tree(
    world: &mut World,
    x: i32,
    y: i32,
    variant: crate::tree::TreeVariant,
    no_item: bool,
    destroy_object: &mut bool,
    kill: &mut TileKill,
    rng: &mut UnifiedRandom,
) {
    let Some(cell) = world.tile(x, y) else {
        return;
    };
    if !cell.active() {
        return;
    }
    let kind = i32::from(cell.kind);
    let fx0 = i32::from(cell.frame_x);
    let fy0 = i32::from(cell.frame_y);

    let left = type_at(world, x - 1, y);
    let right = type_at(world, x + 1, y);
    let above = type_at(world, x, y - 1);
    let below = variant.ground_type(type_at(world, x, y + 1));
    let ground_ok = variant.ground_valid(type_at(world, x, y + 1));

    let mut fx = fx0;
    let mut fy = fy0;

    // (1) The trunk's base lost its ground (`:54643-54646`).
    if !ground_ok
        && below != kind
        && ((fx == 0 && fy <= 130) || (fx == 22 && fy <= 130) || (fx == 44 && fy <= 130))
    {
        kill_tree_cell(world, x, y, no_item, destroy_object, kill, rng);
        // The C#'s later arms read the cleared cell: `KillTile` resets the
        // frames to `-1` (`:64516-64517`).
        fx = -1;
        fy = -1;
    }

    // (2) The branch/root row (`:54647-54657`).
    if (22..=44).contains(&fx) && (132..=176).contains(&fy) {
        if !ground_ok {
            kill_tree_cell(world, x, y, no_item, destroy_object, kill, rng);
            fx = -1;
            fy = -1;
        } else if (fx != 22 || left != kind) && (fx != 44 || right != kind) {
            kill_tree_cell(world, x, y, no_item, destroy_object, kill, rng);
            fx = -1;
            fy = -1;
        }
    } else if (fx == 88 && (0..=44).contains(&fy))
        || (fx == 66 && (66..=130).contains(&fy))
        || (fx == 110 && (66..=110).contains(&fy))
        || (fx == 132 && (0..=176).contains(&fy))
    {
        // (3) The branch's frame follows its neighbours (`:54658-54681`).
        let num5 = fy % 66;
        if left == kind && right == kind {
            fx = 110;
            fy = 66 + num5;
        } else if left == kind {
            fx = 88;
            fy = num5;
        } else if right == kind {
            fx = 66;
            fy = 66 + num5;
        } else {
            fx = 0;
            fy = num5;
        }
    }

    // (4) The root row (`:54682-54709`). The forest tree's frame chain is a
    // separate `if` (it writes the frames even after the kill); the variants'
    // chain is an `else if` (`:54473-54497`).
    if (132..=176).contains(&fy) && (fx == 0 || fx == 66 || fx == 88) {
        let num6 = fy % 66;
        if !ground_ok {
            kill_tree_cell(world, x, y, no_item, destroy_object, kill, rng);
            fx = -1;
            fy = -1;
        }
        if variant == crate::tree::TreeVariant::Forest || ground_ok {
            if left != kind && right != kind {
                fx = 0;
                fy = num6;
            } else if left != kind {
                fx = 0;
                fy = 132 + num6;
            } else if right != kind {
                fx = 66;
                fy = 132 + num6;
            } else {
                fx = 88;
                fy = 132 + num6;
            }
        }
    }

    // (5) The canopy marker without its trunk column (`:54710-54727`). The
    // forest tree's `num4 == 23` arm is dead code — the ground fold at
    // `:54611-54614` already turned 23 into 2.
    if (fx == 66 && (fy == 0 || fy == 22 || fy == 44))
        || (fx == 44 && (fy == 198 || fy == 220 || fy == 242))
    {
        if right != kind {
            kill_tree_cell(world, x, y, no_item, destroy_object, kill, rng);
            fx = -1;
            fy = -1;
        }
    } else if (fx == 88 && (fy == 66 || fy == 88 || fy == 110))
        || (fx == 66 && (fy == 198 || fy == 220 || fy == 242))
    {
        if left != kind {
            kill_tree_cell(world, x, y, no_item, destroy_object, kill, rng);
            fx = -1;
            fy = -1;
        }
    } else if below == -1 {
        kill_tree_cell(world, x, y, no_item, destroy_object, kill, rng);
        fx = -1;
        fy = -1;
    } else if above != kind && fy < 198 && ((fx != 22 && fx != 44) || fy < 132) {
        // (6) The trunk's frame follows its neighbours (`:54728-54772`).
        let num7 = fy % 66;
        if left == kind || right == kind {
            if below == kind {
                if left == kind && right == kind {
                    fx = 132;
                    fy = 132 + num7;
                } else if left == kind {
                    fx = 132;
                    fy = num7;
                } else {
                    fx = 132;
                    fy = 66 + num7;
                }
            } else if left == kind && right == kind {
                fx = 154;
                fy = 132 + num7;
            } else if left == kind {
                fx = 154;
                fy = num7;
            } else {
                fx = 154;
                fy = 66 + num7;
            }
        } else {
            fx = 110;
            fy = num7;
        }
    }

    // The rewritten frames go back to the cell (the C# writes them into
    // `Main.tile[i, j]`).
    if fx != fx0 || fy != fy0 {
        if let Some(cell) = world.tile_mut(x, y) {
            cell.frame_x = fx as i16;
            cell.frame_y = fy as i16;
        }
    }

    // (7) The frame changed → re-frame the neighbours (`:54773-54779`).
    if fx != fx0 && fy != fy0 && fx0 >= 0 && fy0 >= 0 {
        tree_ring(world, x, y, no_item, destroy_object, kill, rng);
    }
}

/// `WorldGen.CheckPalmTree` (`WorldGen.cs:54900-54954`): the palm's ground
/// must be sand; a palm that lost it dies, and the palm's canopy frame is
/// re-rolled when the cell above it is gone.
fn check_palm_tree(
    world: &mut World,
    x: i32,
    y: i32,
    no_item: bool,
    destroy_object: &mut bool,
    kill: &mut TileKill,
    rng: &mut UnifiedRandom,
) {
    let Some(cell) = world.tile(x, y) else {
        return;
    };
    if !cell.active() {
        return;
    }
    let kind = i32::from(cell.kind);
    let fx0 = i32::from(cell.frame_x);
    let fy0 = i32::from(cell.frame_y);
    let above = type_at(world, x, y - 1);
    // The evil and hallowed sands read as plain sand (`:54361-54376`).
    let mut below = type_at(world, x, y + 1);
    if below == 234 || below == 116 || below == 112 {
        below = 53;
    }
    let mut fx = fx0;
    let mut fy = fy0;
    // The palm's ground must be sand (`:54915-54934`).
    if below != 53 && below != kind {
        kill_tree_cell(world, x, y, no_item, destroy_object, kill, rng);
        fx = -1;
        fy = -1;
    }
    if (fx == 66 || fx == 220) && below != 53 {
        kill_tree_cell(world, x, y, no_item, destroy_object, kill, rng);
        fx = -1;
        fy = -1;
    }
    if above != kind && fx <= 44 {
        // `Main.tile[i, j].frameX = (short)(WorldGen.genRand.Next(7, 10) * 22);`
        // (`:54939-54942`) — drawn inline from the active `genRand` stream
        // (`Main.rand`), c2995. `fx <= 44` can fire at most once per call
        // because the write makes `fx` 154/176/198.
        fx = rng.next_range(7, 10) * 22;
    } else if above != kind && fx == 66 {
        fx = 220;
    }
    if fx != fx0 || fy != fy0 {
        if let Some(cell) = world.tile_mut(x, y) {
            cell.frame_x = fx as i16;
            cell.frame_y = fy as i16;
        }
    }
    // The frame changed → re-frame the neighbours (`:54393-54399`).
    if fx != fx0 && fy != fy0 && fx0 >= 0 && fy0 >= 0 {
        tree_ring(world, x, y, no_item, destroy_object, kill, rng);
    }
}

/// The `CheckTree`/`CheckPalmTree` tail's `TileFrame` ring
/// (`WorldGen.cs:54773-54779`, `:54393-54399`, `:55115-55121`): the four
/// neighbours of the re-framed cell, each a SINGLE `TileFrame(i±1, j)` /
/// `TileFrame(i, j±1)` cell — not a 3x3 `SquareTileFrame` around each.
fn tree_ring(
    world: &mut World,
    x: i32,
    y: i32,
    no_item: bool,
    destroy_object: &mut bool,
    kill: &mut TileKill,
    rng: &mut UnifiedRandom,
) {
    // The guard restores the depth on drop (panic included — B9). c27623: the
    // C# has no depth cap; 128 covers every edited/deep tree chain (vanilla
    // trunks are ≤ 30 tall, the old 64 silently truncated pathological walks).
    let Some(_depth) = enter_depth(&TREE_DEPTH, 128) else {
        return;
    };
    let _ = no_item;
    for (mx, my) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
        tile_frame_single(world, mx, my, destroy_object, kill, rng);
    }
}

/// Kills a tree cell the way the C#'s `CheckTree` does — `WorldGen.KillTile(i, j)`
/// — and folds the nested record into `kill`: the nested kill runs the whole
/// cascade (its own drops, pot loot, herb rolls and pile loot all surface).
fn kill_tree_cell(
    world: &mut World,
    x: i32,
    y: i32,
    no_item: bool,
    destroy_object: &mut bool,
    kill: &mut TileKill,
    rng: &mut UnifiedRandom,
) {
    // ED-09 — record the pre-kill cell so the app resolves this nested
    // `KillTile`'s own `KillTile_DropItems` (the plant family 3/24/73/110/
    // 201/637/703; the tree kinds' per-cell table is empty/suppressed).
    let pre = world.tile(x, y).filter(|t| t.active()).copied();
    if let Some(inner) =
        kill_tile_cascading(world, x, y, no_item, destroy_object, rng, &|_, _| false, None)
    {
        if !inner.survived {
            if let Some(pre) = pre {
                kill.cell_kills.push(CellKillEvent {
                    x,
                    y,
                    kind: pre.kind,
                    frame_x: pre.frame_x,
                    frame_y: pre.frame_y,
                });
            }
        }
        // c2987 (same defect class): fold every channel, not the 15-field
        // hand copy (which lost `ghost_summons`).
        merge_cascade_record(kill, inner);
    }
}

/// `TileFrameImportant`'s `case 72` (`WorldGen.cs:87431-87469`): the mushroom
/// tree's cell dies when the cell below is neither another 72 nor the
/// mushroom grass 70; the top cell (the one whose above is not a 72, with
/// `frameX == 0`) re-rolls its canopy frame — `genRand.Next(3)` picks
/// (18, 0/18/36) inline on the active `genRand` stream (`Main.rand`), c2995.
fn check_mushroom_tree(
    world: &mut World,
    x: i32,
    y: i32,
    no_item: bool,
    destroy_object: &mut bool,
    kill: &mut TileKill,
    rng: &mut UnifiedRandom,
) {
    let Some(cell) = world.tile(x, y) else {
        return;
    };
    if !cell.active() || cell.kind != 72 {
        return;
    }
    let kind = i32::from(cell.kind);
    let fx = i32::from(cell.frame_x);
    let below = type_at(world, x, y + 1);
    let above = type_at(world, x, y - 1);
    // `:85851-85854`: `num9 != type && num9 != 70` → `KillTile(i, j)`.
    if below != kind && below != 70 {
        kill_tree_cell(world, x, y, no_item, destroy_object, kill, rng);
        return;
    }
    // `:87431-87469` (case 72): the top cell's canopy re-roll — one
    // `genRand.Next(3)` draw, frameX 18 and frameY 0/18/36.
    if above != kind && fx == 0 {
        let num13 = rng.next_max(3);
        if let Some(t) = world.tile_mut(x, y) {
            t.frame_x = 18;
            t.frame_y = (num13 * 18) as i16;
        }
    }
}

/// `WorldGen.TileFrameImportant`'s `case 184` (`WorldGen.cs:86660-86724`,
/// W4-f25 C8 wiring): the loose moss picks its colour column from the first
/// moss-coloured neighbour in the C#'s order — below (`num14`, gated
/// `!halfBrick && !topSlope`), above (`num15`, gated `!bottomSlope`), left
/// (`num16`), right (`num17`) — via [`crate::framing::get_tile_moss_color`];
/// `frameX = 22 * colour`, and `frameY` re-rolls to the arm's band
/// (0/54/108/162 + `genRand.Next(3) * 18`) only when it sits outside that
/// band. The `Next(3)` draw (`:85175`) happens for EVERY framed 184 cell,
/// before the colour tests. No colour neighbour → `KillTile(i, j)`.
/// The roll draws the caller's ACTIVE `genRand` stream (`rng` — the C#
/// `genRand` IS `Main.rand`), never `world.frame_rng`, which stays the
/// variant-reset stream only (the module contract above).
fn check_long_moss(
    world: &mut World,
    x: i32,
    y: i32,
    no_item: bool,
    destroy_object: &mut bool,
    kill: &mut TileKill,
    rng: &mut UnifiedRandom,
) {
    let Some(cell) = world.tile(x, y) else {
        return;
    };
    if !cell.active() || cell.kind != 184 {
        return;
    }
    // `:85151-85174` — the four neighbour types (the C# reads them into
    // num15/num14/num16/num17 in the above/below/left/right order, each with
    // its own slope gate; -1 when the gate fails).
    let above = world
        .tile(x, y - 1)
        .filter(|t| t.active() && !t.bottom_slope())
        .map(|t| t.kind);
    let below = world
        .tile(x, y + 1)
        .filter(|t| t.active() && !t.half_brick() && !t.top_slope())
        .map(|t| t.kind);
    let left = world.tile(x - 1, y).filter(|t| t.active()).map(|t| t.kind);
    let right = world.tile(x + 1, y).filter(|t| t.active()).map(|t| t.kind);
    // `:85175` — the frameY variant roll, drawn before the colour tests, on
    // the caller's ACTIVE `genRand` stream (the C# `genRand` IS `Main.rand`).
    let num18 = (rng.next_max(3) * 18) as i16;
    // `:85176-85207` — the else-if colour ladder in source order: below,
    // above, left, right. `(band_lo, band_hi)` is the arm's frameY window.
    let pick = below
        .and_then(crate::framing::get_tile_moss_color)
        .map(|c| (c, 0i16, 36i16))
        .or_else(|| {
            above
                .and_then(crate::framing::get_tile_moss_color)
                .map(|c| (c, 54, 90))
        })
        .or_else(|| {
            left.and_then(crate::framing::get_tile_moss_color)
                .map(|c| (c, 108, 144))
        })
        .or_else(|| {
            right
                .and_then(crate::framing::get_tile_moss_color)
                .map(|c| (c, 162, 198))
        });
    if let Some((colour, lo, hi)) = pick {
        if let Some(t) = world.tile_mut(x, y) {
            t.frame_x = (22 * colour) as i16;
            if t.frame_y < lo || t.frame_y > hi {
                t.frame_y = lo + num18;
            }
        }
    } else {
        // `:85208-85211` — no moss colour neighbour: the loose moss dies.
        kill_tree_cell(world, x, y, no_item, destroy_object, kill, rng);
    }
}

/// `WorldGen.CheckCactus` (`WorldGen.cs:54658-54700`): walk DOWN the cactus
/// column (leaning one column toward a side arm whose own base continues
/// down), then the ground test — the base cell must be a full (nactive, no
/// halfBrick, slopeless) sand tile (53/112/116/234), else the STARTING cell
/// dies. A side-arm cell (`i != num2`) dies when nothing cactus continues
/// below/left/right; the trunk-base cell dies when the cell below is neither
/// cactus nor sand. Returns `true` when the cell was killed (the C#'s
/// `TileFrame` early-return, `:81369-81372`).
fn check_cactus(
    world: &mut World,
    i: i32,
    j: i32,
    no_item: bool,
    destroy_object: &mut bool,
    kill: &mut TileKill,
    rng: &mut UnifiedRandom,
) -> bool {
    let is_cactus = |w: &World, x: i32, y: i32| {
        w.tile(x, y).is_some_and(|t| t.active() && t.kind == 80)
    };
    let mut num = j; // y walker
    let mut num2 = i; // x walker
    // `:54120-54138`: down while the cell is an active cactus; at the first
    // non-cactus cell, lean toward a side arm whose column continues down.
    while is_cactus(world, num2, num) {
        num += 1;
        if world.tile(num2, num).is_none() {
            return false;
        }
        if !is_cactus(world, num2, num) {
            if is_cactus(world, num2 - 1, num) && is_cactus(world, num2 - 1, num - 1) && num2 >= i
            {
                num2 -= 1;
            }
            if is_cactus(world, num2 + 1, num) && is_cactus(world, num2 + 1, num - 1) && num2 <= i
            {
                num2 += 1;
            }
        }
    }
    // `:54139-54143`: the base's ground test.
    let base_ok = world.tile(num2, num).is_some_and(|t| {
        t.active()
            && !t.inactive()
            && !t.half_brick()
            && t.slope() == 0
            && matches!(t.kind, 53 | 112 | 116 | 234)
    });
    if !base_ok {
        kill_tree_cell(world, i, j, no_item, destroy_object, kill, rng);
        return true;
    }
    if i != num2 {
        // `:54144-54151`: the side-arm cell — dies when no cactus neighbour
        // continues it (below, left, right).
        if !is_cactus(world, i, j + 1)
            && !is_cactus(world, i - 1, j)
            && !is_cactus(world, i + 1, j)
        {
            kill_tree_cell(world, i, j, no_item, destroy_object, kill, rng);
            return true;
        }
    } else {
        // `:54152-54156`: the trunk base — the cell below must be cactus or
        // sand.
        let below_ok = world.tile(i, j + 1).is_some_and(|t| {
            t.active() && matches!(t.kind, 80 | 53 | 112 | 116 | 234)
        });
        if !below_ok {
            kill_tree_cell(world, i, j, no_item, destroy_object, kill, rng);
            return true;
        }
    }
    false
}

/// `WorldGen.PlantCheck` (`WorldGen.cs:82050-82116`) — the surface-plant
/// support check (`TileFrameImportant`'s `case 3/24/61/71/73/74/110/113/
/// 201/637/703` arm, `:85229-85237`). The plant under a broken support
/// block re-flavours to the plant that matches its new ground, or dies when
/// no conversion applies. The `destroyObject` guard and the save/restore
/// around the inner `KillTile` are the C#'s own (`:80543-80546`,
/// `:80559-80568`).
fn check_plant(
    world: &mut World,
    x: i32,
    y: i32,
    no_item: bool,
    destroy_object: &mut bool,
    kill: &mut TileKill,
    rng: &mut UnifiedRandom,
) {
    if *destroy_object {
        return;
    }
    // `:82056-82057` — `Utils.Clamp(x, 1, Main.maxTilesX - 2)` is tolerant;
    // `Ord::clamp` panics when `min > max` (a world narrower than 3 tiles), so
    // use the max-first order.
    let x = x.max(1).min(world.width - 2);
    let y = y.max(1).min(world.height - 2);
    let Some(cell) = world.tile(x, y).copied() else {
        return;
    };
    let kind = i32::from(cell.kind);
    // `:80556-80566` — `down` reads the cell below only when it is nactive,
    // non-half-brick and slopeless; the bottom edge falls back to the plant's
    // own type.
    let down = if y + 1 >= world.height {
        kind
    } else {
        match world.tile(x, y + 1) {
            // B3-17 — `:80565` probes `nactive()`, not `active()`: an
            // actuated (still-active-bit) support is NOT ground, so the
            // plant above it dies.
            Some(t)
                if crate::tileobject::nactive(&t)
                    && !t.half_brick()
                    && t.slope() == 0 =>
            {
                i32::from(t.kind)
            }
            _ => -1,
        }
    };
    // `:80567-80573` — the ash-vine 703 is its own ground test.
    if kind == 703 {
        if !solid_tile_allow_bottom_slope(world, x, y + 1) {
            *destroy_object = true;
            kill_tree_cell(world, x, y, no_item, destroy_object, kill, rng);
            *destroy_object = false;
        }
        return;
    }
    // `:80574-80577` — a matching plant keeps standing.
    if !plant_check_is_bad_type_match(down, kind) {
        return;
    }
    let mut frame_x = i32::from(cell.frame_x);
    let mut type2 = kind;
    let mut mushroom_or_spore = false;
    plant_check_try_get_new_type(down, &mut type2, &mut frame_x, &mut mushroom_or_spore);
    // `:80579-80591` — a real re-flavour writes the new type/frame; a
    // same-type result has no matching ground and the plant dies.
    if type2 != kind {
        if let Some(t) = world.tile_mut(x, y) {
            t.kind = type2 as u16;
            t.frame_x = frame_x as i16;
            if mushroom_or_spore {
                t.frame_x = 144;
                if type2 == 201 {
                    t.frame_x = 270;
                }
            }
        }
    } else {
        *destroy_object = true;
        kill_tree_cell(world, x, y, no_item, destroy_object, kill, rng);
        *destroy_object = false;
    }
}

/// `WorldGen.CheckBamboo` (`WorldGen.cs:59039-59111`, ED-08): the stalk
/// re-picks its `frameX` band from the above/below 571 continuity, and dies
/// (full `KillTile`) when the cell below is neither jungle grass 60 nor
/// another stalk.
fn check_bamboo(
    world: &mut World,
    x: i32,
    y: i32,
    no_item: bool,
    destroy_object: &mut bool,
    kill: &mut TileKill,
    rng: &mut UnifiedRandom,
    chest_holds_items: &dyn Fn(i32, i32) -> bool,
) {
    let Some(below) = world.tile(x, y + 1).copied() else {
        return;
    };
    if !below.active() || (below.kind != 60 && below.kind != 571) {
        kill_tree_cell(world, x, y, no_item, destroy_object, kill, rng);
        // `:58457-58462` — `KillTile(x, y)` already ends in its own
        // `SquareTileFrame` (`:64548`); vanilla then runs an explicit second
        // `WorldGen.SquareTileFrame(x, y)` before returning. The extra pass
        // (and the centre variant-reset roll it consumes) was missing.
        square_tile_frame(world, x, y, destroy_object, kill, rng, chest_holds_items, true);
        return;
    }
    let Some(above) = world.tile(x, y - 1).copied() else {
        return;
    };
    let Some(cur) = world.tile(x, y).copied() else {
        return;
    };
    let above_stalk = above.active() && above.kind == 571;
    let below_stalk = below.active() && below.kind == 571;
    let num2 = i32::from(cur.frame_x) / 18;
    // `tile3.frameY = 0;` runs on every surviving arm.
    let mut new_frame_x: Option<i16> = None;
    if above_stalk {
        if below_stalk {
            if num2 < 5 || num2 > 14 {
                new_frame_x = Some((rng.next_range(5, 15) * 18) as i16);
            }
        } else if num2 < 1 || num2 > 4 {
            new_frame_x = Some((rng.next_range(1, 5) * 18) as i16);
        }
    } else if below_stalk {
        if num2 < 15 || num2 > 19 {
            new_frame_x = Some((rng.next_range(15, 20) * 18) as i16);
        }
    } else if num2 != 0 {
        new_frame_x = Some(0);
    }
    if let Some(t) = world.tile_mut(x, y) {
        t.frame_y = 0;
        if let Some(fx) = new_frame_x {
            t.frame_x = fx;
        }
    }
}

/// `TileFrameImportant`'s `case 529` arm (`WorldGen.cs:86725-86739`, ED-08):
/// a sea oat needs `SolidTileAllowBottomSlope` on the cell below and an active
/// `TileID.Sets.Conversion.Sand` tile there (out-of-range kinds pass the
/// `type < TileID.Count` guard); otherwise the tile is killed. The water gate
/// (`WorldGen.CheckSeaOat`, `WorldGen.cs:58918-58930`) belongs to the growth
/// tick only (`growth::check_sea_oat_runtime`).
fn check_sea_oat(
    world: &mut World,
    x: i32,
    y: i32,
    no_item: bool,
    destroy_object: &mut bool,
    kill: &mut TileKill,
    rng: &mut UnifiedRandom,
) {
    let supported = solid_tile_allow_bottom_slope(world, x, y + 1)
        && world.tile(x, y + 1).is_some_and(|t| {
            t.active()
                && (usize::from(t.kind) >= td::TILE_COUNT || td::SET_CONVERSION_SAND.has(t.kind))
        });
    if !supported {
        kill_tree_cell(world, x, y, no_item, destroy_object, kill, rng);
    }
}

/// `WorldGen.CheckLogicTiles` (`WorldGen.cs:45720-45745`): `TileFrameImportant`'s
/// arm for the logic family (419/420/423/424/429/445). A logic lamp (419) needs
/// a gate (420) or another lamp directly below it (`:45722-45730`); every logic
/// tile must keep its `frameX`/`frameY` on the 18-grid (`:45731-45744`),
/// otherwise the tile dies. Vanilla's `SquareTileFrame` on a gate/lamp calls
/// this, so an unported arm would let `check_object` reframe (and corrupt) the
/// gate's 0/18/36 state.
fn check_logic_tiles(
    world: &mut World,
    x: i32,
    y: i32,
    no_item: bool,
    destroy_object: &mut bool,
    kill: &mut TileKill,
    rng: &mut UnifiedRandom,
) {
    let Some(cur) = world.tile(x, y).copied() else {
        return;
    };
    if cur.kind == 419 {
        let below = world.tile(x, y + 1).copied();
        // `:45725` — the C# guard is `tile != null && (...)`, so a missing
        // below cell does NOT kill the lamp.
        let invalid = match below {
            None => false,
            Some(t) => !t.active() || (t.kind != 420 && t.kind != 419),
        };
        if invalid {
            kill_tree_cell(world, x, y, no_item, destroy_object, kill, rng);
            return;
        }
    }
    if cur.frame_x % 18 != 0 || cur.frame_y % 18 != 0 {
        kill_tree_cell(world, x, y, no_item, destroy_object, kill, rng);
    }
}

/// `WorldGen.CheckProjectilePressurePad` (`WorldGen.cs:87776-87812`, ED-08; the
/// placement-direction helper `CheckProjectilePressurePad_GetPossiblePlacementDirections`
/// is `:87814-87885`):
/// the pad re-frames to a valid attachment direction or dies. The direction
/// probes are `CheckProjectilePressurePad_GetPossiblePlacementDirections`
/// (`:86220-86292`).
fn check_projectile_pressure_pad(
    world: &mut World,
    x: i32,
    y: i32,
    no_item: bool,
    destroy_object: &mut bool,
    kill: &mut TileKill,
    rng: &mut UnifiedRandom,
) {
    let Some(cur) = world.tile(x, y).copied() else {
        return;
    };
    let (can_up, can_left, can_right, can_down) = pressure_pad_directions(world, x, y);
    let num = i32::from(cur.frame_x) / 22;
    let mismatch = match num {
        0 => !can_down,
        1 => !can_up,
        2 => !can_left,
        3 => !can_right,
        _ => true,
    };
    if !mismatch {
        return;
    }
    let new_frame_x = if can_down {
        Some(0)
    } else if can_up {
        Some(22)
    } else if can_left {
        Some(44)
    } else if can_right {
        Some(66)
    } else {
        None
    };
    match new_frame_x {
        Some(fx) => {
            if let Some(t) = world.tile_mut(x, y) {
                t.frame_x = fx;
            }
        }
        None => kill_tree_cell(world, x, y, no_item, destroy_object, kill, rng),
    }
}

/// `CheckProjectilePressurePad_GetPossiblePlacementDirections`
/// (`WorldGen.cs:86220-86292`): `(can_up, can_left, can_right, can_down)`.
fn pressure_pad_directions(world: &World, x: i32, y: i32) -> (bool, bool, bool, bool) {
    let above = world.tile(x, y - 1).copied().unwrap_or_default();
    let below = world.tile(x, y + 1).copied().unwrap_or_default();
    let left = world.tile(x - 1, y).copied().unwrap_or_default();
    let right = world.tile(x + 1, y).copied().unwrap_or_default();
    let below_left = world.tile(x - 1, y + 1).copied().unwrap_or_default();
    let below_right = world.tile(x + 1, y + 1).copied().unwrap_or_default();
    let above_left = world.tile(x - 1, y - 1).copied().unwrap_or_default();
    let above_right = world.tile(x + 1, y - 1).copied().unwrap_or_default();
    use crate::tileobject::nactive;
    // `num2` (above), `num` (below), `num3` (left), `num4` (right).
    let above_t = if nactive(&above) && !above.bottom_slope() {
        Some(above.kind)
    } else {
        None
    };
    let below_t = if nactive(&below) && !below.half_brick() && !below.top_slope() {
        Some(below.kind)
    } else {
        None
    };
    let left_t = if nactive(&left) && (left.slope() == 0 || left.slope() % 2 != 1) {
        Some(left.kind)
    } else {
        None
    };
    let right_t = if nactive(&right) && (right.slope() == 0 || right.slope() % 2 != 0) {
        Some(right.kind)
    } else {
        None
    };
    // `:87853-87868` — the four diagonal tree probes stay `-1` unless the
    // probed cell is `nactive()` (`a18-k07-2`).
    let tree = if nactive(&below_left) {
        i32::from(below_left.kind)
    } else {
        -1
    };
    let tree2 = if nactive(&below_right) {
        i32::from(below_right.kind)
    } else {
        -1
    };
    let tree3 = if nactive(&above_left) {
        i32::from(above_left.kind)
    } else {
        -1
    };
    let tree4 = if nactive(&above_right) {
        i32::from(above_right.kind)
    } else {
        -1
    };
    let can_down = below_t.is_some_and(|k| {
        td::TILE_SOLID.has(k)
            && (!crate::torch::no_attach_pub(k) || td::SET_PLATFORMS.has(k))
            && (below.bottom_slope() || below.slope() == 0)
            && !below.half_brick()
    });
    let can_up = above_t.is_some_and(|k| {
        td::TILE_SOLID.has(k)
            && (!crate::torch::no_attach_pub(k)
                || (td::SET_PLATFORMS.has(k) && above.half_brick()))
            && (above.top_slope() || above.slope() == 0 || above.half_brick())
    });
    let can_left = left_t.is_some_and(|k| {
        (td::TILE_SOLID.has(k)
            && !crate::torch::no_attach_pub(k)
            && (left.left_slope() || left.slope() == 0)
            && !left.half_brick())
            || td::SET_IS_BEAM.has(k)
            || (crate::torch::is_tree_type_pub(k as i32)
                && crate::torch::is_tree_type_pub(tree3)
                && crate::torch::is_tree_type_pub(tree))
    });
    let can_right = right_t.is_some_and(|k| {
        (td::TILE_SOLID.has(k)
            && !crate::torch::no_attach_pub(k)
            && (right.right_slope() || right.slope() == 0)
            && !right.half_brick())
            || td::SET_IS_BEAM.has(k)
            || (crate::torch::is_tree_type_pub(k as i32)
                && crate::torch::is_tree_type_pub(tree4)
                && crate::torch::is_tree_type_pub(tree2))
    });
    (can_up, can_left, can_right, can_down)
}

/// `TileFrameImportant`'s `case 136` (`WorldGen.cs:86500-86570`, ED-08): the
/// tattered-wood-sign attachment frame (`frameX` 0 below / 18 left / 36 right
/// / 54 wall) or `KillTile` when nothing holds it.
fn check_tattered_sign(
    world: &mut World,
    x: i32,
    y: i32,
    no_item: bool,
    destroy_object: &mut bool,
    kill: &mut TileKill,
    rng: &mut UnifiedRandom,
) {
    let Some(cur) = world.tile(x, y).copied() else {
        return;
    };
    let below = world.tile(x, y + 1).copied().unwrap_or_default();
    let left = world.tile(x - 1, y).copied().unwrap_or_default();
    let right = world.tile(x + 1, y).copied().unwrap_or_default();
    let below_left = world.tile(x - 1, y + 1).copied().unwrap_or_default();
    let below_right = world.tile(x + 1, y + 1).copied().unwrap_or_default();
    let above_left = world.tile(x - 1, y - 1).copied().unwrap_or_default();
    let above_right = world.tile(x + 1, y - 1).copied().unwrap_or_default();
    use crate::tileobject::nactive;
    let below_t = if nactive(&below) && !below.half_brick() && !below.top_slope() {
        Some(below.kind)
    } else {
        None
    };
    let left_t = if nactive(&left) { Some(left.kind) } else { None };
    let right_t = if nactive(&right) { Some(right.kind) } else { None };
    let frame_x = if below_t.is_some_and(|k| {
        td::TILE_SOLID.has(k)
            && !crate::torch::no_attach_pub(k)
            && !below.half_brick()
            && (below.slope() == 0 || below.bottom_slope())
    }) {
        Some(0)
    } else if left_t.is_some_and(|k| {
        (td::TILE_SOLID.has(k)
            && !crate::torch::no_attach_pub(k)
            && (left.left_slope() || left.slope() == 0)
            && !left.half_brick())
            || td::SET_IS_BEAM.has(k)
            || (crate::torch::is_tree_type_pub(k as i32)
                && nactive(&above_left)
                && crate::torch::is_tree_type_pub(above_left.kind as i32)
                && nactive(&below_left)
                && crate::torch::is_tree_type_pub(below_left.kind as i32))
    }) {
        Some(18)
    } else if right_t.is_some_and(|k| {
        (td::TILE_SOLID.has(k)
            && !crate::torch::no_attach_pub(k)
            && (right.right_slope() || right.slope() == 0)
            && !right.half_brick())
            || td::SET_IS_BEAM.has(k)
            || (crate::torch::is_tree_type_pub(k as i32)
                && nactive(&above_right)
                && crate::torch::is_tree_type_pub(above_right.kind as i32)
                && nactive(&below_right)
                && crate::torch::is_tree_type_pub(below_right.kind as i32))
    }) {
        Some(36)
    } else if cur.wall > 0 {
        Some(54)
    } else {
        None
    };
    match frame_x {
        Some(fx) => {
            if let Some(t) = world.tile_mut(x, y) {
                t.frame_x = fx;
            }
        }
        None => kill_tree_cell(world, x, y, no_item, destroy_object, kill, rng),
    }
}

/// `PlantCheck_IsBadTypeMatch` (`WorldGen.cs:82191-82202`), verbatim: `true`
/// means the plant does NOT match the ground under it.
fn plant_check_is_bad_type_match(down: i32, kind: i32) -> bool {
    if (kind != 3 || down == 2 || down == 477 || down == 78 || down == 380 || down == 579)
        && (kind != 73 || down == 2 || down == 477 || down == 78 || down == 380 || down == 579)
        && (kind != 24 || down == 23 || down == 661)
        && (kind != 61 || down == 60 || down == 226)
        && (kind != 74 || down == 60 || down == 226)
        && (kind != 71 || down == 70)
        && (kind != 110 || down == 109 || down == 492)
        && (kind != 113 || down == 109 || down == 492)
        && (kind != 201 || down == 199 || down == 662)
    {
        if kind == 637 {
            return down != 633;
        }
        return false;
    }
    true
}

/// `PlantCheck_TryGetNewType` (`WorldGen.cs:82118-82189`), verbatim: the
/// plant species that matches `down`, plus the mushroom/spore frame override
/// flag.
fn plant_check_try_get_new_type(
    down: i32,
    kind: &mut i32,
    frame_x: &mut i32,
    mushroom_or_spore: &mut bool,
) {
    *mushroom_or_spore = false;
    if matches!(*kind, 3 | 61 | 110 | 24) {
        *mushroom_or_spore = *frame_x == 144;
    }
    if *kind == 201 {
        *mushroom_or_spore = *frame_x == 270;
    }
    if (*kind == 3 || *kind == 73) && down != 2 && down != 477 && *frame_x >= 162 {
        *frame_x = 126;
    }
    if *kind == 74 && down != 60 && down != 226 && *frame_x >= 162 {
        *frame_x = 126;
    }
    match down {
        23 | 661 => {
            *kind = 24;
            if *frame_x >= 162 {
                *frame_x = 126;
            }
        }
        199 | 662 => *kind = 201,
        2 | 477 => {
            if *kind == 113 {
                *kind = 73;
            } else {
                *kind = 3;
            }
        }
        109 | 492 => {
            if *kind == 73 {
                *kind = 113;
            } else {
                *kind = 110;
            }
        }
        60 | 226 => {
            *kind = 61;
            while *frame_x > 126 {
                *frame_x -= 126;
            }
        }
        70 => {
            *kind = 71;
            while *frame_x > 72 {
                *frame_x -= 72;
            }
        }
        _ => {}
    }
}

/// `WorldGen.CheckSign` (`WorldGen.cs:43986`) — the 2x2 sign/grave
/// object check (`TileFrameImportant`'s `case 55/85/395/425/510/511/573`).
/// The integrity scan pins the frame-decoded origin; a broken/detached sign
/// kills the whole 2x2, removes the `Sign` record and spawns its one object
/// item. The tombstone arm (`case 85`) is the reported one-hit grave fix.
/// The tombstone's ghost tail (`WorldGen.cs:44146-44181`, NPC 316) is handled
/// in `check_object` (`:44173` `genRand.Next(num13)` → the `kill.ghost_summons`
/// request the app drains into `NPC.SpawnOnPlayer(plr, 316)`).
fn check_sign(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let kind = world.tile(x, y)?.kind;
    if !matches!(kind, 55 | 85 | 395 | 425 | 510 | 511 | 573) {
        return None;
    }
    if x < 2 || x + 3 > world.width || y < 2 || y + 3 > world.height {
        return None;
    }
    let here = *world.tile(x, y)?;
    let fx = i32::from(here.frame_x) / 18;
    let fy = i32::from(here.frame_y) / 18;
    let origin_x = x - fx % 2;
    let origin_y = y - fy % 2;
    let origin = *world.tile(origin_x, origin_y)?;
    let base_x = i32::from(origin.frame_x) / 18 / 2;
    let base_y = i32::from(origin.frame_y) / 18 / 2;
    // `:43585-43591` — the style index `num12` (the `while (num11 > 1)`
    // loop is integer division by two).
    let num12 = fx / 2;

    // `:43592-43609` — the 2x2 integrity scan.
    let mut flag = false;
    let mut col = 0;
    for k in origin_x..origin_x + 2 {
        let mut row = 0;
        for l in origin_y..origin_y + 2 {
            let Some(t) = world.tile(k, l) else {
                flag = true;
                break;
            };
            if !t.active() || t.kind != kind {
                flag = true;
                break;
            }
            if i32::from(t.frame_x) / 18 != col + base_x * 2
                || i32::from(t.frame_y) / 18 != row + base_y * 2
            {
                flag = true;
                break;
            }
            row += 1;
        }
        if flag {
            break;
        }
        col += 1;
    }

    let mut style_x = base_x;
    if !flag {
        if kind == 85 {
            // `:43611-43624` — the tombstone needs solid ground under both
            // bottom cells.
            if solid_tile_allow_bottom_slope(world, origin_x, origin_y + 2)
                && solid_tile_allow_bottom_slope(world, origin_x + 1, origin_y + 2)
            {
                style_x = num12;
            } else {
                flag = true;
            }
        } else {
            // `:43625-43670` — the attachment-style edge test: the current
            // style's edge must still be attachable, else the first edge
            // that is picks the new style, else the sign breaks.
            let attached = match num12 {
                0 => {
                    sign_top_edge(world, origin_x, origin_y + 2)
                        && sign_top_edge(world, origin_x + 1, origin_y + 2)
                }
                1 => {
                    sign_bottom_edge(world, origin_x, origin_y - 1)
                        && sign_bottom_edge(world, origin_x + 1, origin_y - 1)
                }
                2 => {
                    sign_right_edge(world, origin_x - 1, origin_y)
                        && sign_right_edge(world, origin_x - 1, origin_y + 1)
                }
                3 => {
                    sign_left_edge(world, origin_x + 2, origin_y)
                        && sign_left_edge(world, origin_x + 2, origin_y + 1)
                }
                4 => {
                    world.tile(origin_x, origin_y).is_some_and(|t| t.wall > 0)
                        && world.tile(origin_x + 1, origin_y).is_some_and(|t| t.wall > 0)
                        && world.tile(origin_x, origin_y + 1).is_some_and(|t| t.wall > 0)
                        && world.tile(origin_x + 1, origin_y + 1).is_some_and(|t| t.wall > 0)
                }
                _ => false,
            };
            if !attached {
                if sign_top_edge(world, origin_x, origin_y + 2)
                    && sign_top_edge(world, origin_x + 1, origin_y + 2)
                {
                    style_x = 0;
                } else if sign_bottom_edge(world, origin_x, origin_y - 1)
                    && sign_bottom_edge(world, origin_x + 1, origin_y - 1)
                {
                    style_x = 1;
                } else if sign_right_edge(world, origin_x - 1, origin_y)
                    && sign_right_edge(world, origin_x - 1, origin_y + 1)
                {
                    style_x = 2;
                } else if sign_left_edge(world, origin_x + 2, origin_y)
                    && sign_left_edge(world, origin_x + 2, origin_y + 1)
                {
                    style_x = 3;
                } else if world.tile(origin_x, origin_y).is_some_and(|t| t.wall > 0)
                    && world.tile(origin_x + 1, origin_y).is_some_and(|t| t.wall > 0)
                    && world.tile(origin_x, origin_y + 1).is_some_and(|t| t.wall > 0)
                    && world.tile(origin_x + 1, origin_y + 1).is_some_and(|t| t.wall > 0)
                {
                    style_x = 4;
                } else {
                    flag = true;
                }
            }
        }
    }

    if flag {
        // `:43671-43689` — destroy every cell of the object's type.
        let mut cells = Vec::with_capacity(4);
        for m in origin_x..origin_x + 2 {
            for n in origin_y..origin_y + 2 {
                if world.tile(m, n).is_some_and(|t| t.active() && t.kind == kind) {
                    cells.push((m, n));
                }
            }
        }
        // `:43686-43688` — `Sign.KillSign(num7, num8)` (skipped for 395).
        if kind != 395 {
            // `Sign.KillSign` (`Sign.cs:13-22`) nulls the slot in place.
            crate::wld::sections::signs::kill_at(&mut world.signs, origin_x, origin_y);
        }
        // `:44183-44186` — the item frame 395's 3270 drop at the origin
        // (`num7, num8`) + `TEItemFrame.Kill` follow the destroy loop; the
        // framing plan carries it (`drop_precedes_cells` false → after the
        // loop) and `anchor_teardown`'s 395 arm only teardowns the entity and
        // runs the direct-hit loop.
        let (drop_x, drop_y, item) = match kind {
            395 => (origin_x, origin_y, 3270),
            85 => {
                let item = if (6..=10).contains(&num12) {
                    3229 + num12 - 6
                } else if (1..=5).contains(&num12) {
                    1173 + num12 - 1
                } else {
                    321
                };
                // `:44141` — the C# spawns the tombstone at the CHECK cell.
                (x, y, item)
            }
            425 => (origin_x, origin_y, 3617),
            573 => (origin_x, origin_y, 4710),
            511 => (origin_x, origin_y, 4320),
            510 => (origin_x, origin_y, 4319),
            _ => (x, y, 171), // `case 55` falls to the default Sign item.
        };
        let drop = Some(ObjectDrop { prefix: None,
            style: 0, tile_kind: kind,
            x: drop_x,
            y: drop_y,
            item: Some(item),
        });
        return Some(CheckPlan {
            drop,
            cells,
            pot_event: None,
            herb_event: None,
            pile_event: None,
            pigronata_event: None,
            bulb_summon: None,
            ring: None,
            sound: None,
            cues: Vec::new(),
        });
    }

    // `:43764-43775` — the intact/re-attached sign rewrites its 2x2 frames.
    let base = 36 * style_x;
    for col in 0..2 {
        for row in 0..2 {
            if let Some(t) = world.tile_mut(origin_x + col, origin_y + row) {
                t.flags |= crate::tile::FLAG_ACTIVE;
                t.kind = kind;
                t.frame_x = (base + 18 * col) as i16;
                t.frame_y = (18 * row + base_y * 36) as i16;
            }
        }
    }
    None
}

/// `WorldGen.TopEdgeCanBeAttachedTo` (`WorldGen.cs:71141-71159`).
fn sign_top_edge(world: &World, x: i32, y: i32) -> bool {
    match world.tile(x, y) {
        None => true,
        Some(t) => {
            t.active()
                && (td::TILE_SOLID.has(t.kind) || td::TILE_SOLID_TOP.has(t.kind))
                && (!t.top_slope()
                    || (td::SET_PLATFORMS.has(t.kind)
                        && crate::torch::platform_proper_top_frame(t.frame_x)))
                && !t.half_brick()
                && !t.inactive()
        }
    }
}

/// `WorldGen.RightEdgeCanBeAttachedTo` (`:71161-71179`).
fn sign_right_edge(world: &World, x: i32, y: i32) -> bool {
    match world.tile(x, y) {
        None => true,
        Some(t) => {
            t.active()
                && td::TILE_SOLID.has(t.kind)
                && !td::TILE_SOLID_TOP.has(t.kind)
                && !t.right_slope()
                && !t.half_brick()
                && !t.inactive()
                && !crate::torch::NO_ATTACH.contains(&t.kind)
        }
    }
}

/// `WorldGen.LeftEdgeCanBeAttachedTo` (`:70420-70438`).
fn sign_left_edge(world: &World, x: i32, y: i32) -> bool {
    match world.tile(x, y) {
        None => true,
        Some(t) => {
            t.active()
                && td::TILE_SOLID.has(t.kind)
                && !td::TILE_SOLID_TOP.has(t.kind)
                && !t.left_slope()
                && !t.half_brick()
                && !t.inactive()
                && !crate::torch::NO_ATTACH.contains(&t.kind)
        }
    }
}

/// `WorldGen.BottomEdgeCanBeAttachedTo` (`:70440-70457`).
fn sign_bottom_edge(world: &World, x: i32, y: i32) -> bool {
    match world.tile(x, y) {
        None => true,
        Some(t) => {
            t.active()
                && td::TILE_SOLID.has(t.kind)
                && !td::TILE_SOLID_TOP.has(t.kind)
                && !t.bottom_slope()
                && !t.inactive()
                && !crate::torch::NO_ATTACH.contains(&t.kind)
        }
    }
}

/// `WorldGen.CactusFrame` (`WorldGen.cs:56899`), verbatim: the top
/// column walk (the lean corrections), the three arm cases (0 / -1 / 1) and
/// the neighbour-driven `frameX`/`frameY` combos. The caller has already run
/// `CheckCactus` (the C# `CactusFrame` re-runs it and returns on a kill; the
/// square walk keeps one call). A06-0085: a changed frame runs the C# tail's
/// `TileFrameCosmetic` on the four cardinal neighbours (`:57112-57120`).
fn cactus_frame(world: &mut World, i: i32, j: i32) {
    let start = match world.tile(i, j) {
        Some(t) if t.active() && t.kind == 80 => *t,
        _ => return,
    };
    let is_cactus = |w: &World, x: i32, y: i32| {
        w.tile(x, y).is_some_and(|t| t.active() && t.kind == 80)
    };
    let mut num = j;
    let mut num2 = i;
    while is_cactus(world, num2, num) {
        num += 1;
        if world.tile(num2, num).is_none() {
            return;
        }
        if !is_cactus(world, num2, num) {
            if is_cactus(world, num2 - 1, num)
                && is_cactus(world, num2 - 1, num - 1)
                && num2 >= i
            {
                num2 -= 1;
            }
            if is_cactus(world, num2 + 1, num)
                && is_cactus(world, num2 + 1, num - 1)
                && num2 <= i
            {
                num2 += 1;
            }
        }
    }
    num -= 1;
    // `num3 = i - num2`: 0 = straight column, -1 = top leans left/right.
    let num3 = i - num2;
    let t = |w: &World, x: i32, y: i32| -> i32 {
        match w.tile(x, y) {
            Some(t) if t.active() => i32::from(t.kind),
            _ => -1,
        }
    };
    let num4 = t(world, i - 2, j);
    let num5 = t(world, i - 1, j);
    let num6 = t(world, i + 1, j);
    // `:56951-56955` — ONLY the top cell (`num7`) maps the dye plant 227 to
    // cactus (80); num4/num5/num6/num8/num9/num10 read the raw type.
    let mut num7 = t(world, i, j - 1);
    if num7 == 227 {
        num7 = 80;
    }
    let num8 = t(world, i, j + 1);
    let num9 = t(world, i - 1, j + 1);
    let num10 = t(world, i + 1, j + 1);

    let mut num11 = start.frame_x;
    let mut num12 = start.frame_y;
    match num3 {
        0 => {
            if num7 != 80 {
                if num5 == 80 && num6 == 80 && num9 != 80 && num10 != 80 && num4 != 80 {
                    num11 = 90;
                    num12 = 0;
                } else if num5 == 80 && num9 != 80 && num4 != 80 {
                    num11 = 72;
                    num12 = 0;
                } else if num6 == 80 && num10 != 80 {
                    num11 = 18;
                    num12 = 0;
                } else {
                    num11 = 0;
                    num12 = 0;
                }
            } else if num5 == 80 && num6 == 80 && num9 != 80 && num10 != 80 && num4 != 80 {
                num11 = 90;
                num12 = 36;
            } else if num5 == 80 && num9 != 80 && num4 != 80 {
                num11 = 72;
                num12 = 36;
            } else if num6 == 80 && num10 != 80 {
                num11 = 18;
                num12 = 36;
            } else if num8 >= 0 && td::TILE_SOLID.has(num8 as u16) {
                num11 = 0;
                num12 = 36;
            } else {
                num11 = 0;
                num12 = 18;
            }
        }
        -1 => {
            if num6 == 80 {
                if num7 != 80 && num8 != 80 {
                    num11 = 108;
                    num12 = 36;
                } else if num8 != 80 {
                    num11 = 54;
                    num12 = 36;
                } else if num7 != 80 {
                    num11 = 54;
                    num12 = 0;
                } else {
                    num11 = 54;
                    num12 = 18;
                }
            } else if num7 != 80 {
                num11 = 54;
                num12 = 0;
            } else {
                num11 = 54;
                num12 = 18;
            }
        }
        1 => {
            if num5 == 80 {
                if num7 != 80 && num8 != 80 {
                    num11 = 108;
                    num12 = 18;
                } else if num8 != 80 {
                    num11 = 36;
                    num12 = 36;
                } else if num7 != 80 {
                    num11 = 36;
                    num12 = 0;
                } else {
                    num11 = 36;
                    num12 = 18;
                }
            } else if num7 != 80 {
                num11 = 36;
                num12 = 0;
            } else {
                num11 = 36;
                num12 = 18;
            }
        }
        _ => {}
    }
    if num11 != start.frame_x || num12 != start.frame_y {
        if let Some(t) = world.tile_mut(i, j) {
            t.frame_x = num11;
            t.frame_y = num12;
        }
        // A06-0085 / `WorldGen.cs:57112-57120`: the changed cactus frame
        // re-frames its four cardinal neighbours (left, up, down, right) with
        // their stored variants.
        crate::framing::cactus_neighbour_tail(world, i, j, 0);
    }
}

/// `CheckOrb`'s case-31 5-way drop roll (`WorldGen.cs:54785-54845`): drawn
/// AFTER the 2x2 `KillTile` loop (`:54762-54771` → `:54788`/`:54818`); the
/// forced first smash still draws then overrides to 0 (`:54789-54792`).
fn orb_case31_item(crimson: bool, forced_first: bool, rng: &mut UnifiedRandom) -> i32 {
    let mut pick = rng.next_range(0, 5);
    if forced_first {
        pick = 0;
    }
    if crimson {
        match pick {
            0 => 800,  // The Undertaker
            1 => 1256, // Crimson Rod
            2 => 802,  // The Rotted Fork
            3 => 3062, // Crimson Heart (the pet item)
            _ => 1290, // Panic Necklace
        }
    } else {
        match pick {
            0 => 96,  // The Musket
            1 => 64,  // Vilethorn
            2 => 162, // Ball O' Hurt
            3 => 115, // Shadow Orb (the pet item)
            _ => 111, // Band of Starpower
        }
    }
}

/// `WorldGen.CheckOrb` (`WorldGen.cs:54713-54898`) — the 2x2 object arm
/// shared by the Shadow Orb (31 — the crimson heart is its `frameX >= 36`
/// half, NOT tile 12), the Heart/Life Crystal object (12), the Mana
/// Crystal (639) and the placeable replica (696, W4-g85): the top-left
/// anchor snap, the integrity scan, the break plan and the drop switch
/// (`:54772-54887` — 696 → 5469/5470, 12 → 29, 639 → 109, 31 → the 5-way
/// tables). ONLY case 31 raises `shadowOrbSmashed`/`shadowOrbCount`
/// (`:54846-54847`); the boss-summon edge (`:54848-54875`'s `count >= 3`)
/// rides the sim pass (the app's `update_npcs` reads the count delta).
/// The case-0 gun + Musket Ball 100-stack pair resolves app-side
/// (`break_drop_events`, W4-g85).
fn check_orb(world: &mut World, x: i32, y: i32, _rng: &mut UnifiedRandom) -> Option<CheckPlan> {
    let t = world.tile(x, y)?;
    let kind = t.kind;
    let frame_x = t.frame_x as i32;
    let frame_y = t.frame_y as i32;
    // `:54731-54732`'s anchor: the 2x2's top-left — C# snaps one tile left
    // for ANY frameX other than 0/36 (`frameX != 0 && frameX != 36`), and one
    // tile up for any non-zero frameY.
    let ox = x - (if frame_x != 0 && frame_x != 36 { 1 } else { 0 });
    let oy = y - (if frame_y != 0 { 1 } else { 0 });
    let crimson = frame_x >= 36;
    let mut broken = false;
    let mut cells = Vec::with_capacity(4);
    for k in ox..ox + 2 {
        for l in oy..oy + 2 {
            let cell = world.tile(k, l);
            // `:54194` — `!tile.nactive() || tile.type != type`: the C#
            // integrity scan reads only the active bit and the kind (NO frame
            // comparison — an off-frame orb is left standing).
            let ok = cell.is_some_and(|c| c.active() && !c.inactive() && c.kind == kind);
            if !ok {
                broken = true;
            }
            // `:54214-54223` — the kill loop takes only the `type == type`
            // cells; a foreign cell inside the 2x2 survives.
            if cell.is_some_and(|c| c.kind == kind) {
                cells.push((k, l));
            }
        }
        // `:54204-54208` — the Life (12) / Mana (639) Crystal needs
        // `SolidTileAllowBottomSlope` under EACH of its two columns; the C#
        // checks this inside the `k` loop after the 2-cell integrity scan.
        if (kind == 12 || kind == 639)
            && world
                .tile(k, oy + 2)
                .is_some_and(|_| !solid_tile_allow_bottom_slope(world, k, oy + 2))
        {
            broken = true;
        }
    }
    if !broken {
        // `:54213-54214`: the intact object returns without a plan — the
        // break that triggered this check is a different cell.
        return None;
    }
    // `:54772-54887`'s drop switch (W4-g85 census fix): the four cases are
    // NOT one table — 696 drops the replica item (5469 orb / 5470 heart),
    // 12 drops the Life Crystal 29, 639 the Mana Crystal 109, all three
    // with NO roll and NO world flags; ONLY case 31 rolls the 5-way table
    // and raises `shadowOrbSmashed`/`shadowOrbCount` (`:54846-54847` sits
    // inside case 31). The 31 roll (`Main.rand.Next(5)`, drawn EVEN on the
    // forced first smash, then overridden to 0) is drawn AFTER the 2x2
    // `KillTile` loop (`:54762-54771` → `:54788`/`:54818`) in `check_object`,
    // not here (c27642). The case-0 Musket Ball stack
    // (`genRand.Next(100, 101)` ≡ 100, one draw) pairs app-side in
    // `break_drop_events` (the ObjectDrop carries the single item — the
    // two-item extension folds into the gun-id pairing, W4-g85).
    let item = match kind {
        // `:54776-54777` — the replica: `(!flag) ? 5469 : 5470`.
        696 => Some(if crimson { 5470 } else { 5469 }),
        // `:54779-54780` — the Heart object drops the Life Crystal.
        12 => Some(29),
        // `:54782-54783`.
        639 => Some(109),
        // `:54785-54845` — case 31: the item comes from the post-loop roll.
        _ => None,
    };
    // The 2x2's drop rect top-left (`WorldGen.cs:54777` — `num*16, num2*16`,
    // a 32x32 box). The centre conversion happens ONCE at the app's
    // ObjectDrop → spawn seam (W4-g34, the g78 centre-gap fix), so the record
    // carries the top-left like every other check — NOT a pre-centred cell.
    Some(CheckPlan {
        drop: Some(crate::edit::ObjectDrop { prefix: None,
            style: 0, tile_kind: kind,
            x: ox,
            y: oy,
            item,
        }),
        cells,
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        ring: None,
        bulb_summon: None,
        // `:54335-54342` - the tail sound at the CHECKED cell: the crimson
        // Heart (`flag` = frameX >= 36, `:54177-54180`) plays the killed
        // sound 4 style 1, everything else Shatter 13.
        // B3-15 - one sink only: the `cues` tail below is the single
        // `PlaySound` (`:54335-54342`); `check_sounds` is retired here so
        // the app does not play the same cue twice.
        sound: None,
        // `:54335-54342` — the tail OUTSIDE the netMode/generatingWorld
        // gate: the crimson heart (`flag`, frameX >= 36) plays the killed
        // cue 4 (style 1), the shadow orb / mana crystal the Shatter 13 —
        // both at the TRIGGER cell `(i, j)`, not the snapped origin.
        cues: vec![if crimson { (4, 1, x, y) } else { (13, 1, x, y) }],
    })
}

/// `WorldGen.Check2x1`'s case-29 arm (`WorldGen.cs:47486-47496`) for the
/// piggy bank: the 2x1 pair with the second cell's `frameX == first + 18`
/// (:47466-47469), and BOTH bottom cells must hold an active table tile
/// (`Main.tileTable[type]`) without halfBrick/topSlope — the case-29 arm
/// checks `Main.tileTable` directly, no `AnchorValid` fallback (unlike the
/// case-103 arm :47472-47485). The port's placement anchor is broader
/// (`AnchorType.Table` accepts platforms, `TileObject.cs:392-409`) — the
/// C# kill is stricter than its own placement, ported verbatim.
fn check_piggy(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let t = world.tile(x, y)?;
    let frame_x = t.frame_x as i32;
    let ox = x - frame_x / 18 % 2;
    let left = world.tile(ox, y);
    let right = world.tile(ox + 1, y);
    let left_x = left.map(|l| l.frame_x as i32).unwrap_or(i32::MIN);
    // :47466-47469: the pair intact = the right cell's frameX is first+18
    // and both cells are the same active kind.
    let intact = right.is_some_and(|c| c.frame_x as i32 == left_x + 18)
        && left.is_some_and(|c| c.active() && c.kind == 29)
        && right.is_some_and(|c| c.active() && c.kind == 29)
        // :47486-47496: both bottom cells on a table.
        && world
            .tile(ox, y + 1)
            .is_some_and(|b| b.active() && crate::tileobject::is_table(b.kind) && !b.half_brick() && !b.top_slope())
        && world
            .tile(ox + 1, y + 1)
            .is_some_and(|b| b.active() && crate::tileobject::is_table(b.kind) && !b.half_brick() && !b.top_slope());
    if intact {
        return None;
    }
    let region = [(ox, y), (ox + 1, y)];
    Some(CheckPlan {
        drop: Some(ObjectDrop { prefix: None,
            style: 0, tile_kind: 29,
            x: ox,
            y,
            // `:47697` — `Item.NewItem(..., 87)` (the Piggy Bank item).
            item: Some(87),
        }),
        cells: killable_cells(world, &region, 29),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        // `Check2x1`'s tail (`WorldGen.cs:47827-47828`) re-frames both cells;
        // the 2x1 bbox perimeter covers the same neighbourhood.
        ring: Some(region_ring(&region)),
        bulb_summon: None,
        // `:47695-47698` - the type-29 arm drops the bank (item 87, the
        // `ObjectDrop` above carries no item - the loot seam) and plays
        // Shatter 13 at the checked cell. B3-15: only the `cues` sink below
        // records it (the C# has one `PlaySound`).
        sound: None,
        // `:47698` — `PlaySound(13, i * 16, y * 16)`: the Shatter at the
        // TRIGGER cell `i` (the clicked cell), not the snapped origin.
        cues: vec![(13, 1, x, y)],
    })
}

/// `WorldGen.Check2x1`'s case-103 arm (`WorldGen.cs:47472-47485`, the bowl
/// pair): the same `frameX == first + 18` integrity (:47466) plus BOTH
/// bottom cells on a table — the plain `Main.tileTable` test OR
/// `AnchorValid(tile, AnchorType.Table)` (:47476/:47480 — the bowls accept
/// platforms, unlike the piggy bank's case-29 arm). The drop is the style
/// row `num3 = frameX / 18 >> 1` (:47446): 0 Bowl 356, 1 Dynasty Bowl 2235,
/// 2 Fancy Dishes 2242, 3 Glass Bowl 2243 (:47702-47719); the Shatter tail
/// plays at the trigger cell (:47718).
fn check_bowl(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let t = world.tile(x, y)?;
    let frame_x = t.frame_x as i32;
    let style = (frame_x / 18) >> 1; // `:47445-47446` — num2 >> 1
    let ox = x - frame_x / 18 % 2; // `:47448-47449`
    let left = world.tile(ox, y);
    let right = world.tile(ox + 1, y);
    let left_x = left.map(|l| l.frame_x as i32).unwrap_or(i32::MIN);
    let mut broken = !(right.is_some_and(|c| c.frame_x as i32 == left_x + 18)
        && left.is_some_and(|c| c.active() && c.kind == 103)
        && right.is_some_and(|c| c.active() && c.kind == 103));
    // `:47476-47483` — each bottom cell: the plain table test failing AND
    // the table anchor failing marks the pair broken.
    for bx in [ox, ox + 1] {
        let below_ok = world.tile(bx, y + 1).is_some_and(|b| {
            let plain_table = b.active()
                && crate::tileobject::is_table(b.kind)
                && !b.half_brick()
                && !b.top_slope();
            plain_table || anchor_valid_table(b)
        });
        if !below_ok {
            broken = true;
        }
    }
    if !broken {
        return None;
    }
    let item = match style {
        1 => 2235,
        2 => 2242,
        3 => 2243,
        _ => 356,
    };
    let region = [(ox, y), (ox + 1, y)];
    Some(CheckPlan {
        drop: Some(ObjectDrop { prefix: None,
            style: 0, tile_kind: 103,
            x: ox,
            y,
            item: Some(item),
        }),
        cells: killable_cells(world, &region, 103),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        // `Check2x1`'s tail (`WorldGen.cs:47827-47828`) re-frames both cells.
        ring: Some(region_ring(&region)),
        bulb_summon: None,
        // `:47718` — `SoundEngine.PlaySound(13, i*16, y*16)`: the Shatter at
        // the trigger cell (the same tail shape as the piggy's `:47698`).
        // B3-15: one sink only (`cues`); `check_sounds` retired.
        sound: None,
        cues: vec![(13, 1, x, y)],
    })
}

/// `WorldGen.Check1xX` (`WorldGen.cs:38204-38292`) for the lamp (93), the
/// 6-tall lamppost (92) and the hanging lamp 453: `num = 6` for 92 else 3,
/// the style row is `frameY / (18 * num)`, every column cell must match the
/// row frames and the cell below the column must be
/// `SolidTileAllowBottomSlope`. Drop (`:38269-38290`): 92 → 341, 453 →
/// 3744/3745/3743 by `frameX / 18` (`<2` / `>=4` / else), 93 →
/// `GetItemDrop_Lamps(style row)`.
fn check_lamp(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let kind = world.tile(x, y)?.kind;
    let height = if kind == 92 { 6 } else { 3 };
    let frame_x = world.tile(x, y)?.frame_x;
    let mut num2 = world.tile(x, y)?.frame_y as i32;
    let mut style_row = 0i32;
    while num2 >= 18 * height {
        num2 -= 18 * height;
        style_row += 1;
    }
    let oy = y - num2 / 18;
    let mut broken = false;
    let mut region = Vec::with_capacity(height as usize);
    for l in oy..oy + height {
        region.push((x, l));
        // The C# scan sets `flag` and CONTINUES (`WorldGen.cs:38226-38248`).
        let broken_cell = world.tile(x, l).is_none_or(|c| {
            !c.active()
                || c.kind != kind
                || c.frame_y != ((l - oy) * 18 + style_row * height * 18) as i16
                || c.frame_x != frame_x
        });
        if broken_cell {
            broken = true;
        }
    }
    if !solid_tile_allow_bottom_slope(world, x, oy + height) {
        broken = true;
    }
    if !broken {
        return None;
    }
    // `type == 92` → 341 (:38269-38272); `type == 453` → the
    // `num4 = frameX / 18` trio (:38273-38285); `type == 93` →
    // `GetItemDrop_Lamps(num3)` (:38286-38290).
    let item = match kind {
        92 => Some(341),
        453 => Some(if frame_x as i32 / 18 < 2 {
            3744
        } else if frame_x as i32 / 18 >= 4 {
            3743
        } else {
            3745
        }),
        93 => None,
        _ => None,
    };
    Some(CheckPlan {
        drop: Some(ObjectDrop { prefix: None,
            style: style_row,
            tile_kind: kind,
            x,
            y,
            item,
        }),
        cells: killable_cells(world, &region, kind),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        ring: None,
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
        // floats until a later break (`WorldGen.cs`'s check_lamp).
    })
}

/// `WorldGen.Check2xX` (`WorldGen.cs:38418-38722`) for the full 26-kind
/// group (`TileFrameImportant` dispatch `:87312-87339`): the 2-wide column
/// pair, 3 cells tall (5 for the clock 104, 4 for the fountain 207), the
/// style/column decode from `frameX % 36` and `frameY / 18` wrap, the
/// 2xheight integrity scan, the ceiling support arm of 465/531/591/592
/// (`:38508-38549`, 380/platform-top aware) or the two
/// `SolidTileAllowBottomSlope` floor cells under both columns, then the
/// per-kind check-level `Item.NewItem` at `(num, j)` (`:38577-38720`).
/// 104/105/207 keep `item: None` + their app-resolved style; 378 keeps its
/// dedicated [`check_training_dummy`] arm (TE kill + 32x48 rect).
fn check_2xx(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let kind = world.tile(x, y)?.kind;
    let t = *world.tile(x, y)?;
    let mut col_rem = i32::from(t.frame_x);
    while col_rem >= 36 {
        col_rem -= 36;
    }
    let ox = if col_rem == 18 { x - 1 } else { x };
    let height = if kind == 104 {
        5
    } else if kind == 207 {
        4
    } else {
        3
    };
    // c27648/c27649 — C# snaps `num` to the origin column first (`:38426-
    // 38432`) and reads `frameY` from `Main.tile[num, j]` (`:38437`), i.e.
    // the ANCHOR column, not the trigger cell.
    let anchor = *world.tile(ox, y)?;
    let anchor_frame_x = i32::from(anchor.frame_x);
    let anchor_frame_y = i32::from(anchor.frame_y);
    let mut row = anchor_frame_y / 18;
    let mut style_offset = 0i32;
    while row >= height {
        row -= height;
        style_offset += height * 18;
    }
    let oy = y - row;
    // `:38454-38457` — the 410 column drops the two-pixel style pad.
    if kind == 410 && style_offset != 0 {
        style_offset += 2;
    }
    let mut broken = false;
    let mut region = Vec::with_capacity((2 * height) as usize);
    for k in 0..height {
        for (dx, fx) in [(0i32, anchor_frame_x), (1, anchor_frame_x + 18)] {
            let cx = ox + dx;
            region.push((cx, oy + k));
            // The C# scan sets `flag` and CONTINUES — no early break, or the
            // sweep's cell list loses the rest of the body.
            let bad = world.tile(cx, oy + k).is_none_or(|c| {
                !c.active()
                    || c.kind != kind
                    || i32::from(c.frame_y) != k * 18 + style_offset
                    || i32::from(c.frame_x) != fx
            });
            if bad {
                broken = true;
            }
        }
    }
    if matches!(kind, 465 | 531 | 591 | 592) {
        // `:38508-38549` — the ceiling-mounted four check the cell above each
        // column (380 or platform cap top; a flat platform adds the 8-px
        // style offset and both columns must agree).
        let mut num7 = -1i32;
        for l in 0..2 {
            let above = world.tile(ox + l, oy - 1).copied().unwrap_or_default();
            let mut num8 = 0i32;
            let mut flag2;
            if kind != 531 && above.kind == 380 {
                flag2 = true;
            } else if kind != 531 && td::SET_PLATFORMS.has(above.kind) {
                if is_below_a_non_hammered_platform(world, ox + l, oy) {
                    num8 = 8;
                }
                flag2 = true;
            } else {
                flag2 = solid_tile_allow_top_slope(world, ox + l, oy - 1);
            }
            if flag2 {
                if num7 == -1 {
                    num7 = num8;
                }
                if num7 != num8 {
                    flag2 = false;
                }
            }
            if !flag2 {
                broken = true;
                break;
            }
        }
    } else if !solid_tile_allow_bottom_slope(world, ox, oy + height)
        || !solid_tile_allow_bottom_slope(world, ox + 1, oy + height)
    {
        broken = true;
    }
    if !broken {
        return None;
    }
    let style_raw = anchor_frame_x / 36;
    let (style, item) = match kind {
        // 104 -> GetItemDrop_Clocks, 105 -> StatueStyleToItem (frameY band
        // folded into the style index), 207 -> the fountain table: the app
        // resolver handles all three.
        104 | 207 => (style_raw, None),
        105 => (style_raw + (anchor_frame_y / 54 % 3) * 55, None),
        320 => (style_raw, Some(2496)),
        337 => (style_raw, Some(2702 + style_raw)),
        349 => (style_raw, Some(470)),
        356 => (style_raw, Some(3064)),
        410 => (style_raw, Some(3536 + style_raw)),
        456 => (style_raw, Some(3748)),
        465 => (style_raw, Some(3815)),
        480 => (style_raw, Some(4054)),
        489 => (style_raw, Some(4074)),
        506 => (style_raw, Some(4276)),
        509 => (style_raw, Some(4318)),
        531 => (style_raw, Some(4355)),
        545 => (style_raw, Some(4420)),
        560 => (style_raw, Some(4599 + style_raw)),
        591 => (style_raw, Some(4858 + style_raw)),
        592 => (style_raw, Some(4867)),
        657 => (style_raw, Some(5345)),
        658 => (style_raw, Some(5347)),
        663 => (style_raw, Some(5381)),
        720 => (style_raw, Some(5598)),
        721 => (style_raw, Some(5599)),
        725 => (style_raw, Some(5655)),
        _ => (style_raw, None),
    };
    Some(CheckPlan {
        drop: Some(ObjectDrop { prefix: None,
            style,
            tile_kind: kind,
            x: ox,
            y,
            item,
        }),
        cells: killable_cells(world, &region, kind),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        ring: None,
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
    })
}

/// `WorldGen.IsBelowANonHammeredPlatform(x, y)` (`WorldGen.cs:38724-38736`):
/// the cell above `y` is a flat, non-half-brick platform.
fn is_below_a_non_hammered_platform(world: &World, x: i32, y: i32) -> bool {
    if y < 1 {
        return false;
    }
    world.tile(x, y - 1).is_some_and(|t| {
        t.active() && td::SET_PLATFORMS.has(t.kind) && !t.half_brick() && t.slope() == 0
    })
}

/// `WorldGen.Check2xX` (`WorldGen.cs:38418-38722`) for the training dummy
/// (378): the 2x3 body, the anchor column from `frameX` reduced mod 36 == 18
/// (`:38426-38432`),
/// the 3-row height and style wrap from `frameY / 18` (`:38437-38453`), the
/// 2x3 integrity scan (`:38465-38507`) and the two
/// `SolidTileAllowBottomSlope` floor cells under both columns
/// (`:38552-38559`). A broken dummy kills all six 378 cells, drops the 3202
/// dummy (32x48 rect at `(num, j)`, `:38704`) and kills the
/// `TETrainingDummy` entity (`:38705`).
fn check_training_dummy(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let kind = world.tile(x, y)?.kind;
    if kind != 378 {
        return None;
    }
    let t = *world.tile(x, y)?;
    let mut col_rem = i32::from(t.frame_x);
    while col_rem >= 36 {
        col_rem -= 36;
    }
    let ox = if col_rem == 18 { x - 1 } else { x };
    // c27648/c27649 — row/style decode from the ANCHOR column's frameY
    // (`Main.tile[num, j].frameY`, C# `:38437`), not the trigger cell.
    let anchor = *world.tile(ox, y)?;
    let mut row = i32::from(anchor.frame_y) / 18;
    let mut style_offset = 0i32;
    while row >= 3 {
        row -= 3;
        style_offset += 3 * 18;
    }
    let oy = y - row;
    let top_frame_x = i32::from(anchor.frame_x);
    let mut broken = false;
    let mut region = Vec::with_capacity(6);
    for l in oy..oy + 3 {
        for (dx, fx) in [(0i32, top_frame_x), (1, top_frame_x + 18)] {
            let k = ox + dx;
            region.push((k, l));
            // The C# scan sets `flag` and CONTINUES — no early break, or the
            // sweep's cell list loses the rest of the row (`:38465-38507`).
            let bad = world.tile(k, l).is_none_or(|c| {
                !c.active()
                    || c.kind != 378
                    || i32::from(c.frame_y) != (l - oy) * 18 + style_offset
                    || i32::from(c.frame_x) != fx
            });
            if bad {
                broken = true;
            }
        }
    }
    if !solid_tile_allow_bottom_slope(world, ox, oy + 3)
        || !solid_tile_allow_bottom_slope(world, ox + 1, oy + 3)
    {
        broken = true;
    }
    if !broken {
        return None;
    }
    // `:38702-38706` — `TileEntityType<TETrainingDummy>.Kill(num, num6)`.
    if world
        .tile_entities
        .get_at(ox as i16, oy as i16)
        .is_some_and(|e| e.kind == TeKind::TrainingDummy)
    {
        world.tile_entities.remove_at(ox as i16, oy as i16);
    }
    Some(CheckPlan {
        drop: Some(ObjectDrop { prefix: None,
            style: 0,
            tile_kind: 378,
            x: ox,
            y,
            item: Some(3202),
        }),
        cells: killable_cells(world, &region, 378),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        ring: None,
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
        // floats until a later break (`WorldGen.cs`'s check_training_dummy).
    })
}

/// `WorldGen.CheckWeaponsRack` (`WorldGen.cs:46850-46924`): the old 3x3
/// weapons rack 334 needs its nine cells of kind 334 with a wall, their
/// `frameY == l*18` and the style-folded `frameX % 54 == k*18`
/// (`:46872-46895`); a broken rack drops the 2699 furniture (48x48 at the
/// trigger cell, `:46909`) and kills every active 334 cell in the 3x3 box
/// (`:46911-46922`). The `TileEntity.TryGetAt<TEWeaponsRack>` drop arm
/// (`:46900-46907`) cannot fire on a 334 tile (`TEWeaponsRack`'s validity
/// gate requires 471, `TEWeaponsRack.cs:35`).
fn check_weapons_rack(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let t = *world.tile(x, y)?;
    let oy = y - i32::from(t.frame_y) / 18;
    let mut num3 = i32::from(t.frame_x);
    let mut num4 = 0;
    while num3 >= 5000 {
        num3 -= 5000;
        num4 += 1;
    }
    if num4 != 0 {
        num3 = (num4 - 1) * 18;
    }
    num3 %= 54;
    let ox = x - num3 / 18;
    let mut broken = false;
    let mut region = Vec::with_capacity(9);
    for k in 0..3 {
        for l in 0..3 {
            let (cx, cy) = (ox + k, oy + l);
            region.push((cx, cy));
            let Some(c) = world.tile(cx, cy) else {
                broken = true;
                continue;
            };
            let mut fx = i32::from(c.frame_x);
            let mut n8 = 0;
            while fx >= 5000 {
                fx -= 5000;
                n8 += 1;
            }
            if n8 != 0 {
                fx = (n8 - 1) * 18;
            }
            fx %= 54;
            if !c.active()
                || c.kind != 334
                || c.wall == 0
                || i32::from(c.frame_y) != l * 18
                || fx != k * 18
            {
                broken = true;
            }
        }
    }
    if !broken {
        return None;
    }
    Some(CheckPlan {
        drop: Some(ObjectDrop { prefix: None,
            style: 0,
            tile_kind: 334,
            x,
            y,
            item: Some(2699),
        }),
        cells: killable_cells(world, &region, 334),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        ring: None,
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
        // floats until a later break (`WorldGen.cs`'s check_weapons_rack).
    })
}

/// `WorldGen.Check3x4` (`WorldGen.cs:50597-50694`) for the bookcase (101).
fn check_bookcase(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let kind = world.tile(x, y)?.kind;
    let t = world.tile(x, y)?;
    let mut style_col = t.frame_x as i32 / 18;
    let mut style_row = t.frame_y as i32 / 18;
    let mut sx = 0i32;
    let mut sy = 0i32;
    while style_col >= 3 {
        style_col -= 3;
        sx += 1;
    }
    while style_row >= 4 {
        style_row -= 4;
        sy += 1;
    }
    let ox = x - style_col;
    let oy = y - style_row;
    let mut broken = false;
    let mut region = Vec::with_capacity(12);
    for k in ox..ox + 3 {
        for l in oy..oy + 4 {
            region.push((k, l));
            let expected = (
                (sx * 54 + (k - ox) * 18) as i16,
                (sy * 72 + (l - oy) * 18) as i16,
            );
            if world
                .tile(k, l)
                .is_none_or(|c| !c.active() || c.kind != kind || (c.frame_x, c.frame_y) != expected)
            {
                broken = true;
            }
        }
        if !solid_tile_allow_bottom_slope(world, k, oy + 4) {
            broken = true;
        }
    }
    if !broken {
        return None;
    }
    Some(CheckPlan {
        drop: Some(ObjectDrop { prefix: None,
            style: sx,
            tile_kind: kind,
            x,
            y,
            // `Check3x4`'s drop switch (:50659-50685): 101 -> bookcase by
            // style, 102 -> 355, 463 -> 3813, 617 -> 5110 (style 27) else
            // `4924 + style`.
            item: match kind {
                101 => None,
                102 => Some(355),
                463 => Some(3813),
                617 => Some(if sx == 27 { 5110 } else { 4924 + sx }),
                _ => None,
            },
        }),
        cells: killable_cells(world, &region, kind),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        // `Check3x4`'s tail (`WorldGen.cs:50687-50693`) frames the 5x5 box
        // around the origin (num ±1..+3) — a fixed 5 rows, not the 6 that
        // `region_ring` derives from the 3x4 body.
        ring: Some(((ox - 1, oy - 1), (ox + 3, oy + 3))),
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
    })
}

/// `WorldGen.Check1x2Top` (`WorldGen.cs:47163-47273`) for the hanging lantern
/// (42), the firefly/lightning-bug/lavafly/shimmerfly bottles (270/271/581/
/// 660), the soul bottles (572) and the Dead-Cells display jar (698): the two
/// cells carry the style-row frames and the tile ABOVE anchors them. The
/// anchor judge (:47217-47219): `flag2` (42/270/271/572/581/660) accepts a
/// platform or planter-box 380; `flag3` (698 only) additionally accepts a
/// rope; every kind accepts a solid non-solid-top above. The drop
/// (:47244-47271): the lantern rides `GetItemDrop_Lanterns(style)` (style 0 →
/// 136 via `by_tile`), the bottles drop their fixed bottle item, the soul
/// bottles `4695 + style`, the jar 5472.
fn check_1x2_top(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let kind = world.tile(x, y)?.kind;
    let mut num2 = world.tile(x, y)?.frame_y as i32 / 18;
    let mut style_row = 0i32;
    while num2 >= 2 {
        num2 -= 2;
        style_row += 1;
    }
    let oy = y - num2;
    let top_frame = (style_row * 36) as i16;
    let mut broken = false;
    let region = vec![(x, oy), (x, oy + 1)];
    let top = world.tile(x, oy);
    let bot = world.tile(x, oy + 1);
    if !top.is_some_and(|c| c.kind == kind && c.frame_y == top_frame)
        || !bot.is_some_and(|c| c.kind == kind && c.frame_y == top_frame + 18)
    {
        broken = true;
    }
    // The anchor judge (:47202-47219). `flag2` = the platform/380 group
    // (42/270/271/572/581/660) AND the jar 698 — the C# sets BOTH bits for
    // 698 (`case 698: flag2 = true; flag3 = true;`, :47212-47215), so a
    // platform above anchors it as well as a rope; `flag3` = the rope bit.
    let flag2 = matches!(kind, 42 | 270 | 271 | 572 | 581 | 660 | 698);
    let flag3 = kind == 698;
    let above = world.tile(x, oy - 1);
    let platform_ok =
        above.is_some_and(|a| a.active() && (td::SET_PLATFORMS.has(a.kind) || a.kind == 380));
    let rope_ok = above.is_some_and(|a| a.active() && td::TILE_ROPE.has(a.kind));
    let solid_ok = above.is_some_and(|a| {
        crate::tileobject::nactive(a)
            && td::TILE_SOLID.has(a.kind)
            && !td::TILE_SOLID_TOP.has(a.kind)
    });
    // :47219 — `(!flag2 || !flag4) && (!flag3 || !flag5) && !solid`.
    if (!flag2 || !platform_ok) && (!flag3 || !rope_ok) && !solid_ok {
        broken = true;
    }
    if !broken {
        return None;
    }
    // The drop (:47244-47271). The lantern's style table resolves through
    // `by_tile` (style 0 → 136); the bottles/jar carry fixed items, the soul
    // bottles `4695 + style`.
    let item = match kind {
        270 => Some(1993), // FireflyinaBottle
        271 => Some(2005), // LightningBuginaBottle
        581 => Some(4848), // LavaflyinaBottle
        660 => Some(5351), // ShimmerflyinaBottle
        572 => Some(4695 + style_row), // SoulBottles
        698 => Some(5472), // DeadCellsDisplayJar
        _ => None,         // 42 lantern → by_tile (GetItemDrop_Lanterns)
    };
    Some(CheckPlan {
        drop: Some(ObjectDrop { prefix: None,
            style: style_row,
            tile_kind: kind,
            x,
            y: oy,
            item,
        }),
        cells: killable_cells(world, &region, kind),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        ring: None,
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
        // floats until a later break (`WorldGen.cs`'s check_lantern).
        // floats until a later break (`WorldGen.cs`'s Check1x2Top has no tail).
    })
}

/// `WorldGen.Check4x2` (`WorldGen.cs:47871-47969`) for the bed (79) and the
/// bathtub (90): the four cells carry the style frames (the second style
/// column continues at frameX 72) and the floor row is solid-or-platform.
fn check_bed_bathtub(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let kind = world.tile(x, y)?.kind;
    let t = world.tile(x, y)?;
    let frame_x = t.frame_x as i32;
    // `:47879` — 487 anchors by `frameX / 18 % 4` (and carries its style in
    // the frameX 72-px columns, `:47892-47895`), the beds/bathtubs 79/90 by
    // `frameX / 18` with the second style column at frameX >= 72 (+4).
    let mut ox = if kind == 487 {
        x + frame_x / 18 % 4 * -1
    } else {
        x + frame_x / 18 * -1
    };
    if (kind == 79 || kind == 90) && frame_x >= 72 {
        ox += 4;
    }
    let mut num2 = t.frame_y as i32 / 18;
    let mut style_row = 0i32;
    while num2 > 1 {
        num2 -= 2;
        style_row += 1;
    }
    let oy = y - num2;
    if kind == 487 {
        style_row = frame_x / 72;
    }
    let second_col = (kind == 79 || kind == 90) && frame_x >= 72;
    let mut broken = false;
    let mut region = Vec::with_capacity(12);
    for k in ox..ox + 4 {
        for l in oy..oy + 2 {
            region.push((k, l));
            let mut fx = (k - ox) * 18;
            let mut fy = (l - oy) * 18;
            if second_col {
                fx = (k - ox + 4) * 18;
            }
            if kind == 487 {
                fx += style_row * 72;
            } else {
                fy += style_row * 36;
            }
            let expected = (fx as i16, fy as i16);
            if world
                .tile(k, l)
                .is_none_or(|c| !c.active() || c.kind != kind || (c.frame_x, c.frame_y) != expected)
            {
                broken = true;
            }
        }
        // `:47937-47946` — the C# destroy sweep is 4x3 (`n < num2 + 3`): the
        // floor row is killed too when it still carries the object's own kind.
        // The frame test above stays 4x2 (the integrity test is the bed body);
        // the cell lands in `region` in the C#'s x-outer/y-inner order.
        region.push((k, oy + 2));
        // `SolidTileAllowBottomSlope` or a platform (`:47927`).
        let floor = world.tile(k, oy + 2);
        let floor_ok = floor.is_some_and(|f| {
            solid_tile_allow_bottom_slope(world, k, oy + 2)
                || (f.active() && td::SET_PLATFORMS.has(f.kind))
        });
        if !floor_ok {
            broken = true;
        }
    }
    if !broken {
        return None;
    }
    Some(CheckPlan {
        drop: Some(ObjectDrop { prefix: None,
            // `:47949`/`:47958` — `GetItemDrop_Beds/Bathtubs(num3)`: the drop
            // is STYLE-keyed by the `style_row` computed above. 487 uses
            // `GetItemDrop_PicnicTables(num3)` (`:40680-40687`, 4064 except
            // style 1 → 4065), resolved in-core; 79/90 keep the registry's
            // `object_drop` style tables.
            style: style_row,
            tile_kind: kind,
            x,
            y,
            item: (kind == 487).then(|| if style_row == 1 { 4065 } else { 4064 }),
        }),
        cells: killable_cells(world, &region, kind),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        // B3-18 — `WorldGen.cs:47962-47968`: the C# frames
        // `num-1..num+3` × `num2-1..num2+3` (a 5×5 square). The generic
        // `region_ring` would add one column on BOTH axes (6×4) and lose
        // the bottom row; build the explicit bounds here.
        ring: Some(((ox - 1, oy - 1), (ox + 3, oy + 3))),
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
    })
}

/// `WorldGen.Check2x2Style` (`WorldGen.cs:52832-52975`) for the pumpkin
/// (254), the party present (457, W4-f41 — the `TileFrameImportant` gate
/// `:85649`'s `type != 457` falls through to `goto case 254` `:85950-85952`)
/// and the fake-chest family (96/441/468): the origin decode walks
/// `frameY / 18` down by 2 and `frameX / 18` down by 2 counting styles
/// (`:52841-52853`), the 2x2 cells need the matching kind and the
/// style-column `frameX` (the row frames are NOT checked — the C# checks
/// only `frameX`, `:52862`), and both floor cells must be
/// `SolidTileAllowBottomSlope` (`:52867`; for 254 the active floor cell must
/// also be grass 2/109 or corruption/crimson 477/492, `:52873-52885`).
/// Drop = `case 254` pumpkin-seed ladder / `case 457` → 3749
/// (`:52910-52935`) at the trigger cell; the tail's 4x4 `TileFrame` ring
/// (`:52968-52974`) — the C# rings `num3-1..num3+3` x `num-1..num+3`.
fn check_2x2_style(world: &mut World, x: i32, y: i32, kind: u16) -> Option<CheckPlan> {
    let t = world.tile(x, y)?;
    // `:52841-52844` — the origin row.
    let mut row = t.frame_y as i32 / 18;
    while row > 1 {
        row -= 2;
    }
    let oy = y - row;
    // `:52845-52853` — the origin column + the style offset.
    let mut col = t.frame_x as i32 / 18;
    let mut style = 0i32;
    while col > 1 {
        col -= 2;
        style += 1;
    }
    let ox = x - col;
    let style_x = style * 36;
    let mut broken = false;
    let mut region = Vec::with_capacity(4);
    for k in ox..ox + 2 {
        for l in oy..oy + 2 {
            region.push((k, l));
            // `:52862` — the frameX check ONLY (the C# never checks frameY
            // here — the style rows share the column frames).
            let expected_fx = ((k - ox) * 18 + style_x) as i16;
            if world
                .tile(k, l)
                .is_none_or(|c| !c.active() || c.kind != kind || c.frame_x != expected_fx)
            {
                broken = true;
            }
        }
        // `:52867-52870` — the floor cell.
        if !solid_tile_allow_bottom_slope(world, k, oy + 2) {
            broken = true;
        } else if kind == 254 {
            // `:52873-52885` — the 254-only ground-kind arm: an active floor
            // cell other than grass 2 / hallowed grass 109 / corruption 477 /
            // crimson 492 breaks the pumpkin.
            if let Some(below) = world.tile(k, oy + 2) {
                if below.active() && !matches!(below.kind, 2 | 109 | 477 | 492) {
                    broken = true;
                }
            }
        }
    }
    if !broken {
        return None;
    }
    Some(CheckPlan {
        // c27655 — the pumpkin's drop rides the RNG-deferred `pile_event`
        // (genRand draws after the kill loop, `:52910-52933`); the other
        // kinds carry a direct item.
        drop: (kind != 254).then(|| ObjectDrop { prefix: None,
            style,
            tile_kind: kind,
            x,
            y,
            // `:52934-52935` - 457 `Item.NewItem(..., 3749)`; 96
            // (`Check2x2Style`'s `case 96`, :52937-52947): style 0 -> 345,
            // style 1 -> 1791. The BasicChestFake 441/468 arms call
            // `GetItemDrop_FakeChests(num4, secondType)` (`:52948-52965`).
            item: match kind {
                457 => Some(3749),
                // `:52937-52947` — `case 96` spawns only for style 0/1; any
                // other style falls through with no item.
                96 => match style {
                    0 => Some(345),
                    1 => Some(1791),
                    _ => None,
                },
                441 => {
                    let v = fake_chest_drop(style, false);
                    (v != -1).then_some(v)
                }
                468 => {
                    let v = fake_chest_drop(style, true);
                    (v != -1).then_some(v)
                }
                _ => None,
            },
        }),
        cells: killable_cells(world, &region, kind),
        pot_event: None,
        herb_event: None,
        // `:52910-52933` — the 254 ladder keyed on the pre-kill trigger
        // `frameX` (genRand draws deferred to the app drop phase).
        pile_event: (kind == 254).then(|| PileLootEvent {
            kind: 254,
            frame_x: i32::from(t.frame_x),
            x,
            y,
        }),
        ring: Some(region_ring(&region)),
        pigronata_event: None,
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
    })
}

/// `WorldGen.GetItemDrop_FakeChests` (`WorldGen.cs:42276-42522`): the
/// BasicChestFake 441/468 style tables. Returns the item id or `-1` (no drop).
fn fake_chest_drop(style: i32, second_type: bool) -> i32 {
    if second_type {
        match style {
            1 => 3887,
            2 => 3950,
            3 => 3976,
            4 | 13 => -1,
            5 => 4164,
            6 => 4185,
            7 => 4206,
            8 => 4227,
            9 => 4266,
            10 => 4268,
            11 => 4585,
            12 => 4713,
            14 => 5167,
            15 => 5188,
            16 => 5209,
            17 => 5567,
            18 => 5620,
            19 => 5708,
            20 => 5731,
            21 => 5754,
            22 => 5776,
            23 => 5797,
            24 => 5818,
            25 => 5839,
            26 => 5857,
            27 => 5878,
            28 => 5897,
            29 => 5918,
            30 => 5952,
            31 => 5974,
            32 => 5995,
            33 => 6018,
            34 => 6041,
            35 => 6064,
            36 => 6087,
            37 => 6131,
            _ => 3886,
        }
    } else {
        match style {
            1 => 3666,
            3 => 3667,
            7 => 3668,
            8 => 3669,
            9 => 3670,
            10 => 3671,
            11 => 3672,
            12 => 3673,
            13 => 3674,
            14 => 3675,
            15 => 3676,
            16 => 3677,
            17 => 3678,
            18 => 3679,
            19 => 3680,
            20 => 3681,
            21 => 3682,
            22 => 3683,
            28 => 3684,
            29 => 3685,
            30 => 3686,
            31 => 3687,
            32 => 3688,
            33 => 3689,
            34 => 3690,
            35 => 3691,
            37 => 3692,
            39 => 3693,
            41 => 3694,
            42 => 3695,
            43 => 3696,
            44 => 3697,
            45 => 3698,
            46 => 3699,
            47 => 3700,
            48 => 3701,
            49 => 3702,
            50 => 3703,
            51 => 3704,
            _ => 3665,
        }
    }
}

/// `Check2x2`'s boulder-trap projectile tail (`WorldGen.cs:49228-49266`): the
/// 11 boulder-family 2x2 kinds spawn `Projectile.NewProjectile(..., 0f, 0f,
/// type, damage, 10f, Main.myPlayer)` under `!isGeneratingOrLoadingWorld &&
/// Main.netMode != 1` (the C# table: 138→99/70, 484→727/35, 654→1002/400,
/// 664→1013/70, 665→1014/70, 711→1047/100, 712→1048/50, 713→1053/70,
/// 714→1054/50, 715→1055/70, 716→1057/70). 654 spawns at the 2x2 centre
/// `(ox*16+8, oy*16+8)`; the other ten at `(ox*16+15.5, oy*16+16)`.
fn boulder_trap_projectile(kind: u16, ox: i32, oy: i32, kill: &mut TileKill) {
    // A06-0001 / `WorldGen.cs:49228` — `Main.netMode != 1`: a client records
    // no rolling-boulder spawn (the server sends it via `27`).
    if net_client_kill() {
        return;
    }
    // C1076 / `WorldGen.cs:49228` — `!isGeneratingOrLoadingWorld`: the spawn
    // is suppressed during worldgen/load settle (the other half of the C#
    // `if (!isGeneratingOrLoadingWorld && Main.netMode != 1)` gate).
    if generating_or_loading_frame() {
        return;
    }
    let (ptype, damage) = match kind {
        138 => (99u16, 70i32),
        484 => (727, 35),
        654 => (1002, 400),
        664 => (1013, 70),
        711 => (1047, 100),
        665 => (1014, 70),
        712 => (1048, 50),
        713 => (1053, 70),
        714 => (1054, 50),
        715 => (1055, 70),
        716 => (1057, 70),
        _ => return,
    };
    let (px, py) = if kind == 654 {
        (ox as f32 * 16.0 + 8.0, oy as f32 * 16.0 + 8.0)
    } else {
        (ox as f32 * 16.0 + 15.5, oy as f32 * 16.0 + 16.0)
    };
    kill.boulder_projectiles.push((ptype, px, py, damage));
}

/// `WorldGen.Check2x2` (`WorldGen.cs:48865-49275`) for the default group
/// (candelabra 100, sink 172, water-cage family, Palworld eggs 751/752) and
/// the c2993 arms: the 2x2 frame group `335/411/490/564/565/594`, the
/// `goto case 132` group `132/138/142/143/484/664/665/711/712` and the
/// `652/654/713-716` set. The default decode is `frameX / 18` back to the
/// origin (+ the second style column at `>= 2`), the sink's 38-px style row,
/// the 2x2 frame check, the hanging 95/126 or solid/table floor test. The
/// boulder kinds skip the per-column floor gate and use the
/// container-backed `CheckBoulderChest` support at the tail; 132 runs its own
/// origin/floor check (including the `frameX +/-72` wall-backed re-style);
/// 652 carries its style column in `frameX / 36` and the `(num, 195/62/331)`
/// drop. The 2x2 kills close with the 4x4 single-cell `TileFrame` ring.
fn check_2x2(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let kind = world.tile(x, y)?.kind;
    let t = *world.tile(x, y)?;
    let frame_x = i32::from(t.frame_x);
    let frame_y = i32::from(t.frame_y);
    let full = if kind == 172 { 38 } else { 36 };
    let mut num = 0i32;
    let mut ox = x - frame_x / 18;
    if kind == 652 {
        // `:48895-48899` — the 652 style lives in `frameX / 36`; the column
        // comes from `frameX % 36 / 18` and the style offset is `num7 * 36`.
        let style_column = frame_x / 36;
        ox = x - frame_x % 36 / 18;
        num = style_column * 36;
    } else if ox < x - 1 {
        ox += 2;
        num = 36;
    }
    let mut num4 = frame_y;
    let mut style_row = 0i32;
    while num4 >= full {
        num4 -= full;
        style_row += 1;
    }
    let mut oy = y - num4 / 18;
    let mut broken = false;
    let mut region = Vec::with_capacity(4);
    for k in ox..ox + 2 {
        for l in oy..oy + 2 {
            region.push((k, l));
            let expected = (
                ((k - ox) * 18 + num) as i16,
                ((l - oy) * 18 + style_row * full) as i16,
            );
            if world
                .tile(k, l)
                .is_none_or(|c| !c.active() || c.kind != kind || (c.frame_x, c.frame_y) != expected)
            {
                broken = true;
            }
        }
        // `:48912-48919`: the hanging 95/126 test the tile ABOVE (solid,
        // non-solidTop); every other non-boulder, non-132 kind keeps the
        // solid-or-table floor without half-bricks (`:48920-48931`).
        if kind == 95 || kind == 126 {
            let above = world.tile(k, oy - 1);
            let above_ok = above.is_some_and(|f| {
                f.active() && td::TILE_SOLID.has(f.kind) && !td::TILE_SOLID_TOP.has(f.kind)
            });
            if !above_ok {
                broken = true;
            }
        } else if !td::SET_BOULDERS.has(kind) && kind != 132 {
            let floor = world.tile(k, oy + 2);
            let floor_ok = floor.is_some_and(|f| {
                f.active() && (td::TILE_SOLID.has(f.kind) || crate::tileobject::is_tile_table(f.kind))
            }) && !floor.is_some_and(|f| f.half_brick());
            if !floor_ok {
                broken = true;
            }
        }
    }
    if td::SET_BOULDERS.has(kind) {
        // `:48933-48949` — a boulder on a container-backed cell (chest,
        // dresser, fake chest, display doll, hat rack) stays; otherwise both
        // floor cells must pass `SolidTileAllowBottomSlope`.
        let above_kind = |cx: i32| world.tile(cx, oy - 1).map(|c| c.kind);
        let is_container = |k: Option<u16>| {
            k.is_some_and(|k| {
                td::SET_BASIC_CHEST.has(k)
                    || td::SET_BASIC_CHEST_FAKE.has(k)
                    || matches!(k, 88 | 470 | 475)
            })
        };
        if !is_container(above_kind(ox))
            && !is_container(above_kind(ox + 1))
            && !solid_tile_allow_bottom_slope(world, ox, oy + 2)
            && !solid_tile_allow_bottom_slope(world, ox + 1, oy + 2)
        {
            broken = true;
        }
    } else if kind == 132 {
        // `:48950-49022` — the boulder 132 re-derives its origin, re-checks
        // the frames and either breaks (wall-less floor failure), adds 72 to
        // the frameX columns (wall-backed, style < 72) or strips the 72
        // (supported, style >= 72).
        broken = false;
        oy = y - frame_y / 18;
        let mut style_x = 0i32;
        let mut ox2 = x - frame_x / 18;
        while ox2 < x - 1 {
            ox2 += 2;
            style_x += 36;
        }
        ox = ox2;
        style_row = 0;
        region.clear();
        for m in ox..ox + 2 {
            for n in oy..oy + 2 {
                region.push((m, n));
                if let Some(c) = world.tile(m, n) {
                    if !c.active()
                        || c.kind != 132
                        || i32::from(c.frame_x) != (m - ox) * 18 + style_x
                        || i32::from(c.frame_y) != (n - oy) * 18
                    {
                        broken = true;
                    }
                }
            }
        }
        let mut floor_bad_any = false;
        for cx in [ox, ox + 1] {
            let bad = world.tile(cx, oy + 2).is_none_or(|f| {
                !f.active()
                    || (!td::TILE_SOLID.has(f.kind) && !td::TILE_SOLID_TOP.has(f.kind))
                    || f.half_brick()
                    || (f.slope() != 0 && !f.bottom_slope())
            });
            if bad {
                floor_bad_any = true;
            }
        }
        if floor_bad_any {
            let wall_missing = (ox..ox + 2).any(|m| {
                (oy..oy + 2).any(|n| world.tile(m, n).is_none_or(|c| c.wall < 1))
            });
            if wall_missing {
                broken = true;
            } else if style_x < 72 {
                for m in ox..ox + 2 {
                    for n in oy..oy + 2 {
                        if let Some(c) = world.tile_mut(m, n) {
                            c.frame_x += 72;
                        }
                    }
                }
            }
        } else if style_x >= 72 {
            for m in ox..ox + 2 {
                for n in oy..oy + 2 {
                    if let Some(c) = world.tile_mut(m, n) {
                        c.frame_x -= 72;
                    }
                }
            }
        }
    }
    if !broken {
        return None;
    }
    // The drop switch (`WorldGen.cs:49040-49227`): fixed items for the added
    // c2993 kinds; 100/172/fake kinds keep their style resolution; every
    // water-cage kind's drop equals its placing item. The boulder family
    // 138/484/654/664/665/711-716 leaves `num14 == 0` (:49039) — no
    // `Item.NewItem` runs; the tail switch (:49230-49265) spawns a projectile
    // instead, so those kinds carry NO `ObjectDrop` at all.
    let projectile_only = matches!(kind, 138 | 484 | 654 | 664 | 665 | 711..=716);
    let style_652 = if kind == 652 { frame_x / 36 } else { 0 };
    let item = match kind {
        751 => Some(5667),
        752 => Some(6142),
        94 => Some(352),
        95 => Some(344),
        97 => Some(346),
        98 => Some(347),
        99 => Some(348),
        125 => Some(487),
        126 => Some(488),
        173 => Some(714),
        287 => Some(2177),
        319 => Some(2490),
        621 => Some(3750),
        622 => Some(5008),
        132 => Some(513),
        142 => Some(581),
        143 => Some(582),
        335 => Some(2700),
        411 => Some(3545),
        490 => Some(4075),
        564 => Some(4553),
        565 => Some(4552),
        594 => Some(4869),
        652 => Some(if style_652 < 3 {
            195
        } else if style_652 < 6 {
            62
        } else {
            331
        }),
        _ => None,
    };
    let drop = if projectile_only {
        None
    } else {
        Some(ObjectDrop { prefix: None,
            // C# reads `num5` (the style row) for the candelabra (100) and
            // sink (172) drops (`:48700-48702` / `:48744-48746`).
            style: if kind == 652 { style_652 } else { style_row },
            tile_kind: kind,
            x,
            y,
            item,
        })
    };
    Some(CheckPlan {
        drop,
        cells: killable_cells(world, &region, kind),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
        // :49267-49274 — Check2x2 closes with a 4x4 single-cell TileFrame ring
        // around the 2x2.
        ring: Some(region_ring(&region)),
    })
}

/// `WorldGen.Check3x3`'s bottom-support arm (`WorldGen.cs:53599-53815`) —
/// the group the C# lists at `:53654` (106/212/219/220/228/231/243/247/283,
/// 300-308, 354/355/406/412/452/455/491/499/642/733): the nine cells must carry
/// the matching kind and the style frames, and all three cells of the row
/// below the object must be `SolidTileAllowBottomSlope` (`:53656-53667`).
/// Otherwise `destroyObject` kills the whole 3x3 and the object's item drops at
/// the trigger cell (`:53699-53807`, 219 → 997, 642 → 5296). The frame check is
/// the same math `check_chandelier` ports.
fn check_3x3_bottom(world: &mut World, x: i32, y: i32, kind: u16) -> Option<CheckPlan> {
    let t = world.tile(x, y)?;
    let mut style_col = t.frame_x as i32 / 18;
    let mut sx = 0i32;
    while style_col >= 3 {
        style_col -= 3;
        sx += 1;
    }
    let ox = x - style_col;
    let style_x = 54 * sx;
    let style_row = t.frame_y as i32 / 54;
    let oy = y - (t.frame_y as i32 % 54 / 18);
    let mut broken = false;
    let mut region = Vec::with_capacity(9);
    for k in ox..ox + 3 {
        for l in oy..oy + 3 {
            region.push((k, l));
            let expected = (
                ((k - ox) * 18 + style_x) as i16,
                ((l - oy) * 18 + style_row * 54) as i16,
            );
            if world
                .tile(k, l)
                .is_none_or(|c| !c.active() || c.kind != kind || (c.frame_x, c.frame_y) != expected)
            {
                broken = true;
            }
        }
    }
    // `:53656-53667` — the three cells below the object, each judged by
    // `SolidTileAllowBottomSlope` (`:70928`: solid OR solidTop, active,
    // non-actuated, non-halfBrick, top slope only for a proper platform top).
    // `:53639-53653` — the 753 arm accepts a non-actuated 753 cell below as
    // its support (`!SolidTileAllowBottomSlope && (!nactive || type != 753)`
    // marks the object broken).
    for n in ox..ox + 3 {
        if kind == 753 {
            let below = world.tile(n, oy + 3);
            let boulder_support = below
                .is_some_and(|c| crate::tileobject::nactive(c) && c.kind == 753);
            if !solid_tile_allow_bottom_slope(world, n, oy + 3) && !boulder_support {
                broken = true;
                break;
            }
        } else if !solid_tile_allow_bottom_slope(world, n, oy + 3) {
            broken = true;
            break;
        }
    }
    // `:53680-53683` — the worldgen-only larva rescue: `generatingWorld &&
    // !Main.tileSolid[225] && type == 231` clears the break flag.
    // A06-0075: the C# gate is `generatingWorld`, not `isGeneratingOrLoadingWorld`.
    if broken
        && kind == 231
        && crate::framing::generating_world()
        && !td::TILE_SOLID.has(225)
    {
        broken = false;
    }
    if !broken {
        return None;
    }
    Some(CheckPlan {
        drop: Some(ObjectDrop { prefix: None,
            style: 0, tile_kind: kind,
            x,
            y,
            // `:53699-53807` — the item per tile kind. 219 → 997 (:53710-
            // 53712), 642 → 5296 (:53713-53715); 455 → 3747 (:53764-53766);
            // 106 → 363 (:53701-53703), 243 → 1430 (:53704-53706), 212 → 951
            // (:53707-53709), 220 → 998 (:53716-53718), 228 → 1120 (:53719-
            // 53721), 247 → 1551 (:53722-53724), 283 → 2172 (:53725-53727),
            // 300-306 → 2192+type-300 (:53728-53736), 307 → 2203 (:53740-
            // 53742), 308 → 2204 (:53743-53745), 406 → 3365 (:53746-53748),
            // 452 → 3742 (:53749-53751), 354 → 2999 (:53752-53754), 355 →
            // 3000 (:53755-53757), 499 → 4142 (:53758-53760), 412 → 3549
            // (:53761-53763), 491 → 4076 (:53767-53769), 733 → 5113
            // (:53799-53801), 753 → 6147 (:53802-53804). The larva 231's case
            // (`:53770-53798`, W4-c31) spawns gore 300/301/302 +
            // `NPC.SpawnOnPlayer(plr, 222)` instead - no item; the app
            // resolves the record (`break_tile`).
            item: match kind {
                106 => Some(363),
                212 => Some(951),
                219 => Some(997),
                220 => Some(998),
                228 => Some(1120),
                243 => Some(1430),
                247 => Some(1551),
                283 => Some(2172),
                300..=306 => Some(2192 + i32::from(kind) - 300),
                307 => Some(2203),
                308 => Some(2204),
                354 => Some(2999),
                355 => Some(3000),
                406 => Some(3365),
                412 => Some(3549),
                452 => Some(3742),
                455 => Some(3747),
                491 => Some(4076),
                499 => Some(4142),
                642 => Some(5296),
                733 => Some(5113),
                753 => Some(6147),
                _ => None,
            },
        }),
        cells: killable_cells(world, &region, kind),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        ring: Some(region_ring(&region)),
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
        // The C# tail frames the 5x5 (`WorldGen.cs:53809-53815`, origin ±1..+3)
        // — `region_ring` over the 3x3 body is exactly that box.
    })
}

/// `WorldGen.CheckChand` (`WorldGen.cs:53333-53516`) for the chandelier (34)
/// and the Pigronata (454): the style walk reads `num3` columns (3 for the
/// chandelier, **4** for the Pigronata, `:53342-53346` — the registry def is
/// 4x3 with origin (2,0), `TileObjectData.cs:3161-3168`); the cells carry the
/// style frames and the ceiling tile above the origin's middle column
/// (`ox + 1`, the walk's anchor column) is a solid non-solid-top
/// (`:53396-53403`). The kill loop wraps `destroyObject` (:53408/:53507) and
/// the tail frames the `(width+2) x 5` ring (:53508-53514). The 454 break
/// carries the `Next(9)` loot block (:53419-53502) as a [`PigronataEvent`]
/// at the TRIGGER cell — the rolls resolve app-side; the chandelier's own
/// `case 34` drop (:53503-53506) rides the 34 arm's `GetItemDrop_Chandeliers`
/// (the port's chandelier keeps its recorded no-item drop — the style rows
/// are the chandelier lane's, census unchanged here).
fn check_chandelier(world: &mut World, x: i32, y: i32, kind: u16) -> Option<CheckPlan> {
    let t = world.tile(x, y)?;
    let width = if kind == 454 { 4 } else { 3 }; // :53342-53346
    let mut style_col = t.frame_x as i32 / 18;
    let mut sx = 0i32;
    while style_col >= width {
        style_col -= width;
        sx += 1;
    }
    let ox = x - style_col;
    let style_x = 18 * width * sx;
    let mut row = t.frame_y as i32 / 18;
    let mut style_row = 0i32;
    while row >= 3 {
        row -= 3;
        style_row += 1;
    }
    // :53368-53376 — the second style block starts 37 rows down.
    if style_x >= 108 {
        style_row += 37 * (style_x / 108);
    }
    let mut style_y = 54 * style_row;
    if style_x >= 108 {
        style_y -= 54 * (style_x / 108) * 37;
    }
    let oy = y - row;
    let mut broken = false;
    let mut region = Vec::with_capacity((width * 3) as usize);
    for k in ox..ox + width {
        for l in oy..oy + 3 {
            region.push((k, l));
            let expected = (
                ((k - ox) * 18 + style_x) as i16,
                ((l - oy) * 18 + style_y) as i16,
            );
            if world
                .tile(k, l)
                .is_none_or(|c| !c.active() || c.kind != kind || (c.frame_x, c.frame_y) != expected)
            {
                broken = true;
            }
        }
    }
    // :53396-53403 — the ceiling anchor above the origin's middle column
    // (`num + 1` — for the Pigronata that is ox+1, one LEFT of the def's
    // origin column ox+2; the check's own maths, not the registry anchor).
    // The gate is `nactive() && tileSolid && !tileSolidTop` verbatim — no
    // halfBrick/slope terms (the old Check3x3-attribution stand-in's
    // liquid allowance was not the C#).
    let ceil = world.tile(ox + 1, oy - 1);
    let ceil_ok = ceil.is_some_and(|c| {
        crate::tileobject::nactive(c)
            && td::TILE_SOLID.has(c.kind)
            && !td::TILE_SOLID_TOP.has(c.kind)
    });
    if !ceil_ok {
        broken = true;
    }
    if !broken {
        return None;
    }
    Some(CheckPlan {
        drop: (kind == 34).then(|| ObjectDrop { prefix: None,
            style: style_row,
            tile_kind: kind,
            x,
            y,
            item: None,
        }),
        cells: killable_cells(world, &region, kind),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        // :53419-53502 — the Pigronata's loot block, at the trigger cell.
        pigronata_event: (kind == 454).then(|| PigronataEvent { x, y }),
        // :53508-53514 — the (width+2) x 5 TileFrame tail.
        ring: Some(((ox - 1, oy - 1), (ox + width, oy + 3))),
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
        // floats until a later break (`WorldGen.cs`'s check_chandelier).
    })
}

/// The `Check*` tail's `TileFrame` ring: the piece's bbox expanded by one.
fn region_ring(region: &[(i32, i32)]) -> ((i32, i32), (i32, i32)) {
    let (mut x0, mut y0) = (i32::MAX, i32::MAX);
    let (mut x1, mut y1) = (i32::MIN, i32::MIN);
    for (x, y) in region {
        x0 = x0.min(*x);
        y0 = y0.min(*y);
        x1 = x1.max(*x);
        y1 = y1.max(*y);
    }
    ((x0 - 1, y0 - 1), (x1 + 1, y1 + 1))
}

/// Cells of `region` that are active and of `kind` — the cell guard shared by
/// every C# kill loop.
fn killable_cells(world: &World, region: &[(i32, i32)], kind: u16) -> Vec<(i32, i32)> {
    region
        .iter()
        .copied()
        .filter(|&(x, y)| {
            world
                .tile(x, y)
                .is_some_and(|t| t.active() && t.kind == kind)
        })
        .collect()
}

/// `WorldGen.CheckDoorClosed` (`WorldGen.cs:88027-88108`): the 3-tall closed
/// door needs `SolidTile` above and below its column and all three cells
/// active type-10. The drop is `DropDoorItem(i, j)` (:88104) — 16x16 at the
/// trigger cell; the style-0 door item is 25 (`GetDoorItem`, :69200-69204,
/// `doorStyle = frameY / 54 + frameX / 54 * 36` :88036-88037 — the port's
/// registry slice is style 0).
fn check_door_closed(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let t = world.tile(x, y)?;
    let oy = y - (t.frame_y as i32 % 54) / 18; // :88038
    let broken = !solid_tile(world, x, oy - 1)
        || !solid_tile(world, x, oy + 3)
        || (0..3).any(|dy| {
            world
                .tile(x, oy + dy)
                .is_none_or(|c| !c.active() || c.kind != 10)
        });
    if !broken {
        return None;
    }
    let region: Vec<(i32, i32)> = (0..3).map(|dy| (x, oy + dy)).collect();
    Some(CheckPlan {
        drop: Some(ObjectDrop { prefix: None,
            // `doorStyle = frameY / 54 + frameX / 54 * 36` (:88036-88037).
            style: t.frame_y as i32 / 54 + t.frame_x as i32 / 54 * 36,
            tile_kind: 10,
            x,
            y,
            item: None,
        }),
        cells: killable_cells(world, &region, 10),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        ring: None,
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
        // floats until a later break (`WorldGen.cs`'s check_door_closed).
    })
}

/// `WorldGen.CheckDoorOpen` (`WorldGen.cs:87933-88025`): the open door is a
/// 2x3 region; the hinge column follows the `frameX % 72` switch
/// (:87948-87966), solidity is checked above/below the hinge
/// (:87979-87982), and all six cells must be active type-11 (:87988-88006).
/// Drop = `DropDoorItem(i, j)` (:88010), 16x16 at the trigger cell.
/// c2999 — in 1.4.6.2 the drop runs BEFORE the kill loop
/// (`WorldGen.cs:88009-88021`: `destroyObject = true; DropDoorItem(i, j,
/// num4);` then `KillTile`), so the plan's drop is emitted through
/// [`drop_precedes_cells`].
fn check_door_open(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let t = world.tile(x, y)?;
    let oy = y - (t.frame_y as i32 % 54) / 18; // :87946
    let (hinge, leftmost) = match t.frame_x as i32 % 72 {
        0 => (x, x),
        18 => (x - 1, x - 1),
        36 => (x + 1, x),
        54 => (x, x - 1),
        // Valid open-door frames are 18 px multiples; anything else keeps the
        // C# pre-initialised `int num = 0; int num2 = i;` (`:87939-87941`),
        // i.e. hinge = leftmost = x.
        _ => (x, x),
    };
    let mut broken = !solid_tile(world, hinge, oy - 1) || !solid_tile(world, hinge, oy + 3);
    let mut region = Vec::with_capacity(6);
    for mx in leftmost..leftmost + 2 {
        for my in oy..oy + 3 {
            region.push((mx, my));
            if world
                .tile(mx, my)
                .is_none_or(|c| !c.active() || c.kind != 11)
            {
                broken = true;
            }
        }
    }
    if !broken {
        return None;
    }
    Some(CheckPlan {
        drop: Some(ObjectDrop { prefix: None,
            // `doorStyle = frameY / 54 + frameX / 72 * 36` (:87944-87945).
            style: t.frame_y as i32 / 54 + t.frame_x as i32 / 72 * 36,
            tile_kind: 11,
            x,
            y,
            item: None,
        }),
        cells: killable_cells(world, &region, 11),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        ring: None,
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
        // floats until a later break (`WorldGen.cs`'s check_door_open).
    })
}

/// `WorldGen.Check3x2` (`WorldGen.cs:49678`) for the table family —
/// 14 tables, 87 pianos, 88 dressers — and the large piles (186/187 —
/// dispatch `WorldGen.cs:86473-86546`): origin from `frameY % 36 / 18` and
/// `frameX / 18` mod 3 (:49691-49701 — the hardcoded 36 is the `Style3x2`
/// full height; the family's styles are horizontal with `StyleWrapLimit = 0`,
/// so `frameY` only ever encodes the row), every cell must be active of
/// `kind` with the expected frames (:49713-49725), and the per-column support
/// judge branches on the kind (:49726-49869): 186/187 refuse
/// `SolidTileAllowBottomSlope` failures, Boulders
/// (`InvalidTileForPilesOrSpeleothems` :39414, set `TileID.cs:504`) and
/// each style's ground family; the table keeps the default
/// `SolidTileAllowBottomSlope` arm (the trailing `else if`, :49866-49869).
/// Table style 25 spans a single row (`flag2`, :49704-49707).
/// The 187→186 conversion (:49871-49885) runs before the early return: an
/// intact snowy 187 over non-dirt ground becomes a 186 (`frameX -= 378` on
/// all six cells) and survives — the kill loop below then matches zero cells
/// of `kind`. Drop: only the table family carries one —
/// `GetItemDrop_Tables(style)` for 14 (:49924-49928, 32x32 at the trigger cell;
/// style 0 → 32, :42524+), `GetItemDrop_Pianos/Dressers(style)` for 87/88
/// (:50209-50218); the piles' case group is empty (:65759+).
fn check_3x2(world: &mut World, x: i32, y: i32, kind: u16) -> Option<CheckPlan> {
    let t = world.tile(x, y)?;
    let frame_x = t.frame_x as i32;
    let frame_y = t.frame_y as i32;
    let oy = y - frame_y % 36 / 18;
    let style_row = frame_y / 36;
    let mut dx = frame_x / 18;
    let mut style = 0;
    while dx > 2 {
        dx -= 3;
        style += 1;
    }
    let ox = x - dx;
    // `flag2` (:49704-49707): table style 25 is a single-row 3x1.
    let rows = if kind == 14 && style == 25 { 1 } else { 2 };
    let mut broken = false;
    let mut region = Vec::with_capacity(6);
    for k in ox..ox + 3 {
        for l in oy..oy + rows {
            region.push((k, l));
            let expected = (
                ((k - ox) * 18 + style * 54) as i16,
                ((l - oy) * 18 + style_row * 36) as i16,
            );
            if world
                .tile(k, l)
                .is_none_or(|c| !c.active() || c.kind != kind || (c.frame_x, c.frame_y) != expected)
            {
                broken = true;
            }
        }
        // The per-column support judge (:49726-49869). The small cages and
        // the platform-friendly furniture (:49234's group) accept a platform
        // below in addition to `SolidTileAllowBottomSlope`/solid-top-frameY0;
        // the 186/187 piles re-judge the ground family from `TileID.Sets`
        // (`TileID.cs:89-94/558`); everything else keeps the plain
        // `SolidTileAllowBottomSlope` arm (the trailing `else if`, :49374).
        match kind {
            // :49234 — the cage / platform group.
            285 | 286 | 298 | 299 | 310 | 339 | 361..=364 | 532 | 533 | 538 | 544 | 555 | 556
            | 582 | 619 | 629 => {
                // `:49815-49869` — the C# cage chain is followed by a trailing
                // `else if (!SolidTileAllowBottomSlope(k, num8)) flag`, so the
                // effective cage rule is the plain solid check: a sloped
                // platform under a cage still breaks it.
                if !solid_tile_allow_bottom_slope(world, k, oy + rows) {
                    broken = true;
                }
            }
            // :49762-49771 — the altar (26) and its replica (695):
            // SolidTileAllowBottomSlope below, but a Boulder under the column
            // refuses (the altar must not sit on a trap boulder).
            26 | 695 => {
                let boulder = world
                    .tile(k, oy + rows)
                    .is_some_and(|b| b.active() && td::SET_BOULDERS.has(b.kind));
                if !solid_tile_allow_bottom_slope(world, k, oy + rows) || boulder {
                    broken = true;
                }
            }
            // :49744-49761 — the fallen log (488) stands only on a grass
            // family: dirt 2 / ash-grass 477 / hallowed-grass 109 / shimmer-
            // grass 492 / snow 147 / sand 53 / jungle-grass 60 / mushroom-
            // grass 70; the infected seed adds corrupt 23 / crimson 199.
            488 => {
                let g = world.tile(k, oy + rows).filter(|b| b.active()).map(|b| b.kind);
                let grass = matches!(g, Some(2 | 477 | 109 | 492 | 147 | 53 | 60 | 70));
                let infected = world
                    .micro_seeds
                    .contains(crate::seeds::MicroSeedFlags::WORLD_IS_INFECTED)
                    && matches!(g, Some(23 | 199));
                // `:49866-49869` — the trailing `else if (!SolidTileAllowBottomSlope)`
                // runs for the 488 arm too (488 is not 187), so the fallen log
                // also needs a passable-slope support tile below.
                if (!grass && !infected) || !solid_tile_allow_bottom_slope(world, k, oy + rows) {
                    broken = true;
                }
            }
            186 => {
                if !solid_tile_allow_bottom_slope(world, k, oy + rows)
                    || invalid_tile_for_piles(world, k, oy + rows)
                {
                    broken = true;
                } else if let Some(g) = world.tile(k, oy + rows).filter(|g| g.active()) {
                    match style {
                        26..=31 => {
                            if !(td::SET_ICES_SNOW.has(g.kind) || g.kind == 162 || g.kind == 224) {
                                broken = true;
                            }
                        }
                        32..=34 => {
                            if !(td::SET_MUD.has(g.kind) || g.kind == 70) {
                                broken = true;
                            }
                        }
                        _ => {}
                    }
                }
            }
            187 => {
                if !solid_tile_allow_bottom_slope(world, k, oy + rows)
                    || invalid_tile_for_piles(world, k, oy + rows)
                {
                    broken = true;
                } else if let Some(g) = world.tile(k, oy + rows).filter(|g| g.active()) {
                    match style {
                        0..=5 => {
                            if !(td::SET_MUD.has(g.kind) || g.kind == 60 || g.kind == 226) {
                                broken = true;
                            }
                        }
                        6..=8 => {
                            if !matches!(g.kind, 57 | 58 | 75 | 76) {
                                broken = true;
                            }
                        }
                        29..=34 => {
                            if !(td::SET_CONVERSION_SAND.has(g.kind)
                                || td::SET_CONVERSION_HARDENED_SAND.has(g.kind)
                                || td::SET_CONVERSION_SANDSTONE.has(g.kind))
                            {
                                broken = true;
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {
                if !solid_tile_allow_bottom_slope(world, k, oy + rows) {
                    broken = true;
                }
            }
        }
    }
    // The 187→186 conversion (:49871-49885): the origin's `frameX` in
    // 756..=900 (the snowy LargePiles2 styles) and none of the six ground
    // cells is dirt/grass — every cell becomes a 186 with `frameX -= 378`.
    // Runs even when `flag` is set; the kill loop's kind filter then spares
    // the converted cells, exactly like the C# `type == 187` test.
    if kind == 187
        && world
            .tile(ox, oy)
            .is_some_and(|c| (756..=900).contains(&i32::from(c.frame_x)))
        && (0..3).all(|d| {
            world
                .tile(ox + d, oy + rows)
                .is_none_or(|g| !matches!(g.kind, 2 | 477 | 492))
        })
    {
        for l in oy..oy + rows {
            for k in ox..ox + 3 {
                // `tile_mut` is `None` off the map (world.rs). The C# writes a
                // fixed-size array kept in range by the border placement, so an
                // out-of-world body cell would be a latent panic here: skip it.
                if let Some(cell) = world.tile_mut(k, l) {
                    cell.kind = 186;
                    cell.frame_x -= 378;
                    touch(world, k, l);
                }
            }
        }
    }
    // `:49886-49903` — the worldgen/load repair for a malformed fallen log:
    // under `isGeneratingOrLoadingWorld` a broken 488 is rewritten to the
    // canonical 3x2 (active 488 with `(dx*18, dy*18)` frames) over a 3-wide
    // strip of dirt 2 (active, slope 0, no half-brick) and the break flag is
    // cleared, so the routine returns without killing it.
    if broken && kind == 488 && generating_or_loading_frame() {
        for m in ox..ox + 3 {
            for n in oy..oy + 2 {
                if let Some(cell) = world.tile_mut(m, n) {
                    cell.flags |= crate::tile::FLAG_ACTIVE;
                    cell.kind = 488;
                    cell.frame_x = ((m - ox) * 18) as i16;
                    cell.frame_y = ((n - oy) * 18) as i16;
                    touch(world, m, n);
                }
            }
            if let Some(cell) = world.tile_mut(m, oy + 2) {
                cell.flags |= crate::tile::FLAG_ACTIVE;
                cell.kind = 2;
                cell.set_slope(0);
                cell.flags &= !crate::tile::FLAG_HALF_BRICK;
                touch(world, m, oy + 2);
            }
        }
        broken = false;
    }
    if !broken {
        return None;
    }
    // The drop: the table family (`GetItemDrop_Tables(style)` for 14,
    // `GetItemDrop_Pianos/Dressers(style)` for 87/88 — the slices cover
    // style 0 → 32) and the small cages (:49460-49524 — each drops its cage
    // item, which equals the placing item, so `item: None` resolves through
    // `registry::tile_drop`/`by_tile`). The piles' per-cell case group is
    // empty (:65759-65815) and `Check3x2`'s destroy switch carries the pile
    // specials — for 187 the sword-in-stone styles roll the Enchanted Sword
    // (:49828-49839), resolved app-side like the 2x1 coin table. The fallen
    // log 488 (:49553) rolls its wood stack on `genRand` — also app-side.
    let pile_event = if kind == 187 {
        // `int frameX = Main.tile[i, j].frameX;` (:49443) — the CHECKED
        // cell's frameX (a survivor of the pile; the dispatch never runs on
        // the dead cell). The 54-wide style stride puts every cell of a
        // style in one 54 bucket, so the 918..=970 gate selects exactly the
        // sword-in-stone style whichever cell was checked.
        Some(PileLootEvent {
            kind: 187,
            frame_x,
            x,
            y,
        })
    } else if kind == 186 {
        // B3-9: `case 186` (:50232-50343) spawns 71/72/73 seed stacks on
        // `genRand` for the frameX bands 864-954 / 955-1062 / 1063-1170.
        // The C# spawns every stack at the HIT cell (`i * 16, j * 16`,
        // :50239), not the decoded origin.
        Some(PileLootEvent {
            kind: 186,
            frame_x,
            x,
            y,
        })
    } else if kind == 488 {
        // :49553 — `Item.NewItem(…, 9, genRand.Next(10, 21))`: the wood stack
        // count rides the app's genRand seam (the trigger cell's position).
        // c3000 / c27673 — `Check3x2`'s tail also calls the side effect
        // `mysticLogsEvent.FallenLogDestroyed()` after the 5x5 `TileFrame`
        // ring (`WorldGen.cs:50370-50373`: `if (type == 488)
        // mysticLogsEvent.FallenLogDestroyed();`), which rescans the overworld
        // for logs and sets `NPC.Spawner.fairyLog`
        // (`MysticLogFairiesEvent.cs:127-166`). Ported in tr-app
        // (`world_events::update_time_mystic_log`/`fallen_log_destroyed`,
        // wired from `world_sim/editing.rs` when a 488 pile event lands).
        Some(PileLootEvent {
            kind: 488,
            frame_x,
            x,
            y,
        })
    } else {
        None
    };
    // The small cages drop their cage item at the trigger cell (:49460-49524);
    // 361-364 → 3073+type-361 and 391-394 → 3254+type-391 are the computed
    // arms, the rest are the fixed pairs. All equal the placing item.
    let cage_drop = matches!(
        kind,
        285 | 286 | 298 | 299 | 310 | 339 | 361..=364 | 391..=394 | 532 | 533 | 538 | 544 | 555
            | 556 | 582 | 619 | 629
    );
    // The furniture family's fixed drops (:49432-49706) — each equals the
    // placing item, so `item: None` resolves through `by_tile`. The altar 26
    // drops NOTHING here (its `SmashAltar` ore-seeding is app-wired through
    // `break_tile`, editing.rs:1303-1315); the style-dependent kinds
    // (89/133/215/469/695) resolve in-core via [`check_3x2_furniture_drop`].
    let furniture_fixed = matches!(
        kind,
        17 | 77 | 86 | 114 | 217 | 218 | 237 | 244 | 377 | 405 | 486
    );
    let furniture_style = matches!(kind, 89 | 133 | 215 | 469 | 695);
    // The echo piles (647/648/651), the fallen-log echo (704), the oasis echo
    // (705) and the terragrim-shrine echo (706) drop a style-keyed item
    // (:49555-49678); the sandcastle 552 drops NOTHING (no C# arm). The
    // fallen log 488's wood rides the pile event above.
    let echo_drop = matches!(kind, 647 | 648 | 651 | 704 | 705 | 706);
    let drop = if kind == 14 || kind == 87 || kind == 88 || cage_drop || furniture_fixed {
        Some(ObjectDrop { prefix: None,
            style,
            tile_kind: kind,
            x,
            y,
            item: None,
        })
    } else if furniture_style {
        Some(ObjectDrop { prefix: None,
            style,
            tile_kind: kind,
            x,
            y,
            item: Some(check_3x2_furniture_drop(kind, style, frame_x)),
        })
    } else if echo_drop {
        check_3x2_echo_drop(kind, style, style_row).map(|item| ObjectDrop { prefix: None,
            style,
            tile_kind: kind,
            x,
            y,
            item: Some(item),
        })
    } else {
        None
    };
    // `WorldGen.Check3x2`'s destroy switch (`WorldGen.cs:49940-49945`):
    // `case 26: if (!generatingWorld && !TransformingWorld) SmashAltar(i, j);`
    // — the C# calls it only when a real 3x2 altar is reframed broken. The
    // core has no ore/chat/wraith state, so queue the smash for the app.
    // A06-0001 / `SmashAltar` :49418 — `Main.netMode == 1` returns; a client
    // never queues the smash. A06-0075 — Check3x2's `!generatingWorld` and
    // SmashAltar's own `isGeneratingOrLoadingWorld` (:49418) both gate the smash.
    if kind == 26
        && !crate::framing::generating_world()
        && !generating_or_loading_frame()
        && !net_client_kill()
    {
        world.altar_smash_pending.push((x, y));
    }
    Some(CheckPlan {
        drop,
        cells: killable_cells(world, &region, kind),
        pot_event: None,
        herb_event: None,
        pile_event,
        pigronata_event: None,
        // `Check3x2`'s tail (`WorldGen.cs:49842-49848`) frames a fixed 5x5 box
        // around the origin (`num4 ±1..+3`, `num ±1..+3`) even for the 1-row
        // style-25 table; `region_ring` would shrink it to the body height.
        ring: Some(((ox - 1, oy - 1), (ox + 3, oy + 3))),
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
    })
}

/// The echo-pile / echo-object `Check3x2` drops (`WorldGen.cs:49555-49678`).
/// `style` is the horizontal style index, `style_row` the vertical row
/// (`frameY / 36`); 648 folds the row into the index (`num5 += num3 * 35`,
/// :49611) and 705 into a 9-wide row (`num5 += num3 * 9`, :49452). Returns
/// `None` when the C# arm spawns nothing (the `num != 0` gates).
fn check_3x2_echo_drop(kind: u16, style: i32, style_row: i32) -> Option<i32> {
    match kind {
        // :49564-49607 — the rubblemaker echo's style-keyed debris.
        647 => {
            let item = if style < 7 {
                154
            } else if style < 16 {
                3
            } else if style < 18 {
                71
            } else if style < 20 {
                72
            } else if style < 22 {
                73
            } else if style < 26 {
                9
            } else if style < 32 {
                593
            } else if style < 35 {
                183
            } else {
                0
            };
            (item != 0).then_some(item)
        }
        // :49609-49665 — the large-pile echo, row folded into the index.
        648 => {
            let s = style + style_row * 35;
            let item = if s < 6 {
                195
            } else if s < 9 {
                174
            } else if s < 14 {
                150
            } else if s < 17 {
                3
            } else if s < 18 {
                989
            } else if s < 21 {
                1101
            } else if s < 29 {
                9
            } else if s < 35 {
                3271
            } else if s < 41 {
                3086
            } else if s < 47 {
                3081
            } else if s < 52 {
                62
            } else if s < 55 {
                154
            } else {
                0
            };
            (item != 0).then_some(item)
        }
        // :49670-49678 — the plant-detritus echo.
        651 => {
            let item = if style < 3 {
                195
            } else if style >= 6 {
                331
            } else {
                62
            };
            Some(item)
        }
        // :49555-49556 — the fallen-log echo drops a Fallen Star 501.
        704 => Some(501),
        // :49450-49455 — the oasis-plant echo, row folded into a 9-wide index.
        705 => {
            let s = style + style_row * 9;
            let item = if (0..=8).contains(&s) {
                276
            } else if (9..=17).contains(&s) {
                369
            } else if (18..=26).contains(&s) {
                2171
            } else {
                59
            };
            Some(item)
        }
        // :49667-49668 — the terragrim-shrine echo drops the Terragrim 4144.
        706 => Some(4144),
        _ => None,
    }
}

/// The style-dependent `Check3x2` furniture drops (`WorldGen.cs:49432-49706`).
/// `style` is the horizontal style index (`frameX / 18 / 3`); `frame_x` is the
/// CHECKED cell's `frameX` (captured at :49416 before the kill loop — the
/// forge 133 reads it directly). The fixed-item kinds resolve through
/// `by_tile` instead; this helper covers the arms whose item varies by style.
fn check_3x2_furniture_drop(kind: u16, style: i32, frame_x: i32) -> i32 {
    match kind {
        // :49699 — `GetItemDrop_Benches(style)` (:40169-40243).
        89 => match style {
            1..=20 => 2396 + style,
            21 => 2521,
            22 => 2527,
            23 => 2539,
            24 => 858,
            25 => 2582,
            26 => 2634,
            27 => 2635,
            28 => 2636,
            29 => 2823,
            30 => 3150,
            31 => 3152,
            32 => 3151,
            33 => 3918,
            34 => 3919,
            35 => 3947,
            36 => 3973,
            37 => 4161,
            38 => 4182,
            39 => 4203,
            40 => 4224,
            41 => 4313,
            42 => 4582,
            43 => 4993,
            44 => 5164,
            45 => 5185,
            46 => 5206,
            47 => 5564,
            48 => 5617,
            49 => 5705,
            50 => 5728,
            51 => 5753,
            52 => 5772,
            53 => 5793,
            54 => 5814,
            55 => 5835,
            56 => 5854,
            57 => 5874,
            58 => 5893,
            59 => 5914,
            60 => 5948,
            61 => 5970,
            62 => 5991,
            63 => 6014,
            64 => 6037,
            65 => 6060,
            66 => 6083,
            67 => 6105,
            68 => 6127,
            _ => 335,
        },
        // :49701-49709 — the Adamantite/Titanium Forge by the CHECKED cell's
        // frameX (>= 54 → Titanium 1221, else Adamantite 524).
        133 => {
            if frame_x >= 54 {
                1221
            } else {
                524
            }
        }
        // :49559 — `GetCampfireItemDrop(style)` (:50039-50074).
        215 => match style {
            0 => 966,
            1..=5 => 3045 + style,
            6 => 3723,
            7 => 3724,
            8..=13 => 4681 + style,
            14 => 5299,
            15 => 5357,
            _ => 966,
        },
        // :49439 — `GetItemDrop_Tables(style, secondType: true)` (:42092-42190).
        469 => match style {
            0 => 3920,
            1 => 3948,
            2 => 3974,
            3 => 4162,
            4 => 4183,
            5 => 4204,
            6 => 4225,
            7 => 4314,
            8 => 4583,
            9 => 5165,
            10 => 5186,
            11 => 5207,
            12 => 5565,
            13 => 5618,
            14 => 5706,
            15 => 5729,
            16 => 5773,
            17 => 5794,
            18 => 5815,
            19 => 5836,
            20 => 5875,
            21 => 5894,
            22 => 5915,
            23 => 5949,
            24 => 5971,
            25 => 5992,
            26 => 6015,
            27 => 6038,
            28 => 6061,
            29 => 6084,
            30 => 6106,
            31 => 6128,
            _ => 3920,
        },
        // :49458 — the altar replica: style 0 → Demon 5467, else Crimson 5468.
        695 => {
            if style == 0 {
                5467
            } else {
                5468
            }
        }
        _ => 0,
    }
}

/// The `Check6x3` cage-item drop table (`WorldGen.cs:50291-50454`): every
/// 6x3 kind drops its cage item at the trigger cell (32x32). The census
/// (research/204 §2) confirms all 41 `Check6x3` kinds are cages and the drop
/// is the plain cage item — there is NO critter release on break (the
/// critter stays inside the dropped cage item; releasing it is the LMB
/// item-use `ItemCheck_ReleaseCritter`, already ported in `bug_net.rs`).
/// The order mirrors the C# `if (type == …)` chain (275, 413, 414, 276…).
const CAGE_6X3_DROP: &[(u16, i32)] = &[
    (275, 2162), // BunnyCage
    (413, 3565), // SquirrelOrangeCage
    (414, 3566), // SquirrelGoldCage
    (276, 2163), // SquirrelCage
    (277, 2164), // MallardDuckCage
    (278, 2165), // DuckCage
    (279, 2166), // BirdCage
    (280, 2167), // BlueJay
    (281, 2168), // CardinalCage
    (296, 2186), // ScorpionCage
    (297, 2187), // BlackScorpionCage
    (309, 2206), // PenguinCage
    (358, 3070), // GoldBirdCage
    (359, 3071), // GoldBunnyCage
    (542, 4396), // OwlCage
    (550, 4461), // TurtleCage
    (551, 4462), // TurtleJungleCage
    (553, 4473), // GrebeCage
    (554, 4474), // SeagullCage
    (558, 4481), // SeahorseCage
    (559, 4483), // GoldSeahorseCage
    (599, 4882), // AmethystBunnyCage
    (600, 4883), // TopazBunnyCage
    (601, 4884), // SapphireBunnyCage
    (602, 4885), // EmeraldBunnyCage
    (603, 4886), // RubyBunnyCage
    (604, 4887), // DiamondBunnyCage
    (605, 4888), // AmberBunnyCage
    (606, 4889), // AmethystSquirrelCage
    (607, 4890), // TopazSquirrelCage
    (608, 4891), // SapphireSquirrelCage
    (609, 4892), // EmeraldSquirrelCage
    (610, 4893), // RubySquirrelCage
    (611, 4894), // DiamondSquirrelCage
    (612, 4895), // AmberSquirrelCage
    (632, 5213), // ScarletMacawCage
    (640, 5301), // BlueMacawCage
    (643, 5314), // ToucanCage
    (644, 5315), // YellowCockatielCage
    (645, 5316), // GrayCockatielCage
    (710, 5512), // PufferfishCage
];

/// `WorldGen.Check6x3` (`WorldGen.cs:50768`): the 6x3 cage. The origin
/// is `frameX / 18` / `frameY / 18` back from the trigger (:50251-50252 —
/// the cage is a single style, no style offset); all 18 cells must be active
/// of `kind` with frames `(dx*18, dy*18)` (:50262), and each of the six
/// columns needs `SolidTileAllowBottomSlope` below OR an active solid-top
/// tile with `frameY == 0` (a table top, :50271). A broken cage sweeps all
/// 18 cells and drops its cage item ([`CAGE_6X3_DROP`], :50291-50454) at the
/// trigger cell, then frames the 8x5 ring (:50456-50462). The per-cell drop
/// is suppressed (`KILL_TILE_NO_CELL_DROP` — every cage kind is in the
/// `KillTile_GetItemDrops` empty group), so the object record is the only
/// drop: breaking a cage returns the cage item with the critter inside.
fn check_6x3(world: &mut World, x: i32, y: i32, kind: u16) -> Option<CheckPlan> {
    let t = world.tile(x, y)?;
    let ox = x - i32::from(t.frame_x) / 18;
    let oy = y - i32::from(t.frame_y) / 18;
    let mut broken = false;
    let mut region = Vec::with_capacity(18);
    for k in ox..ox + 6 {
        for l in oy..oy + 3 {
            region.push((k, l));
            let expected = (((k - ox) * 18) as i16, ((l - oy) * 18) as i16);
            if world
                .tile(k, l)
                .is_none_or(|c| !c.active() || c.kind != kind || (c.frame_x, c.frame_y) != expected)
            {
                broken = true;
            }
        }
        // :50271 — `SolidTileAllowBottomSlope` OR (nactive && solidTop &&
        // frameY == 0). The solid-top arm is the table-top placement.
        let below = world.tile(k, oy + 3);
        let table_top = below.is_some_and(|b| {
            crate::tileobject::nactive(b) && td::TILE_SOLID_TOP.has(b.kind) && b.frame_y == 0
        });
        if !solid_tile_allow_bottom_slope(world, k, oy + 3) && !table_top {
            broken = true;
        }
    }
    if !broken {
        return None;
    }
    let item = CAGE_6X3_DROP
        .iter()
        .find(|&&(k, _)| k == kind)
        .map(|&(_, item)| item);
    Some(CheckPlan {
        drop: item.map(|item| ObjectDrop { prefix: None,
            style: 0, tile_kind: kind,
            x,
            y,
            item: Some(item),
        }),
        cells: killable_cells(world, &region, kind),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        ring: Some(region_ring(&region)),
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
    })
}

/// `WorldGen.Check1x2` (`WorldGen.cs:43770-43936`) for the wooden chair
/// (type 15): origin row from `frameY % 40` (:43786-43809 — 40 is the
/// chair's `CoordinateFullHeight`, so `frameY / 40` is the style row), both
/// cells must be type-15 with frames `40*style` / `40*style + 18`
/// (:43806-43809), and the support below allows platforms explicitly
/// (:43814-43817). Drop = `GetItemDrop_Chair(style)` (:43928-43932), 32x32 at
/// (trigger x, **origin y**); style 0 → 34 (:43074-43075).
fn check_chair(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let t = world.tile(x, y)?;
    let frame_y = t.frame_y as i32;
    let style_row = frame_y / 40;
    let oy = if frame_y % 40 == 18 { y - 1 } else { y };
    let top = world.tile(x, oy);
    let bottom = world.tile(x, oy + 1);
    let intact = top.is_some_and(|c| c.frame_y as i32 == style_row * 40 && c.kind == 15)
        && bottom.is_some_and(|c| c.frame_y as i32 == style_row * 40 + 18 && c.kind == 15);
    let supported = solid_tile_allow_bottom_slope(world, x, oy + 2)
        || world
            .tile(x, oy + 2)
            .is_some_and(|c| td::SET_PLATFORMS.has(c.kind));
    if intact && supported {
        return None;
    }
    let region = [(x, oy), (x, oy + 1)];
    Some(CheckPlan {
        drop: Some(ObjectDrop { prefix: None,
            style: style_row,
            tile_kind: 15,
            x,
            y: oy,
            item: None,
        }),
        cells: killable_cells(world, &region, 15),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        ring: None,
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
        // floats until a later break (`WorldGen.cs`'s check_chair).
    })
}

/// `WorldGen.Check2x1` (`WorldGen.cs:47433-47829`) for the work bench
/// (type 18): origin column from `frameX / 18 % 2` (:46981-46988), the right
/// cell's `frameX` must continue the left's by 18 with both active type-18
/// (:47016-47020), and `SolidTileAllowBottomSlope` below both cells (the
/// default support branch, :47498-47505). Drop = `GetItemDrop_Workbenches
/// (frameX / 36)` (:47590-47594), 32x32 at (**origin x**, trigger y); style
/// 0 → 36 (:42447).
fn check_bench(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let t = world.tile(x, y)?;
    let frame_x = t.frame_x as i32;
    let ox = x - frame_x / 18 % 2;
    let left = world.tile(ox, y);
    let right = world.tile(ox + 1, y);
    let intact = right.is_some_and(|c| {
        c.frame_x as i32 == left.map(|l| l.frame_x as i32).unwrap_or(i32::MIN) + 18
    }) && left.is_some_and(|c| c.active() && c.kind == 18)
        && right.is_some_and(|c| c.active() && c.kind == 18)
        && solid_tile_allow_bottom_slope(world, ox, y + 1)
        && solid_tile_allow_bottom_slope(world, ox + 1, y + 1);
    if intact {
        return None;
    }
    let region = [(ox, y), (ox + 1, y)];
    Some(CheckPlan {
        drop: Some(ObjectDrop { prefix: None,
            // `GetItemDrop_Workbenches(frameX / 36)` (:47592).
            style: frame_x / 36,
            tile_kind: 18,
            x: ox,
            y,
            item: None,
        }),
        cells: killable_cells(world, &region, 18),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        // `Check2x1`'s tail (`WorldGen.cs:47364-47365`) re-frames both cells.
        ring: Some(region_ring(&region)),
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
    })
}

/// `WorldGen.Check2x1`'s generic support/drop arm (`WorldGen.cs:47433-47829`)
/// for the anvils (16/134) and the 2x1 functional objects (462, 649): the
/// origin column is `frameX / 18 % 2`, the pair must carry contiguous frames,
/// and both columns need `SolidTileAllowBottomSlope` below (the default arm).
/// Drops: 16 → 35 / 716 (style 1), 134 → 525 / 1220 (style 1), 462 → 3795,
/// 649 → its pile table.
fn check_2x1_generic(world: &mut World, x: i32, y: i32, kind: u16) -> Option<CheckPlan> {
    let t = world.tile(x, y)?;
    let num2 = t.frame_x as i32 / 18;
    let style = num2 >> 1;
    let style_row = t.frame_y as i32 / 18;
    let ox = x - num2 % 2;
    let left = world.tile(ox, y);
    let right = world.tile(ox + 1, y);
    // 462 (safe) rides the `Check2x1` `case 29/462` table-support arm;
    // the anvils and 649 use the default `SolidTileAllowBottomSlope`.
    let supported = if kind == 462 {
        let table_ok = |cx: i32| {
            world.tile(cx, y + 1).is_some_and(|b| {
                b.active()
                    && crate::tileobject::is_tile_table(b.kind)
                    && !b.half_brick()
                    && !b.top_slope()
            })
        };
        table_ok(ox) && table_ok(ox + 1)
    } else {
        solid_tile_allow_bottom_slope(world, ox, y + 1)
            && solid_tile_allow_bottom_slope(world, ox + 1, y + 1)
    };
    let intact = right.is_some_and(|c| {
        c.frame_x as i32 == left.map(|l| l.frame_x as i32).unwrap_or(i32::MIN) + 18
    }) && left.is_some_and(|c| c.active() && c.kind == kind)
        && right.is_some_and(|c| c.active() && c.kind == kind)
        && supported;
    if intact {
        return None;
    }
    let item = match kind {
        16 => Some(if style == 1 { 716 } else { 35 }),
        134 => Some(if style == 1 { 1220 } else { 525 }),
        462 => Some(3795),
        649 => {
            // `if (num6 != 0) Item.NewItem(...)` (`:47819`): the out-of-table
            // style/row pair drops nothing, never item 0.
            let v = pile_649_drop(style, style_row);
            (v != 0).then_some(v)
        }
        _ => None,
    };
    let region = [(ox, y), (ox + 1, y)];
    Some(CheckPlan {
        drop: Some(ObjectDrop { prefix: None,
            style,
            tile_kind: kind,
            x: ox,
            y,
            item,
        }),
        cells: killable_cells(world, &region, kind),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        // `Check2x1`'s tail (`WorldGen.cs:47364-47365`) re-frames both cells.
        ring: Some(region_ring(&region)),
        bulb_summon: None,
        // `Check2x1`'s piggy arm only (`:47235`); kind 29 never reaches this
        // generic arm (the dispatch routes it to `check_piggy`), so the
        // `kind == 29` cue belongs there and this is None.
        sound: None,
        cues: Vec::new(),
    })
}

/// The 649 pile drop (`WorldGen.cs:47240-47310`): `num3 += num4 * 53` then the
/// threshold ladder; 0 means no item.
fn pile_649_drop(style: i32, style_row: i32) -> i32 {
    let n = style + style_row * 53;
    if n < 6 {
        3
    } else if n < 16 {
        154
    } else if n < 17 {
        71
    } else if n < 18 {
        72
    } else if n < 19 {
        73
    } else if n < 20 {
        181
    } else if n < 21 {
        180
    } else if n < 22 {
        177
    } else if n < 23 {
        179
    } else if n < 24 {
        178
    } else if n < 25 {
        182
    } else if n < 31 {
        593
    } else if n < 34 {
        9
    } else if n < 38 {
        150
    } else if n < 41 {
        3
    } else if n < 47 {
        3271
    } else if n < 53 {
        3086
    } else if n < 59 {
        3081
    } else if n < 62 {
        62
    } else if n < 64 || (65..=67).contains(&n) {
        169
    } else if n == 64 {
        276
    } else {
        0
    }
}

/// `WorldGen.Check1x2` (`WorldGen.cs:43770-43936`): the 2-tall column whose
/// style row is `frameY / 40`, support below the column is
/// `SolidTileAllowBottomSlope` or a platform. Covers the saplings (20) and the
/// other 1x2 kinds (216/338/390/493/497/590/595/615). B3-SAP - the sapling 20
/// arm (`:43818-43873`): the ground below the column must match the band the
/// current `frameX / 54` encodes; an unexpected ground kind destroys the
/// sapling, and a wrong band re-rolls `frameX = 54*band + genRand.Next(3)*18`
/// on both cells (the `Next(3)` draw rides the caller's live `genRand`).
fn check_1x2(
    world: &mut World,
    x: i32,
    y: i32,
    kind: u16,
    rng: &mut UnifiedRandom,
) -> Option<CheckPlan> {
    let t = world.tile(x, y)?;
    let frame_y = t.frame_y as i32;
    let style_row = frame_y / 40;
    let oy = if frame_y % 40 == 18 { y - 1 } else { y };
    let top = world.tile(x, oy);
    let bot = world.tile(x, oy + 1);
    let num4 = top
        .filter(|c| c.frame_x != -1)
        .map(|c| c.frame_x as i32 / 18)
        .or_else(|| bot.map(|c| c.frame_x as i32 / 18))
        .unwrap_or(0);
    let intact = top.is_some_and(|c| c.kind == kind && c.frame_y as i32 == style_row * 40)
        && bot.is_some_and(|c| c.kind == kind && c.frame_y as i32 == style_row * 40 + 18);
    let supported = solid_tile_allow_bottom_slope(world, x, oy + 2)
        || world
            .tile(x, oy + 2)
            .is_some_and(|c| td::SET_PLATFORMS.has(c.kind));
    let mut broken = !(intact && supported);
    // B3-SAP - `:43818-43873`'s `if (Main.tile[x, num].type == 20)` block.
    if top.is_some_and(|c| c.kind == 20) {
        let frame_x = top.map_or(0, |c| c.frame_x as i32);
        let band = frame_x / 54;
        let ground = world.tile(x, oy + 2).map_or(0, |c| c.kind);
        let expected = match ground {
            2 | 477 => Some(0),
            147 => Some(1),
            60 => Some(2),
            23 | 661 => Some(3),
            199 | 662 => Some(4),
            109 | 492 => Some(5),
            53 => Some(6),
            116 => Some(7),
            234 => Some(8),
            112 => Some(9),
            633 => Some(10),
            _ => None,
        };
        match expected {
            None => broken = true,
            Some(band_expected) if !broken && band != band_expected => {
                let nx = (54 * band_expected + rng.next_range(0, 3) * 18) as i16;
                if let Some(t) = world.tile_mut(x, oy) {
                    t.frame_x = nx;
                }
                if let Some(t) = world.tile_mut(x, oy + 1) {
                    t.frame_x = nx;
                }
            }
            Some(_) => {}
        }
    }
    if !broken {
        return None;
    }
    let item = match kind {
        216 => Some(970 + style_row),
        338 => Some(2738),
        390 => Some(3253),
        // `:43463-43490` — only style columns 0..=5 carry a drop; `num8`
        // stays 0 (no item) for anything else.
        493 => (0..=5).contains(&num4).then_some(4083 + num4),
        20 => None,
        _ => None,
    };
    let region = [(x, oy), (x, oy + 1)];
    // `Check1x2` spawns no `Item.NewItem` for the gem/vanity tree saplings
    // 590/595/615 (`WorldGen.cs:43879-43938`), and `KillTile_GetItemDrops`
    // keeps them in the empty-break group (`:66649`/`:66653`/`:66672` →
    // `:66726`): emit NO `ObjectDrop` at all, so the app never resolves the
    // placing seed (4851/4871/4907) through `object_drop` → `by_tile`.
    let drop = (!matches!(kind, 590 | 595 | 615)).then_some(ObjectDrop {
        prefix: None,
        style: style_row,
        tile_kind: kind,
        x,
        y: oy,
        item,
    });
    Some(CheckPlan {
        drop,
        cells: killable_cells(world, &region, kind),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        ring: None,
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
    })
}

/// `WorldGen.CheckMB` (`WorldGen.cs:51728-51806`): the 2x2 music box / sign
/// board. Style row `frameY / 36`, style column `frameX / 36`; both columns
/// need `nactive` solid-or-table below. 139 → `GetItemDrop_MusicBoxes(style)`,
/// 35 → 1813.
fn check_music_box(world: &mut World, x: i32, y: i32, kind: u16) -> Option<CheckPlan> {
    let t = world.tile(x, y)?;
    let mut num4 = t.frame_y as i32 / 18;
    let mut style_row = 0i32;
    while num4 >= 2 {
        num4 -= 2;
        style_row += 1;
    }
    let mut num5 = t.frame_x as i32 / 18;
    let mut num6 = 0i32;
    if num5 >= 2 {
        num5 -= 2;
        num6 += 1;
    }
    let ox = x - num5;
    let oy = y - num4;
    let mut broken = false;
    let mut region = Vec::with_capacity(4);
    for k in ox..ox + 2 {
        for l in oy..oy + 2 {
            region.push((k, l));
            let expected = (
                ((k - ox) * 18 + num6 * 36) as i16,
                ((l - oy) * 18 + style_row * 36) as i16,
            );
            if world
                .tile(k, l)
                .is_none_or(|c| !c.active() || c.kind != kind || (c.frame_x, c.frame_y) != expected)
            {
                broken = true;
            }
        }
        let below = world.tile(k, oy + 2);
        let floor_ok = below.is_some_and(|b| {
            crate::tileobject::nactive(b)
                && (td::TILE_SOLID.has(b.kind) || crate::tileobject::is_tile_table(b.kind))
        });
        if !floor_ok {
            broken = true;
        }
        // The C# kill loop spans 3 rows (`WorldGen.cs:51240-51247`) even
        // though the frame check covers 2x2; only same-kind cells die.
        region.push((k, oy + 2));
    }
    if !broken {
        return None;
    }
    Some(CheckPlan {
        drop: Some(ObjectDrop { prefix: None,
            style: style_row,
            tile_kind: kind,
            x,
            y,
            item: (kind == 35).then_some(1813),
        }),
        cells: killable_cells(world, &region, kind),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        // `CheckMB`'s tail (`WorldGen.cs:51269-51275`) frames the 4x4 box
        // around the origin (`num ±1..+2`); the region carries the extra
        // support row, so `region_ring` would add one row too many.
        ring: Some(((ox - 1, oy - 1), (ox + 2, oy + 2))),
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
    })
}

/// `WorldGen.CheckChest` (`WorldGen.cs:58511-58576`): the 2x2 chest needs
/// every cell active of the chest kind with `frameX / 18 % 2 == dx`
/// (:58536-58540 — the C# reduces `frameX / 18` mod 2 per cell, so any style
/// `>= 1` is accepted; the old raw-frame compare destroyed every styled
/// chest on its first reframe) and `frameY == dy * 18` (:57951), plus
/// `Main.tileSolid` below both columns (:58549-58552 — platforms pass:
/// `Main.tileSolid[19] = true`, `Main.cs:8179`). The support arm is gated by
/// `Chest.CanDestroyChest` (:58549): a stocked chest keeps floating instead
/// of vanishing with its contents. Drop = `GetItemDrop_Chests(frameX / 36,
/// kind == 467)` (:58571-58574), 32x32 at the trigger cell.
///
/// The `frameX / 18 % 2` reduction is only equivalent to the C#'s
/// `while (num > 1) num -= 2` (`:57934-57938`, `:57948`) for a NON-negative
/// frame; a negative frame (only a corrupt/inactive cell can carry one)
/// gives `-36/18 % 2 = 0` where the C# loop lands on `num = i + 2`. Valid
/// placed cells always carry `frameX >= 0`, so the divergence is
/// unreachable — kept as a documented edge.
fn check_chest(
    world: &mut World,
    x: i32,
    y: i32,
    kind: u16,
    chest_holds_items: &dyn Fn(i32, i32) -> bool,
) -> Option<CheckPlan> {
    let t = world.tile(x, y)?;
    let frame_x = i32::from(t.frame_x);
    let frame_y = i32::from(t.frame_y);
    let ox = x - frame_x / 18 % 2;
    let oy = y - frame_y / 18;
    // `:58536-58543` — the integrity scan (any cell/type/frame mismatch is
    // NOT gated by the chest store: the object is already malformed).
    let mut broken = false;
    let mut region = Vec::with_capacity(6); // the kill loop spans 2x3 (:57942-57952)
    for k in ox..ox + 2 {
        for l in oy..oy + 2 {
            region.push((k, l));
            if world.tile(k, l).is_none_or(|c| {
                !c.active()
                    || c.kind != kind
                    || i32::from(c.frame_x) / 18 % 2 != k - ox
                    || i32::from(c.frame_y) != (l - oy) * 18
            }) {
                broken = true;
            }
        }
        region.push((k, oy + 2));
    }
    // `:57956-57963` — the support row, gated by `CanDestroyChest(num, num2)`
    // (`Chest.cs:609-623`): a stocked chest survives a missing support. The
    // runtime snapshot `World::stocked_chests` carries the live store for
    // every destruction source (bomb/liquid/NPC/wiring) that cannot inject
    // the app closure; the injected predicate wins on the player paths.
    let stocked = chest_holds_items(ox, oy) || world.stocked_chests.contains(&(ox, oy));
    if !broken && !stocked {
        for k in ox..ox + 2 {
            if world
                .tile(k, oy + 2)
                .is_none_or(|c| !c.active() || !td::TILE_SOLID.has(c.kind))
            {
                broken = true;
            }
        }
    }
    if !broken {
        return None;
    }
    // `GetItemDrop_Chests(Main.tile[i, j].frameX / 36, type == 467)` — the
    // style-specific chest item (the trigger cell's frameX carries the style).
    let item = i32::from(item_drop_chests(frame_x / 36, kind == 467));
    Some(CheckPlan {
        drop: Some(ObjectDrop { prefix: None,
            style: frame_x / 36,
            tile_kind: kind,
            x,
            y,
            item: Some(item),
        }),
        cells: killable_cells(world, &region, kind),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        ring: None,
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
        // floats until a later break (`WorldGen.cs`'s check_chest).
    })
}

/// `WorldGen.GetItemDrop_Chests(style, secondType)` (`WorldGen.cs:41989-42274`)
/// — the wooden family for tile 21 (`secondType == false`) and the
/// containers2 family for tile 467. Unlisted styles keep the base item
/// (48 / 3884), exactly the C# pre-switch default.
///
/// The ONE port of the table: the app's `chest::get_item_drop_chests` (the
/// placement refusal / break drop) and `cursor_item_icon::item_drop_chests`
/// (the hover icon) both delegate here, so the three copies review_a3 found
/// cannot drift.
pub fn item_drop_chests(style: i32, second_type: bool) -> u16 {
    if second_type {
        match style {
            1 => 3885,
            2 => 3939,
            3 => 3965,
            4 => 3988,
            5 => 4153,
            6 => 4174,
            7 => 4195,
            8 => 4216,
            9 => 4265,
            10 => 4267,
            11 => 4574,
            12 | 13 => 4712,
            14 => 5156,
            15 => 5177,
            16 => 5198,
            17 => 5556,
            18 => 5609,
            19 => 5697,
            20 => 5720,
            21 => 5745,
            22 => 5763,
            23 => 5784,
            24 => 5805,
            25 => 5826,
            26 => 5846,
            27 => 5865,
            28 => 5886,
            29 => 5905,
            30 => 5939,
            31 => 5962,
            32 => 5982,
            33 => 6005,
            34 => 6028,
            35 => 6051,
            36 => 6074,
            37 => 6118,
            _ => 3884,
        }
    } else {
        match style {
            0 => 48,
            1 | 2 => 306,
            3 | 4 => 328,
            5 => 343,
            6 => 348,
            7 => 625,
            8 => 626,
            9 => 627,
            10 => 680,
            11 => 681,
            12 => 831,
            13 => 838,
            14 => 914,
            15 => 952,
            16 => 1142,
            17 => 1298,
            18 | 23 => 1528,
            19 | 24 => 1529,
            20 | 25 => 1530,
            21 | 26 => 1531,
            22 | 27 => 1532,
            28 => 2230,
            29 => 2249,
            30 => 2250,
            31 => 2526,
            32 => 2544,
            33 => 2559,
            34 => 2574,
            35 | 36 => 2612,
            37 | 38 => 2613,
            39 | 40 => 2614,
            41 => 2615,
            42 => 2616,
            43 => 2617,
            44 => 2618,
            45 => 2619,
            46 => 2620,
            47 => 2748,
            48 => 2814,
            49 => 3180,
            50 => 3125,
            51 => 3181,
            _ => 48,
        }
    }
}

/// `WorldGen.InvalidTileForPilesOrSpeleothems` (`WorldGen.cs:39414-39429`):
/// `InWorld(x, y, 2)` first (`WorldGen.cs:9640-9647` — false outside the
/// 2-tile border), then an active support cell whose kind is in
/// `TileID.Sets.Boulders` (`TileID.cs:504`) refuses to carry
/// piles/speleothems. Inactive and out-of-world cells are valid.
fn invalid_tile_for_piles(world: &World, x: i32, y: i32) -> bool {
    /// `TileID.Sets.Boulders` (`TileID.cs:504`).
    const BOULDERS: &[u16] = &[138, 484, 664, 665, 711, 712, 713, 714, 715, 716];
    if x < 2 || y < 2 || x >= world.width - 2 || y >= world.height - 2 {
        return false;
    }
    world
        .tile(x, y)
        .is_some_and(|t| t.active() && BOULDERS.contains(&t.kind))
}

/// `WorldGen.SolidTile2(int i, int j)` (`WorldGen.cs:71253-71269`, condition
/// :71261; the `SolidTile2(Tile)` overload is `:70895-70912` and carries no
/// platform clause): active, solid, slopeless — or a platform with a half
/// brick/top slope (that refinement IS implemented below), non-halfBrick, not
/// actuated. Unlike [`solid_tile`] solid-top tiles pass; an out-of-world cell
/// is refused (the C# try/catch returns false) — the in-world null case does
/// not exist in the port's dense array.
pub(crate) fn solid_tile2(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    t.active()
        && td::TILE_SOLID.has(t.kind)
        && ((td::SET_PLATFORMS.has(t.kind) && (t.half_brick() || t.top_slope())) || t.slope() == 0)
        && !t.half_brick()
        && crate::tileobject::nactive(t)
}

/// `Tile.anyLava` (`Tile.cs:410-415`): a positive liquid amount whose kind
/// flag is lava (`Tile.lava()`, `Tile.cs:345-347`).
fn any_lava(tile: &Tile) -> bool {
    tile.liquid > 0 && tile.liquid_kind() == crate::tile::LiquidKind::Lava
}

/// `WorldGen.CheckSunflower` (`WorldGen.cs:54270`): the 2x4 sunflower
/// needs all eight cells active type-27 with the origin derived from the
/// frames (:54279-54286 — the column from `frameX / 18` reduced mod 2, the
/// row from `frameY / 18`) and `nactive` ground of {2,477,492,109,60,633}
/// that is also `SolidTile` under both columns (:54304-54315 — 78/380 are
/// absent, unlike the herbs). On a break every matching cell dies
/// (:54322-54331) and the sunflower item spawns at the check's trigger cell
/// (:54332 — `Item.NewItem(…, 63)`, 32x32 at `(i, j)`).
fn check_sunflower(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    /// :54308 — the ground family.
    const SOILS: &[u16] = &[2, 477, 492, 109, 60, 633];
    let t = world.tile(x, y)?;
    let ox = x - i32::from(t.frame_x) / 18 % 2; // :54279-54286
    let oy = y - i32::from(t.frame_y) / 18; // :54280-54286
    let mut broken = false;
    let mut region = Vec::with_capacity(8);
    for k in ox..ox + 2 {
        for l in oy..oy + 4 {
            region.push((k, l));
            // :54287-54302 — `nactive`, the type, the column and the row.
            let intact = world.tile(k, l).is_some_and(|c| {
                crate::tileobject::nactive(c)
                    && c.kind == 27
                    && i32::from(c.frame_x) / 18 % 2 == k - ox
                    && i32::from(c.frame_y) == (l - oy) * 18
            });
            if !intact {
                broken = true;
            }
        }
        // :54304-54315 — `nactive` + the soil set + `SolidTile`.
        let ground = world.tile(k, oy + 4);
        if !ground.is_some_and(|g| crate::tileobject::nactive(g) && SOILS.contains(&g.kind))
            || !solid_tile(world, k, oy + 4)
        {
            broken = true;
        }
    }
    if !broken {
        return None;
    }
    Some(CheckPlan {
        drop: Some(ObjectDrop { prefix: None,
            style: 0, tile_kind: 27,
            x,
            y,
            item: Some(63), // :54332
        }),
        cells: killable_cells(world, &region, 27),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        ring: None,
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
    })
}

/// `WorldGen.CheckJunglePlant` (`WorldGen.cs:48412`), dispatched for
/// 233/236/238/702 (`TileFrameImportant` :85475-85480). Two shapes:
///
/// * the 2×2 family (236 Life Fruit / 238 bulb / 702 replica, and the 233
///   detritus rows `frameY >= 36`, :48418-48517): the origin from the frame
///   grid (`frameX / 18` reduced mod 2, the style base `num2 * 36`;
///   `frameY / 18` reduced mod 2 — the 233 rows carry `num3 = 36`, the
///   fruit/bulb family `num3 = 0`, :48421-48438), every cell active of the
///   type with the exact frames (:48448) and the ground row `SolidTile`
///   type-60 jungle grass under both columns (702:
///   `SolidTileAllowBottomSlope`, :48453-48467). On a break: the 238 arm
///   records the Plantera summon request (:48473-48492 — the app resolves
///   the nearest-player `< 50` tiles gate + `SpawnOnPlayer(plr, 262)`),
///   236/702 drop the Life Fruit item 1291 at the TRIGGER cell
///   (:48493-48500, `Item.NewItem(…, i*16, j*16, 32, 32, 1291)`), then the
///   2×2 kill loop (:48502-48517).
/// * the 233 3×2 detritus rows (`frameY < 36`, :48520-48573): the origin
///   from `frameX / 18` reduced mod 3 (the style base `num13 * 54`), the
///   row from `frameY / 18` directly, the ground row `SolidTile` type-60
///   under all three columns (:48549); the kill loop sweeps 3×3
///   (:48559-48573) and NO item spawns (233's per-cell drop is the empty
///   group, :65829).
///
/// The `destroyObject` entry guard (:48414-48417) rides the shared cascade flag
/// (`destroy_object_guarded` defaults true for these kinds).
fn check_jungle_plant(world: &mut World, x: i32, y: i32, kind: u16) -> Option<CheckPlan> {
    let t = *world.tile(x, y)?;
    let fx = i32::from(t.frame_x);
    let fy = i32::from(t.frame_y);
    if fy >= 36 || kind == 236 || kind == 238 || kind == 702 {
        // :48421-48438 — the 2×2 origin.
        let mut col = fx / 18;
        let mut style = 0;
        while col > 1 {
            col -= 2;
            style += 1;
        }
        let ox = x - col;
        let base_y = if kind == 236 || kind == 238 || kind == 702 { 0 } else { 36 };
        let mut row = fy / 18;
        while row > 1 {
            row -= 2;
        }
        let oy = y - row;
        let base_x = style * 36;
        let mut broken = false;
        let mut region = Vec::with_capacity(4);
        for k in ox..ox + 2 {
            for l in oy..oy + 2 {
                region.push((k, l));
                // :48448 — active, the type, the exact column/row frames.
                let intact = world.tile(k, l).is_some_and(|c| {
                    c.active()
                        && c.kind == kind
                        && i32::from(c.frame_x) == (k - ox) * 18 + base_x
                        && i32::from(c.frame_y) == (l - oy) * 18 + base_y
                });
                if !intact {
                    broken = true;
                }
            }
            // :48453-48467 — the ground row.
            if kind == 702 {
                if !solid_tile_allow_bottom_slope(world, k, oy + 2) {
                    broken = true;
                }
            } else if !solid_tile(world, k, oy + 2)
                || world.tile(k, oy + 2).is_none_or(|g| g.kind != 60)
            {
                broken = true;
            }
        }
        if !broken {
            return None;
        }
        // :48473-48492 — the bulb's summon request (the app resolves the
        // nearest-player gate); :48493-48500 — the fruit's item at the
        // trigger cell.
        let bulb_summon = (kind == 238).then_some(BulbSummonEvent { x, y });
        let drop = (kind == 236 || kind == 702).then(|| ObjectDrop { prefix: None,
            style: 0, tile_kind: kind,
            x,
            y,
            item: Some(1291),
        });
        return Some(CheckPlan {
            drop,
            cells: killable_cells(world, &region, kind),
            pot_event: None,
            herb_event: None,
            pile_event: None,
            pigronata_event: None,
            ring: None,
            bulb_summon,
            sound: None,
            cues: Vec::new(),
        });
    }
    // :48520-48573 — the 233 3×2 detritus rows.
    let mut col = fx / 18;
    let mut style = 0;
    while col > 2 {
        col -= 3;
        style += 1;
    }
    let ox = x - col;
    let oy = y - fy / 18;
    let base_x = style * 54;
    let mut broken = false;
    let mut region = Vec::with_capacity(6);
    for k in ox..ox + 3 {
        for l in oy..oy + 2 {
            region.push((k, l));
            let intact = world.tile(k, l).is_some_and(|c| {
                c.active()
                    && c.kind == kind
                    && i32::from(c.frame_x) == (k - ox) * 18 + base_x
                    && i32::from(c.frame_y) == (l - oy) * 18
            });
            if !intact {
                broken = true;
            }
        }
        // :48549 — SolidTile type-60 under every column.
        if !solid_tile(world, k, oy + 2) || world.tile(k, oy + 2).is_none_or(|g| g.kind != 60) {
            broken = true;
        }
    }
    if !broken {
        return None;
    }
    // :48559-48573 — the kill loop sweeps 3×3 (the ground row included).
    let mut sweep = Vec::with_capacity(9);
    for k in ox..ox + 3 {
        for l in oy..oy + 3 {
            sweep.push((k, l));
        }
    }
    Some(CheckPlan {
        drop: None,
        cells: killable_cells(world, &sweep, kind),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        ring: None,
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
    })
}

/// The `CheckPot` break sound (`WorldGen.cs:57412-57423`): styles 7-9 break
/// with sound 6, 16-24 with 4, everything else with 13. The app plays it at
/// the event's cell.
pub fn pot_break_sound(style: i32) -> u16 {
    match style {
        7..=9 => 6,
        16..=24 => 4,
        _ => 13,
    }
}

/// One `KillTile_PlaySounds` cue: the legacy `(sound id, style)` pair — the
/// app resolves it to the pinned asset ([`crate::audio`], research D3).
pub type SoundCue = (u16, u16);

/// The cues one `KillTile_PlaySounds` call emits, in play order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct KillSounds {
    /// The type arm (`WorldGen.cs:67071-67188`).
    pub primary: Option<SoundCue>,
    /// The extra cue the 231 arm adds (`:67155-67158`, `SoundID.Item173`).
    pub extra: Option<SoundCue>,
    /// The `!fail` shatter tail (`:67191-67211`).
    pub shatter: Option<SoundCue>,
}

/// `WorldGen.KillTile_PlaySounds(i, j, fail, tileCache)`
/// (`WorldGen.cs:67064-67212`) for the hit cell's `kind`/`frame_x`. `fail`
/// mirrors the C# argument (`false` on the real break, `true` from the
/// failure-tick callers, `Player.cs:39880`/`Projectile.cs:70219`).
///
/// Call-site census (W4-g24 FINAL re-sweep): the C# has TWO —
/// `KillTile` (`:64186`, gated `!dedServ && !isGeneratingOrLoadingWorld &&
/// !gameMenu`) and `ReplaceTile` (`:62575`, the player tile-replacement
/// arm, `Player.cs:39903`). The port drains the table at the break seam
/// (`world_sim/editing.rs`, `fail: false`) and the zombie-bash fail seam
/// (`world_sim/npcs.rs`, `fail: true`); the `ReplaceTile` surface itself
/// is the recorded unported deviation (ANALYSIS "Liquid settlement" —
/// the port takes the `KillTile` + forced-`PlaceTile` fallback, so the
/// `:62575` call has no live port path; when `ReplaceTile` lands it
/// reuses THIS table, no new cue work).
///
/// The legacy pinned wrapper (147/224 always `Item_48`, no draw) is retired;
/// every seam calls [`kill_tile_sound_with_rng`] with its active `Main.rand`
/// stream.
///
/// `WorldGen.KillTile_PlaySounds(i, j, fail, tileCache)`
/// (`WorldGen.cs:67064-67212`) — the C#-faithful entry point: the cue table
/// plus the 147/224 snow/ice arm's `genRand.Next(2)` roll
/// (`WorldGen.cs:67075-67085`: 0 → `SoundID.Item48`, else `SoundID.Item49`).
/// The roll consumes exactly one draw on the caller's ACTIVE `Main.rand`
/// stream (`genRand` is `Main.rand`, `WorldGen.cs:4349`) and only for
/// 147/224 — every other kind never touches `rng`. `fail` does not gate the
/// roll (the C# arm has no `fail` test).
pub fn kill_tile_sound_with_rng(
    kind: u16,
    frame_x: i16,
    fail: bool,
    rng: &mut UnifiedRandom,
) -> KillSounds {
    kill_tile_sound_inner(kind, frame_x, fail, Some(rng))
}

fn kill_tile_sound_inner(
    kind: u16,
    frame_x: i16,
    fail: bool,
    rng: Option<&mut UnifiedRandom>,
) -> KillSounds {
    let fx = i32::from(frame_x);
    let grass = Some((6, 1));
    // :67071-67085 — the tail-early arms.
    let first = if kind == 127 || kind == 623 {
        Some((2, 27))
    } else if kind == 147 || kind == 224 {
        // `WorldGen.cs:67075-67085` — `if (genRand.Next(2) == 0)
        // SoundID.Item48 else SoundID.Item49`, one draw on Main.rand.
        Some(match rng {
            Some(r) => {
                if r.next_max(2) == 0 {
                    (2, 48)
                } else {
                    (2, 49)
                }
            }
            None => (2, 48),
        })
    } else if matches!(kind, 161 | 163 | 164 | 200 | 541 | 736) {
        Some((2, 50))
    } else if matches!(kind, 518 | 519 | 528 | 529 | 549 | 637 | 638 | 636) {
        grass
    } else if kind == 530 && fx < 270 {
        grass
    } else if kind == 705 && fx % 6 < 270 {
        grass
    } else {
        // :67102-67190 — the switch.
        match kind {
            // :67106-67115
            3 | 110 | 254 | 24 => grass,
            // :67116-67121 — `Main.tileAlch` + the huge herb/plant list.
            _ if crate::tileobject::tile_alch(kind)
                || matches!(
                    kind,
                    384 | 227 | 32 | 51 | 697 | 52 | 61 | 703 | 62 | 69 | 655 | 71 | 73 | 74
                        | 113 | 115 | 184 | 192 | 205 | 233 | 352 | 382 | 624 | 656 | 700 | 701
                ) =>
            {
                grass
            }
            // :67122-67126 — the mummy's killed cue (Style 11).
            485 => Some((4, 11)),
            // :67127-67131
            201 => grass,
            // :67132-67136
            481 | 482 | 483 => Some((2, 127)),
            // :67137-67141 — the long dirt/stone/metal list → Tink.
            _ if matches!(
                kind,
                1 | 6 | 7 | 8 | 9 | 22 | 140 | 25 | 37 | 38 | 39 | 41 | 43 | 44 | 45 | 46
                    | 47 | 48 | 56 | 58 | 63 | 64 | 65 | 66 | 67 | 68 | 75 | 76 | 107 | 108
                    | 111 | 117 | 118 | 119 | 120 | 121 | 122 | 150 | 151 | 152 | 153 | 154
                    | 155 | 156 | 160 | 161 | 166 | 167 | 168 | 169 | 175 | 176 | 177 | 203
                    | 202 | 204 | 206 | 211 | 221 | 222 | 223 | 226 | 248 | 249 | 250 | 272
                    | 273 | 274 | 478 | 284 | 325 | 346 | 347 | 348 | 350 | 367 | 357 | 368
                    | 369 | 370 | 407 | 472 | 473 | 500 | 501 | 502 | 503 | 546 | 557 | 566
                    | 618 | 408 | 409 | 669 | 670 | 671 | 672 | 673 | 674 | 675 | 676 | 677
                    | 678 | 679 | 680 | 681 | 682 | 683 | 684 | 685 | 686 | 687 | 689 | 688
                    | 690 | 691 | 692 | 726 | 749 | 747 | 743 | 735 | 737 | 745 | 750
            ) =>
            {
                Some((21, 1))
            }
            // :67142-67146
            666 => Some((2, 177)),
            // :67147-67151
            739 => Some((3, 25)),
            // :67152-67160 — the killed sound, plus the crate's item for 231.
            231 | 195 | 474 => Some((4, 1)),
            // :67161-67165
            26 | 695 if fx >= 54 => Some((4, 1)),
            // :67166-67176 — the inner switch.
            314 => Some((2, 52)),
            330..=333 => Some((18, 1)),
            // :67177-67187 — the default: the glass family pops only on a real
            // break, everything else digs except the silent 138.
            _ if !fail
                && (matches!(kind, 162 | 385 | 129) || (kind == 165 && fx < 54)) =>
            {
                Some((2, 27))
            }
            _ if kind == 138 => None,
            _ => Some((0, 1)),
        }
    };
    KillSounds {
        primary: first,
        extra: (kind == 231).then_some((2, 173)),
        // :67191-67211 — the `!fail` shatter tail.
        shatter: (!fail
            && matches!(
                kind,
                13 | 54 | 326 | 327 | 328 | 329 | 345 | 458 | 459 | 507 | 508 | 708 | 748
            ))
        .then_some((13, 1)),
    }
}

/// `WorldGen.CheckPot` (`WorldGen.cs:57352`) for the pot 28 and its echo
/// twin 653 (`type` selects the ground rule and the drop). The 2x2 needs all
/// four cells active of `type` with the
/// origin derived from the frames (:57361-57373 — the column from `frameX /
/// 18` reduced mod 2, the row reduced mod 2 while the style accumulates
/// `frameY / 36`) and `SolidTile2` ground under both columns (:57402-57405 —
/// solid-top platforms pass, `Main.tileSolid[19] = true`, `Main.cs:8179`).
/// On a break the sound plays by style (:57412-57423, [`pot_break_sound`]),
/// every matching cell dies (:57424-57433), the gore switch runs
/// (:57434-57510, app-side `world_gore_b::pot_break_gores`) and the loot
/// event fires (:57567-57569). No item spawns here for tile 28
/// (`Item.NewItem` exists only in the 653 arm, :57511-57566).
fn check_pot(world: &mut World, x: i32, y: i32, kind: u16) -> Option<CheckPlan> {
    let t = world.tile(x, y)?;
    let ox = x - i32::from(t.frame_x) / 18 % 2; // :57361-57365
    let mut row = i32::from(t.frame_y) / 18; // :57366-57373
    let mut style = 0;
    while row > 1 {
        row -= 2;
        style += 1;
    }
    let oy = y - row;
    let mut broken = false;
    let mut region = Vec::with_capacity(4);
    for k in ox..ox + 2 {
        for l in oy..oy + 2 {
            region.push((k, l));
            // :57378-57390 — `active` (not `nactive`), the type, the column
            // and the style-row frame.
            let intact = world.tile(k, l).is_some_and(|c| {
                c.active()
                    && c.kind == kind
                    && i32::from(c.frame_x) / 18 % 2 == k - ox
                    && i32::from(c.frame_y) == (l - oy) * 18 + style * 36
            });
            if !intact {
                broken = true;
            }
        }
        if kind == 653 {
            // `:57395-57400` — the echo pot's ground is
            // `SolidTileAllowBottomSlope` (not `SolidTile2`).
            if !solid_tile_allow_bottom_slope(world, k, oy + 2) {
                broken = true;
            }
        } else if !solid_tile2(world, k, oy + 2) {
            broken = true; // :57402-57405
        }
    }
    if !broken {
        return None;
    }
    // `:57511-57566` — only 653 spawns a check-level item: the style-row
    // ladder (133/664/4564/154/173/61/150/836/3272/1101/3081/3271), nothing
    // past row 36. 28 keeps the `SpawnThingsFromPot` event instead (and does
    // not run it for 653, `:57567`).
    let (drop, pot_event) = if kind == 653 {
        let item = match style {
            0..=3 => 133,
            4..=6 => 664,
            7..=9 => 4564,
            10..=12 => 154,
            13..=15 => 173,
            16..=18 => 61,
            19..=21 => 150,
            22..=24 => 836,
            25..=27 => 3272,
            28..=30 => 1101,
            31..=33 => 3081,
            34..=36 => 3271,
            _ => 0,
        };
        (
            Some(ObjectDrop { prefix: None,
                style,
                tile_kind: kind,
                x,
                y,
                item: (item != 0).then_some(item),
            }),
            None,
        )
    } else {
        (None, Some(PotEvent { style, x, y, x2: ox, y2: oy }))
    };
    Some(CheckPlan {
        drop,
        cells: killable_cells(world, &region, kind),
        pot_event,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        ring: None,
        bulb_summon: None,
        // `:57412-57423` — `SoundEngine.PlaySound(4/6/13, i*16, j*16)` is the
        // int overload (`SoundEngine.cs:102`), which substitutes the legacy
        // style `1`; pass `1` like the `PotEvent` drain (`editing.rs:10186`).
        sound: (kind == 653).then(|| (pot_break_sound(style), 1)),
        cues: Vec::new(),
    })
}

/// `WorldGen.CheckPile` (`WorldGen.cs:47335-47431`) for tile 185: a `frameY`
/// of 18 is the 2x1 variant and routes to [`check_pile_2x1`] (:47354-47356);
/// otherwise the pile needs `SolidTileAllowBottomSlope` below (:47358-47361)
/// and, for the ground-judged styles, the soil family under it
/// (:47375-47429): 36-47 the snow/ice family (162/224 included), 54-59 and
/// 73-76 the sand families; the remaining styles judge nothing. The kill is
/// the single cell (`KillTile(i, y)`); no item spawns for 185 (the empty
/// per-cell group :65759+ — the coin-pile rolls of the 2x1 arm are RNG drops,
/// phase 3).
fn check_pile(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let t = *world.tile(x, y)?;
    if t.frame_y == 18 {
        return check_pile_2x1(world, x, y, t.kind);
    }
    if !solid_tile_allow_bottom_slope(world, x, y + 1) {
        return Some(CheckPlan {
            drop: None,
            cells: killable_cells(world, &[(x, y)], t.kind),
            pot_event: None,
            herb_event: None,
            pile_event: None,
            pigronata_event: None,
            ring: None,
            bulb_summon: None,
            sound: None,
        cues: Vec::new(),
        });
    }
    // :47364-47373 - only 185 carries the ground rules (the echo 649 is out
    // of scope); a dead ground cell below returns without a kill.
    if t.kind != 185 {
        return None;
    }
    let Some(below) = world.tile(x, y + 1).filter(|g| g.active()) else {
        return None;
    };
    let style = i32::from(t.frame_x) / 18;
    let grounded = match style {
        // :47375-47393 — the snow/ice styles.
        36..=47 => td::SET_ICES_SNOW.has(below.kind) || below.kind == 162 || below.kind == 224,
        // :47394-47408 — the sand styles.
        54..=59 | 73..=76 => {
            td::SET_CONVERSION_SAND.has(below.kind)
                || td::SET_CONVERSION_HARDENED_SAND.has(below.kind)
                || td::SET_CONVERSION_SANDSTONE.has(below.kind)
        }
        // :47409-47429 — the explicit empty cases and everything before 36.
        _ => true,
    };
    if grounded {
        return None;
    }
    Some(CheckPlan {
        drop: None,
        cells: killable_cells(world, &[(x, y)], t.kind),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        ring: None,
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
    })
}

/// The `Check2x1` type-185 arm (`WorldGen.cs:47433-47570`): the 2x1 pile
/// needs both cells active of `kind` with the right-hand frame continuing the
/// left's by 18 (:47466), `SolidTileAllowBottomSlope` below both
/// columns (the default arm, :47498-47505), no Boulder under either column
/// and the style's ground family (`num5 = frameX / 36`, :47515-47560: 25-30
/// snow/ice, 41-46 and 62-64 sand). The grass-covered variants (`frameX`
/// 1368-1458) revert to the bare pile (`frameX -= 1368` on both cells) when
/// neither ground cell is grass (2/477/492; Dirt 0 reverts too,
/// :47508-47514) — before the style is
/// re-judged. The coin-pile `Item.NewItem` rolls (:47142-47232) are RNG drops
/// — phase 3.
///
/// Single caller: [`check_pile`]'s `frameY == 18` route (dispatched only for
/// 185, `check_object`'s `185 =>`), mirroring C#'s `case 185: CheckPile`. The
/// `kind == 185` guards below are therefore constant-true on every reachable
/// call — kept as the C# `Check2x1` case-185 mirror, not a live branch.
fn check_pile_2x1(world: &mut World, x: i32, y: i32, kind: u16) -> Option<CheckPlan> {
    let t = world.tile(x, y)?;
    let ox = x - i32::from(t.frame_x) / 18 % 2; // :47445-47449
    let left = world.tile(ox, y);
    let right = world.tile(ox + 1, y);
    // :47466 — the pair intact (C# widens both shorts to int before `+ 18`).
    let mut broken = !right.is_some_and(|c| {
        i32::from(c.frame_x)
            == left.map(|l| i32::from(l.frame_x)).unwrap_or(i32::from(i16::MIN)) + 18
    })
        || !left.is_some_and(|c| c.active() && c.kind == kind)
        || !right.is_some_and(|c| c.active() && c.kind == kind);
    // :47498-47505 — the default support arm.
    if !solid_tile_allow_bottom_slope(world, ox, y + 1)
        || !solid_tile_allow_bottom_slope(world, ox + 1, y + 1)
    {
        broken = true;
    }
    if kind == 185 {
        // :47508-47514 — the grass-covered variants revert when neither
        // ground cell is grass (2/477/492; Dirt 0 reverts too).
        let ground_not_dirt = |world: &World, dx: i32| {
            world
                .tile(ox + dx, y + 1)
                .is_none_or(|g| !matches!(g.kind, 2 | 477 | 492))
        };
        if left.is_some_and(|c| (1368..=1458).contains(&i32::from(c.frame_x)))
            && ground_not_dirt(world, 0)
            && ground_not_dirt(world, 1)
        {
            for dx in 0..2 {
                if let Some(cell) = world.tile_mut(ox + dx, y) {
                    cell.frame_x -= 1368;
                    touch(world, ox + dx, y);
                }
            }
        }
        // :47515-47560 — no Boulder below, then the style's ground family
        // (`num5` reads the origin after the conversion; it is only
        // load-bearing when the pair is intact, so the origin is active).
        let origin = world.tile(ox, y);
        let num5 = i32::from(origin.map(|c| c.frame_x).unwrap_or(0)) / 36
            + (i32::from(origin.map(|c| c.frame_y).unwrap_or(0)) / 18 - 1) * 52;
        for dx in 0..2 {
            if invalid_tile_for_piles(world, ox + dx, y + 1) {
                broken = true;
                break;
            }
            if let Some(g) = world.tile(ox + dx, y + 1).filter(|g| g.active()) {
                match num5 {
                    25..=30 => {
                        if !(td::SET_ICES_SNOW.has(g.kind) || g.kind == 162 || g.kind == 224) {
                            broken = true;
                        }
                    }
                    41..=46 | 62..=64 => {
                        if !(td::SET_CONVERSION_SAND.has(g.kind)
                            || td::SET_CONVERSION_HARDENED_SAND.has(g.kind)
                            || td::SET_CONVERSION_SANDSTONE.has(g.kind))
                        {
                            broken = true;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    if !broken {
        return None;
    }
    let region = [(ox, y), (ox + 1, y)];
    // `int frameX = Main.tile[num, y].frameX; if (!Main.tile[num, y].active())
    // frameX = Main.tile[num + 1, y].frameX;` (:47565-47569) — read before the
    // kills, after the grass-cover conversion. The single caller
    // (`check_pile`'s `frameY == 18` route, dispatched only for 185) makes the
    // C# `if (type == 185)` (:47508) constant-true here.
    let frame_x = world
        .tile(ox, y)
        .filter(|c| c.active())
        .or_else(|| world.tile(ox + 1, y))
        .map(|c| i32::from(c.frame_x))
        .unwrap_or(0);
    let pile_event = Some(PileLootEvent {
        kind: 185,
        frame_x,
        x: ox,
        y,
    });
    Some(CheckPlan {
        drop: None,
        cells: killable_cells(world, &region, kind),
        pot_event: None,
        herb_event: None,
        pile_event,
        pigronata_event: None,
        // c27583 — `CheckPile`'s `frameY == 18` arm routes to `Check2x1`
        // (`WorldGen.cs:47353-47357`), whose tail re-frames both cells
        // (`:47826-47828`): the same 2x1 ring as `check_2x1_generic`.
        ring: Some(region_ring(&region)),
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
    })
}

/// `WorldGen.AnchorValid(tile, AnchorType.Table)` (`WorldGen.cs:52373-52419`)
/// reduced to the Table bit: `nactive`, then the platform-frame arm (the flat
/// platform segments — `PlatformFrameWidth()` is tile 19's full width 18,
/// `TileObjectData.cs:5121-5124`/`2127-2139`), the solid-top arm, or the plain
/// tile-table arm (`blockType() == 0`, [`crate::tileobject::block_type`]).
fn anchor_valid_table(below: &Tile) -> bool {
    if !crate::tileobject::nactive(below) {
        return false;
    }
    if td::SET_PLATFORMS.has(below.kind) {
        let seg = i32::from(below.frame_x) / 18;
        return (!below.half_brick() && (0..=7).contains(&seg))
            || (12..=16).contains(&seg)
            || (25..=26).contains(&seg);
    }
    if td::TILE_SOLID.has(below.kind) && td::TILE_SOLID_TOP.has(below.kind) {
        return true;
    }
    crate::tileobject::is_table(below.kind) && crate::tileobject::block_type(below) == 0
}

/// `WorldGen.CheckOnTable1x1` (`WorldGen.cs:43941-43984`) — the dispatch
/// group 13/33/49/50/78/174/372/646/707 (:85604-85614); the registry carries
/// all nine (13 the placed bottle, 33/49 the water candles, 50 the books, 78
/// the clay pot, 174 the platinum candle, 372 the peace candle, 646 the shadow
/// candle, 707 the books echo). The support
/// cell below decides:
/// a top slope kills unless the platform corner rule holds (:43950-43955 —
/// `blockType` 3/slope 2 leans on an active flat platform at `x - 1`,
/// `blockType` 2/slope 1 on one at `x + 1`), a half brick kills
/// (:43962-43964), the table anchors survive before the type test
/// (:43968-43971), and — the type-78 exception, :43972-43978 — any
/// `SolidTileAllowBottomSlope` below carries the pot; the group's
/// unconditional kill (:43980-43982) is the non-78 path. The kill is the
/// single cell; no `Item.NewItem` runs here — the pot's 222 comes from the
/// per-cell `KillTile_GetItemDrops` `case 78` (:64711-64713), resolved
/// app-side through `registry::tile_drop` (phase 3), so the record carries
/// `item: None`.
fn check_on_table_1x1(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let kind = world.tile(x, y)?.kind;
    // `Tile tile = Main.tile[x, y + 1]` — an uninitialised support cell
    // returns without a kill (:43943-43947). The 1x1 object is its own
    // origin: no frame reconstruction.
    let below = *world.tile(x, y + 1)?;
    let kill = if below.top_slope() {
        // `:43948-43961` — the corner rule exists ONLY for a platform support:
        // `if (tile.topSlope()) { if (TileID.Sets.Platforms[tile.type]) { corner
        // } else KillTile(x, y); }`. A sloped non-platform support kills
        // unconditionally; the corner partner is an active platform with
        // `blockType() == 0`.
        if !td::SET_PLATFORMS.has(below.kind) {
            true
        } else {
            // `WorldGen.cs:43952` gates both rescues on `tile.blockType()`
            // (0 flat, 1 half brick, 2..=5 slopes; `Tile.cs:202-214`), not the
            // raw slope, so a platform carrying both halfBrick and a slope
            // matches neither arm and the object dies.
            let corner = |world: &World, dx: i32, block_type: i32| {
                crate::tileobject::block_type(&below) == block_type
                    && world.tile(x + dx, y + 1).is_some_and(|n| {
                        n.active()
                            && crate::tileobject::block_type(n) == 0
                            && td::SET_PLATFORMS.has(n.kind)
                    })
            };
            !(corner(world, -1, 3) || corner(world, 1, 2))
        }
    } else if below.half_brick() {
        true // :43962-43964
    } else {
        // :43968-43971 — the table anchors survive before the type test.
        if anchor_valid_table(&below) || (below.active() && crate::tileobject::is_table(below.kind))
        {
            return None;
        }
        // :43972-43980 — the group's conditional kill, with the type-78
        // exception: any `SolidTileAllowBottomSlope` support carries the pot.
        !(kind == 78 && solid_tile_allow_bottom_slope(world, x, y + 1))
    };
    if !kill {
        return None;
    }
    Some(CheckPlan {
        // `CheckOnTable1x1` never calls `Item.NewItem` (`WorldGen.cs:43941-
        // 43984`); its `KillTile` drops the 1x1 object through the per-cell
        // `KillTile_DropItems` arm, which the app resolves from the
        // `CellKillEvent`. An object drop here would double the 222 clay pot.
        drop: None,
        cells: killable_cells(world, &[(x, y)], kind),
        pot_event: None,
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        ring: None,
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
    })
}

/// `WorldGen.CheckAlch` (`WorldGen.cs:46425-46545`): the herb dies when the
/// soil below is not `nactive` or is a half brick (:46436-46443 — slopes
/// pass: no slope test exists here), or — per the `frameX / 18` variant —
/// when the soil is not in the variant's set ([`ALCH_SOILS`], :46448-46539)
/// or the herb cell itself holds lava (`anyLava` — every variant except 5).
/// Variant 5 (Fireblossom) never dies from lava: the cell blinks instead —
/// `liquid > 16` turns a mature 83 into the blooming 84, `liquid <= 16`
/// turns an 84 back (:46500-46527; skipped for the immature 82 and on
/// multiplayer clients — the port is single-player). The unconditional
/// `frameY = 0` (:46444-46445) is kept as a gated write (the port's herbs always
/// carry it). The kill is the single cell; no item spawns here (the per-cell
/// herb drops are phase 3 — `KillTile_GetItemDrops` :66310-66334).
fn check_alch_plan(world: &mut World, x: i32, y: i32) -> Option<CheckPlan> {
    let herb = *world.tile(x, y)?;
    // :46436-46443 — the support pair.
    let mut flag = world
        .tile(x, y + 1)
        .is_none_or(|soil| !crate::tileobject::nactive(soil) || soil.half_brick());
    // :46444-46445 — `frameY = 0`.
    if herb.frame_y != 0 {
        world.tile_mut(x, y).unwrap().frame_y = 0;
        touch(world, x, y);
    }
    if !flag {
        let style = i32::from(herb.frame_x) / 18;
        match style {
            s @ 0..=6 => {
                // :46448-46539 — the variant's soil set.
                if !world
                    .tile(x, y + 1)
                    .is_some_and(|soil| ALCH_SOILS[s as usize].contains(&soil.kind))
                {
                    flag = true;
                }
                if s == 5 {
                    // :46500-46527 — the Fireblossom blink (no lava death).
                    // A06-0030 / `WorldGen.cs:46505` — `|| Main.netMode == 1`
                    // skips the whole blink on a client.
                    if herb.kind != 82 && any_lava(&herb) && !net_client_kill() {
                        let cell = world.tile_mut(x, y).unwrap();
                        if herb.liquid > 16 {
                            if cell.kind == 83 {
                                cell.kind = 84;
                                touch(world, x, y);
                            }
                        } else if cell.kind == 84 {
                            cell.kind = 83;
                            touch(world, x, y);
                        }
                    }
                } else if any_lava(&herb) {
                    flag = true; // :46455-46458 and peers
                }
            }
            // No case matches: the C# switch falls through unchecked
            // (:46448-46540) — the seed fall-through's mirror.
            _ => {}
        }
    }
    if !flag {
        return None;
    }
    // `:46509-46543` — the C# blinks the Fireblossom 83<->84 and then kills by
    // COORDINATE (`if (flag) { KillTile(x, y); }`, :46541-46543) with no type
    // test. Build the kill list from the LIVE cell so the post-blink kind still
    // matches (`herb` is the pre-blink copy).
    let kind_now = world.tile(x, y).map_or(herb.kind, |c| c.kind);
    Some(CheckPlan {
        drop: None,
        cells: killable_cells(world, &[(x, y)], kind_now),
        pot_event: None,
        // `CheckAlch`'s `KillTile` drops the herb once through the killed
        // cell's `KillTile_DropItems` arm (`WorldGen.cs:66310-66334`). The
        // app resolves that from the `CellKillEvent`; a `HerbEvent` as well
        // would roll the herb+seed pair twice.
        herb_event: None,
        pile_event: None,
        pigronata_event: None,
        ring: None,
        bulb_summon: None,
        sound: None,
        cues: Vec::new(),
    })
}

/// `WorldGen.CheckAlch(x, y)` (`WorldGen.cs:46425-46545`) — the direct call
/// `Liquid.DelWater`'s retirement tail makes (`Liquid.cs:1591-1594`): the
/// plan's `frameY = 0` / Fireblossom-blink writes land inside
/// [`check_alch_plan`], the death is the plain unguarded `KillTile`
/// (:46543). No `HerbEvent` is emitted (`check_alch_plan`'s `herb_event` is
/// `None`): the killed cell rides `cell_kills` / `hit_cells` and the app
/// resolves the `KillTile_DropItems` herb+seed pair from that cell event on
/// the `Main.rand` stream.
pub fn check_alch(world: &mut World, x: i32, y: i32, rng: &mut UnifiedRandom) -> Option<TileKill> {
    let plan = check_alch_plan(world, x, y)?;
    let mut kill = TileKill::default();
    let mut destroy_object = false;
    if let Some(herb) = plan.herb_event {
        kill.herb_events.push(herb);
    }
    kill_plan_cells(
        world,
        &plan.cells,
        &mut destroy_object,
        &mut kill,
        rng,
        &|_, _| false,
    );
    Some(kill)
}

/// `WorldGen.CheckLilyPad(x, y)` (`WorldGen.cs:59800-59907`) — the lily pad
/// 518 floats on the water surface. The DelWater tail calls it with the
/// pass-scoped solidity toggles still up (`Liquid.cs:1586-1597`), so the
/// support walk reads them through the raw-table closure the caller passes.
/// The pad on a non-water liquid dies (:59806-59814); otherwise the column
/// walk finds the first solid support (:59815-59823, `maxTilesY - 50`
/// bound), its kind picks the pad's `frameY` row (:59826-59837 — the C#'s
/// `type == 109 || type == 109` duplicate kept as one arm), and the pad
/// moves onto the wet cell above (:59848-59864) or sinks onto the dry cell
/// below (:59871-59888); a pad on an unsupported non-platform open tile
/// dies (:59889-59896). An unsupported soil kind kills the pad (:59899-59906).
pub fn check_lily_pad(world: &mut World, x: i32, y: i32, raw_solid: impl Fn(u16) -> bool, rng: &mut UnifiedRandom) -> Option<TileKill> {
    // A06-0030 / `WorldGen.cs:59802-59805` — `if (Main.netMode == 1) return;`:
    // a client never walks, moves or kills the pad locally (no genRand draws).
    if net_client_kill() {
        return None;
    }
    // :59806 — the type bits alone, no amount gate (live read: the
    // DelWater drain may have re-typed the cell before this tail).
    if world.tile(x, y)?.liquid_kind() != LiquidKind::Water {
        // :59806-59814.
        return kill_tile(world, x, y, false, rng);
    }
    // :59815-59823 — the support walk (`!active || !tileSolid || solidTop`
    // is the raw-table open test, NOT the nactive fold). The bound stops
    // the walk AT `maxTilesY - 50` and the soil read still runs on that
    // row (the C# exits the loop, it does not return); only a null cell
    // returns early (:59819-59822).
    let mut num = y;
    loop {
        let Some(t) = world.tile(x, num).copied() else {
            return None;
        };
        let open = !t.active() || !raw_solid(t.kind) || td::TILE_SOLID_TOP.has(t.kind);
        if !open || num >= world.height - 50 {
            break;
        }
        num += 1;
    }
    let soil = world.tile(x, num)?.kind;
    // :59826-59837 — the frameY row per soil kind.
    let row: i16 = match soil {
        2 | 477 => 0,
        109 | 116 => 18,
        60 => 36,
        _ => {
            // :59899-59906 — no row: the pad dies.
        return kill_tile(world, x, y, false, rng);
        }
    };
    // :59840-59847 — the gated frameY write.
    let pad_idx = world.index(x, y);
    if world.tiles[pad_idx].frame_y != row {
        world.tiles[pad_idx].frame_y = row;
        touch(world, x, y);
    }
    let above = world.tile(x, y - 1).copied();
    if above.is_some_and(|t| t.liquid > 0 && !t.active()) {
        // :59848-59864 — the pad rises onto the wet cell above. The move's
        // `SquareTileFrame` tail drops (objects/torches popped by the check
        // chain) ride the returned record to the caller's queue.
        let drops = move_lily_pad(world, x, y, x, y - 1, rng);
        return Some(TileKill {
            object_drops: drops,
            ..Default::default()
        });
    }
    if world.tile(x, y).is_some_and(|t| t.liquid != 0) {
        return None; // :59867-59870 — the LIVE amount (the drain emptied it)
    }
    let below = world.tile(x, y + 1).copied().unwrap_or_default();
    if !below.active() {
        // :59871-59888 — the pad sinks onto the dry cell below.
        let drops = move_lily_pad(world, x, y, x, y + 1, rng);
        return Some(TileKill {
            object_drops: drops,
            ..Default::default()
        });
    }
    if !td::SET_PLATFORMS.has(below.kind)
        && (!raw_solid(below.kind) || td::TILE_SOLID_TOP.has(below.kind))
    {
        // :59889-59896 — the open non-platform support cannot carry the pad.
        return kill_tile(world, x, y, false, rng);
    }
    None
}

/// `CheckLilyPad`'s move body (`WorldGen.cs:59850-59859` / `:59874-59883`):
/// the destination takes the pad's kind/frames/paint with a clean slope and
/// half-brick, the origin deactivates, and the destination reframes with
/// `SquareTileFrame(resetFrame: false)` — `actuation_square_frame_3x3` (the
/// keep-frame 3×3 walk + reframe. The nested `TileFrame` → `Check*` chain
/// destroys support-less objects/torches and spawns their items inline in C#,
/// so the produced drops are returned for the caller's `TileKill`).
fn move_lily_pad(
    world: &mut World,
    x: i32,
    y: i32,
    dx: i32,
    dy: i32,
    rng: &mut UnifiedRandom,
) -> Vec<ObjectDrop> {
    let pad = world.tiles[world.index(x, y)];
    let d = world.index(dx, dy);
    world.tiles[d].flags |= FLAG_ACTIVE;
    world.tiles[d].flags &= !FLAG_HALF_BRICK;
    world.tiles[d].kind = 518;
    world.tiles[d].frame_x = pad.frame_x;
    world.tiles[d].frame_y = pad.frame_y;
    world.tiles[d].set_slope(0);
    world.tiles[d].set_paint(pad.paint());
    let o = world.index(x, y);
    world.tiles[o].flags &= !FLAG_ACTIVE;
    world.tiles[o].kind = 0;
    touch(world, x, y);
    touch(world, dx, dy);
    actuation_square_frame_3x3(world, dx, dy, rng)
}

/// Clears the tile at `(x, y)` and keeps the wall and the liquid. The caller is
/// responsible for re-framing; `kill_tile` is the version that does it.
pub(crate) fn remove_tile(world: &mut World, x: i32, y: i32) -> Option<u16> {
    let t = *world.tile(x, y)?;
    // B3-20 - `WorldGen.KillTile` (`:64145-64550`) has NO wall test; only
    // `CanKillTile` checks wall 350. A cascade kill in front of the
    // unbreakable wall must still remove the tile (the wall survives via
    // the `Tile` rebuild's `wall` field).
    if !t.active() {
        return None;
    }
    clear_tile_cell(world, x, y)
}

/// The `WorldGen.KillTile` clear half (`:64514-64519`) without the active
/// gate: the 481-483 chain's `:64460` deactivation keeps the source's
/// kind/frames until the end of `KillTile`, and the final clear still runs.
/// `remove_tile` is the active-gated entry (`:64157-64160`).
fn clear_tile_cell(world: &mut World, x: i32, y: i32) -> Option<u16> {
    let t = *world.tile(x, y)?;
    let kind = t.kind;
    let i = world.index(x, y);
    // `WorldGen.cs:64514-64519` — the clear calls `active(false)`,
    // `halfBrick(false)`, `frameX = frameY = -1`, `ClearBlockPaintAndCoating()`
    // and `frameNumber(0)`; it touches neither the wall frame (`wallFrameX/Y`,
    // not re-rolled — `tile.wall` and its autotile frame survive) nor the
    // actuator bit (KillTile never calls `actuator(false)`). `Tile::default`
    // zeroes the paint/coating/slope and the frame number is reset through
    // `set_frame_number`; `flags` keeps only the liquid kind bits plus the
    // actuator bit.
    let mut cleared = Tile {
        wall: t.wall,
        wall_frame: t.wall_frame,
        liquid: t.liquid,
        flags: liquid_flags(t.flags) | (t.flags & FLAG_ACTUATOR),
        ..Default::default()
    };
    cleared.frame_x = -1;
    cleared.frame_y = -1;
    world.tiles[i] = cleared;
    // `ClearBlockPaintAndCoating()` (`WorldGen.cs:64518`, `Tile.cs:904-909`)
    // clears the Echo/invisible-block coating, which lives in `World.extras`
    // bit `0x20` outside `Tile`; `Tile::default` cannot zero it.
    world.set_invisible_block(x, y, false);
    // `tile.frameNumber(0)` (`:64519`).
    world.set_frame_number(i, 0);
    world.revision = world.revision.wrapping_add(1);
    world.mark_chunk(x, y);
    Some(kind)
}

/// `WorldGen.CanKillTile` (`WorldGen.cs:62822-62929`) — the three break
/// refusals. The mining chain zeroes the pick damage on a refusal
/// (`Player.PickTile_DetermineDamage`, `Player.cs:53830-53833`) and the
/// `KillTile` entry duplicates the same cases through
/// `CheckTileBreakability` (the 1/2 flavours, `:62980-63066`), so every
/// break source refuses, not only the pick. The C#'s
/// `out bool blockDamaged` collapses here — the 2-arg overload
/// (`:62816-62820`) discards it and no caller reads it.
///
/// Every named arm of the C# function is ported: M1.4-TO-6 the chest/dresser
/// refusals, kill_6805 the tree-trunk / palm / cactus-80 anchors above
/// (`:62850-62884`), the audit-v2 pass the boulder `CheckBoulderChest` scan
/// (`:62886-62890`) and the teleporter 235 (`:62900-62913`).
///
/// `chest_holds_items` stands in for `Chest.CanDestroyChest`'s registry scan
/// (`Chest.cs:609-623`: no entry → destroyable; any slot with
/// `type > 0 && stack > 0` → refused) keyed by the object's top-left cell.
/// The app answers from its in-memory chest store; sources without one pass
/// `|_, _| false` and are still covered by the runtime snapshot
/// [`World::stocked_chests`] (the same set `check_chest` reads, rebuilt from
/// the live store each fixed edit tick) — the C#'s `:62916-62922` reads the real
/// registry regardless of what broke the tile.
pub fn can_kill_tile(
    world: &World,
    x: i32,
    y: i32,
    chest_holds_items: impl Fn(i32, i32) -> bool,
) -> bool {
    // `:62825-62842` — the bounds and the null/inactive guards; the port's
    // dense array folds them into the `Option`.
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    if !t.active() {
        return false;
    }
    // `:62839-62842` — the dungeon echo wall refuses every break.
    if t.wall == WALL_UNBREAKABLE {
        return false;
    }
    // `:62843-62885` — the anchor above (`j >= 1` guard kept): the tree-trunk
    // rows and then the palm/cactus-80/container-family switch.
    if y >= 1 {
        if let Some(above) = world.tile(x, y - 1) {
            if above.active() {
                let kind = above.kind;
                // `:62850-62853` — a tree trunk above refuses on its
                // non-root/link frames; the root (`frameX 66`, `frameY 0..=44`)
                // and link (`frameX 88`, `frameY 66..=110`) rows and the
                // `frameY >= 198` base let the break pass.
                if td::SET_IS_A_TREE_TRUNK.has(kind)
                    && t.kind != kind
                    && (above.frame_x != 66 || above.frame_y < 0 || above.frame_y > 44)
                    && (above.frame_x != 88 || above.frame_y < 66 || above.frame_y > 110)
                    && above.frame_y < 198
                {
                    return false;
                }
                match kind {
                    // `:62856-62861` — 323 Cactus: the base frames anchor the
                    // column (the former unported arm).
                    323 => {
                        if t.kind != kind && (above.frame_x == 66 || above.frame_x == 220) {
                            return false;
                        }
                    }
                    // `:62862-62873` — 21 Containers, 26 DemonAltar,
                    // 72 MushroomTrees, 77 Hellforge, 88 Dressers,
                    // 467 Containers2, 488 FallenLog (TileID.cs:671/:681/
                    // :773/:783/:805/:1563/:1605). A different kind under the
                    // object refuses: the object stands on this cell.
                    21 | 26 | 72 | 77 | 88 | 467 | 488 => {
                        if t.kind != kind {
                            return false;
                        }
                    }
                    // `:62874-62883` — 80 Hanging lanterns: the anchor slots
                    // `frameX / 18` in 0..=1 or 4..=5 (the former unported arm).
                    80 => {
                        if t.kind != kind {
                            let num = i32::from(above.frame_x) / 18;
                            if (0..=1).contains(&num) || (4..=5).contains(&num) {
                                return false;
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    // `:62886-62890` — a Boulder with a chest (or another refuse reason) above
    // it cannot be broken: `CheckBoulderChest(i, j)` refuses. The pick path
    // raises `blockDamaged`; here the answer is simply false.
    if td::SET_BOULDERS.has(t.kind) && check_boulder_chest(world, x, y) {
        return false;
    }
    // `:69942-69950` — the locked golden door (`is_locked_door`,
    // `:69947-69954`); `OpenDoor` refuses the same frames (`:37654-37657`).
    if t.kind == 10 && is_locked_door(t) {
        return false;
    }
    // `:62914-62926` — a chest 21/467 (2 cells wide) or dresser 88 (3 wide)
    // holding items refuses; the anchor is the object's top-left cell, the
    // `Chest._chestsByCoords` key (`Chest.cs:92`).
    let wide: i32 = match t.kind {
        21 | 467 => 2,
        88 => 3,
        // `:62900-62913` — the 3x1 teleporter: a container (or any other
        // refuse reason) above one of its three columns refuses.
        235 => {
            let num2 = x - i32::from(t.frame_x) % 54 / 18;
            for k in 0..3 {
                if let Some(t4) = world.tile(num2 + k, y - 1) {
                    if t4.active()
                        && has_reason_to_return_early(t.kind, t4, true, world.hard_mode)
                    {
                        return false;
                    }
                }
            }
            return true;
        }
        _ => return true,
    };
    let anchor_x = x - i32::from(t.frame_x) / 18 % wide;
    let anchor_y = y - i32::from(t.frame_y) / 18;
    // `:62916-62922` — the C# scans `Chest.CanDestroyChest`'s live registry; the
    // injected closure wins on the app paths, the snapshot covers every other
    // destruction source that cannot hold a `&mut App`.
    !(chest_holds_items(anchor_x, anchor_y)
        || world.stocked_chests.contains(&(anchor_x, anchor_y)))
}

/// `WorldGen.CheckTileBreakability` (`WorldGen.cs:62980-63066`) — the
/// `KillTile` gate (ED-11): `0` break, `1` fail tick (sound/dust, no break,
/// plus the grass/brick type conversions), `2` silent refusal. `CanKillTile`
/// stays the pick's damage decision; this is the real `KillTile` gate.
pub fn check_tile_breakability(world: &World, x: i32, y: i32) -> u8 {
    let Some(tile) = world.tile(x, y).copied() else {
        return 0;
    };
    if y >= 1 && y <= world.height - 1 {
        let above = world.tile(x, y - 1).copied().unwrap_or_default();
        let below = world.tile(x, y + 1).copied().unwrap_or_default();
        // `:62999-63002` — a locked door directly below refuses.
        if below.active() && is_locked_door(&below) {
            return 2;
        }
        // `:63003-63006` — non-solid targets are always breakable (herbs,
        // plants, torches); the container rules below never apply.
        if !td::TILE_SOLID.has(tile.kind) && !td::TILE_SOLID_TOP.has(tile.kind) {
            return 0;
        }
        if above.active() {
            if has_reason_to_return_early(
                tile.kind,
                &above,
                !is_a_container(tile.kind),
                world.hard_mode,
            ) {
                // `:63007-63019` — a tree trunk above only refuses at its
                // mid-column frames; its root/link frames let the break pass.
                if td::SET_IS_A_TREE_TRUNK.has(above.kind) {
                    let (fx, fy) = (i32::from(above.frame_x), i32::from(above.frame_y));
                    if (fx == 66 && (0..=44).contains(&fy))
                        || (fx == 88 && (66..=110).contains(&fy))
                        || fy >= 198
                    {
                        return 0;
                    }
                    return 2;
                }
                // `:63020-63027` — the palm.
                if above.kind == 323 {
                    let fx = i32::from(above.frame_x);
                    if fx == 66 || fx == 220 {
                        return 2;
                    }
                    return 0;
                }
                return 2;
            }
            // `:63030-63037` — the cactus 80 above.
            if above.kind == 80 && above.kind != tile.kind {
                let num = i32::from(above.frame_x) / 18;
                // `WorldGen.cs:63033`: `(uint)num <= 1u || (uint)(num - 4) <= 1u`
                // — unsigned casts reject negative `num` (frameX <= -18).
                if (0..=1).contains(&num) || (4..=5).contains(&num) {
                    return 2;
                }
            }
            // `:63038-63041` — a locked door refuses with the fail tick.
            if tile.kind == 10 && is_locked_door(&tile) {
                return 1;
            }
            // `:63042-63049` — the boulder: fail when a chest sits above it,
            // otherwise breakable.
            if td::SET_BOULDERS.has(tile.kind) {
                if check_boulder_chest(world, x, y) {
                    return 1;
                }
                return 0;
            }
        }
        // `:63051-63063` — the 3x1 teleporter's three columns above.
        if tile.kind == 235 {
            let num2 = x - i32::from(tile.frame_x) % 54 / 18;
            for i in 0..3 {
                if let Some(t4) = world.tile(num2 + i, y - 1) {
                    if t4.active()
                        && has_reason_to_return_early(tile.kind, t4, true, world.hard_mode)
                    {
                        return 2;
                    }
                }
            }
        }
    }
    0
}

/// `WorldGen.IsAContainer` (`WorldGen.cs:49298-49305`).
fn is_a_container(kind: u16) -> bool {
    td::SET_BASIC_DRESSER.has(kind)
        || kind == 470
        || kind == 475
        || td::SET_BASIC_CHEST.has(kind)
        || td::SET_BASIC_CHEST_FAKE.has(kind)
}

/// `CheckTileBreakability_HasReasonToReturnEarly` (`WorldGen.cs:63068-63090`).
fn has_reason_to_return_early(
    ignore_type: u16,
    target: &Tile,
    scan_for_container: bool,
    hard_mode: bool,
) -> bool {
    if ignore_type != target.kind {
        if target.kind == 77 && !hard_mode {
            return true;
        }
        if td::SET_PREVENTS_TILE_REMOVAL_IF_ON_TOP_OF_IT.has(target.kind) {
            return true;
        }
    }
    if is_locked_door(target) {
        return true;
    }
    if scan_for_container && is_a_container(target.kind) {
        return true;
    }
    false
}

/// `WorldGen.CheckBoulderChest` (`WorldGen.cs:49277-49296`): the buried-chest
/// scan over the boulder's two origins.
fn check_boulder_chest(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y).copied() else {
        return false;
    };
    let mut num = -(i32::from(t.frame_x) / 18);
    if num < -1 {
        num += 2;
    }
    num += x;
    let mut num2 = i32::from(t.frame_y);
    while num2 >= 36 {
        num2 -= 36;
    }
    num2 = y - num2 / 18;
    let kind = t.kind;
    world
        .tile(num, num2 - 1)
        .is_some_and(|l| has_reason_to_return_early(kind, l, true, world.hard_mode))
        || world
            .tile(num + 1, num2 - 1)
            .is_some_and(|r| has_reason_to_return_early(kind, r, true, world.hard_mode))
}

#[cfg(test)]
mod tests {
    #![allow(non_snake_case)] // DW-IDs are part of the test names (traceability)
    use super::super::tests::{
        doorway_world, ground_world, object_world, open_the_door, set_active, set_liquid,
        set_object_cell, soil_world, ALCH_SOIL_TABLE,
    };
    use super::super::{place_item_tile, place_tile};
    use super::*;
    use crate::tile::FLAG_ACTIVE;

    /// W4-g78 FIX-ONCE (research/375 §2) — the `Item.NewItem` rect→centre
    /// conversion (`Item.cs:49649-49652`): the 32×32 furniture rect at
    /// `(10*16, 18*16)` centres at `(176, 304)`; the door's 16×16
    /// (`DropDoorItem` `WorldGen.cs:69413`) at `(168, 296)`; the on-table
    /// 1×1 group's per-cell `KillTile` 16×16 (`:64584`) the same. The OLD
    /// top-left feed landed `(161, 288)` — 15 px left / 16 px up.
    #[test]
    fn w4_g78_the_object_drop_centre_conversion() {
        let furniture = ObjectDrop { prefix: None, style: 0, tile_kind: 21, x: 10, y: 18, item: None };
        assert_eq!(furniture.spawn_center_px(), (176.0, 304.0));
        // Every 32×32 family member shares the +16 centre.
        for kind in [14u16, 15, 18, 27, 29, 34, 42, 79, 90, 93, 100, 101, 104, 172, 219, 642] {
            let d = ObjectDrop { prefix: None, style: 0, tile_kind: kind, x: 10, y: 18, item: None };
            assert_eq!(d.spawn_center_px(), (176.0, 304.0), "kind {kind}");
        }
        // The doors (10/11) — DropDoorItem's 16×16.
        for kind in [10u16, 11] {
            let d = ObjectDrop { prefix: None, style: 0, tile_kind: kind, x: 10, y: 18, item: None };
            assert_eq!(d.spawn_center_px(), (168.0, 296.0), "kind {kind}");
        }
        // The on-table 1×1 group (13/33/49/78) — KillTile's per-cell 16×16.
        for kind in [13u16, 33, 49, 78] {
            let d = ObjectDrop { prefix: None, style: 0, tile_kind: kind, x: 10, y: 18, item: None };
            assert_eq!(d.spawn_center_px(), (168.0, 296.0), "kind {kind}");
        }
        // The 16×32 rects: Check1x2 390 (`:43461`) and the hanging lamp 453
        // (`:37860`) → +8/+16.
        for kind in [390u16, 453] {
            let d = ObjectDrop { prefix: None, style: 0, tile_kind: kind, x: 10, y: 18, item: None };
            assert_eq!(d.spawn_center_px(), (168.0, 304.0), "kind {kind}");
        }
        // The 48×32 wide echo arms (391-394, 705) → +24/+16.
        for kind in [391u16, 392, 393, 394, 705] {
            let d = ObjectDrop { prefix: None, style: 0, tile_kind: kind, x: 10, y: 18, item: None };
            assert_eq!(d.spawn_center_px(), (184.0, 304.0), "kind {kind}");
        }
        // The 1×1 food platter 520 → +8/+8.
        let platter = ObjectDrop { prefix: None, style: 0, tile_kind: 520, x: 10, y: 18, item: None };
        assert_eq!(platter.spawn_center_px(), (168.0, 296.0));
        // The 471 weapons rack's furniture 2699 (48×48) vs its held-item
        // 32×32 fallback (the item id is the rect discriminator).
        let rack = ObjectDrop { prefix: None, style: 0, tile_kind: 471, x: 10, y: 18, item: Some(2699) };
        assert_eq!(rack.spawn_center_px(), (184.0, 312.0));
        // The display doll 470 (32×48) and hat rack 475 (48×64).
        let doll = ObjectDrop { prefix: None, style: 0, tile_kind: 470, x: 10, y: 18, item: None };
        assert_eq!(doll.spawn_center_px(), (176.0, 312.0));
        let hat_rack = ObjectDrop { prefix: None, style: 0, tile_kind: 475, x: 10, y: 18, item: None };
        assert_eq!(hat_rack.spawn_center_px(), (184.0, 320.0));
    }
    // W4-g83: the cascade signatures now thread the ACTIVE genRand stream
    // (`square_tile_frame`'s `CheckUnderwaterPlant` tip re-rolls). The cascade
    // witnesses below pin drops/frames, not streams — each drives a fresh
    // seed-0 stream (the C# tests' `Main.rand` is likewise unseeded noise).
    fn rng() -> UnifiedRandom {
        UnifiedRandom::new(0)
    }

    /// The witness shim: [`kill_tile`] on a fresh seed-0 stream (the cascade
    /// witnesses pin drops/frames, not the stream position).
    fn kill_tile_rng(world: &mut World, x: i32, y: i32, no_item: bool) -> Option<TileKill> {
        kill_tile(world, x, y, no_item, &mut rng())
    }

    /// A tree over a dirt ground: a trunk column of `tree::TREE` cells with
    /// the canopy marker on top.
    fn tree_world(ground: u16, height: i32) -> World {
        let mut w = ground_world();
        w.frame_important[5] = true;
        // The ground the tree grows on.
        for x in 8..14 {
            let i = w.index(x, 20);
            w.tiles[i].kind = ground;
        }
        // The trunk column at x = 10, the base at y = 19.
        for dy in 0..height {
            let i = w.index(10, 19 - dy);
            let (fx, fy) = if dy == height - 1 {
                (22, 198) // the canopy marker
            } else {
                (0, 0)
            };
            w.tiles[i] = Tile {
                kind: 5,
                frame_x: fx,
                frame_y: fy,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
        }
        w.compute_column_surface();
        w
    }

    /// W4-c31: the larva 231 rides `Check3x3`'s bottom-support arm
    /// (`WorldGen.cs:53654-53668` — the group lists 231; the dispatch
    /// `:86000-86013`). Breaking a floor cell under the larva destroys
    /// the whole 3×3 and records the object drop with `item: None` —
    /// the `:53230-53257` case spawns gore + the Queen Bee app-side,
    /// never an item.
    #[test]
    fn w4_c31_the_larva_break_records_the_no_item_object_drop() {
        let mut w = object_world();
        // The larva's 3×3 at (9..11, 17..19), style-0 frames — the
        // Place3x3 num=-2 shape the Larva pass writes.
        for (row, fy) in [(17, 0i16), (18, 18), (19, 36)] {
            for (col, fx) in [(9, 0i16), (10, 18), (11, 36)] {
                set_object_cell(&mut w, col, row, 231, fx, fy);
            }
        }
        // Break the floor under the middle column: the support dies,
        // the Check3x3 arm fires.
        let kill = kill_tile(&mut w, 10, 20, false, &mut rng()).expect("the floor dies");
        let larva_drops: Vec<_> = kill
            .object_drops
            .iter()
            .filter(|d| d.tile_kind == 231)
            .collect();
        assert_eq!(larva_drops.len(), 1, "one larva destruction record");
        assert_eq!(larva_drops[0].item, None, "the 231 case spawns no item");
        // All nine larva cells are gone.
        for row in 17..=19 {
            for col in 9..=11 {
                assert!(
                    !w.tile(col, row).unwrap().active(),
                    "the larva cell ({col}, {row}) died"
                );
            }
        }
    }

    /// W4-c31: a supported larva does NOT die — the nine frames match
    /// and the floor row is solid, so `Check3x3` answers None.
    #[test]
    fn w4_c31_the_supported_larva_stays() {
        let mut w = object_world();
        for (row, fy) in [(17, 0i16), (18, 18), (19, 36)] {
            for (col, fx) in [(9, 0i16), (10, 18), (11, 36)] {
                set_object_cell(&mut w, col, row, 231, fx, fy);
            }
        }
        // Break a stone block beside the larva's right column: the 3×3 walk
        // around (12, 19) reaches the larva cell (11, 19), so `Check3x3`
        // actually runs — and its own support row at y = 20 is still solid.
        set_active(&mut w, 12, 19, 1);
        let kill = kill_tile(&mut w, 12, 19, false, &mut rng()).expect("the stone dies");
        assert!(
            !kill.object_drops.iter().any(|d| d.tile_kind == 231),
            "no larva record"
        );
        for row in 17..=19 {
            for col in 9..=11 {
                assert!(w.tile(col, row).unwrap().active(), "({col}, {row}) stays");
            }
        }
    }

    /// BUG-16: felling the base of a tree collapses the whole trunk
    /// (`WorldGen.CheckTree`'s `KillTile` chain, `WorldGen.cs:55124-55334`:
    /// the cell above a missing ground dies, and its own `TileFrame` ring
    /// reaches the next one up).
    #[test]
    fn BUG_16_the_felled_tree_collapses_whole() {
        let mut w = tree_world(2, 8);
        let kill = kill_tile_rng(&mut w, 10, 19, false).expect("the base dies");
        // Every trunk cell is gone — the trunk does not float.
        for dy in 0..8 {
            assert!(
                !w.tile(10, 19 - dy).unwrap().active(),
                "the cell at dy {dy} survived"
            );
        }
        // One drop record per killed cell (the C#'s `KillTile_DropItems` runs
        // for every killed cell).
        assert_eq!(kill.tree_events.len(), 8, "one wood drop per cell");
        // The family comes from the ground under the trunk column.
        for event in &kill.tree_events {
            match event {
                TreeDropEvent::Trunk { tree_type, .. } => {
                    assert_eq!(*tree_type, crate::tree::TreeType::Forest);
                }
                _ => panic!("not a trunk"),
            }
        }
    }

    /// BUG-16: the jungle ground names the tree's wood family
    /// (`WorldGen.GetTreeType`, `WorldGen.cs:63079-63109`).
    #[test]
    fn BUG_16_the_tree_family_comes_from_the_ground() {
        let mut w = tree_world(60, 4);
        let kill = kill_tile_rng(&mut w, 10, 19, false).expect("the base dies");
        assert_eq!(kill.tree_events.len(), 4);
        for event in &kill.tree_events {
            match event {
                TreeDropEvent::Trunk { tree_type, .. } => {
                    assert_eq!(*tree_type, crate::tree::TreeType::Jungle);
                }
                _ => panic!("not a trunk"),
            }
        }
    }

    /// BUG-16: the canopy marker carries the acorn roll (`frameX >= 22 &&
    /// frameY >= 198`, `WorldGen.cs:66828`) — only the top cell does.
    #[test]
    fn BUG_16_only_the_canopy_marker_may_drop_an_acorn() {
        let mut w = tree_world(2, 5);
        let kill = kill_tile_rng(&mut w, 10, 19, false).expect("the base dies");
        let markers = kill
            .tree_events
            .iter()
            .filter(|e| match e {
                TreeDropEvent::Trunk {
                    frame_x, frame_y, ..
                } => *frame_x >= 22 && *frame_y >= 198,
                _ => false,
            })
            .count();
        assert_eq!(markers, 1, "only the canopy cell carries the acorn roll");
        // The acorn is the `secondaryItem 27` minted only on that marker AND
        // `TreeTypeDropsAcorns` (`WorldGen.cs:66828-66847`; the Jungle and
        // Mushroom exclusion `:63738-63745`). The family rides the event, so
        // the app's gate is testable: a Forest marker qualifies, a Jungle one
        // carries the same marker and must not.
        let canopy = kill
            .tree_events
            .iter()
            .find_map(|e| match e {
                TreeDropEvent::Trunk {
                    frame_x,
                    frame_y,
                    tree_type,
                    ..
                } if *frame_x >= 22 && *frame_y >= 198 => Some((*frame_x, *frame_y, *tree_type)),
                _ => None,
            })
            .expect("the canopy marker record");
        assert_eq!(
            (canopy.0, canopy.1),
            (22, 198),
            "the marker frames that gate the acorn"
        );
        assert_eq!(
            canopy.2,
            crate::tree::TreeType::Forest,
            "the acorn-eligible family"
        );
        let mut w = tree_world(60, 5); // jungle grass
        let kill = kill_tile_rng(&mut w, 10, 19, false).expect("the jungle base dies");
        assert!(
            kill.tree_events.iter().any(|e| matches!(
                e,
                TreeDropEvent::Trunk {
                    frame_x,
                    frame_y,
                    tree_type: crate::tree::TreeType::Jungle,
                    ..
                } if *frame_x >= 22 && *frame_y >= 198
            )),
            "the jungle canopy carries the marker but not the acorn family"
        );
    }

    /// BUG-16: a palm over sand dies with the sand (`WorldGen.CheckPalmTree`,
    /// `WorldGen.cs:54900-54954`) and drops the palm wood
    /// (`KillTile_GetItemDrops`'s `case 323`, `:65864-65898`).
    #[test]
    fn BUG_16_the_palm_dies_with_its_sand() {
        let mut w = ground_world();
        w.frame_important[323] = true;
        // The palm column at x = 10 over the sand at y = 20.
        for dy in 0..4 {
            let i = w.index(10, 19 - dy);
            w.tiles[i] = Tile {
                kind: 323,
                frame_x: 0,
                frame_y: 0,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
        }
        let i = w.index(10, 20);
        w.tiles[i].kind = 53; // the sand
        // Chop the sand away: the palm above loses its ground.
        let kill = kill_tile_rng(&mut w, 10, 20, false).expect("the sand dies");
        for dy in 0..4 {
            assert!(
                !w.tile(10, 19 - dy).unwrap().active(),
                "palm cell (10, {}) below the lost sand survived",
                19 - dy
            );
        }
        assert_eq!(
            kill.tree_events
                .iter()
                .filter(|e| matches!(e, TreeDropEvent::Palm { item: 2504, .. }))
                .count(),
            4,
            "every killed palm cell drops its 2504"
        );
    }

    /// S1-P-i30: a variant tree (gem/vanity/ash) over its ground — the trunk
    /// column of `kind` cells with the canopy marker on top.
    fn variant_tree_world(kind: u16, ground: u16, height: i32) -> World {
        let mut w = ground_world();
        w.frame_important[kind as usize] = true;
        for x in 8..14 {
            let i = w.index(x, 20);
            w.tiles[i].kind = ground;
        }
        for dy in 0..height {
            let i = w.index(10, 19 - dy);
            let (fx, fy) = if dy == height - 1 { (22, 198) } else { (0, 0) };
            w.tiles[i] = Tile {
                kind,
                frame_x: fx,
                frame_y: fy,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
        }
        w.compute_column_surface();
        w
    }

    /// S1-P-i30: the gem tree (583 Topaz) collapses whole over stone and every
    /// cell records a `Gem` drop with the kind's gem/seed pair
    /// (`KillTile_GetItemDrops` `case 583`, `WorldGen.cs:66349-66355`:
    /// `SetGemTreeDrops(180, 4851, …)`). The ground test is
    /// `GemTreeGroundTest` (`:30606-30617`, stone/moss).
    #[test]
    fn S1_P_i30_the_gem_tree_collapses_and_records_the_gem_pair() {
        // Stone 1 is in `SET_CONVERSION_STONE` — the gem ground.
        let mut w = variant_tree_world(583, 1, 5);
        let kill = kill_tile_rng(&mut w, 10, 19, false).expect("the base dies");
        for dy in 0..5 {
            assert!(
                !w.tile(10, 19 - dy).unwrap().active(),
                "the gem cell at dy {dy} survived"
            );
        }
        assert_eq!(kill.tree_events.len(), 5, "one gem drop per cell");
        // `SetGemTreeDrops` mints the gemcorn seed only on the canopy marker
        // (`frameX >= 22 && frameY >= 198`, `:66740`) — the app's roll input.
        let mut markers = 0;
        for event in &kill.tree_events {
            match event {
                TreeDropEvent::Gem {
                    x,
                    y,
                    frame_x,
                    frame_y,
                    gem,
                    seed,
                } => {
                    assert_eq!((*gem, *seed), (180, 4851), "Topaz pair");
                    if *frame_x >= 22 && *frame_y >= 198 {
                        markers += 1;
                        assert_eq!((*x, *y), (10, 15), "the canopy cell carries the marker");
                    }
                }
                _ => panic!("not a gem record"),
            }
        }
        assert_eq!(markers, 1, "only the canopy cell passes the seed gate");
        // The Amber tree (589) carries its own pair (999, 4857).
        let mut w = variant_tree_world(589, 1, 3);
        let kill = kill_tile_rng(&mut w, 10, 19, false).expect("the base dies");
        assert_eq!(kill.tree_events.len(), 3, "589 records once per cell");
        assert!(kill.tree_events.iter().all(|e| matches!(
            e,
            TreeDropEvent::Gem { gem: 999, seed: 4857, .. }
        )));
    }

    /// S1-P-i30: the mushroom tree (72) collapses whole over the mushroom
    /// grass 70 and every cell records a `Mushroom` drop
    /// (`TileFrameImportant` `case 72`, `WorldGen.cs:85851-85854`; the drop
    /// arm `case 71/72`, `:65642-65652`).
    #[test]
    fn S1_P_i30_the_mushroom_tree_collapses_over_the_mushroom_grass() {
        let mut w = variant_tree_world(72, 70, 4);
        let kill = kill_tile_rng(&mut w, 10, 19, false).expect("the base dies");
        for dy in 0..4 {
            assert!(
                !w.tile(10, 19 - dy).unwrap().active(),
                "the mushroom cell at dy {dy} survived"
            );
        }
        assert_eq!(kill.tree_events.len(), 4);
        assert!(kill
            .tree_events
            .iter()
            .all(|e| matches!(e, TreeDropEvent::Mushroom { .. })));
    }

    /// W4-g42 tail D1: the glowing-mushroom PLANT (71) records the SAME
    /// `Mushroom` drop as the tree 72 (`KillTile_GetItemDrops` `case 71:
    /// case 72:`, `WorldGen.cs:65642-65652`) — the old port recorded only 72,
    /// so a broken 71 plant (whose `by_tile` is None) dropped nothing.
    #[test]
    fn w4_g42_tail_the_mushroom_plant_records_the_mushroom_drop() {
        let mut w = ground_world();
        // The mushroom grass support at (10,20), the plant 71 above it.
        let i = w.index(10, 20);
        w.tiles[i].kind = 70;
        let i = w.index(10, 19);
        w.tiles[i] = Tile {
            kind: 71,
            frame_x: 0,
            frame_y: 0,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        w.compute_column_surface();
        let kill = kill_tile(&mut w, 10, 19, false, &mut rng()).expect("the plant dies");
        assert!(
            kill.tree_events
                .iter()
                .any(|e| matches!(e, TreeDropEvent::Mushroom { x: 10, y: 19 })),
            "the 71 plant records the Mushroom drop (seeds 194 / mushroom 183)"
        );
    }

    /// S1-P-i30: a surviving mushroom-tree top cell (frameX 0, nothing above)
    /// re-rolls its canopy frame when a neighbour is framed
    /// (`WorldGen.cs:87431-87469`: `genRand.Next(3)` inline writes
    /// `frameX = 18`, `frameY = 0/18/36`) — drawn from the cascade's active
    /// stream, no app deferral (c2995).
    #[test]
    fn S1_P_i30_the_mushroom_top_records_a_canopy_roll() {
        let mut w = ground_world();
        w.frame_important[72] = true;
        // The mushroom grass support at (10,20) (the floor row), the top
        // cell above it.
        let i = w.index(10, 20);
        w.tiles[i].kind = 70;
        let i = w.index(10, 19);
        w.tiles[i] = Tile {
            kind: 72,
            frame_x: 0,
            frame_y: 0,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        w.compute_column_surface();
        // Break the stone beside the support: the 3x3 frame reaches the top
        // cell first (row-major walk), which survives (its below is the 70)
        // and draws `Next(3)` inline.
        let expected_fy = {
            let mut probe = rng();
            (probe.next_max(3) * 18) as i16
        };
        let mut stream = rng();
        let _ = kill_tile(&mut w, 11, 20, false, &mut stream).expect("the stone dies");
        let top = *w.tile(10, 19).unwrap();
        assert!(top.active(), "the top cell survives");
        assert_eq!(top.frame_x, 18, "frameX = 18 (`:87454/87459/87464`)");
        assert_eq!(
            top.frame_y, expected_fy,
            "frameY = genRand.Next(3) * 18 on the active stream"
        );
    }

    /// S1-P-i30: the cactus (80) collapses whole when its sand dies and every
    /// segment records a flat Cactus 276 drop (`WorldGen.CheckCactus`,
    /// `:54658-54700`; the drop `case 80`, `:64717-64719`).
    #[test]
    fn S1_P_i30_the_cactus_collapses_whole_and_drops_per_cell() {
        let mut w = ground_world();
        // The cactus column at x = 10 over the sand at y = 20. frameX 54 (row 3)
        // is outside the C# `CheckTileBreakability` cactus-anchor arm
        // (`WorldGen.cs:63030-63036` refuses frames 0/1/4/5), so the sand break
        // is allowed and the cascade reaches `CheckCactus`.
        for dy in 0..4 {
            let i = w.index(10, 19 - dy);
            w.tiles[i] = Tile {
                kind: 80,
                frame_x: 54,
                frame_y: 0,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
        }
        let i = w.index(10, 20);
        w.tiles[i].kind = 53; // the sand
        w.compute_column_surface();
        let kill = kill_tile_rng(&mut w, 10, 20, false).expect("the sand dies");
        for dy in 0..4 {
            assert!(
                !w.tile(10, 19 - dy).unwrap().active(),
                "the cactus segment at dy {dy} survived"
            );
        }
        assert_eq!(kill.tree_events.len(), 4, "one cactus drop per segment");
        assert!(kill
            .tree_events
            .iter()
            .all(|e| matches!(e, TreeDropEvent::Cactus { .. })));
    }

    /// S1-P-i30: a cactus on a non-sand ground dies (`CheckCactus`'s base test,
    /// `WorldGen.cs:54139-54143` — the ground must be 53/112/116/234, full and
    /// slopeless).
    #[test]
    fn S1_P_i30_the_cactus_dies_on_a_non_sand_ground() {
        let mut w = ground_world();
        let i = w.index(10, 19);
        w.tiles[i] = Tile {
            kind: 80,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        // The ground below is stone (the `ground_world` floor at y = 20),
        // not sand.
        w.compute_column_surface();
        // Frame the cactus through a neighbour break: it loses the ground test.
        let kill = kill_tile_rng(&mut w, 11, 20, false).expect("the stone dies");
        assert!(!w.tile(10, 19).unwrap().active(), "the cactus dies");
        assert!(kill
            .tree_events
            .iter()
            .any(|e| matches!(e, TreeDropEvent::Cactus { .. })));
    }

    /// M1.4-TO-6: the container family above refuses the cell below
    /// (`WorldGen.cs:62862-62873`); the same kind passes (`tile.type != type`).
    #[test]
    fn the_container_family_above_refuses_can_kill_tile() {
        let mut w = ground_world();
        for (n, kind) in [21u16, 26, 72, 77, 88, 467, 488].into_iter().enumerate() {
            let x = 10 + n as i32;
            set_object_cell(&mut w, x, 19, kind, 0, 0);
            assert!(
                !can_kill_tile(&w, x, 20, |_, _| false),
                "{kind} refuses below"
            );
        }
        // The same kind under itself does not refuse (`tile.type != type`):
        // a family kind directly above the SAME kind enters the switch arm.
        for (n, kind) in [21u16, 26, 72, 77, 88, 467, 488].into_iter().enumerate() {
            let x = 20 + n as i32;
            set_object_cell(&mut w, x, 20, kind, 0, 0);
            set_object_cell(&mut w, x, 19, kind, 0, 0);
            assert!(
                can_kill_tile(&w, x, 20, |_, _| false),
                "{kind} under itself passes"
            );
        }
    }

    /// M1.4-TO-6: the locked golden door refuses (`:69942-69950` through
    /// `IsLockedDoor` `:69947-69954`); the wooden frames and the wide
    /// `frameX` column pass.
    #[test]
    fn the_locked_door_refuses_can_kill_tile() {
        let mut w = ground_world();
        set_object_cell(&mut w, 10, 20, 10, 0, 594);
        assert!(
            !can_kill_tile(&w, 10, 20, |_, _| false),
            "lock row opens at 594"
        );
        set_object_cell(&mut w, 10, 20, 10, 0, 646);
        assert!(
            !can_kill_tile(&w, 10, 20, |_, _| false),
            "lock row ends at 646"
        );
        set_object_cell(&mut w, 10, 20, 10, 0, 0);
        assert!(
            can_kill_tile(&w, 10, 20, |_, _| false),
            "wooden frames pass"
        );
        set_object_cell(&mut w, 10, 20, 10, 54, 594);
        assert!(
            can_kill_tile(&w, 10, 20, |_, _| false),
            "frameX >= 54 is not the lock"
        );
    }

    /// M1.4-TO-6: a chest 21/467 (2 cells wide) or dresser 88 (3 wide)
    /// holding items refuses through the anchor scan (`:62914-62926`,
    /// `Chest.cs:609-623`); the anchor is the top-left cell from
    /// `frameX / 18 % wide`.
    #[test]
    fn the_stocked_chest_and_dresser_refuse_can_kill_tile() {
        let mut w = ground_world();
        // The chest's right cell maps back to the top-left anchor.
        set_object_cell(&mut w, 10, 18, 21, 0, 0);
        set_object_cell(&mut w, 11, 18, 21, 18, 0);
        let holds = |x: i32, y: i32| x == 10 && y == 18;
        assert!(!can_kill_tile(&w, 10, 18, holds));
        assert!(
            !can_kill_tile(&w, 11, 18, holds),
            "the right cell maps to the anchor"
        );
        assert!(
            can_kill_tile(&w, 10, 18, |_, _| false),
            "no registry entry passes"
        );
        // Containers2 anchors like the chest.
        set_object_cell(&mut w, 12, 18, 467, 18, 0);
        let holds_467 = |x: i32, y: i32| x == 11 && y == 18;
        assert!(!can_kill_tile(&w, 12, 18, holds_467));
        // The dresser is 3 wide: `frameX / 18 % 3`.
        set_object_cell(&mut w, 14, 18, 88, 36, 0);
        let holds_dresser = |x: i32, y: i32| x == 12 && y == 18;
        assert!(!can_kill_tile(&w, 14, 18, holds_dresser));
        assert!(can_kill_tile(&w, 14, 18, |_, _| false));
        // The runtime snapshot (`World::stocked_chests`) is the second source
        // of the same refusal (`:62916-62922` reads the live store for EVERY break
        // source): a caller with no app closure still refuses the stocked
        // anchor and every cell that maps back to it.
        w.stocked_chests.insert((10, 18));
        assert!(
            !can_kill_tile(&w, 10, 18, |_, _| false),
            "the snapshot refuses the stocked anchor"
        );
        assert!(
            !can_kill_tile(&w, 11, 18, |_, _| false),
            "the snapshot refuses the right cell"
        );
        assert!(
            can_kill_tile(&w, 14, 18, |_, _| false),
            "an unstocked dresser is unaffected"
        );
    }

    /// M1.4-TO-6: the `CanKillTile` contract head — air, out-of-bounds,
    /// inactive and the dungeon echo wall refuse (`:62825-62842`).
    #[test]
    fn can_kill_tile_contract_head_refuses_air_inactive_and_wall_350() {
        let w = ground_world();
        assert!(!can_kill_tile(&w, 10, 5, |_, _| false), "air refuses");
        assert!(
            !can_kill_tile(&w, -1, 20, |_, _| false),
            "out of bounds refuses"
        );
        let mut w = ground_world();
        let i = w.index(10, 20);
        w.tiles[i].flags &= !FLAG_ACTIVE;
        assert!(!can_kill_tile(&w, 10, 20, |_, _| false), "inactive refuses");
        w.tiles[i].flags |= FLAG_ACTIVE;
        w.tiles[i].wall = WALL_UNBREAKABLE;
        assert!(!can_kill_tile(&w, 10, 20, |_, _| false), "wall 350 refuses");
    }

    /// c27546/c27547/c27548/c27554: core `kill_tile` mirrors
    /// `WorldGen.KillTile`'s `CheckTileBreakability` gate
    /// (`WorldGen.cs:64165-64173`): `2` refuses silently (the old one-choke
    /// deviation is gone, so direct core callers and nested cascade calls are
    /// gated too), and `1` runs the fail branch (`:64338-64365`): conversion
    /// + `SquareTileFrame`, cell kept. A chest-above stone is the `2` case.
    #[test]
    fn kill_tile_runs_the_check_tile_breakability_gate() {
        let mut w = ground_world();
        set_object_cell(&mut w, 10, 19, 21, 0, 0);
        assert!(!can_kill_tile(&w, 10, 20, |_, _| false));
        assert_eq!(
            check_tile_breakability(&w, 10, 20),
            2,
            "the C# KillTile gate refuses this break"
        );
        assert!(
            kill_tile_rng(&mut w, 10, 20, true).is_none(),
            "num == 2: the core KillTile refuses with no record"
        );
        assert!(
            w.tile(10, 20).is_some_and(|t| t.active() && t.kind == 1),
            "the refused cell stays"
        );
        // num == 1: a locked golden door hit keeps the cell (fail branch).
        // `IsLockedDoor` (`WorldGen.cs:69947-69954`) is `frameY` 594..646, so
        // a full golden door's every cell hits the locked-below (:62999-63002)
        // or locked-above (:63068-63070) refusal first (num == 2); only the
        // bottom locked frame 630 under the door's non-locked upper frames
        // reaches the `:63038-63041` fail arm. The fail branch's 3x3
        // `SquareTileFrame` then finds the door intact (`CheckDoorClosed`:
        // both supports solid, three type-10 cells), so the cell stays.
        let mut w = object_world();
        set_active(&mut w, 10, 19, 1);
        set_object_cell(&mut w, 10, 20, 10, 0, 0);
        set_object_cell(&mut w, 10, 21, 10, 0, 18);
        set_object_cell(&mut w, 10, 22, 10, 0, 630);
        set_active(&mut w, 10, 23, 1);
        assert_eq!(
            check_tile_breakability(&w, 10, 22),
            1,
            "the locked door hit is the fail tick"
        );
        let kill = kill_tile_rng(&mut w, 10, 22, false).expect("the fail branch records");
        assert!(kill.survived, "the fail tick does not destroy the cell");
        assert!(
            w.tile(10, 22).is_some_and(|t| t.active() && t.kind == 10),
            "the locked door stays"
        );
    }

    #[test]
    fn the_kill_cascade_takes_the_whole_piece() {
        // Breaking the floor under one column destroys the entire object and
        // yields its drop — the `Check*` routines' shared shape.
        for (kind, tx, ty) in [
            (87u16, 10i32, 19i32),
            (101, 10, 19),
            (104, 10, 19),
            (79, 11, 19),
        ] {
            let mut w = object_world();
            assert!(place_item_tile(&mut w, tx, ty, kind, 0, 1), "place {kind}");
            let def = crate::tileobject::def_for_tile(kind).unwrap();
            let ox = tx - def.origin.x;
            let oy = ty - def.origin.y;
            // `kill_tile` on one of the piece's cells runs its `Check*`
            // routine (`WorldGen.KillTile`'s object dispatch) — the whole
            // piece sweeps. Keep the record: a cascade that replaced the
            // cells with another kind, or that emitted no drop, must fail.
            let kill = kill_tile_rng(&mut w, ox, oy + def.height - 1, true)
                .expect("the cascade returns a kill record");
            assert_eq!(kill.kind, kind, "kind {kind}: the record carries the hit kind");
            for x in ox..ox + def.width {
                for y in oy..oy + def.height {
                    assert!(
                        w.tile(x, y).is_none_or(|t| !t.active()),
                        "kind {kind}: cell ({x}, {y}) survived"
                    );
                }
            }
            assert!(
                kill.object_drops.iter().any(|d| d.tile_kind == kind),
                "kind {kind}: the check-level drop is recorded"
            );
        }
    }

    /// Asserts every cell of `cells` is inactive (the object is gone). An
    /// off-map coordinate FAILS: "outside the world" is not "destroyed".
    fn assert_all_gone(w: &World, cells: &[(i32, i32)]) {
        for &(x, y) in cells {
            let t = w
                .tile(x, y)
                .unwrap_or_else(|| panic!("cell ({x}, {y}) is outside the world"));
            assert!(!t.active(), "cell ({x}, {y}) survived");
        }
    }

    /// The cell whose `Check*` routine runs first for a hit: the object's
    /// first surviving cell in `SquareTileFrame` visit order around the hit —
    /// the anchor the vanilla drop position is derived from. The hit cell
    /// itself is already inactive when the scan reaches it.
    fn expected_trigger(cells: &[(i32, i32)], hit: (i32, i32)) -> (i32, i32) {
        // The C# visit order spelled as an INDEPENDENT literal
        // (`WorldGen.cs:81694-81705`), deliberately NOT the production
        // `SQUARE_FRAME_ORDER`: reordering the production const must break this
        // oracle instead of moving both sides together.
        const CS_ORDER: [(i32, i32); 9] = [
            (-1, -1),
            (-1, 0),
            (-1, 1),
            (0, -1),
            (0, 0),
            (0, 1),
            (1, -1),
            (1, 0),
            (1, 1),
        ];
        for (dx, dy) in CS_ORDER {
            let probe = (hit.0 + dx, hit.1 + dy);
            if probe != hit && cells.contains(&probe) {
                return probe;
            }
        }
        panic!("no surviving object cell in the 3x3 of {hit:?}");
    }

    /// The per-check drop position rule: the bench drops at
    /// (origin x, trigger y) (:47590-47594), the chair at (trigger x,
    /// origin y) (:43928-43932), everything else at the trigger cell.
    fn expected_drop(cells: &[(i32, i32)], hit: (i32, i32), kind: u16) -> (i32, i32) {
        let trigger = expected_trigger(cells, hit);
        match kind {
            18 => (cells.iter().map(|c| c.0).min().unwrap(), trigger.1),
            15 => (trigger.0, cells.iter().map(|c| c.1).min().unwrap()),
            _ => trigger,
        }
    }

    #[test]
    fn test_DW_3_1_bench_cascades_from_every_cell() {
        // `Check2x1` (`WorldGen.cs:47433`): hitting either cell of the 2x1
        // bench destroys the whole bench. The drop is 32x32 at
        // (**origin x**, trigger y) (:47590-47594) — both hits resolve the
        // trigger to the surviving cell, so the drop is (10, 19) either way.
        let cells = [(10i32, 19i32), (11, 19)];
        for hit in cells {
            let mut w = object_world();
            assert!(place_item_tile(&mut w, 10, 19, 18, 0, 1));
            let kill = kill_tile_rng(&mut w, hit.0, hit.1, false).unwrap();
            assert_eq!(kill.kind, 18);
            assert_all_gone(&w, &cells);
            let (dx, dy) = expected_drop(&cells, hit, 18);
            assert_eq!(
                kill.object_drops,
                vec![ObjectDrop { prefix: None,
                    style: 0, tile_kind: 18,
                    x: dx,
                    y: dy,
                    item: None
                }]
            );
        }
    }

    #[test]
    fn test_DW_3_1_table_cascades_from_every_cell() {
        // `Check3x2` (`WorldGen.cs:49678`): any of the 3x2 table's six cells
        // triggers the full destruction (`SolidTileAllowBottomSlope` support
        // per column, :49866-49869). Drop at the check's trigger cell — the
        // first surviving cell in `SquareTileFrame` order (:49924-49928).
        let cells: Vec<(i32, i32)> = (9..=11)
            .flat_map(|x| (18..=19).map(move |y| (x, y)))
            .collect();
        for hit in &cells {
            let mut w = object_world();
            assert!(place_item_tile(&mut w, 10, 19, 14, 0, 1));
            let kill = kill_tile_rng(&mut w, hit.0, hit.1, false).unwrap();
            assert_eq!(kill.kind, 14);
            assert_all_gone(&w, &cells);
            let (dx, dy) = expected_drop(&cells, *hit, 14);
            assert_eq!(
                kill.object_drops,
                vec![ObjectDrop { prefix: None,
                    style: 0, tile_kind: 14,
                    x: dx,
                    y: dy,
                    item: None
                }]
            );
        }
    }

    #[test]
    fn test_DW_3_1_chest_cascades_from_every_cell() {
        // `CheckChest` (`WorldGen.cs:58511`): frame-exact 2x2 integrity plus
        // `Main.tileSolid` below both columns (:58549-58552 — the floor's
        // stone passes). Drop at the check's trigger cell (:58571-58574).
        let cells: Vec<(i32, i32)> = (10..=11)
            .flat_map(|x| (18..=19).map(move |y| (x, y)))
            .collect();
        for hit in &cells {
            let mut w = object_world();
            assert!(place_item_tile(&mut w, 10, 19, 21, 0, 1));
            let kill = kill_tile_rng(&mut w, hit.0, hit.1, false).unwrap();
            assert_eq!(kill.kind, 21);
            assert_all_gone(&w, &cells);
            let (dx, dy) = expected_drop(&cells, *hit, 21);
            // Style 0's `GetItemDrop_Chests(0, false)` = 48 (:42110-42116).
            assert_eq!(
                kill.object_drops,
                vec![ObjectDrop { prefix: None,
                    style: 0, tile_kind: 21,
                    x: dx,
                    y: dy,
                    item: Some(48)
                }]
            );
        }
    }

    #[test]
    fn test_DW_3_1_chair_cascades_with_origin_row_drop() {
        // `Check1x2` (`WorldGen.cs:43770`): the chair drop spawns at
        // (trigger x, **origin y**) (:43928-43932) — the one wooden drop position
        // that is not the trigger cell.
        let mut w = object_world();
        assert!(place_item_tile(&mut w, 10, 19, 15, 0, 1));
        let kill = kill_tile_rng(&mut w, 10, 18, false).unwrap();
        assert_eq!(kill.kind, 15);
        assert_all_gone(&w, &[(10, 18), (10, 19)]);
        assert_eq!(
            kill.object_drops,
            vec![ObjectDrop { prefix: None,
                style: 0, tile_kind: 15,
                x: 10,
                y: 18,
                item: None
            }]
        );
    }

    #[test]
    fn test_DW_3_1_closed_door_cascades_from_every_cell() {
        // `CheckDoorClosed` (`WorldGen.cs:88027`): `SolidTile` above and
        // below the column (:88069-88076) and all three cells type-10. Drop
        // = `DropDoorItem` at the check's trigger cell (:88104).
        let cells = [(10i32, 17i32), (10, 18), (10, 19)];
        for hit in cells {
            let mut w = doorway_world();
            assert!(place_item_tile(&mut w, 10, 18, 10, 0, 1));
            let kill = kill_tile_rng(&mut w, hit.0, hit.1, false).unwrap();
            assert_eq!(kill.kind, 10);
            assert_all_gone(&w, &cells);
            let (dx, dy) = expected_drop(&cells, hit, 10);
            assert_eq!(
                kill.object_drops,
                vec![ObjectDrop { prefix: None,
                    style: 0, tile_kind: 10,
                    x: dx,
                    y: dy,
                    item: None
                }]
            );
        }
    }

    #[test]
    fn test_DW_3_3_open_door_cascade_right_leaf_from_every_cell() {
        // `CheckDoorOpen` (`WorldGen.cs:87933`): the right-opening leaf
        // (`frameX % 72` 0/18 → hinge = leftmost column) dies from any of
        // its six cells; the drop is at the check's trigger cell (:88010).
        let cells = [
            (10i32, 17i32),
            (11, 17),
            (10, 18),
            (11, 18),
            (10, 19),
            (11, 19),
        ];
        for hit in cells {
            let mut w = doorway_world();
            assert!(place_item_tile(&mut w, 10, 18, 10, 0, 1));
            let open_cells = open_the_door(&mut w, false);
            assert_eq!(open_cells, cells.to_vec());
            let kill = kill_tile_rng(&mut w, hit.0, hit.1, false).unwrap();
            assert_eq!(kill.kind, 11);
            assert_all_gone(&w, &open_cells);
            let (dx, dy) = expected_drop(&cells, hit, 11);
            assert_eq!(
                kill.object_drops,
                vec![ObjectDrop { prefix: None,
                    style: 0, tile_kind: 11,
                    x: dx,
                    y: dy,
                    item: None
                }]
            );
        }
    }

    #[test]
    fn test_DW_3_3_open_door_cascade_left_leaf() {
        // The left-opening leaf (`frameX % 72` 36/54 → hinge = rightmost
        // column, :87958-87965): killing the hinge-column top cell still
        // destroys the whole 2x3 at columns 9..10. The check triggers on
        // (9, 18) — the first surviving cell in scan order.
        let mut w = doorway_world();
        assert!(place_item_tile(&mut w, 10, 18, 10, 0, 1));
        let open_cells = open_the_door(&mut w, true);
        let kill = kill_tile_rng(&mut w, 9, 17, false).unwrap();
        assert_eq!(kill.kind, 11);
        assert_all_gone(&w, &open_cells);
        let (dx, dy) = expected_drop(&open_cells, (9, 17), 11);
        assert_eq!(
            kill.object_drops,
            vec![ObjectDrop { prefix: None,
                style: 0, tile_kind: 11,
                x: dx,
                y: dy,
                item: None
            }]
        );
    }

    #[test]
    fn c2999_drop_precedes_cells_predicate_matches_csharp_order() {
        // `CheckDoorOpen` (`WorldGen.cs:88009-88010`): `destroyObject = true;
        // DropDoorItem(i, j, num4);` runs BEFORE the six-cell `KillTile` loop
        // (`:88011-88021`) — the door 11 drop is emitted before the cell kills.
        assert!(drop_precedes_cells(11));
        // `CheckDoorClosed` (`WorldGen.cs:88091-88104`): the three `KillTile`
        // calls precede `DropDoorItem` — the drop stays after the loop.
        assert!(!drop_precedes_cells(10));
        // `CheckJunglePlant` 236/702 (`WorldGen.cs:48493-48517`): the 1291
        // `Item.NewItem` precedes `destroyObject = true` + the 2x2 loop.
        assert!(drop_precedes_cells(236));
        assert!(drop_precedes_cells(702));
        // c27585-88: `Check3x1` 235 (:49652-49667, 1263), `CheckMan` 128
        // (:47029-47042, 498), `CheckWoman` 269 (:47092-47105, 1989) and
        // `CheckWeaponsRack` 334 (:46908-46923, 2699) drop before their loops.
        for kind in [128u16, 235, 269, 334] {
            assert!(drop_precedes_cells(kind), "kind {kind}");
        }
        // Check2x1/Check3x2-family objects drop after the loop.
        for kind in [14u16, 15, 18, 26, 87, 88, 103, 186, 187, 488] {
            assert!(!drop_precedes_cells(kind), "kind {kind}");
        }
    }

    #[test]
    fn test_DW_3_1_support_break_kills_the_object_above() {
        // c27546/c27547: `WorldGen.KillTile` gates the hit cell through
        // `CheckTileBreakability` (`WorldGen.cs:64165-64173`) BEFORE any
        // destruction: a container above the hit floor refuses the break
        // (`:63028` returns 2), so neither the floor block nor the chest is
        // destroyed by the core cascade.
        let mut w = object_world();
        assert!(place_item_tile(&mut w, 10, 19, 21, 0, 1));
        assert_eq!(
            check_tile_breakability(&w, 10, 20),
            2,
            "the C#/app gate refuses a container-above break"
        );
        assert!(
            kill_tile_rng(&mut w, 10, 20, false).is_none(),
            "the core KillTile refuses the container-above break"
        );
        assert!(
            w.tile(10, 20).is_some_and(|t| t.active() && t.kind == 1),
            "the floor block stays"
        );
        for (x, y) in [(10, 18), (11, 18), (10, 19), (11, 19)] {
            assert!(
                w.tile(x, y).is_some_and(|t| t.active() && t.kind == 21),
                "chest cell ({x}, {y}) stays"
            );
        }
    }

    #[test]
    fn test_DW_3_1_adjacent_intact_object_survives() {
        // Two benches side by side: destroying one leaves the other intact
        // and produces exactly one drop (`Check2x1`'s integrity holds for
        // the survivor).
        let mut w = object_world();
        assert!(place_item_tile(&mut w, 10, 19, 18, 0, 1));
        assert!(place_item_tile(&mut w, 12, 19, 18, 0, 1));
        let kill = kill_tile_rng(&mut w, 10, 19, false).unwrap();
        assert_all_gone(&w, &[(10, 19), (11, 19)]);
        for x in [12, 13] {
            assert!(w.tile(x, 19).unwrap().active(), "bench B cell ({x}, 19)");
        }
        assert_eq!(kill.object_drops.len(), 1);
    }

    #[test]
    fn test_DW_3_1_destroy_object_guard_defers_supported_object_pops() {
        // `WorldGen.destroyObject` (:4140) stays true through a check's whole
        // kill loop (`Check3x2` resets it only at :50362), so the chair's
        // re-entered `Check1x2` (via the inner `KillTile` → `SquareTileFrame`
        // → `TileFrame` chain) early-returns. A chair standing on a chest
        // therefore SURVIVES the chest's cascade, floating, until a later
        // break near it runs the check unguarded — both vanilla steps here.
        let mut w = object_world();
        assert!(place_item_tile(&mut w, 10, 19, 21, 0, 1));
        // Chair at (10, 16..17), bottom resting on the chest's top-left cell
        // (10, 18): frames `frameY 0/18`, facing left (`frameX 0`).
        set_object_cell(&mut w, 10, 16, 15, 0, 0);
        set_object_cell(&mut w, 10, 17, 15, 0, 18);
        // A stone block next to the chair: a later break of it reaches the
        // chair's cells through `SquareTileFrame` (a placement next to an
        // intact chair does not pop it — its support still exists).
        assert!(place_tile(&mut w, 11, 17, 1));
        let kill = kill_tile_rng(&mut w, 11, 19, false).unwrap();
        assert_all_gone(&w, &[(10, 18), (11, 18), (10, 19), (11, 19)]);
        assert!(w.tile(10, 16).unwrap().active(), "chair top floats");
        assert!(w.tile(10, 17).unwrap().active(), "chair bottom floats");
        assert_eq!(kill.object_drops.len(), 1, "the chest only");
        assert_eq!(
            (
                kill.object_drops[0].tile_kind,
                kill.object_drops[0].x,
                kill.object_drops[0].y
            ),
            (21, 10, 18)
        );
        // The later break: the stone next to the chair — the chair's check
        // runs unguarded now, finds the support gone, and pops it.
        let kill = kill_tile_rng(&mut w, 11, 17, false).unwrap();
        assert_eq!(kill.kind, 1);
        assert_all_gone(&w, &[(10, 16), (10, 17)]);
        assert_eq!(
            kill.object_drops,
            vec![ObjectDrop { prefix: None,
                style: 0, tile_kind: 15,
                x: 10,
                y: 16,
                item: None
            }]
        );
    }

    #[test]
    fn test_DW_3_1_no_item_keeps_the_check_level_drop() {
        // B3-19 - `noItem` (`WorldGen.cs:64174-64177`) gates the hit cell's
        // `KillTile_DropItems` only; the `Check*`-level `Item.NewItem` drop
        // still fires (this bench's `Check2x1` record).
        let mut w = object_world();
        assert!(place_item_tile(&mut w, 10, 19, 18, 0, 1));
        let kill = kill_tile_rng(&mut w, 10, 19, true).unwrap();
        assert_eq!(kill.kind, 18);
        assert_all_gone(&w, &[(10, 19), (11, 19)]);
        assert_eq!(kill.object_drops.len(), 1, "the check-level bench drop");
        assert_eq!(kill.object_drops[0].tile_kind, 18);
        // The bench's hit cell sits in the furniture fall-through of
        // `KillTile_GetItemDrops` with `dropItem = 0` (`WorldGen.cs:66384-66726`,
        // `case 18` ends in a bare `break`), so the `noItem` gate
        // (`:64489-64492`) suppresses nothing here. The discriminatory fixture
        // is a felled tree: its per-cell `KillTile_GetItemDrops` rows DO exist,
        // so the hit cell's own record is gated while the cascade still runs.
        // The C# `noItem` covers ONLY this call's `KillTile_DropItems`
        // (`WorldGen.cs:64489-64492`); the `SquareTileFrame` tail's cascade
        // (`:64548`) reaches `CheckTree` (`:55124`), whose `KillTile(i, j)`
        // calls take the DEFAULT `noItem: false` (`:55197`/:55211/…), so the
        // four upper trunk cells still drop their wood. Cite: the 5-cell tree
        // loses 5 records with `noItem: false` and only the base's own with
        // `noItem: true`.
        let mut w = tree_world(2, 5);
        let quiet = kill_tile_rng(&mut w, 10, 19, true).expect("the quiet base dies");
        assert_eq!(
            quiet.tree_events.len(),
            4,
            "noItem suppresses only the hit cell's wood record (WorldGen.cs:64489-64492); \
             the CheckTree cascade's four nested KillTile calls are default noItem:false"
        );
        for dy in 0..5 {
            assert!(
                !w.tile(10, 19 - dy).unwrap().active(),
                "noItem still runs the cascade (dy {dy})"
            );
        }
        let mut w = tree_world(2, 5);
        let loud = kill_tile_rng(&mut w, 10, 19, false).expect("the loud base dies");
        assert_eq!(
            loud.tree_events.len(),
            5,
            "the same break with noItem false records the wood"
        );
    }

    #[test]
    fn test_DW_3_3_world_edge_skips_the_cascade_like_tile_frame() {
        // `TileFrame`'s guard (:82839): cells within 5 tiles of the edge are
        // never framed, so a synthetic bench straddling the guard line dies
        // only cell-wise when the surviving cell is outside the guard's
        // reach — and cascades normally one tile further in.
        let mut w = object_world();
        set_object_cell(&mut w, 5, 19, 18, 0, 0);
        set_object_cell(&mut w, 6, 19, 18, 18, 0);
        let kill = kill_tile_rng(&mut w, 6, 19, false).unwrap();
        assert_all_gone(&w, &[(6, 19)]);
        assert!(w.tile(5, 19).unwrap().active(), "guard skips x = 5");
        assert!(kill.object_drops.is_empty(), "no check ran");

        let mut w = object_world();
        set_object_cell(&mut w, 6, 19, 18, 0, 0);
        set_object_cell(&mut w, 7, 19, 18, 18, 0);
        let kill = kill_tile_rng(&mut w, 7, 19, false).unwrap();
        assert_all_gone(&w, &[(6, 19), (7, 19)]);
        assert_eq!(kill.object_drops.len(), 1);
    }

    #[test]
    fn test_DW_3_1_lone_object_cell_drops_nothing() {
        // Vanilla quirk kept 1:1: a lone chest cell (the rest of the object
        // already gone — synthetic state) is killed without a drop — no
        // sibling cell survives to run the check, and the per-cell drop
        // table is empty for object kinds (`WorldGen.cs:65748-66091`).
        let mut w = object_world();
        set_object_cell(&mut w, 10, 19, 21, 0, 0);
        let kill = kill_tile_rng(&mut w, 10, 19, false).unwrap();
        assert_eq!(kill.kind, 21);
        assert!(w.tile(10, 19).is_some_and(|t| !t.active()));
        assert!(kill.object_drops.is_empty());
    }

    #[test]
    fn legacy_tiles_keep_their_single_cell_break() {
        // A non-registry kind breaks as before: one cell, the legacy drop
        // position (the hit cell), no cascade records.
        let mut w = object_world();
        let kill = kill_tile_rng(&mut w, 10, 20, false).unwrap();
        assert_eq!(kill.kind, 1);
        assert!(!w.tile(10, 20).unwrap().active());
        assert!(
            w.tile(9, 20).unwrap().active(),
            "neighbouring floor untouched"
        );
        assert!(kill.object_drops.is_empty());
        // Inactive and out-of-world cells return None (:64147-64160).
        assert!(kill_tile_rng(&mut w, 10, 20, false).is_none());
        assert!(kill_tile_rng(&mut w, -1, 20, false).is_none());
        assert!(kill_tile_rng(&mut w, 10, 200, false).is_none());
    }

    #[test]
    fn platforms_count_as_support_and_their_death_still_pops_the_sitter() {
        // `CheckChest`'s support test passes on platforms
        // (`Main.tileSolid[19] = true`, `Main.cs:8179`, :57953-57958) and
        // `Check3x2`'s `SolidTileAllowBottomSlope` includes solidTop
        // (:70928, :49866-49869). Both objects survive a neighbour kill
        // on the platform row; breaking the platform under a column still
        // destroys the sitter (the support-inactive path).
        let mut w = object_world();
        for x in 9..=17 {
            set_object_cell(&mut w, x, 19, 19, 0, 0); // a platform row
        }
        // Chest (10..11, 17..18) and table (14..16, 17..18) with canonical
        // style-0 frames, standing on the platform.
        for (x, y, kind, fx_off) in [(10, 17, 21, 0), (14, 17, 14, 0)] {
            for dy in 0..2i32 {
                for dx in 0..kind_widths(kind) {
                    set_object_cell(
                        &mut w,
                        x + dx,
                        y + dy,
                        kind,
                        (fx_off + dx * 18) as i16,
                        (dy * 18) as i16,
                    );
                }
            }
        }
        // A neighbour kill on the platform row leaves both intact.
        let kill = kill_tile_rng(&mut w, 12, 19, false).unwrap();
        assert_eq!(kill.kind, 19);
        assert!(kill.object_drops.is_empty(), "both sitters supported");
        for x in 10..=11 {
            assert!(w.tile(x, 17).unwrap().active(), "chest {x}");
        }
        for x in 14..=16 {
            assert!(w.tile(x, 17).unwrap().active(), "table {x}");
        }
        // Killing the platform under the chest's left column pops the chest;
        // the table keeps its platform. The platform cell itself cannot be hit
        // directly under the chest (`CheckTileBreakability` :63028-63029
        // refuses: num == 2), so the support cell is cleared and the neighbour
        // platform break at (9, 19) frames the chest cell (10, 18) →
        // `CheckChest` sees the missing support and pops it.
        clear_cell(&mut w, 10, 19);
        let kill = kill_tile_rng(&mut w, 9, 19, false).unwrap();
        assert_all_gone(&w, &[(10, 17), (11, 17), (10, 18), (11, 18)]);
        assert_eq!(kill.object_drops.len(), 1);
        assert_eq!(kill.object_drops[0].tile_kind, 21);
        for x in 14..=16 {
            assert!(w.tile(x, 17).unwrap().active(), "table {x} survives");
        }
        // And the platform's death under a table column pops the table.
        let kill = kill_tile_rng(&mut w, 15, 19, false).unwrap();
        assert_all_gone(
            &w,
            &[(14, 17), (15, 17), (16, 17), (14, 18), (15, 18), (16, 18)],
        );
        assert_eq!(kill.object_drops.len(), 1);
        assert_eq!(kill.object_drops[0].tile_kind, 14);
    }

    /// The wooden def widths for the synthetic frames above.
    fn kind_widths(kind: u16) -> i32 {
        match kind {
            21 => 2,
            14 => 3,
            _ => 1,
        }
    }

    // ---- M1.4-TO-4 phase 2 (DW-2.1..2.5): the KillTile cascade arms --------

    /// Kills the active block at `(x, y)` — the neighbouring break whose
    /// `SquareTileFrame` pass frames the fixture object.
    fn trigger_at(w: &mut World, x: i32, y: i32) -> TileKill {
        kill_tile_rng(w, x, y, false).unwrap()
    }

    /// A herb of `kind`/`frame_x` at (10, 19) on a `soil` floor with a stone
    /// trigger block at (11, 19) — killing the block frames the herb's cell
    /// (its 3x3 covers x 10..=12). All three alch kinds carry the
    /// frame-important boot static (`Main.cs:7971-7973`) because the
    /// Fireblossom blink rewrites the kind under the cascade's re-frame.
    /// The soil row rests on a stone row at y = 21: the pot soils 78/380 are
    /// registry kinds whose `CheckOnTable1x1` (:43972-43978) kills an
    /// unsupported pot mid-cascade — taking the herb with it (:46436-46443)
    /// — so the "survives on its own soils" scenario needs the pots
    /// supported, as a planted pot always is. The row is inert for the plain
    /// soils (nothing frames or judges y = 21).
    fn herb_world(soil: u16, kind: u16, frame_x: i16) -> World {
        let mut w = soil_world(soil);
        set_object_cell(&mut w, 10, 19, kind, frame_x, 0);
        for alch in crate::tileobject::TILE_ALCH {
            w.frame_important[*alch as usize] = true;
        }
        set_active(&mut w, 11, 19, 1);
        for x in 0..40 {
            set_active(&mut w, x, 21, 1);
        }
        w
    }

    #[test]
    fn test_store_1_piggy_survives_on_a_table_and_dies_off_it() {
        // `Check2x1`'s case-29 arm (`WorldGen.cs:47486-47496`): both bottom
        // cells must hold an active table tile. A stone kill ABOVE the piggy
        // frames its cells (the cascade's 3x3 walk) without touching them.
        let piggy_world = |table: bool| -> World {
            let mut w = soil_world(2);
            if table {
                set_object_cell(&mut w, 10, 21, 14, 0, 0);
                set_object_cell(&mut w, 11, 21, 14, 18, 0);
                set_object_cell(&mut w, 12, 21, 14, 36, 0);
            }
            set_object_cell(&mut w, 10, 20, 29, 0, 0);
            set_object_cell(&mut w, 11, 20, 29, 18, 0);
            set_active(&mut w, 10, 19, 1); // the cascade trigger block
            w
        };
        // On the table: the pair survives the pass-through framing.
        let mut w = piggy_world(true);
        trigger_at(&mut w, 10, 19);
        let t = w.tile(10, 20).unwrap();
        assert!(t.active() && t.kind == 29, "the piggy sits on the table");
        // Off the table: the pass-through framing kills the pair through the
        // case-29 arm (the piggy drops item 87).
        let mut w = piggy_world(false);
        let kill = trigger_at(&mut w, 10, 19);
        assert!(
            !w.tile(10, 20).unwrap().active(),
            "no table below — the case-29 arm kills"
        );
        assert_eq!(
            kill.object_drops,
            vec![ObjectDrop { prefix: None,
                style: 0,
                tile_kind: 29,
                x: 10,
                y: 20,
                item: Some(87),
            }],
            "the piggy's exact check record (`WorldGen.cs:47695-47698`)"
        );
        assert!(
            kill.check_cues.contains(&(13, 1, 10, 20)),
            "the piggy Shatter at the framed cell: {:?}",
            kill.check_cues
        );
        // The direct hit kills through the piggy's own check.
        let mut w = piggy_world(true);
        let kill = kill_tile_rng(&mut w, 10, 20, false).unwrap();
        assert_eq!(kill.kind, 29);
        assert!(!w.tile(10, 20).unwrap().active(), "the direct hit kills");
    }

    #[test]
    fn test_DW_2_1_herb_dies_without_support() {
        // `CheckAlch` (:46436-46443): the soil below must be `nactive` —
        // breaking the soil block under the herb kills it through the cascade.
        // No check-level drop and no pot event: the herb's own
        // `KillTile_DropItems` row (`WorldGen.cs:66310-66334`) rides the nested
        // kill as a cell-kill record.
        let mut w = soil_world(2);
        set_object_cell(&mut w, 10, 19, 83, 0, 0);
        for alch in crate::tileobject::TILE_ALCH {
            w.frame_important[*alch as usize] = true;
        }
        let kill = kill_tile_rng(&mut w, 10, 20, false).unwrap();
        assert_eq!(kill.kind, 2, "the dirt block is the hit cell");
        assert!(!w.tile(10, 19).unwrap().active(), "the herb died");
        assert!(kill.object_drops.is_empty());
        assert!(kill.events.is_empty());
        assert!(
            kill.cell_kills
                .iter()
                .any(|c| c.kind == 83 && c.x == 10 && c.y == 19),
            "the herb's own drop rides the nested cell kill"
        );
        // A direct hit on the herb itself kills it alone.
        let mut w = soil_world(2);
        set_object_cell(&mut w, 10, 19, 84, 18, 0);
        for alch in crate::tileobject::TILE_ALCH {
            w.frame_important[*alch as usize] = true;
        }
        let kill = kill_tile_rng(&mut w, 10, 19, false).unwrap();
        assert_eq!(kill.kind, 84);
        assert!(!w.tile(10, 19).unwrap().active());
        assert!(kill.object_drops.is_empty());
    }

    #[test]
    fn test_DW_2_1_herb_soil_sets_by_variant() {
        // `CheckAlch`'s per-variant soil sets (:46448-46539) — the same
        // families `PlaceAlch` plants on (78/380 included everywhere): a
        // mature herb survives a passing cascade on its own soils and dies
        // off them (stone 1 is in no set).
        for (style, soils) in ALCH_SOIL_TABLE {
            let frame_x = (18 * style) as i16;
            for soil in soils {
                let mut w = herb_world(*soil, 83, frame_x);
                trigger_at(&mut w, 11, 19);
                let t = w.tile(10, 19).unwrap();
                assert!(
                    t.active() && t.kind == 83 && t.frame_x == frame_x,
                    "style {style} survives on soil {soil}"
                );
            }
            let mut w = herb_world(1, 83, frame_x);
            trigger_at(&mut w, 11, 19);
            assert!(
                !w.tile(10, 19).unwrap().active(),
                "style {style} dies on stone"
            );
        }
    }

    #[test]
    fn test_DW_2_1_herb_half_brick_kills_slope_survives() {
        // :46436-46443 — the support test is `nactive` + `halfBrick` only:
        // a half-brick soil kills the herb, a sloped one does not (no slope
        // test exists in `CheckAlch`).
        let mut w = herb_world(2, 83, 0);
        let soil = w.index(10, 20);
        w.tiles[soil].flags |= crate::tile::FLAG_HALF_BRICK;
        trigger_at(&mut w, 11, 19);
        assert!(!w.tile(10, 19).unwrap().active(), "half brick kills");

        let mut w = herb_world(2, 83, 0);
        let soil = w.index(10, 20);
        w.tiles[soil].set_slope(2);
        trigger_at(&mut w, 11, 19);
        let t = w.tile(10, 19).unwrap();
        assert!(t.active() && t.kind == 83, "a sloped soil passes");
    }

    #[test]
    fn test_DW_2_1_lava_kills_by_style() {
        // Every variant except 5 dies when the herb cell itself holds lava
        // (`liquid > 0 && lava()`, :46455-46458 and peers); the Fireblossom
        // (style 5) never does — its lava handling is the blink.
        for style in 0..=6i32 {
            let soil = ALCH_SOIL_TABLE[style as usize].1[0];
            let mut w = herb_world(soil, 83, (18 * style) as i16);
            set_liquid(&mut w, 10, 19, 100, true);
            trigger_at(&mut w, 11, 19);
            assert_eq!(
                w.tile(10, 19).unwrap().active(),
                style == 5,
                "style {style} in lava"
            );
        }
        // Water is not a `CheckAlch` death (the global `WaterCheck` path is
        // out of scope): a style-0 herb in water survives the framing.
        let mut w = herb_world(2, 83, 0);
        set_liquid(&mut w, 10, 19, 200, false);
        trigger_at(&mut w, 11, 19);
        assert!(w.tile(10, 19).unwrap().active(), "water does not kill");
    }

    #[test]
    fn test_DW_2_1_fireblossom_blinks_liquid_16_17() {
        // :46500-46527 — the style-5 lava branch: `liquid > 16` turns a
        // mature 83 into the blooming 84, `liquid <= 16` turns an 84 back;
        // no death either way and the frames stay (the stage is the type).
        // The boundary pair 16/17 plus the guard cases (82 never blinks, no
        // lava no blink).
        let cases: [(u16, u8, u16); 6] = [
            (83, 17, 84), // 83 above the boundary blooms
            (84, 16, 83), // 84 at/below it reverts
            (84, 17, 84), // 84 above stays blooming
            (83, 16, 83), // 83 at/below stays mature
            (82, 17, 82), // the immature herb never blinks
            (83, 0, 83),  // no lava: the branch is skipped
        ];
        for (kind, liquid, expected) in cases {
            let mut w = herb_world(57, kind, 90); // style 5, ash soil
            set_liquid(&mut w, 10, 19, liquid, true);
            trigger_at(&mut w, 11, 19);
            let t = w.tile(10, 19).unwrap();
            assert!(t.active(), "kind {kind} liquid {liquid} survives");
            assert_eq!(t.kind, expected, "kind {kind} liquid {liquid}");
            assert_eq!((t.frame_x, t.frame_y), (90, 0), "frames untouched");
        }
    }

    /// Audit-v2 k14-2 — `CheckAlch`'s Fireblossom blink rewrites the cell kind
    /// BEFORE the coordinate kill (`WorldGen.cs:46509-46543`), so the herb
    /// still dies: the kill list must read the LIVE cell kind, not the
    /// pre-blink copy (a fixed 83 -> 84 blink otherwise matched no cell and
    /// the herb survived).
    #[test]
    fn k14_a_blinked_fireblossom_still_dies() {
        for (kind, liquid, expected_kind) in [(83u16, 17u8, 84u16), (84, 16, 83)] {
            let mut w = object_world(); // stone floor at y = 20: not a soil
            set_object_cell(&mut w, 10, 19, kind, 90, 0); // style 5, lava
            for alch in crate::tileobject::TILE_ALCH {
                w.frame_important[*alch as usize] = true;
            }
            set_active(&mut w, 11, 19, 1);
            set_liquid(&mut w, 10, 19, liquid, true);
            let kill = trigger_at(&mut w, 11, 19);
            assert!(
                !w.tile(10, 19).is_some_and(|t| t.active()),
                "kind {kind} dies after the blink"
            );
            assert!(
                kill.cell_kills
                    .iter()
                    .any(|c| c.kind == expected_kind && c.x == 10 && c.y == 19),
                "the post-blink kind {expected_kind} rides the cell kill"
            );
        }
    }

    #[test]
    fn herb_frame_y_is_normalized_and_out_of_range_style_unchecked() {
        // :46444-46445 — `frameY = 0` unconditionally (a gated write in the port);
        // :46448-46540 — a variant outside 0-6 matches no switch case and the herb
        // is judged on the support alone (the seed fall-through's mirror).
        let mut w = herb_world(2, 83, 0);
        w.tile_mut(10, 19).unwrap().frame_y = 36;
        trigger_at(&mut w, 11, 19);
        let t = w.tile(10, 19).unwrap();
        assert!(t.active() && (t.frame_x, t.frame_y) == (0, 0), "normalized");

        let mut w = herb_world(1, 82, 162); // style 9 on stone
        trigger_at(&mut w, 11, 19);
        assert!(w.tile(10, 19).unwrap().active(), "no case: unchecked");
    }

    #[test]
    fn test_DW_2_1_herb_in_a_pot_dies_when_the_pot_cascade_kills() {
        // Neither `CheckOnTable1x1` (:43941-43984) nor `CheckAlch`
        // (:46425-46545) carries the `destroyObject` guard or wraps its
        // `KillTile` in the flag: breaking the floor under a potted herb
        // kills the pot through its own check, and the pot's plain `KillTile`
        // re-frames the herb cell, whose `CheckAlch` sees the vanished
        // support (78 is in every style's soil set, :46448-46539) and kills
        // it — the herb's drop roll (`KillTile_GetItemDrops` :66310-66334)
        // rides out of the nested kill as an event.
        let mut w = clay_pot_world();
        set_object_cell(&mut w, 10, 18, 83, 0, 0);
        let kill = kill_tile_rng(&mut w, 10, 20, false).unwrap();
        assert_eq!(kill.kind, 1, "the floor block is the hit cell");
        assert_all_gone(&w, &[(10, 19), (10, 18)]);
        // `CheckOnTable1x1` has no `Item.NewItem` (`WorldGen.cs:43941-43984`), so
        // the pot records no check-level drop; its own `KillTile_DropItems`
        // (78 -> 222) rides the nested cell kill. `CheckAlch` likewise drops the
        // herb once through the killed cell (`WorldGen.cs:66310-66334`), not a
        // separate `HerbEvent` (c0461/c0462).
        assert!(kill.object_drops.is_empty(), "no pot ObjectDrop");
        assert!(kill.herb_events.is_empty(), "no duplicate herb event");
        assert!(
            kill.cell_kills
                .iter()
                .any(|c| c.kind == 78 && c.x == 10 && c.y == 19),
            "the pot's own cell drop rides the nested kill"
        );
        assert!(
            kill.cell_kills
                .iter()
                .any(|c| c.kind == 83 && c.x == 10 && c.y == 18),
            "the herb's own cell drop rides the nested kill"
        );
    }

    /// The eight cells of the canonical style-0 sunflower at (10..11,
    /// 16..19) on a dirt floor.
    const SUNFLOWER_CELLS: [(i32, i32); 8] = [
        (10, 16),
        (11, 16),
        (10, 17),
        (11, 17),
        (10, 18),
        (11, 18),
        (10, 19),
        (11, 19),
    ];

    /// [`sunflower_world`] with the floor repainted to `soil` and the sheet
    /// column shifted to `style` (`frameX = dx*18 + style*36`).
    fn sunflower_world_with_soil(soil: u16, style: i32) -> World {
        let mut w = soil_world(soil);
        for dy in 0..4i32 {
            for dx in 0..2i32 {
                set_object_cell(
                    &mut w,
                    10 + dx,
                    16 + dy,
                    27,
                    (dx * 18 + style * 36) as i16,
                    (dy * 18) as i16,
                );
            }
        }
        w
    }

    fn sunflower_world() -> World {
        sunflower_world_with_soil(2, 0)
    }

    #[test]
    fn test_DW_2_2_sunflower_cascades_from_every_cell() {
        // `CheckSunflower` (:54270): any of the eight cells triggers
        // the full destruction and the sunflower item drops at the check's
        // trigger cell (:54332 — `Item.NewItem(…, 63)`), carried as
        // the record's `item`.
        for hit in SUNFLOWER_CELLS {
            let mut w = sunflower_world();
            let kill = kill_tile_rng(&mut w, hit.0, hit.1, false).unwrap();
            assert_eq!(kill.kind, 27);
            assert_all_gone(&w, &SUNFLOWER_CELLS);
            let (dx, dy) = expected_drop(&SUNFLOWER_CELLS, hit, 27);
            assert_eq!(
                kill.object_drops,
                vec![ObjectDrop { prefix: None,
                    style: 0, tile_kind: 27,
                    x: dx,
                    y: dy,
                    item: Some(63),
                }],
                "hit {hit:?}"
            );
            assert!(kill.events.is_empty());
        }
        // The yield is pinned once, not twice: the C# has no `case 27` in
        // `KillTile_GetItemDrops` (the empty case group, `WorldGen.cs:66384-66728`),
        // so the check's `Item.NewItem(…, 63)` (`:54332`) is the only 63. The
        // app's `registry::tile_drop(27)` = `Some(63)` must stay gated by the
        // generated `KILL_TILE_NO_CELL_DROP[27]` — this bit IS the pair witness.
        assert!(
            crate::tileobject::kill_tile_no_cell_drop(27),
            "27's per-cell drop stays suppressed: one 63 per sunflower"
        );
    }

    #[test]
    fn test_DW_2_2_sunflower_ground_set_and_solidtile() {
        // :54304-54315 — the ground must be `nactive`, in {2,477,492,109,60,
        // 633} AND `SolidTile`: dirt passes, stone (1) and the clay pot 78
        // are not in the sunflower set (unlike the herbs), a half brick
        // fails `SolidTile`. The frame column decode is style-agnostic
        // (`frameX / 18` mod 2 only) — the style-2 variant checks the same.
        let mut w = sunflower_world();
        set_active(&mut w, 9, 19, 1); // a stone block beside the stem
        kill_tile_rng(&mut w, 9, 19, false).unwrap();
        for x in [10, 11] {
            assert!(w.tile(x, 20).unwrap().active(), "dirt ground holds");
        }

        for soil in [1u16, 78] {
            let mut w = sunflower_world_with_soil(soil, 0);
            set_active(&mut w, 9, 19, 1);
            kill_tile_rng(&mut w, 9, 19, false).unwrap();
            for &(x, y) in &SUNFLOWER_CELLS {
                assert!(
                    !w.tile(x, y).unwrap().active(),
                    "soil {soil} refuses the sunflower at ({x}, {y})"
                );
            }
        }

        let mut w = sunflower_world();
        let soil = w.index(10, 20);
        w.tiles[soil].flags |= crate::tile::FLAG_HALF_BRICK;
        set_active(&mut w, 9, 19, 1);
        kill_tile_rng(&mut w, 9, 19, false).unwrap();
        for &(x, y) in &SUNFLOWER_CELLS {
            assert!(!w.tile(x, y).unwrap().active(), "half brick ground kills ({x}, {y})");
        }

        // The style-2 sheet column (frames 72/90) passes the same checks.
        let mut w = sunflower_world_with_soil(2, 2);
        set_active(&mut w, 9, 19, 1);
        kill_tile_rng(&mut w, 9, 19, false).unwrap();
        for (x, y) in SUNFLOWER_CELLS {
            assert!(w.tile(x, y).unwrap().active(), "({x}, {y})");
        }
    }

    #[test]
    fn test_DW_2_2_support_break_drops_63() {
        // Mining the ground under one stem column: the cascade reaches the
        // sunflower through `SquareTileFrame`, all eight cells die and the
        // item-63 record spawns (per-cell drops stay empty — 27 is in the
        // empty `KillTile_GetItemDrops` group, :66384-66726).
        let mut w = sunflower_world();
        let kill = kill_tile_rng(&mut w, 10, 20, false).unwrap();
        assert_eq!(kill.kind, 2, "the dirt block is the hit cell");
        assert_all_gone(&w, &SUNFLOWER_CELLS);
        assert_eq!(kill.object_drops.len(), 1);
        assert_eq!(
            (
                kill.object_drops[0].tile_kind,
                kill.object_drops[0].x,
                kill.object_drops[0].y,
                kill.object_drops[0].item
            ),
            (27, 10, 19, Some(63))
        );
    }

    /// A 2x2 pot of `style` at (10..11, 18..19) on the stone floor.
    fn pot_world(style: i32) -> World {
        let mut w = object_world();
        for dy in 0..2i32 {
            for dx in 0..2i32 {
                set_object_cell(
                    &mut w,
                    10 + dx,
                    18 + dy,
                    28,
                    (dx * 18) as i16,
                    (dy * 18 + style * 36) as i16,
                );
            }
        }
        w
    }

    /// The four cells of [`pot_world`].
    const POT_CELLS: [(i32, i32); 4] = [(10, 18), (11, 18), (10, 19), (11, 19)];

    #[test]
    fn test_DW_2_3_pot_cascades_from_every_cell() {
        // `CheckPot` (:57352): any of the four cells triggers the full
        // destruction; no item record exists for tile 28 (the loot runs
        // through the pot event, :57567-57569) — `object_drops` stays empty
        // and the event carries the check's trigger cell.
        for hit in POT_CELLS {
            let mut w = pot_world(0);
            let kill = kill_tile_rng(&mut w, hit.0, hit.1, false).unwrap();
            assert_eq!(kill.kind, 28);
            assert_all_gone(&w, &POT_CELLS);
            assert!(kill.object_drops.is_empty(), "no items for tile 28");
            let (tx, ty) = expected_trigger(&POT_CELLS, hit);
            assert_eq!(
                kill.events,
                vec![PotEvent {
                    style: 0,
                    x: tx,
                    y: ty,
                    x2: 10,
                    y2: 18,
                }],
                "hit {hit:?}"
            );
        }
    }

    #[test]
    fn test_DW_2_3_pot_style_decode_and_event() {
        // :57366-57373 — the style is the `frameY / 36` row (`num4`),
        // independent of the `frameX` sheet column. A support break yields
        // the same event.
        for style in [0i32, 8, 20] {
            let mut w = pot_world(style);
            let kill = kill_tile_rng(&mut w, 10, 20, false).unwrap();
            assert_eq!(kill.kind, 1);
            assert_all_gone(&w, &POT_CELLS);
            assert_eq!(
                kill.events,
                vec![PotEvent {
                    style,
                    x: 10,
                    y: 19,
                    x2: 10,
                    y2: 18,
                }],
                "style {style}"
            );
        }
    }

    #[test]
    fn test_DW_2_3_pot_break_sound_by_style() {
        // :57412-57423 — styles 7-9 break with sound 6, 16-24 with 4,
        // everything else (including 100) with 13.
        for (style, sound) in [
            (0i32, 13u16),
            (6, 13),
            (7, 6),
            (9, 6),
            (10, 13),
            (15, 13),
            (16, 4),
            (24, 4),
            (25, 13),
            (100, 13),
        ] {
            assert_eq!(pot_break_sound(style), sound, "style {style}");
        }
    }

    #[test]
    fn s1_e_21c_kill_tile_sound_table() {
        // `WorldGen.KillTile_PlaySounds` (`WorldGen.cs:67064-67212`) — the
        // head arms, the switch arms, the default and the shatter tail.
        let s = |kind: u16, fx: i16, fail: bool| {
            let mut rng = UnifiedRandom::new(0);
            kill_tile_sound_with_rng(kind, fx, fail, &mut rng)
        };
        // :67071-67074 — the Item27 family (a real break keeps the tail off).
        assert_eq!(s(127, 0, false).primary, Some((2, 27)));
        assert_eq!(s(623, 0, false).primary, Some((2, 27)));
        // :67075-67085 — 147/224 roll one `genRand.Next(2)` (c3001 covers it).
        for kind in [147u16, 224] {
            let mut rng = UnifiedRandom::new(0);
            let mut probe = rng.clone();
            let want = if probe.next_max(2) == 0 { (2, 48) } else { (2, 49) };
            assert_eq!(
                kill_tile_sound_with_rng(kind, 0, false, &mut rng).primary,
                Some(want),
                "kind {kind}"
            );
        }
        // :67086-67089 / :67090-67093
        assert_eq!(s(161, 0, false).primary, Some((2, 50)));
        assert_eq!(s(736, 0, false).primary, Some((2, 50)));
        assert_eq!(s(518, 0, false).primary, Some((6, 1)));
        assert_eq!(s(636, 0, false).primary, Some((6, 1)));
        // :67094-67101 — the two frame-gated grass arms.
        assert_eq!(s(530, 269, false).primary, Some((6, 1)));
        assert_eq!(s(530, 270, false).primary, Some((0, 1)));
        // :67098 — `frameX % 6 < 270` is always true (the C# quirk), so 705
        // is grass at every frame.
        assert_eq!(s(705, 0, false).primary, Some((6, 1)));
        assert_eq!(s(705, 276, false).primary, Some((6, 1)));
        // :67106-67115 — the switch's grass arms.
        for kind in [3u16, 110, 254, 24] {
            assert_eq!(s(kind, 0, false).primary, Some((6, 1)), "kind {kind}");
        }
        // :67116-67121 — `Main.tileAlch` (82/83/84) + the hair/herb list.
        for kind in [82u16, 83, 84, 384, 227, 32] {
            assert_eq!(s(kind, 0, false).primary, Some((6, 1)), "kind {kind}");
        }
        // :67122-67126 — the mummy's killed style 11.
        assert_eq!(s(485, 0, false).primary, Some((4, 11)));
        // :67132-67136
        assert_eq!(s(481, 0, false).primary, Some((2, 127)));
        // :67137-67141 — the dirt/stone list → Tink.
        assert_eq!(s(1, 0, false).primary, Some((21, 1)));
        assert_eq!(s(750, 0, false).primary, Some((21, 1)));
        // :67142-67146 / :67147-67151 / :67152-67160
        assert_eq!(s(666, 0, false).primary, Some((2, 177)));
        assert_eq!(s(739, 0, false).primary, Some((3, 25)));
        assert_eq!(s(231, 0, false).primary, Some((4, 1)));
        assert_eq!(s(231, 0, false).extra, Some((2, 173)));
        assert_eq!(s(195, 0, false).extra, None);
        // :67161-67165 — the frame-gated altar arm.
        assert_eq!(s(26, 54, false).primary, Some((4, 1)));
        assert_eq!(s(26, 53, false).primary, Some((0, 1)));
        // :67166-67176
        assert_eq!(s(314, 0, false).primary, Some((2, 52)));
        assert_eq!(s(331, 0, false).primary, Some((18, 1)));
        // :67177-67188 — the default: the glass family only on a real break.
        assert_eq!(s(162, 0, false).primary, Some((2, 27)));
        assert_eq!(s(162, 0, true).primary, Some((0, 1)));
        assert_eq!(s(165, 0, false).primary, Some((2, 27)));
        assert_eq!(s(165, 54, false).primary, Some((0, 1)));
        assert_eq!(s(138, 0, false).primary, None, "138 breaks silently");
        assert_eq!(s(30, 0, false).primary, Some((0, 1)));
        // :67191-67211 — the shatter tail rides on `!fail` only.
        assert_eq!(s(13, 0, false).primary, Some((0, 1)));
        assert_eq!(s(13, 0, false).shatter, Some((13, 1)));
        assert_eq!(s(13, 0, true).shatter, None);
        for kind in [54u16, 326, 748] {
            assert_eq!(s(kind, 0, false).shatter, Some((13, 1)), "kind {kind}");
        }
        assert_eq!(s(21, 0, false).shatter, None);
    }

    #[test]
    fn c3001_kill_tile_sound_with_rng_rolls_147_224() {
        // `WorldGen.KillTile_PlaySounds` (`WorldGen.cs:67075-67085`):
        // `if (genRand.Next(2) == 0) PlaySound(SoundID.Item48) else
        // PlaySound(SoundID.Item49)` — one draw on `Main.rand` (= `genRand`,
        // `WorldGen.cs:4349`), before the `fail` gate applies to anything.
        for kind in [147u16, 224] {
            let mut seen = [false; 2];
            for seed in 0..64 {
                let mut rolled = UnifiedRandom::new(seed);
                let mut probe = rolled.clone();
                let want = if probe.next_max(2) == 0 {
                    (2, 48)
                } else {
                    (2, 49)
                };
                let sounds = kill_tile_sound_with_rng(kind, 0, false, &mut rolled);
                assert_eq!(sounds.primary, Some(want), "kind {kind} seed {seed}");
                // Exactly ONE draw: the streams stay in lockstep afterwards.
                assert_eq!(rolled.next(), probe.next(), "kind {kind} seed {seed}");
                let idx = if want.1 == 49 { 1 } else { 0 };
                seen[idx] = true;
            }
            assert!(seen[0] && seen[1], "both Item48/Item49 outcomes covered");
            // `fail: true` (the mining failure tick) still rolls the arm.
            let mut rolled = UnifiedRandom::new(3);
            let mut probe = rolled.clone();
            let want = if probe.next_max(2) == 0 { (2, 48) } else { (2, 49) };
            let sounds = kill_tile_sound_with_rng(kind, 0, true, &mut rolled);
            assert_eq!(sounds.primary, Some(want), "kind {kind} fail");
            assert_eq!(rolled.next(), probe.next(), "kind {kind} fail draw count");
        }
        // Every other kind matches the cue table and never touches `rng`.
        for kind in [127u16, 623, 161, 518, 530, 13, 1, 138, 231] {
            let mut rolled = UnifiedRandom::new(7);
            let mut untouched = UnifiedRandom::new(7);
            let sounds = kill_tile_sound_with_rng(kind, 0, false, &mut rolled);
            let mut twin = UnifiedRandom::new(7);
            let expected = kill_tile_sound_with_rng(kind, 0, false, &mut twin);
            assert_eq!(sounds, expected, "kind {kind}");
            assert_eq!(rolled.next(), untouched.next(), "kind {kind}: no draw");
        }
    }

    #[test]
    fn test_DW_2_3_pot_ground_solid_tile2() {
        // :57402-57405 — the ground is `SolidTile2` (:71253-71269): solid
        // and slopeless and not actuated — a platform row passes
        // (`Main.tileSolid[19] = true`, `Main.cs:8179`), a half brick or an
        // actuated floor fails.
        let mut w = pot_world(0);
        for x in 10..=11 {
            set_object_cell(&mut w, x, 20, 19, 0, 0); // platforms under both
        }
        set_active(&mut w, 9, 19, 1);
        kill_tile_rng(&mut w, 9, 19, false).unwrap();
        for (x, y) in POT_CELLS {
            assert!(w.tile(x, y).unwrap().active(), "({x}, {y}) on platforms");
        }

        let mut w = pot_world(0);
        let soil = w.index(10, 20);
        w.tiles[soil].flags |= crate::tile::FLAG_HALF_BRICK;
        set_active(&mut w, 9, 19, 1);
        kill_tile_rng(&mut w, 9, 19, false).unwrap();
        assert!(!w.tile(10, 19).unwrap().active(), "half brick ground kills");

        let mut w = pot_world(0);
        let floor = w.index(10, 20);
        w.tiles[floor].flags |= crate::tile::FLAG_INACTIVE;
        set_active(&mut w, 9, 19, 1);
        kill_tile_rng(&mut w, 9, 19, false).unwrap();
        assert!(!w.tile(10, 19).unwrap().active(), "actuated ground kills");
    }

    #[test]
    fn test_DW_2_3_no_gore_items_spawn() {
        // The Gore-shard block (:57434-57510) IS ported in
        // `world_gore_b::pot_break_gores` — a broken pot spawns no item here
        // (the gore rides that resolver) and only the loot event leaves.
        for style in [0i32, 25, 31] {
            let mut w = pot_world(style);
            let kill = kill_tile_rng(&mut w, 10, 20, false).unwrap();
            assert_all_gone(&w, &POT_CELLS);
            assert!(kill.object_drops.is_empty(), "style {style}");
            assert_eq!(
                kill.events,
                vec![PotEvent { style, x: 10, y: 19, x2: 10, y2: 18 }],
                "style {style}: the pot event carries the framed cell"
            );
        }
    }

    /// A 1x1 pile of `style` (`frameX = style * 18`, `frameY = 0`) at
    /// (10, 19) on a `soil` floor with a stone trigger block beside it.
    fn pile_1x1_world(soil: u16, style: i32) -> World {
        let mut w = soil_world(soil);
        set_object_cell(&mut w, 10, 19, 185, (style * 18) as i16, 0);
        set_active(&mut w, 11, 19, 1);
        w
    }

    #[test]
    fn test_DW_2_4_pile_1x1_ground_rules() {
        // `CheckPile` (:47335): `SolidTileAllowBottomSlope` below the
        // cell (:47358-47361), then the style's ground family
        // (:47375-47429) — 36-47 snow/ice (162/224 included), 54-59 and
        // 73-76 sand; the other styles judge nothing.
        for (style, soil) in [(36i32, 147u16), (47, 161), (54, 53), (59, 53), (73, 53)] {
            let mut w = pile_1x1_world(soil, style);
            trigger_at(&mut w, 11, 19);
            assert!(
                w.tile(10, 19).unwrap().active(),
                "style {style} on soil {soil}"
            );
        }
        // Off-family grounds kill.
        for (style, soil) in [(36i32, 2u16), (47, 2), (54, 2), (76, 2)] {
            let mut w = pile_1x1_world(soil, style);
            trigger_at(&mut w, 11, 19);
            assert!(
                !w.tile(10, 19).unwrap().active(),
                "style {style} dies on dirt"
            );
        }
        // Styles outside the judged ranges are free.
        for style in [0i32, 35, 48, 60, 72, 77] {
            let mut w = pile_1x1_world(2, style);
            trigger_at(&mut w, 11, 19);
            assert!(
                w.tile(10, 19).unwrap().active(),
                "style {style} is unjudged"
            );
        }
        // A dead support kills regardless of style (:47358-47361).
        let mut w = pile_1x1_world(2, 0);
        let kill = kill_tile_rng(&mut w, 10, 20, false).unwrap();
        assert_eq!(kill.kind, 2);
        assert!(!w.tile(10, 19).unwrap().active(), "lost support kills");
        assert!(kill.object_drops.is_empty(), "no items for tile 185");
        assert!(kill.events.is_empty());
    }

    /// A 2x1 pile of `style` (`frameY = 18`, `frameX = style*36 + dx*18`)
    /// at (10..11, 19) on a `soil` floor, with a stone trigger block at
    /// (12, 19).
    fn pile_2x1_world(soil: u16, style: i32) -> World {
        let mut w = soil_world(soil);
        set_object_cell(&mut w, 10, 19, 185, (style * 36) as i16, 18);
        set_object_cell(&mut w, 11, 19, 185, (style * 36 + 18) as i16, 18);
        set_active(&mut w, 12, 19, 1);
        w
    }

    #[test]
    fn test_DW_2_4_pile_2x1_support_and_styles() {
        // The `Check2x1` type-185 arm (:47508-47559): both columns need
        // `SolidTileAllowBottomSlope` and no Boulder, then the `frameX / 36`
        // style's family — 25-30 snow/ice, 41-46 and 62-64 sand
        // (`:47550-47552` names 62, 63 and 64 in the sand arm). Unjudged
        // styles stand anywhere. 64 is NOT one of them (its row is in the
        // sand table below).
        for style in [0i32, 24, 31, 40, 47, 61, 65] {
            let mut w = pile_2x1_world(2, style);
            trigger_at(&mut w, 12, 19);
            for x in [10, 11] {
                assert!(w.tile(x, 19).unwrap().active(), "style {style}");
            }
        }
        // Snow styles on snow hold, on dirt die; sand styles mirror.
        for (style, good, bad) in [
            (25i32, 147u16, 2u16),
            (30, 147, 2),
            (41, 53, 2),
            (46, 53, 2),
            (62, 53, 2),
            (64, 53, 2),
        ] {
            let mut w = pile_2x1_world(good, style);
            trigger_at(&mut w, 12, 19);
            assert!(w.tile(10, 19).unwrap().active(), "style {style} on {good}");
            let mut w = pile_2x1_world(bad, style);
            trigger_at(&mut w, 12, 19);
            assert!(!w.tile(10, 19).unwrap().active(), "style {style} on {bad}");
        }
        // A Boulder under one column refuses the support (:47518-47524).
        let mut w = pile_2x1_world(2, 0);
        set_active(&mut w, 11, 20, 138);
        trigger_at(&mut w, 12, 19);
        assert!(!w.tile(10, 19).unwrap().active(), "boulder refuses");
        // A lost support column kills; no items for tile 185 (the coin-pile
        // rolls are phase-3 RNG).
        let mut w = pile_2x1_world(2, 0);
        let kill = kill_tile_rng(&mut w, 10, 20, false).unwrap();
        assert_eq!(kill.kind, 2);
        assert!(!w.tile(10, 19).unwrap().active());
        assert!(!w.tile(11, 19).unwrap().active());
        assert!(kill.object_drops.is_empty());
        assert!(kill.events.is_empty());
    }

    #[test]
    fn test_DW_2_4_pile_2x1_grass_cover_conversion() {
        // :47508-47514 — the grass-covered variants (`frameX` 1368-1458)
        // revert (`frameX -= 1368`) when neither ground cell is grass
        // (2/477/492; Dirt 0 reverts too, see the Dirt-0 case below), BEFORE
        // the style is re-judged. The reverted style index is `frameX / 36`:
        // over stone 38 converts to 0 and 39 to 1 — neither is judged by the
        // `switch (num5)` (:47531-47558), so the converted pile survives with
        // bare frames; over Grass (2) no conversion happens and the covered
        // pile keeps its frames.
        let mut w = pile_2x1_world(1, 38); // frameX 1368 over stone
        trigger_at(&mut w, 12, 19);
        assert!(w.tile(10, 19).unwrap().active(), "converted pile survives");
        assert_eq!(w.tile(10, 19).unwrap().frame_x, 0, "reverted to bare");
        assert_eq!(w.tile(11, 19).unwrap().frame_x, 18);

        let mut w = pile_2x1_world(2, 38); // over Grass (2): no conversion
        trigger_at(&mut w, 12, 19);
        assert!(w.tile(10, 19).unwrap().active());
        assert_eq!(w.tile(10, 19).unwrap().frame_x, 1368, "frames kept");

        let mut w = pile_2x1_world(1, 39); // 1404 → 36 → num5 = 1 (unjudged)
        trigger_at(&mut w, 12, 19);
        assert!(w.tile(10, 19).unwrap().active(), "converted style 1 passes");
        assert_eq!(w.tile(10, 19).unwrap().frame_x, 36);

        // `TileID.Dirt` is 0 and `TileID.Grass` is 2 (`ID/TileID.cs:437`/
        // `:441`): the gate excludes only grass 2/477/492, so real Dirt 0
        // reverts/converts like stone.
        let mut w = pile_2x1_world(0, 38); // frameX 1368 over Dirt 0
        trigger_at(&mut w, 12, 19);
        assert!(w.tile(10, 19).unwrap().active(), "Dirt 0 converts and survives");
        assert_eq!(w.tile(10, 19).unwrap().frame_x, 0, "reverted over Dirt 0");
    }

    /// A 3x2 pile of `kind`/`style` at (10..12, 18..19) on a `soil` floor,
    /// with a stone trigger block at (13, 19).
    fn pile_3x2_world(kind: u16, soil: u16, style: i32) -> World {
        let mut w = soil_world(soil);
        for dy in 0..2i32 {
            for dx in 0..3i32 {
                set_object_cell(
                    &mut w,
                    10 + dx,
                    18 + dy,
                    kind,
                    (dx * 18 + style * 54) as i16,
                    (dy * 18) as i16,
                );
            }
        }
        set_active(&mut w, 13, 19, 1);
        // Both pile kinds are boot-static frame-important (`Main.cs:7702`/
        // `7703`) — the 187→186 conversion rewrites the kind under the
        // cascade's re-frame, so both bits must be set.
        w.frame_important[186] = true;
        w.frame_important[187] = true;
        w
    }

    #[test]
    fn test_DW_2_4_pile_3x2_support_and_styles() {
        // `Check3x2`'s 186/187 arms (:49772-49865; Check3x2 at :49678):
        // `SolidTileAllowBottomSlope`
        // plus no Boulder per column, then the style's ground family — 186:
        // 26-31 snow/ice, 32-34 mud/70; 187: 0-5 mud/60/226, 6-8 ash,
        // 29-34 sand. Unjudged styles stand on any solid ground.
        for (kind, style, soil) in [
            (186u16, 0i32, 1u16),
            (186, 26, 147),
            (186, 31, 147),
            (186, 32, 59),
            (186, 34, 59),
            (186, 25, 1),
            (187, 0, 59),
            (187, 5, 59),
            (187, 6, 57),
            (187, 8, 57),
            (187, 29, 53),
            (187, 34, 53),
            (187, 9, 1),
            (187, 35, 1),
        ] {
            let mut w = pile_3x2_world(kind, soil, style);
            trigger_at(&mut w, 13, 19);
            for x in 10..=12 {
                assert!(
                    w.tile(x, 18).unwrap().active(),
                    "kind {kind} style {style} on {soil}"
                );
            }
        }
        for (kind, style, soil) in [(186u16, 26i32, 2u16), (187, 0, 2), (187, 29, 2)] {
            let mut w = pile_3x2_world(kind, soil, style);
            trigger_at(&mut w, 13, 19);
            for x in 10..=12 {
                assert!(
                    !w.tile(x, 18).unwrap().active(),
                    "kind {kind} style {style} dies on {soil}"
                );
            }
        }
        // A Boulder under one column refuses the whole pile. The 187 style-0
        // pile needs mud 59 (its 0-5 arm rejects stone, `:49840-49843`), so
        // stone soil would kill it even without the Boulder.
        for (kind, soil) in [(186u16, 1u16), (187, 59)] {
            let mut w = pile_3x2_world(kind, soil, 0);
            set_active(&mut w, 11, 20, 138);
            trigger_at(&mut w, 13, 19);
            for x in 10..=12 {
                assert!(
                    !w.tile(x, 18).unwrap().active(),
                    "kind {kind} over a boulder dies"
                );
            }
        }
        // Control: the same piles survive the pass-through framing without
        // the Boulder (the refusal is boulder-only, `:49779-49783`/`:49822-49826`).
        for (kind, soil) in [(186u16, 1u16), (187, 59)] {
            let mut w = pile_3x2_world(kind, soil, 0);
            trigger_at(&mut w, 13, 19);
            for x in 10..=12 {
                assert!(
                    w.tile(x, 18).unwrap().active(),
                    "kind {kind} on {soil} survives without a boulder"
                );
            }
        }
        // A broken support column kills (:49772-49777 arm); no items for
        // the piles (the empty case group, :66449-66451).
        let mut w = pile_3x2_world(186, 1, 0);
        let kill = kill_tile_rng(&mut w, 10, 20, false).unwrap();
        assert_eq!(kill.kind, 1);
        for x in 10..=12 {
            for y in 18..=19 {
                assert!(!w.tile(x, y).unwrap().active());
            }
        }
        assert!(kill.object_drops.is_empty());
        assert!(kill.events.is_empty());
        // A dead (inactive) support cell under one column breaks the pile.
        let mut w = pile_3x2_world(186, 1, 0);
        let floor = w.index(10, 20);
        w.tiles[floor].flags &= !FLAG_ACTIVE;
        trigger_at(&mut w, 13, 19);
        for x in 10..=12 {
            for y in 18..=19 {
                assert!(
                    !w.tile(x, y).unwrap().active(),
                    "kind 186 with a dead support dies ({x}, {y})"
                );
            }
        }
    }

    #[test]
    fn test_DW_2_4_187_converts_to_186_frames() {
        // :49871-49885 — an 187 whose origin `frameX` is 756..=900 (the
        // snowy styles 14-16; canonical origins are 756/810/864, the 900
        // range end is only reachable on degenerate frames) over non-grass
        // ground (Dirt 0 included) converts in place: every cell becomes a 186 with
        // `frameX -= 378` and the pile survives — even with a broken cell,
        // where the kill loop's kind filter then matches nothing.
        for style in [14i32, 15, 16] {
            let mut w = pile_3x2_world(187, 1, style);
            trigger_at(&mut w, 13, 19);
            for dy in 0..2i32 {
                for dx in 0..3i32 {
                    let t = w.tile(10 + dx, 18 + dy).unwrap();
                    assert!(t.active() && t.kind == 186, "style {style}");
                    assert_eq!(t.frame_x, (dx * 18 + (style - 7) * 54) as i16);
                    assert_eq!(t.frame_y, (dy * 18) as i16, "frameY untouched");
                }
            }
        }
        // Style 13 (origin 702) is below the range: no conversion.
        let mut w = pile_3x2_world(187, 1, 13);
        trigger_at(&mut w, 13, 19);
        let t = w.tile(10, 18).unwrap();
        assert!(
            t.active() && t.kind == 187,
            "below the range: no conversion"
        );
        assert_eq!(t.frame_x, 702);
        // Over GRASS (2) the conversion refuses; style 14 has no ground case,
        // so the pile also survives as an 187.
        let mut w = pile_3x2_world(187, 2, 14);
        trigger_at(&mut w, 13, 19);
        let t = w.tile(10, 18).unwrap();
        assert!(t.active() && t.kind == 187 && t.frame_x == 756);
        // Audit-v2 kt3-2 — `TileID.Dirt` is 0 and `TileID.Grass` is 2
        // (`ID/TileID.cs:437`/`:441`): the gate excludes grass 2/477/492 but
        // CONVERTS on real Dirt 0 (the branch the old "dirt (2)" fixtures
        // never reached).
        let mut w = pile_3x2_world(187, 0, 14);
        trigger_at(&mut w, 13, 19);
        for dy in 0..2i32 {
            for dx in 0..3i32 {
                let t = w.tile(10 + dx, 18 + dy).unwrap();
                assert!(t.active() && t.kind == 186, "dirt 0 converts ({dx}, {dy})");
                assert_eq!(t.frame_x, (dx * 18 + 378) as i16, "frameX -= 378");
            }
        }
        // A broken cell with the conversion: the rewrite still runs (the
        // cells become 186, so this check's own kind-filtered kill loop
        // matches nothing), but the hole keeps the object broken — the next
        // framing visit re-checks the pile as a 186 and takes the
        // survivors. Nothing drops either way (the piles' case group is
        // empty).
        let mut w = pile_3x2_world(187, 1, 14);
        let gone = w.index(11, 19);
        w.tiles[gone] = Tile::default();
        let kill = trigger_at(&mut w, 13, 19);
        for (x, y) in [
            (10i32, 18i32),
            (11, 18),
            (12, 18),
            (10, 19),
            (11, 19),
            (12, 19),
        ] {
            assert!(!w.tile(x, y).unwrap().active(), "({x}, {y}) gone");
        }
        assert!(kill.object_drops.is_empty());
    }

    #[test]
    fn test_DW_2_5_pile_on_boulder_refuses_support() {
        // `InvalidTileForPilesOrSpeleothems` (:39414): an active
        // Boulder under any column sets the plan even with every other
        // support intact — the pile dies while the Boulder and the
        // neighbouring ground survive (the kill region never includes
        // supports). The boulder is a complete 2x2 body on a solid floor so
        // the Check3x2 tail ring's `TileFrame` -> `Check2x2`
        // (`WorldGen.cs:48865-49038`) finds it intact and leaves it standing;
        // an incomplete lone 138 cell would be destroyed by that ring.
        for kind in [186u16, 187] {
            let mut w = pile_3x2_world(kind, 1, 0);
            for dx in 0..2 {
                for dy in 0..2 {
                    set_object_cell(
                        &mut w,
                        11 + dx,
                        20 + dy,
                        138,
                        (dx * 18) as i16,
                        (dy * 18) as i16,
                    );
                }
            }
            // `Check2x2`'s boulder floor (`WorldGen.cs:48945`): solid under
            // the body.
            set_active(&mut w, 11, 22, 1);
            set_active(&mut w, 12, 22, 1);
            let kill = kill_tile_rng(&mut w, 13, 19, false).unwrap();
            for x in 10..=12 {
                for y in 18..=19 {
                    assert!(!w.tile(x, y).unwrap().active(), "kind {kind}");
                }
            }
            let boulder = w.tile(11, 20).unwrap();
            assert!(boulder.active() && boulder.kind == 138, "boulder stays");
            assert!(w.tile(10, 20).unwrap().active(), "stone stays");
            assert!(kill.object_drops.is_empty());
        }
    }

    #[test]
    fn test_DW_2_5_intact_pile_survives_passing_cascade() {
        // A fully supported pile survives a cascade that merely passes by
        // (a neighbouring block breaks): the check runs and finds nothing.
        let mut w = pile_3x2_world(186, 1, 1);
        let kill = kill_tile_rng(&mut w, 13, 19, false).unwrap();
        assert_eq!(kill.kind, 1);
        for x in 10..=12 {
            for y in 18..=19 {
                let t = w.tile(x, y).unwrap();
                assert!(t.active() && t.kind == 186, "({x}, {y}) survives");
                assert_eq!(
                    t.frame_x,
                    ((x - 10) * 18 + 54) as i16,
                    "the style-1 frames are kept, not re-derived"
                );
            }
        }
        assert!(kill.object_drops.is_empty());
        assert!(kill.events.is_empty());
    }

    #[test]
    fn test_DW_2_5_conversion_spares_neighbours() {
        // The 187→186 rewrite touches exactly the converting pile's six
        // cells: an adjacent 186 keeps its kind and frames through the same
        // cascade (the trigger block sits between the two piles).
        let mut w = pile_3x2_world(187, 1, 14);
        for dy in 0..2i32 {
            for dx in 0..3i32 {
                set_object_cell(
                    &mut w,
                    14 + dx,
                    18 + dy,
                    186,
                    (dx * 18) as i16,
                    (dy * 18) as i16,
                );
            }
        }
        trigger_at(&mut w, 13, 19);
        for dy in 0..2i32 {
            for dx in 0..3i32 {
                let t = w.tile(10 + dx, 18 + dy).unwrap();
                assert!(t.active() && t.kind == 186, "converted pile");
                assert_eq!(t.frame_x, (dx * 18 + 378) as i16);
                let n = w.tile(14 + dx, 18 + dy).unwrap();
                assert!(n.active() && n.kind == 186, "neighbour intact");
                assert_eq!(n.frame_x, (dx * 18) as i16, "neighbour frames kept");
            }
        }
    }

    #[test]
    fn style_25_table_spans_a_single_row() {
        // `Check3x2`'s `flag2` (:49704-49707): table style 25 is a 3x1 —
        // the support row is `oy + 1` and the cell region one row.
        let mut w = object_world();
        for dx in 0..3i32 {
            set_object_cell(&mut w, 10 + dx, 18, 14, (dx * 18 + 25 * 54) as i16, 0);
            set_active(&mut w, 10 + dx, 19, 1); // its own support row
        }
        set_active(&mut w, 9, 18, 1);
        kill_tile_rng(&mut w, 9, 18, false).unwrap();
        for dx in 0..3i32 {
            assert!(
                w.tile(10 + dx, 18).unwrap().active(),
                "style-25 table supported"
            );
        }
        // Breaking its support row still kills it.
        let kill = kill_tile_rng(&mut w, 11, 19, false).unwrap();
        assert_eq!(kill.kind, 1);
        for dx in 0..3i32 {
            assert!(!w.tile(10 + dx, 18).unwrap().active());
        }
        assert_eq!(kill.object_drops.len(), 1);
        assert_eq!(kill.object_drops[0].tile_kind, 14);
    }

    // ---- DW-2.6: the clay pot (78) — CheckOnTable1x1 -----------------------

    /// A 1x1 clay pot at (10, 19) on the stone floor — frames (0, 0), the
    /// single-cell origin (the arm reads no frames).
    fn clay_pot_world() -> World {
        let mut w = object_world();
        set_object_cell(&mut w, 10, 19, 78, 0, 0);
        w
    }

    /// Sets a trigger stone at (9, 19) and kills it: the break's
    /// `SquareTileFrame` pass frames the pot's cell (its 3x3 covers
    /// x 8..=10, y 18..=20) without touching the configured support row at
    /// (10, 20).
    fn pot_trigger(w: &mut World) {
        set_active(w, 9, 19, 1);
        trigger_at(w, 9, 19);
    }

    #[test]
    fn test_DW_2_6_pot_support_break_kills() {
        // `CheckOnTable1x1` (`WorldGen.cs:43941-43984`): mining the block
        // under the pot leaves air below — no slope, no half brick, no table
        // anchor and `SolidTileAllowBottomSlope` false (:43972-43978) — the
        // pot dies. The drop record is per-cell (`KillTile_GetItemDrops`
        // case 78 → 222, :65342-65344; resolved through `registry::tile_drop`
        // in phase 3, so `item` is `None`).
        let mut w = clay_pot_world();
        let kill = trigger_at(&mut w, 10, 20);
        assert_eq!(kill.kind, 1, "the floor block is the hit cell");
        assert_all_gone(&w, &[(10, 19)]);
        // `CheckOnTable1x1` has no `Item.NewItem` (`WorldGen.cs:43941-43984`);
        // the pot's 78 -> 222 drop rides its own nested `KillTile_DropItems`
        // (`WorldGen.cs:65342-65344`) as a cell kill, not an ObjectDrop (c0461).
        assert!(kill.object_drops.is_empty(), "no check-level pot drop");
        assert!(
            kill.cell_kills
                .iter()
                .any(|c| c.kind == 78 && c.x == 10 && c.y == 19),
            "the pot's own cell drop rides the nested kill"
        );
    }

    #[test]
    fn test_DW_2_6_pot_survives_on_plain_solid_ground() {
        // :43972-43978 — the pot stands on ANY `SolidTileAllowBottomSlope`
        // below (the stone floor): a cascade pass over a neighbouring cell
        // leaves it standing.
        let mut w = clay_pot_world();
        trigger_at(&mut w, 9, 20);
        assert!(
            w.tile(10, 19).unwrap().active(),
            "pot survives on solid ground"
        );
    }

    #[test]
    fn test_DW_2_6_pot_half_brick_below_kills() {
        // :43962-43964 — the half-brick arm runs before the table anchors
        // and the type-78 arm (the C# order: topSlope → halfBrick → anchors
        // → 78).
        let mut w = clay_pot_world();
        let floor = w.index(10, 20);
        w.tiles[floor].flags |= crate::tile::FLAG_HALF_BRICK;
        trigger_at(&mut w, 9, 20);
        assert!(!w.tile(10, 19).unwrap().active(), "half brick below kills");
    }

    #[test]
    fn test_DW_2_6_pot_top_slope_below_kills_unless_platform_corner() {
        // :43948-43961 — a top slope below kills (:43959 for
        // non-platforms) unless the sloped platform has its corner partner:
        // `blockType` 3 (slope 2) needs the active flat platform at `x - 1`,
        // `blockType` 2 (slope 1) at `x + 1` (:43952). A bottom slope
        // is no top slope and falls through to the solid arm — the pot
        // stands (:43972-43978).
        let platform_below = |slope: u8| {
            let mut w = clay_pot_world();
            set_object_cell(&mut w, 10, 20, 19, 0, 0); // platform below the pot
            w.tile_mut(10, 20).unwrap().set_slope(slope);
            w
        };
        // Stone slope 2 — a top slope on a non-platform kills.
        let mut w = clay_pot_world();
        w.tile_mut(10, 20).unwrap().set_slope(2);
        pot_trigger(&mut w);
        assert!(!w.tile(10, 19).unwrap().active(), "top slope kills");

        // Sloped platform without the corner partner (stone at x - 1) kills.
        let mut w = platform_below(2);
        pot_trigger(&mut w);
        assert!(
            !w.tile(10, 19).unwrap().active(),
            "cornerless platform slope kills"
        );

        // Sloped platform with the flat platform at `x - 1` holds the pot.
        let mut w = platform_below(2);
        set_object_cell(&mut w, 9, 20, 19, 0, 0);
        pot_trigger(&mut w);
        assert!(
            w.tile(10, 19).unwrap().active(),
            "platform corner partner holds"
        );

        // Audit-v2 — a sloped STONE support with a flat platform beside it
        // still kills: the corner exemption is platform-only (`:43950`:
        // `if (TileID.Sets.Platforms[tile.type]) { corner } else KillTile`).
        let mut w = clay_pot_world();
        w.tile_mut(10, 20).unwrap().set_slope(2);
        set_object_cell(&mut w, 9, 20, 19, 0, 0); // a flat platform at x - 1
        pot_trigger(&mut w);
        assert!(
            !w.tile(10, 19).unwrap().active(),
            "a sloped non-platform support kills even with a corner partner"
        );

        // A bottom slope (3) is not a top slope — `SolidTileAllowBottomSlope`
        // carries the pot.
        let mut w = clay_pot_world();
        w.tile_mut(10, 20).unwrap().set_slope(3);
        pot_trigger(&mut w);
        assert!(w.tile(10, 19).unwrap().active(), "bottom slope holds");
    }

    #[test]
    fn test_DW_2_6_pot_stands_on_a_platform() {
        // :43972-43978 — a platform is solidTop, so `SolidTileAllowBottomSlope`
        // carries the pot (the `AnchorValid` platform arm :52388-52394 reaches
        // the same verdict for the flat segments).
        let mut w = clay_pot_world();
        set_object_cell(&mut w, 10, 20, 19, 0, 0);
        pot_trigger(&mut w);
        assert!(w.tile(10, 19).unwrap().active(), "pot stands on a platform");
    }

    #[test]
    fn test_DW_2_6_pot_survives_on_a_table_even_actuated() {
        // :43968-43971 — the anchors survive before the type test
        // (`AnchorValid(…, AnchorType.Table)` :52373-52419 or the plain
        // `tile.active() && Main.tileTable[...]` arm). An intact registry
        // table (14, style 0) under the pot holds it, and the actuated twin
        // still does: the plain disjunct reads `active()`, not `nactive()` —
        // the `nactive` gate (:52376) only silences the anchor arms, and the
        // disjunct keeps the pot. (The pre-registry fixture — a lone tile-87
        // cell — died with the furniture registry work: 87/88 are registered
        // and `TileFrameImportant` (:86473) routes them to `Check3x2`,
        // so a lone piano cell collapses under the pot exactly like the C#.)
        let table_under_pot = |w: &mut World| {
            for dy in 0..2i32 {
                for dx in 0..3i32 {
                    set_object_cell(w, 9 + dx, 20 + dy, 14, (dx * 18) as i16, (dy * 18) as i16);
                }
            }
            for dx in 0..3i32 {
                set_active(w, 9 + dx, 22, 1); // the table's support row
            }
        };
        let mut w = clay_pot_world();
        table_under_pot(&mut w);
        pot_trigger(&mut w);
        assert!(w.tile(10, 19).unwrap().active(), "pot stands on a table");

        let mut w = clay_pot_world();
        table_under_pot(&mut w);
        let below = w.index(10, 20);
        w.tiles[below].flags |= crate::tile::FLAG_INACTIVE;
        pot_trigger(&mut w);
        assert!(
            w.tile(10, 19).unwrap().active(),
            "actuated table still holds the pot"
        );
    }

    #[test]
    fn test_DW_2_6_pot_on_a_table_dies_when_the_table_cascade_kills() {
        // `CheckOnTable1x1` has no `destroyObject` guard (:43941-43984), so
        // when the registry table's `Check3x2` kill loop (:49910-49922) takes
        // the pot's support cell, the re-framed pot is re-checked inside the
        // loop and dies — while the table's own cells stay silent (guarded).
        // Its 222 record (`KillTile_GetItemDrops` case 78, :65342-65344)
        // rides out of the nested kill: the pot's 78 row records during the
        // loop, while the table's guarded check-level record is held until
        // after the cell kills (:49924-49928).
        let mut w = object_world();
        // Style-0 table 3x2 at (10..12, 18..19); the pot stands on the
        // top-middle cell.
        for dy in 0..2i32 {
            for dx in 0..3i32 {
                set_object_cell(
                    &mut w,
                    10 + dx,
                    18 + dy,
                    14,
                    (dx * 18) as i16,
                    (dy * 18) as i16,
                );
            }
        }
        set_object_cell(&mut w, 11, 17, 78, 0, 0);
        // The hit bottom-left table cell is two rows below the pot: the pot
        // survives the first framing pass (its support is still alive) and
        // its verdict comes from inside `Check3x2`'s flag-wrapped loop.
        let kill = kill_tile_rng(&mut w, 10, 19, false).unwrap();
        // C# order: the pot is killed by the *unguarded* `CheckOnTable1x1`
        // (:43941-43984) while the table's own `destroyObject` loop is in
        // flight, so its 78 row records immediately; the table's guarded
        // record is held and pushed only after the cell kills
        // (`Check3x2` :49910-49928 then the table drop :49924-49928). Hence
        // the pot's ObjectDrop leads (A4-F1, kill.rs:1498-1502).
        assert_eq!(kill.kind, 14);
        assert_all_gone(
            &w,
            &[
                (10, 18),
                (10, 19),
                (11, 18),
                (11, 19),
                (12, 18),
                (12, 19),
                (11, 17),
            ],
        );
        // The table's guarded check-level drop (`Check3x2` :49924-49928) is the
        // only ObjectDrop; the pot records no check-level drop
        // (`WorldGen.cs:43941-43984`) and its 78 -> 222 drop rides the nested
        // cell kill (c0461).
        assert_eq!(
            kill.object_drops,
            vec![ObjectDrop { prefix: None,
                style: 0, tile_kind: 14,
                x: 10,
                y: 18,
                item: None,
            }]
        );
        assert!(
            kill.cell_kills
                .iter()
                .any(|c| c.kind == 78 && c.x == 11 && c.y == 17),
            "the pot's own cell drop rides the nested kill"
        );
    }

    #[test]
    fn test_DW_2_6_pot_on_a_workbench_dies_when_the_bench_cascade_kills() {
        // The review's repro: the bench (`Check2x1`, guarded :47435-47438) holds
        // the pot through `Main.tileTable[18]` (`Main.cs:8320`) while alive;
        // killing the far bench cell re-frames the pot inside `Check2x1`'s
        // kill loop (:47571-47578), where the ungated `CheckOnTable1x1`
        // (:43941-43984) kills it — mid-loop, with the flag still in flight.
        let mut w = object_world();
        // Work bench 2x1 at (10..11, 20); the pot on its left cell.
        set_object_cell(&mut w, 10, 20, 18, 0, 0);
        set_object_cell(&mut w, 11, 20, 18, 18, 0);
        set_object_cell(&mut w, 10, 19, 78, 0, 0);
        // Mine the bench cell that is not the pot's support: the first
        // framing pass anchors the pot (the table arm, :43968-43971), the
        // kill loop's re-frame kills it.
        let kill = kill_tile_rng(&mut w, 11, 20, false).unwrap();
        assert_eq!(kill.kind, 18);
        assert_all_gone(&w, &[(10, 20), (11, 20), (10, 19)]);
        // The bench's guarded check-level drop is pushed after the kills
        // (`Check2x1` :47571-47578 then the drop :47590-47594, A4-F1). The pot
        // records no check-level drop (`WorldGen.cs:43941-43984`); its own
        // `KillTile_DropItems` rides the nested cell kill (c0461).
        assert_eq!(
            kill.object_drops,
            vec![ObjectDrop { prefix: None,
                style: 0, tile_kind: 18,
                x: 10,
                y: 20,
                item: None,
            }]
        );
        assert!(
            kill.cell_kills
                .iter()
                .any(|c| c.kind == 78 && c.x == 10 && c.y == 19),
            "the pot's own cell drop rides the nested kill"
        );
    }

    // ---- Phase 3 (M1.4-TO-4): the herb/pile loot event channels -------------

    #[test]
    fn test_DW_3_2_no_herb_event_rides_the_cell_kill() {
        // `CheckAlch`'s kill records the per-cell herb drop as an event —
        // the kind, the `frameX / 18` style and the cell (`KillTile_DropItems`
        // rolls the app resolves, `WorldGen.cs:66310-66334`).
        let mut w = object_world();
        // The style-2 Blinkroot soil set is {0, 59, 78, 380} (:46471) and the
        // fixture's stone floor (1) is not in it: the herb dies because the
        // support cell (10, 20) is the kill target, not because the soil arm
        // matched.
        set_object_cell(&mut w, 10, 19, 83, 2 * 18, 0);
        let kill = kill_tile_rng(&mut w, 10, 20, false).unwrap();
        assert_all_gone(&w, &[(10, 19)]);
        // `CheckAlch`'s kill drops the herb once through the killed cell's
        // `KillTile_DropItems` (`WorldGen.cs:66310-66334`); the app resolves it
        // from the `CellKillEvent` (c0462), so no separate `HerbEvent` is set.
        assert!(kill.herb_events.is_empty(), "no duplicate herb event");
        assert!(
            kill.cell_kills
                .iter()
                .any(|c| c.kind == 83 && c.x == 10 && c.y == 19),
            "the herb drop rides the cell-kill record"
        );
        assert!(kill.object_drops.is_empty(), "no per-cell record");
    }

    #[test]
    fn test_DW_3_2_herb_cell_drop_ignores_no_item() {
        // (Historical name: the noItem flag does NOT gate the herb event.)
        // The herb event is a `CheckAlch`-level drop event, not a
        // `KillTile_DropItems` record: its nested `KillTile` runs with the C#
        // default `noItem: false` (`WorldGen.cs:46543`), so the hit cell's
        // `noItem` never suppresses it. Only the per-cell item records are
        // gated (`:64489-64493`). A4-F4 (kill.rs:1505-1510).
        let mut w = object_world();
        set_object_cell(&mut w, 10, 19, 84, 0, 0);
        let kill = kill_tile_rng(&mut w, 10, 20, true).unwrap();
        assert_all_gone(&w, &[(10, 19)]);
        // The herb's drop is the nested cell's `KillTile_DropItems` record
        // (`WorldGen.cs:66310-66334`), not a `CheckAlch`-level event; the nested
        // kill runs with `noItem: false` (`WorldGen.cs:46543`), so the hit
        // cell's `noItem` never suppresses it (c0462).
        assert!(kill.herb_events.is_empty(), "no duplicate herb event");
        assert!(
            kill.cell_kills
                .iter()
                .any(|c| c.kind == 84 && c.x == 10 && c.y == 19),
            "the noItem hit flag does not gate the herb cell drop"
        );
    }

    #[test]
    fn test_DW_3_3_pile_event_records_the_loot_block() {
        // A broken 2x1 coin pile (185, frameX 576 — the copper sub-style)
        // records the loot block with the origin's frameX, read before the
        // kills and after the grass-cover conversion (:47565-47569).
        let mut w = object_world();
        set_object_cell(&mut w, 10, 19, 185, 576, 18);
        set_object_cell(&mut w, 11, 19, 185, 594, 18);
        let kill = kill_tile_rng(&mut w, 10, 20, false).unwrap();
        assert_all_gone(&w, &[(10, 19), (11, 19)]);
        assert_eq!(
            kill.pile_events,
            vec![PileLootEvent {
                kind: 185,
                frame_x: 576,
                x: 10,
                y: 19
            }]
        );
        // The C# coin gate bounds (:47597, `frameX` 576..=610) and the
        // just-outside cells: the record always carries the live frameX, so
        // the app resolves the roll exactly on the gate. A frameX whose
        // `/ 18` is ODD flips the origin decode one cell LEFT
        // (`:47445-47449`: `num2 = frameX / 18; num2 %= 2; num -= num2`), so
        // the 2x1 pair test (`:47466`) fails and only the CHECKED cell dies;
        // the `SquareTileFrame` walk (`:81694-81705`) then reaches the still
        // alive right cell at (11, 19) and runs `Check2x1` a SECOND time.
        // Each check spawns its own loot block (`:47599`: `num * 16, y * 16`
        // with `frameX` read at `num`, falling back to `num + 1` when that
        // cell is dead, `:47565-47569`), so BOTH blocks are recorded: the
        // left block rides the snapped origin (9, 19) with the checked
        // cell's frameX, the right one the second check's own cell (11, 19)
        // with its frameX + 18.
        for frame_x in [575i16, 610, 611] {
            let mut w = object_world();
            set_object_cell(&mut w, 10, 19, 185, frame_x, 18);
            set_object_cell(&mut w, 11, 19, 185, frame_x + 18, 18);
            let kill = kill_tile_rng(&mut w, 10, 20, false).unwrap();
            assert_eq!(
                kill.pile_events,
                vec![
                    PileLootEvent {
                        kind: 185,
                        frame_x: i32::from(frame_x),
                        x: 9,
                        y: 19
                    },
                    PileLootEvent {
                        kind: 185,
                        frame_x: i32::from(frame_x) + 18,
                        x: 11,
                        y: 19
                    },
                ],
                "frameX {frame_x}"
            );
        }
    }

    #[test]
    fn test_DW_3_3_bench_2x1_carries_no_pile_event() {
        // The loot block keys on `type == 185` (:47508) - the bench's 2x1
        // destruction records only its item drop.
        let mut w = object_world();
        assert!(place_item_tile(&mut w, 10, 19, 18, 0, 1));
        let kill = kill_tile_rng(&mut w, 10, 20, false).unwrap();
        assert_eq!(kill.object_drops.len(), 1);
        assert!(kill.pile_events.is_empty());
    }

    // ---- W4-g84 final phase: CheckJunglePlant (236/238/702/233) ------------

    /// A 2×2 Life Fruit / bulb / replica at (10, 18)-(11, 19) on a jungle
    /// grass (60) row at y = 20 (the stone floor converted under both
    /// columns). `style` picks the frame base (`num2 * 36`).
    fn jungle_plant_world(kind: u16, style: i32) -> World {
        let mut w = object_world();
        for x in 10..12 {
            let i = w.index(x, 20);
            w.tiles[i].kind = 60; // jungle grass
        }
        for dy in 0..2i32 {
            for dx in 0..2i32 {
                set_object_cell(
                    &mut w,
                    10 + dx,
                    18 + dy,
                    kind,
                    (dx * 18 + style * 36) as i16,
                    (dy * 18) as i16,
                );
            }
        }
        w.compute_column_surface();
        w
    }

    /// W4-g84: the Life Fruit 236 breaks whole and drops ONE item 1291 at
    /// the trigger cell (`WorldGen.cs:48493-48496` — the check-level
    /// `Item.NewItem`, not a per-cell drop; 236 is in the empty
    /// `KillTile_GetItemDrops` group :66384-66728).
    #[test]
    fn w4_g84_life_fruit_break_drops_one_1291_at_the_trigger() {
        let mut w = jungle_plant_world(236, 0);
        // Break the bottom-right cell. The check's trigger is the FIRST
        // surviving plant cell the 3×3 `SquareTileFrame` walk visits
        // (`WorldGen.cs:81694-81705`, the `SquareTileFrame` walk; `Item.NewItem`
        // at the checked cell `:48495`): from (11,19) that is (10,18) — the
        // top-left — so the drop lands there, not at the broken cell.
        let kill = kill_tile(&mut w, 11, 19, false, &mut rng()).unwrap();
        assert_all_gone(&w, &[(10, 18), (11, 18), (10, 19), (11, 19)]);
        assert_eq!(
            kill.object_drops,
            vec![ObjectDrop { prefix: None,
                style: 0, tile_kind: 236,
                x: 10,
                y: 18,
                item: Some(1291),
            }]
        );
        assert!(kill.bulb_summons.is_empty(), "the fruit never summons");
    }

    /// W4-g84: the 702 replica drops the same 1291 (`:48497-48500`) and its
    /// ground row accepts `SolidTileAllowBottomSlope` (`:48457-48468` - the
    /// 236/238 arm demands plain `SolidTile` type-60).
    #[test]
    fn w4_g84_life_fruit_replica_drops_1291_too() {
        let mut w = jungle_plant_world(702, 1);
        let kill = kill_tile(&mut w, 10, 18, false, &mut rng()).unwrap();
        assert_all_gone(&w, &[(10, 18), (11, 18), (10, 19), (11, 19)]);
        assert_eq!(
            kill.object_drops,
            vec![ObjectDrop { prefix: None,
                style: 0, tile_kind: 702,
                // The check fires on the lowest surviving cell the 3x3 walk
                // visits ((10,19), whose `CheckJunglePlant` passes the
                // integrity/masonry scan); `Item.NewItem` sits at the CHECK
                // cell `i, j` (`WorldGen.cs:48497-48500`), not the snapped
                // origin (10,18).
                x: 10,
                y: 19,
                item: Some(1291),
            }]
        );
    }

    /// W4-g84: the bulb 238 records the summon request and drops NO item
    /// (`:48473-48492` — the 238 arm has no `Item.NewItem`; the per-cell
    /// group is empty :66469). The request survives `noItem` (it sits
    /// outside the drop gate, the `SpawnThingsFromPot` precedent).
    #[test]
    fn w4_g84_bulb_break_records_the_summon_and_no_item() {
        let mut w = jungle_plant_world(238, 0);
        // Break the bottom-left cell; the first surviving cell the 3×3 walk
        // visits is (10,18) (the top-left), so the summon records that cell.
        let kill = kill_tile(&mut w, 10, 19, false, &mut rng()).unwrap();
        assert_all_gone(&w, &[(10, 18), (11, 18), (10, 19), (11, 19)]);
        assert!(kill.object_drops.is_empty(), "the bulb drops no item");
        assert_eq!(
            kill.bulb_summons,
            vec![BulbSummonEvent { x: 10, y: 18 }]
        );
        // noItem suppresses drops, never the summon.
        let mut w = jungle_plant_world(238, 0);
        let kill = kill_tile(&mut w, 10, 19, true, &mut rng()).unwrap();
        assert_eq!(kill.bulb_summons.len(), 1);
    }

    /// W4-g84: an intact fruit on its jungle grass does NOT pop when a
    /// neighbouring block breaks (`:48440-48468` — the integrity + ground
    /// scan holds); the stone floor (not type-60) breaks it.
    #[test]
    fn w4_g84_intact_fruit_survives_and_stone_ground_breaks_it() {
        let mut w = jungle_plant_world(236, 0);
        // A stone block beside the fruit: its break frames the fruit's
        // cells, the check runs, the integrity + the 60 ground hold.
        set_object_cell(&mut w, 12, 19, 1, 0, 0);
        let kill = kill_tile(&mut w, 12, 19, false, &mut rng()).unwrap();
        assert!(w.tile(10, 18).unwrap().active(), "the fruit survives");
        assert!(kill.object_drops.is_empty());
        // Convert the ground back to stone: the next break pops it. A fresh
        // stone block at (12, 18) frames the fruit's right column.
        let i = w.index(10, 20);
        w.tiles[i].kind = 1;
        set_object_cell(&mut w, 12, 18, 1, 0, 0);
        let kill = kill_tile(&mut w, 12, 18, false, &mut rng()).unwrap();
        assert_all_gone(&w, &[(10, 18), (11, 18), (10, 19), (11, 19)]);
        assert_eq!(kill.object_drops.len(), 1);
        assert_eq!(kill.object_drops[0].item, Some(1291));
    }

    /// W4-g84: the 233 detritus 3×2 rows (`frameY < 36`, `:48520-48573`)
    /// break whole with NO item (the empty per-cell group :66465) when the
    /// jungle grass dies; the 3-wide origin reconstructs from `frameX/18`
    /// mod 3.
    #[test]
    fn w4_g84_detritus_3x2_breaks_whole_without_a_drop() {
        let mut w = object_world();
        for x in 10..13 {
            let i = w.index(x, 20);
            w.tiles[i].kind = 60;
        }
        for dy in 0..2i32 {
            for dx in 0..3i32 {
                set_object_cell(
                    &mut w,
                    10 + dx,
                    18 + dy,
                    233,
                    (dx * 18) as i16,
                    (dy * 18) as i16,
                );
            }
        }
        w.compute_column_surface();
        // Kill the middle ground column — the check's ground scan fails.
        let kill = kill_tile(&mut w, 11, 20, false, &mut rng()).unwrap();
        for dy in 0..2i32 {
            for dx in 0..3i32 {
                assert!(
                    !w.tile(10 + dx, 18 + dy).unwrap().active(),
                    "detritus cell ({dx},{dy}) gone"
                );
            }
        }
        assert!(kill.object_drops.is_empty(), "233 drops no item");
        assert!(kill.bulb_summons.is_empty());
        // Audit-v2 kt4-9: style 1 (`frameX = 54 + dx*18`) with a type-233
        // third row — the 3-row sweep kills it too.
        let mut w = object_world();
        for dy in 0..2i32 {
            for dx in 0..3i32 {
                set_object_cell(&mut w, 10 + dx, 18 + dy, 233, (54 + dx * 18) as i16, (dy * 18) as i16);
            }
        }
        for dx in 0..3i32 {
            set_object_cell(&mut w, 10 + dx, 20, 233, (54 + dx * 18) as i16, 36);
        }
        w.compute_column_surface();
        let kill = kill_tile(&mut w, 11, 20, false, &mut rng()).unwrap();
        for dy in 0..3i32 {
            for dx in 0..3i32 {
                assert!(
                    !w.tile(10 + dx, 18 + dy).unwrap().active(),
                    "style-1 detritus cell ({dx},{dy}) gone"
                );
            }
        }
        assert!(kill.object_drops.is_empty());
    }

    #[test]
    fn the_orb_break_sets_the_world_flag_and_count() {
        // `WorldGen.CheckOrb` (`:54713-54898`): the 2x2 integrity scan,
        // the smash flag + the shared counter. The third break rides the
        // app's summon edge.
        use crate::worldgen::evil::{TILE_SHADOW_ORB, add_shadow_orb};
        let mut w = World::new("t".into(), 200, 200);
        for x in 0..200 {
            for y in 0..200 {
                let i = w.index(x, y);
                w.tiles[i] = crate::tile::Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= crate::tile::FLAG_ACTIVE;
            }
        }
        // The frame-important bits ride the generated world's pipeline
        // init () — the direct-built test world sets
        // them by hand.
        w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        w.frame_important[31] = true;
        w.frame_important[12] = true;
        w.frame_important[639] = true;
        add_shadow_orb(&mut w, 100, 100, false);
        // The first hit on any member breaks the whole 2x2 — the C#'s
        // `CheckOrb` integrity scan (`:54733-54757`) re-kills the rest
        // and raises the flags at once (`:54846-54847`).
        let kill = kill_tile_rng(&mut w, 99, 99, true).expect("the break");
        let _ = kill;
        assert!(w.shadow_orb_smashed, "the smash flag");
        assert_eq!(w.shadow_orb_count, 1, "the shared counter");
        // W4-c36 — `:54885`: the smash queues the progression-7 notify.
        assert!(w.orb_smash_notify_pending, "the SMASHING_POPPET notify");
        w.orb_smash_notify_pending = false;
        // A second, freshly-built orb while the flag is set breaks normally:
        // `CheckOrb` raises `shadowOrbSmashed`, increments `shadowOrbCount`
        // and fires the progression-7 notify on EVERY case-31 smash
        // (`:54846-54847`, `:54885`) - the count is consumed only by the
        // `>= 3` summon arm (`:54848-54875`), so two breaks leave it at 2.
        add_shadow_orb(&mut w, 140, 100, false);
        let _second = kill_tile_rng(&mut w, 139, 99, true).expect("the second orb breaks");
        assert_eq!(
            w.shadow_orb_count, 2,
            "each case-31 smash increments the shared counter"
        );
        assert!(
            w.orb_smash_notify_pending,
            "the second smash queues the notify again"
        );
        // The tiles are gone.
        assert!(!w.tile(100, 100).unwrap().active());
    }

    /// W4-g24 — `Check2x1`'s piggy Shatter tail (`WorldGen.cs:47695-47699`,
    /// the Shatter at `:47698`): the
    /// cue rides the check record at the cell whose `TileFrame` ran the
    /// check — the SURVIVING pair cell (the C# clears the hit cell to
    /// type 0 before `SquareTileFrame`, so the check fires on the
    /// neighbour), not the snapped origin `num`. The tail is NOT
    /// `noItem`-gated (the C# plays it outside the drop block).
    #[test]
    fn w4_g24_piggy_break_records_the_shatter_at_the_framed_cell() {
        let mut w = soil_world(2);
        set_object_cell(&mut w, 10, 20, 29, 0, 0);
        set_object_cell(&mut w, 11, 20, 29, 18, 0);
        // The direct hit on the RIGHT cell: the left cell (10, 20) survives
        // to be framed, its Check2x1 plays the Shatter at (10, 20); the
        // origin snaps to 10 for the drop.
        let kill = kill_tile(&mut w, 11, 20, false, &mut rng()).unwrap();
        assert_eq!(kill.check_cues, vec![(13, 1, 10, 20)]);
        let drop = kill.object_drops.iter().find(|d| d.tile_kind == 29);
        assert_eq!(drop.and_then(|d| d.item), Some(87), "the piggy item");
        // The mirror hit: a FRESH pair, the LEFT cell struck. The RIGHT cell
        // (11, 20) survives to be framed, so its Check2x1 plays the Shatter
        // there. `noItem` gates only the hit cell's `KillTile_DropItems`
        // (B3-19) - the check-level piggy drop still records.
        let mut w = soil_world(2);
        set_object_cell(&mut w, 10, 20, 29, 0, 0);
        set_object_cell(&mut w, 11, 20, 29, 18, 0);
        let kill = kill_tile(&mut w, 10, 20, true, &mut rng()).unwrap();
        assert_eq!(kill.check_cues, vec![(13, 1, 11, 20)]);
        assert_eq!(
            kill.object_drops
                .iter()
                .find(|d| d.tile_kind == 29)
                .and_then(|d| d.item),
            Some(87),
            "the check-level piggy drop is not noItem-gated"
        );
    }

    /// W4-g24 doc-sweep (the c14 keep-one, research/106 §5) — the tail
    /// records AFTER the check's kill loop: two adjacent piggy pairs on one
    /// trigger break frame left-first (`SQUARE_FRAME_ORDER`'s (-1,0) precedes
    /// (+1,0)), so the LEFT pair's Shatter tail (`:47698`, the C# plays it
    /// after the `:47571-47578` kill block) lands BEFORE the RIGHT pair's
    /// nested kill cues. The before-loop recording would have interleaved
    /// them the other way — c14's `check_sounds` position is the faithful
    /// one, kept.
    #[test]
    fn w4_g24_the_check_tail_records_after_the_kill_loop() {
        let mut w = soil_world(2);
        // The left pair (10/11, 20) and the right pair (12/13, 20).
        set_object_cell(&mut w, 10, 20, 29, 0, 0);
        set_object_cell(&mut w, 11, 20, 29, 18, 0);
        set_object_cell(&mut w, 12, 20, 29, 0, 0);
        set_object_cell(&mut w, 13, 20, 29, 18, 0);
        // The trigger block between them: its 3x3 frames both pairs.
        set_active(&mut w, 11, 19, 1);
        let kill = trigger_at(&mut w, 11, 19);
        assert_eq!(
            kill.check_cues,
            vec![(13, 1, 10, 20), (13, 1, 12, 20)],
            "the left pair's tail first, the right pair's second"
        );
        // Both pairs died (their cells are gone), the drops rode the plan.
        assert_all_gone(&w, &[(10, 20), (11, 20), (12, 20), (13, 20)]);
        let piggy_drops = kill
            .object_drops
            .iter()
            .filter(|d| d.tile_kind == 29)
            .count();
        assert_eq!(piggy_drops, 2, "one drop per pair");
    }
    /// W4-g24 — `Check2x1`'s case-103 bowl arm (`WorldGen.cs:47472-47485`,
    /// the drop `:47702-47719`): the pair survives on a table (the plain
    /// `Main.tileTable` test OR the Table anchor — platforms pass, unlike
    /// the piggy's case-29), dies off it with the style-row item
    /// (356/2235/2242/2243) and the Shatter at the trigger cell.
    #[test]
    fn w4_g24_bowl_pair_table_anchor_and_the_style_drop() {
        // On a bench (the plain table test): the pair survives a
        // pass-through framing.
        let mut w = soil_world(2);
        set_object_cell(&mut w, 10, 21, 14, 0, 0);
        set_object_cell(&mut w, 11, 21, 14, 18, 0);
        set_object_cell(&mut w, 10, 20, 103, 0, 0);
        set_object_cell(&mut w, 11, 20, 103, 18, 0);
        set_active(&mut w, 10, 19, 1);
        trigger_at(&mut w, 10, 19);
        assert!(w.tile(10, 20).unwrap().active(), "the bowls sit on the bench");
        // Off the table: the direct hit kills the pair, drops the style-0
        // Bowl 356 and records the Shatter at the SURVIVING framed cell
        // (11, 20) — the hit cell (10, 20) is cleared to type 0 first.
        let mut w = soil_world(2);
        set_object_cell(&mut w, 10, 20, 103, 0, 0);
        set_object_cell(&mut w, 11, 20, 103, 18, 0);
        let kill = kill_tile(&mut w, 10, 20, false, &mut rng()).unwrap();
        assert_all_gone(&w, &[(10, 20), (11, 20)]);
        assert_eq!(kill.check_cues, vec![(13, 1, 11, 20)]);
        let drop = kill.object_drops.iter().find(|d| d.tile_kind == 103);
        assert_eq!(drop.and_then(|d| d.item), Some(356));
        // The style rows: frameX 36/72 → num3 = 1/2 → 2235/2242; 108 → 3 →
        // 2243 (`:47445-47446`'s `frameX / 18 >> 1`).
        for (fx, item) in [(36i16, 2235i32), (72, 2242), (108, 2243)] {
            let mut w = soil_world(2);
            set_object_cell(&mut w, 10, 20, 103, fx, 0);
            set_object_cell(&mut w, 11, 20, 103, fx + 18, 0);
            let kill = kill_tile(&mut w, 10, 20, false, &mut rng()).unwrap();
            let drop = kill.object_drops.iter().find(|d| d.tile_kind == 103);
            assert_eq!(drop.and_then(|d| d.item), Some(item), "frameX {fx}");
        }
        // A platform below passes the Table anchor (`AnchorValid`,
        // `:52373-52419` — the flat segment frames), unlike the piggy arm.
        let mut w = soil_world(2);
        set_object_cell(&mut w, 10, 21, 19, 0, 0);
        set_object_cell(&mut w, 11, 21, 19, 18, 0);
        set_object_cell(&mut w, 10, 20, 103, 0, 0);
        set_object_cell(&mut w, 11, 20, 103, 18, 0);
        set_active(&mut w, 10, 19, 1);
        trigger_at(&mut w, 10, 19);
        assert!(
            w.tile(10, 20).unwrap().active(),
            "the platform's Table anchor carries the bowls"
        );
    }
    /// W4-g24 — `CheckOrb`'s tail (`WorldGen.cs:54889-54896`): the crimson
    /// heart plays the killed cue 4 (style 1), the shadow orb the Shatter
    /// 13 — both at the TRIGGER cell, outside the netMode/generatingWorld
    /// drop gate (the `no_item` break still records the cue).
    #[test]
    fn w4_g24_orb_tail_cue_by_evil_at_the_trigger_cell() {
        use crate::worldgen::evil::add_shadow_orb;
        let orb_world = || -> World {
            let mut w = World::new("t".into(), 200, 200);
            for x in 0..200 {
                for y in 0..200 {
                    let i = w.index(x, y);
                    w.tiles[i] = crate::tile::Tile {
                        kind: 1,
                        ..Default::default()
                    };
                    w.tiles[i].flags |= crate::tile::FLAG_ACTIVE;
                }
            }
            w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
            w.frame_important[31] = true;
            w.frame_important[12] = true;
            w.frame_important[639] = true;
            w
        };
        // The Shadow Orb: Shatter 13 at the checked cell - the cascade's
        // 3x3 walk around the hit (99,99) visits the orb's (99,100) cell
        // first (the row-major order's (0,+1) offset precedes (+1,0)).
        let mut w = orb_world();
        add_shadow_orb(&mut w, 100, 100, false);
        let kill = super::kill_tile(&mut w, 99, 99, true, &mut rng()).expect("the break");
        assert_eq!(kill.check_cues, vec![(13, 1, 99, 100)]);
        // The Crimson Heart: the killed sound 4 style 1.
        let mut w = orb_world();
        add_shadow_orb(&mut w, 100, 100, true);
        let kill = super::kill_tile(&mut w, 99, 99, true, &mut rng()).expect("the break");
        assert_eq!(kill.check_cues, vec![(4, 1, 99, 100)]);
        // The piggy bank: the hit on the right cell (11,20) frames the
        // left (10,20) first - the check's tail plays Shatter 13 there
        // (`:47698` - the C# `i`, not the pair anchor `num`).
        let mut w = soil_world(2);
        set_object_cell(&mut w, 10, 21, 14, 0, 0);
        set_object_cell(&mut w, 11, 21, 14, 18, 0);
        set_object_cell(&mut w, 12, 21, 14, 36, 0);
        set_object_cell(&mut w, 10, 20, 29, 0, 0);
        set_object_cell(&mut w, 11, 20, 29, 18, 0);
        let kill = kill_tile(&mut w, 11, 20, false, &mut rng()).unwrap();
        assert!(
            kill.check_cues.contains(&(13, 1, 10, 20)),
            "the piggy's own Shatter tail: {:?}",
            kill.check_cues
        );
        // The shadow orb: the Shatter 13 at the first framed orb cell the
        // cascade reaches — (99, 100), the bottom-left member (the hit cell
        // (99, 99) is cleared to type 0 before the frame walk).
        let mut w = orb_world();
        add_shadow_orb(&mut w, 100, 100, false);
        let kill = kill_tile(&mut w, 99, 99, true, &mut rng()).unwrap();
        assert_eq!(kill.check_cues, vec![(13, 1, 99, 100)]);
        // The crimson heart: the killed cue 4 style 1 (frameX >= 36).
        let mut w = orb_world();
        add_shadow_orb(&mut w, 100, 100, true);
        let kill = kill_tile(&mut w, 99, 99, true, &mut rng()).unwrap();
        assert_eq!(kill.check_cues, vec![(4, 1, 99, 100)]);
    }

    #[test]
    fn the_first_smash_forced_gun_and_the_roll_table() {
        // `:54789-54792`/`:54819-54822`'s forced case 0: the FIRST smash in
        // the world forces case 0 — the Shadow Orb drops the Musket (96), the
        // Crimson Heart (flag = frameX >= 36) the Undertaker (800), each with
        // the Musket Ball 97x100 pair at `:54798-54799`/`:54828-54829`
        // (resolved app-side alongside the gun id); after the flag sets the
        // 5-way roll takes over (the table's ids 96/64/162/115/111).
        use crate::worldgen::evil::add_shadow_orb;
        let mut w = World::new("t".into(), 200, 200);
        for x in 0..200 {
            for y in 0..200 {
                let i = w.index(x, y);
                w.tiles[i] = crate::tile::Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= crate::tile::FLAG_ACTIVE;
            }
        }
        w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        w.frame_important[31] = true;
        w.frame_important[12] = true;
        w.frame_important[639] = true;
        add_shadow_orb(&mut w, 100, 100, false);
        // no_item = false — the drop flows (the frame walk pushes the
        // plan's drop only when the drops are not suppressed).
        let kill = kill_tile_rng(&mut w, 99, 99, false).expect("the break");
        let drop = kill.object_drops.first().copied().expect("the drop");
        assert_eq!(drop.item, Some(96), "the forced gun on the first smash");
        // The Crimson Heart first smash: `flag` (frameX >= 36, `:54721-54724`)
        // forces the crimson table's case 0 — 800 (`:54795-54800`).
        let mut wc = World::new("t".into(), 200, 200);
        for x in 0..200 {
            for y in 0..200 {
                let i = wc.index(x, y);
                wc.tiles[i] = crate::tile::Tile {
                    kind: 1,
                    ..Default::default()
                };
                wc.tiles[i].flags |= crate::tile::FLAG_ACTIVE;
            }
        }
        wc.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        wc.frame_important[31] = true;
        add_shadow_orb(&mut wc, 100, 100, true);
        let kill = kill_tile_rng(&mut wc, 99, 99, false).expect("the heart break");
        let drop = kill.object_drops.first().copied().expect("the crimson drop");
        assert_eq!(drop.item, Some(800), "the forced Undertaker on the crimson first smash");
        // A second orb (the flag now set) rolls the table.
        add_shadow_orb(&mut w, 140, 100, false);
        let kill2 = kill_tile_rng(&mut w, 139, 99, false).expect("the second break");
        let drop2 = kill2
            .object_drops
            .first()
            .copied()
            .expect("the rolled drop");
        assert!(
            matches!(
                drop2.item,
                Some(96) | Some(64) | Some(162) | Some(115) | Some(111)
            ),
            "the 5-way table item: {:?}",
            drop2.item
        );
        assert_eq!(w.shadow_orb_count, 2, "both breaks counted");
    }

    // ---- W4-g34: the Check6x3 cage break-drop cascade (research/204 §2) ----

    /// A placed 6x3 cage over the stone floor: origin (8, 17), cells
    /// x 8..=13, y 17..=19, frames `(dx*18, dy*18)`.
    fn cage_6x3_world(kind: u16) -> World {
        let mut w = object_world();
        for dx in 0..6 {
            for dy in 0..3 {
                set_object_cell(&mut w, 8 + dx, 17 + dy, kind, (dx * 18) as i16, (dy * 18) as i16);
            }
        }
        w
    }

    #[test]
    fn w4_g34_cage_6x3_break_drops_the_cage_item_with_critter_inside() {
        // `Check6x3` (`WorldGen.cs:50768`): breaking any cell sweeps
        // all 18 and drops the cage item at the trigger cell — the critter
        // stays inside (no NPC release; the C# has no release arm here).
        let mut w = cage_6x3_world(275);
        // Audit-v2 kt4-10: the tail ring (`WorldGen.cs:50982-50988`) reaches
        // outside the 6x3 body - a lone frame-important sunflower cell at
        // (14, 20) (inside the 8x5 ring, outside the cage) is swept, proving
        // the tail walk runs.
        set_object_cell(&mut w, 14, 20, 27, 0, 0);
        w.frame_important[27] = true;
        let kill = kill_tile(&mut w, 10, 18, false, &mut rng()).unwrap();
        let cells: Vec<(i32, i32)> = (8..=13)
            .flat_map(|x| (17..=19).map(move |y| (x, y)))
            .collect();
        assert_all_gone(&w, &cells);
        // The trigger is the first surviving cell in SquareTileFrame order
        // around the hit (10, 18): (9, 17).
        assert_eq!(
            kill.object_drops[0],
            ObjectDrop { prefix: None,
                style: 0, tile_kind: 275,
                x: 9,
                y: 17,
                item: Some(2162), // Bunny Cage — the critter stays inside
            }
        );
        assert!(
            kill.object_drops.iter().any(|d| d.tile_kind == 27),
            "the 6x3 tail ring reached (14, 20): {:?}",
            kill.object_drops
        );
        assert!(kill.events.is_empty());
        assert!(kill.pile_events.is_empty());
    }

    #[test]
    fn w4_g34_cage_6x3_drop_table_covers_every_kind() {
        // Audit-v2 kt4-1 — the census must compare against an INDEPENDENT
        // expected table copied from the C# `if (type == …) Item.NewItem(…,
        // id)` chain (`WorldGen.cs:50817-50980`), NOT the production
        // `CAGE_6X3_DROP` (reading the same table would be a tautology: any
        // wrong id inside `CAGE_6X3_DROP` would pass).
        const EXPECTED: &[(u16, i32)] = &[
            (275, 2162), // BunnyCage
            (413, 3565), // SquirrelOrangeCage
            (414, 3566), // SquirrelGoldCage
            (276, 2163), // SquirrelCage
            (277, 2164), // MallardDuckCage
            (278, 2165), // DuckCage
            (279, 2166), // BirdCage
            (280, 2167), // BlueJayCage
            (281, 2168), // CardinalCage
            (296, 2186), // ScorpionCage
            (297, 2187), // BlackScorpionCage
            (309, 2206), // PenguinCage
            (358, 3070), // GoldBirdCage
            (359, 3071), // GoldBunnyCage
            (542, 4396), // OwlCage
            (550, 4461), // TurtleCage
            (551, 4462), // TurtleJungleCage
            (553, 4473), // GrebeCage
            (554, 4474), // SeagullCage
            (558, 4481), // SeahorseCage
            (559, 4483), // GoldSeahorseCage
            (599, 4882), // AmethystBunnyCage
            (600, 4883), // TopazBunnyCage
            (601, 4884), // SapphireBunnyCage
            (602, 4885), // EmeraldBunnyCage
            (603, 4886), // RubyBunnyCage
            (604, 4887), // DiamondBunnyCage
            (605, 4888), // AmberBunnyCage
            (606, 4889), // AmethystSquirrelCage
            (607, 4890), // TopazSquirrelCage
            (608, 4891), // SapphireSquirrelCage
            (609, 4892), // EmeraldSquirrelCage
            (610, 4893), // RubySquirrelCage
            (611, 4894), // DiamondSquirrelCage
            (612, 4895), // AmberSquirrelCage
            (632, 5213), // ScarletMacawCage
            (640, 5301), // BlueMacawCage
            (643, 5314), // ToucanCage
            (644, 5315), // YellowCockatielCage
            (645, 5316), // GrayCockatielCage
            (710, 5512), // PufferfishCage
        ];
        assert_eq!(EXPECTED.len(), 41, "the full Check6x3 census");
        assert_eq!(CAGE_6X3_DROP, EXPECTED, "the production table drifted");
        for &(kind, item) in EXPECTED {
            let mut w = cage_6x3_world(kind);
            let kill = kill_tile(&mut w, 10, 18, false, &mut rng()).unwrap();
            assert_eq!(kill.object_drops.len(), 1, "kind {kind}");
            assert_eq!(kill.object_drops[0].tile_kind, kind);
            assert_eq!(kill.object_drops[0].item, Some(item), "kind {kind}");
        }
    }

    #[test]
    fn w4_g34_cage_6x3_intact_survives_and_no_item_keeps_the_check_drop() {
        // An intact cage on solid ground yields no drop when a far cell
        // dies. B3-19: a direct `noItem` hit still records the
        // `Check6x3`-level cage drop (only the hit cell's per-cell drop is
        // gated).
        let mut w = cage_6x3_world(275);
        let kill = kill_tile(&mut w, 20, 20, false, &mut rng()).unwrap();
        assert!(kill.object_drops.is_empty(), "the intact cage drops nothing");
        assert!(w.tile(10, 18).is_some_and(|t| t.active() && t.kind == 275));
        let kill = kill_tile(&mut w, 10, 18, true, &mut rng()).unwrap();
        assert_eq!(kill.object_drops.len(), 1, "the check-level cage drop");
        assert_eq!(kill.object_drops[0].tile_kind, 275);
        assert!(!w.tile(9, 17).is_some_and(|t| t.active()), "the sweep ran");
    }

    #[test]
    fn w4_g34_cage_6x3_stands_on_a_table_top() {
        // :50797 — the support arm accepts an active solid-top tile with
        // frameY == 0 (a table top) even when SolidTileAllowBottomSlope
        // refuses it (a table is not solid). Two intact style-0 tables under
        // the cage carry it; a break one cell below the cage's edge runs
        // check_6x3 on the cage and it survives.
        let mut w = object_world();
        for dx in 0..6 {
            for dy in 0..3 {
                set_object_cell(&mut w, 8 + dx, 17 + dy, 275, (dx * 18) as i16, (dy * 18) as i16);
            }
        }
        // Two 3x2 tables (14) at x 8..10 and 11..13, y 20..21, over a floor
        // row at y 22 (the tables need their own support or they cascade too).
        for base in [8i32, 11] {
            for dx in 0..3 {
                for dy in 0..2 {
                    set_object_cell(&mut w, base + dx, 20 + dy, 14, (dx * 18) as i16, (dy * 18) as i16);
                }
            }
        }
        for x in 8..=13 {
            set_object_cell(&mut w, x, 22, 1, 0, 0);
        }
        // Break the floor cell (14, 20): its 3x3 reaches the cage's bottom-
        // right cell (13, 19), so check_6x3 runs — the table tops carry it.
        let kill = kill_tile(&mut w, 14, 20, false, &mut rng()).unwrap();
        assert!(
            !kill.object_drops.iter().any(|d| d.tile_kind == 275),
            "the table carries the cage"
        );
        assert!(w.tile(10, 18).is_some_and(|t| t.active() && t.kind == 275));
    }

    // ---- W4-g34: the Check3x2 small-cage break-drop (research/204 §2) ----

    /// A placed 3x2 small cage over the stone floor: origin (9, 18), cells
    /// x 9..=11, y 18..=19, frames `(dx*18, dy*18)` (style 0).
    fn cage_3x2_world(kind: u16) -> World {
        let mut w = object_world();
        for dx in 0..3 {
            for dy in 0..2 {
                set_object_cell(&mut w, 9 + dx, 18 + dy, kind, (dx * 18) as i16, (dy * 18) as i16);
            }
        }
        w
    }

    #[test]
    fn w4_g34_small_cage_3x2_break_drops_the_cage_item() {
        // `Check3x2`'s cage arms (`WorldGen.cs:49726-49732` support,
        // `:49968-50032` drops): breaking any
        // cell sweeps all six and drops the cage item at the trigger cell.
        // The record carries `item: None` — the app resolves it through
        // `registry::tile_drop`/`by_tile` to the placing item (the cage item,
        // e.g. 285→2174, 361→3073, 391→3254; the itemdata census pins those).
        for kind in [
            285u16, 286, 298, 299, 310, 339, 361, 362, 363, 364, 391, 392, 393, 394, 532, 533,
            538, 544, 555, 556, 582, 619, 629,
        ] {
            let mut w = cage_3x2_world(kind);
            // Audit-v2 kt4-10: the `Check3x2` tail ring
            // (`WorldGen.cs:50363-50369`) reaches (12, 20) - inside the 5x5
            // box, outside the 3x2 body.
            set_object_cell(&mut w, 12, 20, 27, 0, 0);
            w.frame_important[27] = true;
            let kill = kill_tile(&mut w, 10, 19, false, &mut rng()).unwrap();
            let cells: Vec<(i32, i32)> = (9..=11)
                .flat_map(|x| (18..=19).map(move |y| (x, y)))
                .collect();
            assert_all_gone(&w, &cells);
            let cage = kill
                .object_drops
                .iter()
                .find(|d| d.tile_kind == kind)
                .expect("the cage drop");
            // The trigger is the first surviving cell in SquareTileFrame
            // order around the hit (10, 19): (9, 18).
            assert_eq!((cage.x, cage.y), (9, 18), "kind {kind}");
            assert_eq!(cage.item, None, "kind {kind}");
            assert!(
                kill.object_drops.iter().any(|d| d.tile_kind == 27),
                "kind {kind}: the 3x2 tail ring reached (12, 20)"
            );
        }
    }

    #[test]
    fn w4_g34_small_cage_3x2_stands_on_a_platform() {
        // :49726-49732 — the cage group accepts a platform below (the
        // `TileID.Sets.Platforms` disjunct), unlike the table family's plain
        // SolidTileAllowBottomSlope. The cage survives on a platform row.
        let mut w = cage_3x2_world(285);
        for x in 9..=11 {
            set_object_cell(&mut w, x, 20, 19, 0, 0); // platform 19
        }
        let kill = kill_tile(&mut w, 12, 20, false, &mut rng()).unwrap();
        assert!(
            !kill.object_drops.iter().any(|d| d.tile_kind == 285),
            "the platform carries the cage"
        );
        assert!(w.tile(10, 18).is_some_and(|t| t.active() && t.kind == 285));
    }

    // ---- W4-g34: the Check3x2 furniture break-drop (research/204 §2) ----

    #[test]
    fn w4_g34_furniture_3x2_fixed_drops_sweep_and_record() {
        // The fixed-drop furniture (`WorldGen.cs:49929-50361`): each kind
        // sweeps all six cells and records a drop at the trigger cell with
        // `item: None` (the app resolves the placing item via `by_tile`).
        for kind in [17u16, 77, 86, 114, 217, 218, 237, 244, 377, 405, 486] {
            let mut w = cage_3x2_world(kind);
            let kill = kill_tile(&mut w, 10, 19, false, &mut rng()).unwrap();
            let cells: Vec<(i32, i32)> = (9..=11)
                .flat_map(|x| (18..=19).map(move |y| (x, y)))
                .collect();
            assert_all_gone(&w, &cells);
            assert_eq!(kill.object_drops.len(), 1, "kind {kind}");
            assert_eq!(kill.object_drops[0].tile_kind, kind);
            assert_eq!((kill.object_drops[0].x, kill.object_drops[0].y), (9, 18));
            assert_eq!(kill.object_drops[0].item, None, "kind {kind}");
        }
    }

    #[test]
    fn w4_g34_furniture_3x2_style_drops_resolve_in_core() {
        // The style-dependent arms resolve their item in-core: the forge 133
        // by the checked cell's frameX (:50222-50231), the altar replica 695
        // by style (:49965-49967), the campfire 215 / Tables2 469 / bench 89 by
        // their style tables.
        // Forge style 0 (frameX 0..53) → Adamantite 524.
        let mut w = cage_3x2_world(133);
        let kill = kill_tile(&mut w, 10, 19, false, &mut rng()).unwrap();
        assert_eq!(kill.object_drops[0].item, Some(524));
        // Forge style 1 (frameX 54..107) → Titanium 1221.
        let mut w = object_world();
        for dx in 0..3 {
            for dy in 0..2 {
                set_object_cell(&mut w, 9 + dx, 18 + dy, 133, (54 + dx * 18) as i16, (dy * 18) as i16);
            }
        }
        let kill = kill_tile(&mut w, 10, 19, false, &mut rng()).unwrap();
        assert_eq!(kill.object_drops[0].item, Some(1221));
        // Altar replica style 0 → Demon 5467; style 1 → Crimson 5468.
        let mut w = cage_3x2_world(695);
        let kill = kill_tile(&mut w, 10, 19, false, &mut rng()).unwrap();
        assert_eq!(kill.object_drops[0].item, Some(5467));
        // Campfire style 0 → 966.
        let mut w = cage_3x2_world(215);
        let kill = kill_tile(&mut w, 10, 19, false, &mut rng()).unwrap();
        assert_eq!(kill.object_drops[0].item, Some(966));
        // Tables2 style 0 → Crystal Table 3920.
        let mut w = cage_3x2_world(469);
        let kill = kill_tile(&mut w, 10, 19, false, &mut rng()).unwrap();
        assert_eq!(kill.object_drops[0].item, Some(3920));
        // Bench style 0 → 335.
        let mut w = cage_3x2_world(89);
        let kill = kill_tile(&mut w, 10, 19, false, &mut rng()).unwrap();
        assert_eq!(kill.object_drops[0].item, Some(335));
    }

    #[test]
    fn w4_g34_altar_3x2_sweeps_but_records_no_drop() {
        // The altar 26 (`WorldGen.cs:49940-49945`): the cascade sweeps the
        // cells but records NO item drop — the SmashAltar ore-seeding is
        // app-wired through break_tile (editing.rs:1303-1315), not a drop.
        let mut w = cage_3x2_world(26);
        let kill = kill_tile(&mut w, 10, 19, false, &mut rng()).unwrap();
        let cells: Vec<(i32, i32)> = (9..=11)
            .flat_map(|x| (18..=19).map(move |y| (x, y)))
            .collect();
        assert_all_gone(&w, &cells);
        assert!(kill.object_drops.is_empty(), "the altar drops nothing here");
    }

    #[test]
    fn w4_g34_altar_3x2_refuses_a_boulder_support() {
        // :49762-49771 — a Boulder under the altar's column refuses the
        // support (the altar must not sit on a trap boulder): the cascade
        // sweeps it. Without the boulder the intact altar survives.
        let mut w = cage_3x2_world(26);
        set_object_cell(&mut w, 10, 20, 138, 0, 0); // boulder 138 under the middle column
        let kill = kill_tile(&mut w, 12, 20, false, &mut rng()).unwrap();
        assert!(kill.object_drops.is_empty(), "the altar records no drop");
        let cells: Vec<(i32, i32)> = (9..=11)
            .flat_map(|x| (18..=19).map(move |y| (x, y)))
            .collect();
        assert_all_gone(&w, &cells);
        // Control: the same break without the boulder leaves the altar
        // standing (the C# arm is boulder-only).
        let mut w = cage_3x2_world(26);
        let _ = kill_tile(&mut w, 12, 20, false, &mut rng()).unwrap();
        assert!(
            w.tile(10, 18).is_some_and(|t| t.active() && t.kind == 26),
            "the intact altar survives without the boulder"
        );
    }

    // ---- W4-g34: the Check3x2 echo piles / fallen log / sandcastle ----

    #[test]
    fn w4_g34_echo_piles_3x2_drop_style_keyed_items() {
        // The echo piles (`WorldGen.cs:50072-50194`): the drop item is keyed
        // on the style index (648/705 fold the row in). Style 0 pins the
        // first arm of each table.
        for (kind, item) in [
            (647u16, 154i32), // rubblemaker echo, style 0 → bone 154
            (648, 195),       // large-pile echo, style 0 → 195
            (651, 195),       // plant-detritus echo, style 0 → 195
            (704, 501),       // fallen-log echo → Fallen Star 501
            (705, 276),       // oasis echo, style 0 → Cactus 276
            (706, 4144),      // terragrim-shrine echo → Terragrim 4144
        ] {
            let mut w = cage_3x2_world(kind);
            let kill = kill_tile(&mut w, 10, 19, false, &mut rng()).unwrap();
            assert_eq!(kill.object_drops.len(), 1, "kind {kind}");
            assert_eq!(kill.object_drops[0].tile_kind, kind);
            assert_eq!(kill.object_drops[0].item, Some(item), "kind {kind}");
        }
    }

    #[test]
    fn w4_g34_fallen_log_488_records_the_wood_stack_event() {
        // :50060-50062 — the fallen log drops wood 9 with a genRand stack count;
        // the core records the pile event (the app rolls the count). The log
        // stands on a grass family (:49744-49759) — dirt 2 below carries it.
        let mut w = object_world();
        for dx in 0..3 {
            for dy in 0..2 {
                set_object_cell(&mut w, 9 + dx, 18 + dy, 488, (dx * 18) as i16, (dy * 18) as i16);
            }
        }
        for x in 9..=11 {
            set_object_cell(&mut w, x, 20, 2, 0, 0); // dirt grass below
        }
        let kill = kill_tile(&mut w, 10, 19, false, &mut rng()).unwrap();
        assert!(
            kill.object_drops.is_empty(),
            "the wood rides the pile event"
        );
        assert_eq!(
            kill.pile_events,
            // `:50061` - `case 488: Item.NewItem(..., i * 16, j * 16, 32, 32,
            // 9, genRand.Next(10, 21))` spawns at the CHECKED cell. The check
            // that breaks the log is the one the `SquareTileFrame` walk
            // (`:81694-81705`) reaches FIRST - `(-1, -1)` = the log's
            // top-left (9, 18) - because the hit cell (10, 19) is already
            // cleared (`:64514-64519` clears before the framing call).
            vec![PileLootEvent { kind: 488, frame_x: 0, x: 9, y: 18 }]
        );
        // Control: a neighbouring break leaves the grass-supported log intact
        // (no support loss) and records no wood.
        let mut w = object_world();
        for dx in 0..3 {
            for dy in 0..2 {
                set_object_cell(&mut w, 9 + dx, 18 + dy, 488, (dx * 18) as i16, (dy * 18) as i16);
            }
        }
        for x in 9..=11 {
            set_object_cell(&mut w, x, 20, 2, 0, 0);
        }
        set_active(&mut w, 9, 17, 1);
        let kill = kill_tile(&mut w, 9, 17, false, &mut rng()).unwrap();
        assert!(
            kill.pile_events.iter().all(|p| p.kind != 488),
            "the intact log records no wood: {:?}",
            kill.pile_events
        );
        for dx in 0..3 {
            for dy in 0..2 {
                assert!(
                    w.tile(9 + dx, 18 + dy)
                        .is_some_and(|t| t.active() && t.kind == 488),
                    "the grass-supported log survives ({dx}, {dy})"
                );
            }
        }
    }

    #[test]
    fn w4_g34_fallen_log_488_dies_off_the_grass_family() {
        // :49744-49759 — the log stands only on the grass family; a stone
        // floor (the object_world default) refuses it, so the cascade sweeps
        // it when a nearby break re-frames it.
        let mut w = cage_3x2_world(488); // stone floor below — not grass
        let kill = kill_tile(&mut w, 12, 20, false, &mut rng()).unwrap();
        assert!(
            kill.pile_events.iter().any(|p| p.kind == 488),
            "the log dies off the grass and records its wood"
        );
        assert!(!w.tile(10, 18).is_some_and(|t| t.active() && t.kind == 488));
    }

    #[test]
    fn w4_g34_sandcastle_552_sweeps_but_drops_nothing() {
        // The sandcastle 552 has NO C# drop arm in Check3x2's destroy switch
        // (census: :49929-50361 carries no case 552) — the cascade sweeps the
        // cells but records no item.
        let mut w = cage_3x2_world(552);
        let kill = kill_tile(&mut w, 10, 19, false, &mut rng()).unwrap();
        let cells: Vec<(i32, i32)> = (9..=11)
            .flat_map(|x| (18..=19).map(move |y| (x, y)))
            .collect();
        assert_all_gone(&w, &cells);
        assert!(kill.object_drops.is_empty(), "the sandcastle drops nothing");
        assert!(kill.pile_events.is_empty());
    }

    // ---- W4-g34: the Check1x2Top bottle break-drop (research/204 §2) ----

    /// A hanging 1x2 bottle under a stone ceiling: ceiling (10, 16), bottle
    /// cells (10, 17)/(10, 18) with frames 0/18 (style 0).
    fn bottle_world(kind: u16) -> World {
        let mut w = object_world();
        set_object_cell(&mut w, 10, 16, 1, 0, 0); // stone ceiling anchor
        set_object_cell(&mut w, 10, 17, kind, 0, 0);
        set_object_cell(&mut w, 10, 18, kind, 0, 18);
        w
    }

    #[test]
    fn w4_g34_bottle_1x2_top_break_drops_the_bottle_item() {
        // `Check1x2Top` (`WorldGen.cs:47200-47271`): breaking a bottle cell
        // sweeps both and drops the bottle item at (trigger x, origin y).
        for (kind, item) in [
            (270u16, Some(1993i32)), // FireflyinaBottle
            (271, Some(2005)),       // LightningBuginaBottle
            (581, Some(4848)),       // LavaflyinaBottle
            (660, Some(5351)),       // ShimmerflyinaBottle
            (572, Some(4695)),       // SoulBottles style 0 → 4695 + 0
            (698, Some(5472)),       // DeadCellsDisplayJar
        ] {
            let mut w = bottle_world(kind);
            let kill = kill_tile(&mut w, 10, 18, false, &mut rng()).unwrap();
            assert_all_gone(&w, &[(10, 17), (10, 18)]);
            assert_eq!(kill.object_drops.len(), 1, "kind {kind}");
            assert_eq!(kill.object_drops[0].tile_kind, kind);
            // The drop is at (trigger x, origin y) = (10, 17).
            assert_eq!((kill.object_drops[0].x, kill.object_drops[0].y), (10, 17));
            assert_eq!(kill.object_drops[0].item, item, "kind {kind}");
        }
    }

    #[test]
    fn w4_g34_bottle_1x2_top_hangs_from_a_platform() {
        // :47200-47226 — the flag2 group (the bottles) accepts a platform
        // above as the anchor. The bottle survives on a platform ceiling.
        let mut w = object_world();
        set_object_cell(&mut w, 10, 16, 19, 0, 0); // platform anchor
        set_object_cell(&mut w, 10, 17, 270, 0, 0);
        set_object_cell(&mut w, 10, 18, 270, 0, 18);
        // A stone block beside the bottle's top cell: breaking it runs
        // check_1x2_top on the bottle (the 3x3 reaches (10, 17)).
        set_object_cell(&mut w, 11, 17, 1, 0, 0);
        let kill = kill_tile(&mut w, 11, 17, false, &mut rng()).unwrap();
        assert!(
            !kill.object_drops.iter().any(|d| d.tile_kind == 270),
            "the platform carries the bottle"
        );
        assert!(w.tile(10, 17).is_some_and(|t| t.active() && t.kind == 270));
        // Positive control: the same check MUST fire when the anchor is gone —
        // break the platform ceiling cell (the bottle's own support) and the
        // bottle dies with its 270 record. Without this, removing
        // `check_1x2_top` from the 3x3 dispatch would leave the test green.
        let kill = kill_tile(&mut w, 10, 16, false, &mut rng()).expect("the ceiling breaks");
        assert!(
            kill.object_drops.iter().any(|d| d.tile_kind == 270),
            "the anchor-less bottle drops: {:?}",
            kill.object_drops
        );
        assert!(
            w.tile(10, 17).is_some_and(|t| !t.active()),
            "the anchor-less bottle is gone"
        );
    }

    #[test]
    fn w4_g34_lantern_42_still_drops_via_by_tile() {
        // The lantern 42 keeps its style-0 drop through `by_tile` (136, the
        // Chain Lantern) — the rename to check_1x2_top preserves its record.
        let mut w = bottle_world(42);
        let kill = kill_tile(&mut w, 10, 18, false, &mut rng()).unwrap();
        assert_all_gone(&w, &[(10, 17), (10, 18)]);
        assert_eq!(kill.object_drops.len(), 1);
        assert_eq!(kill.object_drops[0].tile_kind, 42);
        assert_eq!(kill.object_drops[0].item, None, "the lantern resolves via by_tile");
        assert_eq!((kill.object_drops[0].x, kill.object_drops[0].y), (10, 17));
    }

    // ---- W4-g34: the Check2x2 water-cage break-drop (research/204 §2) ----

    /// A placed 2x2 water cage over the stone floor: origin (10, 18), cells
    /// x 10..=11, y 18..=19, frames `(dx*18, dy*18)` (style 0).
    fn cage_2x2_world(kind: u16) -> World {
        let mut w = object_world();
        for dx in 0..2 {
            for dy in 0..2 {
                set_object_cell(&mut w, 10 + dx, 18 + dy, kind, (dx * 18) as i16, (dy * 18) as i16);
            }
        }
        w
    }

    #[test]
    fn w4_g34_water_cage_2x2_break_drops_the_cage_item() {
        // `Check2x2`'s default branch (`WorldGen.cs:48865-49046`): breaking
        // any cell sweeps all four and drops the cage item at the trigger
        // cell. Every water-cage drop equals the placing item (`item: None`
        // → `by_tile`; the itemdata census pins 282→250 … 318→2441).
        for kind in [
            282u16, 505, 543, 598, 568, 569, 570, 288, 289, 290, 291, 292, 293, 294, 295, 360,
            580, 620, 521, 522, 523, 524, 525, 526, 527, 316, 317, 318,
        ] {
            let mut w = cage_2x2_world(kind);
            let kill = kill_tile(&mut w, 10, 19, false, &mut rng()).unwrap();
            let cells: Vec<(i32, i32)> = (10..=11)
                .flat_map(|x| (18..=19).map(move |y| (x, y)))
                .collect();
            assert_all_gone(&w, &cells);
            assert_eq!(kill.object_drops.len(), 1, "kind {kind}");
            assert_eq!(kill.object_drops[0].tile_kind, kind);
            // The trigger is the first surviving cell in SquareTileFrame
            // order around the hit (10, 19): (10, 18).
            assert_eq!((kill.object_drops[0].x, kill.object_drops[0].y), (10, 18));
            assert_eq!(kill.object_drops[0].item, None, "kind {kind}");
        }
    }

    #[test]
    fn w4_g34_jellyfish_bowl_2x2_break_drops_the_jar() {
        // The jellyfish bowls 316-318 (the animated-light cages, research/204
        // §3) drop their jar item on break — the placing items 2439/2440/2441
        // (pinned by the itemdata census); the record carries `item: None`
        // and the app resolves it via `by_tile`.
        for kind in [316u16, 317, 318] {
            let mut w = cage_2x2_world(kind);
            let kill = kill_tile(&mut w, 11, 18, false, &mut rng()).unwrap();
            assert_all_gone(&w, &[(10, 18), (10, 19), (11, 18), (11, 19)]);
            assert_eq!(kill.object_drops.len(), 1, "kind {kind}");
            assert_eq!(kill.object_drops[0].tile_kind, kind);
            assert_eq!(kill.object_drops[0].item, None);
            // The trigger is the first surviving cell in SquareTileFrame
            // order around the hit (11, 18): (10, 18).
            assert_eq!((kill.object_drops[0].x, kill.object_drops[0].y), (10, 18));
        }
    }

    // ---- W4-g34: the Palworld egg break-drop (the d105 task seed) ----

    #[test]
    fn w4_g34_chillet_egg_752_break_drops_the_egg_item() {
        // `Check2x2` case 752 (`WorldGen.cs:49045-49047`): `num14 = 6142`
        // (the Palworld Chillet Egg item). Breaking any cell of the placed
        // 2x2 sweeps all four and drops ONE 6142 at the trigger cell — the
        // egg has NO placing item (`itemdata` 6142 tile:None), so the
        // explicit check drop is the only drop (no per-cell double spawn:
        // 752 IS in `KILL_TILE_NO_CELL_DROP` (no per-cell case: `dropItem`
        // stays 0), and `by_tile(752)` finds nothing). Dispatch: the plain-break
        // group :85689-85691 falls to
        // `goto case 132` :85927 → Check2x2.
        let mut w = cage_2x2_world(752);
        let kill = kill_tile(&mut w, 10, 19, false, &mut rng()).unwrap();
        assert_all_gone(&w, &[(10, 18), (10, 19), (11, 18), (11, 19)]);
        assert_eq!(
            kill.object_drops,
            vec![ObjectDrop { prefix: None,
                style: 0, tile_kind: 752,
                x: 10,
                y: 18,
                item: Some(6142),
            }]
        );
    }

    #[test]
    fn w4_g34_digtoise_751_break_drops_the_sibling_item() {
        // `Check2x2` case 751 (`WorldGen.cs:49042-49044`): `num14 = 5667`
        // (the Palworld Digtoise item) — the sibling arm ported with the
        // Chillet egg. Same 2x2 sweep + trigger-cell drop position.
        let mut w = cage_2x2_world(751);
        let kill = kill_tile(&mut w, 11, 18, false, &mut rng()).unwrap();
        assert_all_gone(&w, &[(10, 18), (10, 19), (11, 18), (11, 19)]);
        assert_eq!(
            kill.object_drops,
            vec![ObjectDrop { prefix: None,
                style: 0, tile_kind: 751,
                x: 10,
                y: 18,
                item: Some(5667),
            }]
        );
    }

    #[test]
    fn w4_g34_egg_2x2_no_item_keeps_the_check_level_drop() {
        // B3-19 - `no_item` still sweeps the object and keeps the
        // `Check2x2`-level egg drop (only the hit cell's per-cell drop is
        // gated). Mining the floor under the left column cascades into
        // `Check2x2` (the support test :48920-48931 fails), the four cells
        // die, and the check-level record fires.
        let mut w = cage_2x2_world(752);
        let kill = kill_tile(&mut w, 10, 20, true, &mut rng()).unwrap();
        assert_all_gone(&w, &[(10, 18), (10, 19), (11, 18), (11, 19)]);
        assert_eq!(kill.object_drops.len(), 1, "the check-level egg drop");
        assert_eq!(kill.object_drops[0].tile_kind, 752);
        assert_eq!(
            kill.object_drops[0].item,
            Some(6142),
            "the egg's own `Check2x2` item (`:49045-49047`)"
        );
    }

    #[test]
    fn w4_g34_object_drop_spawn_center_matches_the_csharp_rects() {
        // The g78 centre-gap FIX-ONCE: `Item.NewItem`'s rect → centre
        // conversion (`Item.cs:49649-49651` — `center = (X + Width/2,
        // Y + Height/2)`). The record carries the rect TOP-LEFT in tile
        // coords; the helper resolves the pixel centre once for every
        // consumer. Rect census: 32x32 for the furniture/cage/object checks,
        // 16x16 for the doors (`DropDoorItem` :69414) + the on-table 1x1
        // per-cell drop (`KillTile_DropItems` :64584), 48x32 for the oasis
        // echo 705 (:49454) + the worm cages 391-394 (:49481).
        let at = |kind: u16, x: i32, y: i32| {
            ObjectDrop { prefix: None, style: 0, tile_kind: kind, x, y, item: None }.spawn_center_px()
        };
        // 32x32: +16/+16.
        assert_eq!(at(14, 10, 18), (176.0, 304.0), "the table");
        assert_eq!(at(275, 9, 17), (160.0, 288.0), "the big cage");
        assert_eq!(at(752, 10, 18), (176.0, 304.0), "the Chillet egg");
        assert_eq!(at(31, 99, 99), (1600.0, 1600.0), "the orb (top-left, not pre-centred)");
        // 16x16: +8/+8.
        assert_eq!(at(10, 9, 18), (152.0, 296.0), "the closed door");
        assert_eq!(at(11, 9, 18), (152.0, 296.0), "the open door");
        assert_eq!(at(78, 10, 19), (168.0, 312.0), "the on-table pot");
        // 48x32: +24/+16.
        assert_eq!(at(391, 10, 18), (184.0, 304.0), "the worm cage");
        assert_eq!(at(705, 10, 18), (184.0, 304.0), "the oasis echo");
        // Audit-v2 kt5-2 — the special rects the census used to skip:
        // 16x32 (+8/+16) for the Check1x2 390 (`:43461`) and the lamp 453
        // (`:37860`); the platter's 16x16 (+8/+8); the doll's 32x48 (+16/+24);
        // the rack's 48x64 (+24/+32); the rack furniture's 48x48 (+24/+24).
        assert_eq!(at(390, 10, 18), (168.0, 304.0), "the 1x2 390");
        assert_eq!(at(453, 10, 18), (168.0, 304.0), "the hanging lamp");
        assert_eq!(at(520, 10, 18), (168.0, 296.0), "the food platter");
        assert_eq!(at(470, 10, 18), (176.0, 312.0), "the display doll");
        assert_eq!(at(475, 10, 18), (184.0, 320.0), "the hat rack");
        let rack = ObjectDrop { prefix: None, style: 0, tile_kind: 471, x: 10, y: 18, item: Some(2699) };
        assert_eq!(rack.spawn_center_px(), (184.0, 312.0), "the rack furniture");
    }
    // ---- W4-g83 wire phase 2: the vine/seaweed checks ride the dispatch ----

    /// W4-g83 wiring witness (contract §2): `square_tile_frame`'s dispatch
    /// runs `CheckVines` on the non-solid `IsVine` arm after the cactus-80
    /// arm (`WorldGen.cs:82884-82887`) — a jungle vine under dirt converts
    /// to the plain vine, an unsupported mushroom vine dies — and the entry
    /// gate admits both WITHOUT a `frame_important` flag (the generated
    /// world's shape: C# never marks the 8 vine kinds frame-important).
    #[test]
    fn w4_g83_the_vine_check_rides_the_framing_dispatch() {
        let mut w = World::new("t".into(), 120, 120);
        assert!(w.frame_important.is_empty(), "no boot flags — the gate exception carries");
        let put = |w: &mut World, x: i32, y: i32, kind: u16| {
            let i = w.index(x, y);
            w.tiles[i] = Tile { kind, flags: FLAG_ACTIVE, ..Default::default() };
        };
        // The conversion: 62 under dirt 2 → 52 (the plain arm of the ladder).
        put(&mut w, 60, 60, 2);
        put(&mut w, 60, 61, 62);
        let _ = square_tile_frame_default(&mut w, 60, 61, &mut rng());
        assert_eq!(w.tile(60, 61).unwrap().kind, 52, "the dispatch converted 62 → 52");
        // The support kill: 528 under stone 1 dies (no family flag).
        let mut w2 = World::new("t".into(), 120, 120);
        let put2 = |w: &mut World, x: i32, y: i32, kind: u16| {
            let i = w.index(x, y);
            w.tiles[i] = Tile { kind, flags: FLAG_ACTIVE, ..Default::default() };
        };
        put2(&mut w2, 60, 60, 1);
        put2(&mut w2, 60, 61, 528);
        let _ = square_tile_frame_default(&mut w2, 60, 61, &mut rng());
        assert!(!w2.tile(60, 61).unwrap().active(), "the dispatch killed the unsupported 528");
    }

    /// W4-g83 stream witness (contract §2): the case-549 arm's tip re-rolls
    /// (`WorldGen.cs:59193`/`:59204`) consume the CALLER's active `genRand`
    /// stream — the twin replay proves the exact draw order (the 549 ABOVE
    /// is visited first in the row-major 3×3 walk and re-rolls `Next(7,13)`,
    /// then the centre re-rolls `Next(1,8)`), and `world.frame_rng` (the
    /// variant-reset stream) is NOT the source: it is seeded differently
    /// and the frames still match the caller-stream twin.
    #[test]
    fn w4_g83_the_seaweed_tip_rerolls_draw_the_callers_genrand() {
        let mut w = World::new("t".into(), 120, 120);
        // The 549 frame-important bit (Main.cs:7373, boot_statics) — the
        // generated world carries it, so `after_edit`'s cosmetic reframe
        // keeps the tip columns the check wrote.
        w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        w.frame_important[549] = true;
        // The water column (4 deep so BOTH 549 cells pass the 3-cell gate).
        for y in 57..=60 {
            let i = w.index(60, y);
            w.tiles[i].liquid = 255;
        }
        let i = w.index(60, 61);
        w.tiles[i] = Tile { kind: 53, flags: FLAG_ACTIVE, ..Default::default() };
        for y in [59, 60] {
            let i = w.index(60, y);
            w.tiles[i].kind = 549;
            w.tiles[i].flags |= FLAG_ACTIVE;
            w.tiles[i].frame_x = 0; // stale lone columns — both re-roll
        }
        // frame_rng seeded DIFFERENTLY: if the tip drew it, the twin mismatch.
        w.frame_rng = UnifiedRandom::new(999);
        let mut rng = UnifiedRandom::new(7);
        let _ = square_tile_frame_default(&mut w, 60, 60, &mut rng);
        // The twin: the walk visits (60,59) before (60,60) (row-major).
        let mut twin = UnifiedRandom::new(7);
        let above_fx = (twin.next_range(7, 13) * 18) as i16; // below-same arm
        let centre_fx = (twin.next_range(1, 8) * 18) as i16; // above-same arm
        assert_eq!(w.tile(60, 59).unwrap().frame_x, above_fx, "the above cell's tip");
        assert_eq!(w.tile(60, 60).unwrap().frame_x, centre_fx, "the centre's tip");
        assert_eq!(rng, twin, "the dispatch consumed EXACTLY the caller stream's prefix");
    }
    /// W4-g85 — the drop-switch census fix (`WorldGen.cs:54774-54847`):
    /// tile 12 is the Heart/Life Crystal object (drops 29, NO roll, NO
    /// flags), 639 the Mana Crystal (109), 696 the replica (5469 orb /
    /// 5470 heart by the frameX >= 36 bit); only case 31 raises the smash
    /// flag + counter. The pre-fix port rolled the 5-way table for 12 and
    /// counted every kind — both wrong against the C# switch.
    #[test]
    fn w4_g85_the_orb_drop_switch_is_four_cases_not_one_table() {
        use crate::worldgen::evil::add_shadow_orb;
        let mut w = World::new("t".into(), 200, 200);
        for x in 0..200 {
            for y in 0..200 {
                let i = w.index(x, y);
                w.tiles[i] = crate::tile::Tile { kind: 1, ..Default::default() };
                w.tiles[i].flags |= crate::tile::FLAG_ACTIVE;
            }
        }
        w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        for k in [12usize, 31, 639, 696] {
            w.frame_important[k] = true;
        }
        // A 2x2 of `kind` with the orb frame layout (the AddShadowOrb
        // writes, re-keyed): frames 0/18 (+36 for the crimson half).
        let place = |w: &mut World, kind: u16, ox: i32, oy: i32, crimson: bool| {
            let num: i16 = if crimson { 36 } else { 0 };
            for (dx, dy, fx, fy) in
                [(0, 0, num, 0), (1, 0, 18 + num, 0), (0, 1, num, 18), (1, 1, 18 + num, 18)]
            {
                let t = w.tile_mut(ox + dx, oy + dy).unwrap();
                t.flags |= crate::tile::FLAG_ACTIVE;
                t.kind = kind;
                t.frame_x = fx;
                t.frame_y = fy;
            }
        };
        // Tile 12 → the Life Crystal 29; the flags stay down.
        place(&mut w, 12, 20, 20, false);
        let kill = super::kill_tile(&mut w, 20, 20, false, &mut rng()).expect("the 12 break");
        assert_eq!(kill.object_drops.first().unwrap().item, Some(29));
        assert!(!w.shadow_orb_smashed, "12 never arms the goblin rolls");
        assert_eq!(w.shadow_orb_count, 0);
        // W4-g85 round 2 — `:54885` is INSIDE case 31: the 12 break never
        // queues the progression-7 notify (c36's unconditional set would).
        assert!(!w.orb_smash_notify_pending, "12 never fires SMASHING_POPPET");
        // Tile 639 → 109, flags still down.
        place(&mut w, 639, 40, 20, false);
        let kill = super::kill_tile(&mut w, 40, 20, false, &mut rng()).expect("the 639 break");
        assert_eq!(kill.object_drops.first().unwrap().item, Some(109));
        assert!(!w.shadow_orb_smashed);
        assert!(!w.orb_smash_notify_pending, "639 never fires it either");
        // Tile 696 orb half → 5469; crimson half → 5470; flags still down.
        place(&mut w, 696, 60, 20, false);
        let kill = super::kill_tile(&mut w, 60, 20, false, &mut rng()).expect("the 696 break");
        assert_eq!(kill.object_drops.first().unwrap().item, Some(5469));
        place(&mut w, 696, 80, 20, true);
        let kill = super::kill_tile(&mut w, 80, 20, false, &mut rng()).expect("the 696 heart break");
        assert_eq!(kill.object_drops.first().unwrap().item, Some(5470));
        assert!(!w.shadow_orb_smashed, "the replica never counts");
        assert_eq!(w.shadow_orb_count, 0);
        assert!(!w.orb_smash_notify_pending, "the replica never fires it");
        // Tile 31 crimson half → the forced Undertaker 800 + the flags.
        add_shadow_orb(&mut w, 100, 100, true);
        let kill = super::kill_tile(&mut w, 99, 99, false, &mut rng()).expect("the heart break");
        assert_eq!(kill.object_drops.first().unwrap().item, Some(800));
        assert!(w.shadow_orb_smashed, "31 arms the flag");
        assert_eq!(w.shadow_orb_count, 1);
        // W4-g85 round 2 — the case-31 smash queues the progression-7
        // notify (`:54885`); the app's break_tile drain takes it.
        assert!(w.orb_smash_notify_pending, "31 fires SMASHING_POPPET");
        assert!(std::mem::take(&mut w.orb_smash_notify_pending), "the drain");
        assert!(!w.orb_smash_notify_pending, "taken once");
        // W4-g85 final — the summon-half selector: the crimson smash
        // records its bit (`:54719-54724`'s flag), the corruption smash clears it.
        assert!(w.orb_smash_crimson, "the heart smash is the Brain half");
        add_shadow_orb(&mut w, 140, 100, false);
        let kill = super::kill_tile(&mut w, 139, 99, false, &mut rng()).expect("the orb break");
        // The roll is no longer discarded: with the flag armed the corruption
        // arm draws its 5-way table (`WorldGen.cs:54802-54844`) — 96 Musket /
        // 64 Vilethorn / 162 Ball O' Hurt / 115 Shadow Orb / 111 Band of
        // Starpower — never the forced 800 of the `!shadowOrbSmashed` override.
        let item = kill.object_drops.first().and_then(|d| d.item);
        assert!(
            matches!(item, Some(96 | 64 | 162 | 115 | 111)),
            "the corruption arm's roll: {item:?}"
        );
        assert_ne!(item, Some(800), "the override is off on the second smash");
        assert!(!w.orb_smash_crimson, "the orb smash is the EoW half");
        assert_eq!(w.shadow_orb_count, 2, "both 31 breaks counted");
    }

    /// B3-8 — `WorldGen.CheckOrb` (`WorldGen.cs:54713-54757`): the Life (12)
    /// and Mana (639) crystals need `SolidTileAllowBottomSlope` under each
    /// column, and the integrity scan uses `nactive()` (an actuated cell is
    /// broken). The port used to scan only the four object cells, leaving a
    /// floating crystal that never dropped.
    #[test]
    fn b3_8_crystals_need_ground_and_use_nactive() {
        fn place_2x2(w: &mut World, kind: u16) {
            for (dx, dy, fx, fy) in
                [(0, 0, 0i16, 0i16), (1, 0, 18, 0), (0, 1, 0, 18), (1, 1, 18, 18)]
            {
                set_object_cell(w, 9 + dx, 18 + dy, kind, fx, fy);
            }
        }
        // Grounded: intact (no plan).
        for kind in [12u16, 639] {
            let mut w = object_world();
            place_2x2(&mut w, kind);
            assert!(check_orb(&mut w, 9, 18, &mut rng()).is_none(), "kind {kind} grounded");
        }
        // Ground removed under one column → the whole 2x2 breaks and drops.
        for (kind, item) in [(12u16, 29i32), (639, 109)] {
            let mut w = object_world();
            place_2x2(&mut w, kind);
            *w.tile_mut(9, 20).unwrap() = Tile::default();
            let plan = check_orb(&mut w, 9, 18, &mut rng()).expect("floating crystal breaks");
            assert_eq!(plan.drop.unwrap().item, Some(item), "kind {kind} drop");
        }
        // An actuated support cell is NOT support (`!tile.inActive()`).
        let mut w = object_world();
        place_2x2(&mut w, 12);
        w.tile_mut(9, 20).unwrap().flags |= crate::tile::FLAG_INACTIVE;
        assert!(check_orb(&mut w, 9, 18, &mut rng()).is_some(), "actuated ground breaks");
        // An actuated OBJECT cell is broken too (`!tile.nactive()`).
        let mut w = object_world();
        place_2x2(&mut w, 639);
        w.tile_mut(10, 19).unwrap().flags |= crate::tile::FLAG_INACTIVE;
        assert!(check_orb(&mut w, 9, 18, &mut rng()).is_some(), "actuated crystal cell breaks");
        // The C# integrity scan reads only `nactive` + type (`WorldGen.cs:54713-54757`):
        // a cell with a WRONG frame on an intact orb must NOT break — the port
        // deliberately keeps no frame compare.
        let mut w = object_world();
        place_2x2(&mut w, 12);
        w.tile_mut(10, 18).unwrap().frame_x = 36;
        assert!(
            check_orb(&mut w, 9, 18, &mut rng()).is_none(),
            "the scan ignores the frames"
        );
        // The drop is recorded at the ORIGIN, not the trigger: a break probed
        // from the bottom-right cell still spawns at (origin_x, origin_y)
        // (`WorldGen.cs:54779-54784`).
        let mut w = object_world();
        place_2x2(&mut w, 12);
        *w.tile_mut(9, 20).unwrap() = Tile::default();
        let plan = check_orb(&mut w, 10, 19, &mut rng()).expect("the right-bottom probe breaks");
        let drop = plan.drop.unwrap();
        assert_eq!((drop.x, drop.y), (9, 18), "the drop sits at the origin");
    }

    /// B3-SAP - `WorldGen.Check1x2`'s sapling-20 arm (`WorldGen.cs:43818-43873`):
    /// the ground below the column selects the frameX band; a mismatch
    /// re-rolls `54*band + genRand.Next(3)*18` on both cells, an unexpected
    /// (but supported) ground destroys the sapling, and the matching ground
    /// keeps it intact.
    #[test]
    fn b3_sap_sapling20_ground_band_switch_and_reroll() {
        fn sapling(w: &mut World, ground: u16) {
            set_object_cell(w, 9, 17, 20, 0, 0);
            set_object_cell(w, 9, 18, 20, 0, 18);
            set_active(w, 9, 19, ground);
        }
        // Matching band (dirt 2 -> band 0): intact, no reroll.
        let mut w = object_world();
        sapling(&mut w, 2);
        assert!(
            check_1x2(&mut w, 9, 18, 20, &mut rng()).is_none(),
            "matching ground keeps the sapling"
        );
        assert_eq!(w.tile(9, 17).unwrap().frame_x, 0);
        // Wrong band (jungle grass 60 -> band 2): intact, both frameX re-roll.
        let mut w = object_world();
        sapling(&mut w, 60);
        assert!(
            check_1x2(&mut w, 9, 18, 20, &mut rng()).is_none(),
            "wrong band re-rolls, does not break"
        );
        let fx = w.tile(9, 17).unwrap().frame_x;
        assert!(
            [108, 126, 144].contains(&(fx as i32)),
            "54*2 + Next(3)*18, got {fx}"
        );
        assert_eq!(w.tile(9, 18).unwrap().frame_x, fx, "both cells re-roll");
        // Unexpected but solid ground (stone 1): destroyed.
        let mut w = object_world();
        sapling(&mut w, 1);
        let plan = check_1x2(&mut w, 9, 18, 20, &mut rng()).expect("wrong ground breaks");
        assert_eq!(plan.drop.unwrap().tile_kind, 20);
        // Audit-v2 kt5-12 — `Check1x2` spawns nothing for the sapling 20
        // (`WorldGen.cs:43879-43938`; the registry refuses Acorn for 20), so a
        // Some(item) record here would be wrong.
        assert_eq!(plan.drop.unwrap().item, None, "a sapling drops no item");
    }

    /// c27678/c27679 - the gem/vanity tree saplings 590/595/615 spawn no
    /// `Item.NewItem` in `Check1x2` (`WorldGen.cs:43879-43938`) and sit in
    /// `KillTile_GetItemDrops`' empty-break group (`:66649`/`:66653`/`:66672`
    /// → `:66726`): a break emits NO `ObjectDrop` (the app would otherwise
    /// resolve the placing seed 4851/4871/4907 through `by_tile`).
    #[test]
    fn c27678_sapling_590_595_615_emit_no_object_drop() {
        for kind in [590u16, 595, 615] {
            let mut w = object_world();
            set_object_cell(&mut w, 9, 17, kind, 0, 0);
            set_object_cell(&mut w, 9, 18, kind, 0, 18);
            // No floor: the column breaks.
            *w.tile_mut(9, 19).unwrap() = Tile::default();
            let plan = check_1x2(&mut w, 9, 18, kind, &mut rng())
                .unwrap_or_else(|| panic!("kind {kind} breaks"));
            assert!(plan.drop.is_none(), "kind {kind}: no ObjectDrop");
            assert!(!plan.cells.is_empty(), "kind {kind}: cells still swept");
        }
    }

    /// B3-11 - `WorldGen.Check3x3`'s bottom-support arm (`:53654-53668`):
    /// every member of the literal group must pop when its floor dies, and
    /// the support judge is `SolidTileAllowBottomSlope` — solid-top and a
    /// proper platform top count, actuation does not.
    #[test]
    fn b3_11_the_full_3x3_bottom_group_needs_ground() {
        fn place_3x3(w: &mut World, kind: u16) {
            for (l, fy) in [(17, 0i16), (18, 18), (19, 36)] {
                for (k, fx) in [(9, 0i16), (10, 18), (11, 36)] {
                    set_object_cell(w, k, l, kind, fx, fy);
                }
            }
        }
        // The full `Check3x3` bottom-support group (`WorldGen.cs:53654`):
        // 106/212/219/220/228/231/243/247/283, 300-308, 354/355/499/406/412/
        // 452/455/491/642/733. Every member breaks with no floor and records
        // its `ObjectDrop`; the item table is the C# switch (`:53699-53807`),
        // 231's larva arm spawning gore 300/301/302 + `SpawnOnPlayer(222)`
        // with no item (`:53770-53798`).
        for (kind, item) in [
            (106u16, Some(363i32)),
            (212, Some(951)),
            (219, Some(997)),
            (220, Some(998)),
            (228, Some(1120)),
            (231, None),
            (243, Some(1430)),
            (247, Some(1551)),
            (283, Some(2172)),
            (300, Some(2192)),
            (301, Some(2193)),
            (302, Some(2194)),
            (303, Some(2195)),
            (304, Some(2196)),
            (305, Some(2197)),
            (306, Some(2198)),
            (307, Some(2203)),
            (308, Some(2204)),
            (354, Some(2999)),
            (355, Some(3000)),
            (499, Some(4142)),
            (406, Some(3365)),
            (412, Some(3549)),
            (452, Some(3742)),
            (455, Some(3747)),
            (491, Some(4076)),
            (642, Some(5296)),
            (733, Some(5113)),
        ] {
            let mut w = object_world();
            place_3x3(&mut w, kind);
            // Dispatch: before B3-11 these kinds returned `None` here even
            // with the floor gone.
            assert!(
                check_object(&mut w, 9, 17, &mut rng(), false, &|_, _| false).is_none(),
                "kind {kind} supported"
            );
            // Solid-top platform counts as support (`tileSolidTop` ground).
            let mut w2 = object_world();
            place_3x3(&mut w2, kind);
            *w2.tile_mut(10, 20).unwrap() =
                Tile { kind: 19, frame_x: 0, ..Default::default() };
            w2.tile_mut(10, 20).unwrap().flags |= crate::tile::FLAG_ACTIVE;
            assert!(
                check_object(&mut w2, 9, 17, &mut rng(), false, &|_, _| false).is_none(),
                "kind {kind} on a solid-top platform"
            );
            // A platform's proper top frame survives its top slope
            // (`:70180` platform arm).
            w2.tile_mut(10, 20).unwrap().set_slope(1);
            assert!(
                solid_tile_allow_bottom_slope(&w2, 10, 20),
                "kind {kind}: a proper platform top supports"
            );
            // Actuated ground is not support (`!tile.inActive()`).
            w2.tile_mut(10, 20).unwrap().set_slope(0);
            w2.tile_mut(10, 20).unwrap().flags |= crate::tile::FLAG_INACTIVE;
            assert!(
                !solid_tile_allow_bottom_slope(&w2, 10, 20),
                "kind {kind}: actuated ground does not support"
            );
            // Floor actually removed → dispatch produces the break plan.
            let mut w3 = object_world();
            place_3x3(&mut w3, kind);
            *w3.tile_mut(10, 20).unwrap() = Tile::default();
            let plan = check_object(&mut w3, 9, 17, &mut rng(), false, &|_, _| false)
                .unwrap_or_else(|| panic!("kind {kind} must break with no floor"));
            assert_eq!(plan.drop.unwrap().item, item, "kind {kind} drop");
        }
    }

    /// Bug 21 — `PlantCheck` (`WorldGen.cs:82050-82116`): breaking the dirt
    /// under a surface plant takes the plant with it instead of leaving it
    /// floating. The dirt cell dies first, then `SquareTileFrame`'s plant arm
    /// sees the missing support and kills the tuft.
    #[test]
    fn bug21_the_dirt_break_takes_the_surface_plant() {
        let mut w = ground_world();
        set_active(&mut w, 10, 20, 0); // dirt
        set_active(&mut w, 10, 19, 3); // short grass plant
        let kill = kill_tile_rng(&mut w, 10, 20, false).expect("the dirt break");
        assert_eq!(kill.kind, 0);
        assert!(
            !w.tile(10, 19).is_some_and(|t| t.active()),
            "the plant above broke with the dirt"
        );
    }

    /// Bug 21 — a plant whose ground merely changed flavour (dirt -> jungle
    /// mud) re-flavours instead of dying (`PlantCheck_TryGetNewType`).
    #[test]
    fn bug21_the_plant_refits_a_changed_ground() {
        let mut w = ground_world();
        set_active(&mut w, 10, 20, 60); // jungle grass
        set_active(&mut w, 10, 19, 3); // forest grass plant
        let _ = kill_tile_rng(&mut w, 11, 20, false).expect("a neighbouring break");
        let plant = w.tile(10, 19).copied().expect("the plant cell");
        assert!(plant.active(), "the plant survives");
        assert_eq!(plant.kind, 61, "forest grass re-flavours to jungle grass 61");
    }

    /// Bug 22 — `CheckSign` (`WorldGen.cs:43986`): one hit on a 2x2
    /// tombstone kills all four cells, removes its `Sign` record and records
    /// exactly one tombstone item drop.
    #[test]
    fn bug22_the_grave_breaks_as_one_2x2_and_drops_one_item() {
        let mut w = object_world();
        for x in [10, 11] {
            for y in [18, 19] {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 85,
                    frame_x: if x == 10 { 0 } else { 18 },
                    frame_y: if y == 18 { 0 } else { 18 },
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.signs.push(Some(crate::wld::sections::WldSign {
            text: "Tester was slain...".into(),
            x: 10,
            y: 18,
        }));
        let kill = kill_tile_rng(&mut w, 11, 19, false).expect("the grave break");
        for x in [10, 11] {
            for y in [18, 19] {
                assert!(
                    !w.tile(x, y).is_some_and(|t| t.active()),
                    "the whole 2x2 is gone at ({x},{y})"
                );
            }
        }
        assert!(w.signs.is_empty(), "Sign.KillSign removed the epitaph record");
        let drops: Vec<_> = kill
            .object_drops
            .iter()
            .filter(|d| d.tile_kind == 85)
            .collect();
        assert_eq!(drops.len(), 1, "one object drop for the whole grave");
        assert_eq!(drops[0].item, Some(321), "style-0 tombstone item");
        // `:44141` - the tombstone arm spawns at the CHECKED cell
        // (`Item.NewItem(..., x * 16, y * 16, ..., 321)`). `CheckSign` runs
        // from the first framed cell of the 2x2: the `SquareTileFrame` walk
        // (`:81694-81705`) starts at `(-1, -1)` = the grave's top-left
        // (10, 18) after the hit cell (11, 19) is cleared, so that is the
        // trigger cell the C# reads.
        assert_eq!(
            (drops[0].x, drops[0].y),
            (10, 18),
            "the drop rides the CheckSign trigger (the framed top-left)"
        );
    }

    /// Bug 22 — the style-6+ rich gravestone drops its own item id pair.
    #[test]
    fn bug22_the_rich_grave_picks_its_style_item() {
        let mut w = object_world();
        for x in [10, 11] {
            for y in [18, 19] {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 85,
                    frame_x: (if x == 10 { 0 } else { 18 }) + 6 * 36,
                    frame_y: if y == 18 { 0 } else { 18 },
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        let kill = kill_tile_rng(&mut w, 10, 18, false).expect("the rich grave break");
        assert_eq!(
            kill.object_drops
                .iter()
                .find(|d| d.tile_kind == 85)
                .and_then(|d| d.item),
            Some(3229),
            "style 6 -> Rich Gravestone 3229"
        );
    }

    /// Bug 23 — `CactusFrame` (`WorldGen.cs:56899`): the middle cell of
    /// a two-armed cactus column gets the connection sprite (90/36), not the
    /// single-tile 0/0.
    #[test]
    fn bug23_the_cactus_middle_cell_gets_the_connection_frames() {
        let mut w = ground_world();
        w.frame_important[80] = true;
        // A 5-tall cactus column at x=15, plus both side arms at mid height.
        for y in 10..=14 {
            set_active(&mut w, 15, y, 80);
        }
        set_active(&mut w, 15, 15, 53); // the sand base
        set_active(&mut w, 14, 12, 80);
        set_active(&mut w, 16, 12, 80);
        let _ = square_tile_frame_default(&mut w, 15, 12, &mut rng());
        let mid = w.tile(15, 12).copied().expect("the middle cell");
        assert_eq!(
            (mid.frame_x, mid.frame_y),
            (90, 36),
            "both arms + trunk below selects the connection piece"
        );
        // The bare top cell keeps the single-tile 0/0 start. A 3x3 call at
        // (15, 11) actually reaches row 10 (the (15, 12) call above only
        // walks rows 11..13).
        let _ = square_tile_frame_default(&mut w, 15, 11, &mut rng());
        let top = w.tile(15, 10).copied().expect("the top cell");
        assert_eq!((top.frame_x, top.frame_y), (0, 0));
    }

    // ---- B3-1 / B3-2 / B3-4: chest reframe, TE item drops, support gate ----

    /// Places a chest 2x2 at `(x, y)` (`kind` 21 or 467) with the canonical
    /// style frames: `frameX = style*36 + dx*18`, `frameY = dy*18`.
    fn set_chest(w: &mut World, x: i32, y: i32, kind: u16, style: i32) {
        for dx in 0..2 {
            for dy in 0..2 {
                set_object_cell(
                    w,
                    x + dx,
                    y + dy,
                    kind,
                    (style * 36 + dx * 18) as i16,
                    (dy * 18) as i16,
                );
            }
        }
    }

    /// B3-1 — `CheckChest` compares `frameX / 18 % 2` per cell, not the raw
    /// frame (`WorldGen.cs:58536-58540`). Every styled chest (style >= 1)
    /// used to fail the raw compare on its first reframe and die, dropping
    /// the style-0 item. A neighbour break that reframes the chest now
    /// leaves it standing and produces no drop.
    #[test]
    fn b3_1_styled_chests_survive_the_reframe() {
        for style in [1, 2, 3, 5, 18, 23] {
            let mut w = object_world();
            set_chest(&mut w, 10, 18, 21, style);
            // Break the floor beside the chest: the 3x3 `SquareTileFrame`
            // reaches the right column cell (11, 19) and runs `CheckChest`.
            let kill = kill_tile_rng(&mut w, 12, 20, false).unwrap();
            assert_eq!(kill.kind, 1);
            assert!(
                kill.object_drops.is_empty(),
                "style {style} must not drop as style 0"
            );
            for x in 10..=11 {
                for y in 18..=19 {
                    let t = w.tile(x, y).expect("chest cell");
                    assert!(t.active() && t.kind == 21, "style {style} ({x}, {y})");
                }
            }
            assert!(w.tile(12, 20).is_some_and(|t| !t.active()), "the hit block");
            // Positive control: the dispatch route must be live. The floor
            // cell under the chest cannot be hit directly (`CheckTileBreakability`
            // :63028-63029 refuses it: num == 2), so it is cleared and the
            // neighbour floor break at (9, 20) frames the chest cell (10, 19) —
            // `CheckChest`'s support arm refuses to keep it and the chest pops
            // with its record.
            let mut w = object_world();
            set_chest(&mut w, 10, 18, 21, style);
            clear_cell(&mut w, 10, 20);
            let kill = kill_tile_rng(&mut w, 9, 20, false).unwrap();
            assert_eq!(kill.kind, 1);
            assert!(
                kill.object_drops.iter().any(|d| d.tile_kind == 21),
                "style {style}: the unsupported chest drops"
            );
            for x in 10..=11 {
                for y in 18..=19 {
                    assert!(
                        w.tile(x, y).is_some_and(|t| !t.active()),
                        "style {style}: ({x}, {y}) gone"
                    );
                }
            }
        }
    }

    /// B3-2 helper — a one-slot TE at `(x, y)` holding `item_kind`.
    fn te_item(w: &mut World, kind: TeKind, x: i32, y: i32, item_kind: u16) {
        let id = w.tile_entities.place_unchecked(kind, x as i16, y as i16);
        w.tile_entities.by_id_mut(id).unwrap().data =
            TeData::Item(Some(crate::tile_entities::TeItem {
                kind: item_kind,
                prefix: 0,
                stack: 1,
            }));
    }

    /// c27539/c27540 — the TE `DropItem` arms carry `item.prefix` to the
    /// spawn (`TEItemFrame.cs:64`, `TEFoodPlatter.cs:65`, `TEWeaponsRack.cs:131`,
    /// `TEDeadCellsDisplayJar.cs:64`); a reforged stored item must keep it.
    #[test]
    fn c27539_te_item_break_carries_stored_prefix() {
        let cases: &[(u16, TeKind, i32, i32, i32)] = &[
            (395, TeKind::ItemFrame, 18, 2, 2),
            (471, TeKind::WeaponsRack, 17, 3, 3),
            (520, TeKind::FoodPlatter, 19, 1, 1),
            (698, TeKind::DeadCellsDisplayJar, 18, 1, 2),
        ];
        for &(kind, te, ay, wdt, hgt) in cases {
            let mut w = object_world();
            for dx in 0..wdt {
                for dy in 0..hgt {
                    set_object_cell(
                        &mut w,
                        10 + dx,
                        ay + dy,
                        kind,
                        (dx * 18) as i16,
                        (dy * 18) as i16,
                    );
                }
            }
            te_item(&mut w, te, 10, ay, 1234);
            if let TeData::Item(Some(it)) = &mut w
                .tile_entities
                .get_at_mut(10, ay as i16)
                .expect("the placed TE")
                .data
            {
                it.prefix = 42;
            }
            let kill = kill_tile_rng(&mut w, 10, ay, false).unwrap();
            assert_eq!(
                kill.object_drops[0].prefix,
                Some(42),
                "kind {kind}: the stored prefix rides ObjectDrop::prefix"
            );
        }
    }

    /// B3-2 — `KillTile`'s item-frame/rack/platter/jar arms
    /// (`WorldGen.cs:64284-64319`): a hit on a stocking TE drops the stored
    /// item, empties the slot and returns WITHOUT breaking the tile. The
    /// entity stays (`this.item = new Item()`), so the frame accepts its next
    /// item; the next hit on the now-empty object breaks it normally.
    #[test]
    fn b3_2_item_frames_return_their_item_and_keep_the_tile() {
        // (kind, width, height, anchor y, item)
        let cases: &[(u16, i32, i32, i32, u16)] = &[
            (395, 2, 2, 18, 123),
            (471, 3, 3, 17, 1234),
            (520, 1, 1, 19, 1235),
            (698, 1, 2, 18, 1236),
        ];
        let te_kinds = [
            TeKind::ItemFrame,
            TeKind::WeaponsRack,
            TeKind::FoodPlatter,
            TeKind::DeadCellsDisplayJar,
        ];
        for (&(kind, wdt, hgt, ay, item), te) in cases.iter().zip(te_kinds) {
            let mut w = object_world();
            for dx in 0..wdt {
                for dy in 0..hgt {
                    set_object_cell(
                        &mut w,
                        10 + dx,
                        ay + dy,
                        kind,
                        (dx * 18) as i16,
                        (dy * 18) as i16,
                    );
                }
            }
            te_item(&mut w, te, 10, ay, item);
            let kill = kill_tile_rng(&mut w, 10, ay, false).unwrap();
            assert_eq!(kill.kind, kind, "kind {kind}");
            assert!(kill.survived, "kind {kind}: the tile stands");
            assert!(
                w.tile(10, ay).is_some_and(|t| t.active() && t.kind == kind),
                "kind {kind}: the hit cell survived"
            );
            // `DropItem()` empties the slot but keeps the entity
            // (`TEItemFrame.cs:64-66`), so the frame accepts its next item.
            let kept = w
                .tile_entities
                .get_at(10, ay as i16)
                .expect("kind {kind}: the entity stays");
            assert!(
                matches!(&kept.data, TeData::Item(None)),
                "kind {kind}: the slot is emptied, not the entity removed"
            );
            assert_eq!(kill.object_drops.len(), 1, "kind {kind}");
            assert_eq!(kill.object_drops[0].item, Some(i32::from(item)));
            assert_eq!(
                (kill.object_drops[0].x, kill.object_drops[0].y),
                (10, ay),
                "kind {kind}: the drop at the TE anchor"
            );
            // The emptied frame now breaks on the next hit; 395/471 hand the
            // furniture back through `anchor_teardown` (3270 / 2699), the
            // platter/jar through their per-cell / `check_1x2_top` arms.
            let second = kill_tile_rng(&mut w, 10, ay, false).unwrap();
            assert!(!second.survived, "kind {kind}: the emptied one breaks");
            assert!(
                w.tile(10, ay).is_some_and(|t| !t.active()),
                "kind {kind}: the emptied tile is gone"
            );
            // The emptied container's furniture item: 395/471 hand it back
            // through `anchor_teardown`, 520 rides the per-cell
            // `KillTile_GetItemDrops` `case 520` (:66098-66100, resolved
            // app-side from the hit record) and 698 through `check_1x2_top`.
            let furniture = match kind {
                395 => 3270,
                471 => 2699,
                520 => 4326,
                698 => 5472,
                _ => unreachable!(),
            };
            if kind == 520 {
                assert_eq!(second.kind, 520, "the platter's hit record");
                assert!(
                    second.object_drops.iter().all(|d| d.item != Some(furniture)),
                    "the platter item resolves app-side, not as an ObjectDrop"
                );
            } else {
                // Exactly ONE furniture item for the whole object: the C#
                // `CheckSign`/`Framing_CheckTile` clears the region and then
                // spawns a single `NewItem` (`WorldGen.cs:44184`,
                // `TEWeaponsRack.cs:122`).
                assert_eq!(
                    second
                        .object_drops
                        .iter()
                        .filter(|d| d.item == Some(furniture))
                        .count(),
                    1,
                    "kind {kind}: exactly one furniture item"
                );
                assert_eq!(
                    second.object_drops.len(),
                    1,
                    "kind {kind}: the furniture drop is the only drop"
                );
            }
            // The region is cleared in the same teardown, so no leftover
            // cell can be hit and drop the furniture a second time.
            for dx in 0..wdt {
                for dy in 0..hgt {
                    assert!(
                        w.tile(10 + dx, ay + dy).is_some_and(|t| !t.active()),
                        "kind {kind}: region cell ({}, {}) cleared",
                        10 + dx,
                        ay + dy
                    );
                }
            }
            // The rack's 48x48 furniture rect centres at +24/+24
            // (`TEWeaponsRack.cs:122`); the frame's 32x32 at +16/+16
            // (`WorldGen.cs:44184`).
            if kind == 395 || kind == 471 {
                let (cx, cy) = second.object_drops[0].spawn_center_px();
                let off = if kind == 471 { 24.0 } else { 16.0 };
                assert_eq!(
                    (cx, cy),
                    (
                        10.0 * crate::TILE_PX + off,
                        ay as f32 * crate::TILE_PX + off
                    ),
                    "kind {kind}: the furniture rect centre"
                );
            }
        }
    }

    /// Audit-v2 kt5-1 — a STOCKED tile entity destroyed by a `Check*` destroy
    /// loop. The check pre-drops the stored item (`WorldGen.cs:47228-47235`),
    /// then the nested `KillTile` sees `stack == 0`, skips the TE early return
    /// and breaks the cell (the C# TE arm `:64284-64301`). Without the
    /// pre-drop the first cell returned `survived` and the jar's other cell was
    /// left standing.
    #[test]
    fn kt5_a_stocked_jar_dies_when_its_anchor_goes() {
        let mut w = object_world();
        // The 698 jar: top (10, 18) frameY 0, bottom (10, 19) frameY 18,
        // hanging from the stone anchor at (10, 17) — the Check1x2Top shape.
        set_object_cell(&mut w, 10, 17, 1, 0, 0);
        set_object_cell(&mut w, 10, 18, 698, 0, 0);
        set_object_cell(&mut w, 10, 19, 698, 0, 18);
        te_item(&mut w, TeKind::DeadCellsDisplayJar, 10, 18, 1236);
        // Remove the anchor: the check turns broken.
        let anchor = w.index(10, 17);
        w.tiles[anchor] = Tile::default();
        let plan = check_1x2_top(&mut w, 10, 18).expect("the jar lost its anchor");
        let mut kill = TileKill::default();
        let mut destroy_object = true;
        kill_plan_cells(
            &mut w,
            &plan.cells,
            &mut destroy_object,
            &mut kill,
            &mut rng(),
            &|_, _| false,
        );
        assert!(
            !w.tile(10, 18).is_some_and(|t| t.active()),
            "the jar's top cell died"
        );
        assert!(
            !w.tile(10, 19).is_some_and(|t| t.active()),
            "the jar's bottom cell died"
        );
        assert!(
            kill.object_drops.iter().any(|d| d.item == Some(1236)),
            "the stored item dropped once: {:?}",
            kill.object_drops
        );
        assert!(
            w.tile_entities.get_at(10, 18).is_none(),
            "the entity was torn down"
        );
    }

    /// B3-2 — a display doll / hat rack holding an item refuses the direct
    /// break (`CheckTileBreakability2_ShouldTileSurvive`,
    /// `WorldGen.cs:63092-63137`): the cell and the entity stay, nothing
    /// drops. An empty one breaks and returns its furniture item while the
    /// entity is removed.
    fn set_te_contents(w: &mut World, te: TeKind, x: i32, y: i32, item_kind: u16) {
        let id = w.tile_entities.place_unchecked(te, x as i16, y as i16);
        let data = match te {
            TeKind::DisplayDoll => {
                let mut equip = [None; 9];
                equip[0] = Some(crate::tile_entities::TeItem {
                    kind: item_kind,
                    prefix: 0,
                    stack: 1,
                });
                TeData::DisplayDoll {
                    equip,
                    dye: [None; 9],
                    misc: None,
                    pose: 0,
                }
            }
            TeKind::HatRack => {
                let mut items = [None; 2];
                items[0] = Some(crate::tile_entities::TeItem {
                    kind: item_kind,
                    prefix: 0,
                    stack: 1,
                });
                TeData::HatRack(items, [None; 2])
            }
            _ => unreachable!(),
        };
        w.tile_entities.by_id_mut(id).unwrap().data = data;
    }

    #[test]
    fn b3_2_doll_and_hat_rack_gate_on_their_contents() {
        // (kind, width, height, anchor y, te, furniture item)
        let cases: &[(u16, i32, i32, i32, TeKind, i32)] = &[
            (470, 2, 3, 17, TeKind::DisplayDoll, 498),
            (475, 3, 4, 16, TeKind::HatRack, 3977),
        ];
        for &(kind, wdt, hgt, ay, te, furniture) in cases {
            // Stocked: survives, no drop, entity kept.
            let mut w = object_world();
            for dx in 0..wdt {
                for dy in 0..hgt {
                    set_object_cell(
                        &mut w,
                        10 + dx,
                        ay + dy,
                        kind,
                        (dx * 18) as i16,
                        (dy * 18) as i16,
                    );
                }
            }
            set_te_contents(&mut w, te, 10, ay, 555);
            let kill = kill_tile_rng(&mut w, 10, ay, false).unwrap();
            assert!(kill.survived, "kind {kind}: stocked survives");
            assert!(kill.object_drops.is_empty(), "kind {kind}: no drop");
            assert!(
                w.tile(10, ay).is_some_and(|t| t.active()),
                "kind {kind}: the cell stands"
            );
            assert!(
                w.tile_entities.get_at(10, ay as i16).is_some(),
                "kind {kind}: the entity stays"
            );

            // Empty: breaks, drops the furniture item, entity removed.
            let mut w = object_world();
            for dx in 0..wdt {
                for dy in 0..hgt {
                    set_object_cell(
                        &mut w,
                        10 + dx,
                        ay + dy,
                        kind,
                        (dx * 18) as i16,
                        (dy * 18) as i16,
                    );
                }
            }
            w.tile_entities.place_unchecked(te, 10, ay as i16);
            let kill = kill_tile_rng(&mut w, 10, ay, false).unwrap();
            assert!(!kill.survived, "kind {kind}: empty breaks");
            assert!(
                w.tile(10, ay).is_some_and(|t| !t.active()),
                "kind {kind}: the cell is gone"
            );
            assert!(
                w.tile_entities.get_at(10, ay as i16).is_none(),
                "kind {kind}: the entity removed"
            );
            // `TEDisplayDoll.cs:326-335` / `TEHatRack.cs:152-161`: the
            // `destroyObject` kill loop clears the whole 2x3 / 3x4 region, not
            // just the trigger cell.
            for dx in 0..wdt {
                for dy in 0..hgt {
                    assert!(
                        w.tile(10 + dx, ay + dy).is_some_and(|t| !t.active()),
                        "kind {kind}: region cell ({}, {}) cleared",
                        10 + dx,
                        ay + dy
                    );
                }
            }
            assert_eq!(
                kill.object_drops,
                vec![ObjectDrop { prefix: None,
                    style: 0, tile_kind: kind,
                    x: 10,
                    y: ay,
                    item: Some(furniture),
                }],
                "kind {kind}: the furniture item"
            );
        }
        // Audit-v2 kt6-10: the pose-1 doll (`frameX / 72 == 1`) drops 1989;
        // the hit on the right column reads the hit cell's own frameX
        // (`TEDisplayDoll.cs:317-324`).
        let ay = 17i32;
        let mut w = object_world();
        for dx in 0..2 {
            for dy in 0..3 {
                set_object_cell(
                    &mut w,
                    10 + dx,
                    ay + dy,
                    470,
                    (72 + dx * 18) as i16,
                    (dy * 18) as i16,
                );
            }
        }
        w.tile_entities
            .place_unchecked(TeKind::DisplayDoll, 10, ay as i16);
        let kill = kill_tile_rng(&mut w, 11, ay, false).unwrap();
        assert_eq!(
            kill.object_drops.last().and_then(|d| d.item),
            Some(1989),
            "the pose-1 doll drops 1989"
        );
    }

    /// c27563-c27566 — `TELogicSensor.Kill` (`TELogicSensor.cs:338-379`, via
    /// `WorldGen.cs:64498-64501`): breaking a lit PlayerAbove/Water/Lava/Honey/
    /// Liquid logic sensor (423) records the `Wiring.HitSwitch` pulse with the
    /// PlayerAbove teleport-block flag; an unlit / Day-Night sensor records
    /// nothing; the entity is always removed.
    #[test]
    fn c27563_logic_sensor_break_records_hit_switch_pulse() {
        for (check, on, want) in [
            (SENSOR_PLAYER_ABOVE, true, vec![(10i32, 18i32, true)]),
            (SENSOR_WATER, true, vec![(10, 18, false)]),
            (SENSOR_LAVA, true, vec![(10, 18, false)]),
            (SENSOR_HONEY, true, vec![(10, 18, false)]),
            (SENSOR_LIQUID, true, vec![(10, 18, false)]),
            (SENSOR_WATER, false, vec![]),
            (SENSOR_DAY, true, vec![]),
            (SENSOR_NIGHT, true, vec![]),
        ] {
            let mut w = object_world();
            set_object_cell(&mut w, 10, 18, 423, 0, 0);
            let id = w
                .tile_entities
                .place_unchecked(TeKind::LogicSensor, 10, 18);
            w.tile_entities.by_id_mut(id).unwrap().data = TeData::Logic {
                check,
                on,
                counted: 0,
            };
            let kill = kill_tile_rng(&mut w, 10, 18, false).expect("the sensor breaks");
            assert!(!kill.survived, "check {check} on {on}: the cell breaks");
            assert_eq!(
                kill.sensor_pulses, want,
                "check {check} on {on}: HitSwitch pulse record"
            );
            assert!(
                w.tile_entities.get_at(10, 18).is_none(),
                "check {check} on {on}: the entity is removed"
            );
        }
    }

    /// B3-4 — `CheckChest`'s support arm is gated by `Chest.CanDestroyChest`
    /// (`WorldGen.cs:58549`): a stocked chest survives a support break, an
    /// empty one dies, and the 467 containers2 family runs the same check
    /// (`TileID.Sets.BasicChest`). The support cell itself cannot be broken by
    /// `KillTile` under a container (`CheckTileBreakability` `:63028` refuses
    /// it), so the support is cleared directly and the neighbour break at
    /// `(9, 20)` triggers the chest cell's `SquareTileFrame` → `CheckChest`.
    #[test]
    fn b3_4_stocked_chest_survives_a_support_break_and_467_runs() {
        // Stocked: the left-column support dies, the chest stays (no drop).
        let mut w = object_world();
        set_chest(&mut w, 10, 18, 21, 0);
        clear_cell(&mut w, 10, 20);
        let kill = kill_tile_with_chests(&mut w, 9, 20, false, &mut rng(), |x, y| {
            (x, y) == (10, 18)
        })
        .unwrap();
        assert_eq!(kill.kind, 1);
        assert!(kill.object_drops.is_empty(), "the stocked chest is safe");
        for x in 10..=11 {
            for y in 18..=19 {
                assert!(
                    w.tile(x, y).is_some_and(|t| t.active() && t.kind == 21),
                    "chest cell ({x}, {y})"
                );
            }
        }

        // Empty: the same support break destroys it and drops item 48.
        let mut w = object_world();
        set_chest(&mut w, 10, 18, 21, 0);
        clear_cell(&mut w, 10, 20);
        let kill = kill_tile_with_chests(&mut w, 9, 20, false, &mut rng(), |_, _| false).unwrap();
        assert_eq!(kill.kind, 1);
        assert_eq!(kill.object_drops.len(), 1);
        assert_eq!(kill.object_drops[0].tile_kind, 21);
        assert_eq!(kill.object_drops[0].item, Some(48));
        for x in 10..=11 {
            for y in 18..=19 {
                assert!(
                    w.tile(x, y).is_some_and(|t| !t.active()),
                    "empty chest cell ({x}, {y}) gone"
                );
            }
        }

        // 467: the containers2 chest rides the same `CheckChest` arm; the
        // drop is `GetItemDrop_Chests(style, secondType: true)` keyed on
        // `frameX / 36` (`WorldGen.cs:41989-42118`): 0 -> 3884, 1 -> 3885,
        // 2 -> 3939.
        for (style, item) in [(0i32, 3884i32), (1, 3885), (2, 3939)] {
            let mut w = object_world();
            set_chest(&mut w, 10, 18, 467, style);
            clear_cell(&mut w, 10, 20);
            let kill =
                kill_tile_with_chests(&mut w, 9, 20, false, &mut rng(), |_, _| false).unwrap();
            assert_eq!(kill.object_drops.len(), 1);
            assert_eq!(kill.object_drops[0].tile_kind, 467);
            assert_eq!(
                kill.object_drops[0].item,
                Some(item),
                "467 style {style}"
            );
            for x in 10..=11 {
                for y in 18..=19 {
                    assert!(
                        w.tile(x, y).is_some_and(|t| !t.active()),
                        "467 style {style} ({x}, {y}) gone"
                    );
                }
            }
        }

        // The general layer: a source that cannot inject the app closure (a
        // bomb, liquid, an NPC) still honours the gate through
        // `World::stocked_chests` — the plain `kill_tile` path.
        let mut w = object_world();
        set_chest(&mut w, 10, 18, 21, 0);
        w.stocked_chests.insert((10, 18));
        clear_cell(&mut w, 10, 20);
        let kill = kill_tile_rng(&mut w, 9, 20, false).unwrap();
        assert!(kill.object_drops.is_empty(), "the snapshot protects it");
        for x in 10..=11 {
            for y in 18..=19 {
                assert!(
                    w.tile(x, y).is_some_and(|t| t.active() && t.kind == 21),
                    "snapshot chest cell ({x}, {y})"
                );
            }
        }
    }
    // ---- b-drops-p1: B3-3 / B3-5 / B3-6 / B3-7 regression witnesses ----

    /// B3-3: a 128 mannequin whose frameX carries an armour slot decodes to a
    /// `MannequinDropEvent` (slot/part) before the cell clears. Head slot 5 is
    /// `frameX = 500`; `frameY = 0` = head.
    #[test]
    fn b3_3_mannequin_decodes_the_stored_armour_slot() {
        let mut w = object_world();
        set_object_cell(&mut w, 10, 18, 128, 500, 0);
        let kill = kill_tile_rng(&mut w, 10, 18, false).unwrap();
        assert_eq!(
            kill.mannequin_drops,
            vec![MannequinDropEvent {
                x: 10,
                y: 18,
                slot: 5,
                part: 0
            }]
        );
        // The right column of a stored piece resolves to the left anchor.
        let mut w = object_world();
        set_object_cell(&mut w, 9, 18, 269, 300, 18);
        set_object_cell(&mut w, 10, 18, 269, 318, 18);
        let kill = kill_tile_rng(&mut w, 10, 18, false).unwrap();
        assert_eq!(kill.mannequin_drops[0].slot, 3, "body slot 3");
        assert_eq!(kill.mannequin_drops[0].part, 1, "frameY 18 = body");
    }

    /// B3-5: Hellstone 58 below the underworld layer leaves a full lava cell.
    #[test]
    fn b3_5_hellstone_below_underworld_leaves_lava() {
        // The 40-row `object_world` makes the `y > height - 200` gate
        // (`WorldGen.cs:64522`, `Main.UnderworldLayer = maxTilesY - 200`,
        // `Main.cs:3000`) vacuously true. A 400-tall world puts the layer at
        // y = 200 so BOTH sides of the gate are reachable.
        let tall_world = || {
            let mut w = World::new("t".into(), 40, 400);
            w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
            w.compute_column_surface();
            w.compute_chunks();
            w
        };
        // Below the layer (y = 250): the cell floods with lava.
        let mut w = tall_world();
        set_object_cell(&mut w, 10, 250, 58, 0, 0);
        let _ = kill_tile_rng(&mut w, 10, 250, false).unwrap();
        let t = w.tile(10, 250).unwrap();
        assert_eq!(t.kind, 0);
        assert_eq!(t.liquid, 128);
        assert_eq!(t.liquid_kind(), LiquidKind::Lava);
        // Above the layer (y = 100): the gate is off, no lava.
        let mut w = tall_world();
        set_object_cell(&mut w, 10, 100, 58, 0, 0);
        let _ = kill_tile_rng(&mut w, 10, 100, false).unwrap();
        let t = w.tile(10, 100).unwrap();
        assert_eq!(t.kind, 0, "the hellstone still breaks");
        assert_eq!(t.liquid, 0, "no lava above the underworld layer");
        assert_ne!(t.liquid_kind(), LiquidKind::Lava);
    }

    /// B3-5: the 481 crack chain draws `genRand.Next(6)` for the first
    /// (left) neighbour and recursively kills it in the same order as the
    /// C#, then records the 736 debris projectile.
    #[test]
    fn b3_5_cracked_bricks_chain_draws_and_debris() {
        // Find a seed whose first Next(6) is 0 (the left neighbour dies).
        let seed = (0..500)
            .find(|s| UnifiedRandom::new(*s).next_range(0, 6) == 0)
            .unwrap();
        let mut w = object_world();
        set_object_cell(&mut w, 10, 18, 481, 0, 0);
        set_object_cell(&mut w, 9, 18, 482, 0, 0);
        let mut r = UnifiedRandom::new(seed);
        let mut manual = r.clone();
        let _first = manual.next_range(0, 6); // the left neighbour's gate
        let kill = kill_tile(&mut w, 10, 18, false, &mut r).unwrap();
        assert!(
            w.tile(9, 18).is_some_and(|t| !t.active()),
            "the left cracked brick chains away"
        );
        assert_eq!(
            kill.brick_debris,
            vec![(9, 18, 737), (10, 18, 736)],
            "the neighbour's 482 shard then the hit cell's 736"
        );
        // The nested 482 kill draws nothing (no active 481-483 neighbours),
        // so the stream advanced exactly one draw.
        assert_eq!(r.next(), manual.next(), "RNG order after the chain");
        // Audit-v2 kt6-8: the other seven direction arms
        // (`WorldGen.cs:64420-64457`; the above arm halves `num16` to 3 at
        // `:64435`). With one active neighbour its gate is the first draw, so
        // a seed whose gate is 0 kills it and records its 737 shard.
        for (dx, dy) in [(1, 0), (0, -1), (0, 1), (-1, -1), (1, -1), (-1, 1), (1, 1)] {
            let max = if dy == -1 && dx == 0 { 3 } else { 6 };
            let seed = (0..2000)
                .find(|s| UnifiedRandom::new(*s).next_range(0, max) == 0)
                .unwrap();
            let mut w = object_world();
            set_object_cell(&mut w, 10, 18, 481, 0, 0);
            set_object_cell(&mut w, 10 + dx, 18 + dy, 482, 0, 0);
            let kill = kill_tile(&mut w, 10, 18, false, &mut UnifiedRandom::new(seed)).unwrap();
            assert!(
                w.tile(10 + dx, 18 + dy).is_some_and(|t| !t.active()),
                "direction ({dx}, {dy}) chains"
            );
            assert!(
                kill.brick_debris
                    .iter()
                    .any(|&(x, y, t)| x == 10 + dx && y == 18 + dy && t == 737),
                "direction ({dx}, {dy}) records its 737 shard: {:?}",
                kill.brick_debris
            );
        }
        // A 483 hit records the 738 shard (`tile.type - 481 + 736`, :64468).
        let mut w = object_world();
        set_object_cell(&mut w, 11, 18, 483, 0, 0);
        let kill = kill_tile(&mut w, 11, 18, false, &mut rng()).unwrap();
        assert!(
            kill.brick_debris
                .iter()
                .any(|&(x, y, t)| x == 11 && y == 18 && t == 738),
            "the 483 hit records 738: {:?}",
            kill.brick_debris
        );
    }

    /// c27551/c27552: the 481-483 chain runs BEFORE the hit cell's clear and
    /// a triggered neighbour deactivates the source (`WorldGen.cs:64460`):
    /// under For the Worthy that deactivation suppresses the source's own
    /// drop (`KillTile_DropItems` `:64580` `!getGoodWorld || active`); the
    /// source is still fully cleared after the chain (`:64514-64519`).
    #[test]
    fn b3_5_cracked_brick_chain_suppresses_good_world_source_drop() {
        let seed = (0..500)
            .find(|s| UnifiedRandom::new(*s).next_range(0, 6) == 0)
            .unwrap();
        let mut w = object_world();
        w.seeds = crate::seeds::SeedFlags::from_sum(crate::seeds::SeedFlags::FOR_THE_WORTHY);
        set_object_cell(&mut w, 10, 18, 481, 0, 0);
        set_object_cell(&mut w, 9, 18, 482, 0, 0);
        let kill = kill_tile(&mut w, 10, 18, false, &mut UnifiedRandom::new(seed)).unwrap();
        assert!(
            w.tile(9, 18).is_some_and(|t| !t.active()),
            "the left cracked brick chains away"
        );
        assert!(
            kill.suppress_cell_drop,
            "the :64460 source deactivation suppresses the hit-cell drop under getGoodWorld"
        );
        assert!(
            w.tile(10, 18)
                .is_some_and(|t| !t.active() && t.kind == 0 && t.frame_x == -1),
            "the source is cleared after the chain"
        );
        // Outside For the Worthy the source drop is not suppressed.
        let mut w = object_world();
        set_object_cell(&mut w, 10, 18, 481, 0, 0);
        set_object_cell(&mut w, 9, 18, 482, 0, 0);
        let kill = kill_tile(&mut w, 10, 18, false, &mut UnifiedRandom::new(seed)).unwrap();
        assert!(!kill.suppress_cell_drop, "no getGoodWorld, no suppression");
    }

    /// B3-5: the goodWorld thorn 57 spread draws for the first active
    /// neighbour and kills it (no solid ground) with a type-40 shard.
    #[test]
    fn b3_5_thorn_good_world_spread() {
        // `:64367-64417` runs BEFORE the hit cell clear (`:64514`), so the
        // nested `KillTile(9, 18)`'s own 57 arm draws AGAIN for the still
        // active source neighbour (10, 18): the C# consumes two draws here.
        // Pick a seed whose second draw is non-zero so no recursive kill of the
        // source follows — a deterministic two-draw oracle.
        let seed = (0..2000)
            .find(|s| {
                let mut u = UnifiedRandom::new(*s);
                u.next_range(0, 2) == 0 && u.next_range(0, 2) != 0
            })
            .unwrap();
        let mut w = object_world();
        w.seeds = crate::seeds::SeedFlags::from_sum(crate::seeds::SeedFlags::FOR_THE_WORTHY);
        set_object_cell(&mut w, 10, 18, 57, 0, 0);
        set_object_cell(&mut w, 9, 18, 57, 0, 0);
        let mut r = UnifiedRandom::new(seed);
        let mut manual = r.clone();
        assert_eq!(manual.next_range(0, 2), 0, "the left neighbour's gate");
        assert_ne!(manual.next_range(0, 2), 0, "the nested re-draw spares the source");
        let kill = kill_tile(&mut w, 10, 18, false, &mut r).unwrap();
        assert!(w.tile(9, 18).is_some_and(|t| !t.active()));
        assert_eq!(kill.brick_debris, vec![(9, 18, 40)]);
        assert_eq!(r.next(), manual.next(), "the two-draw C# order");
    }

    /// B3-5: a cobweb 51 on dungeon wall 62 suppresses its own cell drop on
    /// three of four breaks (`genRand.Next(4) != 0`).
    #[test]
    fn b3_5_cobweb_on_dungeon_wall_suppresses_three_in_four() {
        let seed_drop = (0..500)
            .find(|s| UnifiedRandom::new(*s).next_range(0, 4) == 0)
            .unwrap();
        let seed_suppress = (0..500)
            .find(|s| UnifiedRandom::new(*s).next_range(0, 4) != 0)
            .unwrap();
        for (seed, expect) in [(seed_drop, false), (seed_suppress, true)] {
            let mut w = object_world();
            set_object_cell(&mut w, 10, 18, 51, 0, 0);
            let i = w.index(10, 18);
            w.tiles[i].wall = 62;
            let kill = kill_tile(&mut w, 10, 18, false, &mut UnifiedRandom::new(seed)).unwrap();
            assert_eq!(kill.suppress_cell_drop, expect, "seed {seed}");
        }
        // Audit-v2 kt6-7 — the `tile.wall == 62` conjunct (`WorldGen.cs:64485`)
        // must be split: the same suppressing seed on a wall-less cobweb keeps
        // its drop (any wall no longer suppresses).
        let mut w = object_world();
        set_object_cell(&mut w, 10, 18, 51, 0, 0);
        let i = w.index(10, 18);
        w.tiles[i].wall = 0;
        let kill = kill_tile(&mut w, 10, 18, false, &mut UnifiedRandom::new(seed_suppress)).unwrap();
        assert!(
            !kill.suppress_cell_drop,
            "wall 0 must not suppress (the gate needs the dungeon wall 62)"
        );
    }

    /// B3-6: grass/evil/moss seeds convert the matching active block in place.
    #[test]
    fn b3_6_seeds_plant_onto_their_matching_block() {
        let mut w = object_world();
        set_active(&mut w, 10, 18, 0); // dirt
        assert!(place_tile(&mut w, 10, 18, 2), "grass seeds onto dirt");
        assert_eq!(w.tile(10, 18).unwrap().kind, 2);

        let mut w = object_world();
        set_active(&mut w, 10, 18, 59); // jungle grass
        assert!(place_tile(&mut w, 10, 18, 60), "jungle grass seeds");
        assert_eq!(w.tile(10, 18).unwrap().kind, 60);

        let mut w = object_world();
        set_active(&mut w, 10, 18, 1); // stone
        assert!(place_tile(&mut w, 10, 18, 179), "moss onto stone");
        assert_eq!(w.tile(10, 18).unwrap().kind, 179);

        // A non-matching active cell still refuses.
        let mut w = object_world();
        set_active(&mut w, 10, 18, 3);
        assert!(!place_tile(&mut w, 10, 18, 2));
    }

    /// B3-7 helper: lay a `w x h` object with contiguous frames.
    fn clear_cell(w: &mut World, x: i32, y: i32) {
        let i = w.index(x, y);
        w.tiles[i] = Tile::default();
    }
    fn lay_object(
        w: &mut World,
        kind: u16,
        ox: i32,
        oy: i32,
        wdt: i32,
        hgt: i32,
        style_col: i16,
        style_row: i16,
        stride_col: i16,
        stride_row: i16,
    ) {
        for cx in 0..wdt {
            for cy in 0..hgt {
                set_object_cell(
                    w,
                    ox + cx,
                    oy + cy,
                    kind,
                    style_col * stride_col + cx as i16 * 18,
                    style_row * stride_row + cy as i16 * 18,
                );
            }
        }
    }

    /// B3-7: the anvil 16 (2x1) pops and drops 35 / 716 by style.
    #[test]
    fn b3_7_anvil_2x1_pops_and_drops_by_style() {
        for (style, item) in [(0i16, 35u16), (1, 716)] {
            let mut w = object_world();
            lay_object(&mut w, 16, 10, 19, 2, 1, style, 0, 36, 18);
            clear_cell(&mut w, 10, 20);
            clear_cell(&mut w, 11, 20);
            let drops = square_tile_frame_default(&mut w, 10, 19, &mut rng());
            assert!(
                drops.iter().any(|d| d.item == Some(i32::from(item))),
                "style {style} drops {item}: {drops:?}"
            );
            // A pop must leave nothing standing: `Check2x1` kills both cells
            // (`WorldGen.cs:47571-47578`) before spawning the item.
            for x in 10..=11 {
                assert!(
                    w.tile(x, 19).is_some_and(|t| !t.active()),
                    "style {style}: anvil cell ({x}, 19) must be gone"
                );
            }
        }
    }

    /// B3-7: the keg 94 (2x2) pops when its floor goes, dropping 352.
    #[test]
    fn b3_7_keg_2x2_pops_and_drops() {
        let mut w = object_world();
        lay_object(&mut w, 94, 10, 18, 2, 2, 0, 0, 18, 18);
        clear_cell(&mut w, 10, 20);
        clear_cell(&mut w, 11, 20);
        let drops = square_tile_frame_default(&mut w, 10, 18, &mut rng());
        assert!(drops.iter().any(|d| d.item == Some(352)), "{drops:?}");
        for x in 10..=11 {
            for y in 18..=19 {
                assert!(
                    w.tile(x, y).is_some_and(|t| !t.active()),
                    "keg cell ({x}, {y}) must be gone"
                );
            }
        }
    }

    /// B3-7: the throne 102 (3x4) pops and drops 355.
    #[test]
    fn b3_7_throne_3x4_pops_and_drops() {
        let mut w = object_world();
        lay_object(&mut w, 102, 10, 16, 3, 4, 0, 0, 54, 72);
        for x in 10..13 {
            clear_cell(&mut w, x, 20);
        }
        let drops = square_tile_frame_default(&mut w, 10, 16, &mut rng());
        assert!(drops.iter().any(|d| d.item == Some(355)), "{drops:?}");
        for x in 10..=12 {
            for y in 16..=19 {
                assert!(
                    w.tile(x, y).is_some_and(|t| !t.active()),
                    "throne cell ({x}, {y}) must be gone"
                );
            }
        }
    }

    /// B3-7: the statue 105 (2x3) pops and drops its style item (style 0 = 360).
    #[test]
    fn b3_7_statue_2xx_pops_with_style_zero_item() {
        let mut w = object_world();
        lay_object(&mut w, 105, 10, 17, 2, 3, 0, 0, 36, 18);
        clear_cell(&mut w, 10, 20);
        clear_cell(&mut w, 11, 20);
        let drops = square_tile_frame_default(&mut w, 10, 17, &mut rng());
        // The statue's item resolves through `registry::object_drop` app-side;
        // the core record carries `item: None` + style 0.
        let d = drops.iter().find(|d| d.tile_kind == 105).expect("statue");
        assert_eq!(d.item, None);
        assert_eq!(d.style, 0);
        for x in 10..=11 {
            for y in 17..=19 {
                assert!(
                    w.tile(x, y).is_some_and(|t| !t.active()),
                    "statue cell ({x}, {y}) must be gone"
                );
            }
        }
    }

    /// B3-7: the 6-tall lamppost 92 pops and drops 341.
    #[test]
    fn b3_7_lamppost_1x6_pops_and_drops() {
        let mut w = object_world();
        lay_object(&mut w, 92, 10, 14, 1, 6, 0, 0, 18, 18);
        clear_cell(&mut w, 10, 20);
        let drops = square_tile_frame_default(&mut w, 10, 14, &mut rng());
        assert!(drops.iter().any(|d| d.item == Some(341)), "{drops:?}");
        for y in 14..=19 {
            assert!(
                w.tile(10, y).is_some_and(|t| !t.active()),
                "lamppost cell (10, {y}) must be gone"
            );
        }
    }

    /// B3-7: the sapling 20 (1x2) pops when its floor goes (no item).
    #[test]
    fn b3_7_sapling_1x2_pops() {
        let mut w = object_world();
        set_object_cell(&mut w, 10, 18, 20, 0, 0);
        set_object_cell(&mut w, 10, 19, 20, 0, 18);
        clear_cell(&mut w, 10, 20);
        let drops = square_tile_frame_default(&mut w, 10, 18, &mut rng());
        assert!(
            !w.tile(10, 18).unwrap().active() && !w.tile(10, 19).unwrap().active(),
            "the sapling pops"
        );
        // The sapling record carries no item (`KillTile_GetItemDrops`' empty
        // group); `registry::tile_drop(20)` returns None too.
        assert!(
            drops
                .iter()
                .filter(|d| d.tile_kind == 20)
                .all(|d| d.item.is_none())
        );
    }

    /// B3-7: the music box 139 (2x2) pops and keeps the style-keyed drop.
    #[test]
    fn b3_7_music_box_2x2_pops() {
        let mut w = object_world();
        lay_object(&mut w, 139, 10, 18, 2, 2, 0, 0, 18, 36);
        clear_cell(&mut w, 10, 20);
        clear_cell(&mut w, 11, 20);
        let drops = square_tile_frame_default(&mut w, 10, 18, &mut rng());
        let d = drops
            .iter()
            .find(|d| d.tile_kind == 139)
            .expect("music box");
        assert_eq!(d.item, None);
        assert_eq!(d.style, 0);
        for x in 10..=11 {
            for y in 18..=19 {
                assert!(
                    w.tile(x, y).is_some_and(|t| !t.active()),
                    "music box cell ({x}, {y}) must be gone"
                );
            }
        }
    }

    /// Review P2-1: the candelabra (100) and sink (172) records carry the C#
    /// style row (`num5`), not 0, so `registry::object_drop` resolves the
    /// styled item.
    #[test]
    fn b3_10_candelabra_sink_carry_style_row() {
        // 100: full height 36, style row 1 -> frameY 36/54.
        let mut w = object_world();
        lay_object(&mut w, 100, 10, 18, 2, 2, 0, 1, 18, 36);
        clear_cell(&mut w, 10, 20);
        clear_cell(&mut w, 11, 20);
        let d = check_2x2(&mut w, 10, 18)
            .and_then(|p| p.drop)
            .expect("candelabra");
        assert_eq!(d.style, 1);
        assert_eq!(d.item, None);
        // 172: full height 38, style row 1 -> frameY 38/56.
        let mut w = object_world();
        lay_object(&mut w, 172, 10, 18, 2, 2, 0, 1, 18, 38);
        clear_cell(&mut w, 10, 20);
        clear_cell(&mut w, 11, 20);
        let d = check_2x2(&mut w, 10, 18)
            .and_then(|p| p.drop)
            .expect("sink");
        assert_eq!(d.style, 1);
        assert_eq!(d.item, None);
    }

    /// Review P2-2: breaking the right half clears the armour flag off the
    /// surviving left anchor, so a later break of that half cannot drop the
    /// same piece again (`WorldGen.cs:64228-64231`). The same kill's 3x3
    /// `SquareTileFrame` then dispatches `CheckMan` (`WorldGen.cs:46983-47044`)
    /// on the remaining cell: the broken 2x3 body is destroyed, and the nested
    /// `KillTile` on the anchor sees `frameX < 100` so the armour is NOT
    /// dropped a second time.
    #[test]
    fn b3_3_mannequin_clears_anchor_no_duplicate() {
        let mut w = object_world();
        set_object_cell(&mut w, 10, 18, 128, 500, 0);
        set_object_cell(&mut w, 11, 18, 128, 518, 0);
        let k1 = kill_tile_rng(&mut w, 11, 18, false).unwrap();
        assert_eq!(
            k1.mannequin_drops,
            vec![MannequinDropEvent {
                x: 11,
                y: 18,
                slot: 5,
                part: 0,
            }],
            "exactly one stored piece, no duplicate from the cascade"
        );
        assert!(
            !w.tile(10, 18).unwrap().active(),
            "CheckMan destroys the broken mannequin's remaining cell"
        );
        // The anchor cell is gone, so a later hit cannot re-drop the piece.
        assert!(
            kill_tile_rng(&mut w, 10, 18, false).is_none(),
            "the cleaned anchor cannot drop the piece again"
        );
    }

    /// Review P2-4: 649's out-of-table `style + row * 53 >= 68` drops
    /// nothing (`if (num6 != 0)`, `:47819`), never item 0.
    #[test]
    fn b3_7_pile_649_out_of_table_drops_nothing() {
        let mut w = object_world();
        // style 15, row 1 -> 68 (out of the ladder).
        lay_object(&mut w, 649, 10, 19, 2, 1, 15, 1, 36, 18);
        clear_cell(&mut w, 10, 20);
        clear_cell(&mut w, 11, 20);
        let d = check_2x1_generic(&mut w, 10, 19, 649)
            .and_then(|p| p.drop)
            .expect("649 record");
        assert_eq!(d.item, None, "no item 0 record");
    }

    /// ED-11 — the `KillTile` gate is `CheckTileBreakability`
    /// (`WorldGen.cs:62980-63066`): a plain solid cell is breakable (0), a
    /// non-solid cell takes the early zero, and a locked door below refuses
    /// (2).
    #[test]
    fn ed_11_check_tile_breakability_flavours() {
        let mut w = World::new("gate".into(), 32, 32);
        set_active(&mut w, 10, 20, 1);
        assert_eq!(check_tile_breakability(&w, 10, 20), 0, "plain stone breaks");
        assert_eq!(check_tile_breakability(&w, 5, 5), 0, "air is non-solid → 0");
        set_active(&mut w, 10, 21, 10);
        if let Some(t) = w.tile_mut(10, 21) {
            t.frame_y = 600; // the golden-door band (594..=646)
            t.frame_x = 0;
        }
        assert_eq!(
            check_tile_breakability(&w, 10, 20),
            2,
            "a locked door below refuses"
        );
        // `:63038-63041` - a locked door ITSELF takes the fail tick (1). An
        // active cell above is required to reach the arm.
        let mut w = World::new("gate".into(), 32, 32);
        set_object_cell(&mut w, 10, 20, 10, 0, 594);
        set_active(&mut w, 10, 19, 1);
        assert_eq!(
            check_tile_breakability(&w, 10, 20),
            1,
            "a locked door itself fails with the tick"
        );
        // `:63042-63049` - the boulder 138: `CheckBoulderChest` scans the two
        // cells above its origins. A container on the right origin's cell (the
        // left one keeping the gate reachable) answers the fail tick 1; a lone
        // boulder breaks (0).
        let mut w = World::new("gate".into(), 32, 32);
        set_object_cell(&mut w, 10, 20, 138, 0, 0);
        set_active(&mut w, 10, 19, 1);
        assert_eq!(check_tile_breakability(&w, 10, 20), 0, "a lone boulder breaks");
        set_object_cell(&mut w, 11, 19, 21, 0, 0);
        assert_eq!(
            check_tile_breakability(&w, 10, 20),
            1,
            "a chest above the boulder's second origin fails"
        );
        // `:63012-63019` - the tree trunk above: the mid-column frames let the
        // break pass (0), the root/link frames refuse (2).
        let mut w = World::new("gate".into(), 32, 32);
        set_active(&mut w, 10, 20, 1);
        set_object_cell(&mut w, 10, 19, 5, 66, 0);
        assert_eq!(
            check_tile_breakability(&w, 10, 20),
            0,
            "a mid-trunk frame lets the break pass"
        );
        w.tile_mut(10, 19).unwrap().frame_x = 88;
        w.tile_mut(10, 19).unwrap().frame_y = 120;
        assert_eq!(
            check_tile_breakability(&w, 10, 20),
            2,
            "a root/link frame refuses"
        );
        // `:63020-63027` — the palm 323: the trunk frames (66/220) refuse, the
        // crown frames pass.
        let mut w = World::new("gate".into(), 32, 32);
        set_active(&mut w, 10, 20, 1);
        set_object_cell(&mut w, 10, 19, 323, 66, 0);
        assert_eq!(check_tile_breakability(&w, 10, 20), 2, "the palm trunk refuses");
        w.tile_mut(10, 19).unwrap().frame_x = 0;
        assert_eq!(
            check_tile_breakability(&w, 10, 20),
            0,
            "a palm crown frame passes"
        );
        // `:63030-63037` — the cactus 80 above: `frameX / 18` in 0..=1 or 4..=5
        // refuses, the other styles pass.
        let mut w = World::new("gate".into(), 32, 32);
        set_active(&mut w, 10, 20, 1);
        set_object_cell(&mut w, 10, 19, 80, 18, 0);
        assert_eq!(check_tile_breakability(&w, 10, 20), 2, "the cactus arm refuses");
        w.tile_mut(10, 19).unwrap().frame_x = 54;
        assert_eq!(
            check_tile_breakability(&w, 10, 20),
            0,
            "the other cactus styles pass"
        );
        // `:63051-63063` - the 3x1 teleporter 235: a container above any of its
        // three columns refuses (2), a lone teleporter breaks (0).
        let mut w = World::new("gate".into(), 32, 32);
        set_object_cell(&mut w, 10, 20, 235, 0, 0);
        assert_eq!(check_tile_breakability(&w, 10, 20), 0, "a lone teleporter breaks");
        set_object_cell(&mut w, 11, 19, 21, 0, 0);
        assert_eq!(
            check_tile_breakability(&w, 10, 20),
            2,
            "a container above the teleporter refuses"
        );
    }

    // ---- AUDIT 3 F022 witnesses (c2979, c2982, c2984, c2996, c3003) ----

    /// Audit-3 c2979 / a15-011: `kill_tile_effect_only` mirrors the C#
    /// `KillTile(..., fail: true, effectOnly: true)` prologue
    /// (`WorldGen.cs:64165-64173`): the `CheckTileBreakability == 2` gate
    /// returns before the mannequin/334/TE arms.
    #[test]
    fn audit3_c2979_effect_only_runs_the_breakability_gate() {
        let mut w = object_world();
        set_active(&mut w, 10, 19, 1);
        set_object_cell(&mut w, 10, 20, 10, 0, 600); // locked golden door below
        assert_eq!(check_tile_breakability(&w, 10, 19), 2);
        assert!(
            kill_tile_effect_only(&mut w, 10, 19).is_none(),
            "the num == 2 gate returns before the arms"
        );
        // A plain cell still yields the record and keeps the cell.
        let mut w = object_world();
        set_active(&mut w, 10, 18, 1);
        let kill = kill_tile_effect_only(&mut w, 10, 18).expect("effect record");
        assert!(kill.survived && kill.survived_before_dust);
        assert!(w.tile(10, 18).unwrap().active(), "the cell stays");
    }

    /// Audit-3 c2979 / a15-012: the mannequin 128/269 arm runs before the
    /// effectOnly return (`WorldGen.cs:64189-64232`) — the stored piece is
    /// recorded, the anchor's armour flag is cleared, the cell stays.
    #[test]
    fn audit3_c2979_effect_only_runs_the_mannequin_arm() {
        let mut w = object_world();
        set_object_cell(&mut w, 10, 18, 128, 500, 0);
        let kill = kill_tile_effect_only(&mut w, 10, 18).expect("effect record");
        assert_eq!(
            kill.mannequin_drops,
            vec![MannequinDropEvent { x: 10, y: 18, slot: 5, part: 0 }]
        );
        assert!(w.tile(10, 18).unwrap().active(), "the mannequin cell stays");
        assert_eq!(
            w.tile(10, 18).unwrap().frame_x,
            0,
            "the anchor armour flag is cleared (`:64228-64231`)"
        );
        // Right-column hit redirects to the left anchor (`:64201-64205`).
        let mut w = object_world();
        set_object_cell(&mut w, 10, 18, 269, 300, 18);
        set_object_cell(&mut w, 11, 18, 269, 318, 18);
        let kill = kill_tile_effect_only(&mut w, 11, 18).expect("effect record");
        assert_eq!(
            kill.mannequin_drops,
            vec![MannequinDropEvent { x: 11, y: 18, slot: 3, part: 1 }]
        );
        assert_eq!(w.tile(10, 18).unwrap().frame_x, 0);
    }

    /// Audit-3 c2979 / a15-012: the old weapons rack 334 arm
    /// (`WorldGen.cs:64233-64282`) drops the stored weapon and resets the
    /// rack's frameX pair on the fail/effectOnly path too.
    #[test]
    fn audit3_c2979_effect_only_runs_the_334_weapon_rack_arm() {
        let mut w = object_world();
        // Stocked rack: item 42 on the middle-row anchor frame
        // (`5000 + 100 + 42`) and prefix 7 in the second cell (`10000 + 7`).
        set_object_cell(&mut w, 10, 18, 334, 5142, 18);
        set_object_cell(&mut w, 11, 18, 334, 10007, 18);
        let kill = kill_tile_effect_only(&mut w, 11, 18).expect("effect record");
        assert_eq!(kill.object_drops.len(), 1);
        let d = kill.object_drops[0];
        assert_eq!((d.tile_kind, d.x, d.y, d.item), (334, 11, 18, Some(42)));
        assert_eq!(
            d.prefix,
            Some(7),
            "the second cell's frameX 10007 carries prefix 7 (`WorldGen.cs:64263-64264`)"
        );
        // `:64269-64281` — the rack resets to the empty two-cell pair.
        assert_eq!(w.tile(10, 18).unwrap().frame_x, 0);
        assert_eq!(w.tile(11, 18).unwrap().frame_x, 18);
        assert!(
            w.tile(10, 18).unwrap().active() && w.tile(11, 18).unwrap().active(),
            "the rack cells stay"
        );
    }

    /// Audit-3 c2982 / a15-016: `KillTile`'s 334 arm runs before the TE arms
    /// (`WorldGen.cs:64233-64282`) and `TileFrameImportant`'s
    /// `CheckWeaponsRack` (`:87098-87100`, `:46850-46924`) breaks the 3x3
    /// rack when a cell goes: stored weapon + furniture 2699, no duplicates.
    #[test]
    fn audit3_c2982_kill_tile_334_drops_stored_weapon_and_check_breaks_rack() {
        let mut w = object_world();
        // The 3x3 rack at (10..12, 17..19): frameX = k*18, frameY = l*18.
        for l in 0..3i32 {
            for k in 0..3i32 {
                set_object_cell(
                    &mut w,
                    10 + k,
                    17 + l,
                    334,
                    (k * 18) as i16,
                    (l * 18) as i16,
                );
                w.tile_mut(10 + k, 17 + l).unwrap().wall = 1;
            }
        }
        // Stock the middle row: item 42, prefix 7.
        w.tile_mut(10, 18).unwrap().frame_x = 5142;
        w.tile_mut(11, 18).unwrap().frame_x = 10007;
        let kill = kill_tile(&mut w, 10, 18, false, &mut rng()).expect("the rack breaks");
        let weapon = kill
            .object_drops
            .iter()
            .find(|d| d.item == Some(42))
            .expect("the stored weapon drop");
        assert_eq!((weapon.tile_kind, weapon.x, weapon.y), (334, 10, 18));
        assert_eq!(
            weapon.prefix,
            Some(7),
            "the second rack cell's frameX 10007 carries prefix 7 (`WorldGen.cs:64263-64264`)"
        );
        assert_eq!(
            kill.object_drops.iter().filter(|d| d.item == Some(42)).count(),
            1,
            "one weapon drop"
        );
        let furniture = kill
            .object_drops
            .iter()
            .find(|d| d.item == Some(2699))
            .expect("CheckWeaponsRack's furniture 2699 drop");
        assert_eq!(furniture.tile_kind, 334);
        for l in 0..3 {
            for k in 0..3 {
                assert!(
                    !w.tile(10 + k, 17 + l).unwrap().active(),
                    "rack cell ({k}, {l}) must be gone"
                );
            }
        }
    }

    /// Audit-3 c2984 / a15-017 + a15-018: the training dummy (378) 2x3 body
    /// anchors its left column by `frameX % 36 == 18` (`WorldGen.cs:38426-38432`)
    /// and breaks as a whole when its floor goes (the Check2xX dispatch
    /// `:87319`, drop `:38702-38706`); a right-column cell must not split the
    /// dummy or drop twice.
    #[test]
    fn audit3_c2984_training_dummy_right_column_anchor_and_support_break() {
        let mut w = object_world();
        for l in 0..3i16 {
            for k in 0..2i16 {
                set_object_cell(
                    &mut w,
                    10 + i32::from(k),
                    17 + i32::from(l),
                    378,
                    k * 18,
                    l * 18,
                );
            }
        }
        // A supported, intact dummy finds nothing to break from either column.
        assert!(check_training_dummy(&mut w, 10, 17).is_none(), "intact dummy stays");
        assert!(
            check_training_dummy(&mut w, 11, 17).is_none(),
            "the right column resolves the left anchor"
        );
        w.tile_entities.place_unchecked(TeKind::TrainingDummy, 10, 17);
        // Break the floor under the RIGHT column: the support check fires.
        let kill = kill_tile(&mut w, 11, 20, false, &mut rng()).expect("the floor dies");
        let drops: Vec<_> = kill
            .object_drops
            .iter()
            .filter(|d| d.tile_kind == 378)
            .collect();
        assert_eq!(drops.len(), 1, "one 3202 dummy drop");
        assert_eq!(drops[0].item, Some(3202));
        assert_eq!(drops[0].x, 10, "the anchor is the left column");
        assert_eq!(drops[0].y, 19, "Check2xX runs at j = 19 (the bottom row)");
        assert_eq!(
            drops[0].spawn_center_px(),
            (10.0 * 16.0 + 16.0, 19.0 * 16.0 + 24.0),
            "Check2xX's 32x48 rect at (num, j) → +16/+24"
        );
        for l in 0..3 {
            for k in 0..2 {
                assert!(
                    !w.tile(10 + k, 17 + l).unwrap().active(),
                    "dummy cell ({k}, {l}) must be gone"
                );
            }
        }
        assert!(
            w.tile_entities.get_at(10, 17).is_none(),
            "TileEntityType<TETrainingDummy>.Kill removes the entity"
        );

        // A direct hit on the RIGHT column breaks the whole body once too.
        let mut w = object_world();
        for l in 0..3i16 {
            for k in 0..2i16 {
                set_object_cell(
                    &mut w,
                    10 + i32::from(k),
                    17 + i32::from(l),
                    378,
                    k * 18,
                    l * 18,
                );
            }
        }
        w.tile_entities.place_unchecked(TeKind::TrainingDummy, 10, 17);
        let kill = kill_tile(&mut w, 11, 18, false, &mut rng()).expect("the right column breaks");
        let drops: Vec<_> = kill
            .object_drops
            .iter()
            .filter(|d| d.tile_kind == 378)
            .collect();
        assert_eq!(drops.len(), 1, "one drop, no duplicate from the right column");
        assert_eq!(drops[0].item, Some(3202));
        assert_eq!(drops[0].x, 10, "the 2x3 origin is the left column");
        for l in 0..3 {
            for k in 0..2 {
                assert!(
                    !w.tile(10 + k, 17 + l).unwrap().active(),
                    "dummy cell ({k}, {l}) must be gone"
                );
            }
        }
        assert!(w.tile_entities.get_at(10, 17).is_none());
    }

    /// Audit-3 c2984 drop-centre census addendum: the dummy 378 (32x48 at
    /// `(num, j)`, `WorldGen.cs:38704`) and the 334 furniture 2699 (48x48 at
    /// the trigger cell, `:46909`) rects, driven through the real kill paths
    /// (`kill_tile` → `Check2xX` / `CheckWeaponsRack`), not hand-built
    /// `ObjectDrop` literals.
    #[test]
    fn audit3_c2984_dummy_and_334_drop_centres() {
        // 378: floor gone under the right column → the 2x3 dummy breaks; the
        // recorded drop is the 32x48 rect at (10, 19) → centre (176, 328).
        let mut w = object_world();
        for l in 0..3i16 {
            for k in 0..2i16 {
                set_object_cell(
                    &mut w,
                    10 + i32::from(k),
                    17 + i32::from(l),
                    378,
                    k * 18,
                    l * 18,
                );
            }
        }
        w.tile_entities.place_unchecked(TeKind::TrainingDummy, 10, 17);
        let kill = kill_tile(&mut w, 11, 20, false, &mut rng()).expect("the floor dies");
        let dummy = kill
            .object_drops
            .iter()
            .find(|d| d.tile_kind == 378 && d.item == Some(3202))
            .expect("the dummy 3202 drop");
        assert_eq!((dummy.x, dummy.y), (10, 19), "Check2xX's (num, j) rect origin");
        assert_eq!(dummy.spawn_center_px(), (176.0, 328.0));

        // 334: stocked 3x3 rack; the stored weapon drop is the 16x16 rect at
        // the hit cell (`:64267`), the furniture 2699 the 48x48 rect at the
        // trigger cell (`:46909`).
        let mut w = object_world();
        for l in 0..3i32 {
            for k in 0..3i32 {
                set_object_cell(
                    &mut w,
                    10 + k,
                    17 + l,
                    334,
                    (k * 18) as i16,
                    (l * 18) as i16,
                );
                w.tile_mut(10 + k, 17 + l).unwrap().wall = 1;
            }
        }
        w.tile_mut(10, 18).unwrap().frame_x = 5142;
        w.tile_mut(11, 18).unwrap().frame_x = 10007;
        let kill = kill_tile(&mut w, 11, 18, false, &mut rng()).expect("the rack breaks");
        let rack = kill
            .object_drops
            .iter()
            .find(|d| d.item == Some(2699))
            .expect("CheckWeaponsRack's 2699 furniture drop");
        assert_eq!((rack.tile_kind, rack.x, rack.y), (334, 10, 17));
        assert_eq!(rack.spawn_center_px(), (184.0, 296.0));
        let weapon = kill
            .object_drops
            .iter()
            .find(|d| d.item == Some(42))
            .expect("the stored weapon drop");
        assert_eq!((weapon.x, weapon.y), (11, 18), "the hit cell is the rect origin");
        assert_eq!(weapon.spawn_center_px(), (184.0, 296.0), "16x16 at the hit cell: +8/+8");
    }

    /// Audit-3 c2996 / a15-030: the `CheckTree`/`CheckTreeWithSettings`/
    /// `CheckPalmTree` tail calls ONE single-cell `TileFrame` per neighbour
    /// (`WorldGen.cs:55115-55121`, `:55327-55333`, `:54947-54953`), not the
    /// 3x3 `SquareTileFrame` around each (36 visits). A plant diagonal to the
    /// ring is untouched; an orthogonal neighbour still runs its check.
    #[test]
    fn audit3_c2996_tree_ring_visits_only_the_four_neighbours() {
        let mut w = object_world();
        // A lonely grass tuft (3) with air below in the old diagonal visit
        // zone (9, 17) — `square_tile_frame(10, 18)` used to reach it.
        set_object_cell(&mut w, 9, 17, 3, 0, 0);
        let mut destroy_object = false;
        let mut kill = TileKill::default();
        let mut r = rng();
        tree_ring(&mut w, 10, 19, false, &mut destroy_object, &mut kill, &mut r);
        assert!(
            w.tile(9, 17).unwrap().active(),
            "the diagonal cell is not framed"
        );
        assert!(kill.cell_kills.is_empty(), "no kill from the diagonal visit");

        // The orthogonal neighbour (10, 18) IS a single `TileFrame` cell and
        // its PlantCheck kills the unsupported tuft.
        let mut w = object_world();
        set_object_cell(&mut w, 10, 18, 3, 0, 0);
        let mut destroy_object = false;
        let mut kill = TileKill::default();
        let mut r = rng();
        tree_ring(&mut w, 10, 19, false, &mut destroy_object, &mut kill, &mut r);
        assert!(
            !w.tile(10, 18).unwrap().active(),
            "the orthogonal neighbour is framed and killed"
        );
    }

    /// Audit-3 c3003 / a15-038..040: `remove_tile` mirrors `KillTile`'s clear
    /// tail (`WorldGen.cs:64514-64519`): the wall frame survives, the actuator
    /// bit is untouched (KillTile never calls `actuator(false)`), and
    /// `frameNumber(0)` resets the variant row.
    #[test]
    fn audit3_c3003_remove_tile_keeps_wall_frame_and_actuator_resets_frame_number() {
        let mut w = object_world();
        set_object_cell(&mut w, 10, 18, 1, 0, 0);
        let i = w.index(10, 18);
        w.tiles[i].wall = 42;
        w.tiles[i].set_wall_frame(7, 3);
        w.tiles[i].flags |= crate::tile::FLAG_ACTUATOR;
        w.tiles[i].liquid = 128;
        w.set_frame_number(i, 2);
        assert_eq!(remove_tile(&mut w, 10, 18), Some(1));
        let t = *w.tile(10, 18).unwrap();
        assert!(!t.active() && t.kind == 0 && t.frame_x == -1 && t.frame_y == -1);
        assert_eq!(t.wall, 42, "the wall survives");
        assert_eq!((t.wall_col(), t.wall_row()), (7, 3), "wallFrameX/Y survive");
        assert_eq!(t.liquid, 128, "the liquid survives");
        assert_ne!(
            t.flags & crate::tile::FLAG_ACTUATOR,
            0,
            "actuator(false) is never called"
        );
        assert_eq!(w.frame_number(i), 0, "frameNumber(0)");
    }

    // ---- AUDIT-3 F097: kill.rs c2980/c2988/c2989/c2991..c3002 ----

    /// c2980 / a15-013: a `CheckTorch` kill lands in `ObjectDrop` as
    /// `tile_kind = 4` and its 16x16 `KillTile_DropItems` rect centres +8/+8
    /// (`WorldGen.cs:64584`), not the 32x32 default +16/+16.
    /// c3002 / a15-037: the 653 pot's `PlaySound(4, x, y)` int overload uses
    /// the legacy style 1 (`SoundEngine.cs:102`), never the pot style band.
    #[test]
    fn audit3_f097_c2980_c3002_torch_center_and_pot_sound_style() {
        let torch = ObjectDrop { prefix: None,
            style: 0,
            tile_kind: 4,
            x: 10,
            y: 18,
            item: None,
        };
        assert_eq!(torch.spawn_center_px(), (168.0, 296.0), "16x16 torch rect");

        let mut w = object_world();
        set_object_cell(&mut w, 11, 18, 4, 0, 0);
        let drops = actuation_square_frame(&mut w, 10, 19, &mut rng());
        let d = drops
            .iter()
            .find(|d| d.tile_kind == 4)
            .expect("the floating torch kill drop");
        assert_eq!(
            d.spawn_center_px(),
            (11.0 * 16.0 + 8.0, 18.0 * 16.0 + 8.0),
            "CheckTorch sends tile_kind 4 through the 16x16 arm"
        );

        // c3002 — echo pot 653 at style 17 (sound 4, style 16..24 band).
        let mut w = object_world();
        for dx in 0..2 {
            for dy in 0..2 {
                set_object_cell(
                    &mut w,
                    10 + dx,
                    18 + dy,
                    653,
                    (dx * 18) as i16,
                    (17 * 36 + dy * 18) as i16,
                );
            }
        }
        let kill = kill_tile(&mut w, 10, 20, false, &mut rng()).expect("floor dies");
        assert_eq!(pot_break_sound(17), 4);
        let cue = kill
            .check_sounds
            .iter()
            .find(|c| c.0 == 4)
            .expect("the pot shatter cue");
        assert_eq!(cue.1, 1, "the int PlaySound overload passes style 1");
    }

    /// c2988 / a15-027: a 165 stalactite cascade arm runs the full `KillTile`
    /// record path (`WorldGen.cs:39564-39609`, the frameY 0/18 arm: `num--`
    /// at `:39564-39567`, then `KillTile(x, num)` / `KillTile(x, num + 1)`
    /// at `:39600-39607`): both hanging cells die and
    /// each is recorded for `KillTile_DropItems`.
    #[test]
    fn audit3_f097_c2988_stalactite_cascade_records_the_kills() {
        let mut w = object_world();
        set_object_cell(&mut w, 10, 17, 165, 0, 0);
        set_object_cell(&mut w, 10, 18, 165, 0, 18);
        set_object_cell(&mut w, 11, 18, 1, 0, 0);
        let kill = kill_tile(&mut w, 11, 18, false, &mut rng()).expect("trigger dies");
        assert!(!w.tile(10, 17).unwrap().active(), "top stalactite killed");
        assert!(
            !w.tile(10, 18).unwrap().active(),
            "bottom stalactite killed"
        );
        let recorded = kill
            .cell_kills
            .iter()
            .filter(|c| c.kind == 165)
            .count();
        assert_eq!(
            recorded, 2,
            "each cleared stalactite cell records its per-cell drop source"
        );
    }

    /// c2989 / a15-034: the Check3x2 closing ring walks single-cell
    /// `TileFrame` over the 5x5 (`WorldGen.cs:50363-50369`), so a cell just
    /// outside the 5x5 is not visited while the ring's corner is.
    #[test]
    fn audit3_f097_c2989_3x2_ring_is_single_cell() {
        let mut w = object_world();
        for k in 0..3 {
            for l in 0..2 {
                set_object_cell(
                    &mut w,
                    10 + k,
                    18 + l,
                    14,
                    (k * 18) as i16,
                    (l * 18) as i16,
                );
            }
        }
        // An unsupported tuft inside the 5x5 ring corner and one just outside.
        set_object_cell(&mut w, 9, 17, 3, 0, 0);
        set_object_cell(&mut w, 8, 17, 3, 0, 0);
        let _ = kill_tile(&mut w, 10, 20, false, &mut rng()).expect("floor dies");
        for k in 0..3 {
            for l in 0..2 {
                assert!(
                    !w.tile(10 + k, 18 + l).unwrap().active(),
                    "table cell ({}, {}) gone",
                    10 + k,
                    18 + l
                );
            }
        }
        assert!(
            !w.tile(9, 17).unwrap().active(),
            "the 5x5 ring's single-cell TileFrame kills the corner tuft"
        );
        assert!(
            w.tile(8, 17).unwrap().active(),
            "the old squared ring visited (8,17); the single-cell ring does not"
        );
    }

    /// c2992 / a15-023 + F071 note: 753 routes to `Check3x3`: a non-actuated
    /// 753 below is accepted as support (`WorldGen.cs:53639-53653`) and the
    /// break drops 6147 with the 5x5 ring (`:53802-53804`).
    #[test]
    fn audit3_f097_c2992_753_support_and_drop() {
        let mut w = object_world();
        for k in 0..3 {
            for l in 0..3 {
                set_object_cell(
                    &mut w,
                    10 + k,
                    17 + l,
                    753,
                    (k * 18) as i16,
                    (l * 18) as i16,
                );
            }
        }
        for k in 0..3 {
            set_object_cell(&mut w, 10 + k, 20, 753, (k * 18) as i16, 0);
        }
        assert!(
            check_3x3_bottom(&mut w, 10, 17, 753).is_none(),
            "a non-actuated 753 row below supports the object"
        );
        clear_cell(&mut w, 11, 20);
        let plan = check_3x3_bottom(&mut w, 10, 17, 753).expect("753 breaks");
        assert_eq!(plan.drop.unwrap().item, Some(6147));
        assert_eq!(plan.ring, Some(((9, 16), (13, 20))));
    }

    /// c2993 / a15-025: the 2x2 dispatcher groups (335/.., 132/.., 652/..)
    /// and the BasicChestFake 441/468 Check2x2Style arm break and drop the
    /// C# items (`WorldGen.cs:49040-49227`, `:52948-52965`).
    #[test]
    fn audit3_f097_c2993_2x2_and_fake_chest_arms() {
        let mut w = object_world();
        for k in 0..2 {
            for l in 0..2 {
                set_object_cell(&mut w, 10 + k, 18 + l, 335, (k * 18) as i16, (l * 18) as i16);
            }
        }
        clear_cell(&mut w, 10, 20);
        clear_cell(&mut w, 11, 20);
        let plan = check_object(&mut w, 10, 18, &mut rng(), false, &|_, _| false)
            .expect("335 breaks");
        assert_eq!(plan.drop.unwrap().item, Some(2700));

        let mut w = object_world();
        for k in 0..2 {
            for l in 0..2 {
                set_object_cell(
                    &mut w,
                    10 + k,
                    18 + l,
                    652,
                    (36 + k * 18) as i16,
                    (l * 18) as i16,
                );
            }
        }
        clear_cell(&mut w, 10, 20);
        clear_cell(&mut w, 11, 20);
        let plan = check_object(&mut w, 10, 18, &mut rng(), false, &|_, _| false)
            .expect("652 breaks");
        assert_eq!(plan.drop.unwrap().item, Some(195), "652 style 1 (36/36 < 3) -> 195");

        let mut w = object_world();
        for k in 0..2 {
            for l in 0..2 {
                set_object_cell(&mut w, 10 + k, 18 + l, 441, (k * 18) as i16, (l * 18) as i16);
            }
        }
        clear_cell(&mut w, 10, 20);
        clear_cell(&mut w, 11, 20);
        let plan = check_object(&mut w, 10, 18, &mut rng(), false, &|_, _| false)
            .expect("441 breaks");
        assert_eq!(plan.drop.unwrap().item, Some(3665));

        // 138 boulder: no container above + no floor -> breaks (no item);
        // a chest/dresser cell above the anchor keeps it standing.
        let mut w = object_world();
        for k in 0..2 {
            for l in 0..2 {
                set_object_cell(&mut w, 10 + k, 18 + l, 138, (k * 18) as i16, (l * 18) as i16);
            }
        }
        set_object_cell(&mut w, 10, 17, 21, 0, 0);
        clear_cell(&mut w, 10, 20);
        clear_cell(&mut w, 11, 20);
        assert!(
            check_object(&mut w, 10, 18, &mut rng(), false, &|_, _| false).is_none(),
            "the chest-held boulder stays"
        );
        clear_cell(&mut w, 10, 17);
        let plan = check_object(&mut w, 10, 18, &mut rng(), false, &|_, _| false)
            .expect("boulder breaks");
        // `WorldGen.cs:49039`/`:49232-49233`: the boulder leaves `num14 == 0`
        // (no `Item.NewItem`) and spawns projectile 99 instead — no drop record.
        assert!(
            plan.drop.is_none(),
            "boulders spawn projectiles and no item drop"
        );
    }

    /// c27658/c27660: `Check2x2`'s boulder-family break tail
    /// (`WorldGen.cs:49228-49266`) — the 11 kinds spawn the rolling-boulder
    /// projectile instead of an item: 654 at the 2x2 centre (+8,+8), the other
    /// ten at (ox*16+15.5, oy*16+16), damage per the switch.
    #[test]
    fn check2x2_boulder_trap_spawns_projectile() {
        for (kind, ptype, damage) in [
            (138u16, 99u16, 70i32),
            (484, 727, 35),
            (654, 1002, 400),
            (664, 1013, 70),
            (665, 1014, 70),
            (711, 1047, 100),
            (712, 1048, 50),
            (713, 1053, 70),
            (714, 1054, 50),
            (715, 1055, 70),
            (716, 1057, 70),
        ] {
            let mut w = object_world();
            for k in 0..2 {
                for l in 0..2 {
                    set_object_cell(&mut w, 10 + k, 18 + l, kind, (k * 18) as i16, (l * 18) as i16);
                }
            }
            clear_cell(&mut w, 10, 20);
            clear_cell(&mut w, 11, 20);
            let rec = square_tile_frame_record(&mut w, 10, 18, &mut rng());
            let expect = if kind == 654 {
                (ptype, 10.0 * 16.0 + 8.0, 18.0 * 16.0 + 8.0, damage)
            } else {
                (ptype, 10.0 * 16.0 + 15.5, 18.0 * 16.0 + 16.0, damage)
            };
            assert_eq!(rec.boulder_projectiles, vec![expect], "kind {kind}");
            assert!(rec.object_drops.iter().all(|d| d.tile_kind != kind));
        }
    }

    /// c2994 / a15-024: the full Check2xX group: 320 floor break drops 2496;
    /// 410 style 1 keeps the +2 frame pad (`WorldGen.cs:38454-38457`) and
    /// drops 3536 + style.
    #[test]
    fn audit3_f097_c2994_check_2xx_group() {
        let mut w = object_world();
        for k in 0..2 {
            for l in 0..3 {
                set_object_cell(&mut w, 10 + k, 17 + l, 320, (k * 18) as i16, (l * 18) as i16);
            }
        }
        clear_cell(&mut w, 10, 20);
        clear_cell(&mut w, 11, 20);
        let plan =
            check_object(&mut w, 10, 17, &mut rng(), false, &|_, _| false).expect("320 breaks");
        assert_eq!(plan.drop.unwrap().item, Some(2496));

        let mut w = object_world();
        for k in 0..2 {
            for l in 0..3 {
                set_object_cell(
                    &mut w,
                    10 + k,
                    17 + l,
                    410,
                    (36 + k * 18) as i16,
                    (54 + 2 + l * 18) as i16,
                );
            }
        }
        clear_cell(&mut w, 10, 20);
        clear_cell(&mut w, 11, 20);
        let plan =
            check_object(&mut w, 10, 17, &mut rng(), false, &|_, _| false).expect("410 breaks");
        let d = plan.drop.unwrap();
        assert_eq!(d.style, 1);
        assert_eq!(d.item, Some(3537));
    }

    /// c2998 (a15-033) — `WorldGen.Check2xX` (`WorldGen.cs:38418-38640`) reads
    /// `frameX`/`frameY` from the LEFT-column anchor `Main.tile[num, j]`
    /// (`:38424-38432` folds the trigger column into `num`; `:38462-38463`
    /// reads the frame there) and the 105 statue drop uses those values
    /// (`frameX / 36`, `frameY / 54 % 3`, `:38584-38588`). A right-column
    /// trigger with a different frame must resolve from the left cell: anchor
    /// frameX 72 (style 2) + frameY 108 (band 2) → `2 + 2 * 55 = 112`, not the
    /// trigger cell's `18 / 36 = 0` → `110`.
    #[test]
    fn audit3_f619_c2998_check_2xx_uses_the_left_column_frame_for_the_drop() {
        let mut w = object_world();
        for l in 0..3i16 {
            let fy = 108 + l * 18;
            set_object_cell(&mut w, 10, 17 + i32::from(l), 105, 72, fy);
            // The right column carries a mismatched frameX (18), which both
            // breaks the integrity scan and would poison a trigger-cell read.
            set_object_cell(&mut w, 11, 17 + i32::from(l), 105, 18, fy);
        }
        clear_cell(&mut w, 10, 20);
        clear_cell(&mut w, 11, 20);
        let plan = check_object(&mut w, 11, 17, &mut rng(), false, &|_, _| false)
            .expect("the mismatched statue breaks");
        let d = plan.drop.unwrap();
        assert_eq!(d.tile_kind, 105);
        assert_eq!(d.x, 10, "the drop origin is the folded left column (:38424-38432)");
        assert_eq!(
            d.style, 112,
            "left-column frameX/36 + band*55 (:38462-38463, :38584-38588)"
        );
        assert_eq!(d.item, None, "105 resolves its item app-side (StatueStyleToItem)");
    }

    /// c2995 / a15-031: the palm canopy roll is drawn inline from the active
    /// genRand stream (`WorldGen.cs:54939-54942`), not deferred app-side.
    #[test]
    fn audit3_f097_c2995_palm_canopy_roll_is_inline() {
        let mut w = ground_world();
        for x in 8..14 {
            w.tile_mut(x, 20).unwrap().kind = 53;
        }
        set_object_cell(&mut w, 10, 19, 323, 22, 0);
        let mut expected_stream = rng();
        let expected = expected_stream.next_range(7, 10) * 22;
        let mut stream = rng();
        let mut destroy_object = false;
        let mut kill = TileKill::default();
        check_palm_tree(
            &mut w,
            10,
            19,
            false,
            &mut destroy_object,
            &mut kill,
            &mut stream,
        );
        assert_eq!(w.tile(10, 19).unwrap().frame_x, expected as i16);
    }

    /// c2997 / a15-032: the 85 tombstone's 2x2 break draws
    /// `genRand.Next(num13)` (Classic 8 / Expert 4 / Master 2) inline after
    /// the check drop and records the trigger cell on a zero roll
    /// (`WorldGen.cs:44173-44180`); the app-side NPC-316 drain is out of
    /// this file.
    #[test]
    fn audit3_f097_c2997_tombstone_ghost_roll() {
        let mut seed_with_zero = None;
        for seed in 0..200i32 {
            let mut probe = UnifiedRandom::new(seed);
            if probe.next_range(0, 8) == 0 {
                seed_with_zero = Some(seed);
                break;
            }
        }
        let seed = seed_with_zero.expect("a seed rolling 0 in Next(8)");
        let mut w = object_world();
        for k in 0..2i16 {
            for l in 0..2i16 {
                set_object_cell(&mut w, 10 + i32::from(k), 18 + i32::from(l), 85, k * 18, l * 18);
            }
        }
        let kill = kill_tile(&mut w, 10, 20, false, &mut UnifiedRandom::new(seed))
            .expect("the floor dies");
        assert_eq!(kill.ghost_summons, vec![(10, 19)]);
        assert!(
            kill.object_drops
                .iter()
                .any(|d| d.tile_kind == 85 && d.item == Some(321)),
            "the tombstone check drop (321) still fires first"
        );

        let mut checked = 0usize;
        for seed in 0..200i32 {
            let mut probe = UnifiedRandom::new(seed);
            if probe.next_range(0, 8) == 0 {
                continue;
            }
            let mut w = object_world();
            for k in 0..2i16 {
                for l in 0..2i16 {
                    set_object_cell(&mut w, 10 + i32::from(k), 18 + i32::from(l), 85, k * 18, l * 18);
                }
            }
            let kill = kill_tile(&mut w, 10, 20, false, &mut UnifiedRandom::new(seed))
                .expect("the floor dies");
            assert!(
                kill.ghost_summons.is_empty(),
                "seed {seed}: a nonzero roll records nothing"
            );
            checked += 1;
        }
        assert!(checked >= 10, "checked {checked} distinct nonzero-roll seeds");
    }

    /// c2991 / a15-026: the 1x1 / 3x1 / gnome / echo / drip / multi-direction
    /// dispatch arms port their `Check*` conditions and drops
    /// (`WorldGen.cs:45675`, `:49602`, `:54479`, `:39309`, `:86603`).
    #[test]
    fn audit3_f097_c2991_small_check_arms() {
        // 1x1 36: supported stays; missing floor breaks.
        let mut w = object_world();
        set_object_cell(&mut w, 10, 19, 36, 0, 0);
        assert!(check_object(&mut w, 10, 19, &mut rng(), false, &|_, _| false).is_none());
        clear_cell(&mut w, 10, 20);
        assert!(check_object(&mut w, 10, 19, &mut rng(), false, &|_, _| false).is_some());

        // Golf1x1 476: a frame not multiple of 18 breaks.
        let mut w = object_world();
        set_object_cell(&mut w, 10, 19, 476, 0, 0);
        assert!(check_object(&mut w, 10, 19, &mut rng(), false, &|_, _| false).is_none());
        set_object_cell(&mut w, 10, 19, 476, 9, 0);
        assert!(check_object(&mut w, 10, 19, &mut rng(), false, &|_, _| false).is_some());

        // Dye 227: hanging style 7 needs a solid above.
        let mut w = object_world();
        set_object_cell(&mut w, 10, 19, 227, 7 * 34, 0);
        assert!(check_object(&mut w, 10, 19, &mut rng(), false, &|_, _| false).is_some());

        // RockGolemHead 579 needs the floor.
        let mut w = object_world();
        set_object_cell(&mut w, 10, 19, 579, 0, 0);
        assert!(check_object(&mut w, 10, 19, &mut rng(), false, &|_, _| false).is_none());
        clear_cell(&mut w, 10, 20);
        assert!(check_object(&mut w, 10, 19, &mut rng(), false, &|_, _| false).is_some());

        // 81: an active cell above kills it.
        let mut w = object_world();
        set_object_cell(&mut w, 10, 19, 81, 0, 0);
        assert!(check_object(&mut w, 10, 19, &mut rng(), false, &|_, _| false).is_none());
        set_active(&mut w, 10, 18, 1);
        assert!(check_object(&mut w, 10, 19, &mut rng(), false, &|_, _| false).is_some());

        // 324 needs the floor.
        let mut w = object_world();
        set_object_cell(&mut w, 10, 19, 324, 0, 0);
        assert!(check_object(&mut w, 10, 19, &mut rng(), false, &|_, _| false).is_none());
        clear_cell(&mut w, 10, 20);
        assert!(check_object(&mut w, 10, 19, &mut rng(), false, &|_, _| false).is_some());

        // Check3x1 235: drop 1263 + 5x3 ring.
        let mut w = object_world();
        for k in 0..3 {
            set_object_cell(&mut w, 10 + k, 19, 235, (k * 18) as i16, 0);
        }
        clear_cell(&mut w, 10, 20);
        let plan =
            check_object(&mut w, 10, 19, &mut rng(), false, &|_, _| false).expect("235 breaks");
        assert_eq!(plan.drop.unwrap().item, Some(1263));
        assert_eq!(plan.ring, Some(((9, 18), (13, 20))));

        // Gnome 567: 2 cells, drop 4609 at the origin with the 16x32 rect.
        let mut w = object_world();
        set_object_cell(&mut w, 10, 18, 567, 0, 0);
        set_object_cell(&mut w, 10, 19, 567, 0, 20);
        clear_cell(&mut w, 10, 20);
        let plan =
            check_object(&mut w, 10, 19, &mut rng(), false, &|_, _| false).expect("567 breaks");
        let d = plan.drop.unwrap();
        assert_eq!((d.tile_kind, d.x, d.y, d.item), (567, 10, 18, Some(4609)));
        assert_eq!(d.spawn_center_px(), (168.0, 304.0));

        // Echo stalactite 693 style 2 -> 664.
        let mut w = object_world();
        set_object_cell(&mut w, 10, 18, 693, 2 * 18, 0);
        let plan =
            check_object(&mut w, 10, 18, &mut rng(), false, &|_, _| false).expect("693 breaks");
        assert_eq!(plan.drop.unwrap().item, Some(664));

        // Drip 373 needs a solid non-solidTop cell above.
        let mut w = object_world();
        set_object_cell(&mut w, 10, 19, 373, 0, 0);
        assert!(check_object(&mut w, 10, 19, &mut rng(), false, &|_, _| false).is_some());
        set_active(&mut w, 10, 18, 1);
        assert!(check_object(&mut w, 10, 19, &mut rng(), false, &|_, _| false).is_none());

        // Multi-directional 129: floor below holds; missing floor kills.
        let mut w = object_world();
        set_object_cell(&mut w, 10, 19, 129, 0, 0);
        assert!(check_object(&mut w, 10, 19, &mut rng(), false, &|_, _| false).is_none());
        clear_cell(&mut w, 10, 20);
        assert!(check_object(&mut w, 10, 19, &mut rng(), false, &|_, _| false).is_some());
    }

    /// c2991 / a15-026: Super, Banner, TrapDoor, TallGate, Mannequin, Cannon,
    /// Oasis, Xmas tree and item-frame 395 framing arms.
    #[test]
    fn audit3_f097_c2991_large_check_arms() {
        // CheckSuper 376: 2x2; missing floor breaks; drop 2334 at +18/+19.
        let mut w = object_world();
        for k in 0..2 {
            for l in 0..2 {
                set_object_cell(&mut w, 10 + k, 18 + l, 376, (k * 18) as i16, (l * 18) as i16);
            }
        }
        clear_cell(&mut w, 10, 20);
        clear_cell(&mut w, 11, 20);
        let plan =
            check_object(&mut w, 10, 18, &mut rng(), false, &|_, _| false).expect("376 breaks");
        let d = plan.drop.unwrap();
        assert_eq!(d.item, Some(2334));
        assert_eq!(d.spawn_center_px(), (178.0, 307.0));

        // Banner 91: ceiling-supported stays; clear above breaks, item 337.
        let mut w = object_world();
        for i in 0..3 {
            set_object_cell(&mut w, 10, 17 + i, 91, 0, (i * 18) as i16);
        }
        set_active(&mut w, 10, 16, 1);
        assert!(check_object(&mut w, 10, 17, &mut rng(), false, &|_, _| false).is_none());
        clear_cell(&mut w, 10, 16);
        let plan =
            check_object(&mut w, 10, 17, &mut rng(), false, &|_, _| false).expect("91 breaks");
        assert_eq!(plan.drop.unwrap().item, Some(337));

        // TrapDoor 387: side anchors hold; clear one breaks; drop 3239.
        let mut w = object_world();
        set_object_cell(&mut w, 10, 19, 387, 0, 0);
        set_object_cell(&mut w, 11, 19, 387, 18, 0);
        set_active(&mut w, 9, 19, 1);
        set_active(&mut w, 12, 19, 1);
        assert!(check_object(&mut w, 10, 19, &mut rng(), false, &|_, _| false).is_none());
        clear_cell(&mut w, 9, 19);
        let plan =
            check_object(&mut w, 10, 19, &mut rng(), false, &|_, _| false).expect("387 breaks");
        let d = plan.drop.unwrap();
        assert_eq!(d.item, Some(3239));
        assert_eq!(d.spawn_center_px(), (176.0, 312.0));

        // TallGate 388: 1x5 with top/bottom SolidTile anchors; drop 3240.
        let mut w = object_world();
        let heights = [0i16, 20, 38, 56, 74];
        for (j, fy) in heights.iter().enumerate() {
            set_object_cell(&mut w, 10, 15 + j as i32, 388, 0, *fy);
        }
        set_active(&mut w, 10, 14, 1);
        assert!(check_object(&mut w, 10, 15, &mut rng(), false, &|_, _| false).is_none());
        clear_cell(&mut w, 10, 14);
        let plan =
            check_object(&mut w, 10, 15, &mut rng(), false, &|_, _| false).expect("388 breaks");
        let d = plan.drop.unwrap();
        assert_eq!(d.item, Some(3240));
        assert_eq!(d.spawn_center_px(), (168.0, 15.0 * 16.0 + 40.0));

        // CheckMan 128: 2x3 floor; missing floor breaks, item 498.
        let mut w = object_world();
        for k in 0..2 {
            for l in 0..3 {
                set_object_cell(&mut w, 10 + k, 17 + l, 128, (k * 18) as i16, (l * 18) as i16);
            }
        }
        assert!(check_object(&mut w, 10, 17, &mut rng(), false, &|_, _| false).is_none());
        clear_cell(&mut w, 10, 20);
        let plan =
            check_object(&mut w, 10, 17, &mut rng(), false, &|_, _| false).expect("128 breaks");
        assert_eq!(plan.drop.unwrap().item, Some(498));

        // CheckCannon 209: only the two inner columns need floor.
        let mut w = object_world();
        for k in 0..4 {
            for l in 0..3 {
                set_object_cell(&mut w, 10 + k, 17 + l, 209, (k * 18) as i16, (l * 18) as i16);
            }
        }
        clear_cell(&mut w, 11, 20);
        let plan =
            check_object(&mut w, 10, 17, &mut rng(), false, &|_, _| false).expect("209 breaks");
        assert_eq!(plan.drop.unwrap().item, Some(928));

        // CheckOasisPlant 530: stone floor fails the sand gate; sand holds.
        let mut w = object_world();
        for k in 0..3 {
            for l in 0..2 {
                set_object_cell(&mut w, 10 + k, 18 + l, 530, (k * 18) as i16, (l * 18) as i16);
            }
        }
        assert!(check_object(&mut w, 10, 18, &mut rng(), false, &|_, _| false).is_some());
        for k in 10..13 {
            set_active(&mut w, k, 20, 53);
        }
        assert!(check_object(&mut w, 10, 18, &mut rng(), false, &|_, _| false).is_none());

        // CheckXmasTree 171: raw-index 4x8 grid + middle floor columns.
        let mut w = object_world();
        for k in 0..4i16 {
            for l in 0..8i16 {
                let (fx, fy) = if k == 0 && l == 0 { (10, 0) } else { (k, l) };
                set_object_cell(&mut w, 10 + i32::from(k), 12 + i32::from(l), 171, fx, fy);
            }
        }
        assert!(check_object(&mut w, 10, 12, &mut rng(), false, &|_, _| false).is_none());
        clear_cell(&mut w, 11, 20);
        let plan =
            check_object(&mut w, 10, 12, &mut rng(), false, &|_, _| false).expect("171 breaks");
        assert_eq!(plan.drop.unwrap().item, Some(1873));

        // TE 470 framing: a direct break of the floor under the doll is refused
        // (`CheckTileBreakability` -> 2: 470 is a container above the solid,
        // `WorldGen.cs:63007-63019`, `IsAContainer` `:49298-49305`), so the
        // doll falls to its framing check (`TEDisplayDoll.Framing_CheckTile`):
        // the missing floor kills the 2x3 doll and drops 498.
        let mut w = object_world();
        for k in 0..2 {
            for l in 0..3 {
                set_object_cell(&mut w, 10 + k, 17 + l, 470, (k * 18) as i16, (l * 18) as i16);
            }
        }
        w.tile_entities.place_unchecked(TeKind::DisplayDoll, 10, 17);
        assert!(
            kill_tile(&mut w, 10, 20, false, &mut rng()).is_none(),
            "a direct floor break under the container 470 is refused"
        );
        clear_cell(&mut w, 10, 20);
        clear_cell(&mut w, 11, 20);
        let kill = square_tile_frame_record(&mut w, 10, 19, &mut rng());
        let doll = kill
            .object_drops
            .iter()
            .find(|d| d.tile_kind == 470)
            .expect("the doll furniture drop");
        assert_eq!(doll.item, Some(498));
        assert_eq!(doll.spawn_center_px(), (10.0 * 16.0 + 16.0, 17.0 * 16.0 + 24.0));

        // Item frame 395 framing: support break kills the 2x2 and drops 3270.
        let mut w = object_world();
        for k in 0..2i16 {
            for l in 0..2i16 {
                set_object_cell(
                    &mut w,
                    10 + i32::from(k),
                    18 + i32::from(l),
                    395,
                    k * 18,
                    l * 18,
                );
            }
        }
        let kill = kill_tile(&mut w, 10, 20, false, &mut rng()).expect("floor dies");
        assert!(
            kill.object_drops
                .iter()
                .any(|d| d.tile_kind == 395 && d.item == Some(3270))
        );
        for k in 0..2 {
            for l in 0..2 {
                assert!(!w.tile(10 + k, 18 + l).unwrap().active(), "395 cell gone");
            }
        }

        // Anchor 723 never kills: it re-orients a floor-less, wall-less
        // anchor to the wall style 4 (frameX 72).
        let mut w = object_world();
        set_object_cell(&mut w, 10, 18, 723, 0, 0);
        clear_cell(&mut w, 10, 20);
        assert!(check_object(&mut w, 10, 18, &mut rng(), false, &|_, _| false).is_none());
        assert_eq!(w.tile(10, 18).unwrap().frame_x, 72);
        assert!(w.tile(10, 18).unwrap().active(), "CheckAnchor never kills");
    }

    // ---- AUDIT-3 F548: kill.rs c2981/c2983/c2985/c2986/c2987/c2990 ----

    /// c2981 / a15-015: `SquareTileFrame`'s 3x3 tail (`after_edit_3x3`) runs
    /// `CheckTorch` -> `KillTile` (`WorldGen.cs:87772`) whose
    /// `KillTile_DropItems` (`:64584`) spawns the torch item. The
    /// `TorchKill`s must ride back as `ObjectDrop`s exactly like
    /// [`actuation_square_frame`], not be discarded.
    #[test]
    fn audit3_f548_actuation_3x3_keeps_torch_drop() {
        let mut w = object_world();
        set_object_cell(&mut w, 11, 18, 4, 0, 0);
        let drops = actuation_square_frame_3x3(&mut w, 10, 19, &mut rng());
        let d = drops
            .iter()
            .find(|d| d.tile_kind == 4)
            .expect("the 3x3 SquareTileFrame tail keeps the CheckTorch drop");
        assert_eq!(
            d.spawn_center_px(),
            (11.0 * 16.0 + 8.0, 18.0 * 16.0 + 8.0),
            "KillTile_DropItems' 16x16 torch rect"
        );
        assert!(!w.tile(11, 18).unwrap().active(), "the torch was killed");
    }

    /// c2983 / a15-021 + c2986 / a15-020: the leashed anchor 723/724 drop is
    /// the 16x16 rect at the anchor position
    /// (`TELeashedEntityAnchorWithItem.cs:26` → centre +8/+8), and the pylon
    /// 597 drop is the 48x64 rect at the origin
    /// (`TETeleportationPylon.cs:96` → centre +24/+32).
    #[test]
    fn audit3_f548_anchor_and_pylon_drop_centres() {
        let anchor = ObjectDrop { prefix: None, style: 0, tile_kind: 723, x: 10, y: 18, item: Some(4745) };
        assert_eq!(anchor.spawn_center_px(), (168.0, 296.0), "723 16x16 rect +8/+8");
        let critter = ObjectDrop { prefix: None, style: 0, tile_kind: 724, x: 10, y: 18, item: Some(4745) };
        assert_eq!(critter.spawn_center_px(), (168.0, 296.0), "724 16x16 rect +8/+8");

        let mut w = object_world();
        set_object_cell(&mut w, 10, 18, 723, 0, 0);
        w.tile_entities.place_unchecked(TeKind::KiteAnchor, 10, 18);
        w.tile_entities.get_at_mut(10, 18).unwrap().data = TeData::Anchor(4745);
        let kill = kill_tile(&mut w, 10, 18, false, &mut rng()).expect("anchor breaks");
        let drop = kill
            .object_drops
            .iter()
            .find(|d| d.tile_kind == 723)
            .expect("the anchor item drop");
        assert_eq!(drop.item, Some(4745));
        assert_eq!(drop.spawn_center_px(), (168.0, 296.0));

        let pylon = ObjectDrop { prefix: None, style: 0, tile_kind: 597, x: 10, y: 17, item: Some(4876) };
        assert_eq!(
            pylon.spawn_center_px(),
            (10.0 * 16.0 + 24.0, 17.0 * 16.0 + 32.0),
            "597 48x64 rect +24/+32"
        );
    }

    /// c2987 / a15-028: the lily pad 518 dispatch folds the nested
    /// `CheckLilyPad` `KillTile` record through `merge_cascade_record`, so
    /// every channel survives — here the nested kill's `SquareTileFrame` tail
    /// kills a nearby support-less torch (`WorldGen.cs:87772`) and records it
    /// in `cell_kills` (the old hand copy dropped `cell_kills`).
    #[test]
    fn audit3_f548_lily_pad_folds_full_nested_record() {
        let mut w = object_world();
        set_object_cell(&mut w, 20, 18, 518, 0, 0);
        set_object_cell(&mut w, 21, 18, 4, 0, 0);
        let kill = square_tile_frame_record(&mut w, 20, 18, &mut rng());
        assert!(
            !w.tile(20, 18).unwrap().active(),
            "the lily pad on stone soil (no matching row) dies"
        );
        assert!(
            kill.cell_kills
                .iter()
                .any(|c| c.kind == 4 && c.x == 21 && c.y == 18),
            "the nested record's cell_kills survive the 518 fold"
        );
    }

    /// c2990 / a15-029: the `Liquid.tilesIgnoreWater` window strips the grate
    /// 546 and the nine boulder kinds from `Main.tileSolid` (`Liquid.cs:69-73`
    /// → `SetBoulderSolidity`, `WorldGen.cs:11035-11046`), and the
    /// `SolidTileAllowTop/Left/RightSlope` gates read
    /// `Main.tileSolid[tile.type]` (`WorldGen.cs:71090`/`:71110`/`:71130`).
    #[test]
    fn audit3_f548_solids_ignore_window_strips_top_left_right_slopes() {
        let mut w = object_world();
        for kind in [546u16, 138, 484, 664, 711, 712, 713, 714, 715, 716] {
            set_active(&mut w, 10, 18, kind);
            assert!(solid_tile_allow_top_slope(&w, 10, 18), "stock top kind {kind}");
            assert!(solid_tile_allow_left_slope(&w, 10, 18), "stock left kind {kind}");
            assert!(solid_tile_allow_right_slope(&w, 10, 18), "stock right kind {kind}");
            w.ignore_solids = true;
            assert!(!solid_tile_allow_top_slope(&w, 10, 18), "ignore top kind {kind}");
            assert!(!solid_tile_allow_left_slope(&w, 10, 18), "ignore left kind {kind}");
            assert!(!solid_tile_allow_right_slope(&w, 10, 18), "ignore right kind {kind}");
            assert!(
                !solid_tile_allow_bottom_slope(&w, 10, 18),
                "ignore bottom kind {kind}"
            );
            w.ignore_solids = false;
        }
        // A non-boulder solid (stone 1) stays solid through the window.
        set_active(&mut w, 10, 18, 1);
        w.ignore_solids = true;
        assert!(solid_tile_allow_top_slope(&w, 10, 18));
        assert!(solid_tile_allow_left_slope(&w, 10, 18));
        assert!(solid_tile_allow_right_slope(&w, 10, 18));
    }

    /// Audit-4 p02260 (c27589-c27591): `WorldGen.CheckStalactiteEcho`
    /// (`WorldGen.cs:39309-39348`) has NO `destroyObject` entry gate — a 693/694
    /// cell reached inside another object's destroy loop is still killed, and
    /// the routine resets `destroyObject = false` after its own kill loop.
    #[test]
    fn audit4_p02260_echo_stalactite_runs_inside_foreign_destroy_loop() {
        let mut w = object_world();
        w.frame_important[693] = true;
        set_object_cell(&mut w, 10, 18, 693, 0, 0); // no solid support above -> breaks
        let mut destroy_object = true;
        let mut kill = TileKill::default();
        square_tile_frame(
            &mut w,
            10,
            18,
            &mut destroy_object,
            &mut kill,
            &mut rng(),
            &|_, _| false,
            true,
        );
        assert!(
            !w.tile(10, 18).unwrap().active(),
            "echo 693 dies inside a foreign destroy loop"
        );
        assert!(!destroy_object, "CheckStalactiteEcho resets destroyObject (:39348)");
        assert!(
            kill.object_drops.iter().any(|d| d.item == Some(664)),
            "style 0 drops 664"
        );
    }

    /// Audit-4 p02260 (c27594-c27599): `CheckTrapDoor`'s C# kill loop
    /// (`WorldGen.cs:52166-52171`) has no type guard — every active cell of the
    /// 2x1/2x2 footprint is killed, including a foreign tile.
    #[test]
    fn audit4_p02260_trapdoor_kills_foreign_active_footprint_cell() {
        let mut w = object_world();
        set_object_cell(&mut w, 10, 19, 387, 0, 0);
        set_active(&mut w, 11, 19, 3);
        set_active(&mut w, 9, 19, 1);
        set_active(&mut w, 12, 19, 1);
        let plan = check_trapdoor(&mut w, 10, 19, 387).expect("broken frame kills");
        assert!(plan.cells.contains(&(10, 19)));
        assert!(
            plan.cells.contains(&(11, 19)),
            "a foreign active cell in the footprint is in the kill set"
        );
    }

    // ---- A06-0003: SquareTileFrame's TileFrameCosmetic / CheckTorch half ----

    /// A06-0003 / `WorldGen.cs:81694-81705`, `:82889-82891`, `:83214-83223`:
    /// a runtime `SquareTileFrame(i, j, resetFrame: true)` (`generatingWorld`
    /// false) follows the 3x3 `Check*` walk with `TileFrameCosmetic` on the
    /// non-important cells: the generic centre draws `genRand.Next(0, 3)` from
    /// the caller's stream, stores it as the variant and recomputes the frame.
    #[test]
    fn a06_0003_runtime_square_frame_gen_rolls_centre_and_reframes() {
        let mut w = object_world();
        // A generic non-frame-important centre (spike 32, the GrowSpike cell)
        // carrying stale frames copied from the replaced tile.
        set_active(&mut w, 10, 18, 32);
        let ci = w.index(10, 18);
        w.tiles[ci].frame_x = 999;
        w.tiles[ci].frame_y = 999;
        let mut rng = UnifiedRandom::new(11);
        let mut expect = rng.clone();
        let rolled = expect.next_range(0, 3) as u8;
        square_tile_frame_gen(&mut w, 10, 18, &mut rng);
        assert_eq!(
            w.frame_number(ci),
            rolled,
            "the centre resetFrame roll is genRand.Next(0, 3) on the caller's stream"
        );
        assert_eq!(rng, expect, "exactly one Next(0, 3) draw at the centre");
        let t = *w.tile(10, 18).unwrap();
        assert_eq!(
            (t.frame_x, t.frame_y),
            crate::framing::frame_of_variant(&w, 10, 18, rolled as usize)
                .expect("generic frame"),
            "TileFrameCosmetic recomputes the centre frame"
        );
        assert_ne!(
            (t.frame_x, t.frame_y),
            (999, 999),
            "the stale frames of the replaced tile are gone"
        );
    }

    /// A06-0003 / `WorldGen.cs:82910-82914`: `TileFrameCosmetic`'s `case 80`
    /// calls `CactusFrame(i, j)` BEFORE the generic merge chain, so a cactus
    /// centre never draws the `resetFrame` `genRand.Next(0, 3)` roll (the port
    /// keeps CactusFrame inline in `check_cactus`/`cactus_frame`).
    #[test]
    fn a06_0003_runtime_cactus_centre_draws_no_reset_roll() {
        let mut w = object_world();
        set_active(&mut w, 10, 19, 53); // sand base
        set_active(&mut w, 10, 18, 80); // cactus
        let mut rng = UnifiedRandom::new(5);
        let before = rng.clone();
        square_tile_frame_gen(&mut w, 10, 18, &mut rng);
        assert_eq!(
            rng, before,
            "a cactus centre takes CactusFrame without the generic Next(0, 3) roll"
        );
        let t = *w.tile(10, 18).unwrap();
        assert!(t.active() && t.kind == 80, "the cactus survives on sand");
        assert_eq!(
            (t.frame_x, t.frame_y),
            crate::framing::frame_of_variant(&w, 10, 18, 0).expect("cactus frame"),
            "CactusFrame still writes the cactus frames"
        );
    }

    /// A06-0076 / `WorldGen.cs:82877-82892`, `:82912-82914`: `TileFrame` runs
    /// `CheckCactus` for kind 80 before the cosmetic half, but `CactusFrame`
    /// lives in `TileFrameCosmetic`, which is gated on `!generatingWorld`. The
    /// worldgen wrappers (`square_tile_frame_gen_worldgen`, `tile_frame_at_gen`)
    /// therefore keep the cactus frames untouched; the runtime path reframes it.
    #[test]
    fn a06_0076_worldgen_skips_cactus_frame() {
        let mut w = object_world();
        set_active(&mut w, 10, 19, 53); // sand base
        set_active(&mut w, 10, 18, 80); // cactus
        let ci = w.index(10, 18);
        w.tiles[ci].frame_x = 999;
        w.tiles[ci].frame_y = 999;
        let mut rng = UnifiedRandom::new(5);
        square_tile_frame_gen_worldgen(&mut w, 10, 18, &mut rng);
        let t = *w.tile(10, 18).unwrap();
        assert!(
            t.active() && t.kind == 80,
            "CheckCactus still runs: the cactus survives on sand"
        );
        assert_eq!(
            (t.frame_x, t.frame_y),
            (999, 999),
            "generatingWorld skips TileFrameCosmetic -> CactusFrame"
        );

        let mut w = object_world();
        set_active(&mut w, 10, 19, 53);
        set_active(&mut w, 10, 18, 80);
        let ci = w.index(10, 18);
        w.tiles[ci].frame_x = 999;
        w.tiles[ci].frame_y = 999;
        let mut destroy_object = false;
        let mut kill = TileKill::default();
        let mut rng = UnifiedRandom::new(5);
        tile_frame_at_gen(&mut w, 10, 18, false, &mut destroy_object, &mut kill, &mut rng);
        let t = *w.tile(10, 18).unwrap();
        assert_eq!(
            (t.frame_x, t.frame_y),
            (999, 999),
            "tile_frame_at_gen also skips CactusFrame"
        );

        square_tile_frame_gen(&mut w, 10, 18, &mut rng);
        let t = *w.tile(10, 18).unwrap();
        assert_eq!(
            (t.frame_x, t.frame_y),
            crate::framing::frame_of_variant(&w, 10, 18, 0).expect("cactus frame"),
            "runtime TileFrameCosmetic runs CactusFrame"
        );
        assert_ne!(
            (t.frame_x, t.frame_y),
            (999, 999),
            "the stale frames are rewritten at runtime"
        );
    }

    /// A06-0085 / `WorldGen.cs:57112-57120`: `CactusFrame`'s changed-frame tail
    /// re-frames the four cardinal neighbours. The edit `square_tile_frame` ring
    /// covers only the 3x3 around the edited cell, so a cactus at (10,18)
    /// reframes its right neighbour (11,18) outside a ring centred on (9,18).
    #[test]
    fn a06_0085_edit_cactus_frame_tail_reframes_the_outer_neighbour() {
        let mut w = object_world();
        set_active(&mut w, 10, 19, 53); // sand base
        set_active(&mut w, 10, 18, 80); // cactus ring cell
        let cidx = w.index(10, 18);
        w.tiles[cidx].frame_x = 999;
        w.tiles[cidx].frame_y = 999;
        set_active(&mut w, 11, 18, 0); // dirt right of the cactus, outside x<=10
        let oidx = w.index(11, 18);
        w.tiles[oidx].frame_x = 999;
        w.tiles[oidx].frame_y = 999;
        let mut rng = UnifiedRandom::new(7);
        square_tile_frame_gen(&mut w, 9, 18, &mut rng);
        assert_ne!(
            (w.tiles[cidx].frame_x, w.tiles[cidx].frame_y),
            (999, 999),
            "CactusFrame rewrites the cactus frame"
        );
        assert_eq!(
            (w.tiles[oidx].frame_x, w.tiles[oidx].frame_y),
            crate::framing::frame_of_variant(&w, 11, 18, w.frame_number(oidx) as usize)
                .expect("dirt frame"),
            "the cactus tail reframes the neighbour outside the 3x3 ring"
        );
    }

    /// A06-0003 / `WorldGen.cs:82889-82891`, `:86490-86494`: the runtime
    /// `SquareTileFrame` cosmetic tail still runs `TileFrameImportant`'s
    /// `CheckTorch` arm and drops a support-less torch in the 3x3 ring.
    #[test]
    fn a06_0003_runtime_square_frame_gen_keeps_check_torch() {
        let mut w = object_world();
        set_object_cell(&mut w, 11, 18, 4, 0, 0); // floating torch, no wall/support
        let mut rng = rng();
        square_tile_frame_gen(&mut w, 10, 18, &mut rng);
        assert!(
            !w.tile(11, 18).unwrap().active(),
            "the unsupported torch is killed by CheckTorch (:87772)"
        );
    }

    /// A06-0003 / `WorldGen.cs:82889`, `:86490-86494`: under
    /// `generatingWorld` the cosmetic half is skipped (no `Next(0, 3)` roll,
    /// no generic frame rewrite) but `TileFrameImportant`'s `CheckTorch` still
    /// runs — the worldgen `square_tile_frame_gen_worldgen` wrapper.
    #[test]
    fn a06_0003_worldgen_square_frame_gen_checks_torch_without_cosmetic_roll() {
        let mut w = object_world();
        set_active(&mut w, 10, 18, 32);
        let ci = w.index(10, 18);
        w.tiles[ci].frame_x = 999;
        w.tiles[ci].frame_y = 999;
        set_object_cell(&mut w, 11, 18, 4, 0, 0);
        let mut rng = UnifiedRandom::new(5);
        let before = rng.clone();
        square_tile_frame_gen_worldgen(&mut w, 10, 18, &mut rng);
        assert!(
            !w.tile(11, 18).unwrap().active(),
            "CheckTorch runs under generatingWorld (:86490-86494)"
        );
        assert_eq!(rng, before, "no TileFrameCosmetic Next(0, 3) while generating");
        let t = *w.tile(10, 18).unwrap();
        assert_eq!(
            (t.frame_x, t.frame_y),
            (999, 999),
            "no generic frame rewrite while generating"
        );
    }

    /// A06-0003 / `WorldGen.cs:82862-82868`, `:86490-86494`: the single-cell
    /// worldgen wrappers (`tile_frame_gen_legacy`, `tile_frame_at_gen`) also
    /// run `CheckTorch` for a torch cell.
    #[test]
    fn a06_0003_worldgen_single_tile_frame_runs_check_torch() {
        let mut w = object_world();
        set_object_cell(&mut w, 11, 18, 4, 0, 0);
        tile_frame_gen_legacy(&mut w, 11, 18);
        assert!(
            !w.tile(11, 18).unwrap().active(),
            "tile_frame_gen_legacy runs CheckTorch"
        );

        let mut w = object_world();
        set_object_cell(&mut w, 11, 18, 4, 0, 0);
        let mut destroy_object = false;
        let mut kill = TileKill::default();
        let mut rng = rng();
        tile_frame_at_gen(&mut w, 11, 18, false, &mut destroy_object, &mut kill, &mut rng);
        assert!(
            !w.tile(11, 18).unwrap().active(),
            "tile_frame_at_gen runs CheckTorch"
        );
        assert!(
            kill.cell_kills
                .iter()
                .any(|c| c.kind == 4 && c.x == 11 && c.y == 18),
            "the torch kill is recorded"
        );
    }

    /// A06-0001 — `WorldGen.KillTile` on a client (`Main.netMode == 1`): the
    /// `netMode != 1` arms skipped by the thread-local `NET_CLIENT_KILL` gate
    /// (`kill_tile_with_chests_net` / `with_net_client_kill`): the 481-483
    /// brick chain (`:64418`), the 58/230/ice liquid arm (`:64520`), the
    /// tombstone-85 ghost roll (`:44142`), and
    /// `CheckTileBreakability2_ShouldTileSurvive`'s early false (`:63094`).
    #[test]
    fn a06_0001_client_kill_gates_match_net_mode_1() {
        // `WorldGen.cs:63094-63097` — `if (Main.netMode == 1) return false;`.
        let w = object_world();
        let chest = Tile {
            kind: 21,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        assert!(
            should_tile_survive(&w, &chest, 10, 18, 21, &|_, _| true),
            "host: a stocked chest survives"
        );
        assert!(
            !with_net_client_kill(true, || should_tile_survive(
                &w,
                &chest,
                10,
                18,
                21,
                &|_, _| true
            )),
            "client: ShouldTileSurvive answers false before the chest probe"
        );

        // `WorldGen.cs:64520-64537` — the liquid arm is inside `if (Main.netMode != 1)`:
        // the client breaks hellstone 58 locally but leaves no lava behind.
        let tall_world = || {
            let mut w = World::new("t".into(), 40, 400);
            w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
            w.compute_column_surface();
            w.compute_chunks();
            w
        };
        let mut host_w = tall_world();
        set_object_cell(&mut host_w, 10, 250, 58, 0, 0);
        let _ = kill_tile(&mut host_w, 10, 250, false, &mut rng()).expect("host 58 breaks");
        assert_eq!(host_w.tile(10, 250).unwrap().liquid, 128, "host leaves lava");
        let mut client_w = tall_world();
        set_object_cell(&mut client_w, 10, 250, 58, 0, 0);
        let _ = with_net_client_kill(true, || {
            kill_tile(&mut client_w, 10, 250, false, &mut rng())
        })
        .expect("client 58 breaks locally");
        let t = client_w.tile(10, 250).unwrap();
        assert_eq!(t.kind, 0, "the hit cell still clears locally");
        assert_eq!(t.liquid, 0, "client skips the liquid arm");

        // `WorldGen.cs:64418-64480` — the 481-483 chain and its debris are
        // `Main.netMode != 1` gated: the client kills only the hit brick.
        let seed = (0..500)
            .find(|s| UnifiedRandom::new(*s).next_range(0, 6) == 0)
            .unwrap();
        let bricks_world = || {
            let mut w = object_world();
            set_object_cell(&mut w, 10, 18, 481, 0, 0);
            set_object_cell(&mut w, 9, 18, 482, 0, 0);
            w
        };
        let mut host_w = bricks_world();
        let host_kill = kill_tile(&mut host_w, 10, 18, false, &mut UnifiedRandom::new(seed))
            .expect("host 481 breaks");
        assert_eq!(
            host_kill.brick_debris,
            vec![(9, 18, 737), (10, 18, 736)],
            "host chains the neighbour brick and records both shards"
        );
        assert!(!host_w.tile(9, 18).unwrap().active(), "host chain kills 9,18");
        let mut client_w = bricks_world();
        let client_kill = with_net_client_kill(true, || {
            kill_tile(&mut client_w, 10, 18, false, &mut UnifiedRandom::new(seed))
        })
        .expect("client 481 breaks locally");
        assert!(
            client_kill.brick_debris.is_empty(),
            "client records no brick debris: {:?}",
            client_kill.brick_debris
        );
        assert!(
            client_w.tile(9, 18).unwrap().active(),
            "the neighbour brick survives the client's local break"
        );
        assert!(
            !client_w.tile(10, 18).unwrap().active(),
            "the hit brick still clears locally"
        );

        // `WorldGen.cs:44142-44145` — `if (Main.netMode == 1) break;` before
        // the ghost roll: the client records no ghost_summons (the 321
        // tombstone check drop preceding the gate still fires).
        let seed = (0..200i32)
            .find(|s| UnifiedRandom::new(*s).next_range(0, 8) == 0)
            .expect("a seed rolling 0 in Next(8)");
        let tomb_world = || {
            let mut w = object_world();
            for k in 0..2i16 {
                for l in 0..2i16 {
                    set_object_cell(
                        &mut w,
                        10 + i32::from(k),
                        18 + i32::from(l),
                        85,
                        k * 18,
                        l * 18,
                    );
                }
            }
            w
        };
        let mut host_w = tomb_world();
        let host_kill = kill_tile(&mut host_w, 10, 20, false, &mut UnifiedRandom::new(seed))
            .expect("host floor dies");
        assert_eq!(host_kill.ghost_summons, vec![(10, 19)], "host rolls the ghost");
        let mut client_w = tomb_world();
        let client_kill = with_net_client_kill(true, || {
            kill_tile(&mut client_w, 10, 20, false, &mut UnifiedRandom::new(seed))
        })
        .expect("client floor dies");
        assert!(
            client_kill.ghost_summons.is_empty(),
            "client breaks before the tombstone ghost roll"
        );
        assert!(
            client_kill
                .object_drops
                .iter()
                .any(|d| d.tile_kind == 85 && d.item == Some(321)),
            "the ungated tombstone 321 drop still records"
        );
    }

    /// A06-0029 / `WorldGen.cs:86807-86886` — `TileFrameImportant`'s planter
    /// box 380 arm rewrites `frameX` from the left/right solid kinds:
    /// 18 both 380, 36 left only, 54 right only / left open, 0 otherwise
    /// (after the `tileStone` fold and the echo merge cull).
    #[test]
    fn a06_0029_planter_box_380_reframes_frame_x() {
        let frame_for = |left: Option<u16>, right: Option<u16>, echo_right: bool| -> i16 {
            let mut w = object_world();
            set_object_cell(&mut w, 10, 18, 380, 999, 0);
            if let Some(k) = left {
                set_object_cell(&mut w, 9, 18, k, 0, 0);
            }
            if let Some(k) = right {
                set_object_cell(&mut w, 11, 18, k, 0, 0);
                if echo_right {
                    w.set_invisible_block(11, 18, true);
                }
            }
            let mut destroy_object = false;
            let mut kill = TileKill::default();
            tile_frame_at(&mut w, 10, 18, &mut destroy_object, &mut kill, &mut rng());
            w.tile(10, 18).unwrap().frame_x
        };
        assert_eq!(frame_for(Some(380), Some(380), false), 18, "both 380");
        assert_eq!(frame_for(Some(380), None, false), 36, "left 380 only");
        assert_eq!(frame_for(Some(380), Some(1), false), 36, "left 380, right stone");
        assert_eq!(frame_for(None, Some(380), false), 0, "right 380 only");
        assert_eq!(frame_for(Some(1), Some(380), false), 0, "left stone, right 380");
        assert_eq!(frame_for(None, None, false), 54, "open both sides");
        assert_eq!(frame_for(Some(1), None, false), 54, "left solid, right open");
        assert_eq!(
            frame_for(Some(380), Some(380), true),
            36,
            "echo-hidden right neighbour is culled (GetTileMergeCulling)"
        );
    }

    /// A06-0030 / `WorldGen.cs:59802-59805`, `:46505` — `Main.netMode == 1`:
    /// `CheckLilyPad` returns at the top (no walk/move/kill), `CheckAlch`
    /// skips the Fireblossom blink.
    #[test]
    fn a06_0030_lily_pad_and_alch_client_gates() {
        // Host: the unsupported pad on stone soil dies through CheckLilyPad.
        let mut host_w = object_world();
        set_object_cell(&mut host_w, 20, 18, 518, 0, 0);
        let host_kill = check_lily_pad(&mut host_w, 20, 18, |k| td::TILE_SOLID.has(k), &mut rng());
        assert!(host_kill.is_some(), "host kills the unsupported pad");
        assert!(!host_w.tile(20, 18).unwrap().active(), "host pad gone");
        // Client: the same call returns before the support walk.
        let mut client_w = object_world();
        set_object_cell(&mut client_w, 20, 18, 518, 0, 0);
        let client_kill = with_net_client_kill(true, || {
            check_lily_pad(&mut client_w, 20, 18, |k| td::TILE_SOLID.has(k), &mut rng())
        });
        assert!(client_kill.is_none(), "client CheckLilyPad returns immediately");
        assert!(
            client_w.tile(20, 18).unwrap().active(),
            "client leaves the pad to the server"
        );

        // CheckAlch style 5: host blinks 83 -> 84 on lava > 16 and the valid
        // soil clears `flag` (no kill; `WorldGen.cs:46500-46527`); client
        // skips the blink (`|| Main.netMode == 1`, :46505).
        let mut host_w = herb_world(57, 83, 90);
        set_liquid(&mut host_w, 10, 19, 17, true);
        assert!(
            check_alch_plan(&mut host_w, 10, 19).is_none(),
            "host blink only, no kill"
        );
        let host = host_w.tile(10, 19).unwrap();
        assert!(host.active() && host.kind == 84, "host blink");
        let mut client_w = herb_world(57, 83, 90);
        set_liquid(&mut client_w, 10, 19, 17, true);
        let plan = with_net_client_kill(true, || check_alch_plan(&mut client_w, 10, 19));
        assert!(plan.is_none(), "client CheckAlch skips the blink and the kill");
        let t = client_w.tile(10, 19).unwrap();
        assert!(t.active() && t.kind == 83, "client Fireblossom stays unblinked");
    }

    /// A06-0075 — `generatingWorld` vs `isGeneratingOrLoadingWorld`: the
    /// `Liquid.AddWater` wake (`WorldGen.cs:82853`) reads `generatingWorld`;
    /// KillTile's `noItem = true` (`:64174-64177`) reads
    /// `isGeneratingOrLoadingWorld`.
    #[test]
    fn a06_0075_generating_world_vs_loading_world_gates() {
        // Load settle (`isGeneratingOrLoadingWorld` only): the liquid cell in
        // the frame square still records its wake.
        let mut load_w = object_world();
        set_liquid(&mut load_w, 10, 18, 100, false);
        let load_rec = with_generating_or_loading(|| {
            square_tile_frame_record(&mut load_w, 10, 18, &mut rng())
        });
        assert!(
            load_rec.liquid_wakes.contains(&(10, 18)),
            "load settle still wakes the liquid cell: {:?}",
            load_rec.liquid_wakes
        );
        // Worldgen (`generatingWorld`): no wake.
        let mut gen_w = object_world();
        set_liquid(&mut gen_w, 10, 18, 100, false);
        let gen_rec = crate::framing::with_generating_world(|| {
            square_tile_frame_record(&mut gen_w, 10, 18, &mut rng())
        });
        assert!(
            gen_rec.liquid_wakes.is_empty(),
            "generatingWorld skips Liquid.AddWater: {:?}",
            gen_rec.liquid_wakes
        );

        // KillTile forces noItem under isGeneratingOrLoadingWorld.
        let mut plain_w = object_world();
        let plain = kill_tile(&mut plain_w, 10, 20, false, &mut rng()).expect("floor breaks");
        assert!(!plain.suppress_cell_drop, "runtime kill reports the cell drop");
        let mut load_w = object_world();
        let forced = with_generating_or_loading(|| {
            kill_tile(&mut load_w, 10, 20, false, &mut rng())
        })
        .expect("floor breaks during the load settle");
        assert!(
            forced.suppress_cell_drop,
            "isGeneratingOrLoadingWorld forces noItem (WorldGen.cs:64174-64177)"
        );
    }

    // ---- AUDIT-5 fix7: C0626 incremental surface refresh ----

    /// C0626: `SquareTileFrame`/`KillTile` refresh `column_surface`
    /// incrementally instead of the O(height) full-column scan. Removing the
    /// top solid row lowers the surface to the next solid; breaking a
    /// non-surface cell above ground leaves it alone; placing a solid above
    /// lowers it and clearing it restores the old row.
    #[test]
    fn a5_c0626_column_surface_refresh_is_incremental() {
        let mut w = object_world();
        assert_eq!(w.surface_of(10), 20, "fixture floor starts at y=20");
        // A second solid layer so the top-row break exposes the next solid row.
        set_active(&mut w, 10, 21, 1);

        // A non-solid plant above the floor does not move the surface.
        set_active(&mut w, 10, 18, 3);
        let _ = kill_tile(&mut w, 10, 18, false, &mut rng());
        assert_eq!(
            w.surface_of(10),
            20,
            "killing an above-ground plant keeps the surface"
        );

        // Breaking the floor's top row at y=20 moves the surface to the next
        // solid row (21) without a full-column scan.
        let rec = kill_tile(&mut w, 10, 20, false, &mut rng());
        assert!(rec.is_some(), "floor cell breaks");
        assert!(!w.tile(10, 20).is_some_and(|t| t.active()));
        assert_eq!(w.surface_of(10), 21, "surface follows the next solid row");

        // A newly solid tile above the old surface lowers it; clearing that
        // tile restores the old row (`refresh_column_surface_after_edit`).
        set_active(&mut w, 10, 15, 1);
        refresh_column_surface_after_edit(&mut w, 10, 15);
        assert_eq!(
            w.surface_of(10),
            15,
            "placed solid above lowers the surface"
        );
        let idx = w.index(10, 15);
        w.tiles[idx].flags &= !FLAG_ACTIVE;
        refresh_column_surface_after_edit(&mut w, 10, 15);
        assert_eq!(
            w.surface_of(10),
            21,
            "cleared solid restores the next solid row"
        );
    }

    // ---- AUDIT-5 fix7: C0627 centre reset roll at the C# visit-5 position ----

    /// C0627: `SquareTileFrame`'s centre reset roll (`genRand.Next(0, 3)`,
    /// `WorldGen.cs:83215-83218`) is the 5th visit's TileFrameCosmetic draw,
    /// BEFORE the right-column (`dx = 1`) `Check*` routines that also draw
    /// from `genRand`. A loose moss (`184`) at `(x+1, y)` draws `Next(3)`
    /// (`kill.rs::check_long_moss`, `WorldGen.cs:85175`); the centre roll must
    /// be the first draw and the moss's the second.
    #[test]
    fn a5_c0627_centre_reset_roll_precedes_right_column_checks() {
        let mut w = object_world();
        w.frame_important[184] = true;
        set_active(&mut w, 10, 18, 1); // generic non-important centre
        set_active(&mut w, 11, 18, 184); // loose moss, right column (1,0)
        set_active(&mut w, 11, 19, 179); // moss-colour neighbour below it
        let moss_idx = w.index(11, 18);
        w.tiles[moss_idx].frame_x = 999;
        w.tiles[moss_idx].frame_y = 999;
        let centre_idx = w.index(10, 18);

        let mut rng = UnifiedRandom::new(23);
        let mut expect = UnifiedRandom::new(23);
        let expected_roll = expect.next_range(0, 3) as u8;
        let expected_moss = (expect.next_max(3) * 18) as i16;

        square_tile_frame_gen(&mut w, 10, 18, &mut rng);

        assert_eq!(
            w.frame_number(centre_idx),
            expected_roll,
            "the centre reset roll is drawn before the right-column moss check"
        );
        assert_eq!(
            w.tile(11, 18).unwrap().frame_y,
            expected_moss,
            "the loose moss Check* draws Next(3) after the centre roll"
        );
        assert_eq!(
            rng, expect,
            "exactly two draws in C# order: centre Next(0,3), then CheckLongMoss Next(3)"
        );
    }

    /// C1073 — stocked 21/467/88 survive at `:64481-64483` (after the dust
    /// phase and 57/481 chains), recording `hit_cells` (so the resolver still
    /// plays sound/dust for direct `KillTile` calls) with
    /// `survived_before_dust == false`; the cell stays standing.
    #[test]
    fn a5_c1073_stocked_container_survival_records_hit_cells() {
        for (kind, wdt) in [(21u16, 2i32), (467, 2), (88, 3)] {
            let mut w = object_world();
            for k in 0..wdt {
                for l in 0..2 {
                    set_object_cell(
                        &mut w,
                        10 + k,
                        18 + l,
                        kind,
                        (k * 18) as i16,
                        (l * 18) as i16,
                    );
                }
            }
            let rec = kill_tile_with_chests(
                &mut w,
                10,
                18,
                false,
                &mut rng(),
                |ax, ay| ax == 10 && ay == 18,
            )
            .expect("host KillTile returns the survived record");
            assert!(rec.survived, "kind {kind}: stocked container survives");
            assert!(
                !rec.survived_before_dust,
                "kind {kind}: returns at :64481 after the dust phase"
            );
            assert_eq!(rec.hit_cells.len(), 1, "kind {kind}: hit cell recorded");
            assert_eq!((rec.hit_cells[0].0, rec.hit_cells[0].1), (10, 18));
            assert!(
                w.tile(10, 18).unwrap().active(),
                "kind {kind}: the cell stays standing"
            );
        }
    }

    /// C1076 — `boulder_trap_projectile` mirrors the whole
    /// `!isGeneratingOrLoadingWorld && Main.netMode != 1` gate
    /// (`WorldGen.cs:49228`): no rolling-boulder record under worldgen/load
    /// settle, the record still lands at runtime.
    #[test]
    fn a5_c1076_boulder_trap_spawns_only_outside_generating_or_loading() {
        let boulder_world = || {
            let mut w = object_world();
            for k in 0..2 {
                for l in 0..2 {
                    set_object_cell(
                        &mut w,
                        10 + k,
                        18 + l,
                        138,
                        (k * 18) as i16,
                        (l * 18) as i16,
                    );
                }
            }
            clear_cell(&mut w, 10, 20);
            clear_cell(&mut w, 11, 20);
            w
        };
        let mut gen_w = boulder_world();
        let gen_rec =
            with_generating_or_loading(|| square_tile_frame_record(&mut gen_w, 10, 18, &mut rng()));
        assert!(
            gen_rec.boulder_projectiles.is_empty(),
            "isGeneratingOrLoadingWorld suppresses the boulder spawn: {:?}",
            gen_rec.boulder_projectiles
        );
        let mut run_w = boulder_world();
        let run_rec = square_tile_frame_record(&mut run_w, 10, 18, &mut rng());
        assert_eq!(
            run_rec.boulder_projectiles.len(),
            1,
            "runtime still records the rolling-boulder projectile"
        );
    }
}
