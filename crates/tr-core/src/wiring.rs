//! The wiring engine — `Terraria/Wiring.cs`: the four wire colours, the
//! `TripWire` → `HitWire` flood fill with the skip set and the multi-trigger
//! counter, `HitWireSingle`'s device dispatch, the `CheckMech` cooldown queue
//! and the tile-144 timers.
//!
//! Source map (line numbers into `decompiled/Terraria/Wiring.cs` unless noted):
//! - `TripWire` `:525-620` — the four sequential colour passes
//! - `HitWire` `:837-995` — the BFS: `SkipWire`, `_toProcess` counting
//!   (`Add(point, 4)`, re-entries decrement), the 4-neighbourhood walk with
//!   the per-colour wire check and the `[2, max-2]` bounds
//! - `HitWireSingle` `:996+` — the per-tile device dispatch (the actuator
//!   hook, the tile-144 timer re-trigger, the 421/422 lamp swap)
//! - `HitSwitch` `:259-525` — the switch → TripWire rect table
//! - `CheckMech` `:455-471` — the 999-slot cooldown queue,
//!   `UpdateMech` `:145-258` — the tick + the timer periods
//!   (60/180/300/30/15 by `frameX / 18`)
//!
//! Deviations (ANALYSIS "Wiring engine (M7-WIRE-1)"): the wire colours live in
//! a side table ([`WireState`]) instead of the C#'s `sTileHeader` bits — the
//! port's packed `Tile` has no header space, and the native `.trwld` save
//! therefore carries them in a dedicated v6 section ([`WireState::write`] /
//! [`WireState::read`]) whose layout is this port's own. The `.wld` tile
//! section, however, is 1:1: it writes the four colours into the chained
//! header bytes exactly where the C# does (`b2` 0x02/0x04/0x08, `b3` 0x20 —
//! `WorldFile.cs:1508-1532`) and the reader restores them
//! (`LoadWorldTiles:2614-2632`/`:2651-2654`), so only the **in-memory**
//! layout differs (S1-J-1, ANALYSIS "The tile section's four wire bits");
//! device effects that spawn entities (the traps, cannons, fireworks and the
//! mine/geyser family) are passthroughs for later M7-WIRE-2 phases — the
//! statue family (cases 105/349/531) has landed; the wire pulse animation
//! (case 419's frameX shift) is render-side.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::tile::LiquidKind;
use crate::tile::{FLAG_ACTUATOR, FLAG_INACTIVE};
use crate::unified_random::UnifiedRandom;
use crate::world::World;

/// A statue spawn request (`HitWireSingle`'s case 105, `Wiring.cs:2199-2554`, and case 531,
/// `:2068-2087`): the C# NPC/item/projectile id and the spawn pixel anchor. The app layer
/// resolves the ids to its content and runs the `MechSpawn` caps (`NPC.cs:7454`,
/// `Item.cs:41576`) — the core cannot see the entity lists, so every cap the C# takes
/// travels with the request as `cap_ids` (style 28 runs its `NPC.MechSpawn(74)` cap
/// inline against the app-stamped NPC snapshot, so its roll lands in the flood).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StatueSpawn {
    /// `NPC.NewNPC` (`NPC.cs:81729+` — the anchor is the NPC's bottom-center). `cap_ids`
    /// are the C# `NPC.MechSpawn` arguments; an **empty** list means the cap id is
    /// `npc_id` itself, which is the verbatim argument for every fixed-id arm and every
    /// `SelectRandom` arm. A non-empty list overrides that: style 63 carries
    /// `{164, 165}` (the 165 veto, `Wiring.cs:2279`) and style 28 carries `{74}`
    /// (cap 74 while the spawn is the roll, `:2426-2431`).
    Npc {
        x: i32,
        y: i32,
        npc_id: i16,
        cap_ids: &'static [i16],
        /// The `NPC.MechSpawn` measurement anchor: `(num142, num143)` — the
        /// 2×3 body's bottom edge BEFORE the `NewNPC` spawn offset
        /// (`Wiring.cs:2361`/`:2367`/`:2423`). `x`/`y` above
        /// are the spawn anchor (`num142, num143 - 12` etc.).
        cap_x: i32,
        cap_y: i32,
    },
    /// A body-gated statue spawn that the C# refuses with a smoke poof
    /// (`Wiring.cs:2347-2352` styles 64/71, `:2403-2405` style 16, `:2471-2473`
    /// style 50): `Utils.PoofOfSmoke((num142 - 4, num143 - 22) - (10, 10))`
    /// then `NetMessage.SendData(106, ...)`. The C# reaches the poof only when
    /// the `NPC.MechSpawn` cap of the same condition passed, so the app checks
    /// `cap_ids`/`npc_id` at `(cap_x, cap_y) = (num142, num143)` first and
    /// poofs at `(cap_x - 14, cap_y - 32)`.
    BlockedPoof {
        cap_x: i32,
        cap_y: i32,
        npc_id: i16,
        cap_ids: &'static [i16],
    },
    /// `Item.NewItem`: the dropped id plus the seasonal cap ids the C# checks but never
    /// drops (`Wiring.cs:2457-2462`/`:2476-2481`/`:2482-2486` — the heart's {58, 1734, 1867},
    /// the star's {184, 1735, 1868}, the bomb's {166}).
    Item {
        x: i32,
        y: i32,
        item_id: i16,
        cap_ids: &'static [i16],
        /// The `Item.MechSpawn` measurement anchor: `(num142, num143)` — the
        /// 2×3 body's bottom edge BEFORE the `NewItem` offset
        /// (`Wiring.cs:2458`/`:2477`/`:2483`).
        cap_x: i32,
        cap_y: i32,
    },
    /// The teleporting statues (styles 40/41, `Wiring.cs:2488-2543`): the anchor plus the
    /// C# NPC-id roster the app collects from (≤50, index order). The single roll and the
    /// `npc.Teleport` run app-side, where the NPC list lives.
    Teleport {
        x: i32,
        y: i32,
        roster: &'static [u16],
    },
    /// The boulder statue (case 531, `Wiring.cs:2068-2087`): the projectile-99 anchor —
    /// the app spawns kind 99, damage 70, knockback 10, velocity (0, 0).
    Boulder { x: i32, y: i32 },
}

/// The four wire colours, in `TripWire`'s pass order (`Wiring.cs:525`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WireColor {
    Red = 1,
    Blue = 2,
    Green = 3,
    Yellow = 4,
}

/// The wire colours as a sparse side table — `Tile.wire()`/`wire2()`/`wire3()`/
/// `wire4()` are `sTileHeader` bits in the C# (`Tile.cs:623-657`); the port's
/// packed 12-byte `Tile` carries no header, so the set bits live here.
#[derive(Clone, Debug, Default)]
pub struct WireState {
    red: HashSet<(i32, i32)>,
    blue: HashSet<(i32, i32)>,
    green: HashSet<(i32, i32)>,
    yellow: HashSet<(i32, i32)>,
}

impl WireState {
    pub fn get(&self, x: i32, y: i32, color: WireColor) -> bool {
        match color {
            WireColor::Red => self.red.contains(&(x, y)),
            WireColor::Blue => self.blue.contains(&(x, y)),
            WireColor::Green => self.green.contains(&(x, y)),
            WireColor::Yellow => self.yellow.contains(&(x, y)),
        }
    }

    /// `Tile.anyWire()` (`Tile.cs:659-662`): any of the four channels at the
    /// cell. W4-g15 lane 5 — the hopper-range scan (`Wiring.IsHopperInRangeOf`
    /// `Wiring.cs:2628`) reads it.
    pub fn any_at(&self, x: i32, y: i32) -> bool {
        self.red.contains(&(x, y))
            || self.blue.contains(&(x, y))
            || self.green.contains(&(x, y))
            || self.yellow.contains(&(x, y))
    }

    pub fn set(&mut self, x: i32, y: i32, color: WireColor, on: bool) {
        let set = match color {
            WireColor::Red => &mut self.red,
            WireColor::Blue => &mut self.blue,
            WireColor::Green => &mut self.green,
            WireColor::Yellow => &mut self.yellow,
        };
        if on {
            set.insert((x, y));
        } else {
            set.remove(&(x, y));
        }
    }

    /// `Tile.anyWire()` (`Tile.cs`): any of the four colour bits set.
    pub fn any(&self, x: i32, y: i32) -> bool {
        self.red.contains(&(x, y))
            || self.blue.contains(&(x, y))
            || self.green.contains(&(x, y))
            || self.yellow.contains(&(x, y))
    }

    /// A05-0197: scans only the rect's cells through [`Self::get`] (O(width *
    /// height), the same walk `TripWire`'s `_wireList` build does,
    /// `Wiring.cs:542-553`) instead of filtering the whole colour set.
    fn any_in_rect(&self, left: i32, top: i32, width: i32, height: i32, color: WireColor) -> bool {
        (left..left + width).any(|x| (top..top + height).any(|y| self.get(x, y, color)))
    }

    /// The canonical colour order — [`WireColor`]'s declaration order
    /// (Red = 1, Blue = 2, Green = 3, Yellow = 4), which is also `TripWire`'s
    /// four sequential pass order (`Wiring.cs:525`). Keep the save layout, the
    /// match arms and any per-colour iteration on this order.
    const COLORS: [WireColor; 4] = [
        WireColor::Red,
        WireColor::Blue,
        WireColor::Green,
        WireColor::Yellow,
    ];

    /// The save shape: per colour ([`Self::COLORS`]'s canonical order) a u32
    /// cell count + the (i32 x, i32 y) pairs SORTED by (x, y) — `HashSet`
    /// iteration order is unstable, the world save must be byte-deterministic.
    ///
    /// This layout is the port's native `.trwld` v6 shape: the C# has no wire
    /// section at all, because the four colours are per-tile `sTileHeader` bits
    /// packed into the tile stream (`Tile.cs:623-657`) — the port's side table
    /// needs its own section. Recorded in docs/ANALYSIS.md.
    pub fn write(&self, w: &mut crate::binio::Writer) {
        self.write_filtered(w, |_, _| true);
    }

    /// The world-save write: C# stores wires as per-tile `sTileHeader` bits
    /// serialized strictly over `0..maxTilesX-1` x `0..maxTilesY-1`
    /// (`SaveWorldTiles`, `WorldFile.cs:1453-1460`; `Tile.cs:623-672`), so
    /// cells outside the world grid are dropped instead of persisted.
    pub fn write_in_bounds(&self, w: &mut crate::binio::Writer, width: i32, height: i32) {
        self.write_filtered(w, |x, y| x >= 0 && x < width && y >= 0 && y < height);
    }

    fn write_filtered(&self, w: &mut crate::binio::Writer, keep: impl Fn(i32, i32) -> bool) {
        for color in Self::COLORS {
            let set = match color {
                WireColor::Red => &self.red,
                WireColor::Blue => &self.blue,
                WireColor::Green => &self.green,
                WireColor::Yellow => &self.yellow,
            };
            let mut cells: Vec<(i32, i32)> = set
                .iter()
                .copied()
                .filter(|&(x, y)| keep(x, y))
                .collect();
            // (x, y) ascending: `HashSet` order is unspecified, the file bytes
            // must not be.
            cells.sort_unstable();
            w.u32(cells.len() as u32);
            for (x, y) in cells {
                w.i32(x);
                w.i32(y);
            }
        }
    }

    /// The inverse; a truncated stream returns `None`. Duplicate cells collapse
    /// into the set exactly as [`Self::set`] would, and a count larger than the
    /// stream can supply is a short read, not a hang.
    pub fn read(r: &mut crate::binio::Reader<'_>) -> Option<Self> {
        Self::read_filtered(r, |_, _| true)
    }

    /// The world-save read: consumes every record but keeps only the cells
    /// inside the world grid, matching the C# tile loop (`WorldFile.cs:1453-1460`).
    pub fn read_in_bounds(
        r: &mut crate::binio::Reader<'_>,
        width: i32,
        height: i32,
    ) -> Option<Self> {
        Self::read_filtered(r, |x, y| x >= 0 && x < width && y >= 0 && y < height)
    }

    fn read_filtered(
        r: &mut crate::binio::Reader<'_>,
        keep: impl Fn(i32, i32) -> bool,
    ) -> Option<Self> {
        let mut state = Self::default();
        for color in Self::COLORS {
            let count = r.u32()?;
            let set = match color {
                WireColor::Red => &mut state.red,
                WireColor::Blue => &mut state.blue,
                WireColor::Green => &mut state.green,
                WireColor::Yellow => &mut state.yellow,
            };
            for _ in 0..count {
                let x = r.i32()?;
                let y = r.i32()?;
                if keep(x, y) {
                    set.insert((x, y));
                }
            }
        }
        Some(state)
    }
}

/// One `CheckMech` cooldown entry (`Wiring.cs:455-471`): a tile position plus
/// the ticks left on its cooldown.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Mech {
    x: i32,
    y: i32,
    time: i32,
}

/// The wiring state: the mech queue, the device cooldowns and the per-call
/// scratch (the C# statics `Wiring._mechX/...`, `_wireSkip`, `_toProcess`).
#[derive(Debug, Default)]
pub struct Wiring {
    mechs: Vec<Mech>,
    /// `Wiring.cannonCoolDown` / `bunnyCannonCoolDown` / `snowballCannonCoolDown`
    /// (`Wiring.cs:146-156` decrements; the cannons fire in M7-WIRE-2).
    cannon_cooldown: i32,
    bunny_cannon_cooldown: i32,
    snowball_cannon_cooldown: i32,
    /// `_wireSkip`: tiles already `HitWireSingle`'d in the running flood.
    skip: HashSet<(i32, i32)>,
    /// `Wiring.CurrentUser` (`Wiring.cs:67`): the player a wire-fired device
    /// belongs to, set by the `59 HitSwitch` shell (`SetCurrentUser(whoAmI)`
    /// before the trip, cleared after; `MessageBuffer.cs:2758-2762`). The
    /// cannon arm consumes it as `ai1 = owner + 1` (a14-g04-8).
    current_user: i32,
    /// `Main.netMode` mirror for `Wiring.SetCurrentUser`'s single-player
    /// override (`Wiring.cs:83-86`): `0` (the default) makes the `UpdateMech`
    /// tick reset fold onto `Main.myPlayer` (the port's single local player,
    /// slot 0); any other mode resets to 255. The app sets it through
    /// [`Self::set_net_mode`] when a net session is active.
    net_mode: i32,
    /// `NetMessage.SendTileSquare(-1, x, y, w, h)` echoes queued by
    /// `UpdateMech` (tile-144 timer reset `Wiring.cs:217`, tile-411 2×2 lamp
    /// flip `:244`) and `PixelBoxPass` (`:676`): `(x, y, w, h)`. The app
    /// drains them and broadcasts the `20` squares on the host.
    tile_square_echoes: Vec<(i32, i32, i32, i32)>,
    /// `NetMessage.SendData(59, -1, -1, null, x, y)` echoes queued by
    /// `PokeLocation` (`PressurePlateHelper.cs:162`). Drained by the app
    /// layer into `send_hit_switch`.
    hit_switch_echoes: Vec<(i32, i32)>,
    /// The entity half of `Collision.EmptyTile(ignoreTiles: true)`
    /// (`Collision.cs:1359-1378`, research/95 §8.1): the live player/NPC
    /// rectangles `(x, y, w, h)` in pixels, snapshotted by the app right
    /// before every trip entry (`stamp_wiring_entity_boxes`). tr-core has
    /// no entity store — the C# reads `Main.player`/`Main.npc` at gate
    /// time; the snapshot is the port's seam (the g4 NPC-bash closure is
    /// the reference shape). Empty = always-free (the old closure).
    entity_boxes: Vec<(f32, f32, f32, f32)>,
    /// `_toProcess`: pending multi-trigger counts — a wire reached through N
    /// paths must fire once and then stay silent for N-1 re-entries
    /// (`HitWire`'s `Add(point, 4)` + the decrement, `:915-950`).
    to_process: HashMap<(i32, i32), i32>,
    /// `Wiring._LampsToCheck` (`:31`): the logic lamps poked by wire hits.
    lamps_to_check: std::collections::VecDeque<(i32, i32)>,
    /// `Wiring._GatesNext` (`:821`): the gates whose output changed and whose
    /// own wire line re-trips after the current pass.
    gates_next: std::collections::VecDeque<(i32, i32)>,
    /// `Wiring._GatesDone` (`:699-706`).
    gates_done: HashMap<(i32, i32), bool>,
    /// The wiring RNG: the port's deterministic stand-in for the C# `Main.rand`
    /// (a `UnifiedRandom`, `Utilities/UnifiedRandom.cs`) — the one stream every
    /// wiring draw shares (the faulty-lamp roll `Wiring.cs:811`, the statue
    /// `Utils.SelectRandom` fills `:2242`/`:2251`/`:2254`/`:2429`, the cannon
    /// and firework variants `:1393`/`:1472`/`:1543`). Vanilla seeds `Main.rand`
    /// from the clock (`Main.cs:6461-6463`), so it is not reproducible; the
    /// port seeds the same generator from the world ([`Self::seed_rand`]).
    rand: UnifiedRandom,
    /// `Wiring._teleport[2]`: the two teleporter pad anchors in tile coords
    /// (the y carries the halfBrick +0.5), reset to (-1, -1) per colour pass
    /// (`Wiring.cs:554-557`).
    teleport: [(f32, f32); 2],
    /// The teleport pairs computed by the last `TripWire` (`Teleport()` runs
    /// up to four times — once per colour pass, `Wiring.cs:651-661`). The app
    /// layer drains these and moves the entities. The trailing `bool` is the
    /// `blockPlayerTeleportationForOneIteration` snapshot read at `Teleport()`
    /// time (`Wiring.cs:3225`), before `LogicGatePass` (`:714-717`) clears it.
    teleport_events: Vec<((f32, f32), (f32, f32), bool)>,
    /// The statue spawn requests from the last `TripWire` (the statue case
    /// runs inside `HitWireSingle`).
    statue_spawns: Vec<StatueSpawn>,
    /// `Wiring._inPumpX/Y` + `_outPumpX/Y` (`Wiring.cs:43-51`, the 19-cap
    /// registration at `:2117-2198`).
    in_pumps: Vec<(i32, i32)>,
    out_pumps: Vec<(i32, i32)>,
    /// The `XferWater` post-transfer `SquareTileFrame` wakes
    /// (`Wiring.cs:512`/`:516`/`:521`): every touched pump cell queues its
    /// 3×3 reframe, whose `TileFrame` re-queues each wet cell through
    /// `Liquid.AddWater` (`WorldGen.cs:81344-81346`). The engine has no
    /// LiquidSystem handle, so the positions queue here and the app wiring
    /// tick drains them into `LiquidSystem::wake_around(x, y, 1)` — the
    /// settle pump picks the teleported liquid up on its next pass
    /// (R-12-5 driver 4, the e21 pump/settle compose).
    pump_wakes: Vec<(i32, i32)>,
    /// `Wiring.blockPlayerTeleportationForOneIteration` (`Wiring.cs:3126`).
    block_player_teleportation: bool,
    /// The per-tile toggles collected by the flood (`PixelBoxPass`,
    /// `Wiring.cs:666-678`) — the pixel boxes' placement is M7-WIRE-2, the
    /// pass flip is kept for parity.
    pixel_box_triggers: HashMap<(i32, i32), u8>,
    /// Monotonic emission sequence for the deferred device requests (c27094/
    /// c27102): every trap/device shot/switch-track/hopper/extractinator/
    /// actuation-drop request is stamped with the next value at push time, so
    /// the app can drain all families in ONE wire-hit order (the C# runs each
    /// device and `Main.rand` draw inline inside `HitWireSingle`).
    emit_seq: u64,
    /// The object drops the actuation cascade produced (the
    /// `SquareTileFrame(resetFrame: false)` inside `DeActive`/`ReActive`
    /// popping unsupported objects). The app layer drains and spawns them.
    actuation_drops: Vec<(u64, crate::edit::ObjectDrop)>,
    /// The cut/drip cells the trapdoor close killed with `noItem: false`
    /// (`WorldGen.cs:52094-52100`, c27867): the hit cell + nested cascade
    /// cells whose per-cell `KillTile_DropItems` the app resolves through
    /// `cell_drops`. The app layer drains and spawns them.
    actuation_cell_kills: Vec<crate::edit::CellKillEvent>,
    /// The trap emission requests from the last flood (the case-137 trap
    /// family). The app layer spawns the projectiles.
    trap_requests: Vec<(u64, TrapRequest)>,
    /// The device shot requests from the last flood (the cannon 209, snowball
    /// 212, fireworks 216/335/338, explosives 141, mine 210, geyser 443 and
    /// toilet 497 arms). The app layer spawns the projectiles and applies the
    /// app-side gates (`BunnyCannonCanFire`, the fountain dedupe).
    device_shots: Vec<(u64, DeviceShot)>,
    /// `Wiring._currentWireColor` (`Wiring.cs:848`): the flood's colour, read
    /// by the tile-429 WireBulb arm (`:1586-1624`).
    current_color: u8,
    /// `Wiring.running` (`Wiring.cs:531`/`:654`): the flag is up while a
    /// `TripWire` walks its four colour passes; `SwitchMB`/`SwitchFountain`
    /// gate their `SkipWire` calls on it (`WorldGen.cs:51520`/`:51714`).
    running: bool,
    /// `PressurePlateHelper.PressurePlatesPressed`
    /// (`PressurePlateHelper.cs:14`): the weighted pressure plates (428) and
    /// the `bool[255]` of who holds each one down (C# `value[player]`). The
    /// key set is the serialized `World.pressure_plates` store.
    pressure_plates_pressed: HashMap<(i32, i32), [bool; 255]>,
    /// The `Dictionary<Point, bool[]>` entry slots behind
    /// `pressure_plates_pressed`: `Some(key)` is a used slot, `None` a freed
    /// one. Enumeration walks slots in index order (the C# writer's order,
    /// `WorldFile.cs:3425-3430`), and `plate_free_list` is the LIFO free list
    /// `Dictionary.Remove`/`Add` reuse (`PressurePlateHelper.cs:124`/`:150`).
    /// Mirrored into `World.pressure_plates` after every change.
    plate_slots: Vec<Option<(i32, i32)>>,
    plate_free_list: Vec<usize>,
    /// `PressurePlateHelper.NeedsFirstUpdate` (`PressurePlateHelper.cs:13`):
    /// armed at world load so the first `PressurePlateHelper.Update`
    /// (`Main.cs:17763-17765`) pokes every plate the save recorded pressed
    /// and then clears the store (`:19-31`). F-14.
    needs_first_update: bool,
    /// The announcement-box hits (`HitWireSingle`'s case 425,
    /// `Wiring.cs:1177-1233`): the `(num7, num8)` 2×2 anchor and the sign
    /// text for `Main.NewTextMultiline`. The app layer drains, applies the
    /// `AnnouncementBoxRange` distance gate and prints to the chat.
    announcement_events: Vec<(i32, i32, String)>,
    /// `HitWireSingle`'s case-455 party-toggle requests
    /// (`BirthdayParty.ToggleManualParty`, `BirthdayParty.cs:145-163`).
    party_toggles: u32,
    /// `BirthdayParty.ManualParty` (`BirthdayParty.cs:13`) mirrored in by
    /// the app layer before the wiring step; the case-455 party centre flips
    /// it INLINE in the flood (`Wiring.cs:2106-2108` → `ToggleManualParty`),
    /// so the statue style-9 arm reads the live `PartyIsUp` at the
    /// `HitWireSingle` site (`Wiring.cs:2378-2383`: the party bunny 540
    /// replaces the plain bunny 46 while the party is up). The `WorldEvents`
    /// book stays app-side; this is the read-only mirror.
    party_manual: bool,
    /// `BirthdayParty.GenuineParty` (`BirthdayParty.cs:15`): `PartyIsUp` is
    /// `GenuineParty || ManualParty` (`BirthdayParty.cs:23-33`), so a natural
    /// party keeps the flag up even when `ManualParty` toggles.
    party_genuine: bool,
    /// The switch clicks and door cues from `HitSwitch`'s seven
    /// `SoundEngine.PlaySound(28, ...)` sites (`Wiring.cs:267`/`:272`/
    /// `:285`/`:310`/`:323`/`:339`/`:375`, S1-E-21i) and `HitWireSingle`'s
    /// door arms (`Wiring.cs:1461-1488` → `WorldGen.CloseDoor`/`OpenDoor`'s
    /// `PlaySound(9/8, i*16, j*16)`, `WorldGen.cs:31906`/`:37732`), queued in
    /// one play-order list (c27093: the C# runs both inline in the wire flood,
    /// so the pitch draws interleave in hit order). The pitch draws ride the
    /// CALLER's `Main.rand` stage stream, NOT the wiring stand-in [`Self::rand`]
    /// — the app drains these and plays them on its stage's named stream
    /// (`take_sound_cues`; [`Self::take_switch_clicks`] /
    /// [`Self::take_door_cues`] remain the single-kind drains).
    sound_cues: Vec<SoundCue>,
    /// `NetMessage.SendData(19)` door/gate/trapdoor echoes (research/95
    /// §8.2): `(number, x, y, number4)` computed verbatim at the five
    /// C# sites (`Wiring.cs:1450/:1458/:1465/:1480/:1485`) — the subtype
    /// and direction the g48 apply lane's `19 ToggleDoorState` dispatch
    /// reads (`MessageBuffer.cs:1299-1334`). SP is a no-op sink (the C#
    /// `SendData` returns at `Main.netMode == 0`, `NetMessage.cs:341-344`);
    /// the MP send attaches with the g48b codec lane (contract note).
    door_echoes: Vec<(i32, i32, i32, i32)>,
    /// `HitWireSingle`'s case-314 switch-track flips (`Wiring.cs:1744-1748` →
    /// `Minecart.FlipSwitchTrack`, `Minecart.cs:1296-1319`): the hit cell after
    /// `CheckMech(5)` passes. The app owns the track-frame table and the flip.
    switch_track_flips: Vec<(u64, i32, i32)>,
    /// `HitWireSingle`'s cases 21/467 hopper pulls (`Wiring.cs:2060-2063` →
    /// `Wiring.Hopper`, `:2718-2759`): the hit cell + kind. The app resolves
    /// the 2×2 anchor, the `CheckMech(60)`/locked/in-use gates and the chest
    /// fill (the item pool + chest store live app-side).
    hopper_requests: Vec<(u64, i32, i32, u16)>,
    /// `HitWireSingle`'s cases 219/642 extractinator rolls (`Wiring.cs:2064-
    /// 2067` → `Wiring.Extractinator`, `:2633-2664`): the hit cell + kind. The
    /// app resolves the 3×3 anchor, the `CheckMech(60)`/chest gates and the
    /// `ExtractinatorHelper` roll (the chest store + drop pool live app-side).
    extractinator_requests: Vec<(u64, i32, i32, u16)>,
    /// `Animation.NewTemporaryAnimation` requests from the last flood
    /// (`HitWireSingle`'s cases 349/593/594, `Wiring.cs:1706-1708`/`:1738-1742`/
    /// `:2444`/`:2583`): the app registers them into the shared
    /// `TemporaryAnimations` registry.
    temporary_animation_requests: Vec<TemporaryAnimationRequest>,
    /// The live pool snapshot stamped by the app before a wiring entry
    /// ([`Self::set_fountain_anchors`]): the `(ai[0], ai[1])` anchors of the
    /// active firework fountains (419-422, `aiStyle == 73`) — the C# pool scan
    /// in `HitWireSingle`'s case 338 (`Wiring.cs:1536-1543`).
    fountain_anchors: Vec<(f32, f32)>,
    /// The anchors of the fountains this flood already spawned (the C#
    /// `NewProjectile` runs inline, so a second fountain in the same flood
    /// sees the first); the app clears it with [`Self::clear_pending_pool`]
    /// after the device drain.
    pending_fountain_anchors: Vec<(f32, f32)>,
    /// The live pool snapshot stamped by the app ([`Self::set_spiky_ball_centers`]):
    /// the Center of every active spiky ball (185) — the distance rings of the
    /// ceiling trap's cap (`Wiring.cs:1985-2027`).
    spiky_ball_centers: Vec<(f32, f32)>,
    /// The Centers of the spiky balls this flood queued (spawned inline in the
    /// C#, so a later ceiling trap's cap counts them); cleared by the app after
    /// the trap drain ([`Self::clear_pending_pool`]).
    pending_spiky_ball_centers: Vec<(f32, f32)>,
    /// The burnt-out logic gates' smoke poofs (`Wiring.cs:824-826`): `(x, y)`
    /// world pixels (`(lampX, i) * 16 - (10, 10)`), drained by the app into
    /// `Utils.PoofOfSmoke` + the `106` broadcast.
    logic_poofs: Vec<(f32, f32)>,
    /// The live NPC snapshot stamped by the app before a wiring entry
    /// ([`Self::set_npc_mech_snapshot`]): `(x, y, cs_id)` of every active NPC —
    /// the C# `NPC.MechSpawn` scan (`NPC.cs:7454-7526`) that gates style 28's
    /// `SelectRandom` roll inside `HitWireSingle` (`Wiring.cs:2426-2431`).
    npc_snapshot: Vec<(f32, f32, u16)>,
}

/// `NPC.MechSpawn` (`NPC.cs:7454-7526`): `entities` yields the active NPCs'
/// positions and C# NPC ids. `cap_ids` is the request's cap list — the C#
/// `MechSpawn` argument for every id in it must pass (an empty list means
/// "cap on `request_id`"). The distance is measured from the entity's
/// `position` (the port's `n.x/n.y` top-left, as in the C#).
pub fn npc_mech_spawn<I>(entities: I, cap_ids: &[u16], request_id: u16, x: f32, y: f32) -> bool
where
    I: IntoIterator<Item = (f32, f32, u16)>,
{
    let mut ids: Vec<u16> = cap_ids.to_vec();
    if ids.is_empty() {
        ids.push(request_id);
    }
    let positions: Vec<(f32, f32, u16)> = entities.into_iter().collect();
    for id in ids {
        let (mut global, mut near, mut mid) = (0u32, 0u32, 0u32);
        for &(ex, ey, etype) in &positions {
            if !mech_spawn_matches(id, etype) {
                continue;
            }
            global += 1;
            let dist = ((ex - x).powi(2) + (ey - y).powi(2)).sqrt();
            if dist < 200.0 {
                near += 1;
            }
            if dist < 600.0 {
                mid += 1;
            }
        }
        if near >= 3 || mid >= 6 || global >= 10 {
            return false;
        }
    }
    true
}

/// `NPC.MechSpawn`'s per-NPC membership test (`NPC.cs:7462-7517`): the
/// request id selects a family arm — an `else if` chain, so only the ids
/// named on the request side broaden — and the exact type always matches
/// first. The dragonfly arm is `NPCID.Sets.IsDragonfly[type]` on both
/// sides: the seven ids 595-601 (`NPCID.cs:10431`).
fn mech_spawn_matches(request: u16, npc_type: u16) -> bool {
    if npc_type == request {
        return true;
    }
    match request {
        74 | 297 | 298 => matches!(npc_type, 74 | 297 | 298), // the birds
        46 | 540 | 303 | 337 => matches!(npc_type, 46 | 540 | 303 | 337), // the bunnies
        362 | 364 => matches!(npc_type, 362 | 363 | 364 | 365), // the ducks
        602 => matches!(npc_type, 602 | 603),                 // the seagulls
        608 => matches!(npc_type, 608 | 609),
        616 | 617 => matches!(npc_type, 616 | 617),           // the turtles
        // `else if (type == 55 && Main.npc[i].type == 230)`: the exact 55
        // already matched above, so this arm adds only the gold variant.
        55 => npc_type == 230,
        // `NPCID.Sets.IsDragonfly[type] && NPCID.Sets.IsDragonfly[npc.type]`.
        _ => is_dragonfly(request) && is_dragonfly(npc_type),
    }
}

/// `NPCID.Sets.IsDragonfly` (`NPCID.cs:10431`): ids 595-601.
fn is_dragonfly(id: u16) -> bool {
    matches!(id, 595 | 596 | 597 | 598 | 599 | 600 | 601)
}

/// One ordered sound cue from the wiring flood (c27093): a switch click
/// (`PlaySound(28)`, the position is the click site in world pixels) or a
/// successful door open/close (`PlaySound(8/9)`, `(open, px, py)`). The C#
/// plays both inline inside `HitWireSingle`/`HitSwitch` in wire-hit order, so
/// one list keeps the shared stage-stream pitch draws in that order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundCue {
    SwitchClick(i32, i32),
    Door(bool, i32, i32),
}

/// One `Animation.NewTemporaryAnimation` request (`Animation.cs:102-118`)
/// queued by the wiring flood (349/593/594).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TemporaryAnimationRequest {
    pub animation_type: i32,
    pub tile_type: u16,
    pub x: i32,
    pub y: i32,
    /// The C# site also calls `NetMessage.SendTemporaryAnimation(-1, ...)` on
    /// top of the host send `NewTemporaryAnimation` performs itself
    /// (`Wiring.cs:1708`/`:1742` — 593/594 only).
    pub relay: bool,
}

/// A device shot request: one `Projectile.NewProjectile` call from the device
/// arms, in its verbatim argument order — the cannon (`Wiring.cs:1338-1342` →
/// `WorldGen.ShootFromCannon :51112-51227`), the snowball (`:1404-1412`), the
/// fireworks (`WorldGen.cs:62757-62797`, `:1511-1547`), the explosives/mine/geyser/toilet
/// (`:2109-2116`, `:3157-3165`, `:3167-3201`, `:1495-1506`). `ai0/ai1` carry the
/// C#'s `ai0/ai1` arguments (the fireworks box/fountain anchors, the bunny's
/// `1, owner+1`); every other arm passes 0. The app spawns when the projectile
/// family is ported (`proj_data`) and drops it with an ANALYSIS note otherwise.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeviceShot {
    pub kind: u16,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub damage: i32,
    pub knock_back: f32,
    pub ai0: f32,
    pub ai1: f32,
    /// E5-3 (retired: the firework fountain now rolls `419 + Next(4)` inline
    /// at hit order after the pool dedupe, `Wiring.cs:1535-1547`): legacy
    /// marker, always `false` on every emitted device shot.
    pub deferred_roll: bool,
}

/// A trap emission request (`HitWireSingle`'s case 137, `Wiring.cs:1764-2056`):
/// the engine resolves the variant, the `CheckMech` cooldown, the direction
/// decode and the speed/damage tables; the app layer spawns the projectile
/// (`Shot`) or runs the spiky ball's 1000-slot proximity cap first (`Spear` —
/// the scan reads the projectile pool, so it lives app-side).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TrapRequest {
    /// A direct emission: the dart/super dart/flame/venom dart family and the
    /// spear trap's projectile — every arm the C#'s shared
    /// `if (num95 != 0)` tail spawns once (`Wiring.cs:2051-2054`).
    Shot {
        x: f32,
        y: f32,
        vx: f32,
        vy: f32,
        kind: u16,
        damage: i32,
    },
    /// The spiky ball trap's variant (185 SpikyBallTrap, `ProjectileID.cs:924`;
    /// the variant name is the port's WIRE-1 legacy — the 186 SpearTrap emits
    /// a `Shot`). The engine pre-rolls the ±1 px spread
    /// (`Main.rand.Next(...) * 0.05f`, `Wiring.cs:1888-1889` floor / `:2030-2031`
    /// ceiling — the `speedX` roll first, then `speedY`), and `count_kind` is
    /// the projectile type the C#'s cap loop counted: **0** on the floor (F1 —
    /// `num95` is still 0 at that loop, `:1819-1821`, and `ProjectileID.None`
    /// means no live slot can match, so the cap never blocks) and **185** on
    /// the ceiling (`num95 = 185` is assigned before its loop, `:1983`). The
    /// ceiling −7 arm emits this variant **twice** from the one roll set
    /// (F2 — the C# spawns inside the case, `:2035`, and again in the
    /// shared tail, `:2051-2054`). The engine applies the cap against the
    /// app-stamped pool snapshot by counting the active `count_kind`
    /// projectiles within the distance rings off `(i*16+8, j*18+8)` (the 18 is
    /// verbatim, F3) and blocks at ≤ 0.
    Spear {
        x: f32,
        y: f32,
        vx: f32,
        vy: f32,
        damage: i32,
        /// The C# `num95` the cap loop tested — 0 (`ProjectileID.None`,
        /// `ProjectileID.cs:554`) on the floor, 185 (SpikyBallTrap) on the
        /// ceiling.
        count_kind: u16,
        /// The proximity cap's measurement anchor — `(i*16+8, j*18+8)`
        /// (`Wiring.cs:1823` floor / `:1989` ceiling). The **18** is verbatim
        /// (F3): the cap reads the trap's row scaled by 18, NOT the spawn
        /// point's 16, and measures against the projectile's `Center` (the
        /// app adds the half-box). Distinct from the spawn `x`/`y`.
        cap_x: f32,
        cap_y: f32,
        /// Retired (always `false`): both arms roll inline in the flood —
        /// the ceiling after its cap passes (`Wiring.cs:2030-2031`), the floor
        /// with its cap counting kind 0 and never blocking (`:1888-1889`).
        deferred_roll: bool,
    },
}

/// The multi-trigger count a wire cell carries when first reached
/// (`HitWire`'s `_toProcess.Add(point, 4)`).
const TO_PROCESS_COUNT: i32 = 4;
/// `CheckMech`'s queue cap (`Wiring.cs:466`).
const MAX_MECHS: usize = 999;

/// `TileID.Sets.NotReallySolid` (`TileID.cs:359`) - the "solid" kinds that
/// never gain the inactive state (doors 10 included).
const NOT_REALLY_SOLID: [u16; 3] = [387, 388, 10];
/// `DeActive`'s forced flag=false set (`Wiring.cs:3287-3295`): the vines and
/// the other half-solid kinds that never actuate even though the C# counts
/// them solid.
const DEACTIVE_SOLID_EXCEPTIONS: [u16; 7] = [314, 379, 386, 387, 388, 389, 476];
/// `TileID.Sets.PreventsActuationUnder` (`TileID.cs:313`): the tile kinds
/// that must not sit on an actuated block — the chests, the dolls, the
/// sensor family (an actuated support would pop them through
/// `SquareTileFrame`).
const PREVENTS_ACTUATION_UNDER: [u16; 11] = [21, 467, 26, 77, 88, 470, 475, 237, 597, 441, 468];
/// The empty `cap_ids` list: the app caps on the request's own `npc_id`.
const NO_CAPS: &[i16] = &[];
/// Style 28's `Utils.SelectRandom` list (`Wiring.cs:2429`): the cap is 74, the
/// spawn is the roll. The app rolls it only after `NPC.MechSpawn(74)` passes.
const STATUE_28_CHOICES: &[i16] = &[74, 297, 298];
/// The teleporting statues' rosters (`Wiring.cs:2424` — style 40, `:2452` — style 41):
/// the C# NPC types the app collects its (≤50) candidates from.
const TELEPORT_ROSTER_A: &[u16] = &[
    17, 19, 22, 38, 54, 107, 108, 142, 160, 207, 209, 227, 228, 229, 368, 369, 550, 441, 588,
];
const TELEPORT_ROSTER_B: &[u16] = &[18, 20, 124, 178, 208, 353, 633, 663];

/// `Wiring.Teleport`'s entity half (c27092): `TripWire` calls the hook right
/// after each registered pad pair passed the too-close reject
/// (`Wiring.cs:651-661`), i.e. synchronously inside the `Teleport()` walk and
/// before `PixelBoxPass`/`LogicGatePass` (`:664-665`) and any later mech trip
/// of the same `UpdateMech`. `tr-core` has no entity store, so the app owns
/// the hook: it moves the matching player/NPCs and re-stamps the entity boxes
/// at the C# position (`Wiring.cs:3237`/`:3253`). The hook CONSUMES the event
/// (it is not queued); `None` (tests, edit-time trips) keeps the old queue
/// path for [`Wiring::take_teleport_events`].
pub type TeleportHook<'a> = &'a mut dyn FnMut(&mut Wiring, ((f32, f32), (f32, f32), bool));

impl Wiring {
    pub fn new() -> Self {
        // `Wiring.CurrentUser = 255` (`Wiring.cs:67`).
        Self {
            current_user: 255,
            ..Self::default()
        }
    }

    /// `Wiring.SetCurrentUser` (`Wiring.cs:77-88`): the caller sets the
    /// wire-fire's owner before `hit_switch` and clears it after
    /// (`MessageBuffer.cs:2758-2770`); an out-of-range `plr` (`< 0` or
    /// `> 255`) folds onto 255 (`:79-82`), and `Main.netMode == 0` forces
    /// `Main.myPlayer` (`:83-86` — the port's single local player, slot 0).
    /// The per-tick `SetCurrentUser()` reset in [`Self::update`] folds
    /// through the mirrored [`Self::net_mode`] the same way.
    pub fn set_current_user(&mut self, user: i32) {
        let mut plr = if (0..=255).contains(&user) {
            user
        } else {
            255
        };
        if self.net_mode == 0 {
            plr = 0;
        }
        self.current_user = plr;
    }

    /// Mirrors `Main.netMode` for `SetCurrentUser`'s single-player override
    /// (`Wiring.cs:83-86`): the app sets `0` (or leaves the default) in
    /// single-player and `1`/`2` in a net session, so [`Self::update`]'s
    /// `SetCurrentUser()` tick reset folds to `Main.myPlayer` (slot 0) in SP
    /// and to 255 in MP.
    pub fn set_net_mode(&mut self, net_mode: i32) {
        self.net_mode = net_mode;
    }

    /// The pool snapshots (the C# `HitWireSingle` cases 137/338 scan the live
    /// `Main.projectile` pool): the app stamps the active fountain anchors
    /// (419-422) and the spiky-ball Centers before a wiring entry.
    pub fn set_fountain_anchors(&mut self, anchors: Vec<(f32, f32)>) {
        self.fountain_anchors = anchors;
    }

    pub fn set_spiky_ball_centers(&mut self, centers: Vec<(f32, f32)>) {
        self.spiky_ball_centers = centers;
    }

    /// The live NPC snapshot stamped by the app before a wiring entry: the
    /// `(x, y, cs_id)` of every active NPC, read by `NPC.MechSpawn` for the
    /// style-28 statue cap (`Wiring.cs:2427`) so the `SelectRandom` roll draws
    /// INLINE inside the flood instead of being deferred past it.
    pub fn set_npc_mech_snapshot(&mut self, npcs: Vec<(f32, f32, u16)>) {
        self.npc_snapshot = npcs;
    }

    /// Clears the flood-local pending pool entries after the app's spawn
    /// drains (see [`Self::set_fountain_anchors`]).
    pub fn clear_pending_pool(&mut self) {
        self.pending_fountain_anchors.clear();
        self.pending_spiky_ball_centers.clear();
    }

    /// Drains the burnt-out logic gates' smoke poof positions
    /// (`Wiring.cs:824-826`), in gate-pass order.
    pub fn take_logic_poofs(&mut self) -> Vec<(f32, f32)> {
        std::mem::take(&mut self.logic_poofs)
    }

    /// Seeds the wiring RNG stream (call once per world load) — the port's
    /// deterministic stand-in for the C# `Main.rand` global, which vanilla
    /// seeds from the clock (`Main.cs:6461-6463`) and is therefore not
    /// reproducible; the port seeds the same generator from the world.
    pub fn seed_rand(&mut self, seed: u64) {
        self.rand = UnifiedRandom::new(seed as i32);
        // `LoadWeightedPressurePlates` (`WorldFile.cs:3373-3384`) arms
        // `PressurePlateHelper.NeedsFirstUpdate = true`; `seed_rand` is the
        // once-per-world-load hook (`app/mod.rs`'s `enter_loaded_world`), so
        // F-14's one-shot wake-up rides it.
        self.needs_first_update = true;
    }

    /// `PressurePlateHelper.Update` (`PressurePlateHelper.cs:19-31`): on the
    /// first update after a load, poke every plate the save recorded pressed
    /// (the `PressurePlatesPressed` keys — the port's `World.pressure_plates`
    /// store), then clear it and drop the flag. The player's live position
    /// re-derives the pressed set from the next `UpdatePlayerPosition`.
    pub fn pressure_plate_wakeup(&mut self, world: &mut World) {
        // `if (Main.netMode == 1 || !NeedsFirstUpdate) return;`
        // (`PressurePlateHelper.cs:21-24`): a net client leaves the flag and
        // the pressed set untouched.
        if self.net_mode == 1 || !self.needs_first_update {
            return;
        }
        self.needs_first_update = false;
        // `foreach (var key in PressurePlatesPressed.Keys) PokeLocation(key)`.
        let plates = std::mem::take(&mut world.pressure_plates);
        for p in &plates {
            self.poke_location(world, p.x, p.y);
        }
        // `PressurePlatesPressed.Clear()` (`:28`).
        self.pressure_plates_pressed.clear();
        self.plate_slots.clear();
        self.plate_free_list.clear();
    }

    /// `LoadWeightedPressurePlates` (`WorldFile.cs:3435-3445`): `Reset()`
    /// (`PressurePlateHelper.cs:33-40`) clears the dictionary and then every
    /// saved point is added with a fresh `bool[255]` (`:3443`), with
    /// `NeedsFirstUpdate = true` (`:3438`). The saved order is the dictionary
    /// slot order after a `Reset` (fresh slots `0..n`), so the loaded points
    /// seed `plate_is_pressed` and the first wake-up pokes and clears them.
    pub fn load_pressure_plates(&mut self, world: &World) {
        self.pressure_plates_pressed.clear();
        self.plate_slots.clear();
        self.plate_free_list.clear();
        for p in &world.pressure_plates {
            if self
                .pressure_plates_pressed
                .insert((p.x, p.y), [false; 255])
                .is_none()
            {
                self.plate_slots.push(Some((p.x, p.y)));
            }
        }
        self.needs_first_update = true;
    }

    /// Rewrites `World.pressure_plates` from the slot table in slot order
    /// (the `Dictionary` enumeration order `SaveWeightedPressurePlates`
    /// writes, `WorldFile.cs:3426-3430`).
    fn plate_store_write(&self, world: &mut World) {
        world.pressure_plates = self
            .plate_slots
            .iter()
            .flatten()
            .map(|&(x, y)| crate::wld::sections::WldPressurePlate { x, y })
            .collect();
    }

    /// Whether the slot table still flattens to `World.pressure_plates`.
    fn plate_slots_match(&self, world: &World) -> bool {
        let mut slots = self.plate_slots.iter().flatten();
        let mut plates = world.pressure_plates.iter();
        loop {
            match (slots.next(), plates.next()) {
                (Some(&(x, y)), Some(p)) => {
                    if p.x != x || p.y != y {
                        return false;
                    }
                }
                (None, None) => return true,
                _ => return false,
            }
        }
    }

    /// `Dictionary.Add` slot bookkeeping: pop the most recently freed slot
    /// (LIFO free list) or append a new one, then mirror the slot order into
    /// `World.pressure_plates`.
    fn plate_slot_insert(&mut self, world: &mut World, key: (i32, i32)) {
        match self.plate_free_list.pop() {
            Some(index) if index < self.plate_slots.len() => {
                self.plate_slots[index] = Some(key);
            }
            _ => self.plate_slots.push(Some(key)),
        }
        self.plate_store_write(world);
    }

    /// `Dictionary.Remove` slot bookkeeping: the entry's slot is freed onto
    /// the LIFO free list (`PressurePlateHelper.cs:150`), then the slot order
    /// is mirrored into `World.pressure_plates`.
    fn plate_slot_remove(&mut self, world: &mut World, key: (i32, i32)) {
        if let Some(index) = self.plate_slots.iter().position(|s| *s == Some(key)) {
            self.plate_slots[index] = None;
            self.plate_free_list.push(index);
        }
        self.plate_store_write(world);
    }

    /// `Main.rand.Next(n)` (`Utilities/UnifiedRandom.cs:134-141`) — the one
    /// stream every wiring draw shares: the faulty-lamp share (`Wiring.cs:811`),
    /// `Utils.SelectRandom`'s fills (`:2242`/`:2251`/`:2254`/`:2429`), the cannon
    /// and firework variants (`:1393`/`:1472`/`:1543`) and, through this public
    /// method, the app-side statue teleport pick (`:2436`/`:2464`).
    pub fn rand_next(&mut self, n: i32) -> i32 {
        self.rand.next_max(n.max(0))
    }

    /// The wiring stream itself, for app-side draws that must join it — the
    /// actuation cascade's `Item.NewItem` drops (`Wiring.cs`'s
    /// `DeActive`/`ReActive` arm) draw the same stream as the block's other
    /// `Main.rand` rolls (the S1-L-6c seeded-stream contract).
    pub fn rand_mut(&mut self) -> &mut UnifiedRandom {
        &mut self.rand
    }

    /// `Wiring.CheckMech` (`Wiring.cs:455-471`): one cooldown entry per tile
    /// position, at most 999 queued. Returns whether the entry was added.
    pub fn check_mech(&mut self, x: i32, y: i32, time: i32) -> bool {
        if self.mechs.iter().any(|m| m.x == x && m.y == y) {
            return false;
        }
        if self.mechs.len() >= MAX_MECHS {
            return false;
        }
        self.mechs.push(Mech { x, y, time });
        true
    }

    /// `Wiring.ClearAll` (`Wiring.cs:125-143`), the world-load reset
    /// (`WorldGen.cs:6959`, inside `ClearWorld`): the pump queues and the
    /// whole 999-slot mech queue empty — no armed timer or device cooldown
    /// survives into the next world. The C# zeroes the fixed arrays; the
    /// port's `Vec`s just clear (the zero rows are dead slots either way).
    pub fn clear_all(&mut self) {
        self.in_pumps.clear();
        self.out_pumps.clear();
        self.mechs.clear();
    }

    /// The §8.1 entity-half stamp (research/95 final): the app copies the
    /// live player/NPC rectangles `(x, y, w, h)` in pixels here right
    /// before each `trip_wire`/`hit_switch`/plate poke — the C# gate reads
    /// `Main.player`/`Main.npc` live at `Collision.EmptyTile` time
    /// (`Collision.cs:1366-1377`); the flood never moves entities itself,
    /// so a per-entry snapshot is order-identical. The dead/ghost player
    /// gate (`:1368`) is the app's stamp filter (it skips dead players).
    pub fn set_entity_boxes(&mut self, boxes: Vec<(f32, f32, f32, f32)>) {
        self.entity_boxes = boxes;
    }

    /// `Collision.EmptyTile(i, j, ignoreTiles: true)` (`Collision.cs:
    /// 1359-1378`) over the stamped boxes: the 16×16 cell rectangle vs
    /// every entity rectangle, XNA `Rectangle.Intersects` semantics
    /// (strict overlap — touching edges are free; the int casts match
    /// `new Rectangle((int)position.X, …)`). Returns whether the cell is
    /// BLOCKED (the closure convention of the door/shift seams).
    fn cell_blocked_by_entity(&self, x: i32, y: i32) -> bool {
        Self::boxes_blocked(&self.entity_boxes, x, y)
    }

    /// The stamped-boxes half of `Collision.EmptyTile(ignoreTiles: true)`
    /// (`Collision.cs:1359-1378`) without borrowing `self` — the wiring arms
    /// that also need `&mut self.rand` for the canonical shift bodies read it.
    fn boxes_blocked(boxes: &[(f32, f32, f32, f32)], x: i32, y: i32) -> bool {
        let (x0, y0) = (x * 16, y * 16);
        let (x1, y1) = (x0 + 16, y0 + 16);
        boxes.iter().any(|&(bx, by, bw, bh)| {
            let (bx, by, bw, bh) = (bx as i32, by as i32, bw as i32, bh as i32);
            x0 < bx + bw && x1 > bx && y0 < by + bh && y1 > by
        })
    }

    /// `Wiring.UpdateMech` (`Wiring.cs:145-258`), run once per world update:
    /// the cannon cooldowns tick, every queued mech counts down, the tile-144
    /// timers re-`TripWire` themselves on their period and expire off the
    /// queue (flipping the 411 lamp pair when they do).
    pub fn update(&mut self, world: &mut World) {
        self.update_engine(world, &mut |w: &mut Wiring, ev| w.teleport_events.push(ev));
    }

    /// [`Self::update`] with the synchronous `Wiring.Teleport` entity hook
    /// (c27092): the app moves the player/NPCs and re-stamps the entity boxes
    /// at each `Teleport()` pair inside the timer re-trips, so the gates that
    /// `LogicGatePass` re-trips and the later mechs of this `UpdateMech` pass
    /// read the moved boxes.
    pub fn update_with_teleport_hook(&mut self, world: &mut World, hook: TeleportHook<'_>) {
        self.update_engine(world, hook);
    }

    fn update_engine(
        &mut self,
        world: &mut World,
        hook: &mut dyn FnMut(&mut Wiring, ((f32, f32), (f32, f32), bool)),
    ) {
        self.cannon_cooldown = (self.cannon_cooldown - 1).max(0);
        self.bunny_cannon_cooldown = (self.bunny_cannon_cooldown - 1).max(0);
        self.snowball_cannon_cooldown = (self.snowball_cannon_cooldown - 1).max(0);
        // `Wiring.cs:159`: `SetCurrentUser()` at the head of every
        // `UpdateMech` — the no-argument `plr = -1` clamps to 255 in a net
        // session, while `Main.netMode == 0` forces `Main.myPlayer` (the
        // port's single local player, slot 0).
        self.current_user = if self.net_mode == 0 { 0 } else { 255 };
        // The C# iterates the queue back-to-front and compacts on removal
        // (`:168`); `Vec::remove` produces the same logical queue.
        let mut num = self.mechs.len();
        while num > 0 {
            num -= 1;
            // `_mechTime[num]--` (`Wiring.cs:172`).
            self.mechs[num].time -= 1;
            let mech = self.mechs[num];
            // W4-f11 census (research-23 D16, fold-133): the C#'s out-of-world
            // / null branches do `_numMechs--` WITHOUT shifting (`Wiring.cs:
            // 165-175`) — the LAST slot is dropped and the dead entry survives
            // at its index until the tail drains past it. `Vec::remove`
            // (the port's old fold) shifted the tail and kept the last
            // entry instead. `pop` is the verbatim count decrement; the
            // loop never revisits index `num`, and the next iteration's
            // `num - 1` is always < the new len. The gate is `InWorld(x, y,
            // 1)` (`:165`) — fluff 1, one cell inside each edge.
            let in_world = mech.x >= 1
                && mech.y >= 1
                && mech.x < world.width - 1
                && mech.y < world.height - 1;
            if !in_world || world.tile(mech.x, mech.y).is_none() {
                self.mechs.pop();
                continue;
            }
            let tile_kind = world.tile(mech.x, mech.y).map(|t| t.kind);
            if tile_kind == Some(144) && world.tile_active(mech.x, mech.y) {
                // `:181-213`: `frameY == 0` resets the timer; otherwise the
                // period comes from `frameX / 18` and the mech re-trips its
                // own 1×1 wire when the remainder hits zero.
                let frame_y = world.tile_frame_y(mech.x, mech.y);
                if frame_y == 0 {
                    self.set_mech_time(num, 0);
                } else {
                    let period = match world.tile_frame_x(mech.x, mech.y) / 18 {
                        0 => 60,
                        1 => 180,
                        2 => 300,
                        3 => 30,
                        4 => 15,
                        // `Wiring.cs:192-205`: no `default` arm — an unknown
                        // `frameX / 18` keeps the raw value as the period
                        // (E5-9).
                        raw => raw as i32,
                    };
                    let time = self.mech_time(num);
                    // `Math.IEEERemainder(t, p) == 0` is exactly `t % p == 0`
                    // for the zero test; `p == 0` yields NaN in the C# and
                    // therefore never trips.
                    if period != 0 && time % period == 0 {
                        self.set_mech_time(num, 18000);
                        self.trip_wire_hook(world, mech.x, mech.y, 1, 1, hook);
                    }
                }
            }
            if self.mech_time(num) <= 0 {
                // `:216-242`: the tile-144 timer frame resets; the tile-411
                // lamp pair flips its 2×2 frameX by ±36.
                if world.tile_active(mech.x, mech.y) {
                    if tile_kind == Some(144) {
                        world.set_tile_frame_y(mech.x, mech.y, 0);
                        // `NetMessage.SendTileSquare(-1, _mechX[num], _mechY[num])`
                        // (`Wiring.cs:217`).
                        if self.net_mode != 0 {
                            self.tile_square_echoes.push((mech.x, mech.y, 1, 1));
                        }
                    } else if tile_kind == Some(411) {
                        let num5 = world.tile_frame_x(mech.x, mech.y) % 36 / 18;
                        let num6 = world.tile_frame_y(mech.x, mech.y) % 36 / 18;
                        let num7 = mech.x - num5;
                        let num8 = mech.y - num6;
                        let num9 = if world
                            .tile(num7, num8)
                            .is_some_and(|t| t.frame_x >= 36)
                        {
                            -36
                        } else {
                            36
                        };
                        for i in num7..num7 + 2 {
                            for j in num8..num8 + 2 {
                                // `WorldGen.InWorld(i, j, 1)` (`Wiring.cs:234`),
                                // fluff 1 (`WorldGen.cs:9688-9692`).
                                let in_world = i >= 1
                                    && j >= 1
                                    && i < world.width - 1
                                    && j < world.height - 1;
                                if in_world {
                                    let fx = world.tile_frame_x(i, j);
                                    world.set_tile_frame_x(i, j, fx + num9);
                                }
                            }
                        }
                        // `NetMessage.SendTileSquare(-1, num7, num8, 2, 2)`
                        // (`Wiring.cs:244`).
                        if self.net_mode != 0 {
                            self.tile_square_echoes.push((num7, num8, 2, 2));
                        }
                    }
                }
                self.mechs.remove(num);
            }
        }
    }

    fn mech_time(&self, num: usize) -> i32 {
        self.mechs[num].time
    }

    fn set_mech_time(&mut self, num: usize, time: i32) {
        self.mechs[num].time = time;
    }

    /// `Wiring.Actuate` (`Wiring.cs:390-405`): the Actuation Rod flips the
    /// tile's actuator state — the tile must carry the actuator bit, and the
    /// flip runs the de-activate/re-activate cascade. Returns whether the
    /// tile was an actuator at all.
    pub fn actuate(&mut self, world: &mut World, i: i32, j: i32) -> bool {
        let Some(t) = world.tile(i, j) else {
            return false;
        };
        if t.flags & crate::tile::FLAG_ACTUATOR == 0 {
            return false;
        }
        if t.inactive() {
            self.re_active(world, i, j);
        } else {
            self.de_active(world, i, j);
        }
        true
    }

    /// `Wiring.Actuate` on the CALLER's `Main.rand` stream (c25072): the
    /// Actuation Rod runs in `Player.ItemCheck` under the `UpdatePlayers`
    /// swap (`Main.cs:17754-17757`), so `DeActive`/`ReActive` ->
    /// `WorldGen.SquareTileFrame`'s `genRand` (`Main.rand`, `WorldGen.cs:4349`)
    /// and the `KillTile`/`Item.NewItem` drops draw and spawn inline on THAT
    /// stream (not the wiring tick's own stream with a deferred drain).
    /// Returns the object drops for the caller to spawn immediately, or
    /// `None` when the tile carried no actuator bit.
    pub fn actuate_with_rng(
        &mut self,
        world: &mut World,
        i: i32,
        j: i32,
        rng: &mut UnifiedRandom,
    ) -> Option<Vec<crate::edit::ObjectDrop>> {
        let t = world.tile(i, j)?;
        if t.flags & crate::tile::FLAG_ACTUATOR == 0 {
            return None;
        }
        let (drops, changed) = if t.inactive() {
            re_active_body(world, i, j, rng)
        } else {
            de_active_body(world, i, j, rng)
        };
        // `Wiring.cs:3303`/`:3314`: `NetMessage.SendTileSquare(-1, i, j)`.
        if changed && self.net_mode != 0 {
            self.tile_square_echoes.push((i, j, 1, 1));
        }
        Some(drops)
    }

    /// `PressurePlateHelper.MoveInto` (`PressurePlateHelper.cs:118-133`):
    /// `player` takes the weighted plate down — the switch fires once, on
    /// the FIRST presser (`PokeLocation`, `:157-165`). A second player on an
    /// already-pressed plate only sets their own bit. The C# keeps the map
    /// in `PressurePlatesPressed` (`WorldFile.cs:3363-3367`), so the port
    /// mirrors the point into `World.pressure_plates` before the poke.
    pub fn press_plate_for(&mut self, world: &mut World, i: i32, j: i32, player: u8) {
        let slot = (player as usize).min(254);
        if let Some(bits) = self.pressure_plates_pressed.get_mut(&(i, j)) {
            bits[slot] = true;
            return;
        }
        let mut bits = [false; 255];
        bits[slot] = true;
        self.pressure_plates_pressed.insert((i, j), bits);
        // A world installed without `load_pressure_plates` can carry the
        // point in the serialized store already: C#'s `TryGetValue` arm sets
        // the bit and returns without adding a dictionary entry or poking.
        if world.pressure_plates.iter().any(|p| p.x == i && p.y == j) {
            if !self.plate_slots_match(world) {
                self.plate_slots = world
                    .pressure_plates
                    .iter()
                    .map(|p| Some((p.x, p.y)))
                    .collect();
                self.plate_free_list.clear();
            }
            return;
        }
        if !self.plate_slots_match(world) {
            self.plate_slots = world
                .pressure_plates
                .iter()
                .map(|p| Some((p.x, p.y)))
                .collect();
            self.plate_free_list.clear();
        }
        self.plate_slot_insert(world, (i, j));
        self.poke_location(world, i, j);
    }

    /// `MoveInto` for the single-player local slot (`whoAmI` 0).
    pub fn press_plate(&mut self, world: &mut World, i: i32, j: i32) {
        self.press_plate_for(world, i, j, 0);
    }

    /// `PressurePlateHelper.MoveAwayFrom` (`PressurePlateHelper.cs:135-155`):
    /// clears ONLY `player`'s bit; while any other player still holds the
    /// plate it stays down and does not poke. When no bit remains the entry
    /// leaves the serialized store with the live map and the switch fires.
    pub fn release_plate_for(&mut self, world: &mut World, i: i32, j: i32, player: u8) {
        let slot = (player as usize).min(254);
        let Some(bits) = self.pressure_plates_pressed.get_mut(&(i, j)) else {
            return;
        };
        bits[slot] = false;
        if bits.iter().any(|&b| b) {
            return;
        }
        self.pressure_plates_pressed.remove(&(i, j));
        self.plate_slot_remove(world, (i, j));
        self.poke_location(world, i, j);
    }

    /// `MoveAwayFrom` for the single-player local slot (`whoAmI` 0).
    pub fn release_plate(&mut self, world: &mut World, i: i32, j: i32) {
        self.release_plate_for(world, i, j, 0);
    }

    /// `PressurePlateHelper.ResetPlayer(player)` (`PressurePlateHelper.cs:
    /// 42-49`): snapshot the pressed keys and `MoveAwayFrom` each for that
    /// player only — plates held by someone else stay down without a poke.
    pub fn release_player_plates(&mut self, world: &mut World, player: u8) {
        // `PressurePlatesPressed.Keys.ToArray()` enumerates the dictionary in
        // slot order; the removals free slots in that same order.
        let keys: Vec<(i32, i32)> = self.plate_slots.iter().flatten().copied().collect();
        for (i, j) in keys {
            self.release_plate_for(world, i, j, player);
        }
    }

    /// Whether any player holds the weighted pressure plate down
    /// (`PressurePlateHelper.PressurePlatesPressed`, `PressurePlateHelper.cs:14`).
    pub fn plate_is_pressed(&self, x: i32, y: i32) -> bool {
        self.pressure_plates_pressed.contains_key(&(x, y))
    }

    /// `PressurePlateHelper.DestroyPlate` (`PressurePlateHelper.cs:94-101`):
    /// the weighted plate (428) is broken while pressed — the entry is removed
    /// and the switch fires once (`PokeLocation`, `:157-165`) so the device
    /// releases. An unpressed plate is a no-op (the `TryGetValue` gate). Called
    /// from `KillTile_GetItemDrops`' case 428 (`WorldGen.cs:65327`).
    pub fn destroy_plate(&mut self, world: &mut World, i: i32, j: i32) {
        if self.pressure_plates_pressed.remove(&(i, j)).is_some() {
            // `PressurePlatesPressed.Remove(location)` (`PressurePlateHelper.cs:96-100`):
            // the serialized store drops the point with the live set.
            self.plate_slot_remove(world, (i, j));
            self.poke_location(world, i, j);
        }
    }

    /// `PressurePlateHelper.PokeLocation` (`PressurePlateHelper.cs:157-165`):
    /// a net client skips the whole body; otherwise the teleport block for one
    /// iteration, the switch fires, and `SendData(59)` is echoed.
    fn poke_location(&mut self, world: &mut World, i: i32, j: i32) {
        if self.net_mode == 1 {
            return;
        }
        self.set_block_player_teleportation(true);
        self.hit_switch(world, i, j);
        // `NetMessage.SendData(59, -1, -1, null, location.X, location.Y)`
        // (`PressurePlateHelper.cs:162`; `SendData` is a no-op at netMode 0).
        if self.net_mode != 0 {
            self.hit_switch_echoes.push((i, j));
        }
    }

    /// The logic-sensor `HitSwitch` pulse of `TELogicSensor.Kill`
    /// (`TELogicSensor.cs:366`) after the port's kill cascade already cleared
    /// the sensor cell: the C# `HitSwitch` 423 branch (`Wiring.cs:265-272`)
    /// plays the Mech-28 click and trips the 1×1 wire rectangle at the cell.
    /// The caller brackets it with
    /// `set_block_player_teleportation_for_one_iteration` (PlayerAbove) and
    /// sends the `59` echo.
    pub fn hit_switch_sensor(&mut self, world: &mut World, i: i32, j: i32) {
        if !world.in_bounds(i, j) {
            return;
        }
        self.sound_cues.push(SoundCue::SwitchClick(i * 16, j * 16));
        self.trip_wire(world, i, j, 1, 1);
    }

    /// `Wiring.HitSwitch` (`Wiring.cs:259-525`): a player/device interaction
    /// with a switchable tile turns into a `TripWire` over the device's rect.
    /// The device-specific effects (the mine's explosion `:210`, the geyser
    /// `:443`, the gem locks' item consuming) are M7-WIRE-2 passthroughs.
    /// The seven Mech-28 click plays (`:267`/`:272`/`:285`/`:310`/`:323`/
    /// `:339`/`:375`) queue into [`Self::take_switch_clicks`] — the pitch
    /// draw rides the caller's stream, so the app plays them (S1-E-21i).
    /// The mine (210) and the geyser (443) are silent (`:288-295`).
    pub fn hit_switch(&mut self, world: &mut World, i: i32, j: i32) {
        self.hit_switch_hook(
            world,
            i,
            j,
            &mut |w: &mut Wiring, ev| w.teleport_events.push(ev),
        );
    }

    fn hit_switch_hook(
        &mut self,
        world: &mut World,
        i: i32,
        j: i32,
        hook: &mut dyn FnMut(&mut Wiring, ((f32, f32), (f32, f32), bool)),
    ) {
        if !world.in_bounds(i, j) {
            return;
        }
        let Some(tile) = world.tile(i, j) else {
            return;
        };
        let (kind, frame_x, frame_y) = (tile.kind, tile.frame_x, tile.frame_y);
        // E5-6: no `active()` gate — the C# only checks InWorld/tile != null
        // (`Wiring.cs:259-264`); an actuated (inActive) switch still fires.
        // The standard switches/levers/plates: a 1×1 trip (`:265-272`).
        if matches!(kind, 135 | 314 | 423 | 428 | 442 | 476) {
            self.sound_cues.push(SoundCue::SwitchClick(i * 16, j * 16)); // `PlaySound(28)` `:267`
            self.trip_wire_hook(world, i, j, 1, 1, hook);
        } else if kind == 440 {
            // The wide switch: a 3×3 trip (`:274-277`). The click's position
            // is the device's far corner (`:272`: `i * 16 + 16, j * 16 + 16`).
            self.sound_cues.push(SoundCue::SwitchClick(i * 16 + 16, j * 16 + 16));
            self.trip_wire_hook(world, i, j, 3, 3, hook);
        } else if kind == 136 {
            // The lever toggles its frame and trips (`:279-288`).
            let next = if frame_y == 0 { 18 } else { 0 };
            world.set_tile_frame_y(i, j, next);
            self.sound_cues.push(SoundCue::SwitchClick(i * 16, j * 16)); // `:285`
            self.trip_wire_hook(world, i, j, 1, 1, hook);
        } else if kind == 144 {
            // The timer arms a 18000-tick cooldown when switched on (`:293`).
            if frame_y == 0 {
                world.set_tile_frame_y(i, j, 18);
                // `if (Main.netMode != 1) { CheckMech(i, j, 18000); }`
                // (`Wiring.cs:301-304`).
                if self.net_mode != 1 {
                    self.check_mech(i, j, 18000);
                }
            } else {
                world.set_tile_frame_y(i, j, 0);
            }
            self.sound_cues.push(SoundCue::SwitchClick(i * 16, j * 16)); // `:310`
        } else if kind == 441 || kind == 468 {
            // The signal flags/gem-lock buttons trip their 2×2 device rect
            // (`:300-315`): the corner is derived from the negative frame
            // offsets, wrapped by 4. The click sounds at the clicked cell
            // (`:323`), not the corner.
            let (num, num2) = corner_from_frame(frame_x, frame_y, i, j);
            self.sound_cues.push(SoundCue::SwitchClick(i * 16, j * 16));
            self.trip_wire_hook(world, num, num2, 2, 2, hook);
        } else if kind == 467 && frame_x / 36 == 4 {
            // The large gem lock's trigger variant (`:317-330`).
            let (num, num2) = corner_from_frame(frame_x, frame_y, i, j);
            self.sound_cues.push(SoundCue::SwitchClick(i * 16, j * 16)); // `:339`
            self.trip_wire_hook(world, num, num2, 2, 2, hook);
        } else if kind == 210 {
            // The land mine explodes through the switch too (`:288-291`).
            self.explode_mine(world, i, j);
        } else if kind == 443 {
            // The geyser erupts through the switch too (`:292-295`).
            self.geyser_trap(world, i, j);
        } else {
            // The lever (132) / detonator (411) else-arm (`Wiring.cs:343-
            // 377`): the 2×2 block's frameX shifts by ±36 (the direction
            // reads from the negative frame offsets, `% 4`, `< -1` flips),
            // a live 411 neighbour arms `CheckMech(60)`, the block's tiles
            // shift, the anchor re-frames and the 2×2 wire trips.
            if !matches!(kind, 132 | 411) {
                return;
            }
            let mut num5: i32 = 36;
            let mut num6: i32 = -(i32::from(frame_x) / 18);
            let mut num7: i32 = -(i32::from(frame_y) / 18);
            num6 %= 4;
            if num6 < -1 {
                num6 += 2;
                num5 = -36;
            }
            num6 += i;
            num7 += j;
            // `if (Main.netMode != 1 && Main.tile[num6, num7].type == 411)`
            // (`Wiring.cs:360-363`).
            if self.net_mode != 1
                && world.tile(num6, num7).is_some_and(|t| t.kind == 411)
            {
                self.check_mech(num6, num7, 60); // `:359-361`
            }
            for k in num6..num6 + 2 {
                for l in num7..num7 + 2 {
                    if world
                        .tile(k, l)
                        .is_some_and(|t| t.kind == 132 || t.kind == 411)
                    {
                        let f = world.tile_frame_x(k, l);
                        world.set_tile_frame_x(k, l, f + num5);
                    }
                }
            }
            // `WorldGen.TileFrame(num6, num7)` (`:366`) — the lever 132 /
            // detonator 411 single-cell wake: `TileFrameImportant` →
            // `Check2x2` (`WorldGen.cs:48865-49275`) re-checks the 2×2
            // frames/support (±72 band for 132) and destroys the object with
            // its 513 / 3545 drop when it lost a cell or its floor.
            let mut drops = Vec::new();
            check_2x2_lever(world, num6, num7, &mut drops, self.rand_mut());
            self.push_actuation_drops(drops);
            self.sound_cues.push(SoundCue::SwitchClick(i * 16, j * 16)); // `PlaySound(28)` `:375`
            self.trip_wire_hook(world, num6, num7, 2, 2, hook); // `:368`
        }
    }

    /// `Wiring.TripWire` (`Wiring.cs:525-680`): the four colour passes (each
    /// resetting the teleport pads and the pump queues), the per-pass pad
    /// collection, the `Teleport()` call per registered pair, the pixel-box
    /// pass and the logic-gate pass.
    pub fn trip_wire(&mut self, world: &mut World, left: i32, top: i32, width: i32, height: i32) {
        self.trip_wire_hook(
            world,
            left,
            top,
            width,
            height,
            &mut |w: &mut Wiring, ev| w.teleport_events.push(ev),
        );
    }

    /// [`Self::trip_wire`] with the synchronous `Wiring.Teleport` entity hook
    /// (c27092): the caller's hook consumes each pad event at the C#
    /// `Teleport()` point (`Wiring.cs:659-661`), before `PixelBoxPass` and
    /// `LogicGatePass`.
    pub fn trip_wire_with_hook(
        &mut self,
        world: &mut World,
        left: i32,
        top: i32,
        width: i32,
        height: i32,
        hook: TeleportHook<'_>,
    ) {
        self.trip_wire_hook(world, left, top, width, height, hook);
    }

    fn trip_wire_hook(
        &mut self,
        world: &mut World,
        left: i32,
        top: i32,
        width: i32,
        height: i32,
        hook: &mut dyn FnMut(&mut Wiring, ((f32, f32), (f32, f32), bool)),
    ) {
        // `if (Main.netMode == 1) { return; }` (`Wiring.cs:527-530`): the
        // client replays the 59 frame/sound only, never the flood.
        if self.net_mode == 1 {
            return;
        }
        // `Wiring.running = true` (`Wiring.cs:531`); `SwitchMB`/`SwitchFountain`
        // gate their `SkipWire` calls on the flag (`WorldGen.cs:51520`).
        self.running = true;
        let mut pairs: [((f32, f32), (f32, f32)); 4] = [((-1.0, -1.0), (-1.0, -1.0)); 4];
        for (pass, color) in [
            (0, WireColor::Red),
            (1, WireColor::Blue),
            (2, WireColor::Green),
            (3, WireColor::Yellow),
        ] {
            self.trip_wire_color(
                world,
                left,
                top,
                width,
                height,
                color,
                hook,
            );
            pairs[pass] = (self.teleport[0], self.teleport[1]);
        }
        // `Wiring.running = false` (`Wiring.cs:654`) — before the tail.
        self.running = false;
        // `for (num4 = 0; num4 < 8; num4 += 2) { … Teleport(); }`
        // (`Wiring.cs:651-661`): both pads registered → one teleport call.
        for pair in pairs {
            if pair.0 .0 >= 0.0 && pair.1 .0 >= 0.0 {
                if let Some(event) = self.teleport(world, pair.0, pair.1) {
                    hook(self, event);
                }
            }
        }
        // `Wiring.PixelBoxPass()` (`:664`) runs AFTER the teleport loop (the
        // port used to run it before — research-23 D3), then
        // `Wiring.LogicGatePass()` (`:665`).
        self.pixel_box_pass(world);
        self.logic_gate_pass_hook(world, hook);
    }

    /// `Wiring.PixelBoxPass` (`Wiring.cs:666-678`): the pixel-box tiles
    /// triggered from two directions flip their frame. The pixel boxes'
    /// placement/content are M7-WIRE-2.
    fn pixel_box_pass(&mut self, world: &mut World) {
        for (key, value) in std::mem::take(&mut self.pixel_box_triggers) {
            if value == 3 {
                let fx = world.tile_frame_x(key.0, key.1);
                world.set_tile_frame_x(key.0, key.1, if fx != 18 { 18 } else { 0 });
                // `NetMessage.SendTileSquare(-1, key.X, key.Y)`
                // (`Wiring.cs:676`).
                if self.net_mode != 0 {
                    self.tile_square_echoes.push((key.0, key.1, 1, 1));
                }
            }
        }
    }

    /// `Wiring.Teleport` (`Wiring.cs:3203-3266`), the engine half: the
    /// too-close reject rule. Returns the pad event `(pad0, pad1,
    /// block_player)` for the entity half — the caller either hands it to the
    /// synchronous `TeleportHook` or queues it for
    /// [`Wiring::take_teleport_events`].
    fn teleport(
        &mut self,
        world: &World,
        pad0: (f32, f32),
        pad1: (f32, f32),
    ) -> Option<((f32, f32), (f32, f32), bool)> {
        // `:3205-3208`: the pads overlap → reject.
        if pad0.0 < pad1.0 + 3.0
            && pad0.0 > pad1.0 - 3.0
            && pad0.1 > pad1.1 - 3.0
            && pad0.1 < pad1.1
        {
            return None;
        }
        let _ = world;
        Some((pad0, pad1, self.block_player_teleportation))
    }

    /// Drains the statue spawn requests computed by the statue triggers.
    pub fn take_statue_spawns(&mut self) -> Vec<StatueSpawn> {
        std::mem::take(&mut self.statue_spawns)
    }

    /// Drains the switch-click positions queued by [`Self::hit_switch`]'s
    /// seven `PlaySound(28)` sites (S1-E-21i), in play order, world pixels.
    /// The caller plays each on ITS stage's `Main.rand` stream — the C#
    /// draws the pitch inside `HitSwitch` under whatever swap wraps the
    /// call (`Main.cs:17754`/`:17763`/`:17767`/`:17802`), never on the
    /// wiring stand-in stream.
    pub fn take_switch_clicks(&mut self) -> Vec<(i32, i32)> {
        let cues = std::mem::take(&mut self.sound_cues);
        let mut clicks = Vec::new();
        for cue in cues {
            match cue {
                SoundCue::SwitchClick(x, y) => clicks.push((x, y)),
                other => self.sound_cues.push(other),
            }
        }
        clicks
    }

    /// Drains the door cues queued by the door arms (see [`SoundCue`]) —
    /// `(open, px, py)`, world pixels, in play order. The app plays each on
    /// its stage's stream (`audio::play_door_sound`).
    pub fn take_door_cues(&mut self) -> Vec<(bool, i32, i32)> {
        let cues = std::mem::take(&mut self.sound_cues);
        let mut doors = Vec::new();
        for cue in cues {
            match cue {
                SoundCue::Door(open, x, y) => doors.push((open, x, y)),
                other => self.sound_cues.push(other),
            }
        }
        doors
    }

    /// Drains every sound cue (switch clicks and door cues) in the single
    /// hit order the wire flood produced them (c27093): the C#
    /// `HitWireSingle` runs the timer/switch `PlaySound(28)` and the door
    /// `PlaySound(8/9)` arms inline in wire traversal order, so their shared
    /// stage-stream pitch draws interleave.
    pub fn take_sound_cues(&mut self) -> Vec<SoundCue> {
        std::mem::take(&mut self.sound_cues)
    }

    /// Drains the `SendData(19)` echoes (see [`Self::door_echoes`]) —
    /// `(number, x, y, number4)` in queue order. The MP host relays them
    /// through the g48 apply lane's `19` codec; SP discards (the C#
    /// netMode-0 return). The tall-gate echo queues UNCONDITIONALLY
    /// (`Wiring.cs:1458` sits after the ignored `ShiftTallGate` result).
    pub fn take_door_echoes(&mut self) -> Vec<(i32, i32, i32, i32)> {
        std::mem::take(&mut self.door_echoes)
    }

    /// Drains the `SendTileSquare(-1, x, y, w, h)` echoes queued by
    /// `UpdateMech` and `PixelBoxPass` (`Wiring.cs:217`/`:244`/`:676`) —
    /// `(x, y, w, h)` in queue order. SP discards them (the C# netMode-0
    /// `SendData` return).
    pub fn take_tile_square_echoes(&mut self) -> Vec<(i32, i32, i32, i32)> {
        std::mem::take(&mut self.tile_square_echoes)
    }

    /// Drains the `SendData(59, -1, -1, null, x, y)` echoes queued by
    /// `PokeLocation` (`PressurePlateHelper.cs:162`).
    pub fn take_hit_switch_echoes(&mut self) -> Vec<(i32, i32)> {
        std::mem::take(&mut self.hit_switch_echoes)
    }

    /// Allocates the next deferred-request emission sequence (c27094/c27102).
    fn next_emit_seq(&mut self) -> u64 {
        self.emit_seq += 1;
        self.emit_seq
    }

    /// Queues a trap emission request stamped with the emission sequence.
    fn push_trap(&mut self, req: TrapRequest) {
        let seq = self.next_emit_seq();
        self.trap_requests.push((seq, req));
    }

    /// Queues a device shot request stamped with the emission sequence.
    fn push_device_shot(&mut self, shot: DeviceShot) {
        let seq = self.next_emit_seq();
        self.device_shots.push((seq, shot));
    }

    /// Queues an actuation-cascade object-drop batch stamped with the
    /// emission sequence.
    fn push_actuation_drops(&mut self, drops: Vec<crate::edit::ObjectDrop>) {
        let seq = self.next_emit_seq();
        self.actuation_drops
            .extend(drops.into_iter().map(|d| (seq, d)));
    }

    /// Drains the case-314 switch-track flip requests (`Wiring.cs:1744-1748`).
    pub fn take_switch_track_flips(&mut self) -> Vec<(i32, i32)> {
        std::mem::take(&mut self.switch_track_flips)
            .into_iter()
            .map(|(_, i, j)| (i, j))
            .collect()
    }

    /// The switch-track flips with their emission sequence (c27094/c27102).
    pub fn take_switch_track_flips_seq(&mut self) -> Vec<(u64, i32, i32)> {
        std::mem::take(&mut self.switch_track_flips)
    }

    /// Drains the cases-21/467 hopper pull requests (`Wiring.cs:2060-2063`).
    pub fn take_hopper_requests(&mut self) -> Vec<(i32, i32, u16)> {
        std::mem::take(&mut self.hopper_requests)
            .into_iter()
            .map(|(_, i, j, kind)| (i, j, kind))
            .collect()
    }

    /// The hopper pulls with their emission sequence (c27094/c27102).
    pub fn take_hopper_requests_seq(&mut self) -> Vec<(u64, i32, i32, u16)> {
        std::mem::take(&mut self.hopper_requests)
    }

    /// Drains the cases-219/642 extractinator roll requests (`Wiring.cs:2064-2067`).
    pub fn take_extractinator_requests(&mut self) -> Vec<(i32, i32, u16)> {
        std::mem::take(&mut self.extractinator_requests)
            .into_iter()
            .map(|(_, i, j, kind)| (i, j, kind))
            .collect()
    }

    /// The extractinator rolls with their emission sequence (c27094/c27102).
    pub fn take_extractinator_requests_seq(&mut self) -> Vec<(u64, i32, i32, u16)> {
        std::mem::take(&mut self.extractinator_requests)
    }

    /// Drains the `Animation.NewTemporaryAnimation` requests (`HitWireSingle`
    /// cases 349/593/594, `Wiring.cs:1706-1708`/`:1738-1742`/`:2444`/`:2583`)
    /// in play order.
    pub fn take_temporary_animations(&mut self) -> Vec<TemporaryAnimationRequest> {
        std::mem::take(&mut self.temporary_animation_requests)
    }

    /// Drains the trap emission requests (the case-137 trap family).
    pub fn take_trap_requests(&mut self) -> Vec<TrapRequest> {
        std::mem::take(&mut self.trap_requests)
            .into_iter()
            .map(|(_, req)| req)
            .collect()
    }

    /// The trap emissions with their emission sequence (c27094/c27102).
    pub fn take_trap_requests_seq(&mut self) -> Vec<(u64, TrapRequest)> {
        std::mem::take(&mut self.trap_requests)
    }

    /// Drains the device shot requests (the cannon/fireworks/explosives/mine/
    /// geyser/toilet families).
    pub fn take_device_shots(&mut self) -> Vec<DeviceShot> {
        std::mem::take(&mut self.device_shots)
            .into_iter()
            .map(|(_, shot)| shot)
            .collect()
    }

    /// The device shots with their emission sequence (c27094/c27102).
    pub fn take_device_shots_seq(&mut self) -> Vec<(u64, DeviceShot)> {
        std::mem::take(&mut self.device_shots)
    }

    /// The object drops the actuation cascade produced (see
    /// [`Self::actuation_drops`]).
    pub fn take_actuation_drops(&mut self) -> Vec<crate::edit::ObjectDrop> {
        std::mem::take(&mut self.actuation_drops)
            .into_iter()
            .map(|(_, drop)| drop)
            .collect()
    }

    /// The actuation drops with their emission sequence (c27094/c27102).
    pub fn take_actuation_drops_seq(&mut self) -> Vec<(u64, crate::edit::ObjectDrop)> {
        std::mem::take(&mut self.actuation_drops)
    }

    /// The per-cell drops the shift kills produced (see
    /// [`Self::actuation_cell_kills`]).
    pub fn take_actuation_cell_kills(&mut self) -> Vec<crate::edit::CellKillEvent> {
        std::mem::take(&mut self.actuation_cell_kills)
    }

    /// Drains the `XferWater` post-transfer reframe wakes (see
    /// [`Self::pump_wakes`]) — the app tick feeds each into
    /// `LiquidSystem::wake_around(x, y, 1)` (the `SquareTileFrame` 3×3
    /// `TileFrame` → `AddWater` chain, `WorldGen.cs:81344-81346`).
    pub fn take_pump_wakes(&mut self) -> Vec<(i32, i32)> {
        std::mem::take(&mut self.pump_wakes)
    }

    /// Drains the teleport events computed by the last `TripWire`.
    pub fn take_teleport_events(&mut self) -> Vec<((f32, f32), (f32, f32), bool)> {
        std::mem::take(&mut self.teleport_events)
    }

    /// A test hook (not a behaviour): re-queues one drained pad pair so the
    /// app-layer drain can be exercised without a second `TripWire` (the
    /// mech re-trip path would register another pair). NOT `cfg(test)` —
    /// the consumer is `tr-app`'s wiring witness (the `Rain::with_forced`
    /// injectable-constructor convention).
    pub fn push_teleport_event_for_test(&mut self, event: ((f32, f32), (f32, f32), bool)) {
        self.teleport_events.push(event);
    }

    /// Drains the announcement-box texts (case 425's `Main.NewTextMultiline`).
    pub fn take_announcement_events(&mut self) -> Vec<(i32, i32, String)> {
        std::mem::take(&mut self.announcement_events)
    }

    /// Drains the party-toggle count (case 455's
    /// `BirthdayParty.ToggleManualParty`).
    pub fn take_party_toggles(&mut self) -> u32 {
        std::mem::take(&mut self.party_toggles)
    }

    /// Mirrors `BirthdayParty.ManualParty`/`GenuineParty`
    /// (`BirthdayParty.cs:13-17`) in for the next flood — the app layer owns
    /// the `WorldEvents` book and feeds the pair before the wiring step; the
    /// case-455 toggle flips `ManualParty` inline and the statue style-9 arm
    /// reads `PartyIsUp` (`GenuineParty || ManualParty`, `BirthdayParty.cs:23-33`)
    /// at the C# `HitWireSingle` site (`Wiring.cs:2378-2383`).
    pub fn set_party_state(&mut self, manual: bool, genuine: bool) {
        self.party_manual = manual;
        self.party_genuine = genuine;
    }

    /// `BirthdayParty.PartyIsUp` (`BirthdayParty.cs:23-33`) from the mirrors.
    fn party_is_up(&self) -> bool {
        self.party_genuine || self.party_manual
    }

    /// Mirrors `BirthdayParty.PartyIsUp` as a manual-party flag (`GenuineParty`
    /// off) — the test/one-flag entry; the app feeds both flags through
    /// [`Self::set_party_state`].
    pub fn set_party_is_up(&mut self, up: bool) {
        self.party_manual = up;
        self.party_genuine = false;
    }

    /// The trap family (`HitWireSingle`'s case 137, `Wiring.cs:1764-2056`):
    /// `frameY / 18` selects the trap — 0 dart trap (98 PoisonDart, 20 dmg,
    /// speed 12), 1 super dart trap (184 PoisonDartTrap, 40, 12), 2 flame
    /// trap (187 FlamethrowerTrap, 40, 5), 3 spiky ball trap (185
    /// SpikyBallTrap, 40, `4*dir` px/tick with the ±1 px spread rolls), 4
    /// spear trap (186 SpearTrap, 60, 8), 5 venom dart trap (980
    /// VenomDartTrap, 30, 12) — the names are `ProjectileID.cs:750/922/924/
    /// 926/928/2514`. The direction decodes from `frameX` (0 → −1 X, 18 → +1
    /// X, 36-71 → −1 Y, ≥72 → +1 Y; the spiky ball/spear arms decode
    /// `frameX / 18` slots instead), the spawn offset ±10 px (±14 spiky
    /// ball, ±18 spear). The wall-mounted negatives (−10 dart, −9 super
    /// dart, −8 flame) fire the same projectiles at the fixed +10/±2 px
    /// offset; −7 is the ceiling spiky ball (185, downward — and it fires
    /// twice, F2) and −6 the ceiling spear (186, straight down). The flame
    /// jet (187, aiStyle 38) spawns through the pool (the stationary emitter
    /// of the 188 children — the W4-d4 machine + the W4-g43 row, keep-one
    /// union); the spear trap (186, aiStyle 37) rides its faithful row +
    /// `ai_trap_spear` arm since the temple FINAL (the W4-d4 f19 F3 fix —
    /// the 185 stand-in retired).
    fn trap_emit(&mut self, i: i32, j: i32, tile_frame_x: i16, tile_frame_y: i16) {
        let variant = tile_frame_y as i32 / 18;
        let frame_x = tile_frame_x;
        // `Main.rand.Next(lo, hi)` → the deterministic engine stream.
        let roll = |wiring: &mut Self, lo: i32, hi: i32| -> f32 {
            let span = (hi - lo).max(1);
            (wiring.rand_next(span) + lo) as f32
        };
        match variant {
            // `Wiring.cs:1772-1811`: the shared `CheckMech(200)` arm.
            0 | 1 | 2 | 5 if self.check_mech(i, j, 200) => {
                let dx: i32 = if frame_x == 0 {
                    -1
                } else if frame_x == 18 {
                    1
                } else {
                    0
                };
                let dy: i32 = if frame_x >= 36 {
                    if frame_x >= 72 {
                        1
                    } else {
                        -1
                    }
                } else {
                    0
                };
                let (kind, damage, speed) = match variant {
                    0 => (98, 20, 12.0),
                    1 => (184, 40, 12.0),
                    2 => (187, 40, 5.0),
                    _ => (980, 30, 12.0),
                };
                self.push_trap(TrapRequest::Shot {
                    x: (i * 16 + 8 + 10 * dx) as f32,
                    y: (j * 16 + 8 + 10 * dy) as f32,
                    vx: (dx as f32) * speed,
                    vy: (dy as f32) * speed,
                    kind,
                    damage,
                });
            }
            // `Wiring.cs:1812-1893`: the floor spiky ball - `CheckMech(300)`
            // plus the ±1 px spread rolls X-then-Y (`:1888-1889`); the app
            // layer runs the proximity cap. F1: the C#'s cap loop counts
            // `type == num95` with `num95` still 0 (`:1819-1821`; it is only
            // assigned 185 inside the `if (num99 > 0)` block, `:1864`), so
            // the request carries `count_kind = 0` — `ProjectileID.None`,
            // a kind no pool slot can hold, and the cap is a no-op by
            // construction.
            3 if self.check_mech(i, j, 300) => {
                let (dx, dy): (i32, i32) = match frame_x / 18 {
                    0 | 1 => (0, 1),
                    2 => (0, -1),
                    3 => (-1, 0),
                    4 => (1, 0),
                    _ => (0, 0),
                };
                let lo_x = -20 + if dx == 1 { 20 } else { 0 };
                let hi_x = 21 - if dx == -1 { 20 } else { 0 };
                let lo_y = -20 + if dy == 1 { 20 } else { 0 };
                let hi_y = 21 - if dy == -1 { 20 } else { 0 };
                let sx = (4 * dx) as f32 + roll(self, lo_x, hi_x) * 0.05;
                let sy = (4 * dy) as f32 + roll(self, lo_y, hi_y) * 0.05;
                self.push_trap(TrapRequest::Spear {
                    x: (i * 16 + 8 + 14 * dx) as f32,
                    y: (j * 16 + 8 + 14 * dy) as f32,
                    vx: sx,
                    vy: sy,
                    damage: 40,
                    // F1: `num95` is 0 when the cap loop runs (`:1821`).
                    count_kind: 0,
                    // F3: the cap anchor is `(i*16+8, j*18+8)` (`:1823`) —
                    // the 18 is verbatim, distinct from the spawn point.
                    cap_x: (i * 16 + 8) as f32,
                    cap_y: (j * 18 + 8) as f32,
                    // The floor arm pre-rolls: its cap counts kind 0 and can
                    // never block (F1), so cap-before-roll is unobservable here.
                    deferred_roll: false,
                });
                // The spawned ball's Center (the `NewProjectile` point) joins
                // the flood-local pool so a later ceiling cap counts it.
                self.pending_spiky_ball_centers.push((
                    (i * 16 + 8 + 14 * dx) as f32,
                    (j * 16 + 8 + 14 * dy) as f32,
                ));
            }
            // `Wiring.cs:1894-1926`: the spear trap - `CheckMech(90)`.
            4 if self.check_mech(i, j, 90) => {
                let (dx, dy): (i32, i32) = match frame_x / 18 {
                    0 | 1 => (0, 1),
                    2 => (0, -1),
                    3 => (-1, 0),
                    4 => (1, 0),
                    _ => (0, 0),
                };
                self.push_trap(TrapRequest::Shot {
                    x: (i * 16 + 8 + 18 * dx) as f32,
                    y: (j * 16 + 8 + 18 * dy) as f32,
                    vx: (8 * dx) as f32,
                    vy: (8 * dy) as f32,
                    kind: 186,
                    damage: 60,
                });
            }
            // `Wiring.cs:1929-1976`: the wall-mounted negatives — the dart
            // (−10), super dart (−9) and flame (−8), the same projectiles at
            // the fixed `(i*16+8, j*16+7)` + `(10*dx, +2)` offset,
            // `frameX != 0 → +1 X`. The `+2` is a POSITION offset
            // (`vector3.Y += 2f`, `:1942`/`:1958`/`:1974`); `speedY` stays 0
            // (the C# never assigns it on these arms — only `speedX`).
            -10 | -9 | -8 if self.check_mech(i, j, 200) => {
                let dx: i32 = if frame_x != 0 { 1 } else { -1 };
                let (kind, damage, speed) = match variant {
                    -10 => (98, 20, 12.0),
                    -9 => (184, 40, 12.0),
                    _ => (187, 40, 5.0),
                };
                self.push_trap(TrapRequest::Shot {
                    x: (i * 16 + 8 + 10 * dx) as f32,
                    y: (j * 16 + 7 + 2) as f32,
                    vx: (dx as f32) * speed,
                    vy: 0.0,
                    kind,
                    damage,
                });
            }
            // `Wiring.cs:1977-2054`: the ceiling spiky ball — downward with
            // the symmetric spread. C# order: `CheckMech(300)` → `num96 = 185`
            // → the 1000-slot proximity cap (`:1984-2027`) → **only if**
            // `num108 > 0` the two spread rolls (`:2030-2031`) and the case
            // spawn (`:2035`). The cap reads the projectile pool: the app
            // stamps the live 185 Centers into `spiky_ball_centers`, and the
            // balls this flood already queued sit in `pending_spiky_ball_centers`
            // (the C# spawns inline), so the roll runs HERE in hit order.
            // F2: the shared `if (num96 != 0)` tail (`:2051-2054`) spawns the
            // same projectile again — one roll set, two identical requests; a
            // blocked cap rolls nothing and only the tail's untouched `(0,0)`
            // 185/damage-0 artifact is emitted once.
            -7 if self.check_mech(i, j, 300) => {
                let cap_x = (i * 16 + 8) as f32;
                let cap_y = (j * 18 + 8) as f32; // F3: the 18 is verbatim (`:1989`).
                let mut num108 = 200i32;
                for &(px, py) in self
                    .spiky_ball_centers
                    .iter()
                    .chain(self.pending_spiky_ball_centers.iter())
                {
                    let dist = ((cap_x - px) * (cap_x - px) + (cap_y - py) * (cap_y - py)).sqrt();
                    num108 -= if dist < 50.0 {
                        50
                    } else if dist < 100.0 {
                        15
                    } else if dist < 200.0 {
                        10
                    } else if dist < 300.0 {
                        8
                    } else if dist < 400.0 {
                        6
                    } else if dist < 500.0 {
                        5
                    } else if dist < 700.0 {
                        4
                    } else if dist < 900.0 {
                        3
                    } else if dist < 1200.0 {
                        2
                    } else {
                        1
                    };
                }
                if num108 > 0 {
                    // `:2030-2031`: `speedX = Next(-20, 21) * 0.05`,
                    // `speedY = 4 + Next(0, 21) * 0.05` — inline, X then Y.
                    let sx = self.rand_next_range(-20, 21) as f32 * 0.05;
                    let sy = 4.0 + self.rand_next_range(0, 21) as f32 * 0.05;
                    let center_y = (j * 16 + 16 + 6) as f32; // `:2033-2034`
                    let request = TrapRequest::Spear {
                        x: cap_x,
                        y: center_y,
                        vx: sx,
                        vy: sy,
                        damage: 40,
                        count_kind: 185,
                        cap_x,
                        cap_y,
                        deferred_roll: false,
                    };
                    self.push_trap(request);
                    self.push_trap(request);
                    self.pending_spiky_ball_centers.push((cap_x, center_y));
                    self.pending_spiky_ball_centers.push((cap_x, center_y));
                } else {
                    // `:2051-2054`: the shared tail still fires the untouched
                    // `num96 = 185` projectile — `(0, 0)`, speed 0, damage 0.
                    self.push_trap(TrapRequest::Shot {
                        x: 0.0,
                        y: 0.0,
                        vx: 0.0,
                        vy: 0.0,
                        kind: 185,
                        damage: 0,
                    });
                }
            }
            // `Wiring.cs:2039-2049`: the -6 spear fires straight down.
            -6 if self.check_mech(i, j, 90) => {
                self.push_trap(TrapRequest::Shot {
                    x: (i * 16 + 8) as f32,
                    y: (j * 16 + 16 + 10) as f32,
                    vx: 0.0,
                    vy: 8.0,
                    kind: 186,
                    damage: 60,
                });
            }
            _ => {}
        }
    }

    /// `HitWireSingle`'s case 105 (`Wiring.cs:2199-2554`): the statue device — the style
    /// decode, the 2×3 `SkipWire` and the anchor verbatim, both spawn tables, the `flag7`
    /// body gate and the mushroom swap. `NPC.MechSpawn`/`Item.MechSpawn`, `NewNPC` and
    /// `Item.NewItem` are app-side (decision D1): the core emits the request, the app
    /// applies the caps and builds the entities. Style 28's `NPC.MechSpawn(74)` cap runs
    /// here against the app-stamped NPC snapshot so its `SelectRandom` roll draws inside
    /// the flood (`:2426-2431`); the blocked body-gate poof (`:2347-2352`/`:2403-2405`/
    /// `:2471-2473`) travels as [`StatueSpawn::BlockedPoof`] for the app to spawn.
    /// `NewTemporaryAnimation` stays app-side.
    pub fn statue_trigger(&mut self, world: &mut World, i: i32, j: i32) {
        let (frame_x, frame_y) = {
            let Some(tile) = world.tile(i, j) else {
                return;
            };
            if tile.kind != 105 {
                return;
            }
            (tile.frame_x, tile.frame_y)
        };
        // `:2210-2214`: the anchor of the 2×3 body (`num137`/`num136`) and the style id —
        // `frameX / 36` picks the style column, `frameY / 54 % 3` the row band.
        let num137 = i - (frame_x % 36 / 18) as i32;
        let num136 = j - (frame_y % 54 / 18) as i32;
        let style = (frame_x / 36) as i32 + (frame_y as i32 / 54 % 3) * 55;
        for corner in [
            (num137, num136),
            (num137, num136 + 1),
            (num137, num136 + 2),
            (num137 + 1, num136),
            (num137 + 1, num136 + 1),
            (num137 + 1, num136 + 2),
        ] {
            self.skip.insert(corner); // `Wiring.SkipWire` (`:2215-2220`)
        }
        // `:2221-2222`: the spawn anchor (px) — the body's bottom edge.
        let anchor_x = num137 * 16 + 16;
        let anchor_y = (num136 + 3) * 16;
        // `:2223-2226`: `num142` (the C# `NewNPC` result — only the NPC arms set it),
        // the first-table spawn id and the `flag7` body gate.
        let mut spawned = false;
        let mut flag7 = false;
        // `:2227-2340`: the first table's style switch. The `SelectRandom` arms roll
        // here, before every gate — one roll per call (`Utils.cs:2459-2462`).
        let first_table: Option<(i16, &'static [i16])> = match style {
            5 => Some((73, NO_CAPS)),
            13 => Some((24, NO_CAPS)),
            30 => Some((6, NO_CAPS)),
            35 => Some((2, NO_CAPS)),
            51 => Some((self.select_random(&[299, 538]), NO_CAPS)),
            52 => Some((356, NO_CAPS)),
            53 => Some((357, NO_CAPS)),
            54 => Some((self.select_random(&[355, 358]), NO_CAPS)),
            55 => Some((self.select_random(&[367, 366]), NO_CAPS)),
            56 => Some((self.select_random(&[359, 359, 359, 359, 360]), NO_CAPS)),
            57 => Some((377, NO_CAPS)),
            58 => Some((300, NO_CAPS)),
            59 => Some((self.select_random(&[364, 362]), NO_CAPS)),
            60 => Some((148, NO_CAPS)),
            61 => Some((361, NO_CAPS)),
            62 => Some((self.select_random(&[487, 486, 485]), NO_CAPS)),
            // `:2277-2280`: style 63's `flag6 &= NPC.MechSpawn(165)` — the veto is app-side, so
            // it rides in the request's cap ids.
            63 => Some((164, &[164, 165])),
            // `:2281-2284`: the unicorn's body gate.
            64 => {
                flag7 = true;
                Some((86, NO_CAPS))
            }
            65 => Some((490, NO_CAPS)),
            66 => Some((82, NO_CAPS)),
            67 => Some((449, NO_CAPS)),
            68 => Some((167, NO_CAPS)),
            69 => Some((480, NO_CAPS)),
            70 => Some((48, NO_CAPS)),
            // `:2303-2306`: the pigron - the pick rolls here, the gate runs below.
            71 => {
                flag7 = true;
                Some((self.select_random(&[170, 180, 171]), NO_CAPS))
            }
            72 => Some((481, NO_CAPS)),
            73 => Some((482, NO_CAPS)),
            74 => Some((430, NO_CAPS)),
            75 => Some((489, NO_CAPS)),
            76 => Some((611, NO_CAPS)),
            77 => Some((602, NO_CAPS)),
            78 => Some((self.select_random(&[595, 596, 599, 597, 600, 598]), NO_CAPS)),
            79 => Some((self.select_random(&[616, 617]), NO_CAPS)),
            80 => Some((self.select_random(&[671, 672]), NO_CAPS)),
            81 => Some((673, NO_CAPS)),
            82 => Some((self.select_random(&[674, 675]), NO_CAPS)),
            _ => None,
        };
        if let Some((npc_id, cap_ids)) = first_table {
            // `Wiring.cs:2341`: `(num145 != -1 && CheckMech(num139, num138, 30) &&
            // NPC.MechSpawn(num142, num143, num145)) & flag6`. The C#'s `& flag6` only
            // bites for style 63, whose veto travels in `cap_ids`; the cooldown is
            // consumed either way.
            if self.check_mech(num137, num136, 30) {
                // `:2343`: the styles-64/71 `flag7` body gate — a blocked spawn poofs
                // instead (`:2347-2352`: `PoofOfSmoke` + `SendData(106)`), gated app-side
                // by the same `NPC.MechSpawn` cap as the spawn.
                if !flag7 || !self.solid_tiles(world, num137 - 2, num137 + 3, num136, num136 + 2) {
                    // `:2345`: the verbatim anchor — no `-12` offset in the first table.
                    self.statue_spawns.push(StatueSpawn::Npc {
                        x: anchor_x,
                        y: anchor_y,
                        npc_id,
                        cap_ids,
                        cap_x: anchor_x,
                        cap_y: anchor_y,
                    });
                    spawned = true;
                } else {
                    self.statue_spawns.push(StatueSpawn::BlockedPoof {
                        cap_x: anchor_x,
                        cap_y: anchor_y,
                        npc_id,
                        cap_ids,
                    });
                }
            }
        }
        if !spawned {
            // `:2354-2545`: the second table, reached only when the first arm did not
            // spawn. Each NPC arm repeats `CheckMech(30)` and the spawn request; the item
            // arms use 600, the teleport statues 300.
            match style {
            4 => {
                self.statue_spawn_npc(num137, num136, anchor_x, anchor_y - 12, 1, NO_CAPS);
            }
            7 => {
                self.statue_spawn_npc(
                    num137,
                    num136,
                    anchor_x - 4,
                    anchor_y - 6,
                    49,
                    NO_CAPS,
                );
            }
            8 => {
                self.statue_spawn_npc(num137, num136, anchor_x, anchor_y - 12, 55, NO_CAPS);
            }
            // `:2376-2388`: `int type3 = 46; if (BirthdayParty.PartyIsUp)
            // type3 = 540;` — the pick happens BEFORE `CheckMech`/`MechSpawn`
            // (`:2383`), so the party bunny's cap rides the request id (the
            // bunny group {46, 540, 303, 337}, `NPC.cs:7443-7449`). The party
            // state is read LIVE here: the case-455 centre flips `party_manual`
            // inline in the same wire flood (`Wiring.cs:2106-2108`), so this
            // sees the toggled state when the statue is hit after the party
            // centre and the old state when hit before it.
            9 => {
                let type3 = if self.party_is_up() { 540 } else { 46 };
                self.statue_spawn_npc(num137, num136, anchor_x, anchor_y - 12, type3, NO_CAPS);
            }
            10 => {
                self.statue_spawn_npc(num137, num136, anchor_x, anchor_y, 21, NO_CAPS);
            }
            // `:2395-2407`: the hornet's own body gate (the 2×2 above the statue).
            16 => {
                // `:2396-2405`: `CheckMech(30) && MechSpawn(42)`, then the gate —
                // the blocked branch poofs at the same anchor.
                if self.check_mech(num137, num136, 30) {
                    if !self.solid_tiles(world, num137 - 1, num137 + 1, num136, num136 + 1) {
                        self.statue_spawns.push(StatueSpawn::Npc {
                            x: anchor_x,
                            y: anchor_y - 12,
                            npc_id: 42,
                            cap_ids: NO_CAPS,
                            cap_x: anchor_x,
                            cap_y: anchor_y,
                        });
                    } else {
                        self.statue_spawns.push(StatueSpawn::BlockedPoof {
                            cap_x: anchor_x,
                            cap_y: anchor_y,
                            npc_id: 42,
                            cap_ids: NO_CAPS,
                        });
                    }
                }
            }
            18 => {
                self.statue_spawn_npc(num137, num136, anchor_x, anchor_y - 12, 67, NO_CAPS);
            }
            23 => {
                self.statue_spawn_npc(num137, num136, anchor_x, anchor_y - 12, 63, NO_CAPS);
            }
            27 => {
                self.statue_spawn_npc(num137, num136, anchor_x - 9, anchor_y, 85, NO_CAPS);
            }
            // `:2426-2431`: `CheckMech(30) && NPC.MechSpawn(num142, num143, 74)` →
            // `Utils.SelectRandom(Main.rand, {74,297,298})`. The cap runs INLINE
            // against the app-stamped NPC snapshot and the roll draws at the
            // statue's hit position in the flood (a blocked cap draws nothing),
            // so the RNG order is the C#'s.
            28 if self.check_mech(num137, num136, 30)
                && npc_mech_spawn(
                    self.npc_snapshot.iter().copied(),
                    &[74],
                    74,
                    anchor_x as f32,
                    anchor_y as f32,
                ) =>
            {
                // `NPC.MechSpawn(num142, num143, 74)` measures from the body
                // anchor; the roll is the flood's own draw (`:2429`).
                let npc_id = self.select_random(STATUE_28_CHOICES);
                self.statue_spawns.push(StatueSpawn::Npc {
                    x: anchor_x,
                    y: anchor_y - 12,
                    npc_id,
                    cap_ids: &[74],
                    cap_x: anchor_x,
                    cap_y: anchor_y,
                });
                // A05-0198: `NPC.NewNPC` (`Wiring.cs:2429`) spawns the bird inline, so a
                // later style-28 hit in the same update sees it in `NPC.MechSpawn`'s live
                // `Main.npc` scan. Add the pending bird (14x14, placed at `x-7, y-14` by
                // the app's `statue_npc`) to the snapshot so the next cap check matches.
                self.npc_snapshot.push((
                    anchor_x as f32 - 7.0,
                    (anchor_y - 12) as f32 - 14.0,
                    npc_id as u16,
                ));
            }
                34 => {
                    // `:2432-2449`: the body becomes the flipped mushroom statue — tile
                    // 349, `frameX = col * 18 + 216`, `frameY = row * 18` — written
                    // whether or not the body tiles are active, exactly as the C# does.
                    for col in 0..2 {
                        for row in 0..3 {
                            if let Some(t) = world.tile_mut(num137 + col, num136 + row) {
                                t.kind = 349;
                                t.frame_x = (col * 18 + 216) as i16;
                                t.frame_y = (row * 18) as i16;
                            }
                        }
                    }
                    // A05-0104: `:2444` `Animation.NewTemporaryAnimation(0, 349,
                    // num139, num138)` (no explicit relay at this site) and, on the
                    // host, `:2445-2448` `SendTileSquare(-1, num139, num138, 2, 3)`.
                    self.temporary_animation_requests.push(TemporaryAnimationRequest {
                        animation_type: 0,
                        tile_type: 349,
                        x: num137,
                        y: num136,
                        relay: false,
                    });
                    if self.net_mode != 0 {
                        self.tile_square_echoes.push((num137, num136, 2, 3));
                    }
                }
            42 => {
                self.statue_spawn_npc(num137, num136, anchor_x, anchor_y - 12, 58, NO_CAPS);
            }
                // `:2457-2462`: the heart — `CheckMech(600)` and the three item caps.
                37 => {
                    if self.check_mech(num137, num136, 600) {
                        self.statue_spawns.push(StatueSpawn::Item {
                            x: anchor_x,
                            y: anchor_y - 16,
                            item_id: 58,
                            cap_ids: &[58, 1734, 1867],
                            cap_x: anchor_x,
                            cap_y: anchor_y,
                        });
                    }
                }
                // `:2463-2475`: the shark's body gate (the wide rect).
                50 => {
                    // `:2464-2473`: `CheckMech(30) && MechSpawn(65)`, then the gate —
                    // the blocked branch poofs at the same anchor.
                    if self.check_mech(num137, num136, 30) {
                        if !self.solid_tiles(world, num137 - 2, num137 + 3, num136, num136 + 2) {
                            self.statue_spawns.push(StatueSpawn::Npc {
                                x: anchor_x,
                                y: anchor_y - 12,
                                npc_id: 65,
                                cap_ids: NO_CAPS,
                                cap_x: anchor_x,
                                cap_y: anchor_y,
                            });
                        } else {
                            self.statue_spawns.push(StatueSpawn::BlockedPoof {
                                cap_x: anchor_x,
                                cap_y: anchor_y,
                                npc_id: 65,
                                cap_ids: NO_CAPS,
                            });
                        }
                    }
                }
                2 => {
                    if self.check_mech(num137, num136, 600) {
                        self.statue_spawns.push(StatueSpawn::Item {
                            x: anchor_x,
                            y: anchor_y - 16,
                            item_id: 184,
                            cap_ids: &[184, 1735, 1868],
                            cap_x: anchor_x,
                            cap_y: anchor_y,
                        });
                    }
                }
                17 => {
                    if self.check_mech(num137, num136, 600) {
                        self.statue_spawns.push(StatueSpawn::Item {
                            x: anchor_x,
                            y: anchor_y - 20,
                            item_id: 166,
                            cap_ids: &[166],
                            cap_x: anchor_x,
                            cap_y: anchor_y,
                        });
                    }
                }
                40 => {
                    // `:2488-2515`: the candidate collection (≤50, index order) and the
                    // single roll are app-side, where the NPC list lives.
                    if self.check_mech(num137, num136, 300) {
                        self.statue_spawns.push(StatueSpawn::Teleport {
                            x: anchor_x,
                            y: anchor_y,
                            roster: TELEPORT_ROSTER_A,
                        });
                    }
                }
                41 => {
                    if self.check_mech(num137, num136, 300) {
                        self.statue_spawns.push(StatueSpawn::Teleport {
                            x: anchor_x,
                            y: anchor_y,
                            roster: TELEPORT_ROSTER_B,
                        });
                    }
                }
                _ => {}
            }
        }
        // `:2546-2552`: the post flags (value 0, npcSlots 0, `SpawnedFromStatue`,
        // `CanBeReplacedByOtherNPCs`) — the app sets them on the NPC it builds.
    }

    /// `Utils.SelectRandom(Main.rand, choices)` (`Utils.cs:2459-2462`): exactly one roll of
    /// the engine stream into the C# id list — duplicate entries carry the weights.
    pub fn select_random(&mut self, choices: &[i16]) -> i16 {
        let index = self.rand_next(choices.len() as i32);
        choices[index as usize]
    }

    /// The ceiling spiky-ball `−7` arm's two spread draws
    /// (`Wiring.cs:2030-2031`): `speedX = Next(-20,21) * 0.05`, then
    /// `speedY = 4 + Next(0,21) * 0.05`. The engine now runs the proximity cap
    /// and these draws inline at hit order (`trap_emit`, the −7 arm); this
    /// helper stays as the two-draw oracle for the device tests.
    pub fn roll_ceiling_spiky_ball(&mut self) -> (f32, f32) {
        let sx = (self.rand_next(41) - 20) as f32 * 0.05;
        let sy = 4.0 + self.rand_next(21) as f32 * 0.05;
        (sx, sy)
    }

    /// The second table's NPC arm (`Wiring.cs:2354-2487`): `CheckMech(30)` then the spawn
    /// request. The C# calls `NPC.MechSpawn` between the two (the app applies it) and
    /// `NPC.NewNPC` on success. Returns whether the C# would have spawned.
    fn statue_spawn_npc(
        &mut self,
        num137: i32,
        num136: i32,
        x: i32,
        y: i32,
        npc_id: i16,
        cap_ids: &'static [i16],
    ) -> bool {
        if !self.check_mech(num137, num136, 30) {
            return false;
        }
        self.statue_spawns.push(StatueSpawn::Npc {
            x,
            y,
            npc_id,
            cap_ids,
            cap_x: num137 * 16 + 16,
            cap_y: (num136 + 3) * 16,
        });
        true
    }

    /// `Collision.SolidTiles(startX, endX, startY, endY)` (`Collision.cs:3468-3501`) -
    /// the statue device's body gates (`Wiring.cs:2343`/`:2398`/`:2466`): an out-of-range
    /// rect counts as solid, and inside the inclusive rect any active, non-inactive
    /// solid-but-not-solid-top tile blocks the spawn.
    fn solid_tiles(
        &self,
        world: &World,
        start_x: i32,
        end_x: i32,
        start_y: i32,
        end_y: i32,
    ) -> bool {
        if start_x < 0 || start_y < 0 || end_x >= world.width || end_y >= world.height - 40 {
            return true;
        }
        for x in start_x..=end_x {
            for y in start_y..=end_y {
                let Some(tile) = world.tile(x, y) else {
                    return false; // `Main.tile[i, j] == null` (`:3477`)
                };
                if tile.active()
                    && tile.flags & FLAG_INACTIVE == 0
                    && crate::tiledata::TILE_SOLID.has(tile.kind)
                    && !crate::tiledata::TILE_SOLID_TOP.has(tile.kind)
                {
                    return true;
                }
            }
        }
        false
    }

    /// `HitWireSingle`'s case 349 (`Wiring.cs:2555-2585`): the mushroom statue's ±216
    /// frame flip over its 2×3 body. `Animation.NewTemporaryAnimation` has no port target
    /// (ANALYSIS "Traps & statues (M7-WIRE-2)").
    fn mushroom_statue_flip(
        &mut self,
        world: &mut World,
        i: i32,
        j: i32,
        frame_x: i16,
        frame_y: i16,
    ) {
        // `:2557-2559`: the anchor's row band; `:2560-2564`: `frameX / 18` folded down to
        // the body column (0/1).
        let num112 = j - (frame_y as i32 / 18 % 3);
        let mut num113 = frame_x as i32 / 18;
        while num113 >= 2 {
            num113 -= 2;
        }
        let num113 = i - num113;
        for corner in [
            (num113, num112),
            (num113, num112 + 1),
            (num113, num112 + 2),
            (num113 + 1, num112),
            (num113 + 1, num112 + 1),
            (num113 + 1, num112 + 2),
        ] {
            self.skip.insert(corner); // `Wiring.SkipWire` (`:2565-2570`)
        }
        // `:2571`: the anchor tile's frameX picks the direction.
        let flip: i32 = if world.tile_frame_x(num113, num112) != 0 {
            -216
        } else {
            216
        };
        for col in 0..2 {
            for row in 0..3 {
                let (x, y) = (num113 + col, num112 + row);
                // `:2572-2578`: `frameX += num116` over the body — the frame setter
                // no-ops outside the world (the C# indexes directly).
                world.set_tile_frame_x(x, y, world.tile_frame_x(x, y) + flip);
            }
        }
        // `Wiring.cs:2579-2583`: on the host `NetMessage.SendTileSquare(-1,
        // num115, num114, 2, 3)` runs BEFORE `Animation.NewTemporaryAnimation`
        // ((num116 <= 0) ? 1 : 0, 349, num115, num114) — the exact C# send
        // (`Animation.cs:113-116` only, no explicit relay at this site).
        if self.net_mode != 0 {
            self.tile_square_echoes.push((num113, num112, 2, 3));
        }
        self.temporary_animation_requests.push(TemporaryAnimationRequest {
            animation_type: if flip <= 0 { 1 } else { 0 },
            tile_type: 349,
            x: num113,
            y: num112,
            relay: false,
        });
    }

    /// `HitWireSingle`'s case 531 (`Wiring.cs:2068-2087`): the boulder statue —
    /// `CheckMech(900)` then the projectile-99 request (damage 70, knockback 10,
    /// velocity (0, 0) — the app spawns it).
    fn boulder_statue(&mut self, i: i32, j: i32, frame_x: i16, frame_y: i16) {
        // `:2070-2073`: the anchor of the 2×2 sprite — `frameX / 36` the column,
        // `frameY / 54` the row.
        let num89 = i - (frame_x as i32 - (frame_x as i32 / 36) * 36) / 18;
        let num90 = j - (frame_y as i32 - (frame_y as i32 / 54) * 54) / 18;
        if self.check_mech(num89, num90, 900) {
            // `:2074-2085`: `(num90 + 1, num91) * 16` with the +28 Y.
            self.statue_spawns.push(StatueSpawn::Boulder {
                x: (num89 + 1) * 16,
                y: num90 * 16 + 28,
            });
        }
    }

    /// `HitWireSingle`'s case 209 (`Wiring.cs:1237-1343`): the cannon — the
    /// aim/carousel frame animations over the 4×3 sprite, the style table and
    /// the `ShootFromCannon` request. The per-tile `CheckMech` and the static
    /// `cannonCoolDown`/`bunnyCannonCoolDown` are both core-side; the C#'s
    /// `BunnyCannonCanFire` reads the app's pools and blocks only the spawn,
    /// so it runs in the app (decision from the plan's Phase 4) — the
    /// cooldowns are assigned before the shot either way.
    fn cannon_fire(&mut self, world: &mut World, i: i32, j: i32, frame_x: i16, frame_y: i16) {
        // `:1239-1242`: the sprite's column/row inside the 4×3 tile and the
        // origin; `num35` is the angle band, `num36` the ammo style.
        let num31 = (frame_x as i32 % 72 / 18) as i32;
        let num32 = (frame_y as i32 % 54 / 18) as i32;
        let num33 = i - num31;
        let num34 = j - num32;
        let num35 = frame_y as i32 / 54;
        let num36 = frame_x as i32 / 72;
        // `:1243-1246`: only the middle columns fire; the rest just animate.
        let num37: i32 = if num31 == 1 || num31 == 2 { num32 } else { -1 };
        // `:1247-1257`: the aim animation — the edge columns swing the aim by
        // ±54, clamped at the top/bottom bands.
        let mut num38 = 0;
        let mut frame_changed = false;
        if num31 == 3 {
            num38 = -54;
        }
        if num31 == 0 {
            num38 = 54;
        }
        if num35 >= 8 && num38 > 0 {
            num38 = 0;
        }
        if num35 == 0 && num38 < 0 {
            num38 = 0;
        }
        if num38 != 0 {
            for k in num33..num33 + 4 {
                for l in num34..num34 + 3 {
                    self.skip.insert((k, l)); // `Wiring.SkipWire` (`:1259`)
                    world.set_tile_frame_y(k, l, world.tile_frame_y(k, l) + num38);
                }
            }
            frame_changed = true; // `:1278`
        }
        // `:1266-1277`: the ammo carousel swings the horizontal frames on the
        // firing columns of styles 3/4.
        if (num36 == 3 || num36 == 4) && (num37 == 0 || num37 == 1) {
            let carousel: i32 = if num36 == 3 { 72 } else { -72 };
            for k in num33..num33 + 4 {
                for l in num34..num34 + 3 {
                    self.skip.insert((k, l)); // `Wiring.SkipWire` (`:1271`)
                    world.set_tile_frame_x(k, l, world.tile_frame_x(k, l) + carousel);
                }
            }
            frame_changed = true; // `:1291`
        }
        // `Wiring.cs:1293-1296`: `if (flag) NetMessage.SendTileSquare(-1, num33,
        // num34, 4, 3)`.
        if frame_changed && self.net_mode != 0 {
            self.tile_square_echoes.push((num33, num34, 4, 3));
        }
        if num37 == -1 {
            return; // `:1279-1282`
        }
        // `:1283`: styles 3/4 on the non-firing columns never shoot.
        let flag2 = !((num36 == 3 || num36 == 4) && num37 < 2);
        // `:1284-1301`: the style table — the static cooldowns gate the arm.
        let (damage, knock_back, time) = match num36 {
            0 => {
                if self.cannon_cooldown > 0 {
                    return; // `:1287-1289`
                }
                (300, 8.0, 480)
            }
            1 => {
                if self.bunny_cannon_cooldown > 0 {
                    return; // `:1294-1296`
                }
                (350, 8.0, 3600)
            }
            _ => (0, 0.0, 30),
        };
        // `:1302-1315`: the per-tile cooldown and the request — the static
        // cooldown is assigned before the shot, so a blocked bunny shot still
        // leaves it standing. `Wiring.cs:1330` uses the bitwise `&`: with
        // `flag2 == false` (styles 3/4 off the firing column) the C# still
        // calls `CheckMech`, arming the 30-tick entry, so evaluate it first.
        let mech = self.check_mech(num33, num34, time);
        if mech && flag2 {
            match num36 {
                0 => self.cannon_cooldown = 120,
                1 => self.bunny_cannon_cooldown = 480,
                _ => {}
            }
            self.shoot_from_cannon(num33, num34, num35, num36 + 1, damage, knock_back);
        }
    }

    /// `WorldGen.ShootFromCannon` (`WorldGen.cs:51112-51227`)'s wire path: the
    /// ammo → projectile map and the speed selector, the angle 0..8 velocity
    /// table normalized to that speed, the `(x + 2, y + 2) * 16` anchor with
    /// the ammo-4/5 offsets and the bunny's `ai0/ai1`. The C#'s
    /// `BunnyCannonCanFire` and the `owner != myPlayer` net branch run
    /// app-side; `originatedFromActivableTile` has no port field.
    fn shoot_from_cannon(
        &mut self,
        x: i32,
        y: i32,
        angle: i32,
        ammo: i32,
        damage: i32,
        knock_back: f32,
    ) {
        // `:50593-50608`: the projectile and the speed in units/tick.
        let (kind, speed) = match ammo {
            2 => (281, 14.0),
            3 => (178, 14.0),
            4 | 5 => (601, 3.0),
            _ => (162, 14.0),
        };
        // `:51136-51145`: the cannonball (ammo 5) carries `ai0 = 1`, the bunny (ammo 2) `ai1 = owner + 1`.
        let ai0 = if ammo == 5 { 1.0 } else { 0.0 };
        let ai1 = if ammo == 2 { self.current_user as f32 + 1.0 } else { 0.0 };
        // `:51146-51190`: the angle table (0..8); only exact 0..8 assign, any
        // other angle leaves (0, 0) as in the C# (14/0 = +Inf → 0*Inf = NaN vel).
        let (num2, num3): (f32, f32) = match angle {
            0 => (10.0, 0.0),
            1 => (7.5, -2.5),
            2 => (5.0, -5.0),
            3 => (2.75, -6.0),
            4 => (0.0, -10.0),
            5 => (-2.75, -6.0),
            6 => (-5.0, -5.0),
            7 => (-7.5, -2.5),
            8 => (-10.0, 0.0),
            _ => (0.0, 0.0),
        };
        let mut vector_x = (x + 2) as f32 * 16.0;
        let mut vector_y = (y + 2) as f32 * 16.0;
        // `:50660-50665`: the explosive variant's +5 offsets.
        if ammo == 4 || ammo == 5 {
            if angle == 4 {
                vector_x += 5.0;
            }
            vector_y += 5.0;
        }
        // `:50685-50690`: the direction normalized to `speed`.
        let norm = (num2 * num2 + num3 * num3).sqrt();
        let scale = speed / norm;
        let (vx, vy) = (num2 * scale, num3 * scale);
        self.push_device_shot(DeviceShot {
            kind,
            x: vector_x,
            y: vector_y,
            vx,
            vy,
            damage,
            knock_back,
            ai0,
            ai1,
            deferred_roll: false,
        });
    }

    /// `HitWireSingle`'s case 212 (`Wiring.cs:1345-1420`): the snowball cannon —
    /// the ±54 aim animation, the 15-tick static cooldown, `CheckMech(60)` and
    /// the three rolls in the C#'s order (`Next(450)`, `Next(85, 105)`,
    /// `Next(-35, 11)`), spawning the snowball (166, 35 dmg, 3.5 knockback).
    fn snowball_fire(&mut self, world: &mut World, i: i32, j: i32, frame_x: i16, frame_y: i16) {
        // `:1347-1350`: the 3×3 sprite's column/row and the origin.
        let num51 = (frame_x as i32 % 54 / 18) as i32;
        let num52 = (frame_y as i32 % 54 / 18) as i32;
        let num53 = i - num51;
        let num54 = j - num52;
        let num55 = frame_x as i32 / 54;
        // `:1351-1354`: only the middle column fires.
        let num56: i32 = if num51 == 1 { num52 } else { -1 };
        // `:1355-1368`: the aim animation — ±54 with the band clamps.
        let mut num57 = 0;
        if num51 == 0 {
            num57 = -54;
        }
        if num51 == 2 {
            num57 = 54;
        }
        if num55 >= 1 && num57 > 0 {
            num57 = 0;
        }
        if num55 == 0 && num57 < 0 {
            num57 = 0;
        }
        if num57 != 0 {
            for k in num53..num53 + 3 {
                for l in num54..num54 + 3 {
                    self.skip.insert((k, l)); // `Wiring.SkipWire` (`:1366`)
                    world.set_tile_frame_x(k, l, world.tile_frame_x(k, l) + num57);
                }
            }
            // `Wiring.cs:1387-1390`: `if (flag3) NetMessage.SendTileSquare(-1,
            // num53, num54, 3, 3)`.
            if self.net_mode != 0 {
                self.tile_square_echoes.push((num53, num54, 3, 3));
            }
        }
        // `:1392-1415`: the gate — the static cooldown, then the per-tile one.
        if num56 == -1 || self.snowball_cannon_cooldown > 0 || !self.check_mech(num53, num54, 60)
        {
            return;
        }
        self.snowball_cannon_cooldown = 15;
        // `:1400-1402`: the three rolls, in this order.
        let speed = 12.0 + self.rand_next(450) as f32 * 0.01;
        let mut vx = self.rand_next_range(85, 105) as f32;
        let vy = self.rand_next_range(-35, 11) as f32;
        // `:1405-1409`: the left variant fires backwards from 12 px further left.
        let mut vector_x = (num53 + 2) as f32 * 16.0 - 8.0;
        let vector_y = (num54 + 2) as f32 * 16.0 - 8.0;
        if frame_x as i32 / 54 == 0 {
            vx *= -1.0;
            vector_x -= 12.0;
        } else {
            vector_x += 12.0;
        }
        // `:1412-1414`: the same speed normalization as the cannon.
        let norm = (vx * vx + vy * vy).sqrt();
        let scale = speed / norm;
        self.push_device_shot(DeviceShot {
            kind: 166,
            x: vector_x,
            y: vector_y,
            vx: vx * scale,
            vy: vy * scale,
            damage: 35,
            knock_back: 3.5,
            ai0: 0.0,
            ai1: 0.0,
            deferred_roll: false,
        });
    }

    /// `WorldGen.LaunchRocket` (`WorldGen.cs:62757-62779`, called from
    /// `HitWireSingle`'s `if (type == 216)` block `:1489-1494`): the string
    /// rocket — the variant rides `frameY / 40`, the anchor moves up one cell
    /// when the sprite's `frameY % 40 == 18`, and both fixture tiles
    /// deactivate after the launch. The `SkipWire(i, j)` runs AFTER the
    /// launch (`Wiring.cs:1492` — W4-f11 census, the port used to drop it).
    fn launch_rocket(&mut self, world: &mut World, i: i32, j: i32) {
        let frame_y = world.tile_frame_y(i, j);
        // `:62159-62165`: the variant band and the anchor adjustment. The C#
        // starts `num2 = 0` and subtracts 40 while `num >= 40`, so a negative
        // `frameY` (crafted/corrupt .wld) yields variant 0 (type 167), not a
        // negative quotient (C1105).
        let mut num = frame_y as i32;
        let mut num2 = 0i32;
        let mut y = j;
        while num >= 40 {
            num -= 40;
            num2 += 1;
        }
        if num == 18 {
            y -= 1;
        }
        // `:62172-62174`: projectile 167 + variant, 150 dmg, 7 knockback, straight up.
        self.push_device_shot(DeviceShot {
            kind: 167 + num2 as u16,
            x: i as f32 * 16.0 + 8.0,
            y: y as f32 * 16.0 + 4.0 + 2.0,
            vx: 0.0,
            vy: -8.0,
            damage: 150,
            knock_back: 7.0,
            ai0: 0.0,
            ai1: 0.0,
            deferred_roll: false,
        });
        // `:62175-62177`: both fixture tiles deactivate at the ADJUSTED `y`
        // (the C# `y--` above), not the hit `j`.
        for (tx, ty) in [(i, y), (i, y + 1)] {
            if let Some(t) = world.tile_mut(tx, ty) {
                t.flags &= !crate::tile::FLAG_ACTIVE;
            }
        }
        // `WorldGen.cs:62778`: `NetMessage.SendTileSquare(-1, x, y, 1, 2)`.
        if self.net_mode != 0 {
            self.tile_square_echoes.push((i, y, 1, 2));
        }
        // `Wiring.SkipWire(i, j)` (`Wiring.cs:1492`) — AFTER the launch, and
        // only the hit cell (the C# does not skip `j + 1`).
        self.skip.insert((i, j));
    }

    /// `WorldGen.LaunchRocketSmall` (`WorldGen.cs:62781-62797`, from case 335
    /// `Wiring.cs:1508-1521`): the fireworks box — `CheckMech(30)`, the anchor
    /// shifts up/left when its own frame is the 18 column/row, and the rocket
    /// is `415 + Main.rand.Next(4)`.
    fn launch_rocket_small(&mut self, world: &World, i: i32, j: i32, frame_x: i16, frame_y: i16) {
        // `:1510-1517`: the 2×2 anchor and the SkipWire — all FOUR cells
        // (`Wiring.cs:1512-1515`; W4-f11 census, the port used to skip only
        // the left column).
        let num72 = j - (frame_y as i32 / 18) as i32;
        let num73 = i - (frame_x as i32 / 18) as i32;
        self.skip.insert((num73, num72));
        self.skip.insert((num73, num72 + 1));
        self.skip.insert((num73 + 1, num72));
        self.skip.insert((num73 + 1, num72 + 1));
        if !self.check_mech(num73, num72, 30) {
            return;
        }
        // `:62184-62187`: the anchor shifts left when its frame column is 18
        // and up when its frame row is 18 — the second read sees the already
        // shifted cell, exactly as the C#'s sequential `if`s do.
        let mut x = num73;
        let mut y = num72;
        if world.tile_frame_x(x, y) == 18 {
            x -= 1;
        }
        if world.tile_frame_y(x, y) == 18 {
            y -= 1;
        }
        // `:62189-62193`: `415 + Next(4)`, no damage, straight up.
        let kind = 415 + self.rand_next(4) as u16;
        self.push_device_shot(DeviceShot {
            kind,
            x: x as f32 * 16.0 + 16.0,
            y: y as f32 * 16.0 + 2.0,
            vx: 0.0,
            vy: -8.0,
            damage: 0,
            knock_back: 0.0,
            ai0: 0.0,
            ai1: 0.0,
            deferred_roll: false,
        });
    }

    /// `HitWireSingle`'s case 338 (`Wiring.cs:1525-1550`): the firework
    /// fountain — `CheckMech(30)`, the live-projectile dedupe (an `aiStyle ==
    /// 73` fountain anchored at the same `ai[0]/ai[1]` skips BOTH the roll and
    /// the shot, `:1535-1543`) and `419 + Main.rand.Next(4)` (`:1546`) inline
    /// at hit order, with the tile anchor riding `ai0/ai1`.
    fn firework_fountain(&mut self, i: i32, j: i32, frame_x: i16, frame_y: i16) {
        // `:1527-1530`: the 1×2 anchor's two SkipWire calls (`:1529-1530` —
        // the C# fountain skips exactly the left column, unlike the box's
        // four; verified by the W4-f11 census).
        let num69 = j - (frame_y as i32 / 18) as i32;
        let num70 = i - (frame_x as i32 / 18) as i32;
        self.skip.insert((num70, num69));
        self.skip.insert((num70, num69 + 1));
        if !self.check_mech(num70, num69, 30) {
            return;
        }
        // `:1535-1544`: the pool scan — the app's stamped live anchors plus
        // any fountain this flood already emitted (`flag5`).
        let anchor = (num70 as f32, num69 as f32);
        if self.fountain_anchors.contains(&anchor) || self.pending_fountain_anchors.contains(&anchor)
        {
            return;
        }
        // `:1546-1547`: `419 + Main.rand.Next(4)` and the spawn, inline.
        let kind = 419 + self.rand_next(4) as u16;
        self.pending_fountain_anchors.push(anchor);
        self.push_device_shot(DeviceShot {
            kind,
            x: num70 as f32 * 16.0 + 8.0,
            y: num69 as f32 * 16.0 + 2.0,
            vx: 0.0,
            vy: 0.0,
            damage: 0,
            knock_back: 0.0,
            ai0: num70 as f32,
            ai1: num69 as f32,
            deferred_roll: false,
        });
    }

    /// `HitWireSingle`'s case 141 (`Wiring.cs:2109-2113`): the explosives —
    /// `KillTile(noItem)` and the 108 explosion (500 dmg, 10 knockback).
    fn explosives(&mut self, world: &mut World, i: i32, j: i32) {
        // W4-g83: the cascade rides the wiring stream (the active genRand).
        crate::edit::kill_tile(world, i, j, true, self.rand_mut()); // `:2110` — no item drop
        // `Wiring.cs:2111`: `NetMessage.SendTileSquare(-1, i, j)`.
        if self.net_mode != 0 {
            self.tile_square_echoes.push((i, j, 1, 1));
        }
        self.push_device_shot(DeviceShot {
            kind: 108,
            x: i as f32 * 16.0 + 8.0,
            y: j as f32 * 16.0 + 8.0,
            vx: 0.0,
            vy: 0.0,
            damage: 500,
            knock_back: 10.0,
            ai0: 0.0,
            ai1: 0.0,
            deferred_roll: false,
        });
    }

    /// `Wiring.ExplodeMine` (`Wiring.cs:3157-3165`, the callers: `HitSwitch`
    /// `:289-292` and `HitWireSingle`'s case 210 `:2114-2116`): `KillTile(noItem)`
    /// and the 164 explosion (250 dmg, 10 knockback), skipped on a net client
    /// (`:3159`).
    fn explode_mine(&mut self, world: &mut World, i: i32, j: i32) {
        // `if (Main.netMode != 1)` (`Wiring.cs:3159`).
        if self.net_mode == 1 {
            return;
        }
        // W4-g83: the cascade rides the wiring stream (the active genRand).
        crate::edit::kill_tile(world, i, j, true, self.rand_mut()); // `:3161`
        // `Wiring.cs:3162`: `NetMessage.SendTileSquare(-1, i, j)`.
        if self.net_mode != 0 {
            self.tile_square_echoes.push((i, j, 1, 1));
        }
        self.push_device_shot(DeviceShot {
            kind: 164,
            x: i as f32 * 16.0 + 8.0,
            y: j as f32 * 16.0 + 8.0,
            vx: 0.0,
            vy: 0.0,
            damage: 250,
            knock_back: 10.0,
            ai0: 0.0,
            ai1: 0.0,
            deferred_roll: false,
        });
    }

    /// `Wiring.GeyserTrap` (`Wiring.cs:3167-3201`, the callers: `HitSwitch`
    /// `:292-295` and `HitWireSingle`'s case 443 `:2057-2059`): `CheckMech(200)`
    /// and the 654 jet (20 dmg, 2 knockback) up or down by the frame column;
    /// a net client returns at `:3169-3172`.
    fn geyser_trap(&mut self, world: &mut World, i: i32, j: i32) {
        // `if (Main.netMode == 1) return;` (`Wiring.cs:3169-3172`).
        if self.net_mode == 1 {
            return;
        }
        let frame_x = world.tile_frame_x(i, j);
        // `:3178-3179`: the anchor of the 1×2 sprite.
        let num = frame_x as i32 / 36;
        let num2 = i - (frame_x as i32 - num * 36) / 18;
        if !self.check_mech(num2, j, 200) {
            return;
        }
        // `:3186-3195`: the direction by the column; both variants share the
        // `(num2 + 1, ·) * 16` anchor with the row's own offset.
        let (x, y, vy) = if num < 2 {
            ((num2 + 1) as f32 * 16.0, j as f32 * 16.0, -8.0)
        } else {
            ((num2 + 1) as f32 * 16.0, (j + 1) as f32 * 16.0, 8.0)
        };
        self.push_device_shot(DeviceShot {
            kind: 654,
            x,
            y,
            vx: 0.0,
            vy,
            damage: 20,
            knock_back: 2.0,
            ai0: 0.0,
            ai1: 0.0,
            deferred_roll: false,
        });
    }

    /// `HitWireSingle`'s toilet arm (`Wiring.cs:1495-1506`: tile 497 and the
    /// sign 15's toilet frames 1/20): `CheckMech(60)` and the 733 effect
    /// (0 dmg) at the `frameY % 40 / 18` anchor.
    fn toilet_flush(&mut self, i: i32, j: i32, frame_y: i16) {
        // `:1498`: the anchor row of the 2-tall fixture.
        let num68 = j - (frame_y as i32 % 40 / 18) as i32;
        self.skip.insert((i, num68)); // `Wiring.SkipWire` (`:1499-1500`)
        self.skip.insert((i, num68 + 1));
        if !self.check_mech(i, num68, 60) {
            return;
        }
        self.push_device_shot(DeviceShot {
            kind: 733,
            x: i as f32 * 16.0 + 8.0,
            y: num68 as f32 * 16.0 + 12.0,
            vx: 0.0,
            vy: 0.0,
            damage: 0,
            knock_back: 0.0,
            ai0: 0.0,
            ai1: 0.0,
            deferred_roll: false,
        });
    }

    /// `HitWireSingle`'s cases 593/594 (`Wiring.cs:1693-1738`): the volcano
    /// traps toggle their frame — 593 is the 1×1 flip (±18), 594 the 2×2 flip
    /// (±36) with the `frameX / 18 > 1 → -= 2` column wrap. The C#'s
    /// `Animation.NewTemporaryAnimation` has no port target (ANALYSIS note).
    fn volcano_flip(&mut self, world: &mut World, i: i32, j: i32, wide: bool) {
        if !wide {
            // `:1695-1704`: the 1×1 — SkipWire then the ±18 flip.
            self.skip.insert((i, j)); // `Wiring.SkipWire` (`:1696`)
            let flip: i32 = if world.tile_frame_x(i, j) != 0 { -18 } else { 18 };
            world.set_tile_frame_x(i, j, world.tile_frame_x(i, j) + flip);
            // `:1702-1705`: on the host `SendTileSquare(-1, i, j, 1, 1)`.
            if self.net_mode != 0 {
                self.tile_square_echoes.push((i, j, 1, 1));
            }
            // `:1706-1708`: `Animation.NewTemporaryAnimation(num94, 593, i, j)`
            // (num94 = 4 when the flip went +18, else 3) plus the site's
            // explicit `NetMessage.SendTemporaryAnimation`.
            self.temporary_animation_requests.push(TemporaryAnimationRequest {
                animation_type: if flip > 0 { 4 } else { 3 },
                tile_type: 593,
                x: i,
                y: j,
                relay: true,
            });
            return;
        }
        // `:1707-1716`: the 2×2 anchor — the row `frameY / 18` reduced below
        // 2, the column `frameX / 18` wrapped below 2.
        let tile_frame_x = world.tile_frame_x(i, j);
        let tile_frame_y = world.tile_frame_y(i, j);
        let mut num130 = tile_frame_y as i32 / 18;
        while num130 >= 2 {
            num130 -= 2;
        }
        let num130 = j - num130;
        let mut num131 = tile_frame_x as i32 / 18;
        if num131 > 1 {
            num131 -= 2;
        }
        let num131 = i - num131;
        for corner in [
            (num131, num130),
            (num131, num130 + 1),
            (num131 + 1, num130),
            (num131 + 1, num130 + 1),
        ] {
            self.skip.insert(corner); // `Wiring.SkipWire` (`:1717-1720`)
        }
        // `:1721-1729`: the ±36 flip over the 2×2, keyed on the anchor's frame.
        let flip: i32 = if world.tile_frame_x(num131, num130) != 0 {
            -36
        } else {
            36
        };
        for col in 0..2 {
            for row in 0..2 {
                let (x, y) = (num131 + col, num130 + row);
                world.set_tile_frame_x(x, y, world.tile_frame_x(x, y) + flip);
            }
        }
        // `:1736-1739`: on the host `SendTileSquare(-1, num133, num132, 2, 2)`.
        if self.net_mode != 0 {
            self.tile_square_echoes.push((num131, num130, 2, 2));
        }
        // `:1738-1742`: `Animation.NewTemporaryAnimation(num137, 594, num133,
        // num132)` (num137 = 4 when the flip went +36, else 3) plus the site's
        // explicit `NetMessage.SendTemporaryAnimation`.
        self.temporary_animation_requests.push(TemporaryAnimationRequest {
            animation_type: if flip > 0 { 4 } else { 3 },
            tile_type: 594,
            x: num131,
            y: num130,
            relay: true,
        });
    }

    /// `Main.rand.Next(lo, hi)` (`Utilities/UnifiedRandom.cs:120-132`) — the
    /// snowball cannon speeds (`Wiring.cs:1394-1396`) and the trap spreads
    /// (`:1888-1889`/`:2030-2031`): uniform in `lo..hi`.
    fn rand_next_range(&mut self, lo: i32, hi: i32) -> i32 {
        self.rand.next_range(lo, hi.max(lo))
    }

    /// The player-teleportation suppress flag (`Wiring.cs:3126` guard); the
    /// C# clears it inside `LogicGatePass` (`:704-708`).
    pub fn set_block_player_teleportation(&mut self, v: bool) {
        self.block_player_teleportation = v;
    }

    pub fn block_player_teleportation(&self) -> bool {
        self.block_player_teleportation
    }

    /// `Wiring.XferWater` (`Wiring.cs:475-523`): every in-pump tile pushes
    /// its liquid into the type-matched out-pump tiles (an empty out tile
    /// adopts the in type), capped at 255; the in tile's liquid is RE-READ
    /// after each out transfer (`:506`) so the remainder flows into the next
    /// out tile. The post-transfer `SquareTileFrame` wakes (`:512`/`:516`/
    /// `:521`) queue into [`Self::pump_wakes`] — the app wiring tick drains
    /// them into `LiquidSystem::wake_around`, the `TileFrame` → `AddWater`
    /// chain (`WorldGen.cs:81344-81346`) that joins the teleported liquid
    /// to the settle lists (R-12-5 driver 4).
    fn xfer_water(&mut self, world: &mut World) {
        for &(inx, iny) in &self.in_pumps {
            // `:481-485`: the C# reads the in tile's liquid directly — no
            // `active()` gate. The 142/143 arm registers all four body
            // corners (`:2117-2198`), so a liquid-bearing corner that is not
            // active still pushes its liquid (the port used to skip
            // inactive cells here).
            if world.tile(inx, iny).is_none_or(|t| t.liquid == 0) {
                continue;
            }
            let in_type = world
                .tile(inx, iny)
                .map(|t| t.liquid_kind())
                .unwrap_or(LiquidKind::Water);
            for &(outx, outy) in &self.out_pumps {
                let Some(out_tile) = world.tile(outx, outy) else {
                    continue;
                };
                let out_liquid = out_tile.liquid;
                if out_liquid >= 255 {
                    continue;
                }
                let mut out_type = out_tile.liquid_kind();
                if out_liquid == 0 {
                    out_type = in_type;
                }
                if out_type != in_type {
                    continue;
                }
                // `int num5 = liquid; if (num5 + liquid2 > 255) num5 = 255 -
                // liquid2;` (`Wiring.cs:502-504`) — widened to i32 (the C#
                // ints), and `liquid` is the tile's CURRENT level (`:506`
                // re-reads it after every transfer).
                let in_liquid = world.tile(inx, iny).map(|t| t.liquid).unwrap_or(0);
                let mut amount = in_liquid as i32;
                if amount + out_liquid as i32 > 255 {
                    amount = 255 - out_liquid as i32;
                }
                let amount = amount as u8;
                {
                    let out_tile = world.tile_mut(outx, outy).unwrap();
                    out_tile.liquid = (out_tile.liquid + amount).min(255);
                    if out_liquid == 0 {
                        out_tile.set_liquid_kind(in_type);
                    }
                }
                // `WorldGen.SquareTileFrame(num3, num4)` (`Wiring.cs:512`)
                // — the out cell's reframe wake (R-12-5 driver 4).
                self.pump_wakes.push((outx, outy));
                {
                    let in_tile = world.tile_mut(inx, iny).unwrap();
                    in_tile.liquid = in_tile.liquid.saturating_sub(amount);
                    // `liquidType(0)` + `SquareTileFrame` on the emptied in
                    // tile (`Wiring.cs:513-516`).
                    if in_tile.liquid == 0 {
                        in_tile.clear_liquid_kind();
                        self.pump_wakes.push((inx, iny));
                        break;
                    }
                }
            }
            // `WorldGen.SquareTileFrame(num, num2)` (`Wiring.cs:521`) —
            // the in cell's tail reframe, even when nothing transferred
            // or the emptied arm already queued it (the C# fires both).
            self.pump_wakes.push((inx, iny));
        }
    }

    /// `Wiring.PokeLogicGate` (`Wiring.cs:380-387`): queue one lamp and run
    /// the pass; a net client skips the whole body (`if (Main.netMode != 1)`,
    /// `:382`).
    pub fn poke_logic_gate(&mut self, world: &mut World, lamp_x: i32, lamp_y: i32) {
        if self.net_mode == 1 {
            return;
        }
        self.lamps_to_check.push_back((lamp_x, lamp_y));
        self.logic_gate_pass(world);
    }

    /// `Wiring.LogicGatePass` (`Wiring.cs:682-730`): the lamp queue drains
    /// into `CheckLogicGate`; every gate whose output changed enqueues into
    /// `_GatesNext`, and the pass re-trips each changed gate's own 1×1 wire
    /// once (`_GatesDone` guards repeats) — that is how gates chain.
    pub fn logic_gate_pass(&mut self, world: &mut World) {
        self.logic_gate_pass_hook(
            world,
            &mut |w: &mut Wiring, ev| w.teleport_events.push(ev),
        );
    }

    /// [`Self::logic_gate_pass`] with the synchronous `Wiring.Teleport` entity
    /// hook (c27092): a chained gate trip that reaches a teleporter pad hands
    /// its pair to the hook at the C# `Teleport()` point.
    pub fn logic_gate_pass_with_hook(&mut self, world: &mut World, hook: TeleportHook<'_>) {
        self.logic_gate_pass_hook(world, hook);
    }

    fn logic_gate_pass_hook(
        &mut self,
        world: &mut World,
        hook: &mut dyn FnMut(&mut Wiring, ((f32, f32), (f32, f32), bool)),
    ) {
        if !self.gates_next.is_empty() {
            return;
        }
        self.gates_done.clear();
        while !self.lamps_to_check.is_empty() {
            while let Some((x, y)) = self.lamps_to_check.pop_front() {
                self.check_logic_gate(world, x, y);
            }
            while !self.gates_next.is_empty() {
                while let Some(key) = self.gates_next.front().copied() {
                    if self.gates_done.get(&key).copied().unwrap_or(false) {
                        self.gates_next.pop_front();
                        continue;
                    }
                    self.gates_done.insert(key, true);
                    self.trip_wire_hook(
                        world,
                        key.0,
                        key.1,
                        1,
                        1,
                        hook,
                    );
                    self.gates_next.pop_front();
                }
            }
        }
        self.gates_done.clear();
        // `Wiring.cs:714-717` (W4-f11 lifecycle census, fold-133): the
        // one-iteration teleport block clears at the END of the gate pass —
        // the plate poke (`PressurePlateHelper.PokeLocation`) and the
        // PlayerAbove sensor arm set it, and the C# drops it here after the
        // chained trips ran. Without this the flag latched forever and every
        // later teleporter pad refused to move the player.
        if self.block_player_teleportation {
            self.block_player_teleportation = false;
        }
    }

    /// `Wiring.CheckLogicGate` (`Wiring.cs:720-835`): walk down from the lamp
    /// to the gate (420) below, count the lamp stack above it, evaluate the
    /// gate type (`frameY / 18`: 0 AND, 1 OR, 2 NAND, 3 NOR, 4 XOR, 5 XNOR —
    /// with `frameX == 18` = currently on) and write the new output. A state
    /// change re-enqueues the gate into `_GatesNext`; the faulty lamp
    /// (`frameX == 36` on the poked lamp) rolls the output randomly.
    fn check_logic_gate(&mut self, world: &mut World, lamp_x: i32, lamp_y: i32) {
        // `WorldGen.InWorld(lampX, lampY, 1)` (`Wiring.cs:722`), fluff 1
        // (`WorldGen.cs:9688-9692`).
        let in_world =
            lamp_x >= 1 && lamp_y >= 1 && lamp_x < world.width - 1 && lamp_y < world.height - 1;
        if !in_world {
            return;
        }
        for i in lamp_y..world.height {
            let Some(tile) = world.tile(lamp_x, i) else {
                break;
            };
            if !tile.active() {
                break;
            }
            if tile.kind == 420 {
                let done = self.gates_done.get(&(lamp_x, i)).copied().unwrap_or(false);
                let gate_type = tile.frame_y / 18;
                let flag = tile.frame_x == 18;
                let flag2 = tile.frame_x == 36;
                if gate_type < 0 {
                    break;
                }
                // The lamp stack above the gate (`:769-779`): every 419 tile
                // counts; `frameX == 18` counts as on; `frameX == 36` marks
                // the overflow.
                let mut num2 = 0;
                let mut num3 = 0;
                let mut flag3 = false;
                let mut num4 = i - 1;
                while num4 > 0 {
                    let Some(t2) = world.tile(lamp_x, num4) else {
                        break;
                    };
                    if !t2.active() || t2.kind != 419 {
                        break;
                    }
                    if t2.frame_x == 36 {
                        flag3 = true;
                        break;
                    }
                    num2 += 1;
                    num3 += i32::from(t2.frame_x == 18);
                    num4 -= 1;
                }
                let flag4 = match gate_type {
                    0 => num2 == num3,
                    1 => num3 > 0,
                    2 => num2 != num3,
                    3 => num3 == 0,
                    4 => num3 == 1,
                    5 => num3 != 1,
                    _ => return,
                };
                let flag5 = !flag3 & flag2;
                let flag6 = flag3 && world.tile_frame_x(lamp_x, lamp_y) == 36;
                if !((flag4 != flag) | flag5 | flag6) {
                    // No state change — keep walking deeper.
                } else {
                    world.set_tile_frame_x(lamp_x, i, if flag4 { 18 } else { 0 });
                    if flag3 {
                        world.set_tile_frame_x(lamp_x, i, 36);
                    }
                    // `Wiring.SkipWire(lampX, i); WorldGen.SquareTileFrame(lampX, i);`
                    // (`Wiring.cs:800-801`, E5-5).
                    self.skip.insert((lamp_x, i));
                    let drops =
                        crate::edit::square_tile_frame_default(world, lamp_x, i, self.rand_mut());
                    self.push_actuation_drops(drops);
                    // `Wiring.cs:803`: `NetMessage.SendTileSquare(-1, lampX, i)`.
                    if self.net_mode != 0 {
                        self.tile_square_echoes.push((lamp_x, i, 1, 1));
                    }
                    let mut flag7 = !flag3 || flag6;
                    if flag6 {
                        // The faulty lamp: a random share of the on-lamps
                        // (`Main.rand.Next(num2) < num3`, `:812`).
                        if num3 == 0 || num2 == 0 {
                            flag7 = false;
                        }
                        flag7 = self.rand_next(num2) < num3;
                    }
                    if flag5 {
                        flag7 = false;
                    }
                    if flag7 {
                        if !done {
                            self.gates_next.push_back((lamp_x, i));
                            break;
                        }
                        // `Wiring.cs:824-826`: the burnt-out gate poofs at
                        // `(lampX, i) * 16 - (10, 10)`; the app drains the
                        // position into `Utils.PoofOfSmoke` + `SendData(106)`.
                        self.logic_poofs.push((
                            lamp_x as f32 * 16.0 - 10.0,
                            i as f32 * 16.0 - 10.0,
                        ));
                    }
                    break;
                }
            }
            // `if (tile.type != 419) break;` (`:828-831`): the walk descends
            // past lamps only.
            if world.tile(lamp_x, i).map(|t| t.kind) != Some(419) {
                break;
            }
        }
    }

    fn trip_wire_color(
        &mut self,
        world: &mut World,
        left: i32,
        top: i32,
        width: i32,
        height: i32,
        color: WireColor,
        hook: &mut dyn FnMut(&mut Wiring, ((f32, f32), (f32, f32), bool)),
    ) {
        // `if (Main.netMode == 1) { return; }` (`Wiring.cs:527-530`) — the
        // outer `trip_wire` already refuses a client; this keeps the helper
        // itself guarded too.
        if self.net_mode == 1 {
            return;
        }
        // The per-pass resets: the teleport pads (`:554-557`, unconditional);
        // the pump queues reset only for a pass that has wires
        // (`:559-563` `if (_wireList.Count > 0) { _numInPump = 0; _numOutPump = 0; … }`).
        self.teleport = [(-1.0, -1.0); 2];
        if !world.wires.any_in_rect(left, top, width, height, color) {
            return;
        }
        self.in_pumps.clear();
        self.out_pumps.clear();
        let seeds: Vec<(i32, i32)> = (left..left + width)
            .flat_map(|i| (top..top + height).map(move |j| (i, j)))
            .filter(|&(i, j)| world.wires.get(i, j, color))
            .collect();
        self.hit_wire(world, seeds, color, hook);
        // `if (_numInPump > 0 && _numOutPump > 0) XferWater();` (`:560-563`).
        if !self.in_pumps.is_empty() && !self.out_pumps.is_empty() {
            self.xfer_water(world);
        }
    }

    /// `Wiring.HitWire` (`Wiring.cs:837-995`): the flood fill. Every seed is
    /// skipped-and-processed, then the 4-neighbourhood walks while the target
    /// tile carries the running colour; `_toProcess` counts converging paths
    /// and silences re-entries.
    fn hit_wire(
        &mut self,
        world: &mut World,
        seeds: Vec<(i32, i32)>,
        color: WireColor,
        hook: &mut dyn FnMut(&mut Wiring, ((f32, f32), (f32, f32), bool)),
    ) {
        // W4-f11 census (fold-133): the C# clears ONLY `_wireDirectionList`
        // at entry (`Wiring.cs:839`) — `_wireSkip`/`_toProcess` are cleared
        // at the EXIT (`:977-978`), not the entry. On every standalone path
        // the maps are already empty here (the previous pass exited clean),
        // so the port's old entry clears were redundant; removing them makes
        // the entry verbatim. (The C#'s nested gate-trip inside
        // `LogicGatePass` shares the static maps and wipes the outer
        // flood's state on its own exit — a re-entrancy quirk the port's
        // per-call structure does not reproduce; recorded in ANALYSIS.)
        let mut next: VecDeque<((i32, i32), u8)> = seeds.iter().map(|&p| (p, 0)).collect();
        for &(x, y) in &seeds {
            self.skip.insert((x, y));
            self.to_process.insert((x, y), TO_PROCESS_COUNT);
        }
        // `Wiring._currentWireColor = wireType` (`Wiring.cs:848`) — the
        // tile-429 WireBulb arm reads it (`:1586-1624`).
        self.current_color = color as u8;
        // `HitWire` pops from the front (`DoubleStack.PopFront`) — BFS.
        while let Some(((x, y), dir)) = next.pop_front() {
            if !self.skip.contains(&(x, y)) {
                self.hit_wire_single_hook(world, x, y, hook);
            }
            for (j, (dx, dy)) in [(0, (0, 1)), (1, (0, -1)), (2, (1, 0)), (3, (-1, 0))] {
                let nx = x + dx;
                let ny = y + dy;
                if nx < 2 || nx >= world.width - 2 || ny < 2 || ny >= world.height - 2 {
                    continue;
                }
                // `Tile tile = Main.tile[num2, num3]` — the NEIGHBOUR; `Tile
                // tile2 = Main.tile[x, y]` — the CURRENT cell (`:890-899`).
                let Some(neighbor) = world.tile(nx, ny) else {
                    continue;
                };
                let Some(cur) = world.tile(x, y) else {
                    continue;
                };
                // `byte b = 3; if (tile.type == 424 || tile.type == 445) b = 0;`
                // (`:900-902`) — the count comes from the NEIGHBOUR's kind: a
                // wire pipe/pixel box neighbour gets no `_toProcess` entry, so
                // it can re-enter this flood freely (research-23 D1 — the port
                // used to test the current cell here).
                let b: u8 = if neighbor.kind == 424 || neighbor.kind == 445 { 0 } else { 3 };
                // `tile2.type == 424`: the wire pipe filters the propagation
                // direction by `frameX / 18` — 0 straight, 1 cross, 2 corner
                // (`Wiring.cs:905-928`); `j` is the neighbour step, `dir` the
                // direction the CURRENT cell was entered from.
                if cur.kind == 424 {
                    match cur.frame_x / 18 {
                        0 => {
                            if j != dir {
                                continue;
                            }
                        }
                        1 => {
                            let ok = (dir == 0 && j == 3)
                                || (dir == 3 && j == 0)
                                || (dir == 1 && j == 2)
                                || (dir == 2 && j == 1);
                            if !ok {
                                continue;
                            }
                        }
                        2 => {
                            let ok = (dir == 0 && j == 2)
                                || (dir == 2 && j == 0)
                                || (dir == 1 && j == 3)
                                || (dir == 3 && j == 1);
                            if !ok {
                                continue;
                            }
                        }
                        _ => {}
                    }
                }
                // `tile2.type == 445`: only the straight step passes, and the
                // step direction is recorded in `_PixelBoxTriggers` (`:929-
                // 943`) — 2 for a vertical step, 1 for a horizontal one; the
                // pass fires when both directions marked the cell.
                if cur.kind == 445 {
                    if j != dir {
                        continue;
                    }
                    let bit: u8 = if j == 0 || j == 1 { 2 } else { 1 };
                    *self.pixel_box_triggers.entry((x, y)).or_insert(0) |= bit;
                }
                if !world.wires.get(nx, ny, color) {
                    continue;
                }
                let point = (nx, ny);
                if let Some(count) = self.to_process.get_mut(&point) {
                    *count -= 1;
                    if *count == 0 {
                        self.to_process.remove(&point);
                    }
                    continue;
                }
                next.push_back((point, dx_y_to_dir(dx, dy)));
                // `if (b > 0) _toProcess.Add(point2, b)` (`:971-974`).
                if b > 0 {
                    // W4-f11 census (fold-133): the C# `Dictionary.Add` would
                    // throw on a duplicate key, but the key is provably absent
                    // here: an entry exists ⇔ the `TryGetValue` arm above ran
                    // and `continue`d (no enqueue), and it is removed exactly
                    // when the count hits zero — after which this fresh
                    // enqueue re-Adds it. `insert` is the same write. Only
                    // the `b == 0` junction neighbours (424/445) enqueue
                    // without an entry and may re-enter freely.
                    self.to_process.insert(point, i32::from(b));
                }
            }
        }
        self.skip.clear();
        self.to_process.clear();
    }

    /// `Wiring.HitWireSingle` (`Wiring.cs:996+`), the ported device subset:
    /// the actuator toggle, the tile-144 timer re-trigger, the 421/422 lamp
    /// state swap. The other devices' effects are M7-WIRE-2 passthroughs.
    fn hit_wire_single(&mut self, world: &mut World, i: i32, j: i32) {
        self.hit_wire_single_hook(
            world,
            i,
            j,
            &mut |w: &mut Wiring, ev| w.teleport_events.push(ev),
        );
    }

    fn hit_wire_single_hook(
        &mut self,
        world: &mut World,
        i: i32,
        j: i32,
        hook: &mut dyn FnMut(&mut Wiring, ((f32, f32), (f32, f32), bool)),
    ) {
        let Some(tile) = world.tile(i, j) else {
            return;
        };
        // Copy the tile state upfront — the device arms below mutate the
        // world through `world`. The FRAMES are the exception: C# keeps a
        // live `Tile` reference and reads `frameX`/`frameY` after
        // `ActuateForced` has re-framed the cell (`Wiring.cs:1001-1002`,
        // `:2136`), so they are re-read below, post-actuation.
        let kind = tile.kind;
        let wall = tile.wall;
        let actuator = tile.flags & FLAG_ACTUATOR != 0;
        let half_brick = tile.half_brick();
        // `doSkipWires = true` (`Wiring.cs:1000`) is a Toggle*-helper argument,
        // NOT a blanket skip: the C# only skips the cells each device arm
        // names (`Wiring.SkipWire`) — a cell whose counter was exhausted can
        // re-enter `HitWireSingle` later in the same flood (`Wiring.cs:956-
        // 968`; research-23 D2 — the port used to skip the cell here for
        // every arm).
        if actuator {
            self.actuate_forced(world, i, j);
        }
        if !world.tile_active(i, j) {
            return;
        }
        // The live frames after `ActuateForced` (F3) — the C# arms decode
        // these, not the pre-actuation snapshot.
        let tile_frame_x = world.tile_frame_x(i, j) as i16;
        let tile_frame_y = world.tile_frame_y(i, j) as i16;
        let anchor_frame_x = i32::from(tile_frame_x / 18);
        let anchor_frame_y = i32::from(tile_frame_y / 18);
        match kind {
            // The timer re-arms through HitSwitch (`:1012-1016`), then the
            // `SquareTileFrame` wake (`:1014`) — the port's object-cascade
            // slice, drops queued like the actuation cascade's.
            144 => {
                self.hit_switch_hook(world, i, j, hook);
                let drops = crate::edit::square_tile_frame_default(world, i, j, self.rand_mut());
                self.push_actuation_drops(drops);
                // `Wiring.cs:1015`: `NetMessage.SendTileSquare(-1, i, j)`.
                if self.net_mode != 0 {
                    self.tile_square_echoes.push((i, j, 1, 1));
                }
            }
            // The wire lamp: the lit/unlit tile pair swaps types (`:1017-
            // 1032`) — only when NOT actuated (`if (!tile.actuator())`),
            // then the `SquareTileFrame` wake.
            421 | 422 if !actuator => {
                world.swap_tile_kind(i, j, if kind == 421 { 422 } else { 421 });
                let drops = crate::edit::square_tile_frame_default(world, i, j, self.rand_mut());
                self.push_actuation_drops(drops);
                // `Wiring.cs:1022`/`:1030`: `NetMessage.SendTileSquare(-1, i, j)`.
                if self.net_mode != 0 {
                    self.tile_square_echoes.push((i, j, 1, 1));
                }
            }
            // The logic lamp (419): `case 419` verbatim (`Wiring.cs:1053-1070`)
            // — `num50 = 18; if (frameX >= 18) num50 = -18; if (frameX == 36)
            // num50 = 0; frameX += num50;` — then the gate below is poked.
            419 => {
                let frame_x = world.tile_frame_x(i, j);
                let mut num50 = 18i32;
                if frame_x >= num50 {
                    num50 = -num50;
                }
                if frame_x == 36 {
                    num50 = 0;
                }
                self.skip.insert((i, j)); // `Wiring.SkipWire(i, j)` (`:1064`)
                world.set_tile_frame_x(i, j, frame_x + num50);
                // `Wiring.cs:1066` — the frame change re-frames the lamp/gate
                // stack (E5-4; the 144/421/422 arms above do the same).
                let drops = crate::edit::square_tile_frame_default(world, i, j, self.rand_mut());
                self.push_actuation_drops(drops);
                // `Wiring.cs:1067`: `NetMessage.SendTileSquare(-1, i, j)`.
                if self.net_mode != 0 {
                    self.tile_square_echoes.push((i, j, 1, 1));
                }
                self.lamps_to_check.push_back((i, j));
            }
            // The statue (105): the style parse + the CheckMech cooldown + the
            // spawn request (`Wiring.cs:2199-2554`).
            105 => self.statue_trigger(world, i, j),
            // The mushroom statue (349): the ±216 frame flip over the 2×3 body
            // (`Wiring.cs:2555-2583`).
            349 => self.mushroom_statue_flip(world, i, j, tile_frame_x, tile_frame_y),
            // The boulder statue (531): `CheckMech(900)` + the projectile-99
            // request (`Wiring.cs:2068-2087`).
            531 => self.boulder_statue(i, j, tile_frame_x, tile_frame_y),
            // The trap family (tile 137, `Wiring.cs:1764-2056`): the frame
            // variants are the six traps — dart/superdart/flame/spear/
            // boulder/spiky, plus the wall-mounted negatives.
            137 => self.trap_emit(i, j, tile_frame_x, tile_frame_y),
            // The teleporter pad (235): the wall-87 temple guard, then the
            // pad registration — the first hit fills `_teleport[0]`, a hit at
            // a different position fills `_teleport[1]` (`Wiring.cs:1551-
            // 1577`; the halfBrick adds 0.5 to the anchor y).
            235 => {
                // `tile.wall == 87 && j > worldSurface && !downedPlantBoss`
                // (`:1554-1557`): the Lihzahrd wall guard — the Plantera flag
                // lives on `World` (save.rs:461/:533).
                if wall == 87
                    && j as f64 > world.world_surface
                    && !world.downed_plant_boss
                {
                    return;
                }
                let anchor_x = i - anchor_frame_x;
                if (self.teleport[0].0 as i32) == -1 {
                    self.teleport[0] = (anchor_x as f32, j as f32);
                    if half_brick {
                        self.teleport[0].1 += 0.5;
                    }
                } else if self.teleport[0].0 as i32 != anchor_x
                    || self.teleport[0].1 != j as f32
                {
                    self.teleport[1] = (anchor_x as f32, j as f32);
                    if half_brick {
                        self.teleport[1].1 += 0.5;
                    }
                }
            }
            // The liquid pumps: the input (142) and the output (143) — the
            // 2×2 anchor is SkipWire'd and its four tiles register into the
            // per-pass queues, capped at 19 entries (`Wiring.cs:2117-2198`).
            142 | 143 => {
                let num117 = j - anchor_frame_y;
                let mut num118 = anchor_frame_x;
                if num118 > 1 {
                    num118 -= 2;
                }
                let num118 = i - num118;
                for corner in [
                    (num118, num117 + 1),
                    (num118 + 1, num117 + 1),
                    (num118, num117),
                    (num118 + 1, num117),
                ] {
                    self.skip.insert(corner);
                }
                let queue = if kind == 142 {
                    &mut self.in_pumps
                } else {
                    &mut self.out_pumps
                };
                for corner in [
                    (num118, num117 + 1),
                    (num118 + 1, num117 + 1),
                    (num118, num117),
                    (num118 + 1, num117),
                ] {
                    if queue.len() >= 19 {
                        break;
                    }
                    queue.push(corner);
                }
            }
            // The dials (356 sundial / 663 moondial, `Wiring.cs:1137-1175`):
            // the 2×3 SkipWire plus the gated Sundialing/Moondialing.
            356 | 663 => self.wire_dial(world, kind == 356, i, j, tile_frame_x, tile_frame_y),
            // The cannon (209, `Wiring.cs:1237-1343`): the aim/carousel frame
            // animations, the style table and the `ShootFromCannon` request.
            209 => self.cannon_fire(world, i, j, tile_frame_x, tile_frame_y),
            // The snowball cannon (212, `Wiring.cs:1345-1420`).
            212 => self.snowball_fire(world, i, j, tile_frame_x, tile_frame_y),
            // The firework (216, `:1489-1494`): the string rocket launches and
            // both tiles deactivate.
            216 => self.launch_rocket(world, i, j),
            // The toilets (497, and the sign frames 15 with `frameY / 40` 1 or
            // 20, `:1495-1506`).
            497 => self.toilet_flush(i, j, tile_frame_y),
            15 if tile_frame_y / 40 == 1 || tile_frame_y / 40 == 20 => {
                self.toilet_flush(i, j, tile_frame_y)
            }
            // The fireworks box (335, `:1511-1523`) and fountain (338, `:1525-1550`).
            335 => self.launch_rocket_small(world, i, j, tile_frame_x, tile_frame_y),
            338 => self.firework_fountain(i, j, tile_frame_x, tile_frame_y),
            // The volcano traps (593/594, `:1693-1738`): the frame flip the wire
            // hit toggles; the C#'s temporary animation has no port target.
            593 => self.volcano_flip(world, i, j, false),
            594 => self.volcano_flip(world, i, j, true),
            // The explosives (141, `:2109-2113`), the land mine (210, `:2114-2116`)
            // and the geyser (443, `:2057-2059`).
            141 => self.explosives(world, i, j),
            210 => self.explode_mine(world, i, j),
            443 => self.geyser_trap(world, i, j),
            // ---- W4-e20: the three D8-residual arms whose supporting systems
            // ---- have since landed (the switch-track table, the chest store +
            // ---- item sorting, the ExtractinatorHelper roll tables). The
            // ---- engine runs the CheckMech gate and emits the request; the
            // ---- app resolves the anchor, the chest gates and the effect.
            // The switch track (314, `:1744-1748`): `CheckMech(5)` then the
            // `Minecart.FlipSwitchTrack` request (`Minecart.cs:1296-1319`).
            314 => {
                if self.check_mech(i, j, 5) {
                    let seq = self.next_emit_seq();
                    self.switch_track_flips.push((seq, i, j));
                }
            }
            // The hopper (21/467, `:2060-2063` → `Wiring.Hopper` `:2718-2759`):
            // the request carries the hit cell + kind; the app resolves the 2×2
            // anchor, `CheckMech(60)`, the locked/in-use gates and the fill.
            21 | 467 => {
                let seq = self.next_emit_seq();
                self.hopper_requests.push((seq, i, j, kind));
            }
            // The extractinator (219/642, `:2064-2067` → `Wiring.Extractinator`
            // `:2633-2664`): the request carries the hit cell + kind; the app
            // resolves the 3×3 anchor, `CheckMech(60)`, the chest gates + roll.
            219 | 642 => {
                let seq = self.next_emit_seq();
                self.extractinator_requests.push((seq, i, j, kind));
            }
            // ---- S1-L-6: the arms below close research-23 D8's missing set
            // ---- (the tile-mechanical half).
            // The type-pair swap 255..268 (`:1033-1050`): the two halves
            // (e.g. the pressure-plate colours) toggle ±7, then the wake.
            k if (255..=268).contains(&k) => {
                if !actuator {
                    let next = if k >= 262 { k - 7 } else { k + 7 };
                    world.swap_tile_kind(i, j, next);
                    // W4-g83: the wake's framing dispatch rides the wiring
                    // stream (the active genRand of the wiring tick); its
                    // object drops queue like the 144/421/422 arms' (c3177).
                    let drops =
                        crate::edit::square_tile_frame_default(world, i, j, self.rand_mut());
                    self.push_actuation_drops(drops);
                    // `Wiring.cs:1047`: `NetMessage.SendTileSquare(-1, i, j)`.
                    if self.net_mode != 0 {
                        self.tile_square_echoes.push((i, j, 1, 1));
                    }
                }
                // `return;` — outside the `!actuator` guard (`:1047`).
            }
            // The stone slab / sand stone slab big frame shift (406,
            // `:1075-1093`): the 3×3 anchor from `frameX/Y % 54 / 18`; the
            // shift is +54 or −108 (the 3-frame sprite's wrap), SkipWire 3×3.
            406 => {
                let num18 = (tile_frame_x % 54 / 18) as i32;
                let num19 = (tile_frame_y % 54 / 18) as i32;
                let (num20, num21) = (i - num18, j - num19);
                // `int num22 = 54; if (Main.tile[num20, num21].frameY >= 108)
                // num22 = -108;` (`:1083-1086`).
                let num22: i32 = if world.tile_frame_y(num20, num21) >= 108 {
                    -108
                } else {
                    54
                };
                for x in num20..num20 + 3 {
                    for y in num21..num21 + 3 {
                        self.skip.insert((x, y)); // `Wiring.SkipWire` (`:1090`)
                        let f = world.tile_frame_y(x, y);
                        world.set_tile_frame_y(x, y, f + num22);
                    }
                }
                // `Wiring.cs:1090`: `NetMessage.SendTileSquare(-1, num20 + 1,
                // num21 + 1, 3)` — centered size 3 resolves to (num20, num21, 3, 3).
                if self.net_mode != 0 {
                    self.tile_square_echoes.push((num20, num21, 3, 3));
                }
            }
            // The crystal block / glass platform family shift (452,
            // `:1095-1117`): the 3×3 anchor, the frameX ±54 by the anchor's
            // own frameX, SkipWire 3×3.
            452 => {
                let num11 = (tile_frame_x % 54 / 18) as i32;
                let num12 = (tile_frame_y % 54 / 18) as i32;
                let (num13, num14) = (i - num11, j - num12);
                let num15: i32 = if world.tile_frame_x(num13, num14) >= 54 {
                    -54
                } else {
                    54
                };
                for x in num13..num13 + 3 {
                    for y in num14..num14 + 3 {
                        self.skip.insert((x, y)); // `Wiring.SkipWire` (`:1112`)
                        let f = world.tile_frame_x(x, y);
                        world.set_tile_frame_x(x, y, f + num15);
                    }
                }
                // `Wiring.cs:1112`: `NetMessage.SendTileSquare(-1, num13 + 1,
                // num14 + 1, 3)` — centered size 3 resolves to (num13, num14, 3, 3).
                if self.net_mode != 0 {
                    self.tile_square_echoes.push((num13, num14, 3, 3));
                }
            }
            // The detonator block shift (411, `:1119-1136`): the 2×2 anchor,
            // the frameX ±36 by the anchor's frameX, SkipWire 2×2.
            411 => {
                let num43 = (tile_frame_x % 36 / 18) as i32;
                let num44 = (tile_frame_y % 36 / 18) as i32;
                let (num45, num46) = (i - num43, j - num44);
                let num47: i32 = if world.tile_frame_x(num45, num46) >= 36 {
                    -36
                } else {
                    36
                };
                for x in num45..num45 + 2 {
                    for y in num46..num46 + 2 {
                        self.skip.insert((x, y)); // `Wiring.SkipWire` (`:1131`)
                        let f = world.tile_frame_x(x, y);
                        world.set_tile_frame_x(x, y, f + num47);
                    }
                }
                // `Wiring.cs:1134`: `NetMessage.SendTileSquare(-1, num45, num46, 2, 2)`.
                if self.net_mode != 0 {
                    self.tile_square_echoes.push((num45, num46, 2, 2));
                }
            }
            // ---- W4-c42 batch 1: the missing tile-mechanical arms, in C#
            // ---- evaluation order (the claim doc's census). The C# runs
            // ---- them as `if (type == …) { … return; }` blocks between the
            // ---- switch tables; the port's single match keeps the order.
            // The campfire family (`TileID.Sets.Campfires` = {215},
            // `ID/TileID.cs:407`; `Wiring.cs:1421-1425` → `ToggleCampFire`
            // `:3083-3125`): the 3×2 anchor from `frameX % 54 / 18` /
            // `frameY % 36 / 18`, the active+same-kind validation, then the
            // frameY ±36 keyed on the anchor's `frameY >= 36`.
            215 => self.toggle_camp_fire(world, i, j),
            // The active stone block (130 → 131, `Wiring.cs:1423-1432`):
            // the above-cell gate — `Main.tile[i, j-1] != null &&
            // (!above.active() || !PreventsActuationUnder[above.type]) &&
            // CanKillTile(i, j)` — then the swap + the SquareTileFrame wake.
            130 => {
                let above_ok = match world.tile(i, j - 1) {
                    Some(above) => {
                        !above.active() || !PREVENTS_ACTUATION_UNDER.contains(&above.kind)
                    }
                    None => false, // the C# null-tile conjunct (`:1425`)
                };
                // `WorldGen.CanKillTile(i, j)` — the same anchored-tile
                // slice `DeActive` reads (`Self::can_kill_tile`); for a 130
                // cell the chest-inventory cases never apply (they test the
                // tile's OWN kind 21/467/88), so the slice is complete here.
                if above_ok && self.can_kill_tile(world, i, j) {
                    world.swap_tile_kind(i, j, 131);
                    let drops = crate::edit::square_tile_frame_default(world, i, j, self.rand_mut());
                    self.push_actuation_drops(drops);
                    // `Wiring.cs:1432`: `NetMessage.SendTileSquare(-1, i, j)`.
                    if self.net_mode != 0 {
                        self.tile_square_echoes.push((i, j, 1, 1));
                    }
                }
            }
            // The inactive stone block (131 → 130, `Wiring.cs:1433-1439`):
            // the unconditional swap + wake.
            131 => {
                world.swap_tile_kind(i, j, 130);
                let drops = crate::edit::square_tile_frame_default(world, i, j, self.rand_mut());
                self.push_actuation_drops(drops);
                // `Wiring.cs:1440`: `NetMessage.SendTileSquare(-1, i, j)`.
                if self.net_mode != 0 {
                    self.tile_square_echoes.push((i, j, 1, 1));
                }
            }
            // The trapdoor pair (386 closed / 387 open, `Wiring.cs:1440-
            // 1453`): `ShiftTrapdoor(playerAbove: true)` first, then
            // `playerAbove: false` on refusal (`:1443-1446`) — the second
            // attempt sees the first's validate-kills, exactly as the C#.
            // The entity half of `Collision.EmptyTile` rides the stamped
            // boxes (the §8.1 closure — the app snapshots the live
            // player/NPC rectangles before the trip); the kill guard rides
            // the flood's own `CanKillTile` slice (the DeActive keep-one).
            386 | 387 => {
                let mut drops = Vec::new();
                let mut cell_kills = Vec::new();
                let mut skips = Vec::new();
                let mut cues = Vec::new();
                let boxes = self.entity_boxes.clone();
                let blocked = |x: i32, y: i32| Self::boxes_blocked(&boxes, x, y);
                let can_kill = |w: &World, x: i32, y: i32| {
                    crate::edit::can_kill_tile(w, x, y, |_, _| false)
                };
                // `only_close_or_open: -1` — the C# default (both directions).
                let ok = crate::edit::shift_trapdoor_wired(
                    world,
                    i,
                    j,
                    true,
                    -1,
                    &blocked,
                    &can_kill,
                    &mut drops,
                    &mut cell_kills,
                    if self.running { Some(&mut skips) } else { None },
                    &mut cues,
                    &mut self.rand,
                );
                // `bool value = type == 387` (`:1442`) — the ORIGINAL kind;
                // `num66 = ShiftTrapdoor(above: true).ToInt()` (`:1443`),
                // then `-ShiftTrapdoor(above: false).ToInt()` on refusal
                // (`:1446`): +1 above-success, −1 below-success, 0 both-fail.
                let mut num66 = i32::from(ok);
                if num66 == 0 {
                    let ok2 = crate::edit::shift_trapdoor_wired(
                        world,
                        i,
                        j,
                        false,
                        -1,
                        &blocked,
                        &can_kill,
                        &mut drops,
                        &mut cell_kills,
                        if self.running { Some(&mut skips) } else { None },
                        &mut cues,
                        &mut self.rand,
                    );
                    num66 = -i32::from(ok2);
                }
                // `SendData(19, …, 3 - value.ToInt(), i, j, num66)`
                // (`:1448-1451`) — success-only, the §8.2 echo queue.
                if num66 != 0 {
                    let value = i32::from(kind == 387);
                    self.door_echoes.push((3 - value, i, j, num66));
                }
                self.push_actuation_drops(drops);
                self.actuation_cell_kills.extend(cell_kills);
                for cell in skips {
                    self.skip.insert(cell);
                }
                for (open, px, py) in cues {
                    self.sound_cues.push(SoundCue::Door(open, px, py));
                }
            }
            // The tall-gate pair (388 closed / 389 open, `Wiring.cs:1454-
            // 1460`): `ShiftTallGate(i, j, type == 389)` — the result is
            // ignored (the C# sends `19` unconditionally). The entity half
            // rides the stamped boxes (the §8.1 closure).
            388 | 389 => {
                let mut drops = Vec::new();
                let mut skips = Vec::new();
                let mut cues = Vec::new();
                let boxes = self.entity_boxes.clone();
                let blocked = |x: i32, y: i32| Self::boxes_blocked(&boxes, x, y);
                crate::edit::shift_tall_gate_wired(
                    world,
                    i,
                    j,
                    kind == 389,
                    false,
                    &blocked,
                    &mut drops,
                    if self.running { Some(&mut skips) } else { None },
                    &mut cues,
                    &mut self.rand,
                );
                // `SendData(19, …, 4 + flag4.ToInt(), i, j)` (`:1458`) —
                // UNCONDITIONAL (the shift result is ignored), flag4 =
                // the original kind was the open gate (389).
                self.door_echoes.push((4 + i32::from(kind == 389), i, j, 0));
                self.push_actuation_drops(drops);
                for cell in skips {
                    self.skip.insert(cell);
                }
                for (open, px, py) in cues {
                    self.sound_cues.push(SoundCue::Door(open, px, py));
                }
            }
            // The open door (11 → `WorldGen.CloseDoor(i, j, forced: true)`,
            // `Wiring.cs:1464-1471`): the forced close skips the entity
            // occupancy gate (`WorldGen.cs:31858-31867`); the hinge column's
            // SkipWire ×3 (`:31895-31899`, `Wiring.running`-gated) joins the
            // flood's skip set through the f11 §1 Option seam (the gate
            // lives at the call site). The `PlaySound(9)` cue (`:31908`)
            // queues on success; the `SendData(19, …, 1, i, j)` echo
            // (`:1468`) joins the §8.2 queue on the same success gate.
            11 => {
                let mut drops = Vec::new();
                let mut skips = Vec::new();
                // `forced: true` skips the entity gate entirely, so the
                // closure is never consulted (the always-free stand-in).
                let closed = crate::edit::close_door(
                    world,
                    i,
                    j,
                    true,
                    &|_, _| false,
                    &mut drops,
                    if self.running { Some(&mut skips) } else { None },
                    self.rand_mut(),
                );
                // `WorldGen.cs:32178-32181`: `ValidateTileSquareIsActiveAndOfType`
                // runs its `KillTile` loop (`:38319-38338`) and the drops spawn
                // even when the `false` return refuses the close — queue them
                // outside the success gate (like arm 10).
                self.push_actuation_drops(drops);
                if closed {
                    for cell in skips {
                        self.skip.insert(cell);
                    }
                    self.sound_cues.push(SoundCue::Door(false, i * 16, j * 16));
                    self.door_echoes.push((1, i, j, 0)); // `:1468`
                }
            }
            // The closed door (10, `Wiring.cs:1472-1491`): one
            // `Main.rand.Next(2)` roll picks the direction (+1 / −1), the
            // first `OpenDoor` attempt, then the opposite direction on
            // refusal (`:1479-1489`) — the retry is UNCONDITIONAL (no
            // kind-10 re-check; the player path's re-check is its own
            // shape). The roll joins the wiring stand-in stream (the
            // `Main.rand` at the `HitWireSingle` site, S1-L-6c). The
            // opened block's SkipWire ×6 (`WorldGen.cs:37717-37725`) joins
            // the skip set; the `PlaySound(8)` cue (`:37732`) queues on
            // success at the CLICKED cell.
            10 => {
                let mut num67 = 1;
                if self.rand_next(2) == 0 {
                    num67 = -1;
                }
                let mut drops = Vec::new();
                let mut skips = Vec::new();
                // The f11 §1 Option seam: `Some` only while the flood runs.
                let opened = crate::edit::open_door(
                    world,
                    i,
                    j,
                    num67,
                    &mut drops,
                    if self.running { Some(&mut skips) } else { None },
                    self.rand_mut(),
                );
                // The retry is unconditional (`:1479-1484`) — the first
                // attempt's validate-kills may have cleared the cell. The
                // C# echoes the direction of the attempt that SUCCEEDED
                // (`num67` at `:1488`, `-num67` at `:1483`) — the §8.2
                // queue carries it as `number4`.
                let dir = if opened {
                    Some(num67)
                } else if crate::edit::open_door(
                    world,
                    i,
                    j,
                    -num67,
                    &mut drops,
                    if self.running { Some(&mut skips) } else { None },
                    self.rand_mut(),
                ) {
                    Some(-num67)
                } else {
                    None
                };
                self.push_actuation_drops(drops);
                if let Some(dir) = dir {
                    for cell in skips {
                        self.skip.insert(cell);
                    }
                    self.sound_cues.push(SoundCue::Door(true, i * 16, j * 16));
                    self.door_echoes.push((0, i, j, dir)); // `:1483`/`:1488`
                }
            }
            // The announcement box (425, `Wiring.cs:1177-1233`): the 2×2
            // SkipWire, then the disabled guard, then the sign text through
            // `Main.NewTextMultiline` — the app prints the drained texts
            // (`announcement_events`). The MP branches are not ported.
            425 => {
                let num5 = (tile_frame_x % 36 / 18) as i32;
                let num6 = (tile_frame_y % 36 / 18) as i32;
                let (num7, num8) = (i - num5, j - num6);
                for x in num7..num7 + 2 {
                    for y in num8..num8 + 2 {
                        self.skip.insert((x, y)); // `Wiring.SkipWire` (`:1184-1189`)
                    }
                }
                if world.announcement_box_disabled {
                    return; // `:1190-1192`
                }
                // `Sign.ReadSign(num7, num8, CreateIfMissing: false)` (`:1195`):
                // the anchor IS the record's origin — `ReadSign` at an origin
                // cell decodes to itself (`Sign.cs:26-29`, frameX/18 % 2 = 0,
                // frameY/18 = 0 there) and scans for the EXACT (x, y) match
                // (`:36-43`), then the `!Main.tileSign[type]` kill arm (`:30-34`)
                // nulls a record whose origin tile is no longer a sign kind.
                // The W4-f22 retire census replaces the earlier 2x2-box scan:
                // a record at a NON-origin cell of the box is not ReadSign's
                // answer (and a stale record on a non-sign origin dies).
                // `Sign.ReadSign` tests only `Main.tileSign[type]` (`Sign.cs:30`):
                // no `active()` test (an inactive-but-sign cell still reads).
                let origin_live = world
                    .tile(num7, num8)
                    .is_some_and(|t| matches!(t.kind, 55 | 85 | 425 | 573));
                if !origin_live {
                    // `Sign.KillSign` (`Sign.cs:13-22`, `:32`) nulls the slot in place.
                    crate::wld::sections::signs::kill_at(&mut world.signs, num7, num8);
                    return; // ReadSign -1 (`:1196`)
                }
                let slot = crate::wld::sections::signs::find_slot(&world.signs, num7, num8);
                let sign = slot
                    .and_then(|i| crate::wld::sections::signs::get(&world.signs, i))
                    .map(|s| s.text.clone());
                let Some(text) = sign else {
                    return;
                };
                if text.trim().is_empty() {
                    return; // `string.IsNullOrWhiteSpace` (`:1197`)
                }
                // `Main.AnnouncementBoxRange == -1` → announce unconditionally;
                // otherwise only inside the range from the pad centre
                // (`:1202-1233`). The single-player branch only; the app
                // resolves the player-distance gate.
                self.announcement_events.push((num7, num8, text));
            }
            // The torch family (`TileID.Sets.Torches` = {4}, `TileID.cs:405`;
            // `Wiring.cs:1579-1583` → `ToggleTorch` `:2986-3001`): the cell's
            // frameX ±66 (the lit/unlit sheet halves). The C# evaluates the
            // set test after case 235's switch and before case 429's.
            k if crate::tiledata::SET_TORCHES.has(k) => {
                if let Some(rect) = toggle_torch(world, i, j, None) {
                    if self.net_mode != 0 {
                        self.tile_square_echoes.push(rect); // `:2999`
                    }
                }
            }
            // The wire bulb (429, `:1586-1624`): `frameX` steps by the
            // colour's bit — red +18/−18, green +36, blue +72, yellow +144 —
            // the direction flips when that colour's bit is already set.
            429 => {
                let num154 = (tile_frame_x / 18) as i32;
                let flag8 = num154 % 2 >= 1;
                let flag9 = num154 % 4 >= 2;
                let flag10 = num154 % 8 >= 4;
                let flag11 = num154 % 16 >= 8;
                let mut num155: i16 = 0;
                let flag12;
                match self.current_color {
                    1 => {
                        num155 = 18;
                        flag12 = !flag8;
                    }
                    2 => {
                        num155 = 72;
                        flag12 = !flag10;
                    }
                    3 => {
                        num155 = 36;
                        flag12 = !flag9;
                    }
                    4 => {
                        num155 = 144;
                        flag12 = !flag11;
                    }
                    _ => flag12 = false,
                }
                if flag12 {
                    world.set_tile_frame_x(i, j, i32::from(tile_frame_x) + i32::from(num155));
                } else {
                    world.set_tile_frame_x(i, j, i32::from(tile_frame_x) - i32::from(num155));
                }
                // `Wiring.cs:1622`: `NetMessage.SendTileSquare(-1, i, j)`.
                if self.net_mode != 0 {
                    self.tile_square_echoes.push((i, j, 1, 1));
                }
            }
            // The fireplace (405, `:3127-3155`).
            405 => self.toggle_fire_place(world, i, j),
            // The holiday light (149 → `ToggleHolidayLight`, `:2883-2898`).
            149 => self.toggle_holiday_light(world, i, j),
            // The pixel box frame shift (244, `:1628-1655`): the 3×2 anchor,
            // frameX ±54 by the anchor's frameX, SkipWire 3×2.
            244 => {
                let mut num80 = (tile_frame_x / 18) as i32;
                while num80 >= 3 {
                    num80 -= 3;
                }
                let mut num81 = (tile_frame_y / 18) as i32;
                while num81 >= 3 {
                    num81 -= 3;
                }
                let (num82, num83) = (i - num80, j - num81);
                let num84: i32 = if world.tile_frame_x(num82, num83) >= 54 {
                    -54
                } else {
                    54
                };
                for x in num82..num82 + 3 {
                    for y in num83..num83 + 2 {
                        self.skip.insert((x, y)); // `Wiring.SkipWire` (`:1649`)
                        let f = world.tile_frame_x(x, y);
                        world.set_tile_frame_x(x, y, f + num84);
                    }
                }
                // `Wiring.cs:1653`: `NetMessage.SendTileSquare(-1, num83, num84, 3, 2)`.
                if self.net_mode != 0 {
                    self.tile_square_echoes.push((num82, num83, 3, 2));
                }
            }
            // The campfire (565, `:1656-1683`): the 2×2 anchor, frameX ±36,
            // SkipWire 2×2.
            565 => {
                let mut num123 = (tile_frame_x / 18) as i32;
                while num123 >= 2 {
                    num123 -= 2;
                }
                let mut num124 = (tile_frame_y / 18) as i32;
                while num124 >= 2 {
                    num124 -= 2;
                }
                let (num125, num126) = (i - num123, j - num124);
                let num127: i32 = if world.tile_frame_x(num125, num126) >= 36 {
                    -36
                } else {
                    36
                };
                for x in num125..num125 + 2 {
                    for y in num126..num126 + 2 {
                        self.skip.insert((x, y)); // `Wiring.SkipWire` (`:1677`)
                        let f = world.tile_frame_x(x, y);
                        world.set_tile_frame_x(x, y, f + num127);
                    }
                }
                // `Wiring.cs:1681`: `NetMessage.SendTileSquare(-1, num127, num128, 2, 2)`.
                if self.net_mode != 0 {
                    self.tile_square_echoes.push((num125, num126, 2, 2));
                }
            }
            // The hanging lantern (42 → `ToggleHangingLantern`, `:2900-2924`).
            42 => self.toggle_hanging_lantern(world, i, j),
            // The lamp (93 → `ToggleLamp`, `:3018-3044`).
            93 => self.toggle_lamp(world, i, j),
            // The 2×2 light family (95/100/126/173/564 → `Toggle2x2Light`,
            // `:2926-2960`).
            95 | 100 | 126 | 173 | 564 => {
                self.toggle_2x2_light(world, i, j)
            }
            // The chandelier (34 → `ToggleChandelier`, `:3046-3081`).
            34 => self.toggle_chandelier(world, i, j),
            // The candle family (33/49/174/372/646 → `ToggleCandle`,
            // `:3003-3016`).
            33 | 49 | 174 | 372 | 646 => self.toggle_candle(world, i, j),
            // The lamp post (92 → `ToggleLampPost`, `:2962-2984`).
            92 => self.toggle_lamp_post(world, i, j),
            // The music boxes (35/139 → `WorldGen.SwitchMB`, `:51484-51528`).
            35 | 139 => self.switch_mb(world, i, j, tile_frame_x, tile_frame_y),
            // The fountains (207 → `WorldGen.SwitchFountain`, `:51678-51726`).
            207 => self.switch_fountain(world, i, j, tile_frame_x, tile_frame_y),
            // The monoliths (410/480/509/657/658/720/721/725/733 →
            // `WorldGen.SwitchMonolith`, `:51530-51676`).
            410 | 480 | 509 | 657 | 658 | 720 | 721 | 725 | 733 => {
                self.switch_monolith(world, i, j, kind, tile_frame_x, tile_frame_y)
            }
            // The party centre (455 → `BirthdayParty.ToggleManualParty`,
            // `BirthdayParty.cs:145-163`, inline at `Wiring.cs:2106-2108`): the
            // manual flag flips INLINE in the flood so a later `HitWireSingle`
            // cell in the same trip (the style-9 bunny statue at `:2378-2383`)
            // reads the toggled `PartyIsUp` at hit time. The app still owns the
            // `WorldEvents` book and credits the achievement edge from the count.
            455 => {
                self.party_manual = !self.party_manual;
                self.party_toggles = self.party_toggles.saturating_add(1);
            }
            // The grate pair (546 open / 557 closed, `:2620-2629`): the type
            // swap + the `SquareTileFrame` wake — the wake's object-cascade
            // drops queue like the actuation cascade's (`Wiring.cs:2622`/`:2627`).
            546 => {
                world.swap_tile_kind(i, j, 557);
                let drops = crate::edit::square_tile_frame_default(world, i, j, self.rand_mut());
                self.push_actuation_drops(drops);
                // `Wiring.cs:2623`: `NetMessage.SendTileSquare(-1, i, j)`.
                if self.net_mode != 0 {
                    self.tile_square_echoes.push((i, j, 1, 1));
                }
            }
            557 => {
                world.swap_tile_kind(i, j, 546);
                let drops = crate::edit::square_tile_frame_default(world, i, j, self.rand_mut());
                self.push_actuation_drops(drops);
                // `Wiring.cs:2628`: `NetMessage.SendTileSquare(-1, i, j)`.
                if self.net_mode != 0 {
                    self.tile_square_echoes.push((i, j, 1, 1));
                }
            }
            // The weighted pressure-plate's big frame shift (506, `:2586-
            // 2619`): the 2×3 anchor from `frameY / 18 % 3`, the active+same-
            // kind validation over the sprite, then the frameX ±72.
            506 => {
                let num75 = j - i32::from(tile_frame_y / 18 % 3);
                let mut num76 = (tile_frame_x / 18) as i32;
                while num76 >= 2 {
                    num76 -= 2;
                }
                num76 = i - num76;
                // `WorldGen.ValidateTileSquareIsActiveAndOfType(num76, num75,
                // 2, 3, type)` (`:2596`): the shared validator — a mismatch
                // kills every matching cell (full cascade, drops collected).
                let mut drops = Vec::new();
                let valid = crate::edit::validate_tile_square(
                    world, num76, num75, 2, 3, kind, &mut drops, self.rand_mut(),
                );
                self.push_actuation_drops(drops);
                if !valid {
                    return; // `break` out of the case (`:2597-2599`)
                }
                for y in num75..num75 + 3 {
                    for x in num76..num76 + 2 {
                        self.skip.insert((x, y)); // `Wiring.SkipWire` (`:2600-2605`)
                    }
                }
                let num77: i32 = if world.tile_frame_x(num76, num75) >= 72 {
                    -72
                } else {
                    72
                };
                for x in num76..num76 + 2 {
                    for y in num75..num75 + 3 {
                        let f = world.tile_frame_x(x, y);
                        world.set_tile_frame_x(x, y, f + num77);
                    }
                }
                // `Wiring.cs:2616`: `NetMessage.SendTileSquare(-1, num77, num76, 2, 3)`.
                if self.net_mode != 0 {
                    self.tile_square_echoes.push((num76, num75, 2, 3));
                }
            }
            _ => {}
        }
    }

    // ---- The Toggle* wire-path wrappers (research/95 §4 unification):
    // ---- each delegates to the ONE unified light-toggle family below
    // ---- (`forced: None` — the wire site passes null, `Wiring.cs:999`),
    // ---- collecting the family's `doSkipWires` cells into `self.skip`
    // ---- (the wire path's `doSkipWires = true`, `:1000`).

    /// `Wiring.ToggleHolidayLight` (`Wiring.cs:2883-2898`): no SkipWire.
    fn toggle_holiday_light(&mut self, world: &mut World, i: i32, j: i32) {
        if let Some(rect) = toggle_holiday_light(world, i, j, None) {
            if self.net_mode != 0 {
                self.tile_square_echoes.push(rect); // `:2896`
            }
        }
    }

    /// `Wiring.ToggleHangingLantern` (`Wiring.cs:2900-2924`).
    fn toggle_hanging_lantern(&mut self, world: &mut World, i: i32, j: i32) {
        let mut skips = Vec::new();
        if let Some(rect) = toggle_hanging_lantern(world, i, j, None, Some(&mut skips)) {
            if self.net_mode != 0 {
                self.tile_square_echoes.push(rect); // `:2922`
            }
        }
        self.skip.extend(skips);
    }

    /// `Wiring.Toggle2x2Light` (`Wiring.cs:2926-2960`).
    fn toggle_2x2_light(&mut self, world: &mut World, i: i32, j: i32) {
        let mut skips = Vec::new();
        if let Some(rect) = toggle_2x2_light(world, i, j, None, Some(&mut skips)) {
            if self.net_mode != 0 {
                self.tile_square_echoes.push(rect); // `:2958`
            }
        }
        self.skip.extend(skips);
    }

    /// `Wiring.ToggleLampPost` (`Wiring.cs:2962-2984`).
    fn toggle_lamp_post(&mut self, world: &mut World, i: i32, j: i32) {
        let mut skips = Vec::new();
        if let Some(rect) = toggle_lamp_post(world, i, j, None, Some(&mut skips)) {
            if self.net_mode != 0 {
                self.tile_square_echoes.push(rect); // `:2983`
            }
        }
        self.skip.extend(skips);
    }

    /// `Wiring.ToggleCandle` (`Wiring.cs:3003-3016`): no SkipWire.
    fn toggle_candle(&mut self, world: &mut World, i: i32, j: i32) {
        if let Some(rect) = toggle_candle(world, i, j, None) {
            if self.net_mode != 0 {
                self.tile_square_echoes.push(rect); // `:3014`
            }
        }
    }

    /// `Wiring.ToggleLamp` (`Wiring.cs:3018-3044`).
    fn toggle_lamp(&mut self, world: &mut World, i: i32, j: i32) {
        let mut skips = Vec::new();
        if let Some(rect) = toggle_lamp(world, i, j, None, Some(&mut skips)) {
            if self.net_mode != 0 {
                self.tile_square_echoes.push(rect); // `:3042`
            }
        }
        self.skip.extend(skips);
    }

    /// `Wiring.ToggleChandelier` (`Wiring.cs:3046-3081`).
    fn toggle_chandelier(&mut self, world: &mut World, i: i32, j: i32) {
        let mut skips = Vec::new();
        if let Some(rect) = toggle_chandelier(world, i, j, None, Some(&mut skips)) {
            if self.net_mode != 0 {
                self.tile_square_echoes.push(rect); // `:3080`
            }
        }
        self.skip.extend(skips);
    }

    /// `Wiring.ToggleCampFire` (`Wiring.cs:3083-3125`, the caller
    /// `:1421-1425` gated on `TileID.Sets.Campfires`): the validate-kill
    /// drops queue into `actuation_drops` (the port's cascade seam).
    fn toggle_camp_fire(&mut self, world: &mut World, i: i32, j: i32) {
        let mut skips = Vec::new();
        let mut drops = Vec::new();
        let echo = toggle_campfire(world, i, j, None, Some(&mut skips), &mut drops, self.rand_mut());
        if let Some(rect) = echo {
            if self.net_mode != 0 {
                self.tile_square_echoes.push(rect); // `:3124`
            }
        }
        self.skip.extend(skips);
        self.push_actuation_drops(drops);
    }

    /// `Wiring.ToggleFirePlace` (`Wiring.cs:3127-3155`).
    fn toggle_fire_place(&mut self, world: &mut World, i: i32, j: i32) {
        let mut skips = Vec::new();
        if let Some(rect) = toggle_fireplace(world, i, j, None, Some(&mut skips)) {
            if self.net_mode != 0 {
                self.tile_square_echoes.push(rect); // `:3154`
            }
        }
        self.skip.extend(skips);
    }

    /// `WorldGen.SwitchMB` (`WorldGen.cs:51484-51528`): the music box's 2×2
    /// sprite flips its frameX ±36; the `Wiring.running` gate wraps the
    /// `SkipWire` calls (`:51520-51526`). Public for the right-click arm
    /// (`Player.cs:32232` calls it directly, outside any wire run — the
    /// `running` flag is down, so no skips land).
    pub fn switch_mb(&mut self, world: &mut World, i: i32, j: i32, frame_x: i16, frame_y: i16) {
        let mut num3 = i32::from(frame_y / 18);
        while num3 >= 2 {
            num3 -= 2;
        }
        let mut num4 = i32::from(frame_x / 18);
        if num4 >= 2 {
            num4 -= 2;
        }
        let (num, num2) = (i - num4, j - num3);
        for x in num..num + 2 {
            for y in num2..num2 + 2 {
                if world
                    .tile(x, y)
                    .is_some_and(|t| t.active() && (t.kind == 139 || t.kind == 35))
                {
                    let f = world.tile_frame_x(x, y);
                    if f < 36 {
                        world.set_tile_frame_x(x, y, f + 36);
                    } else {
                        world.set_tile_frame_x(x, y, f - 36);
                    }
                }
            }
        }
        if self.running {
            for x in num..num + 2 {
                for y in num2..num2 + 2 {
                    self.skip.insert((x, y));
                }
            }
        }
        // `WorldGen.cs:51527`: `NetMessage.SendTileSquare(-1, num, num2, 2, 2)`.
        if self.net_mode != 0 {
            self.tile_square_echoes.push((num, num2, 2, 2));
        }
    }

    /// `WorldGen.SwitchFountain` (`WorldGen.cs:51678-51726`): the fountain's
    /// 2×4 sprite flips its frameY ±72; the `Wiring.running` gate wraps the
    /// `SkipWire` calls (`:51714-51724`). Public for the right-click arm
    /// (`Player.cs:32269`).
    pub fn switch_fountain(&mut self, world: &mut World, i: i32, j: i32, frame_x: i16, frame_y: i16) {
        let mut num3 = i32::from(frame_x / 18);
        while num3 >= 2 {
            num3 -= 2;
        }
        let mut num4 = i32::from(frame_y / 18);
        if num4 >= 4 {
            num4 -= 4;
        }
        let (num, num2) = (i - num3, j - num4);
        for x in num..num + 2 {
            for y in num2..num2 + 4 {
                if world.tile(x, y).is_some_and(|t| t.active() && t.kind == 207) {
                    let f = world.tile_frame_y(x, y);
                    if f < 72 {
                        world.set_tile_frame_y(x, y, f + 72);
                    } else {
                        world.set_tile_frame_y(x, y, f - 72);
                    }
                }
            }
        }
        if self.running {
            for x in num..num + 2 {
                for y in num2..num2 + 4 {
                    self.skip.insert((x, y));
                }
            }
        }
        // `WorldGen.cs:51725`: `NetMessage.SendTileSquare(-1, num, num2, 2, 4)`.
        if self.net_mode != 0 {
            self.tile_square_echoes.push((num, num2, 2, 4));
        }
    }

    /// `WorldGen.SwitchMonolith` (`WorldGen.cs:51530-51676`): the monolith's
    /// sprite (2×3, 3×3 for the 733 Moon-Lord one) flips its frameY — ±56
    /// for the 410, ±54 for the rest, the 658 wraps by 162; the
    /// `Wiring.running` gate wraps the `SkipWire` calls (`:51665-51674`).
    /// Public for the right-click arm (`Player.cs:32276`).
    pub fn switch_monolith(
        &mut self,
        world: &mut World,
        i: i32,
        j: i32,
        kind: u16,
        frame_x: i16,
        frame_y: i16,
    ) {
        let mut num = 2i32;
        let num2 = 3i32;
        if kind == 733 {
            num = 3;
        }
        let mut num5 = i32::from(frame_x / 18);
        while num5 >= num {
            num5 -= num;
        }
        let mut num6 = i32::from(frame_y / 18);
        while num6 >= num2 {
            num6 -= num2;
        }
        let (num3, num4) = (i - num5, j - num6);
        for x in num3..num3 + num {
            for y in num4..num4 + num2 {
                let Some(t) = world.tile(x, y) else {
                    continue;
                };
                if !t.active() {
                    continue;
                }
                // The C# flips ONLY the nine monolith kinds (`:51564-51662`):
                // 410 ±56, the 480/509/657/720/721/725/733 row ±54, 658's
                // +54-wrap-162. A non-monolith cell inside the rect is left
                // untouched (there is no final `else` in the C# chain).
                let f = world.tile_frame_y(x, y);
                match t.kind {
                    410 => {
                        world.set_tile_frame_y(x, y, if f < 56 { f + 56 } else { f - 56 });
                    }
                    480 | 509 | 657 | 720 | 721 | 725 | 733 => {
                        world.set_tile_frame_y(x, y, if f < 54 { f + 54 } else { f - 54 });
                    }
                    658 => {
                        // `frameY += 54; if (frameY >= 162) frameY -= 162;`
                        // (`:51608-51618`).
                        let f = f + 54;
                        world.set_tile_frame_y(x, y, if f >= 162 { f - 162 } else { f });
                    }
                    _ => {}
                }
            }
        }
        if self.running {
            for x in num3..num3 + num {
                for y in num4..num4 + num2 {
                    self.skip.insert((x, y));
                }
            }
        }
        // `WorldGen.cs:51675`: `NetMessage.SendTileSquare(-1, num3, num4, num, num2)`.
        if self.net_mode != 0 {
            self.tile_square_echoes.push((num3, num4, num, num2));
        }
    }

    /// `WorldGen.SwitchMonolith` on the RIGHT-CLICK use path
    /// (`Player.cs:32271-32277`, W4-c42 final — the g78 research/76
    /// contested-seam request): the same kept body the wired case-657 arm
    /// runs (the e21 nine-kind gate), with `running == false` outside a
    /// flood — the C# `Wiring.running` SkipWire tail (`WorldGen.cs:51665`)
    /// is inert on the use path. The app plays the Mech-28 click and arms
    /// the grapple cooldown around this call (the `MonolithToggle` arm).
    pub fn use_switch_monolith(&mut self, world: &mut World, i: i32, j: i32) {
        let Some(t) = world.tile(i, j) else {
            return;
        };
        if !t.active() {
            return;
        }
        let (kind, fx, fy) = (t.kind, t.frame_x, t.frame_y);
        self.switch_monolith(world, i, j, kind, fx, fy);
    }

    /// `Wiring.HitWireSingle` cases 356/663 (`Wiring.cs:1137-1176`): the
    /// dial's anchor decodes from `frameX % 36 / 18` / `frameY % 54 / 18`,
    /// the whole 2×3 sprite is `SkipWire`'d, then the use path's compound
    /// gate (`:1150-1152`/:1170-1172) runs before
    /// `Main.Sundialing()`/`Moondialing()`; the `SendTileSquare(-1, num3,
    /// num4, 2, 2)` echo queues on the host (`:1154`/`:1174`).
    fn wire_dial(
        &mut self,
        world: &mut World,
        sundial: bool,
        i: i32,
        j: i32,
        frame_x: i16,
        frame_y: i16,
    ) {
        // `int num = tile.frameX % 36 / 18; int num2 = tile.frameY % 54 / 18;`
        // (`:1139-1141`) — the anchor of the 2×3 sprite.
        let x0 = i - i32::from(frame_x % 36 / 18);
        let y0 = j - i32::from(frame_y % 54 / 18);
        for k in x0..x0 + 2 {
            for l in y0..y0 + 3 {
                self.skip.insert((k, l)); // `Wiring.SkipWire(k, l)` (`:1147`)
            }
        }
        let (already_ff, cooling) = if sundial {
            (
                world.fast_forward_to_dawn,
                world.sundial_cooldown != 0, // `Main.sundialCooldown == 0`, `:1150`
            )
        } else {
            (
                world.fast_forward_to_dusk,
                world.moondial_cooldown != 0, // `Main.moondialCooldown == 0`, `:1170`
            )
        };
        let slow = already_ff || cooling;
        if !slow {
            if sundial {
                world.sundialing(); // Main.Sundialing, Main.cs:6169-6181
            } else {
                world.moondialing(); // Main.Moondialing, Main.cs:6184-6196
            }
        }
        // `Wiring.cs:1154`/`:1174`: `NetMessage.SendTileSquare(-1, num3,
        // num4, 2, 2)` runs unconditionally (also when the dial refused).
        if self.net_mode != 0 {
            self.tile_square_echoes.push((x0, y0, 2, 2));
        }
    }

    /// `Wiring.ActuateForced` (`Wiring.cs:407-417`): the forced toggle -
    /// inactive → `ReActive`, active → `DeActive` (whose guards still
    /// refuse the deactivation). The public gated twin `Actuate`
    /// (`:391-403`) additionally requires the actuator bit.
    fn actuate_forced(&mut self, world: &mut World, i: i32, j: i32) {
        let inactive = world
            .tile(i, j)
            .is_some_and(|t| t.flags & FLAG_INACTIVE != 0);
        if inactive {
            self.re_active(world, i, j);
        } else {
            self.de_active(world, i, j);
        }
    }

    /// `Wiring.DeActive` (`Wiring.cs:3278-3306`): the guarded deactivation.
    /// The tile must be active (the 226 LihzahrdBrick below the surface is
    /// untouchable before the plant boss), be genuinely solid
    /// (`NotReallySolid` and the {314, 379, 386-389, 476} exceptions are
    /// out), and pass the placement rule: nothing that prevents actuation
    /// sits directly above and `WorldGen.CanKillTile` allows it. On success
    /// the inactive bit sets and `SquareTileFrame(resetFrame: false)` runs —
    /// here the port's object-cascade slice, whose drops queue as events.
    fn de_active(&mut self, world: &mut World, i: i32, j: i32) {
        let (drops, changed) = de_active_body(world, i, j, &mut self.rand);
        // `Wiring.cs:3301-3304`: `if (Main.netMode != 1) SendTileSquare(-1, i, j)`.
        if changed && self.net_mode != 0 {
            self.tile_square_echoes.push((i, j, 1, 1));
        }
        self.push_actuation_drops(drops);
    }

    /// `Wiring.ReActive` (`Wiring.cs:3308-3316`): the unconditional
    /// re-activation plus the same `SquareTileFrame(resetFrame: false)`.
    fn re_active(&mut self, world: &mut World, i: i32, j: i32) {
        let (drops, changed) = re_active_body(world, i, j, &mut self.rand);
        // `Wiring.cs:3312-3315`: `if (Main.netMode != 1) SendTileSquare(-1, i, j)`.
        if changed && self.net_mode != 0 {
            self.tile_square_echoes.push((i, j, 1, 1));
        }
        self.push_actuation_drops(drops);
    }

    /// `WorldGen.CanKillTile(i, j)` (`WorldGen.cs:62816-62929`) — the
    /// `Wiring.DeActive` call (`Wiring.cs:3297`) and the trapdoor close guard
    /// (`edit::shift::shift_trapdoor`) delegate to the full ported function:
    /// the anchor refusals above (tree trunks, cacti, containers, lanterns),
    /// the boulder gate `TileID.Sets.Boulders[type] && CheckBoulderChest(i, j)`
    /// (`:62886-62890`), the locked door 10 (`:62893-62898`), the 3×1
    /// teleporter 235 three-column scan (`:62900-62913`) and the chest/dresser
    /// inventory gate (`:62914-62926`). `chest_holds_items` answers false here
    /// (the core has no app chest store); the `World::stocked_chests`
    /// snapshot still covers the stocked-container refusals. `pub(crate)`: the
    /// trapdoor close guard reads the same slice (`edit::shift::shift_trapdoor`,
    /// W4-c42 — the i34 keep-one).
    pub(crate) fn can_kill_tile(&self, world: &World, i: i32, j: i32) -> bool {
        crate::edit::can_kill_tile(world, i, j, |_, _| false)
    }
}

/// `Wiring.DeActive`'s body (`Wiring.cs:3278-3306`) on the CALLER's RNG
/// stream: the guarded deactivation, then `SquareTileFrame(resetFrame:
/// false)`. Returns the object drops the cascade produced (the C# `KillTile`/
/// `Item.NewItem` spawns happen inline on that same stream).
fn de_active_body(
    world: &mut World,
    i: i32,
    j: i32,
    rng: &mut UnifiedRandom,
) -> (Vec<crate::edit::ObjectDrop>, bool) {
    let Some(t) = world.tile(i, j) else {
        return (Vec::new(), false);
    };
    if !t.active() {
        return (Vec::new(), false);
    }
    // `Main.tile[i, j].type == 226 && j > worldSurface &&
    // !NPC.downedPlantBoss` (`:3280`): the tile-226 (LihzahrdBrick,
    // `TileID.cs:889`) pre-Plantera guard — the flag lives on `World`
    // (save.rs:461/:533).
    if t.kind == 226 && j as f64 > world.world_surface && !world.downed_plant_boss {
        return (Vec::new(), false);
    }
    let mut flag = crate::tiledata::TILE_SOLID.has(t.kind) && !NOT_REALLY_SOLID.contains(&t.kind);
    if DEACTIVE_SOLID_EXCEPTIONS.contains(&t.kind) {
        flag = false;
    }
    // `(!Main.tile[i, j - 1].active() ||
    // (!TileID.Sets.PreventsActuationUnder[above] && CanKillTile(i, j)))`
    // (`:3297`).
    let above_free = match world.tile(i, j - 1) {
        Some(above) if above.active() => {
            !PREVENTS_ACTUATION_UNDER.contains(&above.kind)
                && crate::edit::can_kill_tile(world, i, j, |_, _| false)
        }
        _ => true,
    };
    if !flag || !above_free {
        return (Vec::new(), false);
    }
    if let Some(t) = world.tile_mut(i, j) {
        t.flags |= FLAG_INACTIVE;
    }
    // W4-g83: the actuation wake's framing dispatch (the seaweed tip
    // re-rolls) rides the caller's active genRand (`Wiring.cs:3300` runs
    // under the caller's `Main.rand`).
    (crate::edit::actuation_square_frame(world, i, j, rng), true)
}

/// `Wiring.ReActive`'s body (`Wiring.cs:3308-3316`) on the CALLER's RNG
/// stream: the unconditional re-activation plus the same
/// `SquareTileFrame(resetFrame: false)`.
fn re_active_body(
    world: &mut World,
    i: i32,
    j: i32,
    rng: &mut UnifiedRandom,
) -> (Vec<crate::edit::ObjectDrop>, bool) {
    let existed = world.tile(i, j).is_some();
    if let Some(t) = world.tile_mut(i, j) {
        t.flags &= !FLAG_INACTIVE;
    }
    (crate::edit::actuation_square_frame(world, i, j, rng), existed)
}

/// `HitSwitch`'s negative-frame corner arithmetic (`Wiring.cs:314-325`):
/// `-(frame / 18) % 4` (wrapped by +2 when below −1) offsets the X only; the
/// Y offset is the raw `-(frameY / 18)` (E5-10).
fn corner_from_frame(frame_x: i16, frame_y: i16, i: i32, j: i32) -> (i32, i32) {
    let wrap = |v: i32| {
        let mut n = v % 4;
        if n < -1 {
            n += 2;
        }
        n
    };
    (
        wrap(-(frame_x as i32 / 18)) + i,
        -(frame_y as i32 / 18) + j,
    )
}

/// `WorldGen.TileFrame(num6, num7)`'s `Check2x2` slice for the lever 132 /
/// detonator 411 arm (`Wiring.cs:374` → `WorldGen.cs:82837-82868` →
/// `TileFrameImportant` → `Check2x2` `:48865-49275`). The port's single-cell
/// `TileFrame` entry is private to `edit/kill.rs` (exposed as
/// `edit::tile_frame_at`), so this free function carries the 132/411 part of
/// `Check2x2`:
/// * the edge guard and inactive head (`:82839-82852`);
/// * the 2×2 origin/frame validation and the 411 floor gate (solid or table,
///   no half-brick, `:48920-48931`);
/// * the 132 own-origin/floor rule: a bad floor with a missing wall breaks
///   the object, with walls present shifts the style band +72 (`styleX < 72`)
///   and a good floor strips −72 (`styleX >= 72`) (`:48950-49022`);
/// * the destroy loop (`:49027-49038`), each cleared cell followed by its
///   `KillTile` tail `SquareTileFrame(i, j)` (`:64546-64548`), and the single
///   drop 411 → 3545 (`:49161-49164`) / 132 → 513 (`:49196-49199`) at the
///   checked cell;
/// * the closing 4×4 single-cell `TileFrame` ring
///   (`:49267-49274`, `destroyObject = false`); the cells are cleared through
///   `edit::remove_tile` (same clear as `KillTile`, no per-cell loot —
///   `KillTile_DropItems` is empty for 132/411).
fn check_2x2_lever(
    world: &mut World,
    x: i32,
    y: i32,
    drops: &mut Vec<crate::edit::ObjectDrop>,
    rng: &mut crate::UnifiedRandom,
) {
    // `WorldGen.TileFrame` (`WorldGen.cs:82839`): no framing within five tiles
    // of an edge, an absent cell is a no-op.
    if x <= 5 || y <= 5 || x >= world.width - 5 || y >= world.height - 5 {
        return;
    }
    let Some(tile) = world.tile(x, y).copied() else {
        return;
    };
    if !tile.active() {
        // `:82847-82852` — the inactive head clears the stale bits before the
        // `!active` return (`:82857-82860`).
        if let Some(t) = world.tile_mut(x, y) {
            t.flags &= !crate::tile::FLAG_HALF_BRICK;
            t.flags &= !crate::tile::FLAG_FULLBRIGHT;
            t.set_paint(0);
            t.set_slope(0);
        }
        world.set_invisible_block(x, y, false);
        return;
    }
    let kind = tile.kind;
    if !matches!(kind, 132 | 411) {
        return;
    }
    let frame_x = i32::from(tile.frame_x);
    let frame_y = i32::from(tile.frame_y);
    // `Check2x2` (`WorldGen.cs:48878-48893`): the origin decode.
    let mut ox = x - frame_x / 18;
    let mut num = 0i32;
    if ox < x - 1 {
        ox += 2;
        num = 36;
    }
    let mut num4 = frame_y;
    let mut style_row = 0i32;
    while num4 >= 36 {
        num4 -= 36;
        style_row += 1;
    }
    let mut oy = y - num4 / 18;
    let mut broken = false;
    let mut region = Vec::with_capacity(4);
    if kind == 411 {
        // `:48901-48931` — the 411 generic 2×2 arm: matching frames plus the
        // solid-or-table, non-half-brick floor under both columns.
        for k in ox..ox + 2 {
            for l in oy..oy + 2 {
                region.push((k, l));
                let expected = (
                    ((k - ox) * 18 + num) as i16,
                    ((l - oy) * 18 + style_row * 36) as i16,
                );
                if world.tile(k, l).is_none_or(|c| {
                    !c.active() || c.kind != 411 || (c.frame_x, c.frame_y) != expected
                }) {
                    broken = true;
                }
            }
            let floor_ok = world.tile(k, oy + 2).is_some_and(|f| {
                f.active()
                    && (crate::tiledata::TILE_SOLID.has(f.kind)
                        || crate::tileobject::is_tile_table(f.kind))
                    && !f.half_brick()
            });
            if !floor_ok {
                broken = true;
            }
        }
    } else {
        // `:48950-49022` — the 132 own-origin/floor rule.
        oy = y - frame_y / 18;
        let mut style_x = 0i32;
        let mut ox2 = x - frame_x / 18;
        while ox2 < x - 1 {
            ox2 += 2;
            style_x += 36;
        }
        ox = ox2;
        style_row = 0;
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
        let mut floor_bad = false;
        for cx in [ox, ox + 1] {
            let bad = world.tile(cx, oy + 2).is_none_or(|f| {
                !f.active()
                    || (!crate::tiledata::TILE_SOLID.has(f.kind)
                        && !crate::tiledata::TILE_SOLID_TOP.has(f.kind))
                    || f.half_brick()
                    || (f.slope() != 0 && !f.bottom_slope())
            });
            if bad {
                floor_bad = true;
            }
        }
        if floor_bad {
            let wall_missing = (ox..ox + 2)
                .any(|m| (oy..oy + 2).any(|n| world.tile(m, n).is_none_or(|c| c.wall < 1)));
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
        return;
    }
    // `:49027-49038` — destroyObject = true; KillTile every active same-kind
    // cell of the 2×2 (`KillTile_DropItems` has no 132/411 arm). Each KillTile
    // ends with `SquareTileFrame(i, j)` (`:64546-64548`), so every cleared
    // cell gets its 3×3 reframe wake; then the single item drop
    // (`:49161-49199`).
    for (cx, cy) in region {
        if world
            .tile(cx, cy)
            .is_some_and(|c| c.active() && c.kind == kind)
        {
            let _ = crate::edit::remove_tile(world, cx, cy);
            let cell_drops = crate::edit::square_tile_frame_default(world, cx, cy, rng);
            drops.extend(cell_drops);
        }
    }
    drops.push(crate::edit::ObjectDrop { prefix: None,
        tile_kind: kind,
        x,
        y,
        item: Some(if kind == 411 { 3545 } else { 513 }),
        style: style_row,
    });
    // `:49267-49274` — destroyObject = false, then the 4×4 single-cell
    // `TileFrame` ring over (ox-1..ox+2, oy-1..oy+2) (`x` outer, matching the
    // C#). Neighbours that lost their anchor/floor re-frame (or pop) here.
    let mut destroy_object = false;
    let mut ring_kill = crate::edit::TileKill::default();
    for mx in (ox - 1)..(ox + 3) {
        for my in (oy - 1)..(oy + 3) {
            crate::edit::tile_frame_at(
                world,
                mx,
                my,
                &mut destroy_object,
                &mut ring_kill,
                rng,
            );
        }
    }
    drops.extend(ring_kill.object_drops);
}

fn dx_y_to_dir(dx: i32, dy: i32) -> u8 {
    match (dx, dy) {
        (0, 1) => 0,
        (0, -1) => 1,
        (1, 0) => 2,
        (-1, 0) => 3,
        _ => 0,
    }
}

// ---------------------------------------------------------------------------
// The light-toggle family (`WorldGen.TryToggleLight` `WorldGen.cs:73790-73844`
// → the `Wiring.Toggle*` statics `Wiring.cs:2883-3155`) — W4-d6: the aiStyle-60
// gun streams' tile walk calls it with a forced state (water off / slime on).
// `forced` is the C# `bool? forcedStateWhereTrueIsOn`; the lit-state flag is
// per-family (the OFF frame offset). The `NetMessage.SendTileSquare` tail is
// returned as the echo rect (A05-0105); the `Wiring` wrappers queue it in
// `tile_square_echoes` on the host, `try_toggle_light` callers discard it.
// `skips` is the `doSkipWires` out-collector of the unified family
// below: `Some` inserts every `Wiring.SkipWire` cell in C# order, `None` is
// the gun streams' `skipWires: false`; the [`Wiring`] wrappers feed `self.skip`.

/// `Wiring.ToggleTorch` (`Wiring.cs:2986-3001`): the ±66 frameX flip; the
/// OFF state is `frameX >= 66`. The gate `!forced.HasValue || !forced.Value
/// != flag` runs the flip only when the forced state differs from the
/// current OFF flag. Returns the `SendTileSquare(-1, ...)` rect when flipped
/// (`Wiring.cs:2999`), for the caller's net echo.
fn toggle_torch(
    world: &mut World,
    x: i32,
    y: i32,
    forced: Option<bool>,
) -> Option<(i32, i32, i32, i32)> {
    let Some(t) = world.tile(x, y) else { return None };
    let off = t.frame_x >= 66;
    if forced.is_none() || forced == Some(off) {
        if let Some(t) = world.tile_mut(x, y) {
            t.frame_x += if t.frame_x < 66 { 66 } else { -66 };
        }
        return Some((x, y, 1, 1));
    }
    None
}

/// `Wiring.ToggleCandle` (`Wiring.cs:3003-3016`): the ±18 frameX flip on
/// ONE cell (the C# writes only the clicked cell); OFF is `frameX > 0`.
/// Returns the echo rect on flip: the C# `SendTileSquare(-1, i, j, 3)` is the
/// centered-size overload -> `((i - 1, j - 1), 3×3)` (`NetMessage.cs:2781-2785`).
fn toggle_candle(
    world: &mut World,
    x: i32,
    y: i32,
    forced: Option<bool>,
) -> Option<(i32, i32, i32, i32)> {
    let Some(t) = world.tile(x, y) else { return None };
    let off = t.frame_x > 0;
    let delta: i16 = if off { -18 } else { 18 };
    if forced.is_none() || forced == Some(off) {
        if let Some(t) = world.tile_mut(x, y) {
            t.frame_x += delta;
        }
        return Some((x - 1, y - 1, 3, 3));
    }
    None
}

/// `Wiring.ToggleHolidayLight` (`Wiring.cs:2883-2898`): the ±54 frameX
/// flip; OFF is `frameX >= 54`. Returns the echo rect on flip (`:2896`).
fn toggle_holiday_light(
    world: &mut World,
    x: i32,
    y: i32,
    forced: Option<bool>,
) -> Option<(i32, i32, i32, i32)> {
    let Some(t) = world.tile(x, y) else { return None };
    let off = t.frame_x >= 54;
    if forced.is_none() || forced == Some(off) {
        if let Some(t) = world.tile_mut(x, y) {
            t.frame_x += if t.frame_x < 54 { 54 } else { -54 };
        }
        return Some((x, y, 1, 1));
    }
    None
}

/// `WorldGen.TryToggleLight` (`WorldGen.cs:73790-73844`): the light-source
/// dispatch — inactive cells refuse; the torch set (`TileID.Sets.Torches`
/// = {4}, `ID/TileID.cs:405`), the campfire set ({215}, `:407`), then the
/// kind switch (the candles 33/49/174/372/646, the fireplace 405, the 2×2
/// lights 95/100/126/173/564, the lamp post 92, the chandelier 34, the
/// floor lamp 93, the hanging lantern 42, the holiday light 149). Returns
/// whether a toggle family ran. `drops` collects the campfire validate's
/// mismatch kills (the caller spawns them). `skips` is the C# `skipWires`:
/// `Some(v)` collects every `Wiring.SkipWire` cell in C# order (the
/// `Wiring.Toggle*` wrappers feed `self.skip` through the same sink),
/// `None` is `skipWires: false`. `rng` is the active `Main.rand` stream
/// (the campfire validate-kill's `KillTile` draws it, `Wiring.cs:3095`).
pub fn try_toggle_light(
    world: &mut World,
    x: i32,
    y: i32,
    forced: Option<bool>,
    skips: Option<&mut Vec<(i32, i32)>>,
    drops: &mut Vec<crate::edit::ObjectDrop>,
    rng: &mut crate::UnifiedRandom,
) -> bool {
    let Some(t) = world.tile(x, y) else { return false };
    if !t.active() {
        return false;
    }
    let kind = t.kind;
    if crate::tiledata::SET_TORCHES.has(kind) {
        let _ = toggle_torch(world, x, y, forced);
        return true;
    }
    if crate::tiledata::SET_CAMPFIRES.has(kind) {
        let _ = toggle_campfire(world, x, y, forced, skips, drops, rng);
        return true;
    }
    // Each arm moves `skips` — the arms are exclusive (one family runs).
    let _ = match kind {
        33 | 49 | 174 | 372 | 646 => toggle_candle(world, x, y, forced),
        405 => toggle_fireplace(world, x, y, forced, skips),
        95 | 100 | 126 | 173 | 564 => toggle_2x2_light(world, x, y, forced, skips),
        92 => toggle_lamp_post(world, x, y, forced, skips),
        34 => toggle_chandelier(world, x, y, forced, skips),
        93 => toggle_lamp(world, x, y, forced, skips),
        42 => toggle_hanging_lantern(world, x, y, forced, skips),
        149 => toggle_holiday_light(world, x, y, forced),
        _ => return false,
    };
    true
}
// The mass wire operation (`Wiring.MassWireOperation` family) — W4-g50's 109
// host apply, CONSTANTS-COPY of W4-c42's fold-133 fix-family 6 (79b81ae77
// lineage, `origin/task/W4-c42-wiring-device-arms`
// `crates/tr-core/src/wiring.rs:3381-3552`): the two fns and the outcome type
// below are copied verbatim (only this provenance note added) — KEEP-ONE at
// the union merge (identical bodies, c42's copy is the survivor).

/// One cell's outcome inside `MassWireOperationStep` (`Wiring.cs:3412-3504`):
/// the C# `bool?` — `None` skips the cell (out of world / null tile / the
/// `CanDoWireStuffHere` refusal), `Some(false)` halts the whole walk (the
/// resource ran dry), `Some(true)` continues.
pub type MassStepOutcome = Option<bool>;

/// `Wiring.MassWireOperationStep` (`Wiring.cs:3412-3504`): one rectangle
/// cell under the multi-tool mode bits (`crate::smart_cursor::multi_tool_mode`,
/// the `WiresUI.Settings.MultiToolMode` flags). The placement half runs when
/// the Cutter bit is OFF, in the C#'s Red → Green → Blue → Yellow → Actuator
/// order (NOT the colour-pass order); each missing channel burns one wire
/// (530) and a missing actuator one actuator (849), and a dry stock returns
/// `Some(false)` — the walk stops there. The cut half runs when the Cutter
/// bit is ON and never bills. `can_place` is the caller's
/// `Player.CanDoWireStuffHere` (`Player.cs:47414-47436`) resolved over the
/// world being edited (the port's gate reads the tile's wall +
/// `World.downed_golem`). The `SendData(17, …)` per-edit broadcasts and the
/// `PlaySound(0)` inside `Place*`/`Kill*` are the caller's seams (the port's
/// `edit::place_wire` family is silent). `cut_cache` accumulates the C#'s
/// `Item.StartCachingType`/`DropCache` counts (`Wiring.cs:3327-3328`/
/// `:3408-3409`): every successful `Kill*`'s `Item.NewItem` (530/849,
/// `WorldGen.cs:58719`/`:58619`) lands in the cache instead of the world;
/// the caller drops the totals at the player's centre after the walk.
pub fn mass_wire_operation_step(
    world: &mut World,
    x: i32,
    y: i32,
    mode: u8,
    wires_left: &mut i32,
    actuators_left: &mut i32,
    can_place: &dyn Fn(&World, i32, i32) -> bool,
    cut_cache: &mut (i32, i32),
) -> MassStepOutcome {
    mass_wire_operation_step_emit(
        world, x, y, mode, wires_left, actuators_left, can_place, cut_cache,
        &mut |_, _, _| {},
    )
}

/// [`mass_wire_operation_step`] with the per-edit callback: `emit(kind, x, y)`
/// fires for every `Place*`/`Kill*` with the C# `SendData(17, -1, -1, null,
/// b14, pt.X, pt.Y)` kind (place 5/12/10/16/8, cut 6/13/11/17/9,
/// `Wiring.cs:3437-3500`) in the step's Red → Green → Blue → Yellow →
/// Actuator order. The msg-17 relay consumes it in L-walk order.
pub fn mass_wire_operation_step_emit(
    world: &mut World,
    x: i32,
    y: i32,
    mode: u8,
    wires_left: &mut i32,
    actuators_left: &mut i32,
    can_place: &dyn Fn(&World, i32, i32) -> bool,
    cut_cache: &mut (i32, i32),
    emit: &mut dyn FnMut(u8, i32, i32),
) -> MassStepOutcome {
    use crate::smart_cursor::multi_tool_mode as m;
    // `InWorld(pt.X, pt.Y, 1)` (`:3414`) — fluff 1.
    if x < 1 || y < 1 || x >= world.width - 1 || y >= world.height - 1 {
        return None;
    }
    if world.tile(x, y).is_none() {
        return None;
    }
    if !can_place(world, x, y) {
        return None;
    }
    let colors = [
        (m::RED, WireColor::Red, 5u8, 6u8),
        (m::GREEN, WireColor::Green, 12, 13),
        (m::BLUE, WireColor::Blue, 10, 11),
        (m::YELLOW, WireColor::Yellow, 16, 17),
    ];
    if mode & m::CUTTER == 0 {
        for (bit, color, place_kind, _) in colors {
            if mode & bit != 0 && !world.wires.get(x, y, color) {
                if *wires_left <= 0 {
                    return Some(false);
                }
                *wires_left -= 1;
                crate::edit::place_wire(world, x, y, color); // `:3436` etc.
                emit(place_kind, x, y); // `SendData(17, ...)` (`:3437` etc.)
            }
        }
        if mode & m::ACTUATOR != 0
            && world
                .tile(x, y)
                .is_some_and(|t| t.flags & crate::tile::FLAG_ACTUATOR == 0)
        {
            if *actuators_left <= 0 {
                return Some(false);
            }
            *actuators_left -= 1;
            crate::edit::place_actuator(world, x, y); // `:3476`
            emit(8, x, y); // `:3477`
        }
    }
    if mode & m::CUTTER != 0 {
        for (bit, color, _, kill_kind) in colors {
            if mode & bit != 0
                && world.wires.get(x, y, color)
                && crate::edit::kill_wire(world, x, y, color)
            {
                cut_cache.0 += 1; // `KillWire`'s cached `NewItem(530)` (`:3482` etc.)
                emit(kill_kind, x, y); // `:3484` etc.
            }
        }
        if mode & m::ACTUATOR != 0 && crate::edit::kill_actuator(world, x, y) {
            cut_cache.1 += 1; // `KillActuator`'s cached `NewItem(849)` (`:3498`)
            emit(9, x, y); // `:3500`
        }
    }
    Some(true)
}

/// `Wiring.MassWireOperationInner` (`Wiring.cs:3318-3410`): the L-shaped
/// rectangle walk — `dir` true walks the ps column first (ps.Y → pe.Y at
/// ps.X), then the pe row (ps.X → pe.X at pe.Y); false mirrors it. The
/// endpoint `pe` runs once more after both legs unless a dry stock halted
/// the walk (`flag`). The corner `ps` is NOT re-walked (the legs are
/// half-open `i != num4`), and a zero-length leg skips straight to the
/// endpoint — the Multicolor Wrench's single-cell click. The caller bills
/// the `wires_left`/`actuators_left` decrements and drops the `cut_cache`
/// totals (`Item.DropCache`, `:3408-3409`).
pub fn mass_wire_operation_inner(
    world: &mut World,
    ps: (i32, i32),
    pe: (i32, i32),
    dir: bool,
    mode: u8,
    wires_left: &mut i32,
    actuators_left: &mut i32,
    can_place: &dyn Fn(&World, i32, i32) -> bool,
    cut_cache: &mut (i32, i32),
) {
    mass_wire_operation_inner_emit(
        world, ps, pe, dir, mode, wires_left, actuators_left, can_place, cut_cache,
        &mut |_, _, _| {},
    );
}

/// [`mass_wire_operation_inner`] with the per-edit callback of
/// [`mass_wire_operation_step_emit`]: the C# `MassWireOperationStep`'s inline
/// `SendData(17, …)` (`Wiring.cs:3437-3500`) fires from inside the L-walk, so
/// the relay order is the path order and no bounding-box snapshot is needed.
pub fn mass_wire_operation_inner_emit(
    world: &mut World,
    ps: (i32, i32),
    pe: (i32, i32),
    dir: bool,
    mode: u8,
    wires_left: &mut i32,
    actuators_left: &mut i32,
    can_place: &dyn Fn(&World, i32, i32) -> bool,
    cut_cache: &mut (i32, i32),
    emit: &mut dyn FnMut(u8, i32, i32),
) {
    let num = (pe.0 - ps.0).signum();
    let num2 = (pe.1 - ps.1).signum();
    let mut pt = (0i32, 0i32);
    let mut halted = false;
    let mut step = |world: &mut World, pt: (i32, i32), halted: &mut bool, emit: &mut dyn FnMut(u8, i32, i32)| {
        let outcome = mass_wire_operation_step_emit(
            world,
            pt.0,
            pt.1,
            mode,
            wires_left,
            actuators_left,
            can_place,
            cut_cache,
            emit,
        );
        if outcome == Some(false) {
            *halted = true;
        }
    };
    // The first leg (`:3333-3367`).
    let (mut i, end, stride) = if dir {
        pt.0 = ps.0;
        (ps.1, pe.1, num2)
    } else {
        pt.1 = ps.1;
        (ps.0, pe.0, num)
    };
    while i != end {
        if halted {
            break;
        }
        if dir {
            pt.1 = i;
        } else {
            pt.0 = i;
        }
        step(world, pt, &mut halted, emit);
        i += stride;
    }
    // The second leg (`:3368-3402`).
    let (mut i, end, stride) = if dir {
        pt.1 = pe.1;
        (ps.0, pe.0, num)
    } else {
        pt.0 = pe.0;
        (ps.1, pe.1, num2)
    };
    while i != end {
        if halted {
            break;
        }
        if !dir {
            pt.1 = i;
        } else {
            pt.0 = i;
        }
        step(world, pt, &mut halted, emit);
        i += stride;
    }
    // `if (!flag) MassWireOperationStep(user, pe, …)` (`:3403-3406`).
    if !halted {
        mass_wire_operation_step_emit(
            world,
            pe.0,
            pe.1,
            mode,
            wires_left,
            actuators_left,
            can_place,
            cut_cache,
            emit,
        );
    }
}

/// W4-d6 witnesses for the light-toggle family — WRITTEN NOT RUN
/// (code-only mode). Every expected value is hand-derived from the cited
/// `Wiring.cs` lines.
/// `Wiring.cs` lines. Kept through the research/95 §4 unification (the
/// forced-gate pins are d6-unique; the wiring-path skip sets are pinned by
/// the e20 light-family witnesses in `s1_l6_tests`).
#[cfg(test)]
mod light_toggle_tests {
    use super::*;
    use crate::tile::{FLAG_ACTIVE, Tile};

    fn world() -> World {
        World::new("t".into(), 64, 64)
    }

    fn put(w: &mut World, x: i32, y: i32, kind: u16, fx: i16, fy: i16) {
        let i = w.index(x, y);
        w.tiles[i] = Tile { kind, frame_x: fx, frame_y: fy, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
    }

    #[test]
    fn w4_d6_the_torch_flip_is_66_and_the_forced_state_gates() {
        // `Wiring.cs:2986-3001`: OFF is frameX >= 66; forced Some(false)
        // flips a lit torch (off=false, forced==off) and leaves an OFF one.
        let mut w = world();
        let mut drops = Vec::new();
        let mut rng = crate::UnifiedRandom::new(1);
        put(&mut w, 10, 10, 4, 0, 0);
        assert!(try_toggle_light(&mut w, 10, 10, Some(false), None, &mut drops, &mut rng));
        assert_eq!(w.tile(10, 10).unwrap().frame_x, 66);
        let _ = try_toggle_light(&mut w, 10, 10, Some(false), None, &mut drops, &mut rng);
        assert_eq!(w.tile(10, 10).unwrap().frame_x, 66, "already off — no flip");
        let _ = try_toggle_light(&mut w, 10, 10, Some(true), None, &mut drops, &mut rng);
        assert_eq!(w.tile(10, 10).unwrap().frame_x, 0, "forced ON re-lights");
        // An inactive cell refuses (`WorldGen.cs:73793`).
        let i = w.index(10, 10);
        w.tiles[i].flags &= !FLAG_ACTIVE;
        assert!(!try_toggle_light(&mut w, 10, 10, None, None, &mut drops, &mut rng));
        // A non-light kind refuses.
        put(&mut w, 11, 10, 1, 0, 0);
        assert!(!try_toggle_light(&mut w, 11, 10, None, None, &mut drops, &mut rng));
    }

    #[test]
    fn w4_d6_the_lamp_flips_all_three_cells_from_the_mod3_anchor() {
        // `Wiring.cs:3018-3044`: the clicked cell's frameY/18 mod 3 anchors
        // the 1×3; the ±18 flip lands on all three.
        let mut w = world();
        let mut drops = Vec::new();
        let mut rng = crate::UnifiedRandom::new(1);
        for k in 0..3 {
            put(&mut w, 12, 10 + k, 93, 0, (k * 18) as i16);
        }
        // Click the BOTTOM cell (frameY 36 → 36/18 = 2, mod 3 = 2 → top 10).
        let _ = try_toggle_light(&mut w, 12, 12, Some(false), None, &mut drops, &mut rng);
        for k in 0..3 {
            assert_eq!(w.tile(12, 10 + k).unwrap().frame_x, 18, "cell {k}");
        }
    }

    #[test]
    fn w4_d6_the_chandelier_flips_the_3x3_by_the_anchor_mod108() {
        // `Wiring.cs:3046-3081`: the ±54 flip keyed on the anchor's
        // frameX % 108 > 0.
        let mut w = world();
        let mut drops = Vec::new();
        let mut rng = crate::UnifiedRandom::new(1);
        for dx in 0..3 {
            for dy in 0..3 {
                put(&mut w, 20 + dx, 20 + dy, 34, (dx * 18) as i16, (dy * 18) as i16);
            }
        }
        // Click the bottom-right cell: frameY 36 → top 20; frameX 36 →
        // 36%108/18 = 2 → left 20.
        let _ = try_toggle_light(&mut w, 22, 22, Some(false), None, &mut drops, &mut rng);
        for dx in 0..3 {
            for dy in 0..3 {
                assert_eq!(w.tile(20 + dx, 20 + dy).unwrap().frame_x, (dx * 18 + 54) as i16);
            }
        }
    }

    #[test]
    fn w4_d6_the_campfire_flips_framey_and_a_broken_square_kills() {
        // `Wiring.cs:3083-3125`: the 3×2 anchor, the ±36 frameY flip; the
        // validate gate kills the matching cells of a mismatched square.
        let mut w = world();
        let mut drops = Vec::new();
        let mut rng = crate::UnifiedRandom::new(1);
        for dx in 0..3 {
            for dy in 0..2 {
                put(&mut w, 30 + dx, 30 + dy, 215, (dx * 18) as i16, (dy * 18) as i16);
            }
        }
        let _ = try_toggle_light(&mut w, 31, 31, Some(false), None, &mut drops, &mut rng);
        for dx in 0..3 {
            for dy in 0..2 {
                assert_eq!(w.tile(30 + dx, 30 + dy).unwrap().frame_y, (dy * 18 + 36) as i16);
            }
        }
        assert!(drops.is_empty(), "a valid square drops nothing");
        // Break one cell: the next toggle's validate kills the rest.
        let i = w.index(30, 30);
        w.tiles[i].flags &= !FLAG_ACTIVE;
        let _ = try_toggle_light(&mut w, 31, 31, Some(true), None, &mut drops, &mut rng);
        assert!(!w.tile(31, 30).unwrap().active(), "the mismatch kills");
    }

    #[test]
    fn w4_d6_the_campfire_validate_kill_rides_the_shared_wiring_stream() {
        // `Wiring.cs:3095`: the validate-kill runs on the live `Main.rand`
        // stream (the port's `Wiring::rand`), never on a fresh
        // `UnifiedRandom(world.seed)` per toggle.
        let mut w = world();
        w.seed = 0xDEAD_BEEF;
        for dx in 0..3 {
            for dy in 0..2 {
                put(&mut w, 30 + dx, 30 + dy, 215, (dx * 18) as i16, (dy * 18) as i16);
            }
        }
        let i = w.index(30, 30);
        w.tiles[i].flags &= !FLAG_ACTIVE;
        let mut wiring = Wiring::new();
        wiring.seed_rand(0x1234_5678);
        let mut oracle = crate::UnifiedRandom::new(0x1234_5678);
        // Move the shared stream off its start before the toggle.
        assert_eq!(wiring.rand_next(100), oracle.next_max(100));
        wiring.toggle_camp_fire(&mut w, 31, 31);
        assert!(!w.tile(31, 30).unwrap().active(), "the mismatch kills");
        // The stream continues from where it stood — not rewound to the
        // seed start or to `world.seed`.
        assert_eq!(wiring.rand_next(100), oracle.next_max(100));
    }

    #[test]
    fn w4_d6_the_skip_sink_collects_the_toggled_cells_in_csharp_order() {
        // `Wiring.cs:2900-2924` (`skipWires: true` → `SkipWire(i, top)`,
        // `SkipWire(i, top + 1)`): `try_toggle_light`'s `Some` sink collects
        // every skipped cell; `None` is the gun streams' `skipWires: false`.
        let mut w = world();
        let mut drops = Vec::new();
        let mut rng = crate::UnifiedRandom::new(1);
        put(&mut w, 12, 10, 42, 0, 0);
        put(&mut w, 12, 11, 42, 0, 18);
        let mut skips = Vec::new();
        assert!(try_toggle_light(&mut w, 12, 10, Some(false), Some(&mut skips), &mut drops, &mut rng));
        assert_eq!(skips, vec![(12, 10), (12, 11)], "the 1×2 skip set in C# order");
        assert_eq!(w.tile(12, 10).unwrap().frame_x, 18);
        assert_eq!(w.tile(12, 11).unwrap().frame_x, 18);
        // The torch family has no `doSkipWires` (`ToggleTorch` takes none).
        put(&mut w, 13, 10, 4, 0, 0);
        let mut skips = Vec::new();
        assert!(try_toggle_light(&mut w, 13, 10, None, Some(&mut skips), &mut drops, &mut rng));
        assert!(skips.is_empty(), "ToggleTorch never skips");
    }
}

// ---------------------------------------------------------------------------
// The unified light-toggle family (`WorldGen.TryToggleLight`
// `WorldGen.cs:73790-73844` → the `Wiring.Toggle*` statics
// `Wiring.cs:2883-3155`) — research/95 §4 (W4-c42 union-exec): the base
// `Wiring` methods (SkipWire-complete, no forced state) and d6's free fns
// (forced-complete, no SkipWire) were two halves of each C# static; these are
// the ONE family serving both callers. `forced` is the C# `bool?` forced state
// (the `!HasValue || !Value != off` gate, verified equivalent to
// `forced.is_none() || forced == Some(off)`); `skips` is the `doSkipWires`
// out-collector — the `Wiring` method wrappers pass `Some` and insert into
// `self.skip` (the wire path's `doSkipWires = true`, `Wiring.cs:999`),
// `try_toggle_light` passes the caller's sink (`None` = `skipWires: false`).
// Each fn returns its `NetMessage.SendTileSquare` tail as an echo rect when the
// flip ran (`Wiring.cs:2896`...`:3154`, A05-0105); the `Wiring` wrappers queue
// it on the host.

/// `Wiring.ToggleLamp` (`Wiring.cs:3018-3044`): the 1×3 floor lamp — the
/// `frameY / 18` mod-3 anchor decode, the ±18 flip on all three cells;
/// OFF is the clicked cell's `frameX > 0`. SkipWire ×3 (`:3038-3041`).
/// Returns the echo rect on flip (`:3042`).
fn toggle_lamp(
    world: &mut World,
    x: i32,
    y: i32,
    forced: Option<bool>,
    skips: Option<&mut Vec<(i32, i32)>>,
) -> Option<(i32, i32, i32, i32)> {
    let Some(t) = world.tile(x, y) else { return None };
    let top = y - (t.frame_y as i32 / 18) % 3;
    let off = t.frame_x > 0;
    let delta: i16 = if off { -18 } else { 18 };
    if forced.is_none() || forced == Some(off) {
        for k in top..top + 3 {
            if let Some(t) = world.tile_mut(x, k) {
                t.frame_x += delta;
            }
        }
        if let Some(skips) = skips {
            for k in top..top + 3 {
                skips.push((x, k));
            }
        }
        return Some((x, top, 1, 3));
    }
    None
}

/// `Wiring.ToggleChandelier` (`Wiring.cs:3046-3081`): the 3×3 chandelier —
/// the mod-3 row/column anchor, the ±54 flip keyed on the ANCHOR's
/// `frameX % 108 > 0`; the early-return gate form. SkipWire 3×3
/// (`:3074-3077`, per cell after its write). Returns the echo rect on flip:
/// `SendTileSquare(-1, left + 1, top + 1, 3)` centered → `(left, top, 3, 3)`.
fn toggle_chandelier(
    world: &mut World,
    x: i32,
    y: i32,
    forced: Option<bool>,
    skips: Option<&mut Vec<(i32, i32)>>,
) -> Option<(i32, i32, i32, i32)> {
    let Some(t) = world.tile(x, y) else { return None };
    let top = y - (t.frame_y as i32 / 18) % 3;
    let mut col = t.frame_x as i32 % 108 / 18;
    if col > 2 {
        col -= 3;
    }
    let left = x - col;
    let Some(a) = world.tile(left, top) else { return None };
    let off = a.frame_x % 108 > 0;
    if forced.is_some() && forced != Some(off) {
        return None;
    }
    let delta: i16 = if off { -54 } else { 54 };
    let mut skips = skips;
    for k in left..left + 3 {
        for l in top..top + 3 {
            if let Some(t) = world.tile_mut(k, l) {
                t.frame_x += delta;
            }
            if let Some(skips) = skips.as_mut() {
                skips.push((k, l));
            }
        }
    }
    Some((left, top, 3, 3))
}

/// `Wiring.ToggleCampFire` (`Wiring.cs:3083-3125`): the 3×2 campfire — the
/// `TileID.Sets.Campfires` gate (`:3085-3088`), the `% 54 / 18` / `% 36 / 18`
/// anchor, the `ValidateTileSquareIsActiveAndOfType` gate (`:3095-3098`: a
/// mismatched square kills its matching cells — the drops ride `drops` out
/// to the caller), the ±36 frameY flip on the ACTIVE SAME-KIND cells keyed on
/// the anchor's `frameY >= 36`; the early-return forced gate sits AFTER the
/// validate (`:3099-3103`). SkipWire 3×2 (`:3113-3116`, per cell BEFORE its
/// write). The validate-kill runs on the caller's active `Main.rand` stream
/// (`rng`), not a fresh `UnifiedRandom(world.seed)`.
fn toggle_campfire(
    world: &mut World,
    x: i32,
    y: i32,
    forced: Option<bool>,
    skips: Option<&mut Vec<(i32, i32)>>,
    drops: &mut Vec<crate::edit::ObjectDrop>,
    rng: &mut crate::UnifiedRandom,
) -> Option<(i32, i32, i32, i32)> {
    let Some(t) = world.tile(x, y) else { return None };
    let kind = t.kind;
    if !crate::tiledata::SET_CAMPFIRES.has(kind) {
        return None; // `:3085-3088`
    }
    let left = x - (t.frame_x as i32 % 54 / 18);
    let top = y - (t.frame_y as i32 % 36 / 18);
    if !crate::edit::validate_tile_square(world, left, top, 3, 2, kind, drops, rng) {        return None; // `:3095-3098`
    }
    let Some(a) = world.tile(left, top) else { return None };
    let off = a.frame_y >= 36;
    if forced.is_some() && forced != Some(off) {
        return None;
    }
    let delta: i16 = if off { -36 } else { 36 };
    let mut skips = skips;
    for k in left..left + 3 {
        for l in top..top + 2 {
            if let Some(skips) = skips.as_mut() {
                skips.push((k, l));
            }
            if let Some(t) = world.tile_mut(k, l) {
                if t.active() && t.kind == kind {
                    t.frame_y += delta;
                }
            }
        }
    }
    Some((left, top, 3, 2)) // `:3124` SendTileSquare(-1, num5, num6, 3, 2)
}

/// `Wiring.ToggleFirePlace` (`Wiring.cs:3127-3155`): the 3×2 fireplace —
/// the anchor decode, the ±54 frameX flip on all six cells keyed on the
/// anchor's `frameX >= 54`; the early-return gate form. SkipWire 3×2
/// (`:3147-3150`, per cell BEFORE its write).
fn toggle_fireplace(
    world: &mut World,
    x: i32,
    y: i32,
    forced: Option<bool>,
    skips: Option<&mut Vec<(i32, i32)>>,
) -> Option<(i32, i32, i32, i32)> {
    let Some(t) = world.tile(x, y) else { return None };
    let left = x - t.frame_x as i32 % 54 / 18;
    let top = y - t.frame_y as i32 % 36 / 18;
    let Some(a) = world.tile(left, top) else { return None };
    let off = a.frame_x >= 54;
    if forced.is_some() && forced != Some(off) {
        return None;
    }
    let delta: i16 = if off { -54 } else { 54 };
    let mut skips = skips;
    for k in left..left + 3 {
        for l in top..top + 2 {
            if let Some(skips) = skips.as_mut() {
                skips.push((k, l));
            }
            if let Some(t) = world.tile_mut(k, l) {
                t.frame_x += delta;
            }
        }
    }
    Some((left, top, 3, 2)) // `:3154` SendTileSquare(-1, num3, num4, 3, 2)
}

/// `Wiring.Toggle2x2Light` (`Wiring.cs:2926-2960`): the 2×2 lights
/// (95/100/126/173/564) — the mod-2 anchor, the ±36 frameX flip on the
/// four cells keyed on the anchor's `frameX > 0`. SkipWire 2×2
/// (`:2951-2957`).
fn toggle_2x2_light(
    world: &mut World,
    x: i32,
    y: i32,
    forced: Option<bool>,
    skips: Option<&mut Vec<(i32, i32)>>,
) -> Option<(i32, i32, i32, i32)> {
    let Some(t) = world.tile(x, y) else { return None };
    let top = y - (t.frame_y as i32 / 18) % 2;
    let mut col = t.frame_x as i32 / 18;
    if col > 1 {
        col -= 2;
    }
    let left = x - col;
    let Some(a) = world.tile(left, top) else { return None };
    let off = a.frame_x > 0;
    let delta: i16 = if off { -36 } else { 36 };
    if forced.is_none() || forced == Some(off) {
        for (k, l) in [(left, top), (left + 1, top), (left, top + 1), (left + 1, top + 1)] {
            if let Some(t) = world.tile_mut(k, l) {
                t.frame_x += delta;
            }
        }
        if let Some(skips) = skips {
            for cell in [(left, top), (left + 1, top), (left, top + 1), (left + 1, top + 1)] {
                skips.push(cell);
            }
        }
        return Some((left, top, 2, 2)); // `:2958`
    }
    None
}

/// `Wiring.ToggleLampPost` (`Wiring.cs:2962-2984`): the 1×6 lamp post —
/// `j - frameY / 18` top, the ±18 flip on all six cells; the early-return
/// gate form. SkipWire per cell (`:2978-2981`, after its write).
fn toggle_lamp_post(
    world: &mut World,
    x: i32,
    y: i32,
    forced: Option<bool>,
    skips: Option<&mut Vec<(i32, i32)>>,
) -> Option<(i32, i32, i32, i32)> {
    let Some(t) = world.tile(x, y) else { return None };
    let top = y - t.frame_y as i32 / 18;
    let off = t.frame_x > 0;
    let delta: i16 = if off { -18 } else { 18 };
    if forced.is_some() && forced != Some(off) {
        return None;
    }
    let mut skips = skips;
    for k in top..top + 6 {
        if let Some(t) = world.tile_mut(x, k) {
            t.frame_x += delta;
        }
        if let Some(skips) = skips.as_mut() {
            skips.push((x, k));
        }
    }
    Some((x, top, 1, 6)) // `:2983` SendTileSquare(-1, i, num, 1, 6)
}

/// `Wiring.ToggleHangingLantern` (`Wiring.cs:2900-2924`): the 1×2 lantern
/// — the mod-2 row anchor, the ±18 flip on both cells. SkipWire ×2
/// (`:2917-2921`).
fn toggle_hanging_lantern(
    world: &mut World,
    x: i32,
    y: i32,
    forced: Option<bool>,
    skips: Option<&mut Vec<(i32, i32)>>,
) -> Option<(i32, i32, i32, i32)> {
    let Some(t) = world.tile(x, y) else { return None };
    let top = y - (t.frame_y as i32 / 18) % 2;
    let off = t.frame_x > 0;
    let delta: i16 = if off { -18 } else { 18 };
    if forced.is_none() || forced == Some(off) {
        for k in top..top + 2 {
            if let Some(t) = world.tile_mut(x, k) {
                t.frame_x += delta;
            }
        }
        if let Some(skips) = skips {
            skips.push((x, top));
            skips.push((x, top + 1));
        }
        return Some((x, top, 1, 2)); // `:2922`
    }
    None
}

/// `ItemID.Sets.ItemsThatShouldNotBeInInventory` (`ID/ItemID.cs:70`): the
/// hearts/stars/mana pickups, the seasonal souls and the Defender Medals —
/// the hopper never grabs them (`Wiring.cs:2692`/`:2748`). ONE copy: the
/// app hopper's old `HOPPER_BANNED` list aliases this (the keep-one rule).
pub const ITEMS_THAT_SHOULD_NOT_BE_IN_INVENTORY: &[u16] = &[
    58, 184, 1734, 1735, 1867, 1868, 3453, 3454, 3455, 4143, 5013, 6135, 6136,
];

/// `Wiring.IsHopperInRangeOf(WorldItem)` (`Wiring.cs:2690-2716`): whether
/// the drop's hitbox inflated by the hopper grab half-size (192/2 = 96 px
/// per side, `HopperGrabHitboxSize` `Wiring.cs:75`) covers an ACTIVE wired
/// chest (21/467, `tile.anyWire()` — the e20-unique [`WireState::any`]
/// helper's first consumer, research/95 §8.9). The banned-set gate runs
/// FIRST (`:2692-2695`). `ToTileCoordinates` is `(int)v >> 4` (`Utils.cs:1891-
/// 1894`, arithmetic shift); `ClampedInWorld` clamps BOTH axes against
/// `Main.maxTilesX` (`Utils.cs:1951-1954` — the C# uses maxTilesX for Y
/// too, kept verbatim). The only C# caller is `WorldItem.FindOwner`
/// (`WorldItem.cs:252`, the MP reservation refusal — a drop a hopper can
/// reach is never reserved for a distant player); that owner-scan is
/// unported (the port's items ride `net_reserved`), so this lands
/// PORTED-UNWIRED with the FindOwner follow-up (contract note).
pub fn is_hopper_in_range_of(
    world: &World,
    kind: u16,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) -> bool {
    if ITEMS_THAT_SHOULD_NOT_BE_IN_INVENTORY.contains(&kind) {
        return false; // `:2692-2695`
    }
    // `hitbox.Inflate(96, 96)` (`:2697`): X/Y −96, W/H +192; the corners
    // cast to int THEN shift (`:2698-2699`).
    let x0 = ((x as i32) - 96) >> 4;
    let y0 = ((y as i32) - 96) >> 4;
    let x1 = ((x as i32) + (w as i32) + 96) >> 4;
    let y1 = ((y as i32) + (h as i32) + 96) >> 4;
    // `ClampedInWorld()` — both axes against maxTilesX (the C# shape).
    let max = world.width - 1;
    let (x0, x1) = (x0.clamp(0, max), x1.clamp(0, max));
    let (y0, y1) = (y0.clamp(0, max), y1.clamp(0, max));
    for i in x0..=x1 {
        for j in y0..=y1 {
            let Some(t) = world.tile(i, j) else {
                continue; // the C# null-tile guard (`:2705`)
            };
            if t.active() && (t.kind == 21 || t.kind == 467) && world.wires.any(i, j) {
                return true; // `:2708-2711`
            }
        }
    }
    false
}




#[cfg(test)]
mod tests {
    use super::*;
    use crate::binio::{Reader, Writer};
    use crate::tile::{FLAG_ACTIVE, Tile};

    fn world() -> World {
        let mut w = World::new("t".into(), 64, 64);
        w.spawn_x = 20;
        w.spawn_y = 20;
        // A synthetic `World::new` starts with an empty `frame_important`
        // table; `Main.tileFrameImportant` marks the logic gate/lamp (419/420)
        // important, so the E5-4/E5-5 `SquareTileFrame` wake must skip their
        // cosmetic reframe (otherwise the gate's 0/18/36 frame is rewritten).
        w.frame_important.resize(crate::tiledata::TILE_COUNT, false);
        w.frame_important[419] = true;
        w.frame_important[420] = true;
        w
    }

    /// A pure wire tile: type 419 plus the colour bit (`Tile.wire()`).
    fn put_wire(w: &mut World, x: i32, y: i32, color: WireColor) {
        let i = w.index(x, y);
        w.tiles[i] = Tile {
            kind: 419,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        w.wires.set(x, y, color, true);
    }

    /// A device tile; in Terraria the wire sits **on the device's own tile**
    /// (the colour is a header bit), so callers add `w.wires.set(x, y, …)`.
    fn put_device(w: &mut World, x: i32, y: i32, kind: u16, frame_x: i16, frame_y: i16) {
        let i = w.index(x, y);
        w.tiles[i] = Tile {
            kind,
            frame_x,
            frame_y,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
    }

    /// S1-P-i34 — `PressurePlateHelper.DestroyPlate`
    /// (`PressurePlateHelper.cs:94-101`): a pressed weighted plate that is
    /// broken releases (the entry removed, the switch fires once via
    /// `PokeLocation`); an unpressed plate is a no-op.
    #[test]
    fn destroy_plate_releases_a_pressed_plate_and_pokes_the_switch() {
        let mut w = world();
        // A weighted plate (428) wired to a lamp so the poke has a device.
        put_device(&mut w, 10, 20, 428, 0, 0);
        let mut wiring = Wiring::new();
        wiring.press_plate(&mut w, 10, 20);
        assert!(wiring.plate_is_pressed(10, 20), "the plate is held");
        // Breaking it releases the plate and fires the switch (the teleport
        // block arms for one iteration, `PokeLocation` `:160`).
        wiring.destroy_plate(&mut w, 10, 20);
        assert!(!wiring.plate_is_pressed(10, 20), "the plate released");
        // W4-f11 lifecycle fix (fold-133): the block cleared inside the poke's
        // own `LogicGatePass` tail (`Wiring.cs:714-717`) — the C# flag lives
        // for exactly that one iteration, not beyond it.
        assert!(
            !wiring.block_player_teleportation(),
            "the gate pass cleared the one-iteration block"
        );
        // An unpressed plate is a no-op (the `TryGetValue` gate).
        wiring.set_block_player_teleportation(true);
        wiring.destroy_plate(&mut w, 10, 20);
        assert!(
            wiring.block_player_teleportation(),
            "no poke on an unpressed plate — the flag is untouched"
        );
    }

    /// c2934-c2941 — `PressurePlateHelper.PressurePlatesPressed` is a
    /// `bool[255]` per plate: a second player on the plate sets only their
    /// own bit (`MoveInto` `:118-133`) and `ResetPlayer`/`MoveAwayFrom`
    /// (`:42-49`/`:135-155`) clears only the leaving player's bit, keeping
    /// the plate pressed (no poke) while someone else still holds it.
    #[test]
    fn a_plate_stays_down_while_another_player_holds_it() {
        let mut w = world();
        put_device(&mut w, 10, 20, 428, 0, 0);
        let mut wiring = Wiring::new();
        wiring.press_plate_for(&mut w, 10, 20, 1);
        wiring.press_plate_for(&mut w, 10, 20, 2);
        assert!(wiring.plate_is_pressed(10, 20));
        assert_eq!(w.pressure_plates.len(), 1, "one entry for both players");
        wiring.release_plate_for(&mut w, 10, 20, 1);
        assert!(wiring.plate_is_pressed(10, 20), "player 2 still holds it");
        assert_eq!(w.pressure_plates.len(), 1, "still stored while held");
        assert!(
            !wiring.block_player_teleportation(),
            "no poke while another player remains on the plate"
        );
        wiring.release_player_plates(&mut w, 1);
        assert!(
            wiring.plate_is_pressed(10, 20),
            "ResetPlayer(1) leaves player 2's bit alone"
        );
        wiring.release_player_plates(&mut w, 2);
        assert!(!wiring.plate_is_pressed(10, 20), "the last bit releases it");
        assert!(w.pressure_plates.is_empty(), "the serialized store drops it");
    }

    #[test]
    fn signal_propagates_along_the_wire_and_fires_the_lamp() {
        let mut w = world();
        // The switch at (9,10) with red wire on its own tile and a line out to
        // a lit lamp (422) at (15,10) carrying the wire bit too.
        put_device(&mut w, 9, 10, 135, 0, 0);
        w.wires.set(9, 10, WireColor::Red, true);
        for x in 10..=15 {
            put_wire(&mut w, x, 10, WireColor::Red);
        }
        put_device(&mut w, 15, 10, 422, 0, 0);
        w.wires.set(15, 10, WireColor::Red, true);
        let mut wiring = Wiring::new();
        wiring.hit_switch(&mut w, 9, 10);
        assert_eq!(w.tile(15, 10).unwrap().kind, 421, "the lamp flipped");
    }

    /// S1-E-21i — `HitSwitch`'s seven Mech-28 click sites
    /// (`Wiring.cs:267`/`:272`/`:285`/`:310`/`:323`/`:339`/`:375`): each
    /// queues one click at the C#'s position, in play order; the mine (210)
    /// and the geyser (443) stay silent (`:288-295`), and a non-switch tile
    /// queues nothing. The queue draws NOTHING from the wiring stream —
    /// the pitch draw is the app's, on the caller's stage stream.
    #[test]
    fn s1_e_21i_hit_switch_queues_the_mech_clicks_per_type() {
        // The 1×1 family (`:265-267`): one click at (i*16, j*16).
        for kind in [135, 314, 423, 428, 442, 476] {
            let mut w = world();
            put_device(&mut w, 9, 10, kind, 0, 0);
            let mut wiring = Wiring::new();
            let peek = wiring.rand_mut().peek();
            wiring.hit_switch(&mut w, 9, 10);
            assert_eq!(
                wiring.take_switch_clicks(),
                vec![(9 * 16, 10 * 16)],
                "kind {kind} clicks at its own cell"
            );
            assert_eq!(wiring.rand_mut().peek(), peek, "the queue draws nothing");
            assert!(wiring.take_switch_clicks().is_empty(), "the drain empties");
        }
        // The wide switch 440 (`:270-272`): the +16/+16 far corner.
        let mut w = world();
        put_device(&mut w, 9, 10, 440, 0, 0);
        let mut wiring = Wiring::new();
        wiring.hit_switch(&mut w, 9, 10);
        assert_eq!(wiring.take_switch_clicks(), vec![(9 * 16 + 16, 10 * 16 + 16)]);
        // The lever 136 (`:275-285`): the frame flips AND the click queues.
        let mut w = world();
        put_device(&mut w, 9, 10, 136, 0, 0);
        let mut wiring = Wiring::new();
        wiring.hit_switch(&mut w, 9, 10);
        assert_eq!(w.tile_frame_y(9, 10), 18, "the lever flipped on");
        assert_eq!(wiring.take_switch_clicks(), vec![(9 * 16, 10 * 16)]);
        // The timer 144 (`:296-310`): the click queues on BOTH arms.
        for frame_y in [0, 18] {
            let mut w = world();
            put_device(&mut w, 9, 10, 144, 0, frame_y);
            let mut wiring = Wiring::new();
            wiring.hit_switch(&mut w, 9, 10);
            assert_eq!(
                wiring.take_switch_clicks(),
                vec![(9 * 16, 10 * 16)],
                "the timer clicks on frame_y {frame_y}"
            );
        }
        // The signal flag 441 / gem button 468 (`:312-323`): the click sits
        // at the clicked cell, not the derived trip corner. frame_x -18 →
        // the corner offsets (num %= 4, +i) shift the trip to (8, 10).
        for kind in [441, 468] {
            let mut w = world();
            put_device(&mut w, 9, 10, kind, -18, 0);
            let mut wiring = Wiring::new();
            wiring.hit_switch(&mut w, 9, 10);
            assert_eq!(
                wiring.take_switch_clicks(),
                vec![(9 * 16, 10 * 16)],
                "kind {kind} clicks at the clicked cell"
            );
        }
        // The large gem lock 467 (`:326-339`): ONLY the frameX/36 == 4
        // trigger variant clicks.
        let mut w = world();
        put_device(&mut w, 9, 10, 467, 4 * 36, 0);
        let mut wiring = Wiring::new();
        wiring.hit_switch(&mut w, 9, 10);
        assert_eq!(wiring.take_switch_clicks(), vec![(9 * 16, 10 * 16)]);
        let mut w = world();
        put_device(&mut w, 9, 10, 467, 0, 0);
        let mut wiring = Wiring::new();
        wiring.hit_switch(&mut w, 9, 10);
        assert!(wiring.take_switch_clicks().is_empty(), "the non-trigger variant is silent");
        // The lever 132 / detonator 411 else-arm (`:343-375`): the 2×2
        // block's anchor click. frame (0,0) → num6 = i, num7 = j.
        for kind in [132, 411] {
            let mut w = world();
            put_device(&mut w, 9, 10, kind, 0, 0);
            let mut wiring = Wiring::new();
            wiring.hit_switch(&mut w, 9, 10);
            assert_eq!(
                wiring.take_switch_clicks(),
                vec![(9 * 16, 10 * 16)],
                "kind {kind} clicks"
            );
        }
        // A non-switch tile queues nothing (`:345-348`'s early return).
        let mut w = world();
        put_device(&mut w, 9, 10, 4, 0, 0);
        let mut wiring = Wiring::new();
        wiring.hit_switch(&mut w, 9, 10);
        assert!(wiring.take_switch_clicks().is_empty());
        // The mine (210) and the geyser (443) trip silently (`:288-295` —
        // their arms carry no PlaySound).
        for kind in [210, 443] {
            let mut w = world();
            put_device(&mut w, 9, 10, kind, 0, 0);
            let mut wiring = Wiring::new();
            wiring.hit_switch(&mut w, 9, 10);
            assert!(
                wiring.take_switch_clicks().is_empty(),
                "kind {kind} is silent"
            );
        }
    }

    #[test]
    fn colours_are_isolated() {
        let mut w = world();
        put_device(&mut w, 9, 10, 135, 0, 0);
        w.wires.set(9, 10, WireColor::Red, true);
        for x in 10..=15 {
            put_wire(&mut w, x, 10, WireColor::Red);
        }
        put_device(&mut w, 15, 10, 422, 0, 0);
        w.wires.set(15, 10, WireColor::Red, true);
        // A blue lamp on a blue wire: only the red pass runs, so it stays lit.
        put_device(&mut w, 15, 12, 422, 0, 0);
        w.wires.set(15, 12, WireColor::Blue, true);
        let mut wiring = Wiring::new();
        wiring.hit_switch(&mut w, 9, 10);
        assert_eq!(w.tile(15, 10).unwrap().kind, 421, "the red line fired");
        assert_eq!(w.tile(15, 12).unwrap().kind, 422, "the blue stayed dark");
    }

    #[test]
    fn a_wire_ring_terminates() {
        // The skip set (`SkipWire`, `:845`) must stop a closed wire loop from
        // flooding forever.
        let mut w = world();
        put_device(&mut w, 9, 10, 135, 0, 0);
        w.wires.set(9, 10, WireColor::Red, true);
        // A 4×4 red ring.
        for x in 10..=14 {
            put_wire(&mut w, x, 10, WireColor::Red);
            put_wire(&mut w, x, 14, WireColor::Red);
        }
        for y in 10..=14 {
            put_wire(&mut w, 10, y, WireColor::Red);
            put_wire(&mut w, 14, y, WireColor::Red);
        }
        let mut wiring = Wiring::new();
        wiring.hit_switch(&mut w, 9, 10);
    }

    #[test]
    fn the_multi_trigger_counter_absorbs_converging_paths() {
        // Several red paths converge on one junction cell that leads to a
        // lamp: `_toProcess` (count 4, `:915-950`) absorbs the duplicate
        // arrivals so the lamp flips once and the flood terminates.
        let mut w = world();
        put_device(&mut w, 9, 10, 135, 0, 0);
        w.wires.set(9, 10, WireColor::Red, true);
        // Three parallel lines merging at (12, 10), then out to the lamp.
        for y in [9, 10, 11] {
            for x in 10..=11 {
                put_wire(&mut w, x, y, WireColor::Red);
            }
        }
        put_wire(&mut w, 12, 9, WireColor::Red);
        put_wire(&mut w, 12, 10, WireColor::Red);
        put_wire(&mut w, 12, 11, WireColor::Red);
        put_wire(&mut w, 13, 10, WireColor::Red);
        put_device(&mut w, 14, 10, 422, 0, 0);
        w.wires.set(14, 10, WireColor::Red, true);
        let mut wiring = Wiring::new();
        wiring.hit_switch(&mut w, 9, 10);
        assert_eq!(w.tile(14, 10).unwrap().kind, 421, "the signal arrived once");
    }

    #[test]
    fn the_timer_pulses_on_its_period_and_stays_armed() {
        let mut w = world();
        // Vanilla marks the timer frame-important (`Main.tileFrameImportant
        // [144] = true`, `Main.cs:7428`), so `TileFrame` dispatches
        // `TileFrameImportant`, whose switch has NO case 144 — the timer's
        // state frames (`frameY` on/off, `frameX/18` period) survive a
        // neighbour's reframe. The port marks kinds lazily at placement
        // (`edit::replace::place` -> `ensure_frame_important`), so a
        // hand-built fixture must mark it the same way.
        w.frame_important
            .resize(crate::tiledata::TILE_COUNT, false);
        w.frame_important[144] = true;
        // A 60-tick timer (frameX 0) at (10,10) with red wire on its own tile
        // and a lamp one tile out.
        put_device(&mut w, 10, 10, 144, 0, 0);
        w.wires.set(10, 10, WireColor::Red, true);
        put_wire(&mut w, 11, 10, WireColor::Red);
        put_device(&mut w, 12, 10, 422, 0, 0);
        w.wires.set(12, 10, WireColor::Red, true);
        let mut wiring = Wiring::new();
        // Switching the timer on arms the 18000-tick cooldown
        // (`HitSwitch`'s 144 branch, `:293-305`).
        wiring.hit_switch(&mut w, 10, 10);
        assert_eq!(w.tile(12, 10).unwrap().kind, 422);
        // At the first 60-multiple the mech re-trips its own wire: the lamp
        // flips.
        for _ in 0..61 {
            wiring.update(&mut w);
        }
        // The first pulse flipped the lamp. The re-trip's seed tile is
        // SkipWire'd before `HitWireSingle` (`Wiring.cs:840-858`), so case 144
        // (`HitSwitch`, which would zero frameY and pop the timer) never runs
        // on the timer's own tile; `UpdateMech` re-arms `time = 18000` and
        // the timer keeps pulsing — the vanilla perpetual timer.
        assert_eq!(w.tile(12, 10).unwrap().kind, 421, "the first pulse fired");
        assert_eq!(wiring.mechs.len(), 1, "still armed");
        for _ in 0..60 {
            wiring.update(&mut w);
        }
        assert_eq!(
            w.tile(12, 10).unwrap().kind,
            422,
            "the second pulse flipped it back"
        );
        assert_eq!(wiring.mechs.len(), 1);
    }

    #[test]
    fn check_mech_dedupes_and_caps() {
        let mut wiring = Wiring::new();
        assert!(wiring.check_mech(3, 4, 100));
        assert!(!wiring.check_mech(3, 4, 100), "the same tile re-queues");
        for i in 0..MAX_MECHS - 1 {
            wiring.check_mech(i as i32, 0, 10);
        }
        assert!(!wiring.check_mech(9_999, 9_999, 10), "the 999 cap holds");
        assert_eq!(wiring.mechs.len(), MAX_MECHS);
    }

    /// Builds a gate column: the gate tile 420 at (10, y) with `frame_y`
    /// selecting the type, `stack` lamps (419) above it at (10, y-1..), the
    /// bottom lamp wired to a switch at (9, y-stack). Returns the world.
    fn gate_world(gate_type_row: i16, stack: usize, on_frames: usize) -> (World, Wiring) {
        let mut w = world();
        // The gate: frameY = 18 * gate_type_row, frameX = 0 (off).
        put_device(&mut w, 10, 20, 420, 0, gate_type_row * 18);
        // The lamp stack above: the bottom `on_frames` lamps are on (18).
        for k in 1..=stack {
            let y = 20 - k as i32;
            let fx: i16 = if k <= on_frames { 18 } else { 0 };
            put_device(&mut w, 10, y, 419, fx, 0);
        }
        // The wire + switch hits the BOTTOM lamp (the poke entry point).
        put_device(&mut w, 9, 20 - stack as i32, 135, 0, 0);
        w.wires
            .set(9, 20 - stack as i32, WireColor::Red, true);
        w.wires
            .set(10, 20 - stack as i32, WireColor::Red, true);
        (w, Wiring::new())
    }

    fn gate_frame(w: &World) -> i32 {
        w.tile_frame_x(10, 20)
    }

    /// The wire hit on the stack's bottom lamp TOGGLES that lamp
    /// (`HitWireSingle`'s case 419) before the gate is poked — every
    /// expectation below accounts for it.
    #[test]
    fn the_and_gate_is_on_only_when_all_lamps_are_on() {
        // 3 lamps all off → the hit turns the bottom one on → 1 on → false.
        let (mut w, mut wiring) = gate_world(0, 3, 0);
        wiring.hit_switch(&mut w, 9, 17);
        wiring.logic_gate_pass(&mut w);
        assert_eq!(gate_frame(&w), 0);
        // 2 lamps pre-on + the hit turning the third on → 3 on → true.
        let (mut w, mut wiring) = gate_world(0, 3, 2);
        wiring.hit_switch(&mut w, 9, 17);
        wiring.logic_gate_pass(&mut w);
        assert_eq!(gate_frame(&w), 18);
    }

    #[test]
    fn the_or_gate_is_on_when_any_lamp_is_on() {
        let (mut w, mut wiring) = gate_world(1, 3, 0);
        wiring.hit_switch(&mut w, 9, 17);
        wiring.logic_gate_pass(&mut w);
        assert_eq!(gate_frame(&w), 18);
        // NOR: the bottom lamp pre-on, the hit turns it off → 2 on → false.
        let (mut w, mut wiring) = gate_world(3, 3, 3);
        wiring.hit_switch(&mut w, 9, 17);
        wiring.logic_gate_pass(&mut w);
        assert_eq!(gate_frame(&w), 0);
    }

    #[test]
    fn the_xor_gate_is_on_with_exactly_one_on() {
        let (mut w, mut wiring) = gate_world(4, 3, 0);
        wiring.hit_switch(&mut w, 9, 17);
        wiring.logic_gate_pass(&mut w);
        assert_eq!(gate_frame(&w), 18);
        // XNOR mirrors XOR.
        let (mut w, mut wiring) = gate_world(5, 3, 0);
        wiring.hit_switch(&mut w, 9, 17);
        wiring.logic_gate_pass(&mut w);
        assert_eq!(gate_frame(&w), 0);
    }

    #[test]
    fn the_gate_output_flip_re_trips_its_own_wire_line() {
        // Two OR gates chained by a wire line: the wire hit toggles the
        // upper gate's stack lamp (`case 419`) and pokes the gate; its
        // output flips and its own 1×1 re-trip walks the line down, toggling
        // the lower gate's stack lamp — the lower gate re-evaluates
        // (`_GatesNext`, `Wiring.cs:716-730`).
        let mut w = world();
        put_device(&mut w, 10, 20, 420, 0, 1 * 18);
        put_device(&mut w, 10, 19, 419, 0, 0);
        put_device(&mut w, 10, 30, 420, 0, 1 * 18);
        put_device(&mut w, 10, 29, 419, 18, 0);
        // The wire lies on the line INCLUDING both gate tiles (a gate's
        // re-trip floods its own tile).
        for y in 19..=30 {
            w.wires.set(10, y, WireColor::Red, true);
        }
        let mut wiring = Wiring::new();
        // The wire hit on the upper stack lamp: the toggle + the poke.
        wiring.hit_wire_single(&mut w, 10, 19);
        // A real `HitWireSingle` always runs inside `HitWire`, which clears
        // `_wireSkip` on exit (`Wiring.cs:977-978`). The direct probe leaves
        // its own `SkipWire(10,19)` (`:1064`) behind; clearing it restores the
        // invariant so the gate's re-trip flood can re-enter the lamp.
        wiring.skip.clear();
        wiring.logic_gate_pass(&mut w);
        // VERBATIM C# outcome: the gate flips on (18), its own re-trip's
        // flood walks the shared line and re-toggles the upper stack lamp
        // 18→0, which re-pokes the gate — it re-evaluates to off (0) before
        // the pass ends (`_GatesNext` → `TripWire` → the flood, `:716-730`).
        assert_eq!(w.tile_frame_x(10, 20), 0, "the gate flip-flopped off");
        assert_eq!(w.tile_frame_x(10, 19), 0, "the lamp ended off");
        // The flood walks the whole continuous wire line (through the empty
        // tiles carrying wire bits) and toggles the lower stack lamp too.
        assert_eq!(w.tile_frame_x(10, 29), 0, "the line toggled the lower lamp");
        assert_eq!(w.tile_frame_x(10, 30), 0, "the lower gate re-evaluated to off");
    }

    #[test]
    fn the_faulty_lamp_rolls_the_output() {
        // `flag6` (the poked lamp is faulty, frameX 36) makes the gate's
        // output roll `Main.rand.Next(num2) < num3` (`Wiring.cs:811`). The
        // poked faulty lamp sits on TOP of a non-empty counted stack: the
        // stack loop (`:746-760`) counts the two lamps between the gate and
        // the faulty lamp (num2 = 2, one on → num3 = 1), then stops at the
        // faulty lamp (`flag3`). `flag3` forces the gate frame to 36
        // (`:797-800`) regardless of the roll; the roll only decides whether
        // the gate is re-queued into `_GatesNext` (`:817-821`) and re-trips
        // its own 1×1 wire, toggling the probe lamp (422→421) sitting on the
        // gate's wire line.
        let build = |seed: u64| {
            let mut w = world();
            put_device(&mut w, 10, 20, 420, 0, 1 * 18); // OR gate
            put_device(&mut w, 10, 19, 419, 0, 0); // off lamp → num2 += 1
            put_device(&mut w, 10, 18, 419, 18, 0); // on lamp → num2 += 1, num3 += 1
            put_device(&mut w, 10, 17, 419, 36, 0); // poked FAULTY lamp (stack top)
            put_device(&mut w, 11, 20, 422, 0, 0); // probe lamp on the gate's wire
            w.wires.set(10, 20, WireColor::Red, true);
            w.wires.set(11, 20, WireColor::Red, true);
            let mut wiring = Wiring::new();
            wiring.seed_rand(seed);
            wiring.hit_wire_single(&mut w, 10, 17);
            wiring.logic_gate_pass(&mut w);
            (w, wiring)
        };
        // Seed 0: the first `Next(2)` is 1 → `1 < 1` false → no re-trip.
        let (w0, _) = build(0);
        assert_eq!(gate_frame(&w0), 36, "flag3 forces the broken gate frame");
        assert_eq!(w0.tile(11, 20).unwrap().kind, 422, "roll failed → no re-trip");
        // Seed 1: the first `Next(2)` is 0 → `0 < 1` true → `_GatesNext`
        // re-trips the gate's wire line and flips the probe lamp.
        let (w1, _) = build(1);
        assert_eq!(gate_frame(&w1), 36, "flag3 forces the broken gate frame");
        assert_eq!(w1.tile(11, 20).unwrap().kind, 421, "roll passed → re-trip");
    }

    #[test]
    fn c29515_the_burnt_out_gate_queues_the_smoke_poof() {
        // `Wiring.cs:824-826`: `flag7 && already-done` → `Utils.PoofOfSmoke`
        // at `(lampX, i) * 16 - (10, 10)` + `SendData(106)`; the engine queues
        // the position and the app drains the gore/dust and the broadcast.
        let mut w = world();
        put_device(&mut w, 10, 20, 420, 0, 18); // OR gate
        put_device(&mut w, 10, 19, 419, 0, 0);
        put_device(&mut w, 10, 18, 419, 18, 0);
        put_device(&mut w, 10, 17, 419, 36, 0); // faulty lamp (stack top)
        let mut wiring = Wiring::new();
        wiring.seed_rand(1); // first Next(2) == 0 → `0 < 1` → flag7 true
        wiring.gates_done.insert((10, 20), true); // already processed this pass
        wiring.check_logic_gate(&mut w, 10, 17);
        assert_eq!(
            wiring.take_logic_poofs(),
            vec![(10.0 * 16.0 - 10.0, 20.0 * 16.0 - 10.0)],
            "the burnt-out gate poofs at the gate cell * 16 - (10, 10)"
        );
        assert!(wiring.take_logic_poofs().is_empty(), "drained once");
    }

    #[test]
    fn the_wire_rolls_come_from_the_unified_random_stream() {
        // Every wiring draw is `Main.rand.Next(...)`, and `Main.rand` is a
        // `UnifiedRandom` (`Utilities/UnifiedRandom.cs`): the faulty-lamp share
        // (`Wiring.cs:811`), `Utils.SelectRandom`'s fills
        // (`:2242`/`:2251`/`:2254`/`:2429`), the cannon/firework variants
        // (`:1393`/`:1472`/`:1543`) and the trap spreads
        // (`:1888-1889`/`:2030-2031`). The port must draw from that generator,
        // not its old xorshift stand-in: a `Wiring` seeded with `seed` must roll
        // exactly what a `UnifiedRandom` seeded with the same `seed` rolls.
        let seed = 0x1234_5678u64;
        let mut w = Wiring::new();
        w.seed_rand(seed);
        let mut oracle = UnifiedRandom::new(seed as i32);
        // `Main.rand.Next(n)`: the faulty-lamp share (`:811`), the
        // `SelectRandom` fill (`:2242`) and the cannon speed (`:1393`).
        assert_eq!(w.rand_next(100), oracle.next_max(100));
        assert_eq!(w.rand_next(6), oracle.next_max(6));
        assert_eq!(w.rand_next(450), oracle.next_max(450));
        // `Main.rand.Next(lo, hi)`: the cannon speeds (`:1394-1396`) and the
        // trap spreads (`:1888-1889`/`:2030-2031`).
        assert_eq!(w.rand_next_range(85, 105), oracle.next_range(85, 105));
        assert_eq!(w.rand_next_range(-35, 11), oracle.next_range(-35, 11));
        // The floor/ceiling spread is drawn as `Next(-20, 21)`; the port writes
        // it as `Next(41) - 20`, which is the same draw (`next_range(lo, hi)`
        // == `next_max(hi - lo) + lo`).
        assert_eq!(w.rand_next(41) - 20, oracle.next_range(-20, 21));
    }

    #[test]
    fn the_overflow_marks_the_gate_broken() {
        // A lamp at frameX 36 inside the stack stops the count and marks the
        // gate's output as 36 (`:774-778`).
        let (mut w, mut wiring) = gate_world(1, 3, 2);
        w.tile_mut(10, 18).unwrap().frame_x = 36;
        wiring.hit_switch(&mut w, 9, 17);
        wiring.logic_gate_pass(&mut w);
        assert_eq!(gate_frame(&w), 36);
    }

    #[test]
    fn the_actuator_toggles_the_inactive_bit() {
        let mut w = world();
        let i = w.index(10, 10);
        w.tiles[i] = Tile {
            kind: 1,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE | FLAG_ACTUATOR;
        // The wire sits on the actuated block's own tile.
        w.wires.set(10, 10, WireColor::Red, true);
        put_device(&mut w, 9, 10, 135, 0, 0);
        w.wires.set(9, 10, WireColor::Red, true);
        // The actuation's 3x3 `SquareTileFrame` visits the switch cell and
        // dispatches `Check1x1` (`WorldGen.cs:45675-45685`), which kills a
        // 135 switch with no solid floor below; give it a support cell so the
        // second signal still has a switch to hit.
        put_device(&mut w, 9, 11, 1, 0, 0);
        let mut wiring = Wiring::new();
        wiring.hit_switch(&mut w, 9, 10);
        assert!(
            w.tile(10, 10).unwrap().flags & FLAG_INACTIVE != 0,
            "the signal actuated the block"
        );
        wiring.hit_switch(&mut w, 9, 10);
        assert!(
            w.tile(10, 10).unwrap().flags & FLAG_INACTIVE == 0,
            "the second signal restored it"
        );
    }

    #[test]
    fn the_wide_switch_trips_a_3x3_rect() {
        let mut w = world();
        // The wide switch (440) trips (9..12)×(9..12) — a lamp at (13,12) is
        // outside the rect but connected by its own wire bit through the wire
        // tile at (12,12) inside it.
        put_device(&mut w, 10, 10, 440, 0, 0);
        put_wire(&mut w, 12, 12, WireColor::Red);
        put_device(&mut w, 13, 12, 422, 0, 0);
        w.wires.set(13, 12, WireColor::Red, true);
        let mut wiring = Wiring::new();
        wiring.hit_switch(&mut w, 10, 10);
        assert_eq!(w.tile(13, 12).unwrap().kind, 421);
    }

    /// The `.trwld` v6 wire section bytes for `state` — the save-side half the
    /// tests below drive through [`WireState::write`]/[`WireState::read`].
    fn wire_bytes(state: &WireState) -> Vec<u8> {
        let mut w = Writer::new();
        state.write(&mut w);
        w.into_inner()
    }

    /// A test-side mirror of [`WireState::read`] that keeps the cells in
    /// `Vec`s, so the order *inside the buffer* stays observable (a `HashSet`
    /// would hide it).
    fn parse_sections(buf: &[u8]) -> Option<[Vec<(i32, i32)>; 4]> {
        let mut r = Reader::new(buf);
        let mut out: [Vec<(i32, i32)>; 4] = std::array::from_fn(|_| Vec::new());
        for slot in &mut out {
            let count = r.u32()?;
            for _ in 0..count {
                let x = r.i32()?;
                let y = r.i32()?;
                slot.push((x, y));
            }
        }
        Some(out)
    }

    #[test]
    fn the_wire_section_round_trips_every_colour() {
        // The save shape, per colour in `WireColor`'s declaration order: a u32
        // count + the (x, y) pairs. The origin and the negatives are the cells
        // that matter — tile coords are signed and the section must not fold
        // them into unsigned.
        let mut wires = WireState::default();
        // Red: a duplicated set (idempotent), an overwrite (set then clear) and
        // a negative cell.
        wires.set(0, 0, WireColor::Red, true);
        wires.set(0, 0, WireColor::Red, true);
        wires.set(5, 7, WireColor::Red, true);
        wires.set(5, 7, WireColor::Red, true);
        wires.set(-3, 12, WireColor::Red, true);
        wires.set(9, 9, WireColor::Red, true);
        // the overwrite: set then clear, so the cell is not saved
        wires.set(9, 9, WireColor::Red, false);
        // Blue: the origin again — one cell in two colours stays two entries,
        // exactly as the C#'s per-tile `sTileHeader` bits do (`Tile.cs:623-657`).
        wires.set(0, 0, WireColor::Blue, true);
        wires.set(-1, -1, WireColor::Blue, true);
        // Green and Yellow carry only negatives, so no colour can borrow
        // another's cells.
        wires.set(-100, -5, WireColor::Green, true);
        wires.set(7, -7, WireColor::Yellow, true);
        let buf = wire_bytes(&wires);
        // 4 u32 counts + 7 cells × (i32, i32) — 72 bytes.
        assert_eq!(buf.len(), 4 * 4 + 7 * 8);

        let restored = WireState::read(&mut Reader::new(&buf)).expect("the section parses");
        assert_eq!(restored.red, wires.red);
        assert_eq!(restored.blue, wires.blue);
        assert_eq!(restored.green, wires.green);
        assert_eq!(restored.yellow, wires.yellow);
        assert!(!restored.get(9, 9, WireColor::Red), "the overwrite is gone");
        assert!(restored.get(0, 0, WireColor::Red), "the origin survives");
        assert!(
            restored.get(0, 0, WireColor::Blue),
            "so does the second colour"
        );
        assert!(restored.get(-100, -5, WireColor::Green));
        assert!(restored.get(7, -7, WireColor::Yellow));
    }

    #[test]
    fn the_wire_section_is_byte_deterministic() {
        // `HashSet` iteration order is unspecified and salted per process, so
        // the same cell content written twice must give the same bytes — the
        // world save stays byte-identical across runs (the SHA256 guarantee the
        // visual diffs rely on). Each colour is therefore sorted by (x, y).
        let mut a = WireState::default();
        for (x, y) in [(3, 1), (-2, 5), (0, 0), (3, -1), (-2, -5)] {
            a.set(x, y, WireColor::Red, true);
        }
        a.set(4, 4, WireColor::Blue, true);
        a.set(-4, 4, WireColor::Green, true);
        a.set(4, -4, WireColor::Yellow, true);
        let bytes_a = wire_bytes(&a);
        assert_eq!(bytes_a, wire_bytes(&a), "the same state, twice");

        // The same content, inserted in the opposite order.
        let mut b = WireState::default();
        for (x, y) in [(-2, -5), (3, -1), (0, 0), (-2, 5), (3, 1)] {
            b.set(x, y, WireColor::Red, true);
        }
        b.set(4, -4, WireColor::Yellow, true);
        b.set(-4, 4, WireColor::Green, true);
        b.set(4, 4, WireColor::Blue, true);
        assert_eq!(bytes_a, wire_bytes(&b), "content, not insertion order");

        // The in-file order is (x, y) ascending, and the sections stay in
        // `WireColor`'s declaration order (Red, Blue, Green, Yellow).
        let [red, blue, green, yellow] = parse_sections(&bytes_a).expect("the section parses");
        assert_eq!(red, vec![(-2, -5), (-2, 5), (0, 0), (3, -1), (3, 1)]);
        assert_eq!(blue, vec![(4, 4)]);
        assert_eq!(green, vec![(-4, 4)]);
        assert_eq!(yellow, vec![(4, -4)]);
    }

    #[test]
    fn a_truncated_wire_section_reads_none() {
        let mut wires = WireState::default();
        for (x, y) in [(1, 2), (3, 4)] {
            wires.set(x, y, WireColor::Red, true);
        }
        wires.set(-5, -6, WireColor::Blue, true);
        wires.set(7, 8, WireColor::Green, true);
        wires.set(-9, -10, WireColor::Yellow, true);
        let buf = wire_bytes(&wires);

        // Every colour carries cells, so the whole section is needed: the full
        // buffer parses and every shorter prefix is a short read — `Reader`
        // holds its cursor on an under-run and `read` returns `None` instead of
        // handing back half a wire table.
        assert!(WireState::read(&mut Reader::new(&buf)).is_some());
        for cut in 0..buf.len() {
            assert!(
                WireState::read(&mut Reader::new(&buf[..cut])).is_none(),
                "a {cut}-byte prefix must not parse"
            );
        }
    }

    #[test]
    fn a05_0197_any_in_rect_scans_only_the_rect_cells() {
        // A05-0197: `any_in_rect` walks the rect through `get` (the same
        // cells `TripWire`'s `_wireList` build scans, `Wiring.cs:542-553`),
        // so wires elsewhere in the colour set neither match nor cost a scan.
        let mut ws = WireState::default();
        ws.set(100, 100, WireColor::Red, true);
        ws.set(5, 5, WireColor::Blue, true);
        assert!(!ws.any_in_rect(0, 0, 10, 10, WireColor::Red));
        assert!(ws.any_in_rect(0, 0, 10, 10, WireColor::Blue));
        assert!(ws.any_in_rect(95, 95, 10, 10, WireColor::Red));
        assert!(!ws.any_in_rect(100, 100, 0, 5, WireColor::Red), "empty width");
        assert!(!ws.any_in_rect(100, 100, 5, 5, WireColor::Green));
    }
}

#[cfg(test)]
mod teleport_tests {
    use super::*;
    use crate::tile::{FLAG_ACTIVE, Tile};
    use crate::tile::LiquidKind;

    fn put_device(w: &mut World, x: i32, y: i32, kind: u16, frame_x: i16, frame_y: i16) {
        let i = w.index(x, y);
        w.tiles[i] = Tile {
            kind,
            frame_x,
            frame_y,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        w.wires.set(x, y, WireColor::Red, true);
    }

    fn world() -> World {
        let mut w = World::new("t".into(), 64, 64);
        w.spawn_x = 20;
        w.spawn_y = 20;
        w
    }

    /// The teleporter pad 235 at (x, y): the frame anchors the 2×3 body; the
    /// anchor tile is the frame-derived corner.
    fn put_pad(w: &mut World, x: i32, y: i32, frame_x: i16, frame_y: i16, half_brick: bool) {
        let i = w.index(x, y);
        w.tiles[i] = Tile {
            kind: 235,
            frame_x,
            frame_y,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        if half_brick {
            w.tiles[i].flags |= crate::tile::FLAG_HALF_BRICK;
        }
        w.wires.set(x, y, WireColor::Red, true);
    }

    fn put_pump(w: &mut World, x: i32, y: i32, kind: u16, liquid: u8, lava: bool) {
        let i = w.index(x, y);
        w.tiles[i] = Tile {
            kind,
            frame_x: 18,
            frame_y: 18,
            liquid,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        if lava {
            w.tiles[i].flags |= crate::tile::FLAG_LIQUID_LAVA;
        }
        w.wires.set(x, y, WireColor::Red, true);
    }

    #[test]
    fn two_pads_register_and_emit_one_event() {
        let mut w = world();
        // The pads' frame anchors: frameX/18 picks the body column; the
        // anchor is the tile itself at frameX 0.
        put_pad(&mut w, 10, 20, 0, 0, false);
        put_pad(&mut w, 30, 24, 0, 0, false);
        // The wire line connects both pads to the tripped switch: the flood
        // must VISIT each pad tile for it to register (`Wiring.cs:1551-1577`)
        // — the trip seed (the switch) itself is SkipWire-suppressed.
        put_device(&mut w, 9, 20, 135, 0, 0);
        w.wires.set(9, 20, WireColor::Red, true);
        for x in 10..=30 {
            w.wires.set(x, 20, WireColor::Red, true);
        }
        w.wires.set(30, 21, WireColor::Red, true);
        w.wires.set(30, 22, WireColor::Red, true);
        w.wires.set(30, 23, WireColor::Red, true);
        w.wires.set(30, 24, WireColor::Red, true);
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 9, 20, 1, 1);
        let events = wiring.take_teleport_events();
        assert_eq!(events.len(), 1, "both pads registered → one teleport");
        let (a, b, blocked) = events[0];
        assert!(!blocked, "no plate/sensor set the teleport block");
        assert_eq!(a.0, 10.0);
        assert_eq!(b.0, 30.0);
    }

    #[test]
    fn the_same_pad_hit_twice_registers_once() {
        let mut w = world();
        put_pad(&mut w, 10, 20, 0, 0, false);
        // The switch at (9,20) seeds the flood (a seed cell itself is
        // SkipWire'd), so the wired pad at (10,20) is actually VISITED and
        // registered.
        put_device(&mut w, 9, 20, 135, 0, 0);
        let mut wiring = Wiring::new();
        // Two pulses hit the SAME pad: `_teleport[0]` already holds it
        // (`Wiring.cs:1558-1575` — only a different position fills [1]).
        wiring.trip_wire(&mut w, 9, 20, 1, 1);
        assert!(wiring.take_teleport_events().is_empty(), "one pad → no teleport");
        wiring.trip_wire(&mut w, 9, 20, 1, 1);
        assert!(
            wiring.take_teleport_events().is_empty(),
            "same pad again → still no teleport"
        );
    }

    #[test]
    fn close_pads_are_rejected() {
        // `Wiring.Teleport` (`Wiring.cs:3205-3208`) rejects only when the
        // pads overlap in x (|dx| < 3) AND `pad0.Y > pad1.Y - 3 && pad0.Y <
        // pad1.Y` (pad0 strictly above pad1 by less than 3 rows). pad0
        // (10,20), pad1 (12,21): 20 > 18 && 20 < 21 → rejected. The wire line
        // feeds both pads from the seed switch so both are really visited.
        let mut w = world();
        put_device(&mut w, 9, 20, 135, 0, 0);
        put_pad(&mut w, 10, 20, 0, 0, false);
        put_pad(&mut w, 12, 21, 0, 0, false);
        w.wires.set(10, 21, WireColor::Red, true);
        w.wires.set(11, 21, WireColor::Red, true);
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 9, 20, 1, 1);
        assert!(
            wiring.take_teleport_events().is_empty(),
            "overlapping pads rejected"
        );
        // Positive control (the C# rule read correctly): equal-Y pads fail
        // the strict `pad0.Y < pad1.Y` conjunct, so Teleport proceeds.
        let mut w = world();
        put_device(&mut w, 9, 20, 135, 0, 0);
        put_pad(&mut w, 10, 20, 0, 0, false);
        put_pad(&mut w, 12, 20, 0, 0, false);
        w.wires.set(11, 20, WireColor::Red, true);
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 9, 20, 1, 1);
        let events = wiring.take_teleport_events();
        assert_eq!(events.len(), 1, "same-row pads are not rejected");
        assert_eq!(events[0].0, (10.0, 20.0));
        assert_eq!(events[0].1, (12.0, 20.0));
    }

    #[test]
    fn the_half_brick_lowers_the_anchor() {
        let mut w = world();
        put_pad(&mut w, 10, 20, 0, 0, true);
        put_pad(&mut w, 30, 24, 0, 0, false);
        for x in 11..=30 {
            w.wires.set(x, 20, WireColor::Red, true);
        }
        w.wires.set(30, 21, WireColor::Red, true);
        w.wires.set(30, 22, WireColor::Red, true);
        w.wires.set(30, 23, WireColor::Red, true);
        w.wires.set(30, 24, WireColor::Red, true);
        put_device(&mut w, 9, 20, 135, 0, 0);
        w.wires.set(9, 20, WireColor::Red, true);
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 9, 20, 1, 1);
        let events = wiring.take_teleport_events();
        assert_eq!(events[0].0 .1, 20.5, "halfBrick adds 0.5 to the anchor y");
    }

    #[test]
    fn the_pump_moves_water_and_adopts_the_type() {
        let mut w = world();
        // The input pump at (10,10) over 200 water; the output pump at
        // (20,10): its 2×2 body tiles (19,9),(20,9),(19,10),(20,10) are
        // empty → the first with capacity receives the transfer and adopts
        // the water type.
        put_pump(&mut w, 10, 10, 142, 200, false);
        put_pump(&mut w, 20, 10, 143, 0, false);
        put_device(&mut w, 9, 10, 135, 0, 0);
        w.wires.set(9, 10, WireColor::Red, true);
        for x in 10..=20 {
            w.wires.set(x, 10, WireColor::Red, true);
        }
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 9, 10, 1, 1);
        let out = w.tile(19, 10).unwrap();
        assert_eq!(out.liquid, 200, "the transfer landed in the out body");
        assert_eq!(out.liquid_kind(), LiquidKind::Water, "the type adopted");
        assert_eq!(w.tile(10, 10).unwrap().liquid, 0, "the in tile emptied");
        // R-12-5 driver 4: the SquareTileFrame wakes queued in the C#'s
        // call order — the out cell (`:512`), the emptied in cell
        // (`:516`), the in tail (`:521`, fires even after the break).
        assert_eq!(
            wiring.take_pump_wakes(),
            vec![(19, 10), (10, 10), (10, 10)],
            "the three reframe sites in order"
        );
        assert!(wiring.take_pump_wakes().is_empty(), "the drain empties");
    }

    #[test]
    fn the_pump_moves_liquid_from_an_inactive_body_corner() {
        // `Wiring.XferWater` (`Wiring.cs:475-523`): the in-tile loop reads
        // `Main.tile[num, num2].liquid` directly (`:481`) — there is NO
        // `active()` gate. The 142 arm registers all four body corners
        // (`:2117-2198`), so a corner that carries liquid but is not active
        // still pushes it (the port used to skip inactive cells here). The
        // hit cell (10,10) is active with no liquid; the top-right body
        // corner (10,9) holds 150 water and is inactive — it must transfer.
        let mut w = world();
        put_pump(&mut w, 10, 10, 142, 0, false);
        put_pump(&mut w, 20, 10, 143, 0, false);
        let corner = w.index(10, 9);
        w.tiles[corner].liquid = 150;
        w.tiles[corner].flags &= !FLAG_ACTIVE; // a liquid-bearing inactive corner
        put_device(&mut w, 9, 10, 135, 0, 0);
        w.wires.set(9, 10, WireColor::Red, true);
        for x in 10..=20 {
            w.wires.set(x, 10, WireColor::Red, true);
        }
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 9, 10, 1, 1);
        assert_eq!(w.tile(19, 10).unwrap().liquid, 150, "the inactive corner moved its water");
        assert_eq!(w.tile(10, 9).unwrap().liquid, 0, "the corner emptied");
    }

    #[test]
    fn the_pump_registration_caps_at_19() {
        let mut w = world();
        // 24 input pumps (142) on one wire line at y = 20, each holding 50
        // water; the output pump (143) sits below at (10, 24), wired down
        // from the line. The trip seed is the switch at (9, 20) — a seed
        // tile is SkipWire'd, so it must not be a pump itself.
        for x in 10..34 {
            put_pump(&mut w, x, 20, 142, 50, false);
        }
        put_pump(&mut w, 10, 24, 143, 0, false);
        for y in 21..24 {
            w.wires.set(10, y, WireColor::Red, true);
        }
        put_device(&mut w, 9, 20, 135, 0, 0);
        w.wires.set(9, 20, WireColor::Red, true);
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 9, 20, 1, 1);
        // The per-pass queues cap at 19 entries (`_numInPump >= 19` /
        // `_numOutPump >= 19`, `Wiring.cs:2135` / `:2168`): 4 corners per
        // pump tile fill the in queue after 5 pumps + 3 corners of the
        // sixth.
        assert_eq!(wiring.in_pumps.len(), 19, "the in-pump queue caps at 19 entries");
        assert_eq!(wiring.out_pumps.len(), 4, "the single out pump registers its 4 corners");
        // Pumps x = 10..=14 hold those 19 entries and drain into the out
        // body (5 × 50 = 250 water; the duplicated left-corner entries are
        // already empty by then); pump x = 15 onward is never registered and
        // keeps its water.
        for x in 10..=14 {
            assert_eq!(w.tile(x, 20).unwrap().liquid, 0, "registered in pump {x} drained");
        }
        for x in 15..34 {
            assert_eq!(w.tile(x, 20).unwrap().liquid, 50, "uncapped in pump {x} keeps its water");
        }
        let out: u32 = [(9, 24), (10, 24), (9, 23), (10, 23)]
            .iter()
            .map(|&(x, y)| u32::from(w.tile(x, y).unwrap().liquid))
            .sum();
        assert_eq!(out, 250, "only the 19 registered entries transferred");
    }

    #[test]
    fn the_pump_respects_the_255_cap_and_the_type_lock() {
        // The cap: the first out-body tile holds 200 water; 100 more arrive →
        // only 55 fit (the 255 cap); the remaining 45 continue into the NEXT
        // out-body tile — the C# inner loop breaks only when the in tile
        // empties (`Wiring.cs:503-518`).
        let mut w = world();
        put_pump(&mut w, 10, 10, 142, 100, false);
        put_pump(&mut w, 20, 10, 143, 0, false);
        let i = w.index(19, 10);
        w.tiles[i].liquid = 200;
        w.tiles[i].flags |= FLAG_ACTIVE;
        put_device(&mut w, 9, 10, 135, 0, 0);
        w.wires.set(9, 10, WireColor::Red, true);
        for x in 10..=20 {
            w.wires.set(x, 10, WireColor::Red, true);
        }
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 9, 10, 1, 1);
        assert_eq!(w.tile(19, 10).unwrap().liquid, 255);
        assert_eq!(w.tile(20, 10).unwrap().liquid, 45, "the overflow continues");
        assert_eq!(w.tile(10, 10).unwrap().liquid, 0, "the in tile emptied");
        // The type lock: the whole out body holds lava → the water transfer
        // is blocked entirely.
        let mut w2 = world();
        put_pump(&mut w2, 10, 10, 142, 100, false);
        put_pump(&mut w2, 20, 10, 143, 0, false);
        for (x, y) in [(19, 10), (20, 10), (19, 9), (20, 9)] {
            let i = w2.index(x, y);
            w2.tiles[i].liquid = 200;
            w2.tiles[i].flags |= FLAG_ACTIVE | crate::tile::FLAG_LIQUID_LAVA;
        }
        put_device(&mut w2, 9, 10, 135, 0, 0);
        w2.wires.set(9, 10, WireColor::Red, true);
        for x in 10..=20 {
            w2.wires.set(x, 10, WireColor::Red, true);
        }
        let mut wiring2 = Wiring::new();
        wiring2.trip_wire(&mut w2, 9, 10, 1, 1);
        assert_eq!(w2.tile(10, 10).unwrap().liquid, 100, "the type lock holds");
    }
}

#[cfg(test)]
mod statue_tests {
    //! The statue device (`Wiring.cs:2199-2554`) plus the mushroom (349) and boulder
    //! (531) statues.

    use super::*;
    use crate::tile::{Tile, FLAG_ACTIVE, FLAG_INACTIVE};

    fn put_device(w: &mut World, x: i32, y: i32, kind: u16, frame_x: i16, frame_y: i16) {
        let i = w.index(x, y);
        w.tiles[i] = Tile {
            kind,
            frame_x,
            frame_y,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        w.wires.set(x, y, WireColor::Red, true);
    }

    /// A solid (non-top) tile at `(x, y)` — `Main.tileSolid && !Main.tileSolidTop`
    /// (`Collision.cs:3481`); kind 1 (Stone) is both.
    fn put_solid(w: &mut World, x: i32, y: i32) {
        let i = w.index(x, y);
        w.tiles[i] = Tile {
            kind: 1,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
    }

    /// The statue fixture: tile 105 at `(x, y)` whose frame encodes the style
    /// (`frameX = col * 36`, `frameY = row * 54` → style = col + row * 55), a switch
    /// one tile left on the same red line and the wire bit on the statue's own tile —
    /// in vanilla the statue sits on the wire and the flood reaches it through the
    /// neighbour walk. The body's anchor decodes to `(x, y)`, so the spawn anchor is
    /// `(x * 16 + 16, (y + 3) * 16)` (`Wiring.cs:2221-2222`).
    pub(super) fn world_with_statue_xy(style_col: i32, style_row: i32, x: i32, y: i32) -> World {
        let mut w = World::new("t".into(), 64, 64);
        let i = w.index(x, y);
        w.tiles[i] = Tile {
            kind: 105,
            frame_x: (style_col * 36) as i16,
            frame_y: (style_row * 54) as i16,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        put_device(&mut w, x - 1, y, 135, 0, 0);
        w.wires.set(x, y, WireColor::Red, true);
        w
    }

    pub(super) fn world_with_statue(style_col: i32, style_row: i32) -> World {
        world_with_statue_xy(style_col, style_row, 10, 20)
    }

    /// The anchor of the default fixture's body.
    pub(super) const ANCHOR_X: i32 = 10 * 16 + 16;
    pub(super) const ANCHOR_Y: i32 = (20 + 3) * 16;

    #[test]
    fn the_slime_statue_emits_a_blue_slime_request() {
        // The Blue Slime statue = style 4 (the second table's `case 4` →
        // `NPC.NewNPC(..., 1)` at `(num142, num143 - 12)`, `Wiring.cs:2358-2363`);
        // the col/row decode: style 4 = col 4, row 0.
        let mut w = world_with_statue(4, 0);
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 9, 20, 1, 1);
        let spawns = wiring.take_statue_spawns();
        assert_eq!(
            spawns,
            vec![StatueSpawn::Npc {
                x: ANCHOR_X,
                y: ANCHOR_Y - 12,
                npc_id: 1,
                cap_ids: &[],
                cap_x: ANCHOR_X,
                cap_y: ANCHOR_Y,
            }]
        );
        // `CheckMech(30)`: the second trip within 30 ticks is suppressed.
        wiring.trip_wire(&mut w, 9, 20, 1, 1);
        assert!(
            wiring.take_statue_spawns().is_empty(),
            "the 30-tick cooldown holds"
        );
    }

    #[test]
    fn the_eye_statue_emits_a_demon_eye_request() {
        // The Demon Eye statue = style 35 (the FIRST table's `case 35` →
        // `num145 = 2`, spawned at the verbatim `(num142, num143)` with no offset,
        // `Wiring.cs:2238-2240`) — the regression test for the old `sy - 12` anchor.
        let mut w = world_with_statue(35, 0);
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 9, 20, 1, 1);
        let spawns = wiring.take_statue_spawns();
        assert_eq!(
            spawns,
            vec![StatueSpawn::Npc {
                x: ANCHOR_X,
                y: ANCHOR_Y,
                npc_id: 2,
                cap_ids: &[],
                cap_x: ANCHOR_X,
                cap_y: ANCHOR_Y,
            }]
        );
    }

    #[test]
    fn w4_e21_the_bunny_statue_picks_540_while_the_party_is_up() {
        // The Bunny statue = style 9 (the second table's `case 9`,
        // `Wiring.cs:2376-2388`): `int type3 = 46; if (BirthdayParty.PartyIsUp)
        // type3 = 540;` — the pick happens BEFORE `CheckMech(30)`/`MechSpawn`,
        // so the request id (and therefore the bunny-group cap) follows the
        // party state at the `HitWireSingle` site. The app mirrors
        // `PartyIsUp` in through `set_party_is_up` before the step.
        let mut w = world_with_statue(9, 0);
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 9, 20, 1, 1);
        assert_eq!(
            wiring.take_statue_spawns(),
            vec![StatueSpawn::Npc {
                x: ANCHOR_X,
                y: ANCHOR_Y - 12,
                npc_id: 46,
                cap_ids: &[],
                cap_x: ANCHOR_X,
                cap_y: ANCHOR_Y,
            }],
            "no party → the plain bunny 46"
        );
        // The party comes up: the next trip (past the 30-tick cooldown) picks
        // 540 at the same verbatim anchor.
        wiring.set_party_is_up(true);
        for _ in 0..30 {
            wiring.update(&mut w);
        }
        wiring.trip_wire(&mut w, 9, 20, 1, 1);
        assert_eq!(
            wiring.take_statue_spawns(),
            vec![StatueSpawn::Npc {
                x: ANCHOR_X,
                y: ANCHOR_Y - 12,
                npc_id: 540,
                cap_ids: &[],
                cap_x: ANCHOR_X,
                cap_y: ANCHOR_Y,
            }],
            "party up → the party bunny 540"
        );
        // The party goes down: the pick returns to 46.
        wiring.set_party_is_up(false);
        for _ in 0..30 {
            wiring.update(&mut w);
        }
        wiring.trip_wire(&mut w, 9, 20, 1, 1);
        assert_eq!(
            wiring.take_statue_spawns(),
            vec![StatueSpawn::Npc {
                x: ANCHOR_X,
                y: ANCHOR_Y - 12,
                npc_id: 46,
                cap_ids: &[],
                cap_x: ANCHOR_X,
                cap_y: ANCHOR_Y,
            }],
            "party down → the plain bunny 46 again"
        );
    }

    #[test]
    fn the_heart_statue_emits_a_heart_drop_request() {
        // The Heart statue = style 37 (the second table's `case 37` →
        // `Item.NewItem(..., 58)` at `num143 - 16`, `Wiring.cs:2457-2462`), with the
        // C#'s three cap ids (58/1734/1867 — the drop stays 58).
        let mut w = world_with_statue(37, 0);
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 9, 20, 1, 1);
        let spawns = wiring.take_statue_spawns();
        assert_eq!(
            spawns,
            vec![StatueSpawn::Item {
                x: ANCHOR_X,
                y: ANCHOR_Y - 16,
                item_id: 58,
                cap_ids: &[58, 1734, 1867],
                cap_x: ANCHOR_X,
                cap_y: ANCHOR_Y,
            }]
        );
    }

    #[test]
    fn the_star_statue_emits_a_star_drop_request() {
        // The Star statue = style 2 (the second table's `case 2` →
        // `Item.NewItem(..., 184)`, `Wiring.cs:2476-2481`).
        let mut w = world_with_statue(2, 0);
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 9, 20, 1, 1);
        assert_eq!(
            wiring.take_statue_spawns(),
            vec![StatueSpawn::Item {
                x: ANCHOR_X,
                y: ANCHOR_Y - 16,
                item_id: 184,
                cap_ids: &[184, 1735, 1868],
                cap_x: ANCHOR_X,
                cap_y: ANCHOR_Y,
            }]
        );
    }

    #[test]
    fn the_unported_statue_styles_emit_nothing() {
        // The styles neither table has an arm for (`Wiring.cs:2227-2340` +
        // `:2354-2545` cover 5, 13, 30, 35, 51-82, 2, 4, 7-10, 16, 18, 23, 27, 28,
        // 34, 37, 40, 41, 42, 50, 17) — a signal on any of these is absorbed without
        // a spawn, exactly as the C# switch falls through.
        for style in [0, 1, 3, 6, 12, 33, 36, 49, 83, 110] {
            let mut w = world_with_statue(style, 0);
            let mut wiring = Wiring::new();
            wiring.trip_wire(&mut w, 9, 20, 1, 1);
            assert!(
                wiring.take_statue_spawns().is_empty(),
                "style {style} has no arm"
            );
        }
    }

    #[test]
    fn dw_1_1_the_first_table_emits_the_verbatim_ids_at_the_anchor() {
        // `Wiring.cs:2227-2340`: the fixed-id styles spawn at the verbatim
        // `(num142, num143)` — no offset — and `CheckMech(30)` gates the re-trip. The
        // row-band entries (`frameY / 54 % 3`, `:2212-2214`) prove the style decode wraps
        // past 55: col 5 row 1 = style 60, col 13 row 1 = style 68.
        for (col, row, npc_id) in [
            (5, 0, 73),
            (13, 0, 24),
            (30, 0, 6),
            (35, 0, 2),
            (52, 0, 356),
            (53, 0, 357),
            (57, 0, 377),
            (58, 0, 300),
            (60, 0, 148),
            (61, 0, 361),
            (65, 0, 490),
            (66, 0, 82),
            (67, 0, 449),
            (68, 0, 167),
            (69, 0, 480),
            (70, 0, 48),
            (72, 0, 481),
            (73, 0, 482),
            (74, 0, 430),
            (75, 0, 489),
            (76, 0, 611),
            (77, 0, 602),
            (81, 0, 673),
            (5, 1, 148),
            (13, 1, 167),
        ] {
            let mut w = world_with_statue(col, row);
            let mut wiring = Wiring::new();
            wiring.trip_wire(&mut w, 9, 20, 1, 1);
            assert_eq!(
                wiring.take_statue_spawns(),
                vec![StatueSpawn::Npc {
                    x: ANCHOR_X,
                    y: ANCHOR_Y,
                    npc_id,
                    cap_ids: &[],
                    cap_x: ANCHOR_X,
                    cap_y: ANCHOR_Y,
                }],
                "style col {col} row {row}"
            );
            // `CheckMech(num139, num138, 30)` (`:2341`) — the re-trip inside the window
            // emits nothing.
            wiring.trip_wire(&mut w, 9, 20, 1, 1);
            assert!(
                wiring.take_statue_spawns().is_empty(),
                "col {col} row {row}: the 30-tick cooldown holds"
            );
        }
    }

    #[test]
    fn dw_1_1_the_select_random_styles_roll_exactly_once() {
        // `Utils.SelectRandom(Main.rand, choices)` (`Utils.cs:2459-2462`) is ONE roll
        // into the list, taken in the style switch — before every gate. A twin wiring
        // seeded identically and advanced by hand must derive the same id and land on
        // the same stream state.
        let seed = 0x5EED_1351;
        let mut tripped = Wiring::new();
        tripped.seed_rand(seed);
        let mut w = world_with_statue(51, 0);
        tripped.trip_wire(&mut w, 9, 20, 1, 1);
        let spawns = tripped.take_statue_spawns();
        let mut manual = Wiring::new();
        manual.seed_rand(seed);
        let rolled = manual.select_random(&[299, 538]);
        assert_eq!(
            spawns,
            vec![StatueSpawn::Npc {
                x: ANCHOR_X,
                y: ANCHOR_Y,
                npc_id: rolled,
                cap_ids: &[],
                cap_x: ANCHOR_X,
                cap_y: ANCHOR_Y,
            }]
        );
        assert_eq!(
            tripped.rand, manual.rand,
            "the trigger consumed exactly one roll"
        );
        // The roll precedes the gate: a cooldown-blocked style STILL rolls
        // (`Wiring.cs:2241-2243` runs before `:2341`).
        let mut once = Wiring::new();
        once.seed_rand(seed);
        let mut w1 = world_with_statue(51, 0);
        once.trip_wire(&mut w1, 9, 20, 1, 1);
        once.take_statue_spawns();
        let mut twice = Wiring::new();
        twice.seed_rand(seed);
        let mut w2 = world_with_statue(51, 0);
        twice.trip_wire(&mut w2, 9, 20, 1, 1);
        twice.take_statue_spawns();
        twice.trip_wire(&mut w2, 9, 20, 1, 1);
        assert!(twice.take_statue_spawns().is_empty());
        assert_ne!(
            once.rand, twice.rand,
            "the blocked second hit rolled too"
        );
    }

    #[test]
    fn dw_1_1_two_statues_roll_in_the_flood_order() {
        // Two squirrel statues (style 51) on one wire line: the BFS (`Wiring.cs:837-995`)
        // reaches the left one first, so it takes the stream's first roll and the right
        // one the second — and no roll is skipped or doubled.
        let mut w = world_with_statue_xy(51, 0, 10, 20);
        let i = w.index(14, 20);
        w.tiles[i] = Tile {
            kind: 105,
            frame_x: (51 * 36) as i16,
            frame_y: 0,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        // Wire-only carriers between the two statues: a 419 lamp here would
        // run `SquareTileFrame`'s `Check2xX` on the incomplete 2×3 statue body
        // (the fixture only carries the top-left cell) and kill the second
        // statue before the flood reaches it. The test's point is the BFS
        // roll order, so plain wire bits carry the signal.
        for x in 11..=13 {
            w.wires.set(x, 20, WireColor::Red, true);
        }
        w.wires.set(14, 20, WireColor::Red, true);
        let seed = 0x51_5151;
        let mut wiring = Wiring::new();
        wiring.seed_rand(seed);
        wiring.trip_wire(&mut w, 9, 20, 1, 1);
        let spawns = wiring.take_statue_spawns();
        let mut manual = Wiring::new();
        manual.seed_rand(seed);
        let first = manual.select_random(&[299, 538]);
        let second = manual.select_random(&[299, 538]);
        assert_eq!(
            spawns,
            vec![
                StatueSpawn::Npc {
                    x: ANCHOR_X,
                    y: ANCHOR_Y,
                    npc_id: first,
                    cap_ids: &[],
                    cap_x: ANCHOR_X,
                    cap_y: ANCHOR_Y,
                },
                StatueSpawn::Npc {
                    x: 14 * 16 + 16,
                    y: ANCHOR_Y,
                    npc_id: second,
                    cap_ids: &[],
                    cap_x: 14 * 16 + 16,
                    cap_y: ANCHOR_Y,
                },
            ]
        );
        assert_eq!(wiring.rand, manual.rand, "two rolls total");
    }

    #[test]
    fn dw_1_1_style_63_carries_the_165_veto() {
        // `Wiring.cs:2277-2280`: the WallCreeper statue (164) also caps the
        // Meteor/165 population (`flag6 &= NPC.MechSpawn(165)`) — the veto is app-side,
        // so it travels with the request as a second cap id.
        let mut w = world_with_statue(63, 0);
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 9, 20, 1, 1);
        assert_eq!(
            wiring.take_statue_spawns(),
            vec![StatueSpawn::Npc {
                x: ANCHOR_X,
                y: ANCHOR_Y,
                npc_id: 164,
                cap_ids: &[164, 165],
                cap_x: ANCHOR_X,
                cap_y: ANCHOR_Y,
            }]
        );
    }

    #[test]
    fn dw_1_1_styles_64_and_71_block_when_the_body_is_solid() {
        // `Wiring.cs:2281-2284`/`:2303-2306`: the unicorn (64) and the pigron (71) carry
        // `flag7`; the gate at `:2343` (`SolidTiles(num139 - 2, num139 + 3, num138,
        // num138 + 2)`) blocks the spawn and the C# poofs instead (`:2347-2352`:
        // `PoofOfSmoke` + `SendData(106)`, carried as `BlockedPoof`) while the cooldown
        // is consumed either way.
        let mut clear = world_with_statue(64, 0);
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut clear, 9, 20, 1, 1);
        assert_eq!(
            wiring.take_statue_spawns(),
            vec![StatueSpawn::Npc {
                x: ANCHOR_X,
                y: ANCHOR_Y,
                npc_id: 86,
                cap_ids: &[],
                cap_x: ANCHOR_X,
                cap_y: ANCHOR_Y,
            }],
            "the clear body lets the unicorn through"
        );
        let mut blocked = world_with_statue(64, 0);
        put_solid(&mut blocked, 8, 21); // inside x∈[8,13], y∈[20,22]
        let mut wiring2 = Wiring::new();
        wiring2.trip_wire(&mut blocked, 9, 20, 1, 1);
        assert_eq!(
            wiring2.take_statue_spawns(),
            vec![StatueSpawn::BlockedPoof {
                cap_x: ANCHOR_X,
                cap_y: ANCHOR_Y,
                npc_id: 86,
                cap_ids: &[],
            }],
            "the body gate poofs the unicorn instead of spawning it"
        );
        wiring2.trip_wire(&mut blocked, 9, 20, 1, 1);
        assert!(
            wiring2.take_statue_spawns().is_empty(),
            "the cooldown was consumed by the blocked spawn"
        );
        // The pigron (71) shares the gate; the rect's far corner tile blocks it too.
        let mut pigron = world_with_statue(71, 0);
        put_solid(&mut pigron, 13, 22);
        let mut wiring3 = Wiring::new();
        wiring3.trip_wire(&mut pigron, 9, 20, 1, 1);
        let pigron_spawns = wiring3.take_statue_spawns();
        assert_eq!(pigron_spawns.len(), 1, "style 71: the corner tile blocks into a poof");
        assert!(
            matches!(
                pigron_spawns[0],
                StatueSpawn::BlockedPoof {
                    cap_x: ANCHOR_X,
                    cap_y: ANCHOR_Y,
                    npc_id: 170 | 180 | 171,
                    cap_ids: &[],
                }
            ),
            "style 71: the corner tile poofs the rolled pigron"
        );
    }

    #[test]
    fn the_blocked_flag7_spawn_still_consumes_its_roll() {
        // `Wiring.cs:2303-2306`: the pigron's pick rolls in the switch, the gate runs
        // afterwards — a body-blocked spawn still burns its one roll (and a
        // non-rolling style consumes none).
        let seed = 0xAB_C1;
        let mut blocked = Wiring::new();
        blocked.seed_rand(seed);
        let mut w = world_with_statue(71, 0);
        put_solid(&mut w, 8, 21);
        blocked.trip_wire(&mut w, 9, 20, 1, 1);
        let blocked_spawns = blocked.take_statue_spawns();
        assert_eq!(blocked_spawns.len(), 1, "the blocked pigron poofs");
        assert!(
            matches!(blocked_spawns[0], StatueSpawn::BlockedPoof { .. }),
            "the blocked flag7 spawn is a poof request"
        );
        let mut once = Wiring::new();
        once.seed_rand(seed);
        let mut w2 = world_with_statue(71, 0);
        once.trip_wire(&mut w2, 9, 20, 1, 1);
        assert_eq!(
            blocked.rand, once.rand,
            "the blocked pigron rolled exactly once"
        );
        let mut plain = Wiring::new();
        plain.seed_rand(seed);
        let mut w3 = world_with_statue(64, 0);
        plain.trip_wire(&mut w3, 9, 20, 1, 1);
        assert_ne!(
            blocked.rand, plain.rand,
            "style 64 consumes no roll"
        );
    }

    #[test]
    fn dw_1_1_the_select_random_styles_roll_from_their_verbatim_lists() {
        // Every first-table `SelectRandom` style (`Wiring.cs:2241-2339`) emits an id from
        // its exact C# array — style 56's four 359s are the weight — at the verbatim
        // anchor, and the same seed replays the same pick.
        let seed = 0x5E1EC7;
        for (style, choices) in [
            (51, &[299, 538][..]),
            (54, &[355, 358][..]),
            (55, &[367, 366][..]),
            (56, &[359, 359, 359, 359, 360][..]),
            (59, &[364, 362][..]),
            (62, &[487, 486, 485][..]),
            (78, &[595, 596, 599, 597, 600, 598][..]),
            (79, &[616, 617][..]),
            (80, &[671, 672][..]),
            (82, &[674, 675][..]),
        ] {
            let mut w = world_with_statue(style, 0);
            let mut wiring = Wiring::new();
            wiring.seed_rand(seed);
            wiring.trip_wire(&mut w, 9, 20, 1, 1);
            let spawns = wiring.take_statue_spawns();
            assert_eq!(spawns.len(), 1, "style {style} spawns");
            let StatueSpawn::Npc {
                x,
                y,
                npc_id,
                cap_ids,
                cap_x,
                cap_y,
            } = spawns[0]
            else {
                panic!("style {style} emits an NPC")
            };
            assert_eq!(
                (x, y, cap_x, cap_y, cap_ids),
                (ANCHOR_X, ANCHOR_Y, ANCHOR_X, ANCHOR_Y, &[][..]),
                "style {style} anchor"
            );
            assert!(choices.contains(&npc_id), "style {style} picked {npc_id}");
            let mut w2 = world_with_statue(style, 0);
            let mut wiring2 = Wiring::new();
            wiring2.seed_rand(seed);
            wiring2.trip_wire(&mut w2, 9, 20, 1, 1);
            assert_eq!(
                wiring2.take_statue_spawns(),
                spawns,
                "style {style} replays"
            );
        }
    }

    #[test]
    fn the_cooldown_blocked_first_table_style_emits_nothing() {
        // The first table's gate failure (`CheckMech(30)` false at `:2341`) leaves the
        // C# `num144` at −1 — the second switch (`:2354`) would then run, but no style
        // lives in both tables, so a cooldown-blocked style 35 emits nothing.
        let mut w = world_with_statue(35, 0);
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 9, 20, 1, 1);
        assert_eq!(wiring.take_statue_spawns().len(), 1);
        wiring.trip_wire(&mut w, 9, 20, 1, 1);
        assert!(wiring.take_statue_spawns().is_empty());
    }

    #[test]
    fn dw_1_2_the_second_table_emits_every_npc_style_at_its_verbatim_anchor() {
        // `Wiring.cs:2358-2431`/`:2395-2407`/`:2463-2476`: the second table's fixed-id
        // NPC styles with their per-arm pixel offsets (the bat −4/−6, the mimic −9/0,
        // the zombie at the plain anchor, the rest −12).
        for (style, npc_id, offset) in [
            (4, 1, (0, -12)),
            (7, 49, (-4, -6)),
            (8, 55, (0, -12)),
            (9, 46, (0, -12)),
            (10, 21, (0, 0)),
            (16, 42, (0, -12)),
            (18, 67, (0, -12)),
            (23, 63, (0, -12)),
            (27, 85, (-9, 0)),
            (42, 58, (0, -12)),
            (50, 65, (0, -12)),
        ] {
            let mut w = world_with_statue(style, 0);
            let mut wiring = Wiring::new();
            wiring.trip_wire(&mut w, 9, 20, 1, 1);
            assert_eq!(
                wiring.take_statue_spawns(),
                vec![StatueSpawn::Npc {
                    x: ANCHOR_X + offset.0,
                    y: ANCHOR_Y + offset.1,
                    npc_id,
                    cap_ids: &[],
                    cap_x: ANCHOR_X,
                    cap_y: ANCHOR_Y,
                }],
                "style {style}"
            );
        }
    }

    #[test]
    fn dw_1_2_the_bird_statue_rolls_its_kind_after_the_cap() {
        // `Wiring.cs:2426-2431`: style 28 caps on 74 while the spawn is the
        // SelectRandom roll — the roll sits INSIDE the flood, AFTER
        // `CheckMech(30)` and `NPC.MechSpawn(74)` pass (one `Main.rand.Next(3)`
        // at the statue's hit position). The engine checks the cap against the
        // app-stamped NPC snapshot (`set_npc_mech_snapshot`) and draws at the
        // same point in walk order; a blocked cap consumes no draw.
        let seed = 0xB1_1D_28;
        let mut wiring = Wiring::new();
        wiring.seed_rand(seed);
        let mut w = world_with_statue(28, 0);
        wiring.trip_wire(&mut w, 9, 20, 1, 1);
        let spawns = wiring.take_statue_spawns();
        let mut manual = Wiring::new();
        manual.seed_rand(seed);
        let rolled = manual.select_random(&[74, 297, 298]);
        assert_eq!(
            spawns,
            vec![StatueSpawn::Npc {
                x: ANCHOR_X,
                y: ANCHOR_Y - 12,
                npc_id: rolled,
                cap_ids: &[74],
                // `NPC.MechSpawn` measures from `(num142, num143)` before the
                // `-12` spawn offset (`Wiring.cs:2427`).
                cap_x: ANCHOR_X,
                cap_y: ANCHOR_Y,
            }]
        );
        assert_eq!(
            wiring.rand, manual.rand,
            "the roll is the flood's own SelectRandom draw"
        );
        // A re-trip inside the `CheckMech(30)` window requests nothing and
        // therefore draws nothing (`:2427`).
        wiring.trip_wire(&mut w, 9, 20, 1, 1);
        assert!(wiring.take_statue_spawns().is_empty());
        assert_eq!(
            wiring.rand, manual.rand,
            "the cooldown-blocked arm consumed no roll"
        );
        // The cap runs before the draw: ten live birds in the stamped snapshot
        // block the spawn AND consume no roll (`NPC.MechSpawn(74)`, `:2427`).
        let mut capped = Wiring::new();
        capped.seed_rand(seed);
        let mut pristine = Wiring::new();
        pristine.seed_rand(seed);
        let birds: Vec<(f32, f32, u16)> = (0..10)
            .map(|k| (400.0 + k as f32 * 4.0, 400.0, 74u16))
            .collect();
        capped.set_npc_mech_snapshot(birds);
        let mut w_cap = world_with_statue(28, 0);
        capped.trip_wire(&mut w_cap, 9, 20, 1, 1);
        assert!(
            capped.take_statue_spawns().is_empty(),
            "the cap blocks the bird spawn"
        );
        assert_eq!(
            capped.rand, pristine.rand,
            "the blocked cap draws no SelectRandom"
        );
    }

    #[test]
    fn dw_1_2_the_item_styles_keep_their_cap_ids_and_anchors() {
        // `Wiring.cs:2457-2486`: the three item statues — the heart and the star at
        // `num143 - 16` with their seasonal cap ids (F6: the caps are all-caps, the
        // drop stays 58/184), the bomb at `num143 - 20` — all behind `CheckMech(600)`.
        for (style, item_id, offset) in [(37, 58, -16), (2, 184, -16), (17, 166, -20)] {
            let mut w = world_with_statue(style, 0);
            let mut wiring = Wiring::new();
            wiring.trip_wire(&mut w, 9, 20, 1, 1);
            let spawns = wiring.take_statue_spawns();
            assert_eq!(spawns.len(), 1, "style {style} drops one item");
            match spawns[0] {
                StatueSpawn::Item {
                    x,
                    y,
                    item_id: id,
                    cap_ids,
                    cap_x,
                    cap_y,
                } => {
                    assert_eq!(
                        (x, y, cap_x, cap_y, id),
                        (ANCHOR_X, ANCHOR_Y + offset, ANCHOR_X, ANCHOR_Y, item_id)
                    );
                    let caps: &[i16] = match style {
                        37 => &[58, 1734, 1867][..],
                        2 => &[184, 1735, 1868][..],
                        _ => &[166][..],
                    };
                    assert_eq!(cap_ids, caps, "style {style} cap ids");
                }
                _ => panic!("style {style} emits an Item"),
            }
            // `CheckMech(600)` — the re-trip inside 600 ticks drops nothing.
            wiring.trip_wire(&mut w, 9, 20, 1, 1);
            assert!(
                wiring.take_statue_spawns().is_empty(),
                "style {style}: the 600-tick cooldown holds"
            );
        }
    }

    #[test]
    fn dw_1_2_style_34_rewrites_the_2x3_mushroom_body() {
        // `Wiring.cs:2432-2450`: the body becomes tile 349 with
        // `frameX = col * 18 + 216`, `frameY = row * 18` — written whether or not the
        // body tiles are active (the C# has no guard), and nothing spawns.
        let mut w = world_with_statue(34, 0);
        for col in 0..2 {
            for row in 0..3 {
                if (col, row) == (0, 0) {
                    continue; // the wired statue cell keeps its kind 105
                }
                let i = w.index(10 + col, 20 + row);
                w.tiles[i] = Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
                // The non-wired body cells may even be actuated (`CanKillTile`
                // refuses them) — the C# rewrite ignores that.
                w.tiles[i].flags |= FLAG_INACTIVE;
            }
        }
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 9, 20, 1, 1);
        assert!(
            wiring.take_statue_spawns().is_empty(),
            "the swap spawns nothing"
        );
        for col in 0..2i32 {
            for row in 0..3i32 {
                let tile = w.tile(10 + col, 20 + row).unwrap();
                assert_eq!(tile.kind, 349, "col {col} row {row} kind");
                assert_eq!(
                    tile.frame_x,
                    (col * 18 + 216) as i16,
                    "col {col} row {row} frameX"
                );
                assert_eq!(
                    tile.frame_y,
                    (row * 18) as i16,
                    "col {col} row {row} frameY"
                );
            }
        }
    }

    #[test]
    fn dw_1_2_the_teleport_statues_emit_their_rosters() {
        // `Wiring.cs:2488-2543`: `CheckMech(300)` and the roster travel with the request
        // — the collection (≤50, index order) and the single roll are app-side.
        for (style, roster) in [(40, TELEPORT_ROSTER_A), (41, TELEPORT_ROSTER_B)] {
            let mut w = world_with_statue(style, 0);
            let mut wiring = Wiring::new();
            wiring.trip_wire(&mut w, 9, 20, 1, 1);
            assert_eq!(
                wiring.take_statue_spawns(),
                vec![StatueSpawn::Teleport {
                    x: ANCHOR_X,
                    y: ANCHOR_Y,
                    roster,
                }],
                "style {style}"
            );
            wiring.trip_wire(&mut w, 9, 20, 1, 1);
            assert!(
                wiring.take_statue_spawns().is_empty(),
                "style {style}: the 300-tick cooldown holds"
            );
        }
    }

    #[test]
    fn dw_1_2_the_hornet_and_shark_statues_gate_on_their_body_tiles() {
        // `Wiring.cs:2395-2407` (style 16, the 3×2 rect: the inclusive
        // `SolidTiles(x-1, x+1, y, y+1)`) and `:2463-2475` (style 50, the wide
        // rect): a solid tile inside the rect blocks the spawn and the C#
        // poofs instead (`:2403-2405`/`:2471-2473`, carried as `BlockedPoof`).
        for style in [16, 50] {
            let mut clear = world_with_statue(style, 0);
            let mut wiring = Wiring::new();
            wiring.trip_wire(&mut clear, 9, 20, 1, 1);
            assert_eq!(
                wiring.take_statue_spawns().len(),
                1,
                "style {style} spawns over a clear body"
            );
            let mut blocked = world_with_statue(style, 0);
            put_solid(&mut blocked, 9, 21); // inside both rects
            let mut wiring2 = Wiring::new();
            wiring2.trip_wire(&mut blocked, 9, 20, 1, 1);
            let spawns = wiring2.take_statue_spawns();
            assert_eq!(spawns.len(), 1, "style {style}: the blocked spawn poofs");
            assert!(
                matches!(
                    spawns[0],
                    StatueSpawn::BlockedPoof {
                        cap_x: ANCHOR_X,
                        cap_y: ANCHOR_Y,
                        ..
                    }
                ),
                "style {style}: BlockedPoof at the body anchor"
            );
        }
    }

    #[test]
    fn dw_1_3_the_mushroom_statue_flips_frame_x_by_216() {
        // `Wiring.cs:2555-2583`: the anchor decodes from `frameY / 18 % 3` and
        // `frameX / 18` (folded to 0/1); the off state (frameX = col * 18 + 216)
        // flips to the on state (−216) and back, over the whole 2×3 body.
        let mut w = World::new("t".into(), 64, 64);
        put_device(&mut w, 9, 20, 135, 0, 0);
        for row in 0..3i32 {
            for col in 0..2i32 {
                let i = w.index(10 + col, 20 + row);
                w.tiles[i] = Tile {
                    kind: 349,
                    frame_x: (col * 18 + 216) as i16,
                    frame_y: (row * 18) as i16,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.wires.set(10, 20, WireColor::Red, true);
        let mut wiring = Wiring::new();
        wiring.hit_wire_single(&mut w, 10, 20);
        for row in 0..3i32 {
            for col in 0..2i32 {
                assert_eq!(
                    w.tile(10 + col, 20 + row).unwrap().frame_x,
                    (col * 18) as i16,
                    "col {col} row {row} flipped on"
                );
                // `Wiring.SkipWire` over the 2×3 (`:2565-2570`).
                assert!(
                    wiring.skip.contains(&(10 + col, 20 + row)),
                    "SkipWire covered ({}, {})",
                    10 + col,
                    20 + row
                );
            }
        }
        // A non-anchor cell (frameX 18) decodes the same anchor and flips back.
        let mut wiring2 = Wiring::new();
        wiring2.hit_wire_single(&mut w, 11, 20);
        for row in 0..3i32 {
            for col in 0..2i32 {
                assert_eq!(
                    w.tile(10 + col, 20 + row).unwrap().frame_x,
                    (col * 18 + 216) as i16,
                    "col {col} row {row} flipped off"
                );
            }
        }
    }

    #[test]
    fn dw_1_3_the_boulder_statue_requests_the_99_projectile() {
        // `Wiring.cs:2068-2087`: the anchor decodes from the 2×2 frame (`frameX / 36`,
        // `frameY / 54`), `CheckMech(900)` then the request at
        // `((num89 + 1) * 16, num90 * 16 + 28)` — projectile 99, damage 70,
        // knockback 10, velocity (0, 0) are the app's spawn constants.
        for (frame_x, expected_x) in [(0, 11 * 16), (18, 10 * 16)] {
            let mut w = World::new("t".into(), 64, 64);
            let i = w.index(10, 20);
            w.tiles[i] = Tile {
                kind: 531,
                frame_x,
                frame_y: 0,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
            put_device(&mut w, 9, 20, 135, 0, 0);
            w.wires.set(10, 20, WireColor::Red, true);
            let mut wiring = Wiring::new();
            wiring.trip_wire(&mut w, 9, 20, 1, 1);
            assert_eq!(
                wiring.take_statue_spawns(),
                vec![StatueSpawn::Boulder {
                    x: expected_x,
                    y: 20 * 16 + 28,
                }],
                "frameX {frame_x}"
            );
            wiring.trip_wire(&mut w, 9, 20, 1, 1);
            assert!(
                wiring.take_statue_spawns().is_empty(),
                "the 900-tick cooldown holds"
            );
        }
    }

    #[test]
    fn the_statue_body_lands_in_the_skip_set_and_fires_once() {
        // `Wiring.cs:2215-2220`: the 2×3 body is SkipWire'd, so a wire that reaches two
        // of its cells fires the device once. The skip set is only observable on a
        // direct `HitWireSingle` — the flood clears it when the pass ends.
        let mut w = world_with_statue(35, 0);
        w.wires.set(11, 20, WireColor::Red, true);
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 9, 20, 1, 1);
        assert_eq!(wiring.take_statue_spawns().len(), 1, "one spawn per flood");
        let mut w2 = world_with_statue(35, 0);
        w2.wires.set(11, 20, WireColor::Red, true);
        let mut wiring2 = Wiring::new();
        wiring2.hit_wire_single(&mut w2, 10, 20);
        for row in 0..3i32 {
            for col in 0..2i32 {
                assert!(
                    wiring2.skip.contains(&(10 + col, 20 + row)),
                    "SkipWire covered ({}, {})",
                    10 + col,
                    20 + row
                );
            }
        }
    }

    #[test]
    fn the_solid_tiles_bounds_block_the_body_gate() {
        // `Collision.cs:3457-3472`: the out-of-range rects count as solid. Left of the
        // world (`startX < 0`) and within 40 tiles of the floor (`endY >= maxTilesY -
        // 40` = 24 on a 64-tall world) both block the styles-64/71 gate.
        // The left edge needs a direct `HitWireSingle` — the flood's `[2, max-2]`
        // bounds (`Wiring.cs:886-889`) never reach a body at column 1.
        let mut left = world_with_statue_xy(64, 0, 1, 20);
        let mut wiring = Wiring::new();
        wiring.hit_wire_single(&mut left, 1, 20);
        assert_eq!(
            wiring.take_statue_spawns(),
            vec![StatueSpawn::BlockedPoof {
                cap_x: 1 * 16 + 16,
                cap_y: (20 + 3) * 16,
                npc_id: 86,
                cap_ids: &[],
            }],
            "the left edge counts as solid (the blocked spawn poofs)"
        );
        let mut near_floor = world_with_statue_xy(64, 0, 10, 21);
        let mut wiring2 = Wiring::new();
        wiring2.trip_wire(&mut near_floor, 9, 21, 1, 1);
        assert_eq!(
            wiring2.take_statue_spawns().len(),
            1,
            "endY 23 is inside the bound"
        );
        let mut at_floor = world_with_statue_xy(64, 0, 10, 22);
        let mut wiring3 = Wiring::new();
        wiring3.trip_wire(&mut at_floor, 9, 22, 1, 1);
        let floor_spawns = wiring3.take_statue_spawns();
        assert_eq!(floor_spawns.len(), 1, "endY 24 hits the maxTilesY - 40 bound");
        assert!(
            matches!(
                floor_spawns[0],
                StatueSpawn::BlockedPoof { cap_y, .. } if cap_y == (22 + 3) * 16
            ),
            "the out-of-range rect poofs the spawn"
        );
    }

    #[test]
    fn the_actuated_solid_tile_does_not_block_the_body_gate() {
        // `Collision.cs:3481`: `active() && !inActive()` — an actuated solid tile is
        // invisible to the gate.
        let mut w = world_with_statue(64, 0);
        put_solid(&mut w, 8, 21);
        let i = w.index(8, 21);
        w.tiles[i].flags |= FLAG_INACTIVE;
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 9, 20, 1, 1);
        assert_eq!(
            wiring.take_statue_spawns().len(),
            1,
            "the actuated block does not count"
        );
    }

    #[test]
    fn a05_0104_style_34_mushroom_statue_queues_animation_and_tile_square() {
        // `Wiring.cs:2444-2448`: after the 2×3 rewrite to tile 349,
        // `Animation.NewTemporaryAnimation(0, 349, num139, num138)` always
        // runs; the host also sends `SendTileSquare(-1, num139, num138, 2, 3)`.
        let mut w = world_with_statue(34, 0);
        let mut host = Wiring::new();
        host.set_net_mode(2);
        host.seed_rand(1);
        host.trip_wire(&mut w, 9, 20, 1, 1);
        assert_eq!(
            host.take_temporary_animations(),
            vec![TemporaryAnimationRequest {
                animation_type: 0,
                tile_type: 349,
                x: 10,
                y: 20,
                relay: false,
            }]
        );
        assert_eq!(host.take_tile_square_echoes(), vec![(10, 20, 2, 3)]);

        // Single-player: `Main.netMode != 2`, so the animation still queues
        // and no net echo is emitted.
        let mut w_sp = world_with_statue(34, 0);
        let mut sp = Wiring::new();
        sp.seed_rand(1);
        sp.trip_wire(&mut w_sp, 9, 20, 1, 1);
        assert_eq!(sp.take_temporary_animations().len(), 1);
        assert!(sp.take_tile_square_echoes().is_empty());
    }

    #[test]
    fn a05_0198_style_28_cap_sees_pending_birds_in_the_same_flood() {
        // `Wiring.cs:2426-2431`: the style-28 `NPC.MechSpawn(74)` reads the
        // live `Main.npc` list, and `NPC.NewNPC` spawns the rolled bird inline.
        // Nine birds far away pass the global cap once; the first statue's
        // bird becomes the 10th and blocks a second style-28 statue later in
        // the SAME flood — before any `SelectRandom` draw.
        let mut w = world_with_statue_xy(28, 0, 10, 20);
        let i = w.index(14, 20);
        w.tiles[i] = Tile {
            kind: 105,
            frame_x: (28 * 36) as i16,
            frame_y: 0,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        for x in 11..=13 {
            w.wires.set(x, 20, WireColor::Red, true);
        }
        w.wires.set(14, 20, WireColor::Red, true);
        let seed = 0x28_B1_2D;
        let mut wiring = Wiring::new();
        wiring.seed_rand(seed);
        let far: Vec<(f32, f32, u16)> =
            (0..9).map(|k| (1500.0 + k as f32 * 4.0, 1500.0, 74u16)).collect();
        wiring.set_npc_mech_snapshot(far);
        wiring.trip_wire(&mut w, 9, 20, 1, 1);
        let spawns = wiring.take_statue_spawns();
        assert_eq!(
            spawns,
            vec![StatueSpawn::Npc {
                x: ANCHOR_X,
                y: ANCHOR_Y - 12,
                npc_id: {
                    let mut manual = Wiring::new();
                    manual.seed_rand(seed);
                    manual.select_random(&[74, 297, 298])
                },
                cap_ids: &[74],
                cap_x: ANCHOR_X,
                cap_y: ANCHOR_Y,
            }],
            "the first bird spawns; the second statue is blocked by the live cap"
        );
        let mut manual = Wiring::new();
        manual.seed_rand(seed);
        let _ = manual.select_random(&[74, 297, 298]);
        assert_eq!(wiring.rand, manual.rand, "the blocked second statue draws nothing");
        assert_eq!(wiring.npc_snapshot.len(), 10, "the pending bird joined the snapshot");
    }
}

#[cfg(test)]
mod actuation_tests {
    //! The `DeActive`/`ReActive` actuation (`Wiring.cs:3278-3316`) and the
    //! `CanKillTile` anchor slice (`WorldGen.cs:62816-62929`).

    use super::*;
    use crate::tile::{FLAG_ACTUATOR, FLAG_ACTIVE, FLAG_INACTIVE, Tile};

    fn world() -> World {
        World::new("t".into(), 64, 64)
    }

    fn put(w: &mut World, x: i32, y: i32, kind: u16) {
        let i = w.index(x, y);
        w.tiles[i] = Tile {
            kind,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
    }

    /// An actuator-carrying, wire-hit tile with a switch trigger to its
    /// left, wired on its own cell (the colour is a header bit in the C#).
    fn put_actuated(w: &mut World, x: i32, y: i32, kind: u16) {
        put(w, x, y, kind);
        let i = w.index(x, y);
        w.tiles[i].flags |= FLAG_ACTUATOR;
        w.wires.set(x, y, WireColor::Red, true);
        put(w, x - 2, y, 135);
        w.wires.set(x - 2, y, WireColor::Red, true);
        w.wires.set(x - 1, y, WireColor::Red, true);
    }

    fn trip(w: &mut World, x: i32, y: i32) -> Wiring {
        let mut wiring = Wiring::new();
        wiring.hit_switch(w, x - 2, y);
        wiring
    }

    #[test]
    fn the_actuated_block_loses_and_regains_solidity() {
        let mut w = world();
        put_actuated(&mut w, 10, 20, 1);
        let mut wiring = trip(&mut w, 10, 20);
        assert!(
            w.tile(10, 20).unwrap().flags & FLAG_INACTIVE != 0,
            "`DeActive` set the inactive bit"
        );
        assert!(wiring.take_actuation_drops().is_empty());
        // The re-trip runs `ReActive`.
        let mut wiring = Wiring::new();
        wiring.hit_switch(&mut w, 8, 20);
        assert!(
            w.tile(10, 20).unwrap().flags & FLAG_INACTIVE == 0,
            "`ReActive` cleared the bit"
        );
    }

    #[test]
    fn the_not_really_solid_and_exception_kinds_refuse() {
        // `NotReallySolid` {387, 388, 10} (`TileID.cs:359`) and the
        // `DeActive` exception set {314, 379, 386-389, 476} (`:3287-3295`).
        for kind in [10, 387, 314, 386, 476] {
            let mut w = world();
            put_actuated(&mut w, 10, 20, kind);
            trip(&mut w, 10, 20);
            assert!(
                w.tile(10, 20).unwrap().flags & FLAG_INACTIVE == 0,
                "kind {kind} never actuates"
            );
        }
    }

    #[test]
    fn the_lihzahrd_brick_226_is_guarded_below_the_surface() {
        // `:3280`: tile 226 (`TileID.LihzahrdBrick`, `TileID.cs:889` — NOT the
        // Plantera bulb, which is 238, `TileID.cs:913`) below `Main.worldSurface`
        // before `NPC.downedPlantBoss` never actuates.
        let mut w = world();
        w.world_surface = 30.0;
        put_actuated(&mut w, 10, 40, 226);
        trip(&mut w, 10, 40);
        assert!(
            w.tile(10, 40).unwrap().flags & FLAG_INACTIVE == 0,
            "the guarded tile 226 refuses"
        );
        // Above the surface tile 226 actuates like anything else.
        let mut w = world();
        w.world_surface = 30.0;
        put_actuated(&mut w, 10, 20, 226);
        trip(&mut w, 10, 20);
        assert!(w.tile(10, 20).unwrap().flags & FLAG_INACTIVE != 0);
    }

    #[test]
    fn the_tile_under_a_chest_never_actuates() {
        // `PreventsActuationUnder` {21, ...} (`TileID.cs:313`): the chest
        // above holds the block.
        let mut w = world();
        put_actuated(&mut w, 10, 21, 1);
        put(&mut w, 10, 20, 21);
        trip(&mut w, 10, 21);
        assert!(
            w.tile(10, 21).unwrap().flags & FLAG_INACTIVE == 0,
            "the chest blocks the actuation"
        );
    }

    #[test]
    fn the_tree_trunk_anchor_refuses_can_kill_tile() {
        // `IsATreeTrunk` above (`:62850`): the tile under a trunk
        // cannot kill, so it cannot actuate.
        let mut w = world();
        put_actuated(&mut w, 10, 21, 1);
        put(&mut w, 10, 20, 5);
        trip(&mut w, 10, 21);
        assert!(w.tile(10, 21).unwrap().flags & FLAG_INACTIVE == 0);
    }

    #[test]
    fn actuating_under_a_registered_object_pops_it() {
        // The `SquareTileFrame(resetFrame: false)` tail: the work bench
        // (18) on top of the actuated block loses its anchor and pops —
        // the drop queues as an event (`registry::tile_drop(18)`).
        let mut w = world();
        w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        put_actuated(&mut w, 10, 21, 1);
        put(&mut w, 10, 20, 18);
        put(&mut w, 11, 20, 18);
        let mut wiring = trip(&mut w, 10, 21);
        assert!(w.tile(10, 20).unwrap().flags & FLAG_ACTIVE == 0, "the bench popped");
        let drops = wiring.take_actuation_drops();
        assert!(drops.iter().any(|d| d.tile_kind == 18), "the bench drop queued");
    }

    #[test]
    fn c3179_a_boulder_actuates_unless_a_buried_container_blocks_it() {
        // `WorldGen.CanKillTile` `:62886-62890`: `TileID.Sets.Boulders[type] &&
        // CheckBoulderChest(i, j)` refuses — a plain boulder is killable and
        // actuates; one with a container above either column does not.
        // The boulder is a complete 2x2 body on a floor: `DeActive`'s
        // `SquareTileFrame` dispatches `Check2x2` (`WorldGen.cs:48865-49038`),
        // which destroys an incomplete 2x2 body.
        let put_boulder = |w: &mut World| {
            put_actuated(w, 10, 20, 138);
            for (dx, dy) in [(1, 0), (0, 1), (1, 1)] {
                put(w, 10 + dx, 20 + dy, 138);
                let i = w.index(10 + dx, 20 + dy);
                w.tiles[i].frame_x = (dx * 18) as i16;
                w.tiles[i].frame_y = (dy * 18) as i16;
            }
            put(w, 10, 22, 1);
            put(w, 11, 22, 1);
        };
        let mut w = world();
        put_boulder(&mut w);
        trip(&mut w, 10, 20);
        assert!(
            w.tile(10, 20).unwrap().flags & FLAG_INACTIVE != 0,
            "a bare boulder actuates"
        );
        // `CheckBoulderChest` (`WorldGen.cs:49277-49296`) scans the two cells
        // above the 2×2 origin; a chest over the RIGHT column (not directly
        // above the actuated cell) still refuses. `DeActive` consults
        // `CanKillTile` only when the cell directly above is active
        // (`Wiring.cs:3297`), so a non-preventing stone block carries the gate.
        let mut w = world();
        put_boulder(&mut w);
        put(&mut w, 10, 19, 1);
        put(&mut w, 11, 19, 21);
        trip(&mut w, 10, 20);
        assert!(
            w.tile(10, 20).unwrap().flags & FLAG_INACTIVE == 0,
            "a boulder with a buried container refuses"
        );
    }

    #[test]
    fn c3179_the_teleporter_refuses_actuation_when_a_column_has_a_blocker() {
        // `WorldGen.CanKillTile` `:62900-62913` (`case 235`): a blocker above
        // any of the teleporter's three columns refuses.
        // `Check3x1` (`WorldGen.cs:49602-49676`) requires the complete 3x1
        // frame grid (0/18/36) and a solid floor under all three columns.
        let put_teleporter = |w: &mut World| {
            put_actuated(w, 10, 20, 235);
            for k in 1..3i32 {
                put(w, 10 + k, 20, 235);
                let i = w.index(10 + k, 20);
                w.tiles[i].frame_x = (k * 18) as i16;
            }
            for k in 0..3 {
                put(w, 10 + k, 21, 1);
            }
        };
        let mut w = world();
        put_teleporter(&mut w);
        trip(&mut w, 10, 20);
        assert!(
            w.tile(10, 20).unwrap().flags & FLAG_INACTIVE != 0,
            "a bare 3×1 teleporter actuates"
        );
        let mut w = world();
        put_teleporter(&mut w);
        // Column 3 of the 3×1 teleporter (x 10..12): a chest sits over the
        // far column, not over the actuated cell itself. The active
        // non-preventing stone directly above the actuated cell carries
        // `DeActive`'s above-gate to `CanKillTile` (`Wiring.cs:3297`).
        put(&mut w, 10, 19, 1);
        put(&mut w, 12, 19, 21);
        trip(&mut w, 10, 20);
        assert!(
            w.tile(10, 20).unwrap().flags & FLAG_INACTIVE == 0,
            "the teleporter's third column blocker refuses"
        );
    }
}

#[cfg(test)]
mod trap_tests {
    //! The case-137 trap emission (`Wiring.cs:1764-2056`).

    use super::*;
    use crate::tile::{FLAG_ACTIVE, Tile};

    fn world() -> World {
        World::new("t".into(), 64, 64)
    }

    fn put_trap(w: &mut World, x: i32, y: i32, frame_x: i16, frame_y: i16) {
        let i = w.index(x, y);
        w.tiles[i] = Tile {
            kind: 137,
            frame_x,
            frame_y,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        // The trigger runs through a switch two tiles left — the flood seeds
        // are `SkipWire`-suppressed, so the trap itself cannot be the trip
        // source (the statue fixture's lesson).
        let si = w.index(x - 2, y);
        w.tiles[si] = Tile {
            kind: 135,
            ..Default::default()
        };
        w.tiles[si].flags |= FLAG_ACTIVE;
        w.wires.set(x - 2, y, WireColor::Red, true);
        w.wires.set(x - 1, y, WireColor::Red, true);
        w.wires.set(x, y, WireColor::Red, true);
    }

    #[test]
    fn the_dart_trap_fires_the_verbatim_shot() {
        // Variant 0 (frameY 0 = the dart trap), frameX 18 → the +1 X
        // direction: projectile 98, damage 20, speed 12, the +10 px spawn
        // offset (`Wiring.cs:1772-1811`).
        let mut w = world();
        put_trap(&mut w, 10, 20, 18, 0);
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        let reqs = wiring.take_trap_requests();
        assert_eq!(reqs.len(), 1);
        match reqs[0] {
            TrapRequest::Shot {
                x,
                y,
                vx,
                vy,
                kind,
                damage,
            } => {
                assert_eq!((kind, damage), (98, 20));
                assert_eq!(vx, 12.0);
                assert_eq!(vy, 0.0);
                assert_eq!(x, 10.0 * 16.0 + 8.0 + 10.0);
                assert_eq!(y, 20.0 * 16.0 + 8.0);
            }
            _ => panic!("the dart variant emits a Shot"),
        }
    }

    #[test]
    fn the_trap_variants_map_verbatim() {
        // The floor table (`Wiring.cs:1772-1811` / `:1894-1926`) and the wall
        // negatives (`:1929-1976`), with the C# names (`ProjectileID.cs`):
        // 1 → 184 PoisonDartTrap/40/12, 2 → 187 FlamethrowerTrap/40/5,
        // 5 → 980 VenomDartTrap/30/12 (`:922`/`:928`/`:2514`), 4 → 186
        // SpearTrap/60/8, −10/−9/−8 → 98/184/187 at the fixed +10/±2 px
        // offset. frameX 72 fires the dart family downward (≥72 → +1 Y);
        // the spear arm decodes `frameX / 18` slots.
        for (frame_y, kind, damage, speed) in
            [(18, 184, 40, 12.0), (36, 187, 40, 5.0), (90, 980, 30, 12.0)]
        {
            let mut w = world();
            put_trap(&mut w, 10, 20, 72, frame_y);
            let mut wiring = Wiring::new();
            wiring.trip_wire(&mut w, 8, 20, 1, 1);
            let reqs = wiring.take_trap_requests();
            match reqs[0] {
                TrapRequest::Shot { vy, kind: k, damage: d, .. } => {
                    assert_eq!((k, d), (kind, damage));
                    assert_eq!(vy, speed, "frameY {frame_y} fires downward");
                }
                _ => panic!("variant frameY {frame_y} emits a Shot"),
            }
        }
        // The spear trap (variant 4, frameY 72): 186/60 with the ±18 px
        // offset and the speed-8 slot decode (`:1894-1926`).
        let mut w = world();
        put_trap(&mut w, 10, 20, 36, 72);
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        let reqs = wiring.take_trap_requests();
        match reqs[0] {
            TrapRequest::Shot { x, y, vx, vy, kind, damage } => {
                assert_eq!((kind, damage), (186, 60));
                // frameX 36 → slot 2 → (0, −1): upward, no X component.
                assert_eq!((vx, vy), (0.0, -8.0));
                assert_eq!(x, 10.0 * 16.0 + 8.0);
                assert_eq!(y, 20.0 * 16.0 + 8.0 - 18.0);
            }
            _ => panic!("variant 4 emits a Shot"),
        }
        // The wall-mounted negatives: frameX 18 → +1 X, the anchor at
        // `(i*16+8+10, j*16+7+2)`; the `+2` is a POSITION offset
        // (`vector3.Y += 2f`, `:1942`/`:1958`/`:1974`), so `vy = 0` — the C#
        // never assigns `speedY` on these arms (only `speedX = 12*num110`,
        // `:1937`/`:1953`/`:1969`).
        for (frame_y, kind, damage, speed) in
            [(-180, 98, 20, 12.0), (-162, 184, 40, 12.0), (-144, 187, 40, 5.0)]
        {
            let mut w = world();
            put_trap(&mut w, 10, 20, 18, frame_y);
            let mut wiring = Wiring::new();
            wiring.trip_wire(&mut w, 8, 20, 1, 1);
            let reqs = wiring.take_trap_requests();
            match reqs[0] {
                TrapRequest::Shot { x, y, vx, vy, kind: k, damage: d } => {
                    assert_eq!((k, d), (kind, damage));
                    assert_eq!(vx, speed, "frameY {frame_y} fires rightward");
                    assert_eq!(vy, 0.0, "the +2 is a position offset, not speedY");
                    assert_eq!(x, 10.0 * 16.0 + 8.0 + 10.0);
                    assert_eq!(y, 20.0 * 16.0 + 7.0 + 2.0);
                }
                _ => panic!("variant frameY {frame_y} emits a Shot"),
            }
        }
    }

    #[test]
    fn the_check_mech_cooldown_gates_the_trap() {
        // `CheckMech(200)`: the re-trip inside the window emits nothing.
        let mut w = world();
        put_trap(&mut w, 10, 20, 18, 0);
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        assert_eq!(wiring.take_trap_requests().len(), 1);
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        assert!(wiring.take_trap_requests().is_empty());
    }

    fn put_device(w: &mut World, x: i32, y: i32, kind: u16, frame_x: i16, frame_y: i16) {
        let i = w.index(x, y);
        w.tiles[i] = Tile {
            kind,
            frame_x,
            frame_y,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        // The trigger switch two tiles left, wired red (`put_trap`'s shape).
        let si = w.index(x - 2, y);
        w.tiles[si] = Tile {
            kind: 135,
            ..Default::default()
        };
        w.tiles[si].flags |= FLAG_ACTIVE;
        w.wires.set(x - 2, y, WireColor::Red, true);
        w.wires.set(x - 1, y, WireColor::Red, true);
        w.wires.set(x, y, WireColor::Red, true);
    }

    #[test]
    fn the_spear_variant_requests_the_capped_spawn() {
        // Variant 3 (frameY 54): a `Spear` request with the ±1 px spread
        // roll and the +14 px offset; the frameX 0/18 slot fires downward
        // (`Wiring.cs:1812-1893` - the cap scan runs app-side). F1: the C#'s
        // cap loop counts `type == num95` with `num95` still 0 (`:1821`), so
        // the request carries `count_kind = 0` — `ProjectileID.None`
        // (`ProjectileID.cs:554`), a kind no pool slot can hold, so the
        // app-side cap is a no-op by construction.
        let mut w = world();
        put_trap(&mut w, 10, 20, 0, 54);
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        let reqs = wiring.take_trap_requests();
        match reqs[0] {
            TrapRequest::Spear { x, y, vx, vy, damage, count_kind, cap_x, cap_y, deferred_roll } => {
                assert!(!deferred_roll, "the floor arm pre-rolls (its cap never blocks)");
                assert_eq!(damage, 40);
                assert_eq!(count_kind, 0, "F1: the floor caps on type 0");
                assert_eq!(x, 10.0 * 16.0 + 8.0);
                assert_eq!(y, 20.0 * 16.0 + 8.0 + 14.0);
                // F3: the cap anchor is `(i*16+8, j*18+8)` (`:1823`) — the
                // 18 is verbatim, distinct from the spawn point's 16.
                assert_eq!(cap_x, 10.0 * 16.0 + 8.0);
                assert_eq!(cap_y, 20.0 * 18.0 + 8.0);
                // `speedY = 4 * 1 + rand(0, 21) * 0.05` — 4..5 px/tick.
                assert!((4.0..=5.0).contains(&vy), "vy {vy}");
                // `speedX = rand(-20, 21) * 0.05` — the ±1 px spread.
                assert!((-1.0..=1.0).contains(&vx), "vx {vx}");
            }
            _ => panic!("the spear variant emits a Spear"),
        }
    }

    /// Replays the ceiling arm's two spread draws on a fresh instance seeded
    /// the same way (`Wiring.cs:2030-2031`): the `speedX` roll comes first
    /// (`Next(-20, 21)` → span 41), then `speedY` (`Next(0, 21)` → span 21).
    fn ceiling_rolls(seed: u64) -> (f32, f32) {
        let mut wiring = Wiring::new();
        wiring.seed_rand(seed);
        let sx = (wiring.rand_next(41) - 20) as f32 * 0.05;
        let sy = 4.0 + wiring.rand_next(21) as f32 * 0.05;
        (sx, sy)
    }

    #[test]
    fn dw_2_2_the_ceiling_spiky_ball_fires_twice_from_one_roll_set() {
        // Variant −7 (frameY −126): the C# runs the 1000-slot proximity cap
        // FIRST (`Wiring.cs:1984-2027`), then `if (num108 > 0)` rolls the two
        // spreads (`:2030-2031`) and spawns twice (`:2035`, the shared tail
        // `:2051-2054`) — one roll set, two identical projectiles (F2).
        // c29497: the engine evaluates the cap against the stamped pool and
        // rolls inline at hit order; a blocked cap consumes nothing.
        let mut w = world();
        put_trap(&mut w, 10, 20, 0, -126);
        let mut wiring = Wiring::new();
        wiring.seed_rand(7);
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        let reqs = wiring.take_trap_requests();
        assert_eq!(reqs.len(), 2, "F2: the ceiling fires twice");
        assert_eq!(reqs[0], reqs[1], "one roll set — the requests are identical");
        let (ex, ey) = ceiling_rolls(7);
        match reqs[0] {
            TrapRequest::Spear {
                x,
                y,
                vx,
                vy,
                damage,
                count_kind,
                cap_x,
                cap_y,
                deferred_roll,
            } => {
                assert!(!deferred_roll, "c29497: the roll is inline at hit order");
                assert_eq!((vx, vy), (ex, ey), "X then Y spread rolls");
                assert_eq!(count_kind, 185);
                assert_eq!(damage, 40);
                assert_eq!(x, 10.0 * 16.0 + 8.0);
                assert_eq!(y, 20.0 * 16.0 + 16.0 + 6.0);
                // F3: the cap anchor is `(i*16+8, j*18+8)` (`:1989`).
                assert_eq!(cap_x, 10.0 * 16.0 + 8.0);
                assert_eq!(cap_y, 20.0 * 18.0 + 8.0);
            }
            _ => panic!("the ceiling variant emits a Spear"),
        }
        // The flood consumed exactly the two spread draws, inline.
        let mut replay = Wiring::new();
        replay.seed_rand(7);
        replay.rand_next(41);
        replay.rand_next(21);
        assert_eq!(wiring.rand, replay.rand, "two inline draws");
    }

    #[test]
    fn c29497_the_ceiling_cap_blocks_at_hit_time_without_drawing() {
        // The stamped live pool (four 185 Centers within 50 px of the cap
        // anchor `(168, 368)`) exhausts the 200 base: no rolls, one untouched
        // `(0,0)` damage-0 tail Shot.
        let mut w = world();
        put_trap(&mut w, 10, 20, 0, -126);
        let mut wiring = Wiring::new();
        wiring.seed_rand(7);
        wiring.set_spiky_ball_centers(vec![(168.0, 368.0); 4]);
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        let reqs = wiring.take_trap_requests();
        assert_eq!(
            reqs,
            vec![TrapRequest::Shot {
                x: 0.0,
                y: 0.0,
                vx: 0.0,
                vy: 0.0,
                kind: 185,
                damage: 0,
            }],
            "blocked cap → only the shared-tail artifact"
        );
        let mut pristine = Wiring::new();
        pristine.seed_rand(7);
        assert_eq!(wiring.rand, pristine.rand, "a blocked cap draws nothing");
    }

    #[test]
    fn the_check_mech_cooldown_gates_the_ceiling_spiky_ball() {
        // `CheckMech(300)` (`Wiring.cs:1940`): the re-trip inside the window
        // emits nothing — both F2 requests hang off the same entry.
        let mut w = world();
        put_trap(&mut w, 10, 20, 0, -126);
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        assert_eq!(wiring.take_trap_requests().len(), 2);
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        assert!(wiring.take_trap_requests().is_empty());
    }

    #[test]
    fn the_ceiling_spear_trap_fires_straight_down() {
        // Variant −6 (frameY −108): 186 SpearTrap at the (i*16+8, j*16+16+10)
        // anchor, speed (0, 8) (`Wiring.cs:2039-2049`) - the shared tail
        // spawns it once (no F2 double on this arm).
        let mut w = world();
        put_trap(&mut w, 10, 20, 0, -108);
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        let reqs = wiring.take_trap_requests();
        assert_eq!(reqs.len(), 1);
        match reqs[0] {
            TrapRequest::Shot { x, y, vx, vy, kind, damage } => {
                assert_eq!((kind, damage), (186, 60));
                assert_eq!(x, 10.0 * 16.0 + 8.0);
                assert_eq!(y, 20.0 * 16.0 + 16.0 + 10.0);
                assert_eq!((vx, vy), (0.0, 8.0));
            }
            _ => panic!("the -6 variant emits a Shot"),
        }
    }

    #[test]
    fn the_floor_spiky_ball_spread_bounds_follow_the_direction() {
        // The per-direction spread bounds (`Wiring.cs:1888-1889`): the
        // component along the direction of travel runs at `4*dir` px/tick
        // with its roll narrowed against the direction (`Next(-20, 1)` for a
        // negative component, `Next(0, 21)` for a positive one), while the
        // sideways component only carries the ±1 px spread. frameX 54 → slot
        // 3 → (−1, 0); 36 → slot 2 → (0, −1); 72 → slot 4 → (1, 0).
        for (frame_x, vx_range, vy_range) in [
            (54, (-5.0..=-4.0), (-1.0..=1.0)),
            (36, (-1.0..=1.0), (-5.0..=-4.0)),
            (72, (4.0..=5.0), (-1.0..=1.0)),
        ] {
            let mut w = world();
            put_trap(&mut w, 10, 20, frame_x, 54);
            let mut wiring = Wiring::new();
            wiring.trip_wire(&mut w, 8, 20, 1, 1);
            let reqs = wiring.take_trap_requests();
            match reqs[0] {
                TrapRequest::Spear { vx, vy, .. } => {
                    assert!(
                        vx_range.contains(&vx),
                        "vx {vx} outside {vx_range:?} for frameX {frame_x}"
                    );
                    assert!(
                        vy_range.contains(&vy),
                        "vy {vy} outside {vy_range:?} for frameX {frame_x}"
                    );
                }
                _ => panic!("variant 3 emits a Spear"),
            }
        }
    }
}

#[cfg(test)]
mod dial_tests {
    //! The cases 356/663 (`Wiring.cs:1137-1175`).

    use super::*;
    use crate::tile::{Tile, FLAG_ACTIVE};

    fn world() -> World {
        World::new("t".into(), 64, 64)
    }

    /// A 2×3 dial (356 sundial / 663 moondial) anchored at `(x, y)`: the
    /// per-cell frames decode back to that anchor (`frameX % 36 / 18`,
    /// `frameY % 54 / 18`). A switch two tiles left feeds a red wire line
    /// into the anchor cell (the trap fixture's lesson — the flood seeds are
    /// `SkipWire`-suppressed, so the dial cannot be the trip source).
    fn put_dial(w: &mut World, x: i32, y: i32, kind: u16) {
        for dy in 0..3i32 {
            for dx in 0..2i32 {
                let i = w.index(x + dx, y + dy);
                w.tiles[i] = Tile {
                    kind,
                    frame_x: (dx * 18) as i16,
                    frame_y: (dy * 18) as i16,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        let si = w.index(x - 2, y);
        w.tiles[si] = Tile {
            kind: 135,
            ..Default::default()
        };
        w.tiles[si].flags |= FLAG_ACTIVE;
        w.wires.set(x - 2, y, WireColor::Red, true);
        w.wires.set(x - 1, y, WireColor::Red, true);
        w.wires.set(x, y, WireColor::Red, true);
    }

    #[test]
    fn dw_2_5_wire_signal_arms_the_sundial() {
        // `Wiring.cs:1137-1157`: the anchor decodes, the 2×3 SkipWire's, and
        // the gate `!fastForwardTimeToDawn && sundialCooldown == 0`
        // (`:1150-1152`) fires `Main.Sundialing()` — the same effect the use
        // path produces.
        let mut w = world();
        put_dial(&mut w, 10, 10, 356);
        let mut wiring = Wiring::new();
        wiring.hit_switch(&mut w, 8, 10);
        assert!(w.fast_forward_to_dawn, "the wire armed the sundial");
        assert!(!w.fast_forward_to_dusk);
        assert_eq!(w.sundial_cooldown, 8);
    }

    #[test]
    fn dw_2_5_wire_signal_arms_the_moondial() {
        // Case 663 (`Wiring.cs:1159-1175`) mirrors the sundial onto
        // `Main.Moondialing()`.
        let mut w = world();
        put_dial(&mut w, 10, 10, 663);
        let mut wiring = Wiring::new();
        wiring.hit_switch(&mut w, 8, 10);
        assert!(w.fast_forward_to_dusk, "the wire armed the moondial");
        assert!(!w.fast_forward_to_dawn);
        assert_eq!(w.moondial_cooldown, 8);
    }

    #[test]
    fn dw_2_5_wire_refusal_on_running_cooldown_is_a_no_op() {
        // `:1150-1152` false on the cooldown conjunct — the signal is
        // absorbed without arming or restarting anything.
        let mut w = world();
        put_dial(&mut w, 10, 10, 356);
        w.sundial_cooldown = 3;
        let mut wiring = Wiring::new();
        wiring.hit_switch(&mut w, 8, 10);
        assert!(!w.fast_forward_to_dawn);
        assert_eq!(w.sundial_cooldown, 3, "the cooldown was not touched");
    }

    #[test]
    fn dw_2_5_wire_refusal_while_fast_forwarding_is_a_no_op() {
        // `:1150-1152` false on the `fastForwardTimeToDawn` conjunct — the
        // running dial is never restarted by a wire signal.
        let mut w = world();
        put_dial(&mut w, 10, 10, 356);
        w.fast_forward_to_dawn = true;
        let mut wiring = Wiring::new();
        wiring.hit_switch(&mut w, 8, 10);
        assert!(w.fast_forward_to_dawn, "the running dial continues");
        assert_eq!(w.sundial_cooldown, 0, "no cooldown was started");
    }

    #[test]
    fn dw_2_5_non_anchor_dial_cell_fires_via_wire() {
        // The frame decode (`:1139-1141`): a signal hitting the frameX-18
        // cell (anchor offset +1) still resolves the (10, 10) anchor, and the
        // whole 2×3 lands in the skip set (`:1144-1149`) — a direct
        // `HitWireSingle` call so the flood's end-of-pass clear keeps its
        // hands off the set.
        let mut w = world();
        put_dial(&mut w, 10, 10, 356);
        let mut wiring = Wiring::new();
        wiring.hit_wire_single(&mut w, 11, 10);
        assert!(w.fast_forward_to_dawn);
        assert_eq!(w.sundial_cooldown, 8);
        for dy in 0..3i32 {
            for dx in 0..2i32 {
                assert!(
                    wiring.skip.contains(&(10 + dx, 10 + dy)),
                    "SkipWire covered ({}, {})",
                    10 + dx,
                    10 + dy
                );
            }
        }
    }
}

#[cfg(test)]
mod device_tests {
    //! The device arms of `HitWireSingle`/`HitSwitch` added in M7-WIRE-2
    //! (cannon 209, snowball 212, fireworks 216/335/338, explosives 141,
    //! mine 210, geyser 443, toilets 497/15, volcano 593/594).

    use super::*;
    use crate::tile::{FLAG_ACTIVE, Tile};

    fn world() -> World {
        World::new("t".into(), 64, 64)
    }

    /// The standard fixture: the device at `(x, y)` and the wired switch two
    /// tiles left (the flood seeds are `SkipWire`-suppressed, so the device
    /// itself cannot be the trip source).
    fn world_with_device(x: i32, y: i32, kind: u16, frame_x: i16, frame_y: i16) -> World {
        let mut w = world();
        let i = w.index(x, y);
        w.tiles[i] = Tile {
            kind,
            frame_x,
            frame_y,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        let si = w.index(x - 2, y);
        w.tiles[si] = Tile {
            kind: 135,
            ..Default::default()
        };
        w.tiles[si].flags |= FLAG_ACTIVE;
        w.wires.set(x - 2, y, WireColor::Red, true);
        w.wires.set(x - 1, y, WireColor::Red, true);
        w.wires.set(x, y, WireColor::Red, true);
        w
    }

    /// A wiring instance plus its world, so a test can trip the same wire path
    /// more than once and observe the cooldowns (they live in `Wiring`).
    fn rig(kind: u16, frame_x: i16, frame_y: i16) -> (Wiring, World) {
        (Wiring::new(), world_with_device(10, 20, kind, frame_x, frame_y))
    }

    fn trip(wiring: &mut Wiring, w: &mut World) -> Vec<DeviceShot> {
        wiring.trip_wire(w, 8, 20, 1, 1);
        wiring.take_device_shots()
    }

    #[test]
    fn dw_3_1_the_cannon_fires_the_verbatim_ammo_request() {
        // `Wiring.cs:1237-1343` + `WorldGen.ShootFromCannon :51112-51227`: the
        // hit cell's frame selects the angle band (`frameY / 54`) and the ammo
        // style (`frameX / 72`); style 0 is the cannon — projectile 162,
        // 300 dmg, 8 knockback, the 0..8 velocity table normalized to 14.
        let table: [(i32, (f32, f32)); 9] = [
            (0, (10.0, 0.0)),
            (1, (7.5, -2.5)),
            (2, (5.0, -5.0)),
            (3, (2.75, -6.0)),
            (4, (0.0, -10.0)),
            (5, (-2.75, -6.0)),
            (6, (-5.0, -5.0)),
            (7, (-7.5, -2.5)),
            (8, (-10.0, 0.0)),
        ];
        for (angle, (rx, ry)) in table {
            // The firing column 1 (`frameX = 18`), the angle band in `frameY`.
            let (mut wiring, mut w) = rig(209, 18, (angle * 54) as i16);
            let shots = trip(&mut wiring, &mut w);
            assert_eq!(shots.len(), 1, "angle {angle} fires once");
            let shot = shots[0];
            // The 4×3 origin is `(10 - 1, 20)` — the anchor is `(x+2, y+2)*16`.
            let norm = (rx * rx + ry * ry).sqrt();
            let scale = 14.0 / norm;
            assert_eq!(shot.kind, 162, "angle {angle}: the cannonball");
            assert_eq!(shot.x, (9 + 2) as f32 * 16.0, "angle {angle} anchor x");
            assert_eq!(shot.y, (20 + 2) as f32 * 16.0, "angle {angle} anchor y");
            assert!(
                (shot.vx - rx * scale).abs() < 1e-4 && (shot.vy - ry * scale).abs() < 1e-4,
                "angle {angle}: velocity ({}, {})",
                shot.vx,
                shot.vy
            );
            assert_eq!(shot.damage, 300, "angle {angle}: damage");
            assert_eq!(shot.knock_back, 8.0, "angle {angle}: knockback");
            // `:1304`: the 480-tick per-tile cooldown and the 120-tick static
            // cooldown both gate the second trip of the same wiring.
            let second = trip(&mut wiring, &mut w);
            assert!(second.is_empty(), "angle {angle}: the cooldowns hold");
        }
    }

    #[test]
    fn dw_3_1_the_bunny_cannon_emits_the_bunny_projectile() {
        // `Wiring.cs:1291-1301`: style 1 (`frameX = 72`) is the bunny — 350 dmg,
        // 8 knockback, `CheckMech(3600)`, `bunnyCannonCoolDown = 480`; the ammo
        // map (`WorldGen.cs:51118-51145`) gives projectile 281 with `ai1 = owner + 1`
        // (`Wiring.cs:1330` passes `CurrentUser`; single-player forces
        // `Main.myPlayer` = 0 at `Wiring.cs:83-86`/`:159`, so `ai1 = 1`).
        // The firing column needs `frameX % 72 == 18`, so style 1's hit cell is
        // `frameX = 90`.
        let (mut wiring, mut w) = rig(209, 72 + 18, 54);
        wiring.set_current_user(0); // single-player owner: `Main.myPlayer` (0)
        let shots = trip(&mut wiring, &mut w);
        assert_eq!(shots.len(), 1);
        let shot = shots[0];
        assert_eq!(shot.kind, 281, "the bunny projectile");
        assert_eq!(shot.damage, 350);
        assert_eq!(shot.knock_back, 8.0);
        assert_eq!(shot.ai0, 0.0, "the bunny carries no ai0");
        assert_eq!(shot.ai1, 1.0, "the bunny carries ai1 = owner + 1");
        let second = trip(&mut wiring, &mut w);
        assert!(second.is_empty(), "the 3600/480 cooldowns hold");
    }

    /// c3175 (`Wiring.cs:67`/`:77-88`/`:159`): `SetCurrentUser` folds
    /// `< 0` / `> 255` onto 255, and the `UpdateMech` tick reset sets 255 in
    /// a net session while `Main.netMode == 0` forces `Main.myPlayer` (the
    /// port's single local player, slot 0).
    #[test]
    fn c3175_current_user_clamps_and_update_resets_it() {
        let mut wiring = Wiring::new();
        assert_eq!(wiring.current_user, 255, "the C# default CurrentUser is 255");
        let mut w = world();
        // The fold rules below are the `netMode != 0` arm; netMode 0 forces
        // `Main.myPlayer` (slot 0) as `Wiring.cs:83-86` does.
        wiring.set_net_mode(2);
        // `if (plr < 0 || plr > 255) plr = 255;` (`Wiring.cs:79-82`).
        wiring.set_current_user(-1);
        assert_eq!(wiring.current_user, 255, "a negative owner folds to 255");
        wiring.set_current_user(256);
        assert_eq!(wiring.current_user, 255, "an owner past 255 folds to 255");
        wiring.set_current_user(42);
        assert_eq!(wiring.current_user, 42, "a valid owner is kept");
        // Single-player (`netMode == 0`) forces `Main.myPlayer` (slot 0) for
        // every plr, including an in-range one (`Wiring.cs:83-86`).
        wiring.set_net_mode(0);
        wiring.set_current_user(42);
        assert_eq!(wiring.current_user, 0, "SP set_current_user forces myPlayer (0)");
        wiring.set_current_user(-1);
        assert_eq!(wiring.current_user, 0, "SP out-of-range also folds to myPlayer (0)");
        // `UpdateMech` calls `SetCurrentUser()` (`Wiring.cs:159`).
        wiring.set_net_mode(0); // single-player: `plr = Main.myPlayer` (slot 0)
        wiring.update(&mut w);
        assert_eq!(wiring.current_user, 0, "SP tick reset folds to myPlayer (0)");
        wiring.set_net_mode(2);
        wiring.update(&mut w);
        assert_eq!(wiring.current_user, 255, "MP tick reset sets 255");
    }

    #[test]
    fn dw_3_1_the_cannon_swings_the_aim_and_needs_the_firing_column() {
        // `Wiring.cs:1247-1282`: the left/right edge columns swing the aim by
        // ±54 over the 4×3 body (SkipWire'd) but never fire (num37 == -1); the
        // ±54 is clamped at the top/bottom angle bands.
        let (mut wiring, mut w) = rig(209, 0, 54); // column 0, angle 1
        let shots = trip(&mut wiring, &mut w);
        assert!(shots.is_empty(), "the edge column does not fire");
        for k in 10..14 {
            for l in 20..23 {
                // Only the fixture cell carries the angle-1 band (frameY 54);
                // the rest of the 4×3 body is empty, so its swing lands on 0.
                let base = if (k, l) == (10, 20) { 54 } else { 0 };
                assert_eq!(
                    w.tile(k, l).unwrap().frame_y,
                    base + 54,
                    "the aim swung at ({k}, {l})"
                );
            }
        }
        // The clamps (`Wiring.cs:1250-1256`): the −54 swing is refused at the
        // top band (column 3, angle 0) and the +54 swing at the bottom band
        // (column 0, angle 8) — in both cases the frame stays put.
        for (frame_x, frame_y) in [(3 * 18, 0), (0, 8 * 54)] {
            let (mut wiring2, mut clamped) = rig(209, frame_x, frame_y);
            assert!(
                trip(&mut wiring2, &mut clamped).is_empty(),
                "the edge column does not fire"
            );
            assert_eq!(
                clamped.tile(10, 20).unwrap().frame_y,
                frame_y,
                "the clamp holds the aim at frameX {frame_x}, frameY {frame_y}"
            );
        }
    }

    #[test]
    fn dw_3_1_the_snowball_cannon_rolls_three_times_in_order() {
        // `Wiring.cs:1392-1414`: the three rolls in the C#'s order
        // (`Next(450)`, `Next(85, 105)`, `Next(-35, 11)`), the left variant
        // fires backwards from 12 px further left, and the speed normalization
        // keeps the magnitude at the rolled speed.
        let mut probe = Wiring::new();
        probe.seed_rand(42);
        let speed = 12.0 + probe.rand_next(450) as f32 * 0.01;
        let vx = probe.rand_next_range(85, 105) as f32 * -1.0;
        let vy = probe.rand_next_range(-35, 11) as f32;
        let norm = (vx * vx + vy * vy).sqrt();
        let (mut wiring, mut w) = rig(212, 18, 0); // column 1, left half
        wiring.seed_rand(42);
        let shots = trip(&mut wiring, &mut w);
        assert_eq!(shots.len(), 1, "the snowball fires");
        let shot = shots[0];
        assert_eq!(shot.kind, 166);
        assert_eq!(shot.damage, 35);
        assert_eq!(shot.knock_back, 3.5);
        // `(num53 + 2) * 16 - 8` with the left variant's −12.
        assert_eq!(shot.x, (9 + 2) as f32 * 16.0 - 8.0 - 12.0);
        assert_eq!(shot.y, (20 + 2) as f32 * 16.0 - 8.0);
        let (evx, evy) = (vx * (speed / norm), vy * (speed / norm));
        assert!(
            (shot.vx - evx).abs() < 1e-4 && (shot.vy - evy).abs() < 1e-4,
            "velocity ({}, {}) vs expected ({evx}, {evy})",
            shot.vx,
            shot.vy
        );
        let magnitude = (shot.vx * shot.vx + shot.vy * shot.vy).sqrt();
        assert!(
            (magnitude - speed).abs() < 1e-3,
            "the normalization preserves the rolled speed {speed}"
        );
        // The 15-tick static cooldown holds the second shot.
        let second = trip(&mut wiring, &mut w);
        assert!(second.is_empty(), "the snowball cooldown holds");
    }

    #[test]
    fn dw_3_2_the_firework_launches_the_variant_rocket_and_deactivates() {
        // `Wiring.cs:1489-1494` + `WorldGen.LaunchRocket :62757-62779`: the
        // variant rides `frameY / 40`, the anchor moves up when
        // `frameY % 40 == 18`, and both fixture tiles deactivate.
        let (mut wiring, mut w) = rig(216, 0, 80); // variant 2
        // The second sprite cell (10, 21) is active so the deactivation
        // assertion is not vacuous (`:62777` clears `(x, y + 1)`).
        let lower = w.index(10, 21);
        w.tiles[lower] = Tile { kind: 216, frame_y: 18, ..Default::default() };
        w.tiles[lower].flags |= FLAG_ACTIVE;
        let shots = trip(&mut wiring, &mut w);
        assert_eq!(shots.len(), 1);
        assert_eq!(shots[0].kind, 167 + 2, "the variant rocket");
        assert_eq!(shots[0].x, (10 * 16 + 8) as f32);
        assert_eq!(shots[0].y, (20 * 16 + 6) as f32);
        assert_eq!(shots[0].vx, 0.0);
        assert_eq!(shots[0].vy, -8.0);
        assert_eq!(shots[0].damage, 150);
        assert_eq!(shots[0].knock_back, 7.0);
        assert!(
            !w.tile(10, 20).unwrap().active() && !w.tile(10, 21).unwrap().active(),
            "both fixture tiles deactivate"
        );
        // The second row of a 2-tall sprite anchors one cell up.
        let (mut wiring2, mut shifted) = rig(216, 0, 40 + 18);
        let upper = shifted.index(10, 19);
        shifted.tiles[upper] = Tile { kind: 216, frame_y: 0, ..Default::default() };
        shifted.tiles[upper].flags |= FLAG_ACTIVE;
        let shots = trip(&mut wiring2, &mut shifted);
        assert_eq!(shots[0].y, (19 * 16 + 6) as f32, "the 18-row anchors up");
        assert!(
            !shifted.tile(10, 19).unwrap().active() && !shifted.tile(10, 20).unwrap().active(),
            "both adjusted anchor tiles deactivate"
        );
    }

    #[test]
    fn a5_c1105_launch_rocket_negative_frame_y_yields_variant_zero() {
        // C1105 / `WorldGen.LaunchRocket` (`WorldGen.cs:62759-62774`):
        // `num2 = 0; while (num >= 40) { num -= 40; num2++; }` — a negative
        // frameY never enters the loop, so num2 stays 0 and the rocket is 167.
        for frame_y in [-1i16, -40, -41, i16::MIN] {
            let (mut wiring, mut w) = rig(216, 0, frame_y);
            let shots = trip(&mut wiring, &mut w);
            assert_eq!(shots.len(), 1, "frameY {frame_y} fires once");
            assert_eq!(
                shots[0].kind, 167,
                "frameY {frame_y}: negative frameY must not wrap the variant"
            );
            assert_eq!(shots[0].y, (20 * 16 + 6) as f32, "frameY {frame_y}: no anchor shift");
            assert_eq!(shots[0].damage, 150);
        }
    }

    #[test]
    fn dw_3_2_the_fireworks_box_rolls_415_plus_four() {
        // `Wiring.cs:1508-1521` + `WorldGen.LaunchRocketSmall :62781-62797`:
        // `CheckMech(30)`, the anchor shifts left when its frame column is 18,
        // and the rocket is `415 + Next(4)` with no damage.
        let (mut wiring, mut w) = rig(335, 0, 0);
        let shots = trip(&mut wiring, &mut w);
        assert_eq!(shots.len(), 1);
        assert!((415..=418).contains(&shots[0].kind), "the 4-rocket table");
        assert_eq!(shots[0].x, (10 * 16 + 16) as f32);
        assert_eq!(shots[0].y, (20 * 16 + 2) as f32);
        assert_eq!(shots[0].damage, 0);
        assert_eq!(shots[0].knock_back, 0.0);
        assert_eq!(shots[0].vy, -8.0);
        // The 18-column anchor shifts one left, the 18-row one up.
        let (mut wiring2, mut shifted) = rig(335, 18, 18);
        let shots = trip(&mut wiring2, &mut shifted);
        assert_eq!(shots[0].x, (9 * 16 + 16) as f32, "the 18-column shifts left");
        assert_eq!(shots[0].y, (19 * 16 + 2) as f32, "the 18-row shifts up");
        assert!((415..=418).contains(&shots[0].kind), "the 4-rocket table");
        // `CheckMech(30)` holds the second shot.
        let second = trip(&mut wiring, &mut w);
        assert!(second.is_empty());
        // The roll stream is seeded: two identically seeded rigs roll
        // identically (the replay proves the kind is a stream draw, not a
        // constant).
        let (mut a, mut wa) = rig(335, 0, 0);
        let (mut b, mut wb) = rig(335, 0, 0);
        a.seed_rand(7);
        b.seed_rand(7);
        assert_eq!(
            trip(&mut a, &mut wa)[0].kind,
            trip(&mut b, &mut wb)[0].kind,
            "the same seed rolls the same rocket"
        );
    }

    #[test]
    fn dw_3_2_the_fountain_requests_the_anchored_rocket() {
        // `Wiring.cs:1525-1550`: `CheckMech(30)`, the 1×2 anchor, the
        // live-projectile dedupe (`:1536-1544`) and the `419 + Main.rand.Next(4)`
        // roll (`:1546`). c29497: the engine evaluates the dedupe against the
        // stamped pool and rolls inline at hit order. The fountain tile rides
        // `ai0/ai1`.
        let (mut wiring, mut w) = rig(338, 0, 0);
        wiring.seed_rand(7);
        let mut pristine = Wiring::new();
        pristine.seed_rand(7);
        let shots = trip(&mut wiring, &mut w);
        assert_eq!(shots.len(), 1);
        let shot = shots[0];
        let expected = 419 + pristine.rand_next(4) as u16;
        assert_eq!(shot.kind, expected, "419 + Next(4) rolled inline");
        assert!(!shot.deferred_roll, "c29497: no deferred roll");
        assert_eq!(shot.x, (10 * 16 + 8) as f32);
        assert_eq!(shot.y, (20 * 16 + 2) as f32);
        assert_eq!(shot.ai0, 10.0, "the fountain's own column");
        assert_eq!(shot.ai1, 20.0, "the fountain's own row");
        // Exactly one Next(4) draw, inline.
        assert_eq!(wiring.rand, pristine.rand, "exactly one Next(4) draw");
        // A stamped live fountain at the same anchor blocks both the roll and
        // the shot (`flag5`).
        let (mut wiring2, mut w2) = rig(338, 0, 0);
        wiring2.seed_rand(7);
        wiring2.set_fountain_anchors(vec![(10.0, 20.0)]);
        let shots2 = trip(&mut wiring2, &mut w2);
        assert!(shots2.is_empty(), "the dedupe blocks the anchored fountain");
        let mut pristine2 = Wiring::new();
        pristine2.seed_rand(7);
        assert_eq!(wiring2.rand, pristine2.rand, "a deduped fountain draws nothing");
    }

    /// `WorldGen.SwitchFountain` (`WorldGen.cs:51678-51726`, W4-g73 closeout
    /// chain witness): the wire trip's case 207 (`Wiring.cs:2092-2094`)
    /// walks the 2x4 body from the frame-derived corner and flips every
    /// fountain cell's frameY by 72 (the flowing/idle sheet halves). The
    /// corner maths: frameX/18 mod-2 down to 0/1, frameY/18 minus 4 when
    /// >= 4 (`:51683-51691`).
    #[test]
    fn the_water_fountain_trip_flips_the_2x4_body_frame() {
        // The 2x4 fountain body at (10..11, 20..23); the tripped cell is
        // the bottom-right (11, 23) — frameX 18 (col 1), frameY 54 (row 3):
        // num3 = 1, num4 = 3 → corner (10, 20).
        let mut w = world();
        for x in 10..12 {
            for y in 20..24 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 207,
                    frame_x: ((x - 10) * 18) as i16,
                    frame_y: ((y - 20) * 18) as i16,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        let si = w.index(8, 23);
        w.tiles[si] = Tile { kind: 135, ..Default::default() };
        w.tiles[si].flags |= FLAG_ACTIVE;
        for x in 8..12 {
            w.wires.set(x, 23, WireColor::Red, true);
        }
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 8, 23, 1, 1);
        // Every body cell jumped to the flowing half (+72).
        for x in 10..12 {
            for y in 20..24 {
                assert_eq!(
                    w.tile_frame_y(x, y),
                    (y - 20) * 18 + 72,
                    "cell ({x}, {y}) flips to the flowing sheet"
                );
            }
        }
        // The second trip flips back (frameY >= 72 → -72).
        let mut wiring2 = Wiring::new();
        wiring2.trip_wire(&mut w, 8, 23, 1, 1);
        for x in 10..12 {
            for y in 20..24 {
                assert_eq!(w.tile_frame_y(x, y), (y - 20) * 18);
            }
        }
    }

    #[test]
    fn dw_3_3_the_explosives_kill_the_tile_and_fire_the_108() {
        // `Wiring.cs:2109-2113`: `KillTile(noItem)` then the 108 explosion at
        // the tile center — 500 dmg, 10 knockback.
        let (mut wiring, mut w) = rig(141, 0, 0);
        let shots = trip(&mut wiring, &mut w);
        assert_eq!(shots.len(), 1);
        assert_eq!(shots[0].kind, 108);
        assert_eq!(shots[0].x, (10 * 16 + 8) as f32);
        assert_eq!(shots[0].y, (20 * 16 + 8) as f32);
        assert_eq!(shots[0].damage, 500);
        assert_eq!(shots[0].knock_back, 10.0);
        assert!(
            !w.tile(10, 20).unwrap().active(),
            "the explosives tile is killed"
        );
    }

    #[test]
    fn dw_3_3_the_mine_fires_through_the_wire_and_the_switch() {
        // `Wiring.cs:3157-3165` (the callers `:288-291`/`:2114-2116`): the
        // 164 explosion — 250 dmg, 10 knockback — and the killed tile.
        let (mut wiring, mut w) = rig(210, 0, 0);
        let shots = trip(&mut wiring, &mut w);
        assert_eq!(shots.len(), 1);
        assert_eq!(shots[0].kind, 164);
        assert_eq!(shots[0].damage, 250);
        assert_eq!(shots[0].knock_back, 10.0);
        assert!(!w.tile(10, 20).unwrap().active(), "the mine is killed");
        // The switch path fires the same body (`Wiring.cs:288-291`).
        let mut direct = world_with_device(10, 20, 210, 0, 0);
        let mut wiring2 = Wiring::new();
        wiring2.hit_switch(&mut direct, 10, 20);
        let shots = wiring2.take_device_shots();
        assert_eq!(shots.len(), 1, "the switch path fires");
        assert_eq!(shots[0].kind, 164);
        assert!(!direct.tile(10, 20).unwrap().active());
    }

    #[test]
    fn dw_3_3_the_geyser_fires_by_the_frame_column() {
        // `Wiring.cs:3167-3201` (the callers `:292-295`/`:2057-2059`):
        // `CheckMech(200)` and the 654 jet — 20 dmg, 2 knockback — up for the
        // frame columns below 2, down for the rest.
        for (frame_x, expected_y, expected_vy) in [(0, 20 * 16, -8.0), (72, 21 * 16, 8.0)] {
            let (mut wiring, mut w) = rig(443, frame_x, 0);
            let shots = trip(&mut wiring, &mut w);
            assert_eq!(shots.len(), 1, "frameX {frame_x}");
            let shot = shots[0];
            assert_eq!(shot.kind, 654);
            assert_eq!(shot.damage, 20);
            assert_eq!(shot.knock_back, 2.0);
            // `(num2 + 1) * 16` — `num2 = i - (frameX - (frameX/36)*36)/18`.
            let num = frame_x / 36;
            let num2 = 10 - (frame_x - num * 36) / 18;
            assert_eq!(shot.x, ((num2 + 1) * 16) as f32);
            assert_eq!(shot.y, expected_y as f32);
            assert_eq!(shot.vy, expected_vy);
            assert_eq!(shot.vx, 0.0);
            // The 200-tick cooldown holds the second shot.
            let second = trip(&mut wiring, &mut w);
            assert!(second.is_empty(), "frameX {frame_x}: the cooldown holds");
        }
    }

    #[test]
    fn dw_3_3_the_toilet_flushes_the_733() {
        // `Wiring.cs:1495-1506`: `CheckMech(60)` and the 733 effect at the
        // `frameY % 40 / 18` anchor; tile 15's toilet frames share the arm.
        for (kind, frame_y, expected_y) in [(497, 18, 19 * 16 + 12), (15, 40, 20 * 16 + 12)] {
            let (mut wiring, mut w) = rig(kind, 0, frame_y);
            let shots = trip(&mut wiring, &mut w);
            assert_eq!(shots.len(), 1, "kind {kind}");
            let shot = shots[0];
            assert_eq!(shot.kind, 733);
            assert_eq!(shot.x, (10 * 16 + 8) as f32);
            assert_eq!(shot.y, expected_y as f32, "kind {kind}");
            assert_eq!(shot.damage, 0);
        }
        // A non-toilet sign frame does not fire the arm.
        let (mut wiring, mut plain) = rig(15, 0, 0);
        assert!(
            trip(&mut wiring, &mut plain).is_empty(),
            "a plain sign stays put"
        );
    }

    #[test]
    fn dw_3_4_the_volcano_traps_flip_their_frames() {
        // `Wiring.cs:1693-1738`: 593 is the 1×1 ±18 flip; 594 is the 2×2 ±36
        // flip whose anchor decodes `frameY / 18` (below 2) and
        // `frameX / 18` (wrapped below 2).
        let (mut wiring, mut w) = rig(593, 0, 0);
        assert!(
            trip(&mut wiring, &mut w).is_empty(),
            "the volcano emits no projectile"
        );
        assert_eq!(w.tile(10, 20).unwrap().frame_x, 18, "the 593 flip");
        wiring.hit_wire_single(&mut w, 10, 20);
        assert_eq!(w.tile(10, 20).unwrap().frame_x, 0, "the 593 flip back");
        // The 2×2: the anchor is (10, 20) for the 0/18 column frames.
        let (mut wiring2, mut wide) = rig(594, 0, 0);
        for col in 0..2 {
            for row in 0..2 {
                let i = wide.index(10 + col, 20 + row);
                wide.tiles[i] = Tile {
                    kind: 594,
                    frame_x: (col * 18) as i16,
                    frame_y: (row * 18) as i16,
                    ..Default::default()
                };
                wide.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        trip(&mut wiring2, &mut wide);
        assert_eq!(
            wide.tile(10, 20).unwrap().frame_x,
            36,
            "the 594 flip is keyed on the anchor"
        );
        for col in 0..2i32 {
            for row in 0..2i32 {
                assert_eq!(
                    wide.tile(10 + col, 20 + row).unwrap().frame_x,
                    (col * 18 + 36) as i16,
                    "the whole 2×2 flips ({col}, {row})"
                );
            }
        }
        // A hit on the right column (frameX 18): `18 / 18 = 1` (not > 1), so
        // the anchor decodes to (10, 20) (`Wiring.cs:1718-1723`).
        let mut right = world();
        for col in 0..2 {
            for row in 0..2 {
                let i = right.index(10 + col, 20 + row);
                right.tiles[i] = Tile {
                    kind: 594,
                    frame_x: (col * 18) as i16,
                    frame_y: (row * 18) as i16,
                    ..Default::default()
                };
                right.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        let mut wiring3 = Wiring::new();
        wiring3.hit_wire_single(&mut right, 11, 20);
        assert_eq!(
            right.tile(10, 20).unwrap().frame_x,
            36,
            "a right-column hit resolves the (10, 20) anchor"
        );
        assert_eq!(right.tile(11, 20).unwrap().frame_x, 54, "the right column 18 → 54");
    }

    #[test]
    fn dw_3_5_the_device_arms_stay_silent_on_foreign_tiles() {
        // A dirty check on the shared shape: a device whose kind has no
        // request (e.g. the teleporter 235, WIRE-5) stays silent — the new
        // arms never panic on a foreign tile, and a blocked (cooldown-held)
        // device leaves the cooldown in place for the app's bunny gate.
        let (mut wiring, mut w) = rig(235, 0, 0);
        assert!(
            trip(&mut wiring, &mut w).is_empty(),
            "the teleporter emits no shot"
        );
        let (mut wiring2, mut cannon) = rig(209, 18, 0);
        let mut shots = 0;
        for _ in 0..3 {
            shots += trip(&mut wiring2, &mut cannon).len();
        }
        assert_eq!(shots, 1, "one shot, then both cooldowns hold");
    }
}

#[cfg(test)]
mod s1_l6_tests {
    //! S1-L-6's flood rules (research-23 D1/D2/D3) and the restored device
    //! arms (D5/D8): every test pins the C# line it transcribes.

    use super::*;
    use crate::tile::{FLAG_ACTIVE, Tile};

    fn world() -> World {
        World::new("t".into(), 64, 64)
    }

    /// The device fixture: the device at `(x, y)` and a wired switch two
    /// tiles left feeding a red line into the device cell (the flood seeds
    /// are `SkipWire`-suppressed, so the device cannot be the trip source).
    fn wired_device(x: i32, y: i32, kind: u16, frame_x: i16, frame_y: i16) -> World {
        let mut w = world();
        let i = w.index(x, y);
        w.tiles[i] = Tile {
            kind,
            frame_x,
            frame_y,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        let si = w.index(x - 2, y);
        w.tiles[si] = Tile {
            kind: 135,
            ..Default::default()
        };
        w.tiles[si].flags |= FLAG_ACTIVE;
        w.wires.set(x - 2, y, WireColor::Red, true);
        w.wires.set(x - 1, y, WireColor::Red, true);
        w.wires.set(x, y, WireColor::Red, true);
        w
    }

    /// A bare active tile at `(x, y)` (no wire).
    fn put(w: &mut World, x: i32, y: i32, kind: u16, frame_x: i16, frame_y: i16) {
        let i = w.index(x, y);
        w.tiles[i] = Tile {
            kind,
            frame_x,
            frame_y,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
    }

    #[test]
    fn the_pixel_box_fires_only_from_both_directions() {
        // `Wiring.cs:929-943` + `PixelBoxPass` (`:666-678`): a 445 pixel box
        // records a direction bit per straight entry (2 vertical, 1
        // horizontal); the pass flips its frameX (0↔18) only when both bits
        // are set in one flood (value == 3). The box sits OUTSIDE the seed
        // rect (a seed carries the 4-count `_toProcess` entry, and the
        // horizontal entries would just decrement it).
        // One-sided flood: the horizontal branch only — no flip.
        let mut w = world();
        put(&mut w, 10, 20, 445, 0, 0);
        for (x, y) in [(9, 20), (10, 20), (11, 20), (9, 21)] {
            w.wires.set(x, y, WireColor::Red, true);
        }
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 9, 20, 1, 2);
        assert_eq!(w.tile_frame_x(10, 20), 0, "one direction only — no flip");
        // Both directions: the (9,21) → (10,21) branch enters the box from
        // below (dir 1) and marks the vertical bit — flip.
        let mut w = world();
        put(&mut w, 10, 20, 445, 0, 0);
        for (x, y) in [(9, 20), (10, 20), (11, 20), (9, 21), (10, 21)] {
            w.wires.set(x, y, WireColor::Red, true);
        }
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 9, 20, 1, 2);
        assert_eq!(w.tile_frame_x(10, 20), 18, "both directions marked — flip");
    }

    #[test]
    fn the_b_zero_rule_reads_the_neighbour_so_a_pipe_refires() {
        // Research-23 D1 (`Wiring.cs:900-902`): `byte b = 3; if (tile.type ==
        // 424 || tile.type == 445) b = 0;` — `tile` is the NEIGHBOUR. Two
        // straight pipes (424, frameX 0) in series at (10, 20)/(11, 20) feed
        // the candle (12, 20); a return loop (12,19)/(11,19)/(10,19) re-enters
        // the second pipe from above. With the neighbour read the pipe carries
        // count 3 when entered from a non-pipe cell, so the loop's vertical
        // re-entry is absorbed (and the straight pipe's direction filter
        // blocks it anyway) — the candle flips ONCE. Under the old current-cell
        // read the pipe itself got b=0 and re-fired spuriously (candle twice).
        let mut w = world();
        put(&mut w, 10, 20, 424, 0, 0);
        put(&mut w, 11, 20, 424, 0, 0);
        put(&mut w, 12, 20, 33, 0, 0);
        for (x, y) in [
            (9, 20), (10, 20), (11, 20), (12, 20), (12, 19), (11, 19), (10, 19),
        ] {
            w.wires.set(x, y, WireColor::Red, true);
        }
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 9, 20, 1, 1);
        assert_eq!(w.tile_frame_x(12, 20), 18, "the candle flipped exactly once");
    }

    #[test]
    fn the_wire_bulb_steps_by_the_wire_colour() {
        // `Wiring.cs:1586-1624`: red steps ±18; the direction flips when the
        // colour's bit is already set.
        let mut w = wired_device(10, 20, 429, 0, 0);
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        assert_eq!(w.tile_frame_x(10, 20), 18, "red steps +18 from a clear bit");
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        assert_eq!(w.tile_frame_x(10, 20), 0, "red steps −18 back");
    }

    #[test]
    fn the_wire_bulb_each_colour_steps_its_own_bit() {
        // `Wiring.cs:1591-1609`: the four `_currentWireColor` arms — 1 → 18
        // (bit 0), 2 → 72 (bit 2), 3 → 36 (bit 1), 4 → 144 (bit 3). The
        // direction flips when that colour's bit is already set in
        // `frameX / 18`. Each colour rides its own wire pass.
        for (color, step) in [
            (WireColor::Red, 18),
            (WireColor::Blue, 72),
            (WireColor::Green, 36),
            (WireColor::Yellow, 144),
        ] {
            let mut w = world();
            put(&mut w, 10, 20, 429, 0, 0);
            for x in [8, 9, 10] {
                w.wires.set(x, 20, color, true);
            }
            let mut wiring = Wiring::new();
            wiring.trip_wire(&mut w, 8, 20, 1, 1);
            assert_eq!(w.tile_frame_x(10, 20), step, "{color:?} steps +{step}");
            wiring.trip_wire(&mut w, 8, 20, 1, 1);
            assert_eq!(w.tile_frame_x(10, 20), 0, "{color:?} steps −{step} back");
        }
    }

    #[test]
    fn the_type_pair_swap_toggles_255_262() {
        // `Wiring.cs:1033-1050`: types 255..261 step +7, 262..268 step −7.
        let mut w = wired_device(10, 20, 255, 0, 0);
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        assert_eq!(w.tile(10, 20).unwrap().kind, 262, "255 → 262");
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        assert_eq!(w.tile(10, 20).unwrap().kind, 255, "262 → 255");
    }

    /// c3177 (`Wiring.cs:1034-1050`): the 255..268 gemspark swap's
    /// `WorldGen.SquareTileFrame(i, j)` wake queues its object drops like
    /// the 144/421/422 arms (`Wiring.cs:1014`/`:1029`/`:1031`).
    #[test]
    fn c3177_the_gemspark_swap_queues_the_square_tile_frame_drops() {
        let mut w = wired_device(10, 21, 255, 0, 0);
        w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        // A workbench (18, 2×1) at (10,20)/(11,20) over the gemspark and an
        // empty right cell: the wake's 3×3 `TileFrame` walk pops it (the
        // `actuating_under_a_registered_object_pops_it` fixture) and the
        // drop must land in `actuation_drops` rather than be discarded.
        put(&mut w, 10, 20, 18, 0, 0);
        put(&mut w, 11, 20, 18, 18, 0);
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 8, 21, 1, 1);
        assert_eq!(w.tile(10, 21).unwrap().kind, 262, "255 → 262");
        let drops = wiring.take_actuation_drops();
        assert!(
            drops.iter().any(|d| d.tile_kind == 18),
            "the bench drop queued: {drops:?}"
        );
    }

    #[test]
    fn the_candle_toggles_its_frame() {
        // `ToggleCandle` (`Wiring.cs:3003-3016`): frameX 0 → +18 → −18.
        let mut w = wired_device(10, 20, 33, 0, 0);
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        assert_eq!(w.tile_frame_x(10, 20), 18);
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        assert_eq!(w.tile_frame_x(10, 20), 0);
    }

    #[test]
    fn the_hanging_lantern_flips_both_cells_and_skips_them() {
        // `ToggleHangingLantern` (`Wiring.cs:2900-2924`): the 2-tall sprite's
        // frameX ±18 keyed on the hit cell's frameX, SkipWire on both cells.
        // The bottom cell (10, 21) is the wired hit; the anchor row is
        // `frameY / 18` reduced below 2 → row 20. Both cells share the lit
        // state (frameX 0 unlit / 18 lit), so both flip together.
        let mut w = world();
        put(&mut w, 10, 20, 42, 0, 0);
        put(&mut w, 10, 21, 42, 0, 18);
        for (x, y) in [(8, 21), (9, 21), (10, 21)] {
            w.wires.set(x, y, WireColor::Red, true);
        }
        let mut wiring = Wiring::new();
        // A direct `HitWireSingle` probe: the C# `_wireSkip` clears at the end
        // of every `HitWire` (`Wiring.cs:977-978`), so the skip set is only
        // observable on the direct device arm (the `dw_2_5_non_anchor_dial_cell`
        // precedent); a `TripWire` here would wipe it before the asserts.
        wiring.hit_wire_single(&mut w, 10, 21);
        assert_eq!(w.tile_frame_x(10, 20), 18, "the top cell flips +18");
        assert_eq!(w.tile_frame_x(10, 21), 18, "the bottom cell flips +18");
        assert!(wiring.skip.contains(&(10, 20)), "SkipWire the top cell");
        assert!(wiring.skip.contains(&(10, 21)), "SkipWire the bottom cell");
        // The return trip flips back (the hit cell's frameX 18 > 0 → -18).
        wiring.hit_wire_single(&mut w, 10, 21);
        assert_eq!(w.tile_frame_x(10, 20), 0);
        assert_eq!(w.tile_frame_x(10, 21), 0);
    }

    #[test]
    fn the_lamp_flips_three_cells_and_skips_them() {
        // `ToggleLamp` (`Wiring.cs:3018-3044`): the 3-tall sprite's frameX ±18
        // down its column, SkipWire per cell. The bottom cell (10, 22) is the
        // wired hit; the anchor row is `frameY / 18` reduced below 3 → row 20.
        let mut w = world();
        put(&mut w, 10, 20, 93, 0, 0);
        put(&mut w, 10, 21, 93, 0, 18);
        put(&mut w, 10, 22, 93, 0, 36);
        for (x, y) in [(8, 22), (9, 22), (10, 22)] {
            w.wires.set(x, y, WireColor::Red, true);
        }
        let mut wiring = Wiring::new();
        // Direct probe (the flood's exit clear wipes `skip`, `Wiring.cs:977-978`).
        wiring.hit_wire_single(&mut w, 10, 22);
        for row in 20..23 {
            assert_eq!(w.tile_frame_x(10, row), 18, "row {row} flips +18");
            assert!(wiring.skip.contains(&(10, row)), "SkipWire row {row}");
        }
    }

    #[test]
    fn the_2x2_light_family_flips_the_block_and_skips_it() {
        // `Toggle2x2Light` (`Wiring.cs:2926-2960`): the 2×2 sprite's frameX
        // ±36 keyed on the ANCHOR's frameX, SkipWire 2×2. Every kind of the
        // family (95/100/126/173/564) rides the same helper. The bottom-right
        // cell (11, 21) is the wired hit; the anchor is (10, 20).
        for kind in [95u16, 100, 126, 173, 564] {
            let mut w = world();
            put(&mut w, 10, 20, kind, 0, 0);
            put(&mut w, 11, 20, kind, 18, 0);
            put(&mut w, 10, 21, kind, 0, 18);
            put(&mut w, 11, 21, kind, 18, 18);
            for (x, y) in [(8, 21), (9, 21), (10, 21), (11, 21)] {
                w.wires.set(x, y, WireColor::Red, true);
            }
            let mut wiring = Wiring::new();
            // Direct probe (the flood's exit clear wipes `skip`, `Wiring.cs:977-978`).
            wiring.hit_wire_single(&mut w, 11, 21);
            for (x, y) in [(10, 20), (11, 20), (10, 21), (11, 21)] {
                let base = if x == 11 { 18 } else { 0 };
                assert_eq!(w.tile_frame_x(x, y), base + 36, "kind {kind} cell ({x},{y})");
                assert!(wiring.skip.contains(&(x, y)), "kind {kind} SkipWire ({x},{y})");
            }
        }
    }

    #[test]
    fn the_chandelier_flips_the_3x3_and_skips_it() {
        // `ToggleChandelier` (`Wiring.cs:3046-3081`): the 3×3 sprite's frameX
        // ±54 keyed on the anchor's `frameX % 108`, SkipWire 3×3. The anchor
        // column is `frameX % 108 / 18` (wrapped below 3), the row `frameY /
        // 18` reduced below 3. The bottom-right cell (12, 22) is the wired hit.
        let mut w = world();
        for col in 0..3 {
            for row in 0..3 {
                put(&mut w, 10 + col, 20 + row, 34, (col * 18) as i16, (row * 18) as i16);
            }
        }
        for (x, y) in [(8, 22), (9, 22), (10, 22), (11, 22), (12, 22)] {
            w.wires.set(x, y, WireColor::Red, true);
        }
        let mut wiring = Wiring::new();
        // Direct probe (the flood's exit clear wipes `skip`, `Wiring.cs:977-978`).
        wiring.hit_wire_single(&mut w, 12, 22);
        for col in 0..3 {
            for row in 0..3 {
                let (x, y) = (10 + col, 20 + row);
                assert_eq!(w.tile_frame_x(x, y), col * 18 + 54, "cell ({x},{y})");
                assert!(wiring.skip.contains(&(x, y)), "SkipWire ({x},{y})");
            }
        }
    }

    #[test]
    fn the_lamp_post_flips_six_cells_and_skips_them() {
        // `ToggleLampPost` (`Wiring.cs:2962-2984`): the 6-tall lamp's frameX
        // ±18 down its column from `j - frameY / 18`, SkipWire per cell. The
        // bottom cell (10, 25) is the wired hit (frameY 90 → anchor row 20).
        let mut w = world();
        for row in 0..6 {
            put(&mut w, 10, 20 + row, 92, 0, (row * 18) as i16);
        }
        for (x, y) in [(8, 25), (9, 25), (10, 25)] {
            w.wires.set(x, y, WireColor::Red, true);
        }
        let mut wiring = Wiring::new();
        // Direct probe (the flood's exit clear wipes `skip`, `Wiring.cs:977-978`).
        wiring.hit_wire_single(&mut w, 10, 25);
        for row in 20..26 {
            assert_eq!(w.tile_frame_x(10, row), 18, "row {row} flips +18");
            assert!(wiring.skip.contains(&(10, row)), "SkipWire row {row}");
        }
    }

    #[test]
    fn the_holiday_light_flips_54() {
        // `ToggleHolidayLight` (`Wiring.cs:2883-2898`): frameX < 54 → +54,
        // else −54 (the lit/unlit pair).
        let mut w = wired_device(10, 20, 149, 0, 0);
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        assert_eq!(w.tile_frame_x(10, 20), 54);
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        assert_eq!(w.tile_frame_x(10, 20), 0);
    }

    #[test]
    fn the_pixel_box_frame_shift_flips_3x2_and_skips_it() {
        // Case 244 (`Wiring.cs:1628-1655`): the 3×2 anchor from `frameX/Y / 18`
        // reduced below 3, frameX ±54 keyed on the anchor's frameX, SkipWire
        // 3×2. The bottom-right cell (12, 21) is the wired hit.
        let mut w = world();
        for col in 0..3 {
            for row in 0..2 {
                put(&mut w, 10 + col, 20 + row, 244, (col * 18) as i16, (row * 18) as i16);
            }
        }
        for (x, y) in [(8, 21), (9, 21), (10, 21), (11, 21), (12, 21)] {
            w.wires.set(x, y, WireColor::Red, true);
        }
        let mut wiring = Wiring::new();
        // Direct probe (the flood's exit clear wipes `skip`, `Wiring.cs:977-978`).
        wiring.hit_wire_single(&mut w, 12, 21);
        for col in 0..3 {
            for row in 0..2 {
                let (x, y) = (10 + col, 20 + row);
                assert_eq!(w.tile_frame_x(x, y), col * 18 + 54, "cell ({x},{y})");
                assert!(wiring.skip.contains(&(x, y)), "SkipWire ({x},{y})");
            }
        }
    }

    #[test]
    fn the_campfire_frame_shift_flips_2x2_and_skips_it() {
        // Case 565 (`Wiring.cs:1656-1683`): the 2×2 anchor from `frameX/Y / 18`
        // reduced below 2, frameX ±36 keyed on the anchor's frameX, SkipWire
        // 2×2. The bottom-right cell (11, 21) is the wired hit.
        let mut w = world();
        for col in 0..2 {
            for row in 0..2 {
                put(&mut w, 10 + col, 20 + row, 565, (col * 18) as i16, (row * 18) as i16);
            }
        }
        for (x, y) in [(8, 21), (9, 21), (10, 21), (11, 21)] {
            w.wires.set(x, y, WireColor::Red, true);
        }
        let mut wiring = Wiring::new();
        // Direct probe (the flood's exit clear wipes `skip`, `Wiring.cs:977-978`).
        wiring.hit_wire_single(&mut w, 11, 21);
        for col in 0..2 {
            for row in 0..2 {
                let (x, y) = (10 + col, 20 + row);
                assert_eq!(w.tile_frame_x(x, y), col * 18 + 36, "cell ({x},{y})");
                assert!(wiring.skip.contains(&(x, y)), "SkipWire ({x},{y})");
            }
        }
    }

    #[test]
    fn the_monolith_flips_its_frame_y() {
        // `WorldGen.SwitchMonolith` (`WorldGen.cs:51530-51676`): the 480
        // monolith's frameY flips ±54.
        let mut w = wired_device(10, 20, 480, 0, 0);
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        assert_eq!(w.tile_frame_y(10, 20), 54);
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        assert_eq!(w.tile_frame_y(10, 20), 0);
    }

    #[test]
    fn the_monolith_leaves_non_monolith_cells_untouched() {
        // `WorldGen.SwitchMonolith` (`WorldGen.cs:51530-51676`): the frameY
        // flip runs ONLY for the nine monolith kinds — the C# if/else-if
        // chain has no final `else`, so any other active tile inside the
        // sprite rect keeps its frame (the port used to flip every cell).
        let mut w = wired_device(10, 20, 480, 0, 0);
        // The 2×3 body: the anchor column stays 480; a stone block (1) sits
        // in the body's right column — it must NOT flip.
        for row in 0..3i32 {
            put(&mut w, 10, 20 + row, 480, 0, (row * 18) as i16);
            put(&mut w, 11, 20 + row, 1, 0, 7);
        }
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        for row in 0..3i32 {
            // Each body cell flips by its own frame: row offset + 54.
            assert_eq!(w.tile_frame_y(10, 20 + row), 54 + row * 18, "the monolith flipped");
            assert_eq!(w.tile_frame_y(11, 20 + row), 7, "the stone kept its frame");
        }
    }

    #[test]
    fn the_monolith_variants_flip_by_their_own_steps() {
        // `WorldGen.SwitchMonolith`: 410 flips ±56 (`:51564-51573`), the
        // 658 wraps +54 mod 162 (`:51608-51618`), the rest ±54. The 733
        // Moon-Lord monolith is 3×3 (`:51535-51537`).
        // 410: 0 → 56 → 0.
        let mut w = wired_device(10, 20, 410, 0, 0);
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        assert_eq!(w.tile_frame_y(10, 20), 56, "the 410 step is 56");
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        assert_eq!(w.tile_frame_y(10, 20), 0);
        // 658: 0 → 54 → 108 → 0 (the third trip wraps 162 → 0).
        let mut w = wired_device(10, 20, 658, 0, 0);
        let mut wiring = Wiring::new();
        for expected in [54, 108, 0] {
            wiring.trip_wire(&mut w, 8, 20, 1, 1);
            assert_eq!(w.tile_frame_y(10, 20), expected, "the 658 wrap");
        }
        // 733: the 3-wide body flips all three columns ±54.
        let mut w = wired_device(10, 20, 733, 0, 0);
        for col in 0..3i32 {
            for row in 0..3i32 {
                put(&mut w, 10 + col, 20 + row, 733, (col * 18) as i16, (row * 18) as i16);
            }
        }
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        for col in 0..3i32 {
            for row in 0..3i32 {
                assert_eq!(
                    w.tile_frame_y(10 + col, 20 + row),
                    54 + row * 18,
                    "the 733 3×3 flip"
                );
            }
        }
    }

    #[test]
    fn the_grate_pair_swaps_types_and_queues_the_wake_drops() {
        // `Wiring.cs:2620-2629`: 546 (Grate) ↔ 557 (GrateClosed) swap types
        // and run `SquareTileFrame` — the wake's object-cascade drops queue
        // like the actuation cascade's (the port used to discard them).
        let mut w = wired_device(10, 20, 546, 0, 0);
        // A work bench (18) at (10,19)/(11,19): its left support (10,20) is
        // the solid grate, but the right support (11,20) is empty — the
        // bench is already unsupported, so the wake's `Check2x1` kills it
        // and its drop must queue (not be discarded).
        put(&mut w, 10, 19, 18, 0, 0);
        put(&mut w, 11, 19, 18, 18, 0);
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        assert_eq!(w.tile(10, 20).unwrap().kind, 557, "the grate closed");
        let drops = wiring.take_actuation_drops();
        assert!(drops.iter().any(|d| d.tile_kind == 18), "the unsupported bench drop queued");
        // The reverse trip reopens the grate.
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        assert_eq!(w.tile(10, 20).unwrap().kind, 546, "the grate reopened");
    }

    #[test]
    fn the_announcement_box_prints_the_sign_text() {
        // `Wiring.cs:1177-1233`: the disabled guard and the sign text
        // through `Main.NewTextMultiline` — the app prints the drained
        // (anchor, text) pair.
        let mut w = world();
        put(&mut w, 10, 20, 425, 0, 0);
        // The full 2x2 box the SkipWire walk covers (`:1183-1189`); the
        // record sits at the ORIGIN (10, 20) — ReadSign's exact match.
        put(&mut w, 11, 20, 425, 18, 0);
        put(&mut w, 10, 21, 425, 0, 18);
        put(&mut w, 11, 21, 425, 18, 18);
        w.signs.push(Some(crate::wld::sections::WldSign {
            text: "hello wiring".into(),
            x: 10,
            y: 20,
        }));
        let si = w.index(8, 20);
        w.tiles[si] = Tile {
            kind: 135,
            ..Default::default()
        };
        w.tiles[si].flags |= FLAG_ACTIVE;
        w.wires.set(8, 20, WireColor::Red, true);
        w.wires.set(9, 20, WireColor::Red, true);
        w.wires.set(10, 20, WireColor::Red, true);
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        let events = wiring.take_announcement_events();
        assert_eq!(events.len(), 1, "the box's text is announced");
        assert_eq!(events[0].0, 10, "the anchor x");
        assert_eq!(events[0].1, 20, "the anchor y");
        assert_eq!(events[0].2, "hello wiring");
        // The disabled guard (`Main.AnnouncementBoxDisabled`).
        w.announcement_box_disabled = true;
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        assert!(wiring.take_announcement_events().is_empty());
    }

    /// W4-f22 retire — the 425 arm's `Sign.ReadSign(num7, num8,
    /// CreateIfMissing: false)` (`Wiring.cs:1195`, `Sign.cs:24-60`): the
    /// record lookup is the EXACT origin match, not a 2x2-box scan — a
    /// record parked at a non-origin cell of the box is invisible; and the
    /// `!Main.tileSign[type]` arm (`Sign.cs:30-34`) kills a stale record
    /// whose origin tile is no longer a sign kind, answering -1.
    #[test]
    fn the_announcement_box_reads_only_the_exact_origin_record() {
        let mut w = world();
        put(&mut w, 10, 20, 425, 0, 0);
        put(&mut w, 11, 20, 425, 18, 0);
        put(&mut w, 10, 21, 425, 0, 18);
        put(&mut w, 11, 21, 425, 18, 18);
        // A record at the box's BOTTOM-RIGHT cell — not the origin.
        w.signs.push(Some(crate::wld::sections::WldSign {
            text: "off-origin".into(),
            x: 11,
            y: 21,
        }));
        let si = w.index(8, 20);
        w.tiles[si] = Tile { kind: 135, ..Default::default() };
        w.tiles[si].flags |= FLAG_ACTIVE;
        w.wires.set(8, 20, WireColor::Red, true);
        w.wires.set(9, 20, WireColor::Red, true);
        w.wires.set(10, 20, WireColor::Red, true);
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        assert!(
            wiring.take_announcement_events().is_empty(),
            "ReadSign finds no record at the origin"
        );
        // Move the record to the origin: now it announces.
        w.signs[0].as_mut().unwrap().x = 10;
        w.signs[0].as_mut().unwrap().y = 20;
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        assert_eq!(wiring.take_announcement_events().len(), 1);
        // The origin tile turns to stone while the OTHER cells stay 425:
        // the flood still hits the 425 cells, their decode lands on the
        // stone origin, and ReadSign's `!Main.tileSign[type]` arm kills the
        // stale record (`Sign.cs:30-34`) — nothing announces.
        put(&mut w, 10, 20, 1, 0, 0);
        w.wires.set(11, 20, WireColor::Red, true);
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        assert!(wiring.take_announcement_events().is_empty());
        assert!(w.signs.is_empty(), "the non-sign origin killed the record");
    }

    #[test]
    fn the_party_centre_requests_the_toggle() {
        // `Wiring.cs:2106-2108` → `BirthdayParty.ToggleManualParty`.
        let mut w = wired_device(10, 20, 455, 0, 0);
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        assert_eq!(wiring.take_party_toggles(), 1);
    }

    #[test]
    fn the_party_centre_flips_party_state_inline_for_the_statue_arm() {
        // c29520 — `Wiring.cs:2106-2108` flips the party flag inline in the
        // flood, so the style-9 bunny statue (`:2378-2383`) reads the live
        // `PartyIsUp` at its own hit; the core mirror flips without an
        // app-side re-sync before the next trip.
        let mut w = wired_device(10, 20, 455, 0, 0);
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        assert_eq!(wiring.take_party_toggles(), 1);
        assert!(wiring.party_is_up(), "the manual party toggled up inline");
        let mut w2 = super::statue_tests::world_with_statue(9, 0);
        wiring.trip_wire(&mut w2, 9, 20, 1, 1);
        assert_eq!(
            wiring.take_statue_spawns(),
            vec![StatueSpawn::Npc {
                x: super::statue_tests::ANCHOR_X,
                y: super::statue_tests::ANCHOR_Y - 12,
                npc_id: 540,
                cap_ids: &[],
                cap_x: super::statue_tests::ANCHOR_X,
                cap_y: super::statue_tests::ANCHOR_Y,
            }],
            "the statue sees the inline-toggled party state"
        );
    }

    #[test]
    fn the_hit_switch_else_arm_shifts_the_lever_block_and_trips() {
        // `Wiring.cs:343-377`: a 132 lever shifts its 2×2 block's frameX by
        // +36 and trips the 2×2 rect. The lamp sits OUTSIDE the rect on a
        // wired cell reached from the rect's wire — a wired cell inside the
        // rect is a flood seed and seeds are `SkipWire`-suppressed
        // (`Wiring.cs:841`).
        let mut w = world();
        // The lever pair is frame-important in vanilla
        // (`Main.tileFrameImportant[132] = true`, `Main.cs:7718`; the
        // `TileFrameImportant` case 132 owns the block frame), so a
        // neighbour's reframe must not touch it. The port marks kinds lazily
        // at placement; a hand-built fixture marks it the same way.
        w.frame_important
            .resize(crate::tiledata::TILE_COUNT, false);
        w.frame_important[132] = true;
        // `Wiring.cs:374` → `WorldGen.TileFrame(num6, num7)` → `Check2x2`
        // (`WorldGen.cs:48950-49022`): the 2×2 must be complete and rest on
        // a valid floor, otherwise the 132 object is destroyed with its 513
        // drop instead of surviving the toggle.
        put(&mut w, 10, 20, 132, 0, 0);
        put(&mut w, 11, 20, 132, 18, 0);
        put(&mut w, 10, 21, 132, 0, 18);
        put(&mut w, 11, 21, 132, 18, 18);
        put(&mut w, 10, 22, 1, 0, 0);
        put(&mut w, 11, 22, 1, 0, 0);
        put(&mut w, 12, 20, 421, 0, 0);
        // The rect's wire on (11, 20), the lamp's own cell wire.
        w.wires.set(10, 20, WireColor::Red, true);
        w.wires.set(11, 20, WireColor::Red, true);
        w.wires.set(12, 20, WireColor::Red, true);
        let mut wiring = Wiring::new();
        wiring.hit_switch(&mut w, 10, 20);
        assert_eq!(w.tile_frame_x(10, 20), 36, "the lever shifted");
        assert!(w.tile_active(10, 20), "the supported lever survives Check2x2");
        assert_eq!(w.tile(12, 20).unwrap().kind, 422, "the lamp swapped");
    }

    #[test]
    fn c3176_unsupported_lever_and_detonator_are_rechecked_and_dropped() {
        // `Wiring.cs:374` → `WorldGen.TileFrame(num6, num7)` →
        // `Check2x2`: the 411 floor gate (`WorldGen.cs:48920-48931`) and the
        // 132 own-origin/floor arm (`:48950-49022`) destroy a 2×2 whose
        // floor is gone and drop 3545 / 513 (`:49161-49164` / `:49196-49199`).
        for (kind, drop_item) in [(132u16, 513i32), (411, 3545)] {
            let mut w = world();
            for dx in 0..2i32 {
                for dy in 0..2i32 {
                    put(
                        &mut w,
                        10 + dx,
                        20 + dy,
                        kind,
                        (dx * 18) as i16,
                        (dy * 18) as i16,
                    );
                }
            }
            let mut wiring = Wiring::new();
            wiring.hit_switch(&mut w, 10, 20);
            for dx in 0..2i32 {
                for dy in 0..2i32 {
                    assert!(
                        !w.tile_active(10 + dx, 20 + dy),
                        "kind {kind} unsupported cell ({dx},{dy}) killed"
                    );
                }
            }
            let drops = wiring.take_actuation_drops();
            assert!(
                drops.iter().any(|d| {
                    d.tile_kind == kind
                        && d.item == Some(drop_item)
                        && (d.x, d.y) == (10, 20)
                }),
                "kind {kind} queues its {drop_item} drop at the anchor"
            );
            assert_eq!(
                wiring.take_switch_clicks(),
                vec![(10 * 16, 20 * 16)],
                "the click still queues after the Check2x2 kill"
            );
        }
        // A 411 detonator standing on a solid floor survives the toggle.
        let mut w = world();
        for dx in 0..2i32 {
            for dy in 0..2i32 {
                put(&mut w, 10 + dx, 20 + dy, 411, (dx * 18) as i16, (dy * 18) as i16);
            }
            put(&mut w, 10 + dx, 22, 1, 0, 0);
        }
        let mut wiring = Wiring::new();
        wiring.hit_switch(&mut w, 10, 20);
        assert_eq!(w.tile_frame_x(10, 20), 36, "the supported detonator shifted");
        assert!(w.tile_active(10, 20), "the supported detonator survives");
        assert!(wiring.take_actuation_drops().is_empty());
    }

    #[test]
    fn c3176_lever_bad_floor_shifts_the_132_frame_band_by_72() {
        // `WorldGen.cs:48995-49021`: a 132 with a bad floor but a wall behind
        // every cell keeps its 2×2 and shifts frameX +72 (style < 72) or −72
        // (good floor, style >= 72).
        let mut w = world();
        for dx in 0..2i32 {
            for dy in 0..2i32 {
                put(&mut w, 10 + dx, 20 + dy, 132, (dx * 18) as i16, (dy * 18) as i16);
                w.tile_mut(10 + dx, 20 + dy).unwrap().wall = 1;
            }
        }
        let mut wiring = Wiring::new();
        wiring.hit_switch(&mut w, 10, 20);
        // Toggle +36 → 36/54 (style 1); bad floor + wall → +72 → 108/126.
        assert_eq!(w.tile_frame_x(10, 20), 108, "walled bad floor +72 (left)");
        assert_eq!(w.tile_frame_x(11, 20), 126, "walled bad floor +72 (right)");
        assert!(w.tile_active(10, 20), "the 132 survives the band shift");
        assert!(wiring.take_actuation_drops().is_empty());
        // A good floor + style >= 72 strips the band: 72/90 → toggle +36 →
        // 108/126 (style 108) → Check2x2 −72 → 36/54.
        let mut w = world();
        for dx in 0..2i32 {
            for dy in 0..2i32 {
                put(
                    &mut w,
                    10 + dx,
                    20 + dy,
                    132,
                    (72 + dx * 18) as i16,
                    (dy * 18) as i16,
                );
            }
            put(&mut w, 10 + dx, 22, 1, 0, 0);
        }
        let mut wiring = Wiring::new();
        wiring.hit_switch(&mut w, 10, 20);
        assert_eq!(w.tile_frame_x(10, 20), 36, "supported style ≥72 strips −72");
        assert_eq!(w.tile_frame_x(11, 20), 54, "supported style ≥72 strips −72 (right)");
        assert!(w.tile_active(10, 20), "the supported 132 survives");
    }

    #[test]
    fn the_switch_track_requests_the_flip_after_check_mech_5() {
        // `Wiring.cs:1748-1752`: case 314 runs `CheckMech(5)` then requests
        // `Minecart.FlipSwitchTrack`. The re-trip inside the window is silent.
        let mut w = wired_device(10, 20, 314, 1, 0);
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        assert_eq!(wiring.take_switch_track_flips(), vec![(10, 20)]);
        wiring.trip_wire(&mut w, 8, 20, 1, 1);
        assert!(wiring.take_switch_track_flips().is_empty(), "CheckMech(5) holds");
    }

    #[test]
    fn the_hopper_and_extractinator_request_their_anchors() {
        // `Wiring.cs:2060-2067`: cases 21/467 (Hopper) and 219/642
        // (Extractinator) emit the hit cell + kind; the app resolves the
        // anchor, CheckMech(60) and the chest gates.
        for (kind, is_hopper) in [(21u16, true), (467, true), (219, false), (642, false)] {
            let mut w = wired_device(10, 20, kind, 0, 0);
            let mut wiring = Wiring::new();
            wiring.trip_wire(&mut w, 8, 20, 1, 1);
            if is_hopper {
                assert_eq!(wiring.take_hopper_requests(), vec![(10, 20, kind)]);
                assert!(wiring.take_extractinator_requests().is_empty());
            } else {
                assert_eq!(wiring.take_extractinator_requests(), vec![(10, 20, kind)]);
                assert!(wiring.take_hopper_requests().is_empty());
            }
        }
    }
}

#[cfg(test)]
mod w4_c42_batch1_tests {
    //! W4-c42 batch 1 — the five missing tile-mechanical arms: the campfire
    //! 215 (`ToggleCampFire`), the torch 4 (`ToggleTorch`), the stone blocks
    //! 130/131 and the open-door close (11 → `CloseDoor(forced: true)`).
    //! WRITTEN NOT RUN (code-only lane).

    use super::*;
    use crate::tile::{Tile, FLAG_ACTIVE};

    fn put(w: &mut World, x: i32, y: i32, kind: u16, fx: i16, fy: i16) {
        let i = w.index(x, y);
        w.tiles[i] = Tile { kind, frame_x: fx, frame_y: fy, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
    }

    fn world() -> World {
        World::new("t".into(), 64, 64)
    }

    #[test]
    fn c42_the_campfire_flips_its_3x2_body_and_skips_it() {
        // `Wiring.cs:3083-3125`: the anchor decodes from `frameX % 54 / 18`
        // / `frameY % 36 / 18`; the lit body (anchor frameY 0) shifts +36
        // over every active same-kind cell, SkipWire 3×2.
        let mut w = world();
        for col in 0..3i32 {
            for row in 0..2i32 {
                put(&mut w, 10 + col, 20 + row, 215, (col * 18) as i16, (row * 18) as i16);
            }
        }
        let mut wiring = Wiring::new();
        wiring.hit_wire_single(&mut w, 11, 21); // a non-anchor cell
        for col in 0..3i32 {
            for row in 0..2i32 {
                assert_eq!(w.tile(10 + col, 20 + row).unwrap().frame_y, (row * 18 + 36) as i16);
                assert!(wiring.skip.contains(&(10 + col, 20 + row)));
            }
        }
        // The second hit flips back (anchor frameY 36 >= 36 → −36).
        let mut wiring2 = Wiring::new();
        wiring2.hit_wire_single(&mut w, 10, 20);
        for col in 0..3i32 {
            for row in 0..2i32 {
                assert_eq!(w.tile(10 + col, 20 + row).unwrap().frame_y, (row * 18) as i16);
            }
        }
    }

    #[test]
    fn c42_the_campfire_validation_kills_a_broken_body() {
        // `:3095-3098`: a missing cell fails ValidateTileSquareIsActiveAndOfType
        // — the matching cells die (drops collected) and no frame shifts.
        let mut w = world();
        for col in 0..3i32 {
            for row in 0..2i32 {
                if (col, row) != (2, 1) {
                    put(&mut w, 10 + col, 20 + row, 215, (col * 18) as i16, (row * 18) as i16);
                }
            }
        }
        let mut wiring = Wiring::new();
        wiring.hit_wire_single(&mut w, 10, 20);
        for col in 0..3i32 {
            for row in 0..2i32 {
                if (col, row) != (2, 1) {
                    assert!(!w.tile_active(10 + col, 20 + row), "({col},{row}) killed");
                }
            }
        }
        // The kills run (the cells die): the first kill (10, 20) clears the
        // anchor cell and its `SquareTileFrame` walk (`WorldGen.cs:81694-81705`,
        // 3×3 starting at (9, 19)) reaches the surviving cell (10, 21) first;
        // `Check3x2(10, 21, 215)` (`WorldGen.cs:49678`) fails the square and
        // spawns the campfire drop (`WorldGen.cs:50066-50068`
        // GetCampfireItemDrop(0) → item 966, 32×32 rect) at the CHECK's
        // trigger cell `(i, j) = (10, 21)`, then kills the rest under
        // `destroyObject`; later cells are already inactive, so exactly one
        // drop is expected.
        let drops = wiring.take_actuation_drops();
        assert_eq!(drops.len(), 1, "one campfire drop queued: {drops:?}");
        assert_eq!(drops[0].tile_kind, 215);
        assert_eq!(drops[0].item, Some(966), "GetCampfireItemDrop style 0");
        assert_eq!((drops[0].x, drops[0].y), (10, 21), "drop at the Check3x2 trigger cell");
    }

    #[test]
    fn c42_the_torch_toggles_frame_x_by_66() {
        // `Wiring.cs:2986-3001` (`ToggleTorch`): frameX < 66 → +66, else −66.
        for (start, next) in [(0i16, 66i16), (66, 0), (132, 66)] {
            let mut w = world();
            put(&mut w, 10, 20, 4, start, 0);
            let mut wiring = Wiring::new();
            wiring.hit_wire_single(&mut w, 10, 20);
            assert_eq!(w.tile_frame_x(10, 20), i32::from(next), "start {start}");
        }
    }

    /// Research/95 §4 unification (research/233, f11 §8.5 row 4) — the
    /// forced-state half on the KEPT c42 free-fn family (batch-H re-point:
    /// the f11 method-centric shape dropped): `Some(off)` refuses (the C#
    /// `HasValue && !Value == flag` early return), `Some(!off)` flips,
    /// `None` flips (the wire path). The campfire's validate-kill runs
    /// BEFORE the forced gate (`Wiring.cs:3095-3103`, the `drops`
    /// out-param), and the skips out-collector gathers the 3×2 only when
    /// the flip runs. WRITTEN NOT RUN (code-only).
    #[test]
    fn w4_f11_the_unified_light_family_honours_the_forced_state() {
        let rig = || {
            let mut w = world();
            for dx in 0..3i32 {
                for dy in 0..2i32 {
                    put(&mut w, 10 + dx, 20 + dy, 215, (dx * 18) as i16, (dy * 18) as i16);
                }
            }
            w
        };
        let mut w = rig();
        let mut drops = Vec::new();
        let mut rng = crate::UnifiedRandom::new(1);
        // Lit campfire (anchor frameY 0 < 36 → off=false): forced ON
        // (Some(true)) refuses — no flip, no skips.
        let mut skips = Vec::new();
        let _ = toggle_campfire(&mut w, 10, 20, Some(true), Some(&mut skips), &mut drops, &mut rng);
        assert_eq!(w.tile_frame_y(10, 20), 0, "forced ON on a lit body refuses");
        assert!(skips.is_empty(), "no SkipWire on refusal");
        // Forced OFF (Some(false)) flips the whole body + collects the skips.
        let _ = toggle_campfire(&mut w, 10, 20, Some(false), Some(&mut skips), &mut drops, &mut rng);
        assert_eq!(w.tile_frame_y(10, 20), 36, "forced OFF unlit the body");
        assert_eq!(skips.len(), 6, "the 3×2 skip set");
        // None (the wire path) flips back.
        let _ = toggle_campfire(&mut w, 10, 20, None, None, &mut drops, &mut rng);
        assert_eq!(w.tile_frame_y(10, 20), 0, "null forced flips");
        // The single-cell families carry the same gate: the holiday light
        // (149, OFF = frameX >= 54) and the candle (33, OFF = frameX > 0).
        put(&mut w, 20, 20, 149, 0, 0);
        let _ = toggle_holiday_light(&mut w, 20, 20, Some(true));
        assert_eq!(w.tile_frame_x(20, 20), 0, "forced ON on a lit light refuses");
        let _ = toggle_holiday_light(&mut w, 20, 20, Some(false));
        assert_eq!(w.tile_frame_x(20, 20), 54, "forced OFF flips +54");
        put(&mut w, 21, 20, 33, 18, 0);
        let _ = toggle_candle(&mut w, 21, 20, Some(false));
        assert_eq!(w.tile_frame_x(21, 20), 18, "forced OFF on an OFF candle refuses");
        let _ = toggle_candle(&mut w, 21, 20, Some(true));
        assert_eq!(w.tile_frame_x(21, 20), 0, "forced ON re-lights (−18)");
        // The anchor-keyed families: the chandelier (34) reads the anchor's
        // `% 108` flag, not the clicked cell's.
        for dx in 0..3i32 {
            for dy in 0..3i32 {
                put(&mut w, 30 + dx, 20 + dy, 34, (dx * 18) as i16, (dy * 18) as i16);
            }
        }
        // Click the middle cell (frameX 18): anchor (30, 20), frameX 0 → lit.
        let _ = toggle_chandelier(&mut w, 31, 21, Some(true), None);
        assert_eq!(w.tile_frame_x(30, 20), 0, "the anchor gate refused");
        let _ = toggle_chandelier(&mut w, 31, 21, Some(false), None);
        assert_eq!(w.tile_frame_x(30, 20), 54, "forced OFF flipped the 3×3");
        assert_eq!(w.tile_frame_x(32, 22), 54 + 36, "every cell rode the ±54");
    }

    #[test]
    fn c42_the_active_stone_block_swaps_and_wakes() {
        // `Wiring.cs:1423-1432`: air above + CanKillTile passes → 130 → 131.
        let mut w = world();
        put(&mut w, 10, 20, 130, 0, 0);
        let mut wiring = Wiring::new();
        wiring.hit_wire_single(&mut w, 10, 20);
        assert_eq!(w.tile(10, 20).unwrap().kind, 131);
        // The chest above refuses (`PreventsActuationUnder`, `:1425`).
        let mut w2 = world();
        put(&mut w2, 10, 20, 130, 0, 0);
        put(&mut w2, 10, 19, 21, 0, 0);
        let mut wiring2 = Wiring::new();
        wiring2.hit_wire_single(&mut w2, 10, 20);
        assert_eq!(w2.tile(10, 20).unwrap().kind, 130, "the chest holds the block");
        // An inactive above-cell passes the conjunct (`!above.active()`).
        let mut w3 = world();
        put(&mut w3, 10, 20, 130, 0, 0);
        let i = w3.index(10, 19);
        w3.tiles[i] = Tile { kind: 21, ..Default::default() }; // NOT active
        let mut wiring3 = Wiring::new();
        wiring3.hit_wire_single(&mut w3, 10, 20);
        assert_eq!(w3.tile(10, 20).unwrap().kind, 131);
    }

    #[test]
    fn c42_the_inactive_stone_block_swaps_back_unconditionally() {
        // `Wiring.cs:1433-1439`: 131 → 130 with no gate — even under a chest.
        let mut w = world();
        put(&mut w, 10, 20, 131, 0, 0);
        put(&mut w, 10, 19, 21, 0, 0);
        let mut wiring = Wiring::new();
        wiring.hit_wire_single(&mut w, 10, 20);
        assert_eq!(w.tile(10, 20).unwrap().kind, 130);
    }

    #[test]
    fn c42_the_open_door_closes_forced_and_skips_the_hinge() {
        // `Wiring.cs:1464-1471` → `CloseDoor(forced: true)`
        // (`WorldGen.cs:32115-32220`): the open pair (frameX 0/18, rows
        // 0/18/36) closes onto the hinge column; the hinge's three cells
        // join the skip set (`:32207-32209`) and the close cue queues.
        let mut w = world();
        for row in 0..3i32 {
            put(&mut w, 10, 17 + row, 11, 0, (row * 18) as i16);
            put(&mut w, 11, 17 + row, 11, 18, (row * 18) as i16);
        }
        let mut wiring = Wiring::new();
        // The wired door arms gate their `SkipWire` calls on `Wiring.running`
        // (`WorldGen.cs:32205-32209`, true only inside `TripWire`). A direct
        // `HitWireSingle` probe stands in for that call, so the flag is set
        // the way the flood would.
        wiring.running = true;
        wiring.hit_wire_single(&mut w, 11, 18); // the leaf cell
        assert_eq!(w.tile(10, 18).unwrap().kind, 10, "the hinge closed");
        assert!(!w.tile_active(11, 18), "the leaf deactivated");
        for row in 0..3i32 {
            assert!(wiring.skip.contains(&(10, 17 + row)), "hinge row {row} skipped");
        }
        assert_eq!(wiring.take_door_cues(), vec![(false, 11 * 16, 18 * 16)]);
    }

    #[test]
    fn c3178_the_open_door_validate_kills_queue_drops_even_when_close_refuses() {
        // `WorldGen.CloseDoor` (`WorldGen.cs:32178-32181`) calls
        // `ValidateTileSquareIsActiveAndOfType` (`:38294-38341`) before its
        // write; a broken 2×3 open door kills its standing 11 cells there and
        // the `false` return refuses the close — the kills' drops still spawn.
        let mut w = world();
        for row in 0..3i32 {
            put(&mut w, 10, 17 + row, 11, 0, (row * 18) as i16);
            if row != 2 {
                put(&mut w, 11, 17 + row, 11, 18, (row * 18) as i16);
            }
        }
        // (11, 19) is missing → the validate fails and kills the 11 cells.
        let mut wiring = Wiring::new();
        wiring.hit_wire_single(&mut w, 11, 18);
        assert!(
            !w.tile_active(10, 18),
            "the validate killed the standing open-door cells"
        );
        let drops = wiring.take_actuation_drops();
        assert!(
            drops.iter().any(|d| d.tile_kind == 11),
            "the validate kills' door drop queued despite the refused close"
        );
        assert!(
            wiring.take_door_echoes().is_empty(),
            "the refused close queues no SendData(19) echo"
        );
        assert!(
            wiring.take_door_cues().is_empty(),
            "the refused close plays no door cue"
        );
    }

    /// The f11-unique actuator-precedence pin (research/95 §4 witness
    /// union: `w4_f11_an_actuated_torch_actuates_instead_of_toggling`,
    /// kept — the ActuateForced-refusal interaction). `Wiring.cs:1002-
    /// 1009`: an actuated tile runs `ActuateForced` first; a non-solid
    /// kind refuses the actuation and the device arm still runs (the C#
    /// fall-through). WRITTEN NOT RUN (code-only).
    #[test]
    fn w4_f11_an_actuated_torch_actuates_instead_of_toggling() {
        let mut w = world();
        put(&mut w, 10, 20, 4, 0, 0);
        let i = w.index(10, 20);
        w.tiles[i].flags |= crate::tile::FLAG_ACTUATOR;
        let mut wiring = Wiring::new();
        wiring.hit_wire_single(&mut w, 10, 20);
        // The torch is not solid — ActuateForced refuses, the tile stays
        // active and the torch arm still toggles.
        assert_eq!(
            w.tile_frame_x(10, 20),
            66,
            "the non-solid actuator refused, the toggle ran"
        );
    }
}

#[cfg(test)]
mod w4_c42_batch2_tests {
    //! W4-c42 batch 2 — the closed-door open (10 → the rand-direction
    //! `OpenDoor` + retry), the trapdoor pair (386/387 → `ShiftTrapdoor`)
    //! and the tall-gate pair (388/389 → `ShiftTallGate`).
    //! WRITTEN NOT RUN (code-only lane).

    use super::*;
    use crate::tile::{Tile, FLAG_ACTIVE};

    fn put(w: &mut World, x: i32, y: i32, kind: u16, fx: i16, fy: i16) {
        let i = w.index(x, y);
        w.tiles[i] = Tile { kind, frame_x: fx, frame_y: fy, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
    }

    fn world() -> World {
        World::new("t".into(), 64, 64)
    }

    /// A style-0 closed door at column 10, rows 17-19 (the `edit.rs`
    /// `closed_door_world` shape, frames 0/0/18/36).
    fn closed_door(w: &mut World) {
        for row in 0..3i32 {
            put(w, 10, 17 + row, 10, 0, (row * 18) as i16);
        }
    }

    /// The f11-unique deterministic-draw pin (research/95 §1 witness union:
    /// `w4_f11_the_door_direction_draw_is_deterministic`, kept verbatim —
    /// the lean-column observable, distinct from the c42 stream-join pin).
    #[test]
    fn w4_f11_the_door_direction_draw_is_deterministic() {
        let run = |seed: u64| {
            let mut w = world();
            closed_door(&mut w);
            let mut wiring = Wiring::new();
            wiring.seed_rand(seed);
            wiring.hit_wire_single(&mut w, 10, 18);
            // The lean column: 11 (right) or 9 (left).
            let right = w.tile(11, 17).is_some_and(|t| t.active() && t.kind == 11);
            let left = w.tile(9, 17).is_some_and(|t| t.active() && t.kind == 11);
            (right, left, wiring.rand)
        };
        assert_eq!(run(7), run(7), "the same seed opens the same way");
        // C# `case 10` (`Wiring.cs:1472-1491`) draws `Main.rand.Next(2)` once
        // as the arm's FIRST wiring-stream draw: the lean matches a direct
        // `next_max(2)` from an identically seeded stream and the post-roll
        // state is exactly one draw ahead (no extra draws, not a separate RNG).
        for seed in [7u64, 1234] {
            let mut oracle = UnifiedRandom::new(seed as i32);
            let roll = oracle.next_max(2);
            let (right, left, rand) = run(seed);
            assert_eq!(left, roll == 0, "seed {seed}: Next(2) == 0 leans left");
            assert_eq!(right, roll != 0, "seed {seed}: Next(2) != 0 leans right");
            assert_eq!(rand, oracle, "seed {seed}: exactly one wiring-stream draw");
        }
    }

    #[test]
    fn c42_the_closed_door_opens_with_one_roll_and_skips_the_block() {
        // `Wiring.cs:1472-1491`: one Next(2) roll picks the direction; the
        // open succeeds, the 2×3 block joins the skip set
        // (`WorldGen.cs:38133-38141`) and the open cue queues at the
        // clicked cell. The roll direction is stream-dependent — either
        // hinge column is legal, the block is the union.
        let mut w = world();
        closed_door(&mut w);
        let mut wiring = Wiring::new();
        wiring.seed_rand(42);
        // `Wiring.running` is true inside the flood (`Wiring.cs:531`); the
        // open-block `SkipWire` is gated on it (`WorldGen.cs:38133`).
        wiring.running = true;
        wiring.hit_wire_single(&mut w, 10, 18);
        let hinge_x = if w.tile(10, 18).unwrap().kind == 11 && w.tile(9, 18).is_some_and(|t| t.active()) {
            9
        } else {
            10
        };
        for row in 0..3i32 {
            for dx in 0..2i32 {
                let t = w.tile(hinge_x + dx, 17 + row).unwrap();
                assert!(t.active() && t.kind == 11, "({},{row}) opened", hinge_x + dx);
                assert!(wiring.skip.contains(&(hinge_x + dx, 17 + row)));
            }
        }
        assert_eq!(wiring.take_door_cues(), vec![(true, 10 * 16, 18 * 16)]);
    }

    #[test]
    fn c42_the_door_open_retries_the_opposite_direction() {
        // `:1479-1484`: a blocker in the first direction's column refuses
        // it; the retry opens the other way. Both columns blocked → no
        // open, no cue (the validate-kills still queue their drops).
        let mut w = world();
        closed_door(&mut w);
        for row in 0..3i32 {
            put(&mut w, 11, 17 + row, 1, 0, 0); // the right column blocked
        }
        let mut wiring = Wiring::new();
        wiring.seed_rand(42);
        wiring.hit_wire_single(&mut w, 10, 18);
        // Whichever direction rolled first, only the LEFT open can succeed.
        assert!(w.tile(9, 18).is_some_and(|t| t.active() && t.kind == 11), "opened left");
        assert_eq!(wiring.take_door_cues(), vec![(true, 10 * 16, 18 * 16)]);
        // Both columns blocked: neither attempt opens.
        let mut w2 = world();
        closed_door(&mut w2);
        for row in 0..3i32 {
            put(&mut w2, 11, 17 + row, 1, 0, 0);
            put(&mut w2, 9, 17 + row, 1, 0, 0);
        }
        let mut wiring2 = Wiring::new();
        wiring2.seed_rand(42);
        wiring2.hit_wire_single(&mut w2, 10, 18);
        assert!(w2.tile(10, 18).unwrap().kind == 10, "still closed");
        assert!(wiring2.take_door_cues().is_empty());
    }

    #[test]
    fn c42_the_door_roll_joins_the_wiring_stream() {
        // The Next(2) draw is the FIRST wiring-stream draw of the arm
        // (`Wiring.cs:1472-1491`): the chosen hinge equals a direct
        // `next_max(2)` from an identically seeded stream, the post-roll
        // state is exactly one draw ahead, and the stream's second draw is
        // preserved for the next consumer.
        for seed in [7u64, 1234] {
            let mut w = world();
            closed_door(&mut w);
            let mut wiring = Wiring::new();
            wiring.seed_rand(seed);
            let mut oracle = UnifiedRandom::new(seed as i32);
            let first = oracle.next_max(2);
            let second = oracle.next_max(2);
            wiring.hit_wire_single(&mut w, 10, 18);
            let dir = if w.tile(9, 18).is_some_and(|t| t.active()) { -1 } else { 1 };
            assert_eq!(
                dir,
                if first == 0 { -1 } else { 1 },
                "seed {seed}: the direction is the first stream draw"
            );
            let mut expect = UnifiedRandom::new(seed as i32);
            expect.next_max(2);
            assert_eq!(wiring.rand, expect, "seed {seed}: exactly one wiring-stream draw");
            assert_eq!(
                wiring.rand.next_max(2),
                second,
                "seed {seed}: the next draw is the stream's second"
            );
        }
    }

    /// The closed trapdoor (386) style 0, top-row variant: the 2×2 at
    /// (10, 20), frames (col*18, row*18) — `GetTopLeftAndStyles` styleX 0.
    fn closed_trapdoor(w: &mut World) {
        for col in 0..2i32 {
            for row in 0..2i32 {
                put(w, 10 + col, 20 + row, 386, (col * 18) as i16, (row * 18) as i16);
            }
        }
        // The opened 387's `CheckTrapDoor` side anchors (`WorldGen.cs:52144`):
        // the trailing `TileFrame` tears an anchorless trapdoor down.
        put(w, 9, 21, 1, 0, 0);
        put(w, 12, 21, 1, 0, 0);
    }

    fn test_rng() -> crate::UnifiedRandom {
        crate::UnifiedRandom::new(0)
    }

    /// The f11 `onlyCloseOrOpen` param (research/95 §2 merge,
    /// `WorldGen.cs:51976`/`:52064`): the OPEN branch gates on
    /// `onlyCloseOrOpen != 1` and the CLOSE branch on `!= 0` — i.e. 1 refuses
    /// an OPEN on 386 (close-only) and 0 refuses a CLOSE on 387 (open-only).
    /// Both refusals fall to the PlaySound(9) thud at the ORIGINAL hit cell
    /// (the anchor adjustment only runs inside the branch).
    #[test]
    fn c42_the_trapdoor_only_close_or_open_gates_the_direction() {
        // 386 + onlyCloseOrOpen 1 (close-only): no open, one refusal thud.
        let mut w = world();
        closed_trapdoor(&mut w);
        let mut drops = Vec::new();
        let mut cell_kills = Vec::new();
        let mut cues = Vec::new();
        let mut rng = test_rng();
        let ok = crate::edit::shift_trapdoor_wired(
            &mut w, 10, 20, true, 1, &|_, _| false,
            &|_, _, _| true, &mut drops, &mut cell_kills, None, &mut cues, &mut rng,
        );
        assert!(!ok);
        assert!(w.tile(10, 20).is_some_and(|t| t.active() && t.kind == 386));
        assert_eq!(cues, vec![(false, 10 * 16, 20 * 16)]);
        // 387 + onlyCloseOrOpen 0 (open-only): no close, one refusal thud.
        let mut w2 = world();
        put(&mut w2, 10, 20, 387, 0, 0);
        put(&mut w2, 11, 20, 387, 18, 0);
        let mut cues2 = Vec::new();
        let ok2 = crate::edit::shift_trapdoor_wired(
            &mut w2, 10, 20, true, 0, &|_, _| false,
            &|_, _, _| true, &mut drops, &mut cell_kills, None, &mut cues2, &mut rng,
        );
        assert!(!ok2);
        assert!(w2.tile(10, 20).is_some_and(|t| t.active() && t.kind == 387));
        assert_eq!(cues2, vec![(false, 10 * 16, 20 * 16)]);
        // The allowed halves: 386 + 0 opens downward (`:51982-52022`).
        let mut w3 = world();
        closed_trapdoor(&mut w3);
        let mut cues3 = Vec::new();
        let ok3 = crate::edit::shift_trapdoor_wired(
            &mut w3, 10, 20, true, 0, &|_, _| false,
            &|_, _, _| true, &mut drops, &mut cell_kills, None, &mut cues3, &mut rng,
        );
        assert!(ok3, "0 must not gate the OPEN");
        assert!(w3.tile(10, 21).is_some_and(|t| t.active() && t.kind == 387));
        assert_eq!(cues3, vec![(true, 10 * 16 + 16, 20 * 16 + 16)]);
        // 387 + 1 closes upward (`:52064-52124`).
        let mut w4 = world();
        put(&mut w4, 10, 20, 387, 0, 0);
        put(&mut w4, 11, 20, 387, 18, 0);
        // The closed 386's `CheckTrapDoor` side anchors (styleX 1, row y).
        put(&mut w4, 9, 20, 1, 0, 0);
        put(&mut w4, 12, 20, 1, 0, 0);
        let mut cues4 = Vec::new();
        let ok4 = crate::edit::shift_trapdoor_wired(
            &mut w4, 10, 20, true, 1, &|_, _| false,
            &|_, _, _| true, &mut drops, &mut cell_kills, None, &mut cues4, &mut rng,
        );
        assert!(ok4, "1 must not gate the CLOSE");
        assert!(w4.tile(10, 20).is_some_and(|t| t.active() && t.kind == 386));
        assert_eq!(cues4, vec![(true, 10 * 16 + 16, 20 * 16)]);
        // The default -1 still opens (the c42 wiring arm's shape).
        let mut w5 = world();
        closed_trapdoor(&mut w5);
        assert!(crate::edit::shift_trapdoor_wired(
            &mut w5, 10, 20, true, -1, &|_, _| false,
            &|_, _, _| true, &mut drops, &mut cell_kills, None, &mut cues2, &mut rng,
        ));
    }

    #[test]
    fn c42_the_trapdoor_opens_downward_and_skips_the_body() {
        // `WorldGen.cs:51982-52022` (styleX 0): the top row clears, the
        // bottom row becomes 387 with frameY = styleY*18; the four body
        // cells join the skip set; the PlaySound(8) cue queues.
        let mut w = world();
        closed_trapdoor(&mut w);
        let mut wiring = Wiring::new();
        // The trapdoor's SkipWire block is `Wiring.running`-gated
        // (`WorldGen.cs:51988`); set the flag the flood would (`:531`).
        wiring.running = true;
        wiring.hit_wire_single(&mut w, 11, 21); // a non-anchor cell
        assert!(!w.tile_active(10, 20) && !w.tile_active(11, 20), "top row cleared");
        for col in 0..2i32 {
            let t = w.tile(10 + col, 21).unwrap();
            assert_eq!(t.kind, 387);
            assert_eq!((t.frame_x, t.frame_y), ((col * 18) as i16, 0));
        }
        for cell in [(10, 20), (10, 21), (11, 20), (11, 21)] {
            assert!(wiring.skip.contains(&cell), "{cell:?} skipped");
        }
        assert_eq!(wiring.take_door_cues(), vec![(true, 10 * 16 + 16, 20 * 16 + 16)]);
    }

    #[test]
    fn c42_the_open_trapdoor_closes_upward_with_paint() {
        // `WorldGen.cs:52064-52124`: the open 2×1 (387) closes to the 2×2
        // (386) ABOVE it (playerAbove: true succeeds first); the paint
        // cache carries per column; frameX = col*18 + 36.
        let mut w = world();
        put(&mut w, 10, 20, 387, 0, 0);
        put(&mut w, 11, 20, 387, 18, 0);
        // The closed 386's `CheckTrapDoor` side anchors (styleX 1, row y).
        put(&mut w, 9, 20, 1, 0, 0);
        put(&mut w, 12, 20, 1, 0, 0);
        w.tile_mut(10, 20).unwrap().set_paint(3);
        w.tile_mut(11, 20).unwrap().set_paint(7);
        let mut wiring = Wiring::new();
        // `Wiring.running`-gated SkipWire (`WorldGen.cs:52086`); the flood
        // sets it (`Wiring.cs:531`).
        wiring.running = true;
        wiring.hit_wire_single(&mut w, 10, 20);
        // `:52108` — `y + num7 - (!playerAbove).ToInt()`: playerAbove=true
        // → the closed 2×2 occupies rows y..y+1 (the open row is its TOP).
        for col in 0..2i32 {
            for row in 0..2i32 {
                let t = w.tile(10 + col, 20 + row).unwrap();
                assert!(t.active() && t.kind == 386, "({col},{row}) closed");
                assert_eq!(t.frame_x, (col * 18 + 36) as i16);
                assert_eq!(t.frame_y, (row * 18) as i16);
                assert_eq!(t.paint(), if col == 0 { 3 } else { 7 });
            }
        }
        for cell in [(10, 20), (10, 21), (11, 20), (11, 21)] {
            assert!(wiring.skip.contains(&cell), "{cell:?} skipped");
        }
    }

    #[test]
    fn c42_the_trapdoor_close_sweeps_cut_tiles() {
        // `:52094-52101`: a cut tile in the destination row dies with a
        // full KillTile (drops collected) and the close proceeds.
        let mut w = world();
        put(&mut w, 10, 20, 387, 0, 0);
        put(&mut w, 11, 20, 387, 18, 0);
        // The closed 386's `CheckTrapDoor` side anchors (styleX 1, row y).
        put(&mut w, 9, 20, 1, 0, 0);
        put(&mut w, 12, 20, 1, 0, 0);
        // Kind 3 (grass) is a tileCut member (`Main.tileCut`).
        put(&mut w, 10, 21, 3, 0, 0);
        let mut wiring = Wiring::new();
        wiring.hit_wire_single(&mut w, 10, 20);
        assert!(w.tile(10, 20).is_some_and(|t| t.active() && t.kind == 386), "closed");
        // The swept cell dies, then the closed body OVERWRITES it (the
        // close writes rows y..y+1, `:52108`) — the sweep's observable is
        // that the close proceeded past a cut tile at all.
        assert!(w.tile(10, 21).is_some_and(|t| t.active() && t.kind == 386), "body row 1");
    }

    #[test]
    fn c42_the_tall_gate_opens_and_skips_the_column() {
        // `WorldGen.cs:52254-52307`: 388 → 389 down the 5-tall column, the
        // frames survive, the five cells join the skip set, the cue queues
        // at the anchor centre.
        let mut w = world();
        for (row, fy) in [(0i32, 0i16), (1, 20), (2, 38), (3, 56), (4, 74)] {
            put(&mut w, 10, 17 + row, 388, 0, fy);
        }
        // `CheckTallGate`'s top/bottom `SolidTile` anchors (`WorldGen.cs:52221`).
        put(&mut w, 10, 16, 1, 0, 0);
        put(&mut w, 10, 22, 1, 0, 0);
        let mut wiring = Wiring::new();
        // `Wiring.running`-gated SkipWire (`WorldGen.cs:52279`); the flood
        // sets it (`Wiring.cs:531`).
        wiring.running = true;
        wiring.hit_wire_single(&mut w, 10, 19); // a mid-column cell
        for (row, fy) in [(0i32, 0i16), (1, 20), (2, 38), (3, 56), (4, 74)] {
            let t = w.tile(10, 17 + row).unwrap();
            assert_eq!(t.kind, 389, "row {row} opened");
            assert_eq!(t.frame_y, fy, "row {row} frame kept");
            assert!(wiring.skip.contains(&(10, 17 + row)));
        }
        assert_eq!(wiring.take_door_cues(), vec![(true, 10 * 16 + 16, 17 * 16 + 16)]);
        // The open gate closes back (the wiring arm passes closing=true).
        let mut wiring2 = Wiring::new();
        wiring2.hit_wire_single(&mut w, 10, 17);
        for row in 0..5i32 {
            assert_eq!(w.tile(10, 17 + row).unwrap().kind, 388, "row {row} closed");
        }
    }

    #[test]
    fn c42_the_tall_gate_validation_kills_a_broken_column() {
        // `:52275-52278`: a missing cell fails the validator — the matching
        // cells die (drops collected), no kind swap, no cue.
        let mut w = world();
        for (row, fy) in [(0i32, 0i16), (1, 20), (2, 38), (3, 56)] {
            put(&mut w, 10, 17 + row, 388, 0, fy); // row 4 missing
        }
        let mut wiring = Wiring::new();
        wiring.hit_wire_single(&mut w, 10, 17);
        for row in 0..4i32 {
            assert!(!w.tile_active(10, 17 + row), "row {row} killed");
        }
        assert!(wiring.take_door_cues().is_empty());
        // 388 has no `check_object` arm — the kills produce no object-drop
        // records (the item drop rides the app's `registry::tile_drop`).
        let _ = wiring.take_actuation_drops();
}
}

#[cfg(test)]
mod w4_f11_witness_legs {
    //! W4-f11 §8.5 witness-only KEEPs (research/133 rows 5/6), re-shaped
    //! onto the c42 stamped-boxes gate + door_echoes tuple queue at the
    //! batch-H merge (the f11 CellBlocked/DoorToggle shapes dropped per
    //! §8.1). Ordinary `#[cfg(test)]` items — `cargo test` runs them.

    use super::*;
    use crate::tile::{Tile, FLAG_ACTIVE};

    fn world() -> World {
        World::new("t".into(), 64, 64)
    }

    fn put(w: &mut World, x: i32, y: i32, kind: u16, fx: i16, fy: i16) {
        let i = w.index(x, y);
        w.tiles[i] = Tile { kind, frame_x: fx, frame_y: fy, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
    }

    fn closed_door(w: &mut World) {
        for row in 0..3i32 {
            put(w, 10, 17 + row, 10, 0, (row * 18) as i16);
        }
    }
    /// Research/95 §8.1 (f11 §8.5 row 5, batch-H re-shape onto the c42
    /// stamped-boxes gate): the forced door-11 close runs THROUGH a full
    /// blocker — `CloseDoor(forced: true)` skips the occupancy gate
    /// (`Wiring.cs:1466`); the trapdoor/gate refusal legs are pinned by
    /// `w4_c42_final_seam_tests` (the dedupe). Runs under `cargo test`.
    #[test]
    fn w4_f11_the_forced_door_closes_through_a_full_blocker() {
        let mut w = world();
        closed_door(&mut w);
        let mut wiring = Wiring::new();
        wiring.seed_rand(7);
        wiring.hit_wire_single(&mut w, 10, 18); // open first (no boxes)
        let open_cell = (17..20)
            .flat_map(|y| [(10, y), (11, y), (9, y)])
            .find(|&(x, y)| w.tile(x, y).is_some_and(|t| t.active() && t.kind == 11))
            .expect("an open cell");
        // Block EVERYTHING (one world-covering box) — the forced close still runs.
        wiring.set_entity_boxes(vec![(0.0, 0.0, 1024.0, 1024.0)]);
        wiring.hit_wire_single(&mut w, open_cell.0, open_cell.1);
        assert!(
            w.tile(10, 17).is_some_and(|t| t.active() && t.kind == 10),
            "the forced close ran despite the blocker"
        );
    }

    /// Research/95 §8.2 (f11 §8.5 row 6, batch-H re-shape onto the c42
    /// `door_echoes` tuple queue): the tall-gate CLOSE direction (389 →
    /// action 5, unconditional — `Wiring.cs:1461` sits after the ignored
    /// `ShiftTallGate` result) + the refusal-queues-nothing leg (the
    /// trapdoor's stamped-box refusal produces NO echo). The open/close-1/
    /// open-0+lean legs are pinned by
    /// `c42_the_door_echo_queue_computes_the_send_data_19_fields` (the
    /// dedupe). Runs under `cargo test`.
    #[test]
    fn w4_f11_the_gate_close_echo_and_the_refusal_queue_nothing() {
        // The tall gate: open (388 → action 4) then close (389 → action 5),
        // both unconditional, direction 0 (the C# `number4` default).
        let mut w = world();
        let steps = [20, 18, 18, 18, 20];
        let mut fy = 0i16;
        for dy in 0..5i32 {
            put(&mut w, 10, 17 + dy, 388, 0, fy);
            fy += steps[dy as usize] as i16;
        }
        // `CheckTallGate`'s top/bottom `SolidTile` anchors (`WorldGen.cs:52221`):
        // the trailing `TileFrame` tears down an anchorless gate.
        put(&mut w, 10, 16, 1, 0, 0);
        put(&mut w, 10, 22, 1, 0, 0);
        let mut wiring = Wiring::new();
        wiring.hit_wire_single(&mut w, 10, 17);
        assert_eq!(wiring.take_door_echoes(), vec![(4, 10, 17, 0)]);
        wiring.hit_wire_single(&mut w, 10, 17);
        assert_eq!(wiring.take_door_echoes(), vec![(5, 10, 17, 0)]);
        // A refused trapdoor shift (boxes over both destination rows)
        // queues NOTHING.
        let mut w3 = world();
        for dx in 0..2i32 {
            for dy in 0..2i32 {
                put(&mut w3, 10 + dx, 18 + dy, 386, (dx * 18) as i16, (dy * 18) as i16);
            }
        }
        let mut wiring3 = Wiring::new();
        wiring3.set_entity_boxes(vec![(160.0, 288.0, 32.0, 32.0)]);
        wiring3.hit_wire_single(&mut w3, 10, 18);
        assert!(wiring3.take_door_echoes().is_empty(), "no echo on refusal");
    }
}

#[cfg(test)]
mod w4_f11_residual_tests {
    //! W4-f11 device residuals (fold-133, research/133 §1) — the Wiring.cs
    //! census beyond HitWireSingle: (1) the HitWire multi-tile entry
    //! semantics, (2) the CheckMech cooldown machinery, (3) the
    //! SkipWire/running lifecycle, (4) the mass-wire rectangle walk + pay.
    //! Adapted from f11 `ad80daaa` onto the union tree (the c42 fix-round
    //! arms kept — the 422 lamp witness flips a NON-actuated lamp, identical
    //! under the actuator guard). The witnesses run under `cargo test`.

    use super::*;
    use crate::smart_cursor::multi_tool_mode as m;
    use crate::tile::{FLAG_ACTIVE, FLAG_ACTUATOR, Tile};

    fn world() -> World {
        let mut w = World::new("t".into(), 64, 64);
        w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        w
    }

    fn put(w: &mut World, x: i32, y: i32, kind: u16, frame_x: i16, frame_y: i16) {
        let i = w.index(x, y);
        w.tiles[i] = Tile {
            kind,
            frame_x,
            frame_y,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
    }

    /// (3) `Wiring.ClearAll` (`Wiring.cs:125-143`, the `WorldGen.cs:6959`
    /// world-load reset): the mech queue and both pump queues empty.
    #[test]
    fn w4_f11_clear_all_empties_the_mech_and_pump_queues() {
        let mut wiring = Wiring::new();
        assert!(wiring.check_mech(10, 20, 60));
        assert!(wiring.check_mech(11, 20, 60));
        wiring.in_pumps.push((1, 1));
        wiring.out_pumps.push((2, 2));
        wiring.clear_all();
        assert!(wiring.mechs.is_empty(), "the mech queue emptied");
        assert!(wiring.in_pumps.is_empty() && wiring.out_pumps.is_empty());
        // A fresh CheckMech on the same tile succeeds again (the dedupe
        // scan sees an empty queue).
        assert!(wiring.check_mech(10, 20, 60));
    }

    /// (3) `LogicGatePass`'s tail clears the one-iteration teleport block
    /// (`Wiring.cs:714-717`): the plate poke arms it, the pass drops it —
    /// the flag never latches past the trip that set it.
    #[test]
    fn w4_f11_the_gate_pass_clears_the_teleport_block() {
        let mut w = world();
        put(&mut w, 10, 20, 428, 0, 0);
        let mut wiring = Wiring::new();
        wiring.press_plate(&mut w, 10, 20);
        assert!(
            !wiring.block_player_teleportation(),
            "the pass cleared the block the poke armed"
        );
        // An empty pass still clears a manually-armed flag (the sensor
        // path sets it around `hit_switch`).
        wiring.set_block_player_teleportation(true);
        wiring.logic_gate_pass(&mut w);
        assert!(!wiring.block_player_teleportation());
    }

    /// (2) `UpdateMech`'s out-of-world branch (`Wiring.cs:165-175`,
    /// research-23 D16): `_numMechs--` WITHOUT shifting — the LAST entry
    /// is dropped, the dead entry's slot survives until the tail drains.
    /// Two mechs, the FIRST out of world: the pop drops the second, the
    /// dead first entry is skipped by the descending loop.
    #[test]
    fn w4_f11_the_out_of_world_mech_drops_the_tail_not_the_dead_slot() {
        let mut w = world();
        let mut wiring = Wiring::new();
        // (0, 0) is outside the fluff-1 `InWorld(x, y, 1)` gate.
        assert!(wiring.check_mech(0, 0, 100));
        assert!(wiring.check_mech(10, 20, 100));
        wiring.update(&mut w);
        // The C# decrements the count to 1; the surviving slot is index 0
        // (the dead entry) — index 1 (the live one) was dropped by the
        // count decrement. The next update drains the dead slot too.
        assert_eq!(wiring.mechs.len(), 1, "the count decrement dropped the tail");
        wiring.update(&mut w);
        assert!(wiring.mechs.is_empty(), "the dead slot drained on the next tick");
    }

    /// (2) The fluff-1 gate (`Wiring.cs:165`): a mech on the world's edge
    /// column (x = width − 1) is out of world even though `in_bounds`
    /// passes — the port's old fluff-0 fold kept it alive.
    #[test]
    fn w4_f11_the_mech_gate_is_fluff_one() {
        let mut w = world();
        let mut wiring = Wiring::new();
        assert!(wiring.check_mech(w.width - 1, 20, 100));
        wiring.update(&mut w);
        assert!(wiring.mechs.is_empty(), "the edge column is out of world");
    }

    /// §3 KEEP-in-dup (research/133 §3 witness union, fold-133): the 130
    /// gate (`Wiring.cs:1426`) — a `PreventsActuationUnder` kind directly
    /// above refuses the swap (the chest 21 is in the set); an inactive
    /// above tile passes the disjunction (`!above.active()`). The c42
    /// combined pin (`c42_the_active_stone_block_swaps_and_wakes`) covers
    /// the same ground; this f11-named pin survives the dedupe per the 95
    /// §4 KEEP list (the CanKillTile gate pin).
    #[test]
    fn w4_f11_a_chest_above_refuses_the_130_swap() {
        let mut w = world();
        put(&mut w, 10, 20, 130, 0, 0);
        put(&mut w, 10, 19, 21, 0, 0);
        let mut wiring = Wiring::new();
        wiring.hit_wire_single(&mut w, 10, 20);
        assert_eq!(w.tile(10, 20).unwrap().kind, 130, "the swap refused");
        // An inactive above tile passes the disjunction (`!above.active()`).
        let i = w.index(10, 19);
        w.tiles[i].flags &= !FLAG_ACTIVE;
        wiring.hit_wire_single(&mut w, 10, 20);
        assert_eq!(
            w.tile(10, 20).unwrap().kind,
            131,
            "the inactive above passes"
        );
    }

    /// (1) The multi-tile seed set: a 2×2 device trip seeds every wired
    /// cell of its rect; each seed is SkipWire'd + counted 4 (`Wiring.cs:
    /// 840-847`), so the seeded device cells do NOT run their own
    /// HitWireSingle arm — only the line beyond the rect fires. A lamp at
    /// the end of a line off a 2×2 detonator trip flips exactly once.
    #[test]
    fn w4_f11_a_multi_tile_trip_seeds_every_wired_cell_of_the_rect() {
        let mut w = world();
        // The detonator (411) 2×2 at (10, 20); wire on all four cells.
        for x in 10..12 {
            for y in 20..22 {
                put(&mut w, x, y, 411, (x - 10) as i16 * 18, (y - 20) as i16 * 18);
                w.wires.set(x, y, WireColor::Red, true);
            }
        }
        // A wire line out to a lamp (422) at (15, 20).
        for x in 12..=15 {
            w.wires.set(x, 20, WireColor::Red, true);
        }
        put(&mut w, 15, 20, 422, 0, 0);
        let mut wiring = Wiring::new();
        wiring.trip_wire(&mut w, 10, 20, 2, 2);
        assert_eq!(w.tile(15, 20).unwrap().kind, 421, "the lamp flipped once");
        // The seeded detonator cells were SkipWire'd — their own 411 arm
        // (the ±36 frame shift) did NOT run (`:843` + `:855-858`).
        assert_eq!(w.tile_frame_x(10, 20), 0, "the seed cell stayed unshifted");
        assert_eq!(w.tile_frame_x(11, 21), 18, "the far seed cell too");
    }

    /// (4) `MassWireOperationStep`'s placement order + bill
    /// (`Wiring.cs:3412-3504`): Red → Green → Blue → Yellow → Actuator,
    /// one wire per missing channel, one actuator per missing bit; an
    /// existing channel costs nothing.
    #[test]
    fn w4_f11_the_mass_step_places_in_the_csharp_channel_order() {
        let mut w = world();
        put(&mut w, 10, 20, 1, 0, 0);
        let mut wires = 10;
        let mut actuators = 10;
        let mut cache = (0, 0);
        let ok = |_: &World, _: i32, _: i32| true;
        let mode = m::RED | m::GREEN | m::BLUE | m::YELLOW | m::ACTUATOR;
        let out = mass_wire_operation_step(
            &mut w, 10, 20, mode, &mut wires, &mut actuators, &ok, &mut cache,
        );
        assert_eq!(out, Some(true));
        assert_eq!(wires, 6, "four channels burned four wires");
        assert_eq!(actuators, 9, "the actuator burned one");
        for c in [WireColor::Red, WireColor::Green, WireColor::Blue, WireColor::Yellow] {
            assert!(w.wires.get(10, 20, c), "every channel placed");
        }
        assert!(w.tile(10, 20).unwrap().flags & FLAG_ACTUATOR != 0);
        // A second step on the fully-wired cell costs nothing.
        let out = mass_wire_operation_step(
            &mut w, 10, 20, mode, &mut wires, &mut actuators, &ok, &mut cache,
        );
        assert_eq!(out, Some(true));
        assert_eq!((wires, actuators), (6, 9), "no re-bill on existing bits");
        // A one-wire budget over Green|Blue pins the PAIR's order: Green is
        // placed first (`Wiring.cs:3439-3448`), then Blue's guard sees the
        // dry stock and halts (`:3449-3458`). A Green/Blue swap would place
        // Blue and leave Green bare.
        let mut w2 = world();
        put(&mut w2, 10, 20, 1, 0, 0);
        let mut wires2 = 1;
        let mut actuators2 = 10;
        let mut cache2 = (0, 0);
        let out = mass_wire_operation_step(
            &mut w2,
            10,
            20,
            m::GREEN | m::BLUE,
            &mut wires2,
            &mut actuators2,
            &ok,
            &mut cache2,
        );
        assert_eq!(out, Some(false), "the blue guard ran the stock dry");
        assert!(w2.wires.get(10, 20, WireColor::Green), "green placed before blue");
        assert!(!w2.wires.get(10, 20, WireColor::Blue), "blue halted on the dry stock");
        assert!(!w2.wires.get(10, 20, WireColor::Red), "red not selected");
    }

    /// (4) The dry-stock halt (`Wiring.cs:3439-3444`, the Green guard): a missing channel
    /// with zero wires returns `Some(false)` — the walk stops; the
    /// channels before it in the order already placed.
    #[test]
    fn w4_f11_the_mass_step_halts_on_a_dry_stock() {
        let mut w = world();
        put(&mut w, 10, 20, 1, 0, 0);
        let mut wires = 1;
        let mut actuators = 10;
        let mut cache = (0, 0);
        let ok = |_: &World, _: i32, _: i32| true;
        let mode = m::RED | m::GREEN;
        let out = mass_wire_operation_step(
            &mut w, 10, 20, mode, &mut wires, &mut actuators, &ok, &mut cache,
        );
        assert_eq!(out, Some(false), "the green channel ran the stock dry");
        assert!(w.wires.get(10, 20, WireColor::Red), "red placed first");
        assert!(!w.wires.get(10, 20, WireColor::Green), "green never placed");
        assert_eq!(wires, 0);
    }

    /// (4) The cut half (`Wiring.cs:3480-3502`): the Cutter bit removes the
    /// selected channels + actuator, never bills, and the kills accumulate
    /// into the drop cache (`Item.StartCachingType`/`DropCache`).
    #[test]
    fn w4_f11_the_mass_cut_half_caches_the_kills_and_never_bills() {
        let mut w = world();
        put(&mut w, 10, 20, 1, 0, 0);
        w.wires.set(10, 20, WireColor::Red, true);
        w.wires.set(10, 20, WireColor::Blue, true);
        let i = w.index(10, 20);
        w.tiles[i].flags |= FLAG_ACTUATOR;
        let mut wires = 0;
        let mut actuators = 0;
        let mut cache = (0, 0);
        let ok = |_: &World, _: i32, _: i32| true;
        let mode = m::CUTTER | m::RED | m::BLUE | m::ACTUATOR;
        let out = mass_wire_operation_step(
            &mut w, 10, 20, mode, &mut wires, &mut actuators, &ok, &mut cache,
        );
        assert_eq!(out, Some(true));
        assert!(!w.wires.get(10, 20, WireColor::Red));
        assert!(!w.wires.get(10, 20, WireColor::Blue));
        assert!(w.tile(10, 20).unwrap().flags & FLAG_ACTUATOR == 0);
        assert_eq!(cache, (2, 1), "two wires + one actuator cached");
        assert_eq!((wires, actuators), (0, 0), "the cut never bills");
    }

    /// (4) `MassWireOperationInner`'s L-walk (`Wiring.cs:3318-3410`): dir
    /// true walks the ps column then the pe row, the endpoint runs once
    /// more, the ps corner is never re-walked. A 3×3 rect from (10, 20) to
    /// (12, 22) places 5 cells (the L), not 9.
    #[test]
    fn w4_f11_the_mass_inner_walks_the_l_not_the_filled_rect() {
        let mut w = world();
        for x in 10..=12 {
            for y in 20..=22 {
                put(&mut w, x, y, 1, 0, 0);
            }
        }
        let mut wires = 100;
        let mut actuators = 0;
        let mut cache = (0, 0);
        let ok = |_: &World, _: i32, _: i32| true;
        mass_wire_operation_inner(
            &mut w,
            (10, 20),
            (12, 22),
            true,
            m::RED,
            &mut wires,
            &mut actuators,
            &ok,
            &mut cache,
        );
        // The L: column leg (10,20), (10,21); row leg (10,22) [the bend],
        // (11,22); endpoint (12,22) [fresh — the row leg stops at i != pe.X,
        // so the endpoint step first touches it]. Five unique cells.
        assert_eq!(wires, 95, "five unique cells burned five wires");
        assert!(w.wires.get(10, 20, WireColor::Red));
        assert!(w.wires.get(10, 21, WireColor::Red));
        assert!(w.wires.get(10, 22, WireColor::Red), "the bend cell");
        assert!(w.wires.get(11, 22, WireColor::Red));
        assert!(w.wires.get(12, 22, WireColor::Red), "the endpoint");
        // The interior and the off-L cells stay bare.
        assert!(!w.wires.get(11, 21, WireColor::Red));
        assert!(!w.wires.get(12, 20, WireColor::Red));
        assert!(!w.wires.get(11, 20, WireColor::Red));
    }

    /// (4) The single-cell click (`ps == pe`, the Multicolor Wrench): both
    /// legs are zero-length, the endpoint step runs once.
    #[test]
    fn w4_f11_the_mass_single_cell_click_places_once() {
        let mut w = world();
        put(&mut w, 10, 20, 1, 0, 0);
        let mut wires = 5;
        let mut actuators = 0;
        let mut cache = (0, 0);
        let ok = |_: &World, _: i32, _: i32| true;
        mass_wire_operation_inner(
            &mut w,
            (10, 20),
            (10, 20),
            false,
            m::RED,
            &mut wires,
            &mut actuators,
            &ok,
            &mut cache,
        );
        assert_eq!(wires, 4, "one cell, one wire");
        assert!(w.wires.get(10, 20, WireColor::Red));
    }

    /// (4) The `CanDoWireStuffHere` refusal (`Wiring.cs:3423-3425`): a
    /// refused cell returns `None` — the walk skips it without billing or
    /// halting. The wall-350 gate is the caller's predicate.
    #[test]
    fn w4_f11_the_mass_step_skips_a_refused_cell() {
        let mut w = world();
        put(&mut w, 10, 20, 1, 0, 0);
        let mut wires = 5;
        let mut actuators = 0;
        let mut cache = (0, 0);
        let refuse = |_: &World, _: i32, _: i32| false;
        let out = mass_wire_operation_step(
            &mut w, 10, 20, m::RED, &mut wires, &mut actuators, &refuse, &mut cache,
        );
        assert_eq!(out, None);
        assert_eq!(wires, 5, "the refusal billed nothing");
        assert!(!w.wires.get(10, 20, WireColor::Red));
    }
}

#[cfg(test)]
mod w4_c42_final_seam_tests {
    //! W4-c42 FINAL — the research/95 §8 seam closures: §8.1 the entity
    //! boxes gate the wired trapdoor/tall-gate shifts, §8.2 the SendData(19)
    //! echo queue computes the subtype/direction verbatim, §8.9 the
    //! IsHopperInRangeOf port. These pins run under `cargo test`.

    use super::*;
    use crate::tile::{FLAG_ACTIVE, Tile};

    fn world() -> World {
        World::new("t".into(), 64, 64)
    }

    fn put(w: &mut World, x: i32, y: i32, kind: u16, fx: i16, fy: i16) {
        let i = w.index(x, y);
        w.tiles[i] = Tile { kind, frame_x: fx, frame_y: fy, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
    }

    /// §8.1 — a player box over the trapdoor's destination row refuses the
    /// open (`WorldGen.cs:51995` — `Collision.EmptyTile(x, y+1)`): BOTH
    /// attempts refuse (the second call re-decodes the same styleX-0
    /// variant), the body stays closed. The refusal returns BEFORE any
    /// sound (`:51995` precedes the `:51999` PlaySound) — no cues queue
    /// (the double-thud shape is the FALL-THROUGH path, not this one).
    /// The box (160, 336, 16, 16) is exactly cell (10, 21) — the styleX-0
    /// destination row; a box one row lower (22) must NOT refuse.
    #[test]
    fn c42_the_stamped_player_box_refuses_the_wired_trapdoor_open() {
        let mut w = world();
        for col in 0..2i32 {
            for row in 0..2i32 {
                put(&mut w, 10 + col, 20 + row, 386, (col * 18) as i16, (row * 18) as i16);
            }
        }
        // The opened 387's `CheckTrapDoor` side anchors (`WorldGen.cs:52144`):
        // the trailing `TileFrame` tears an anchorless trapdoor down.
        put(&mut w, 9, 21, 1, 0, 0);
        put(&mut w, 12, 21, 1, 0, 0);
        let mut wiring = Wiring::new();
        // A box over EXACTLY the destination cell (10, 21). The C# gate
        // reads only `x`/`x + 1` at `y + 1` (`WorldGen.cs:51995`).
        wiring.set_entity_boxes(vec![(160.0, 336.0, 16.0, 16.0)]);
        wiring.hit_wire_single(&mut w, 10, 20);
        assert!(w.tile(10, 20).is_some_and(|t| t.active() && t.kind == 386), "still closed");
        // No cue: the entity gate precedes every PlaySound site.
        assert!(wiring.take_door_cues().is_empty());
        // No echo on the both-fail path (`num66 == 0`, `:1448`).
        assert!(wiring.take_door_echoes().is_empty());
        // Negative control: a box over row 22 (y + 2) is OUTSIDE the scanned
        // destination row, so the open must run.
        let mut w2 = world();
        for col in 0..2i32 {
            for row in 0..2i32 {
                put(&mut w2, 10 + col, 20 + row, 386, (col * 18) as i16, (row * 18) as i16);
            }
        }
        put(&mut w2, 9, 21, 1, 0, 0);
        put(&mut w2, 12, 21, 1, 0, 0);
        let mut wiring2 = Wiring::new();
        wiring2.set_entity_boxes(vec![(160.0, 352.0, 16.0, 16.0)]);
        wiring2.hit_wire_single(&mut w2, 10, 20);
        assert_eq!(w2.tile(10, 21).unwrap().kind, 387, "row y+2 must not gate");
        assert_eq!(wiring2.take_door_cues(), vec![(true, 10 * 16 + 16, 20 * 16 + 16)]);
        // Clear the boxes: the same trip opens (the gate was the refusal).
        wiring.set_entity_boxes(Vec::new());
        wiring.hit_wire_single(&mut w, 10, 20);
        assert_eq!(w.tile(10, 21).unwrap().kind, 387, "the open ran");
    }

    /// §8.1 — the tall gate's occupancy gate (`WorldGen.cs:52286-52292`):
    /// a box over any cell of the DECODED 5-row column refuses the shift;
    /// the C# still queues the UNCONDITIONAL `19` echo (`Wiring.cs:1461`).
    /// The fixture's clicked row 16 decodes to the anchor row 14, so rows
    /// 14..18 are the scanned set — a box on row 13 or 19 must not refuse.
    #[test]
    fn c42_the_stamped_box_refuses_the_wired_tall_gate_but_the_echo_queues() {
        let gate = |w: &mut World| {
            for (k, y) in (14..=18).enumerate() {
                put(w, 10, y, 388, 0, [0i16, 20, 38, 56, 74][k]);
            }
            // `CheckTallGate`'s top/bottom `SolidTile` anchors (`WorldGen.cs:52221`):
            // the trailing `TileFrame` tears down an anchorless gate.
            put(w, 10, 13, 1, 0, 0);
            put(w, 10, 19, 1, 0, 0);
        };
        // A box over EXACTLY the gate's LAST scanned row (18, y 288..304);
        // the pixel box is one cell, so only the decoded row set can hit it.
        let mut w = world();
        gate(&mut w);
        let mut wiring = Wiring::new();
        wiring.set_entity_boxes(vec![(160.0, 288.0, 16.0, 16.0)]);
        wiring.hit_wire_single(&mut w, 10, 16);
        assert_eq!(w.tile(10, 16).unwrap().kind, 388, "the shift refused");
        assert!(wiring.take_door_cues().is_empty(), "no cue before the gate passes");
        // `4 + flag4` = 4 (the original kind was the CLOSED gate 388).
        assert_eq!(wiring.take_door_echoes(), vec![(4, 10, 16, 0)]);
        // A box over the decoded TOP row (14) also refuses: the anchor is
        // the snapped row 14, not the clicked row 16.
        let mut w2 = world();
        gate(&mut w2);
        let mut wiring2 = Wiring::new();
        wiring2.set_entity_boxes(vec![(160.0, 224.0, 16.0, 16.0)]);
        wiring2.hit_wire_single(&mut w2, 10, 16);
        assert_eq!(w2.tile(10, 16).unwrap().kind, 388, "the top row is scanned");
        assert_eq!(wiring2.take_door_echoes(), vec![(4, 10, 16, 0)]);
        // Negative controls: rows 13 and 19 lie outside 14..18, so the
        // shift runs and the gate opens (389).
        for (top, row) in [(208.0, 13), (304.0, 19)] {
            let mut w3 = world();
            gate(&mut w3);
            let mut wiring3 = Wiring::new();
            wiring3.set_entity_boxes(vec![(160.0, top, 16.0, 16.0)]);
            wiring3.hit_wire_single(&mut w3, 10, 16);
            assert_eq!(
                w3.tile(10, 16).unwrap().kind, 389,
                "row {row} is outside the decoded set"
            );
            assert_eq!(wiring3.take_door_echoes(), vec![(4, 10, 16, 0)]);
        }
    }

    /// §8.2 — the door echoes: the forced close queues `(1, i, j, 0)`
    /// (`:1468`); the open queues `(0, i, j, dir)` with the direction of
    /// the attempt that SUCCEEDED (`:1483`/`:1488`); the trapdoor success
    /// queues `(3 - value, i, j, num66)` (`:1453`).
    #[test]
    fn c42_the_door_echo_queue_computes_the_send_data_19_fields() {
        // The open pair closes: echo (1, hit, 0).
        let mut w = world();
        for row in 0..3i32 {
            put(&mut w, 10, 17 + row, 11, 0, (row * 18) as i16);
            put(&mut w, 11, 17 + row, 11, 18, (row * 18) as i16);
        }
        let mut wiring = Wiring::new();
        wiring.hit_wire_single(&mut w, 11, 18);
        assert_eq!(wiring.take_door_echoes(), vec![(1, 11, 18, 0)]);
        // The closed door opens: echo (0, hit, ±1) — the direction matches
        // the lean column (right lean = +1 opens into x+1, left = −1).
        let mut w = world();
        for row in 0..3i32 {
            put(&mut w, 10, 17 + row, 10, 0, (row * 18) as i16);
        }
        let mut wiring = Wiring::new();
        wiring.seed_rand(42);
        wiring.hit_wire_single(&mut w, 10, 18);
        let echoes = wiring.take_door_echoes();
        assert_eq!(echoes.len(), 1);
        let (number, x, y, dir) = echoes[0];
        assert_eq!((number, x, y), (0, 10, 18));
        let right = w.tile(11, 17).is_some_and(|t| t.active() && t.kind == 11);
        assert_eq!(dir, if right { 1 } else { -1 }, "the echo carries the open direction");
        // The closed trapdoor (386) opens ABOVE-first: value = 0, num66 =
        // +1 → echo (3, hit, +1).
        let mut w = world();
        for col in 0..2i32 {
            for row in 0..2i32 {
                put(&mut w, 10 + col, 20 + row, 386, (col * 18) as i16, (row * 18) as i16);
            }
        }
        // The opened 387's `CheckTrapDoor` side anchors (`WorldGen.cs:52144`):
        // the trailing `TileFrame` tears an anchorless trapdoor down.
        put(&mut w, 9, 21, 1, 0, 0);
        put(&mut w, 12, 21, 1, 0, 0);
        let mut wiring = Wiring::new();
        wiring.hit_wire_single(&mut w, 10, 20);
        assert_eq!(wiring.take_door_echoes(), vec![(3, 10, 20, 1)]);
        // The OPEN trapdoor (387) closes: value = 1 → number 2; the
        // above-close succeeds → num66 = +1.
        let mut wiring2 = Wiring::new();
        wiring2.hit_wire_single(&mut w, 10, 21);
        assert_eq!(wiring2.take_door_echoes(), vec![(2, 10, 21, 1)]);
    }

    /// §8.9 — `IsHopperInRangeOf` (`Wiring.cs:2690-2716`): the 96-px
    /// inflated hitbox scans for an ACTIVE WIRED chest; the banned set
    /// refuses before any scan; an unwired chest never counts.
    #[test]
    fn c42_is_hopper_in_range_of_scans_the_inflated_box_for_wired_chests() {
        let mut w = world();
        // A wired chest at (20, 20); the drop at (14*16, 20*16) = (224,
        // 320): the inflated box x 128..334 → tiles 8..20 — the chest's
        // column 20 is the box's LAST column (inclusive `<=`, `:2700`).
        put(&mut w, 20, 20, 21, 0, 0);
        w.wires.set(20, 20, WireColor::Blue, true);
        assert!(is_hopper_in_range_of(&mut w, 7, 224.0, 320.0, 14.0, 14.0));
        // One tile further left: x 208 → box 112..318 → tiles 7..19 — the
        // chest at 20 is OUT (the strict scan window).
        assert!(!is_hopper_in_range_of(&mut w, 7, 208.0, 320.0, 14.0, 14.0));
        // The wire is required (`tile.anyWire()`, `:2708`).
        w.wires.set(20, 20, WireColor::Blue, false);
        assert!(!is_hopper_in_range_of(&mut w, 7, 224.0, 320.0, 14.0, 14.0));
        w.wires.set(20, 20, WireColor::Blue, true);
        // The banned set refuses FIRST (a heart 58 never scans).
        assert!(!is_hopper_in_range_of(&mut w, 58, 224.0, 320.0, 14.0, 14.0));
        // An INACTIVE chest never counts (`:2705`).
        let i = w.index(20, 20);
        w.tiles[i].flags &= !FLAG_ACTIVE;
        assert!(!is_hopper_in_range_of(&mut w, 7, 224.0, 320.0, 14.0, 14.0));
    }
}

#[cfg(test)]
mod c29477_net_mode_guard_tests {
    //! c29477/c29478-c29490: the `Main.netMode` mirror guards and the
    //! `SendTileSquare` / `SendData(59)` echoes (`Wiring.cs:67,77-88,217,244,
    //! 301,360,527`; `PressurePlateHelper.cs:21,158-163`).

    use super::*;
    use crate::tile::{FLAG_ACTIVE, Tile};

    fn world() -> World {
        World::new("t".into(), 64, 64)
    }

    fn put(w: &mut World, x: i32, y: i32, kind: u16, fx: i16, fy: i16) {
        let i = w.index(x, y);
        w.tiles[i] = Tile { kind, frame_x: fx, frame_y: fy, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
    }

    #[test]
    fn c29477_net_client_skips_trip_mech_wakeup_and_poke() {
        let mut w = world();
        let mut wiring = Wiring::new();
        assert_eq!(wiring.current_user, 255, "C# CurrentUser default is 255");
        wiring.set_net_mode(1); // net client

        // `Wiring.cs:527`: TripWire returns immediately on a client.
        put(&mut w, 10, 10, 144, 0, 0);
        wiring.hit_switch(&mut w, 10, 10);
        assert_eq!(w.tile_frame_y(10, 10), 18, "the frame write still runs");
        assert!(wiring.mechs.is_empty(), "netMode != 1 gates CheckMech(18000)");
        wiring.trip_wire(&mut w, 10, 10, 1, 1);
        assert!(!wiring.running, "TripWire is a no-op on a client");

        // `PressurePlateHelper.cs:21`: the client leaves the wake-up armed.
        wiring.seed_rand(1);
        w.pressure_plates
            .push(crate::wld::sections::WldPressurePlate { x: 11, y: 10 });
        put(&mut w, 11, 10, 135, 0, 0);
        wiring.pressure_plate_wakeup(&mut w);
        assert!(wiring.needs_first_update, "client keeps NeedsFirstUpdate");
        assert_eq!(w.pressure_plates.len(), 1, "client keeps the pressed store");
        assert!(wiring.take_hit_switch_echoes().is_empty());

        // The host (netMode 2) pokes, clears and queues the 59 echo.
        let mut host = Wiring::new();
        host.set_net_mode(2);
        host.seed_rand(1);
        host.pressure_plate_wakeup(&mut w);
        assert!(!host.needs_first_update);
        assert!(w.pressure_plates.is_empty());
        assert_eq!(host.take_hit_switch_echoes(), vec![(11, 10)]);
    }

    #[test]
    fn c29481_update_queues_tile_square_echoes_on_host() {
        let mut w = world();
        let mut wiring = Wiring::new();
        wiring.set_net_mode(2);
        // Tile-144 expiry: frameY reset + 1x1 echo (`Wiring.cs:214-218`).
        put(&mut w, 10, 10, 144, 0, 0);
        assert!(wiring.check_mech(10, 10, 1));
        wiring.update(&mut w);
        assert_eq!(w.tile_frame_y(10, 10), 0);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(10, 10, 1, 1)]);
        // Tile-411 flip: 2x2 frameX shift + 2x2 echo (`Wiring.cs:219-244`).
        for dx in 0..2 {
            for dy in 0..2 {
                put(&mut w, 20 + dx, 20 + dy, 411, 0, 0);
            }
        }
        assert!(wiring.check_mech(20, 20, 1));
        wiring.update(&mut w);
        assert_eq!(w.tile_frame_x(20, 20), 36);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(20, 20, 2, 2)]);
    }

    #[test]
    fn c29513_net_client_skips_poke_mine_and_geyser() {
        // `Wiring.cs:382` (PokeLogicGate), `:3159` (ExplodeMine),
        // `:3169-3172` (GeyserTrap): a net client returns before the body.
        let mut w = world();
        let mut wiring = Wiring::new();
        wiring.set_net_mode(1);
        wiring.poke_logic_gate(&mut w, 10, 10);
        assert!(wiring.lamps_to_check.is_empty(), "client PokeLogicGate is a no-op");
        put(&mut w, 10, 10, 210, 0, 0);
        wiring.explode_mine(&mut w, 10, 10);
        assert!(
            w.tile(10, 10).is_some_and(|t| t.active() && t.kind == 210),
            "client ExplodeMine is a no-op"
        );
        assert!(wiring.take_device_shots().is_empty());
        put(&mut w, 12, 10, 443, 0, 0);
        wiring.geyser_trap(&mut w, 12, 10);
        assert!(wiring.take_device_shots().is_empty(), "client GeyserTrap is a no-op");
        assert!(wiring.mechs.is_empty());
        // The host arms still fire.
        let mut host = Wiring::new();
        host.set_net_mode(2);
        host.explode_mine(&mut w, 10, 10);
        assert_eq!(host.take_device_shots().len(), 1, "host ExplodeMine fires 164");
        host.geyser_trap(&mut w, 12, 10);
        assert_eq!(host.take_device_shots().len(), 1, "host GeyserTrap fires 654");
        assert!(
            host.mechs.iter().any(|m| m.x == 12 && m.y == 10),
            "host GeyserTrap arms CheckMech(200)"
        );
    }

    #[test]
    fn c27102_deferred_requests_carry_one_monotonic_emission_sequence() {
        // c27094/c27102: every deferred wiring request is stamped with the
        // next emission sequence at push time, so the app can merge the six
        // buckets (drops, traps, device shots, switch flips, hoppers,
        // extractinators) into ONE wire-hit order. The `_seq` drains expose
        // the tag; the legacy drains still return the plain payloads.
        let mut w = Wiring::new();
        w.push_actuation_drops(Vec::new());
        let s_hopper = w.next_emit_seq();
        w.hopper_requests.push((s_hopper, 1, 2, 21));
        w.push_trap(TrapRequest::Shot {
            x: 8.0,
            y: 8.0,
            vx: 1.0,
            vy: 0.0,
            kind: 98,
            damage: 20,
        });
        w.push_device_shot(DeviceShot {
            kind: 108,
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            damage: 500,
            knock_back: 10.0,
            ai0: 0.0,
            ai1: 0.0,
            deferred_roll: false,
        });
        let s_flip = w.next_emit_seq();
        w.switch_track_flips.push((s_flip, 3, 4));
        let s_extract = w.next_emit_seq();
        w.extractinator_requests.push((s_extract, 5, 6, 642));
        let traps = w.take_trap_requests_seq();
        let shots = w.take_device_shots_seq();
        let flips = w.take_switch_track_flips_seq();
        let hoppers = w.take_hopper_requests_seq();
        let extracts = w.take_extractinator_requests_seq();
        assert_eq!(hoppers, vec![(s_hopper, 1, 2, 21)]);
        assert_eq!(traps.len(), 1);
        assert!(traps[0].0 > s_hopper);
        assert_eq!(shots.len(), 1);
        assert!(shots[0].0 > traps[0].0);
        assert!(shots[0].0 < s_flip);
        assert_eq!(flips, vec![(s_flip, 3, 4)]);
        assert_eq!(extracts, vec![(s_extract, 5, 6, 642)]);
        // The legacy drains consume the same buckets unchanged.
        assert!(w.take_trap_requests().is_empty());
        assert!(w.take_device_shots().is_empty());
        assert!(w.take_hopper_requests().is_empty());
        assert!(w.take_extractinator_requests().is_empty());
        assert!(w.take_switch_track_flips().is_empty());
    }

    #[test]
    fn a05_0105_hit_wire_single_queues_tile_square_echoes_on_host() {
        // A05-0105: every C# `NetMessage.SendTileSquare(-1, ...)` of
        // HitWireSingle / Toggle* / DeActive / ReActive / CheckLogicGate /
        // the WorldGen switches now queues a `tile_square_echoes` entry on a
        // non-SP mirror, with the C# rect (centered-size overloads resolved,
        // `NetMessage.cs:2781-2785`).
        let mut w = world();
        let mut wiring = Wiring::new();
        wiring.set_net_mode(2);
        wiring.seed_rand(1);
        // 144 timer (`Wiring.cs:1015`), 421/422 wire lamps (`:1022`/`:1030`).
        put(&mut w, 10, 10, 144, 0, 0);
        wiring.hit_wire_single(&mut w, 10, 10);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(10, 10, 1, 1)], "144");
        put(&mut w, 10, 10, 421, 0, 0);
        wiring.hit_wire_single(&mut w, 10, 10);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(10, 10, 1, 1)], "421");
        put(&mut w, 10, 10, 422, 0, 0);
        wiring.hit_wire_single(&mut w, 10, 10);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(10, 10, 1, 1)], "422");
        // 419 logic lamp (`:1067`), 255..268 type pair (`:1047`).
        put(&mut w, 10, 10, 419, 0, 0);
        wiring.hit_wire_single(&mut w, 10, 10);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(10, 10, 1, 1)], "419");
        put(&mut w, 10, 10, 255, 0, 0);
        wiring.hit_wire_single(&mut w, 10, 10);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(10, 10, 1, 1)], "255");
        // 130/131 stone blocks (`:1432`/`:1440`).
        put(&mut w, 10, 10, 130, 0, 0);
        wiring.hit_wire_single(&mut w, 10, 10);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(10, 10, 1, 1)], "130");
        put(&mut w, 10, 10, 131, 0, 0);
        wiring.hit_wire_single(&mut w, 10, 10);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(10, 10, 1, 1)], "131");
        // 406/452 3x3 frame shifts (`:1090`/`:1112`, centered size 3),
        // 411 2x2 (`:1134`), 244 3x2 (`:1653`), 565 2x2 (`:1681`).
        put(&mut w, 20, 20, 406, 0, 0);
        wiring.hit_wire_single(&mut w, 20, 20);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(20, 20, 3, 3)], "406");
        put(&mut w, 20, 20, 452, 0, 0);
        wiring.hit_wire_single(&mut w, 20, 20);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(20, 20, 3, 3)], "452");
        put(&mut w, 20, 20, 411, 0, 0);
        wiring.hit_wire_single(&mut w, 20, 20);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(20, 20, 2, 2)], "411");
        put(&mut w, 20, 20, 244, 0, 0);
        wiring.hit_wire_single(&mut w, 20, 20);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(20, 20, 3, 2)], "244");
        put(&mut w, 20, 20, 565, 0, 0);
        wiring.hit_wire_single(&mut w, 20, 20);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(20, 20, 2, 2)], "565");
        // 429 wire bulb (`:1622`), 546/557 grates (`:2623`/`:2628`).
        put(&mut w, 20, 20, 429, 0, 0);
        wiring.current_color = 1;
        wiring.hit_wire_single(&mut w, 20, 20);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(20, 20, 1, 1)], "429");
        put(&mut w, 20, 20, 546, 0, 0);
        wiring.hit_wire_single(&mut w, 20, 20);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(20, 20, 1, 1)], "546");
        put(&mut w, 20, 20, 557, 0, 0);
        wiring.hit_wire_single(&mut w, 20, 20);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(20, 20, 1, 1)], "557");
        // 593 1x1 / 594 2x2 volcano traps (`:1704`/`:1738`).
        put(&mut w, 20, 20, 593, 0, 0);
        wiring.hit_wire_single(&mut w, 20, 20);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(20, 20, 1, 1)], "593");
        for dx in 0..2 {
            for dy in 0..2 {
                put(&mut w, 20 + dx, 20 + dy, 594, (dx * 18) as i16, (dy * 18) as i16);
            }
        }
        wiring.hit_wire_single(&mut w, 20, 20);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(20, 20, 2, 2)], "594");
        // 349 mushroom statue flip (`:2581`).
        put(&mut w, 20, 20, 349, 0, 0);
        wiring.hit_wire_single(&mut w, 20, 20);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(20, 20, 2, 3)], "349");
        // 506 weighted pressure plate (`:2616`) — 2x3 active same-kind body.
        for dx in 0..2 {
            for dy in 0..3 {
                put(&mut w, 30 + dx, 20 + dy, 506, (dx * 18) as i16, (dy * 18) as i16);
            }
        }
        wiring.hit_wire_single(&mut w, 30, 20);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(30, 20, 2, 3)], "506");
        // 209 cannon / 212 snowball cannon frame shifts (`:1295`/`:1389`).
        put(&mut w, 10, 30, 209, 0, 0);
        wiring.hit_wire_single(&mut w, 10, 30);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(10, 30, 4, 3)], "209");
        put(&mut w, 10, 30, 212, 36, 0);
        wiring.hit_wire_single(&mut w, 10, 30);
        // frameX 36 -> num51 = 36 % 54 / 18 = 2, so num53 = 10 - 2 = 8
        // (`Wiring.cs:1347-1354`, `:1389`).
        assert_eq!(wiring.take_tile_square_echoes(), vec![(8, 30, 3, 3)], "212");
        // 356 dial (`:1154`): the echo runs even when the dial is refused.
        put(&mut w, 10, 30, 356, 0, 0);
        w.fast_forward_to_dawn = true;
        wiring.hit_wire_single(&mut w, 10, 30);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(10, 30, 2, 2)], "356");
        // 141/210 explosives (`:2111`/`:3162`), 216 rocket (`WorldGen.cs:62778`).
        put(&mut w, 10, 30, 141, 0, 0);
        wiring.hit_wire_single(&mut w, 10, 30);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(10, 30, 1, 1)], "141");
        put(&mut w, 10, 30, 210, 0, 0);
        wiring.hit_wire_single(&mut w, 10, 30);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(10, 30, 1, 1)], "210");
        put(&mut w, 10, 30, 216, 0, 0);
        wiring.hit_wire_single(&mut w, 10, 30);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(10, 30, 1, 2)], "216");
        // Toggle* family (`:2896`-`:3154`): 33 candle is the centered-size-3
        // overload -> (x - 1, y - 1, 3, 3).
        put(&mut w, 10, 40, 33, 0, 0);
        wiring.hit_wire_single(&mut w, 10, 40);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(9, 39, 3, 3)], "33");
        for dx in 0..3 {
            for dy in 0..3 {
                put(&mut w, 20 + dx, 40 + dy, 34, (dx * 18) as i16, (dy * 18) as i16);
            }
        }
        wiring.hit_wire_single(&mut w, 20, 40);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(20, 40, 3, 3)], "34");
        for k in 0..3 {
            put(&mut w, 30, 40 + k, 93, 0, (k * 18) as i16);
        }
        wiring.hit_wire_single(&mut w, 30, 40);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(30, 40, 1, 3)], "93");
        for k in 0..6 {
            put(&mut w, 40, 40 + k, 92, 0, (k * 18) as i16);
        }
        wiring.hit_wire_single(&mut w, 40, 40);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(40, 40, 1, 6)], "92");
        for k in 0..2 {
            put(&mut w, 50, 40 + k, 42, 0, (k * 18) as i16);
        }
        wiring.hit_wire_single(&mut w, 50, 40);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(50, 40, 1, 2)], "42");
        for dx in 0..2 {
            for dy in 0..2 {
                put(&mut w, 10 + dx, 50 + dy, 95, (dx * 18) as i16, (dy * 18) as i16);
            }
        }
        wiring.hit_wire_single(&mut w, 10, 50);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(10, 50, 2, 2)], "95");
        put(&mut w, 20, 50, 149, 0, 0);
        wiring.hit_wire_single(&mut w, 20, 50);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(20, 50, 1, 1)], "149");
        for dx in 0..3 {
            for dy in 0..2 {
                put(&mut w, 30 + dx, 50 + dy, 405, (dx * 18) as i16, (dy * 18) as i16);
            }
        }
        wiring.hit_wire_single(&mut w, 30, 50);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(30, 50, 3, 2)], "405");
        for dx in 0..3 {
            for dy in 0..2 {
                put(&mut w, 40 + dx, 50 + dy, 215, (dx * 18) as i16, (dy * 18) as i16);
            }
        }
        wiring.hit_wire_single(&mut w, 40, 50);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(40, 50, 3, 2)], "215");
        // SwitchMB (`WorldGen.cs:51527`), SwitchMonolith (`:51675`),
        // SwitchFountain (`:51725`).
        for dx in 0..2 {
            for dy in 0..2 {
                put(&mut w, 10 + dx, 20 + dy, 35, 0, 0);
            }
        }
        wiring.hit_wire_single(&mut w, 10, 20);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(10, 20, 2, 2)], "35");
        for dx in 0..2 {
            for dy in 0..3 {
                put(&mut w, 20 + dx, 20 + dy, 480, 0, 0);
            }
        }
        wiring.hit_wire_single(&mut w, 20, 20);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(20, 20, 2, 3)], "480");
        for dx in 0..2 {
            for dy in 0..4 {
                put(&mut w, 40 + dx, 20 + dy, 207, 0, 0);
            }
        }
        wiring.hit_wire_single(&mut w, 40, 20);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(40, 20, 2, 4)], "207");
        // DeActive / ReActive (`:3303`/`:3314`).
        put(&mut w, 10, 10, 1, 0, 0);
        wiring.de_active(&mut w, 10, 10);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(10, 10, 1, 1)], "DeActive");
        wiring.re_active(&mut w, 10, 10);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(10, 10, 1, 1)], "ReActive");
        // CheckLogicGate (`:803`): the lamp stack above the AND gate is on,
        // the gate is off -> it flips and queues the 1x1 echo.
        put(&mut w, 10, 12, 419, 18, 0);
        put(&mut w, 10, 13, 420, 0, 0);
        wiring.check_logic_gate(&mut w, 10, 12);
        assert_eq!(wiring.take_tile_square_echoes(), vec![(10, 13, 1, 1)], "logic gate");
    }

    #[test]
    fn a05_0105_single_player_queues_no_tile_square_echoes() {
        // `Main.netMode == 0`: `SendTileSquare` is a no-op, so the core queues
        // no echoes even for the newly wired branches.
        let mut w = world();
        let mut sp = Wiring::new();
        sp.seed_rand(1);
        put(&mut w, 10, 10, 419, 0, 0);
        sp.hit_wire_single(&mut w, 10, 10);
        put(&mut w, 10, 12, 33, 0, 0);
        sp.hit_wire_single(&mut w, 10, 12);
        put(&mut w, 20, 20, 593, 0, 0);
        sp.hit_wire_single(&mut w, 20, 20);
        assert!(sp.take_tile_square_echoes().is_empty());
    }
}
