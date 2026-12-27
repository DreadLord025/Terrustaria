//! Tile edits shared by the player, wire tools and (later) NPCs.
//!
//! A local re-frame is enough after a single block change: only the edited tile and its
//! neighbours (up to two cells for the merge rules) can change frames or wall cells.

use crate::framing;
use crate::tile::Tile;
use crate::unified_random::UnifiedRandom;
use crate::world::World;

mod place;
pub use place::{
    place_alch, place_chest, place_item_tile, place_item_tile_kills,
    place_item_tile_kills_with_rng, place_item_tile_kills_with_rng_players,
    place_item_tile_kills_with_rng_players_forced,
    place_item_tile_kills_with_rng_players_full, place_item_tile_kills_with_rng_players_full_tracked,
    place_legacy_tile_kills_with_rng_players_forced,
    place_item_tile_with_rng, place_object,
    place_object_with_landed, place_object_with_landed_rng, place_tile, place_tile_forced,
    place_tile_with_entities, place_torch,
};
mod wall;
// S1-P-i33 — the wall-edit table (drop conversions, the FULL Main.wallHouse,
// the smash gate, the unsafe→safe replacement). `can_player_smash_wall` lives
// HERE (one copy — the i31 duplicate was folded into this one at the gate;
// the i33 copy reads the full 279-wall Main.wallHouse, the C# table the
// Player.cs:45924 gate actually reads, not the housing room-check subset).
pub use wall::{
    break_wall, can_player_smash_wall, kill_wall, kill_wall_drop, kill_wall_fail_deferred,
    kill_wall_sound, kill_wall_with_drops, near_friendly_wall, place_wall, reframe_failed_wall,
    replace_wall, wall_house, WallBreak, WALL_COUNT,
};
mod hammer;
pub use hammer::{
    can_pound_tile, forbids_sloping, is_a_hammer_target, is_tile_poundable, pound_damage,
    pound_tile, pound_tile_record, pound_tile_write, slope_tile, slope_tile_record,
    slope_tile_write, smooth_slope, smooth_slope_one, try_finding_wall_to_hammer,
    try_pound_tile, try_pound_tile_record, PoundOutcome,
};
mod paint;
pub use paint::{
    paint_coat_tile as paint_coat_tile_opt, paint_coat_wall as paint_coat_wall_opt,
    paint_tile as paint_tile_opt, paint_wall as paint_wall_opt,
};
mod replace;
// W4-g48 — the net-17 kind-21 `WorldGen.ReplaceTile` family
// (`WorldGen.cs:62558-62780`), the smart-cursor block swap. Two API shapes
// coexist: the split prepare/commit pair (net-17 relay) and land-P's
// one-call `replace_tile_write` (block_swap.rs).
pub use replace::{
    eliminate_natural_extra, is_tile_replaceable, move_replace_anchor,
    natural_extra_qualifies, replace_tile, replace_tile_commit,
    replace_tile_commit_write, replace_tile_prepare, replace_tile_write,
    would_tile_replacement_work, Replaced, ReplaceOutcome,
};
mod kill;
pub use kill::{
    actuation_square_frame, actuation_square_frame_3x3, actuation_square_frame_3x3_legacy,
    actuation_square_frame_3x3_record, actuation_square_frame_legacy,
    actuation_square_frame_record, can_kill_tile, check_alch,
    check_lily_pad, check_tile_breakability, item_drop_chests, kill_tile, kill_tile_effect_only,
    kill_tile_legacy,
    kill_tile_sound_with_rng, kill_tile_with_cascade_hook,
    kill_tile_with_chests, kill_tile_with_chests_net, pot_break_sound,
    with_net_client_kill, with_stop_drops,
    take_mannequin_drop, tile_470_475_survives,
    solid_tile,
    drop_precedes_cells,
    square_tile_frame_default, square_tile_frame_default_legacy, square_tile_frame_record,
    square_tile_frame_with_hook, square_tile_frame_with_hook_record,
    clear_protected_spots, protect_spot, spot_protected,
    BulbSummonEvent, CellKillEvent, HerbEvent, KillSounds, MannequinDropEvent, ObjectDrop,
    PileLootEvent, PotEvent,
    SoundCue, TileKill, TreeDropEvent,
};
mod shift;
// W4-c42 batch 2 — the wired trapdoor/tall-gate shifts (`WorldGen.cs:51976-
// 52127`/`:52254-52307`), the `HitWireSingle` arms `Wiring.cs:1440-1460` call.
pub use shift::{shift_tall_gate as shift_tall_gate_wired, shift_trapdoor as shift_trapdoor_wired};
pub(crate) use kill::{
    generating_or_loading_frame, remove_tile, solid_tile2, solid_tile_allow_bottom_slope,
    solid_tile_allow_left_slope, solid_tile_allow_right_slope, solid_tile_allow_top_slope,
    square_tile_frame_gen, square_tile_frame_gen_legacy, square_tile_frame_gen_legacy_runtime,
    square_tile_frame_gen_worldgen, tile_frame_at, tile_frame_at_gen, tile_frame_at_reset,
    tile_frame_gen_legacy, tile_survives_break, with_generating_or_loading,
};

/// `WallID.UnbreakableBlockWall` / `WallID.Count - 1` region used by the dungeon
/// control lines. Vanilla refuses it in every removal/replacement path:
/// `Player.CanPlayerSmashWall` (hammering), `WorldGen.ReplaceWall`, and it makes any
/// tile in front of it unbreakable (`WorldGen.CanKillTile`, `IsTileReplaceable`).
pub const WALL_UNBREAKABLE: u16 = 350;

/// The alch soil table — the per-variant ground families shared by
/// `WorldGen.PlaceAlch` (`WorldGen.cs:45818-45917`) and `CheckAlch`
/// (`:46425-46545`); every variant also accepts the clay pot 78 and the
/// planter box 380. (The old `:45393-45441`/`:45998-46086` citations were
/// stale — a18-e1-4.)
const ALCH_SOILS: [&[u16]; 7] = [
    &[2, 477, 492, 78, 380, 109],
    &[60, 78, 380],
    &[0, 59, 78, 380],
    &[661, 662, 199, 203, 23, 25, 78, 380],
    &[53, 78, 380, 116],
    &[57, 633, 78, 380],
    &[78, 380, 147, 161, 163, 164, 200],
];

/// `WorldGen.PlaceTile`'s tail sound switch (`WorldGen.cs:60862-60879`,
/// S1-E-21 wave B): 127 → `SoundID.Item30` (`SoundID.cs:474`), 314 →
/// `SoundID.Item52` (`:518`), 330-333 → the legacy id 18 (Coins), the
/// default → the legacy id 0 (Dig). The `TileObject`-routed placements play
/// the plain 0 instead (`Player.cs:40521`, `WorldGen.PlaceObject` `:51970`);
/// none of the special kinds above is a `CustomPlace` kind (the registry's
/// `BY_KIND` has no def for them), so this switch covers both routes.
/// `WorldGen.PlaceWall` plays the 0 as well (`:75973`).
pub fn place_tile_sound(kind: u16) -> SoundCue {
    match kind {
        127 => (2, 30),
        314 => (2, 52),
        330..=333 => (18, 1),
        _ => (0, 1),
    }
}

/// `WorldGen.PlaceWire` / `PlaceWire2` / `PlaceWire3` / `PlaceWire4`
/// (`WorldGen.cs:58700`/`:58730`/`:58760`/`:58790`): the four wire colours'
/// placement. The C# has one one-line function per `Tile.wire*` bit
/// (`Tile.cs:623-657`); the port keeps the wires in the side table
/// ([`crate::wiring::WireState`]), so the colour is a parameter and the four
/// functions are one.
///
/// The C#'s sound (`SoundEngine.PlaySound(0, i * 16, j * 16)`) and its net
/// message are app-side.
pub fn place_wire(
    world: &mut World,
    x: i32,
    y: i32,
    color: crate::wiring::WireColor,
) -> bool {
    if !world.in_bounds(x, y) {
        return false;
    }
    if world.wires.get(x, y, color) {
        return false;
    }
    world.wires.set(x, y, color, true);
    true
}

/// `WorldGen.KillWire` / `KillWire2` / `KillWire3` / `KillWire4`
/// (`WorldGen.cs:58711`/`:58741`/`:58771`/`:58801`): the wire comes off the
/// tile. The C#'s item drop (`Item.NewItem(..., 530)`) and its dust are
/// app-side — the core has no item pool.
pub fn kill_wire(
    world: &mut World,
    x: i32,
    y: i32,
    color: crate::wiring::WireColor,
) -> bool {
    if !world.in_bounds(x, y) {
        return false;
    }
    if !world.wires.get(x, y, color) {
        return false;
    }
    world.wires.set(x, y, color, false);
    true
}

/// `WorldGen.PlaceActuator` (`WorldGen.cs:58600-58609`): the actuator bit on
/// the tile (`Tile.actuator`, `Tile.cs:691-694`).
pub fn place_actuator(world: &mut World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    if t.flags & crate::tile::FLAG_ACTUATOR != 0 {
        return false;
    }
    let i = world.index(x, y);
    world.tiles[i].flags |= crate::tile::FLAG_ACTUATOR;
    // The bare-index write bypasses `tile_mut`'s revision bump; the caches key
    // on it (a18-e1-3).
    touch(world, x, y);
    true
}

/// `WorldGen.KillActuator` (`WorldGen.cs:58611-58625`): the actuator bit
/// comes off. The C#'s item drop (849) and its dust are app-side.
pub fn kill_actuator(world: &mut World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    if t.flags & crate::tile::FLAG_ACTUATOR == 0 {
        return false;
    }
    let i = world.index(x, y);
    world.tiles[i].flags &= !crate::tile::FLAG_ACTUATOR;
    // See `place_actuator` (a18-e1-3).
    touch(world, x, y);
    true
}

/// `WorldGen.paintTile` (`WorldGen.cs:44548-44570`): the active tile's paint
/// colour becomes `color`. Returns false on a null/inactive cell or when the
/// colour already matches (`b == color`, `:44556-44559`). The C#'s
/// `paintEffect` dust (`:44562`) and the `NetMessage.SendData(63)`
/// broadcast (`:44567`) are app-side — the core writes the colour only.
///
/// ONE implementation: the `_opt` body in [`paint`] (which also returns the
/// pre-write colour the dust needs); this bool facade is the
/// `world_sim/editing/paint.rs` / `apply_edit` entry (a18-e1-1).
pub fn paint_tile(world: &mut World, x: i32, y: i32, color: u8) -> bool {
    paint::paint_tile(world, x, y, color).is_some()
}

/// `WorldGen.paintWall` (`WorldGen.cs:44668-44690`): the wall's paint colour
/// becomes `color`. Returns false on a null/wall-less cell or when the colour
/// already matches (`b == color`, `:44676-44679`). The C#'s `paintEffect` dust
/// (`:44687`) and the `NetMessage.SendData(64)` broadcast (`:44683`)
/// are app-side.
pub fn paint_wall(world: &mut World, x: i32, y: i32, color: u8) -> bool {
    // ONE implementation — the `_opt` body in [`paint`] (a18-e1-1).
    paint::paint_wall(world, x, y, color).is_some()
}

/// `WorldGen.paintCoatTile` (`WorldGen.cs:44572-44618`): the active tile's
/// Glow/Echo coating bits. `paint_coat_id` 0 clears both (only when at least
/// one is set), 1 sets Glow (`fullbrightBlock`), 2 sets Echo (`invisibleBlock`);
/// any other id returns false (`default:` arm). The id-0/id-2 arms re-frame the
/// 3×3 neighbourhood (`SquareTileFrame(x, y, resetFrame: false)`, `:44591`/
/// `:44606`); the id-1 arm does not. The C#'s `paintCoatEffect` dust
/// (`:44615`) and the `NetMessage.SendData(63, …, 1f)` broadcast
/// (`:44611`) are app-side.
///
/// ONE implementation: the body lives in [`paint`] (a18-e1-1), and its
/// 0/2 arms run the port's full `SquareTileFrame` tail
/// (`actuation_square_frame_3x3`, the `edit/paint.rs` form) on the caller's
/// active `genRand` stream instead of the framing-only half (a18-e1-2).
/// `rng` threads the caller's ACTIVE `genRand` stream (W4-g83 contract §2).
pub fn paint_coat_tile(
    world: &mut World,
    x: i32,
    y: i32,
    paint_coat_id: u8,
    rng: &mut UnifiedRandom,
) -> bool {
    paint_coat_tile_kill(world, x, y, paint_coat_id, rng).0
}

/// [`paint_coat_tile`] carrying the `SquareTileFrame` cascade's object drops
/// (`CheckTorch` -> `KillTile`, `WorldGen.cs:87772` -> `:64584`): the 0/2
/// arms can pop a support-less torch, and the caller must spawn its item
/// (c27771/c27772/c27773). Full record variant: [`paint_coat_tile_kill`].
pub fn paint_coat_tile_drops(
    world: &mut World,
    x: i32,
    y: i32,
    paint_coat_id: u8,
    rng: &mut UnifiedRandom,
) -> (bool, Vec<ObjectDrop>) {
    let (applied, drops) = paint::paint_coat_tile_drops(world, x, y, paint_coat_id, rng);
    if applied {
        touch(world, x, y);
    }
    (applied, drops)
}

/// A06-0032 — [`paint_coat_tile_drops`] returning the WHOLE `TileKill` of the
/// 0/2 arm's 3×3 `SquareTileFrame` cascade (nested `Check*` → `KillTile`
/// `cell_kills`, check-level `events`, `liquid_wakes`, ...; C# runs them
/// inline, `WorldGen.cs:64489-64492`, `:82853-82856`).
pub fn paint_coat_tile_kill(
    world: &mut World,
    x: i32,
    y: i32,
    paint_coat_id: u8,
    rng: &mut UnifiedRandom,
) -> (bool, TileKill) {
    let (applied, kill) = paint::paint_coat_tile_kill(world, x, y, paint_coat_id, rng);
    if applied {
        // The `paint` body flips the Glow/Echo flag words in place (the id-1
        // arm has no re-frame to bump anything), so the cache key is bumped
        // here, like the actuator writers (a18-e1-3).
        touch(world, x, y);
    }
    (applied, kill)
}

/// `WorldGen.paintCoatWall` (`WorldGen.cs:44620-44666`): the wall's Glow/Echo
/// coating bits. `paint_coat_id` 0 clears both (only when at least one is set),
/// 1 sets Glow (`fullbrightWall`), 2 sets Echo (`invisibleWall`); any other id
/// returns false. The id-0/id-2 arms re-frame the 3×3 neighbourhood
/// (`SquareWallFrame(x, y, resetFrame: false)`, `:44639`/`:44654`); the id-1 arm
/// does not. The C#'s `paintCoatEffect` dust (`:44663`) and the
/// `NetMessage.SendData(64, …, 1f)` broadcast (`:44659`) are app-side.
///
/// ONE implementation — the body in [`paint`] (a18-e1-1).
pub fn paint_coat_wall(world: &mut World, x: i32, y: i32, paint_coat_id: u8) -> bool {
    paint::paint_coat_wall(world, x, y, paint_coat_id)
}

/// The result of the right-click interaction dispatcher: what the click did,
/// and every object destruction its cleanup kills performed (the port of
/// vanilla's `Item.NewItem` side effects — `WorldGen.cs:86508` and peers).
/// `None` = the tile has no interaction; the caller falls through to the
/// place path.
#[derive(Debug)]
pub enum TileInteraction {
    None,
    /// `Player.cs:33597-33603` — the unconditional tail of
    /// `TileInteractionsUse`: every tile that reaches it hands the click to
    /// `GetCraftingFilterForTile` (`:33623-33643`); the app layer decides
    /// whether the kind is a crafting station (`TileUsedInRecipes`, the
    /// `TileCountsAs` inheritance included) or a water source, and only a
    /// resolved filter consumes the click (the C#'s `flag2 = true` under
    /// the non-null check).
    StationInteract { kind: u16 },
    /// `WorldGen.OpenDoor` succeeded (`SoundEngine.PlaySound(8)`, `:38143`).
    DoorOpened {
        object_drops: Vec<ObjectDrop>,
    },
    /// `WorldGen.CloseDoor` succeeded (`SoundEngine.PlaySound(9)`, `:32218`).
    DoorClosed {
        object_drops: Vec<ObjectDrop>,
    },
    /// The door branch ran but the toggle was refused (blocked, partial
    /// door). Vanilla still consumes the click (`Player.cs:33107` sets
    /// `flag2` before attempting) and the validate-cleanup kills may have
    /// dropped objects; no sound plays on this path (`:38143`/`:32218` sit
    /// behind every failure return).
    DoorBlocked {
        object_drops: Vec<ObjectDrop>,
    },
    /// The bank open ran (`Player.cs:33374-33453`'s num74 switch): `bank`
    /// is the chest index -2..-5. No sound on the open path in the port's
    /// cue set (`OpenChest`'s SoundID 10/11/12 keys are absent).
    BankOpen {
        bank: i32,
    },
    /// The dial branch fired: `Main.Sundialing()`/`Moondialing()` armed the
    /// fast-forward (`Main.cs:6461-6463`/:6476-6478, SP/host branch). On a
    /// `Main.netMode == 1` client the branch plays the same cue but does not
    /// arm locally — the app sends the `51 MiscDataSync` kind 3/6 request
    /// when the client's cooldown is 0 (`Main.cs:6456-6460`/`:6471-6475`,
    /// A06-0026). `sundial` picks which dial — the cue is the same
    /// `SoundID.Item4` for both (`Player.cs:32943`/:32952).
    DialStarted {
        sundial: bool,
    },
    /// The candle lit-toggle ran (`Player.cs:32679-32691`): `frameX +=
    /// (frameX > 0) ? -18 : 18`. No sound; the flame overlay and the light
    /// emission follow the frame.
    CandleToggled,
    /// `Player.cs:32473-32478`: the used tile is a lever (132), a switch
    /// (136) or a timer (144) - `Wiring.HitSwitch` fires and the click is
    /// consumed. The wiring itself is app-side (the core has no wiring
    /// state), so the interaction carries the cell.
    HitSwitch { x: i32, y: i32 },
    /// `Player.cs:32572-32578` (W4-c42 final, the g78 research/76 contested
    /// seam request): the used tile is one of the nine monolith kinds
    /// (410/480/509/657/658/720/721/725/733) - `PlaySound(28)` +
    /// `GamepadEnableGrappleCooldown` + `WorldGen.SwitchMonolith(myX, myY)`.
    /// The flip is app-side (`Wiring::use_switch_monolith` over the wired
    /// path's kept body - the e21 nine-kind gate); the interaction carries
    /// the cell like `HitSwitch`.
    MonolithToggle { x: i32, y: i32 },
    /// The chair sit decoded (`PlayerSittingHelper.GetSittingTargetInfo`'s
    /// case 15, `GameContent/PlayerSittingHelper.cs:164-184`): the seat world
    /// position is the chair's bottom-centre shifted `targetDirection * 6` px,
    /// the facing flips with `frameX`. `seat_offset` is the per-style
    /// `seatDownOffset` (`:159` out param) the renderer's seat drop reads.
    ChairSit {
        seat_x: f32,
        seat_y: f32,
        direction: i32,
        seat_offset: (f32, f32),
    },
    /// The bed branch (`Player.cs:32955-33002`). `set_spawn` picks the half:
    /// the bottom side (`IsHoveringOverABottomSideOfABed`) runs
    /// `FindSpawn`/`CheckSpawn`/`ChangeSpawn`; the top half is
    /// `sleeping.StartSleeping` (`:32981-32986`), decoded by
    /// [`sleeping_target_info`] — the anchor the player's bottom snaps to,
    /// the facing the bed imposes and the `frameY / 36` style the visual
    /// offset table (`SetOffsetbyBed`, `GameContent/PlayerSleepingHelper.cs:227-279`)
    /// keys on.
    BedInteract {
        set_spawn: bool,
        spawn_x: i32,
        spawn_y: i32,
    },
    /// The sleep half of the bed branch (`Player.cs:32981-32986` →
    /// `PlayerSleepingHelper.StartSleeping`, `GameContent/PlayerSleepingHelper.cs:155-191`).
    /// The 96-px snap gate (`IsWithinSnappngRangeToTile(myX, myY, 96)`) is the
    /// caller's, like the sit gate.
    BedSleep {
        anchor_x: f32,
        anchor_y: f32,
        direction: i32,
        bed_style: u32,
    },
    /// The grandfather clock's time read (`Player.cs:33035-33071`).
    ClockRead {
        text: String,
    },
    /// The dial branch ran but the gate refused (already fast-forwarding to
    /// that target or the cooldown is running, `Player.cs:32940`/:32949).
    /// Vanilla still consumes the click (`flag2 = true`, `:32939`); no state
    /// changes and no sound plays. No object drops — the dial arms kill no
    /// tiles.
    DialRefused,
    /// The Extractinator branch (tiles 219/642) ran: the clicked tile is an
    /// extractinator and the held item decides the rest (`Player.cs:41665-41697`
    /// — the C# arm is item-anchored inside `PlaceThing`, so it rides the
    /// held-item swing cadence rather than the click edge; the app-side arm in
    /// `world_sim/extract.rs` owns the held-item gate, the roll, the drop and
    /// the consumption). No world write here — the extraction only consumes the
    /// held item and spawns the output.
    Extractinator,
    /// The right-click toggle family (`Player.cs:32529-32585`): the music
    /// box 139 (`SwitchMB`), the `TileID.Sets.Campfires` set (the 3×2
    /// frameY ±36 flip), the fountain 207 (`SwitchFountain`), the nine
    /// monolith kinds (`SwitchMonolith`) and the party centre 455
    /// (`BirthdayParty.ToggleManualParty`). ALL five arms play
    /// `SoundEngine.PlaySound(28, myX * 16, myY * 16, 0)` BEFORE the
    /// toggle (`:32532`/`:32538`/`:32569`/`:32575`/`:32582` — W4-e10);
    /// the wiring halves are app-side (the core has no wiring state), so
    /// the interaction carries the clicked cell + the kind. The campfire
    /// flip is pure tile state — the core runs it here, and
    /// `object_drops` carries the validate-cleanup kills' items of a
    /// mismatching 3×2 (a18-e2-2; empty for the other four arms).
    RightClickToggle {
        x: i32,
        y: i32,
        kind: u16,
        object_drops: Vec<ObjectDrop>,
    },
    /// The station-buff arms (W4-e28 + W4-f34): the Crystal Ball (tile 125,
    /// `Player.cs:32895-32900`) grants Clairvoyance (29), the Slice of Cake
    /// (621, `:32901-32906`) Sugar Rush (192, 7200 ticks), the War Table
    /// (464, `:32907-32912`) War Table (348), the Dead Cells Potion Station
    /// (699, `:32913-32918`) its buff 366, the Sharpening Station (377,
    /// `:32919-32924`) Sharpened (159), the Bewitching Table (354,
    /// `:32925-32930`) Bewitched (150) and the Ammo Box (287,
    /// `:32931-32936`) Ammo Box (93) — all but the cake `AddBuff(id,
    /// 108000)` (30 min) then `SoundEngine.PlaySound(cue, base.position)`
    /// — the buff slots and the cue are app-side (the core has neither);
    /// the sound rides the PLAYER's position, not the tile's. `kind` is the
    /// station tile kind: the C# chain falls through from every buff arm to
    /// the UNCONDITIONAL crafting-filter tail (`Player.cs:33597-33603`), so
    /// the app side re-resolves the filter from the same kind (a18-e2-1).
    StationBuff {
        kind: u16,
        buff_type: i32,
        buff_time: i32,
    },
    /// A06-0002 / `Player.cs:32749-32802`: the old weapon rack (334) arm.
    /// Vanilla consumes the click (`flag2 = true`) on the
    /// `!UsingOrReusingItem` branch; the held-item fit test, `PlaceWeapon`
    /// and the `frameX >= 5000` fail-hit decode are app-side (they need the
    /// inventory and the world writes).
    WeaponRackUse {
        x: i32,
        y: i32,
    },
    /// A06-0002 / `Player.cs:32803-32864`: the gem lock (440) arm. `row` is
    /// `frameY / 54` (0 = off row → the on branch, 1 = on row → the off
    /// branch) and `gem` is the gem item decoded from `frameX / 54`
    /// (`:32806-32834`; `None` = unknown column, the arm is inert but still
    /// consumes the click).
    GemLockUse {
        x: i32,
        y: i32,
        row: i32,
        gem: Option<u16>,
    },
    /// A06-0002 / `Player.cs:32865-32894`: the six tile-entity right-click
    /// arms — 395 item frame, 698 dead-cells display jar, 520 food platter,
    /// 471 weapons rack, 470 display doll, 475 hat rack. Every arm sets
    /// `flag2 = true`; the TE `OnPlayerInteraction` bodies are app-side.
    TileEntityUse {
        x: i32,
        y: i32,
        kind: u16,
    },
}

/// The world-interaction dispatcher — the port of the right-click tile hook:
/// `Player.LookForTileInteractions` (`Player.cs:32215`) →
/// `TileInteractionsCheck` (`:32326`, active tiles only) →
/// `TileInteractionsUse` (`:32414`), whose type chain routes tile 10/11
/// through the door branch (`:33105-33174`) and tiles 356/663 through the
/// dial branches (`:32937-32954`). The port dispatches the doors on the
/// registry def's `interaction` tag instead of a type chain (Decision #3) so
/// chests/signs can join as data later; the dials keep the C# kind-literal
/// shape (see the arm below). `direction` is `Player.direction`
/// (`:33153`/`:33173`), `cell_blocked` the entity half of `Collision.EmptyTile`
/// (`Collision.cs:1361`, called with `ignoreTiles: true` — the door ops port
/// the tile half themselves and delegate entities to the caller).
/// `rng` is the ACTIVE `genRand` stream of the caller's context (W4-g83
/// contract §2 — the tile use runs under the `UpdatePlayers` swap,
/// `Main.cs:18034`): the door ops' validate-cleanup `KillTile`s run their
/// framing dispatch on it.
///
/// The clock read's chat line is localized through the `Game.Time` /
/// `GameUI.TimeAtMorning` / `GameUI.TimePastMorning` rows
/// (`Player.cs:33038-33070`): this entry resolves them through the en-US
/// table ([`clock_lang_en_us`]); the app passes its live
/// `Language.GetTextValue(key, args)` (`tr-app`'s `lang::text_args`) through
/// [`interact_at_with_lang`].
pub fn interact_at(
    world: &mut World,
    i: i32,
    j: i32,
    direction: i32,
    cell_blocked: &dyn Fn(i32, i32) -> bool,
    rng: &mut UnifiedRandom,
) -> TileInteraction {
    let en_us: &dyn Fn(&str, &[String]) -> String = &clock_lang_en_us;
    interact_at_with_lang(world, i, j, direction, cell_blocked, rng, en_us)
}

/// A06-0026: [`interact_at`] with the session `Main.netMode == 1` flag
/// threaded as `is_mp_client`. The dial arms (`Player.cs:32940`/`:32949`)
/// bypass the cooldown conjunct on a client and leave the `51 MiscDataSync`
/// send to the app (`Main.cs:6456-6460`/`:6471-6475`); single-player/host
/// callers pass `false`. The clock read resolves the en-US table.
pub fn interact_at_with_net(
    world: &mut World,
    i: i32,
    j: i32,
    direction: i32,
    cell_blocked: &dyn Fn(i32, i32) -> bool,
    rng: &mut UnifiedRandom,
    is_mp_client: bool,
) -> TileInteraction {
    let en_us: &dyn Fn(&str, &[String]) -> String = &clock_lang_en_us;
    interact_at_dispatch(world, i, j, direction, cell_blocked, rng, en_us, is_mp_client)
}

/// The en-US rows the clock read resolves (`Terraria.Localization.Content.
/// en-US.json:95` `"Game.Time": "Time: {0}"`, `:744-745`
/// `"TimeAtMorning": "AM"`, `"TimePastMorning": "PM"`). The live culture
/// rides the [`interact_at_with_lang`] callback.
fn clock_lang_en_us(key: &str, args: &[String]) -> String {
    match key {
        "GameUI.TimeAtMorning" => "AM".to_string(),
        "GameUI.TimePastMorning" => "PM".to_string(),
        "Game.Time" => crate::localization::format_net("Time: {0}", args),
        _ => key.to_string(),
    }
}

/// [`interact_at`] with the `Language.GetTextValue(key, args)` lookup threaded
/// as `lang`: the clock arm formats its message as
/// `Language.GetTextValue("Game.Time", num46 + ":" + text + " " + textValue)`
/// where `textValue` is `GameUI.TimeAtMorning` / `GameUI.TimePastMorning`
/// (`Player.cs:33038-33070`). The app's entry passes
/// `&|key, args| crate::lang::text_args(key, args)` so the selected culture
/// (e.g. de-DE `"Zeit: {0}"` / `"Vormittag"` / `"Nachmittag"`) is honoured.
pub fn interact_at_with_lang(
    world: &mut World,
    i: i32,
    j: i32,
    direction: i32,
    cell_blocked: &dyn Fn(i32, i32) -> bool,
    rng: &mut UnifiedRandom,
    lang: &dyn Fn(&str, &[String]) -> String,
) -> TileInteraction {
    interact_at_dispatch(world, i, j, direction, cell_blocked, rng, lang, false)
}

fn interact_at_dispatch(
    world: &mut World,
    i: i32,
    j: i32,
    direction: i32,
    cell_blocked: &dyn Fn(i32, i32) -> bool,
    rng: &mut UnifiedRandom,
    lang: &dyn Fn(&str, &[String]) -> String,
    is_mp_client: bool,
) -> TileInteraction {
    // `TileInteractionsCheck` (`Player.cs:32326-32337`): active tiles only.
    let Some(t) = world.tile(i, j).copied() else {
        return TileInteraction::None;
    };
    if !t.active() {
        return TileInteraction::None;
    }
    // The switch family (`Player.cs:32473-32478`): using a lever (132), a
    // switch (136) or a timer (144) trips the wiring; the 411 logic gate's
    // `frameX < 36` arm (`Player.cs:32637-32642`) is the same
    // `Wiring.HitSwitch` trip. The C#'s chain tests the kind literal before
    // the dials and the furniture.
    if matches!(t.kind, 132 | 136 | 144) || (t.kind == 411 && t.frame_x < 36) {
        return TileInteraction::HitSwitch { x: i, y: j };
    }
    // The station-buff arms (W4-e28 + W4-f34, `Player.cs:32895-32936`): the
    // C# chain tests the kind literals in this order before the dials —
    // 125 Crystal Ball → 29 (:32895-32900), 621 Slice of Cake → 192 for
    // 7200 (:32901-32906), 464 War Table → 348 (:32907-32912), 699 Dead
    // Cells Potion Station → 366 (:32913-32918), 377 Sharpening Station →
    // 159 (:32919-32924), 354 Bewitching Table → 150 (:32925-32930), 287
    // Ammo Box → 93 (:32931-32936). All but the cake grant 108000 ticks;
    // every arm consumes the click (`flag2 = true`). The buff + cue land
    // app-side. The C# arm does NOT stop at the grant: `TileInteractionsUse`
    // is ONE if/else-if chain followed by the UNCONDITIONAL crafting-filter
    // tail (`Player.cs:33597-33603`, `GetCraftingFilterForTile` →
    // `InteractWithCraftingStation`), so a buff station that is
    // `TileUsedInRecipes` (125 is — `recipes_gen.rs` `stations: &[125]`)
    // grants the buff AND opens the filtered crafting UI. The variant carries
    // `kind` so the app side runs that tail too (a18-e2-1, closed).
    let station = match t.kind {
        125 => Some((29, 108_000)),
        621 => Some((192, 7_200)),
        464 => Some((348, 108_000)),
        699 => Some((366, 108_000)),
        377 => Some((159, 108_000)),
        354 => Some((150, 108_000)),
        287 => Some((93, 108_000)),
        _ => None,
    };
    if let Some((buff_type, buff_time)) = station {
        return TileInteraction::StationBuff {
            kind: t.kind,
            buff_type,
            buff_time,
        };
    }
    // The dial branches (`Player.cs:32937-32954`): the C# chain tests
    // `Main.tile[myX, myY].type` literals here. The port's registry has no
    // defs for 356/663 (they place through the legacy single-tile route), so
    // this arm reads the kind the same way, before the registry lookup.
    if t.kind == 356 || t.kind == 663 {
        // A06-0026 — the session's `Main.netMode == 1` rides `is_mp_client`
        // (single-player/host callers keep false).
        return dial_interaction(world, t.kind == 356, is_mp_client);
    }
    // The nine monolith kinds (`Player.cs:32572-32578`, W4-c42 final): the
    // C# arm sets `flag2`, plays the Mech-28 click, arms the grapple
    // cooldown and runs `WorldGen.SwitchMonolith`; the app half owns all of
    // that (`use_switch_monolith` over the kept body) and the interaction
    // carries the cell. Constructed here so the doc-sealed route is LIVE
    // (a18-e2-3 — the app arm existed but nothing ever built the variant).
    if matches!(t.kind, 410 | 480 | 509 | 657 | 658 | 720 | 721 | 725 | 733) {
        return TileInteraction::MonolithToggle { x: i, y: j };
    }
    // The right-click toggle family (`Player.cs:32529-32585`), in the C#
    // chain order: the music box 139, the Campfires set, the fountain 207,
    // the party centre 455. All play the Mech-28 click at the CLICKED cell
    // before the toggle (the app half); the wiring halves are app-side
    // (`RightClickToggle` carries the cell), the campfire's 3×2 frameY flip
    // is pure tile state and runs here.
    if t.kind == 139
        || crate::tiledata::SET_CAMPFIRES.has(t.kind)
        || t.kind == 207
        || t.kind == 455
    {
        let mut click_drops = Vec::new();
        if crate::tiledata::SET_CAMPFIRES.has(t.kind) {
            // `Player.cs:32535-32561`: the 3×2 anchor from the frame mods,
            // then `WorldGen.ValidateTileSquareIsActiveAndOfType` (`:32545`
            // → `WorldGen.cs:38294-38330`), which KILLS every matching cell
            // of a mismatching square (dropping each) and returns false, so
            // the ±36 frameY flip only runs on an intact square. The kill
            // half is ported and its drops ride the variant out to the app
            // (a18-e2-2: `RightClickToggle::object_drops` — the app spawns the
            // ED-06 `KillTile` items, `doors.rs`).
            let num19 = i32::from(t.frame_x) % (3 * 18) / 18;
            let num20 = i32::from(t.frame_y) % (2 * 18) / 18;
            let (num21, num22) = (i - num19, j - num20);
            let valid = validate_tile_square(
                world,
                num21,
                num22,
                3,
                2,
                t.kind,
                &mut click_drops,
                rng,
            );
            if valid {
                let step: i32 = if world.tile_frame_y(num21, num22) >= 36 {
                    -36
                } else {
                    36
                };
                for x in num21..num21 + 3 {
                    for y in num22..num22 + 2 {
                        if world
                            .tile(x, y)
                            .is_some_and(|c| c.active() && c.kind == t.kind)
                        {
                            let f = world.tile_frame_y(x, y);
                            world.set_tile_frame_y(x, y, f + step);
                        }
                    }
                }
            }
        }
        return TileInteraction::RightClickToggle {
            x: i,
            y: j,
            kind: t.kind,
            object_drops: click_drops,
        };
    }
    // The bank tiles (tiles 29/97/463/491, `Player.cs:33370-33453`): the
    // num74 switch maps 29 -> -2, 97 -> -3, 463 -> -4, 491 -> -5. The
    // vanilla opens via `OpenChest(num74, num75, num76)`; the port's banks
    // are player-bounded (`Player.bank[1..4]`, `Player.cs:1580-1591`), so
    // only the chest index moves. The vault's `disableVoidBag` gate
    // (:33449-33452) is enforced downstream by `chest::toggle_open`
    // (W4-g56 — the MP-only net-slot lock, `Player.disable_void_bag`).
    if matches!(t.kind, 29 | 97 | 463 | 491) {
        let bank = match t.kind {
            29 => -2,
            97 => -3,
            463 => -4,
            _ => -5,
        };
        return TileInteraction::BankOpen { bank };
    }
    // The sit cases beyond the registry chair (`Player.cs:32614-32630`): the
    // C# chain tests the kind literals — chairs/toilets (15/497) and
    // benches/thrones/picnic tables (89/102/487) — and routes both to
    // `sitting.SitDown`. Tile 15 keeps riding the registry def above
    // (identical decode); these four have no defs, so they read the kind the
    // same way the dials/banks do, before the registry lookup.
    if matches!(t.kind, 497 | 89 | 102 | 487) {
        return chair_sit_target(world, i, j, direction);
    }
    // A06-0002 / `Player.cs:32749-32894`: the literal arms of
    // `TileInteractionsUse` that sit between the Eternia Crystal Stand (466)
    // and the buff stations (125...): the old weapon rack 334, the gem lock
    // 440 and the six tile-entity tiles (395 item frame, 698 dead-cells jar,
    // 520 food platter, 471 weapons rack, 470 display doll, 475 hat rack).
    // Every arm consumes the click (`flag2 = true`); the held-item gates and
    // the TE/player writes live in the app. The `!UsingOrReusingItem` gates
    // on 334/395/698 are checked by the app caller (the core has no player).
    if t.kind == 334 {
        return TileInteraction::WeaponRackUse { x: i, y: j };
    }
    if t.kind == 440 {
        let col = i32::from(t.frame_x) / 54;
        let row = i32::from(t.frame_y) / 54;
        let gem = match col {
            0 => Some(1526),
            1 => Some(1524),
            2 => Some(1525),
            3 => Some(1523),
            4 => Some(1522),
            5 => Some(1527),
            6 => Some(3643),
            _ => None,
        };
        return TileInteraction::GemLockUse {
            x: i,
            y: j,
            row,
            gem,
        };
    }
    if matches!(t.kind, 395 | 698 | 520 | 471 | 470 | 475) {
        return TileInteraction::TileEntityUse {
            x: i,
            y: j,
            kind: t.kind,
        };
    }
    // W4-c39 exec (research/114 §1h): the Slice of Cake (621) dispatch arm
    // DROPPED — f34's `StationBuff { kind, buff_type, buff_time }` route covers
    // 621 in the seven-row chain order (`621 => Some((192, 7_200))`, the
    // anchor-bearing superset per research/70 §1e). Two dispatch arms for
    // 621 cannot coexist; f41c `f1f95be4` is canonical.
    // The port routes on the registry def's `interaction` tag (Decision #3)
    // where the C# chain tests `Main.tile[myX, myY].type` literals
    // (`Player.cs:33105`/:33127 for 10/11).
    let Some(def) = crate::tileobject::def_for_tile(t.kind) else {
        // No registry def: the C# chain falls through to the crafting
        // station tail (`Player.cs:33597`), which the legacy single-tile
        // kinds (the dials aside — they returned above) reach as well.
        return TileInteraction::StationInteract { kind: t.kind };
    };
    match def.interaction {
        // a18-e2-4 — the registry `Bank` tag is SHADOWED: the 29/97/463/491
        // literal arm above (the C# `num74` switch, `:33374-33453`) already
        // answers every bank tile, so this arm could never fire. One route
        // only: the registry tag falls to the same station tail as `None`
        // (no other def carries it — `registry.rs`'s four rows are the same
        // four kinds).
        crate::tileobject::Interaction::Bank(_) | crate::tileobject::Interaction::None => {
            TileInteraction::StationInteract { kind: t.kind }
        }
        crate::tileobject::Interaction::Candle => {
            // `Player.cs:32679-32691`: `num27 = (frameX > 0) ? -18 : 18;
            // tile.frameX += num27` — the lit/unlit toggle, no sound.
            if let Some(mt) = world.tile_mut(i, j) {
                if mt.frame_x > 0 {
                    mt.frame_x -= 18;
                } else {
                    mt.frame_x += 18;
                }
            }
            TileInteraction::CandleToggled
        }
        crate::tileobject::Interaction::Chair => {
            // `Player.cs:32614-32620` + `PlayerSittingHelper.SitDown`'s
            // target decode (`GameContent/PlayerSittingHelper.cs:145-323`). The range
            // gate (`IsWithinSnappngRangeToTile(myX, myY, 40)`) is the
            // caller's — the click distance is already smart-gated.
            chair_sit_target(world, i, j, direction)
        }
        crate::tileobject::Interaction::Bed => {
            // `Player.cs:32955-33002`: the frame decode finds the bed's
            // spawn cell; the bottom half sets/removes the spawn, the top
            // half starts sleeping (`sleeping.StartSleeping`,
            // `GameContent/PlayerSleepingHelper.cs:155-191` — the decode below, the snap
            // state lands in `Player::sleep_down`). The click is consumed on
            // both halves (`flag2 = true` at `:32957`/:32983).
            let frame_x = t.frame_x as i32;
            let mut num36 = i + frame_x / 18 * -1;
            if frame_x < 72 {
                num36 += 2;
            } else {
                num36 += 4 + 1;
            }
            let mut num38 = t.frame_y as i32 / 18;
            while num38 > 1 {
                num38 -= 2;
            }
            let num37 = j - num38 + 2;
            let bottom_side = {
                let flip = frame_x / 72 == 1;
                let mut flag2 = frame_x % 72 < 36;
                if flip {
                    flag2 = !flag2;
                }
                flag2
            };
            if bottom_side {
                TileInteraction::BedInteract {
                    set_spawn: true,
                    spawn_x: num36,
                    spawn_y: num37,
                }
            } else {
                // `Player.cs:32981-32986`: `if (!IsHoveringOverABottomSide...)
                // { if (IsWithinSnappngRangeToTile(myX, myY, 96)) StartSleeping; }`
                // — the decode mirrors `StartSleeping`'s
                // `GetSleepingTargetInfo` call; a failed decode leaves the
                // click consumed but inert (the old arm's shape).
                match sleeping_target_info(world, i, j) {
                    Some((anchor_x, anchor_y, sleep_direction, bed_style)) => {
                        TileInteraction::BedSleep {
                            anchor_x,
                            anchor_y,
                            direction: sleep_direction,
                            bed_style,
                        }
                    }
                    None => TileInteraction::BedInteract {
                        set_spawn: false,
                        spawn_x: num36,
                        spawn_y: num37,
                    },
                }
            }
        }
        crate::tileobject::Interaction::Clock => {
            // `Player.cs:33035-33070`: the in-game time, through
            // `Language.GetTextValue` — `GameUI.TimeAtMorning` /
            // `GameUI.TimePastMorning` for the suffix, `Game.Time` for the
            // chat line (`Main.NewText(..., ChatColors.ServerMessage)`).
            let mut num44 = world.time;
            if !world.day_time {
                num44 += 54000.0;
            }
            num44 = num44 / 86400.0 * 24.0;
            let num45 = 7.5;
            num44 = num44 - num45 - 12.0;
            if num44 < 0.0 {
                num44 += 24.0;
            }
            let mut text_value = lang("GameUI.TimeAtMorning", &[]);
            if num44 >= 12.0 {
                text_value = lang("GameUI.TimePastMorning", &[]);
            }
            let mut num46 = num44 as i32;
            let num47 = ((num44 - num46 as f64) * 60.0) as i32;
            let mut text = format!("{num47}");
            if num47 < 10 {
                text = format!("0{text}");
            }
            if num46 > 12 {
                num46 -= 12;
            }
            if num46 == 0 {
                num46 = 12;
            }
            TileInteraction::ClockRead {
                text: lang("Game.Time", &[format!("{num46}:{text} {text_value}")]),
            }
        }
        crate::tileobject::Interaction::Extractinator => {
            // The extractinator tiles (219/642) — the C# arm is not part of
            // `TileInteractionsUse`'s chain at all: it lives in the held-item
            // `PlaceThing` path (`Player.cs:39591`, `PlaceThing_ItemInExtractinator`
            // `:41665-41697`), which fires on the swing's action ticks. The
            // dispatch here only tells the caller the tile IS an extractinator
            // (the C# chain tests the kind literals, `:41669`/`:41691`), so the
            // app-layer arm can gate on the held item before consuming the tick.
            // No world change: vanilla only consumes the held item and spawns
            // the output at the cursor (`ExtractinatorUse` `:42072-42079`,
            // `DropItemFromExtractinator` `:42081-42089`).
            TileInteraction::Extractinator
        }
        crate::tileobject::Interaction::Door => {
            let mut drops = Vec::new();
            if t.kind == 10 {
                // The closed-door branch (`Player.cs:33105-33126`): open with
                // the player's facing; while the tile is still a closed door,
                // retry with the opposite direction. After a validate-kill
                // the cell no longer has kind 10 (`KillTile` resets `type`,
                // `WorldGen.cs:64546`), so the cleanup path skips the retry.
                if open_door(world, i, j, direction, &mut drops, None, rng) {
                    return TileInteraction::DoorOpened {
                        object_drops: drops,
                    };
                }
                if world.tile(i, j).is_some_and(|t| t.kind == 10)
                    && open_door(world, i, j, -direction, &mut drops, None, rng)
                {
                    return TileInteraction::DoorOpened {
                        object_drops: drops,
                    };
                }
                TileInteraction::DoorBlocked {
                    object_drops: drops,
                }
            } else if close_door(world, i, j, false, cell_blocked, &mut drops, None, rng) {
                // The open-door branch (`Player.cs:33127-33174`).
                TileInteraction::DoorClosed {
                    object_drops: drops,
                }
            } else {
                TileInteraction::DoorBlocked {
                    object_drops: drops,
                }
            }
        }
    }
}

/// `PlayerSittingHelper.GetSittingTargetInfo`
/// (`GameContent/PlayerSittingHelper.cs:145-323`)
/// — the full sit decode: returns `(seat_x, seat_y, target_direction,
/// seat_down_offset)` (the C# `playerSittingPosition`/`targetDirection`/
/// `seatDownOffset` outs) or `None` when the tile is not sittable. The
/// toilet flag (`extraInfo.IsAToilet`) and the Skeletron-hat easter egg
/// (`UpdateSitting`'s `:74-83` bench arm) are not ported — the toilet's
/// regen hook and the NPC visual both ride systems this task does not touch.
pub fn sitting_target_info(
    world: &World,
    x: i32,
    y: i32,
    player_direction: i32,
) -> Option<(f32, f32, i32, (f32, f32))> {
    let t = world.tile(x, y)?;
    if !t.active() || !matches!(t.kind, 15 | 497 | 89 | 102 | 487) {
        return None;
    }
    let mut num = x;
    let mut num2 = y;
    let mut target_direction = 1i32;
    let mut seat_down_offset = (0.0f32, 0.0f32);
    let mut num3 = 6i32;
    let mut zero = (0.0f32, 0.0f32);
    match t.kind {
        // case 15 / 497 (`:164-184`).
        15 | 497 => {
            if t.kind == 15 && t.frame_y / 40 == 27 {
                seat_down_offset.1 = 4.0;
            }
            if t.frame_y % 40 != 0 {
                num2 -= 1;
            }
            target_direction = if t.frame_x != 0 { 1 } else { -1 };
        }
        // case 102 (`:185-212`).
        102 => {
            let num4 = t.frame_x / 18;
            if num4 == 0 {
                num += 1;
            }
            if num4 == 2 {
                num -= 1;
            }
            match t.frame_y / 18 {
                0 => num2 += 2,
                1 => num2 += 1,
                3 => num2 -= 1,
                _ => {}
            }
            target_direction = player_direction;
            num3 = 0;
        }
        // case 487 (`:213-232`).
        487 => {
            let num7 = t.frame_x % 72 / 18;
            if num7 == 1 {
                num -= 1;
            }
            if num7 == 2 {
                num += 1;
            }
            if t.frame_y / 18 != 0 {
                num2 -= 1;
            }
            // `(num7 <= 1).ToDirectionInt()` — false → -1, true → +1.
            target_direction = if num7 <= 1 { 1 } else { -1 };
            num3 = 0;
            seat_down_offset.1 -= 1.0;
        }
        // case 89 (`:233-317`): the per-style seat-offset table over
        // `frameX / 54`, the side pick over `frameX % 54` and the facing.
        89 => {
            target_direction = player_direction;
            num3 = 0;
            let mut vector = (-4.0f32, 2.0f32);
            let mut vector2 = (4.0f32, 2.0f32);
            let mut vector3 = (0.0f32, 2.0f32);
            zero.0 = -1.0;
            match t.frame_x / 54 {
                0 => {
                    vector3.1 = 1.0;
                    vector.1 = 1.0;
                    vector2.1 = 1.0;
                }
                1 => {
                    vector3.1 = 1.0;
                }
                2 | 14 | 15 | 17 | 20..=23 | 25..=28 | 35 | 37..=42 => {
                    vector3.1 = 1.0;
                    vector.1 = 1.0;
                    vector2.1 = 1.0;
                }
                3 | 4 | 5 | 7..=13 | 16 | 18 | 19 | 36 => {
                    vector3.1 = 0.0;
                    vector.1 = 0.0;
                    vector2.1 = 0.0;
                }
                6 => {
                    vector3.1 = -1.0;
                    vector.1 = -1.0;
                    vector2.1 = -1.0;
                }
                24 => {
                    vector3.1 = 0.0;
                    vector = (0.0, -4.0);
                    vector2 = (0.0, -4.0);
                }
                _ => {}
            }
            if t.frame_y % 40 != 0 {
                num2 -= 1;
            }
            if (t.frame_x % 54 == 0 && target_direction == -1)
                || (t.frame_x % 54 == 36 && target_direction == 1)
            {
                seat_down_offset = vector;
            } else if (t.frame_x % 54 == 0 && target_direction == 1)
                || (t.frame_x % 54 == 36 && target_direction == -1)
            {
                seat_down_offset = vector2;
            } else {
                seat_down_offset = vector3;
            }
            // `seatDownOffset += zero2` with `zero2.X = 1f` (`:241`, `:315`).
            seat_down_offset.0 += 1.0;
        }
        _ => unreachable!("the kind gate above"),
    }
    // `playerSittingPosition = new Point(num, num2 + 1).ToWorldCoordinates(8, 16)`
    // `.X += targetDirection * num3; .X += zero.X` (`:319-321`).
    let seat_x = num as f32 * 16.0 + 8.0 + target_direction as f32 * num3 as f32 + zero.0;
    let seat_y = (num2 + 1) as f32 * 16.0 + 16.0;
    Some((seat_x, seat_y, target_direction, seat_down_offset))
}

/// The dispatcher's sit arm: wraps [`sitting_target_info`] into the
/// [`TileInteraction::ChairSit`] event.
fn chair_sit_target(world: &World, x: i32, y: i32, player_direction: i32) -> TileInteraction {
    match sitting_target_info(world, x, y, player_direction) {
        Some((seat_x, seat_y, direction, seat_offset)) => TileInteraction::ChairSit {
            seat_x,
            seat_y,
            direction,
            seat_offset,
        },
        None => TileInteraction::None,
    }
}

/// `PlayerSleepingHelper.GetSleepingTargetInfo` (`GameContent/PlayerSleepingHelper.cs:193-225`)
/// — the bed sleep decode: `(anchor_x, anchor_y, target_direction, bed_style)`
/// where the style keys `SetOffsetbyBed` (`:227-279`). `CanBeSleptIn` is
/// `CreateBoolSet(false, 79)` (`TileID.cs:514`).
pub fn sleeping_target_info(world: &World, x: i32, y: i32) -> Option<(f32, f32, i32, u32)> {
    let t = world.tile(x, y)?;
    if !t.active() || t.kind != 79 {
        return None;
    }
    let mut num = y;
    let num2 = x - (t.frame_x as i32 % 72) / 18;
    if t.frame_y % 36 != 0 {
        num -= 1;
    }
    let mut target_direction = 1i32;
    let mut num4 = num2;
    match t.frame_x / 72 {
        0 => {
            target_direction = -1;
            num4 += 1;
        }
        1 => {
            num4 += 2;
        }
        _ => {}
    }
    let anchor_x = num4 as f32 * 16.0 + 8.0;
    let anchor_y = (num + 1) as f32 * 16.0 + 16.0;
    Some((anchor_x, anchor_y, target_direction, t.frame_y as u32 / 36))
}

/// The dial use-trigger (`Player.cs:32937-32954`): the click is consumed
/// unconditionally (`flag2 = true`, `:32939`); the arm fires only under the
/// compound gate `!fastForwardTimeToX && (netMode == 1 || cooldown == 0)`
/// (`:32940`/:32949). `is_mp_client` is the `Main.netMode == 1` disjunct —
/// a client bypasses the cooldown conjunct (the branch still enters and plays
/// the `SoundID.Item4` cue, `:32943`/`:32952`), and `Main.Sundialing`'s
/// client branch (`Main.cs:6456-6460`/`:6471-6475`) sends `51 MiscDataSync`
/// kind 3/6 behind its own `cooldown == 0` gate instead of arming the local
/// fast-forward/cooldown. The core leaves that send to the app and never
/// writes the world flags for a client (A06-0026). On fire, the
/// `Main.Sundialing()`/`Moondialing()` SP/host branch (`Main.cs:6452-6480`)
/// arms the fast-forward and starts the 8-day cooldown; a refused click
/// changes nothing and plays no sound. `sundial` selects the dial (356) over
/// the moondial (663).
fn dial_interaction(world: &mut World, sundial: bool, is_mp_client: bool) -> TileInteraction {
    let (already_ff, cooling) = if sundial {
        (
            world.fast_forward_to_dawn,
            world.sundial_cooldown != 0, // `Main.sundialCooldown == 0`, `:32940`
        )
    } else {
        (
            world.fast_forward_to_dusk,
            world.moondial_cooldown != 0, // `Main.moondialCooldown == 0`, `:32949`
        )
    };
    // `:32940`/:32949 — `Main.netMode == 1` short-circuits the cooldown
    // conjunct, so a client still enters the arm while its own copy of the
    // cooldown is running (the cue plays; `Main.Sundialing`'s inner
    // `cooldown == 0` decides whether the 51 request goes out, app-side).
    if already_ff || (!is_mp_client && cooling) {
        // Refused: the gate at `:32940`/:32949 is false — the click was still
        // consumed, but no dial arms and no sound plays.
        return TileInteraction::DialRefused;
    }
    if is_mp_client {
        // A06-0026 — `Main.cs:6454-6460`/`:6469-6475`: the client branch
        // returns before `fastForwardTimeToX = true`/`cooldown = 8`; it only
        // sends the 51 request (when the client's cooldown is 0).
        return TileInteraction::DialStarted { sundial };
    }
    if sundial {
        world.sundialing(); // Main.Sundialing, Main.cs:6452-6465
    } else {
        world.moondialing(); // Main.Moondialing, Main.cs:6467-6480
    }
    TileInteraction::DialStarted { sundial }
}

/// `WorldGen.UnlockDoor` (`WorldGen.cs:38015-38044`): the locked golden
/// door's column walks UP from `(i, j)` to the `frameY == 594` top cell;
/// a `frameY < 594` cell or the world edge aborts BEFORE any write (the
/// C# reads `Main.tile[i, num]` after the decrement — an out-of-world read
/// throws; the port answers `false`, the fail-neutral guard). On the found
/// top the three door rows shift `frameY += 54` (the locked sheet row to
/// the unlocked one). The sound (`PlaySound(22, i * 16, num * 16 + 16)`
/// `:38030` — the Unlock cue at the door's MIDDLE row), the 4-per-row dust
/// 11 (:38038-38041) and the progression event 22 (:38043) are app-side;
/// the returned `Some(top_y)` is the cue row's anchor. `None` = no locked
/// top found (nothing written, no sound).
pub fn unlock_door(world: &mut World, i: i32, j: i32) -> Option<i32> {
    // `:38018-38021` — the clicked cell must exist.
    world.tile(i, j)?;
    let mut num = j;
    // `:38022-38029` — walk up to the frameY-594 top; a lower frame or the
    // edge aborts (the C#'s `num <= 0` guard rides the same read).
    while world.tile(i, num)?.frame_y != 594 {
        num -= 1;
        let t = world.tile(i, num)?;
        if t.frame_y < 594 || num <= 0 {
            return None;
        }
    }
    // `:38031-38042` — the three rows shift to the unlocked sheet row.
    for k in num..=num + 2 {
        if let Some(t) = world.tile_mut(i, k) {
            t.frame_y += 54;
            touch(world, i, k);
        }
    }
    Some(num)
}

/// One trapdoor/gate toggle's result: the success flag, the object drops the
/// refusal/cut kills produced (the `open_door`/`close_door` convention — the
/// app spawns them on its stage's stream), and the refuse-cue position.
/// `refuse_cue` is `Some` only on `ShiftTrapdoor`'s fall-through (`:52125`,
/// the 9 at the clicked cell) — the in-arm `return false` refusals and the
/// tall gate's refusals play NOTHING and leave it `None`.
/// `wire_skips` carries the `Wiring.SkipWire` cells of the three
/// `ShiftTrapdoor` blocks (`:51990-51993`, `:52032-52035`, `:52088-52091`).
/// The C# only performs them when `Main.netMode != 1 && Wiring.running`; the
/// port has no wiring flood on the interaction/MP-message callers, so they
/// ride this seam (the `open_door` `wire_skips` convention) and the app layer
/// inserts them only while `Wiring.running`.
#[derive(Default)]
pub struct ShiftResult {
    pub shifted: bool,
    pub object_drops: Vec<ObjectDrop>,
    /// c27867 — the hit cells + nested `KillTile` cascade cells of the
    /// closing row's cut/drip kills (`WorldGen.cs:52094-52100` runs
    /// `KillTile` with `noItem: false`): the app resolves them through
    /// `cell_drops` (the per-cell `KillTile_DropItems` table). A06-0032 —
    /// also carries the trailing `TileFrame` loop's nested `KillTile` cells.
    pub cell_kills: Vec<CellKillEvent>,
    pub refuse_cue: Option<(i32, i32)>,
    pub wire_skips: Vec<(i32, i32)>,
    /// A06-0032 — the trailing `TileFrame` loop's remaining `TileKill`
    /// channels (`events`/`herb_events`/`pile_events`/`tree_events`/...,
    /// `liquid_wakes`, `hit_cells`, `check_cues`, ...), with `object_drops`
    /// and `cell_kills` cleared because they are drained through the two
    /// fields above. C# runs these inline in `TileFrame` → `Check*` →
    /// `KillTile` (`WorldGen.cs:64489-64492`, `:82853-82856`); drain with
    /// `resolve_*_edit_kills` (app-side) or read directly in tests.
    pub tail: TileKill,
}

/// `WorldGen.ShiftTrapdoor` (`WorldGen.cs:51976-52127`): the 2x2 open
/// trapdoor (386) flips to the 2x1 closed one (387) and back. `player_above`
/// picks the closing side (`ToDirectionInt`: true → +1, the door closes
/// BELOW the player's row; false → -1, above). `only_close_or_open`: 1
/// refuses the 386→387 arm, 0 refuses the 387→386 arm, -1 (the interaction
/// default) allows both. The three success arms play the pitched door cue
/// (`PlaySound(8, ...)` `:51999`/:52041/:52093` — app-side, at the returned
/// `cue_pos`); the fall-through refuse plays 9 (`:52125`) at the SNAPPED
/// `(x, y)` — the refuse position is the caller's clicked cell for the
/// wrong-kind fall-through (the snap only runs inside the arms). The
/// `Wiring.SkipWire` quads (`:51990-51993`, `:52032-52035`,
/// `:52088-52091`) are collected into [`ShiftResult::wire_skips`] (the
/// `open_door` seam); the caller inserts them only while `Wiring.running`
/// (`Main.netMode != 1 && Wiring.running`). `cell_blocked` is the
/// `Collision.EmptyTile(ignoreTiles: true)` entity half.
///
/// The body itself lives in [`shift::shift_trapdoor`] (a18-e3-1 / a18-e5-2:
/// ONE implementation, the canonical W4-c42 body also re-exported as
/// `shift_trapdoor_wired`); this entry adapts its
/// `(bool, drops, wire_skips, cues)` seam onto [`ShiftResult`]. The old
/// duplicate's exact `TileFrame` rectangles and its seed-derived
/// `UnifiedRandom` went with it (the canonical radius-2 `reframe_area`
/// superset is the documented deviation).
pub fn shift_trapdoor(
    world: &mut World,
    x: i32,
    y: i32,
    player_above: bool,
    only_close_or_open: i32,
    cell_blocked: &dyn Fn(i32, i32) -> bool,
    rng: &mut UnifiedRandom,
) -> (ShiftResult, Option<(i32, i32)>) {
    // ONE implementation (a18-e3-1 / a18-e5-2): the canonical
    // `shift::shift_trapdoor` (W4-c42 batch 2) owns the body; this entry keeps
    // the interaction / MP-message signature and adapts its
    // `(bool, drops, wire_skips, cues)` seam onto [`ShiftResult`].
    let mut out = ShiftResult::default();
    let mut cues: Vec<(bool, i32, i32)> = Vec::new();
    // The old duplicate's `CanKillTile` holds closure was `|_, _| false`.
    let can_kill = |w: &World, cx: i32, cy: i32| can_kill_tile(w, cx, cy, |_, _| false);
    // A06-0032 — `shift::shift_trapdoor_kill` accumulates the whole tail
    // `TileKill`; keep `object_drops`/`cell_kills` on the fields the app
    // already drains and carry the rest in `tail`.
    let mut kill = TileKill::default();
    let shifted = shift::shift_trapdoor_kill(
        world,
        x,
        y,
        player_above,
        only_close_or_open,
        cell_blocked,
        &can_kill,
        &mut kill,
        Some(&mut out.wire_skips),
        &mut cues,
        rng,
    );
    out.object_drops = std::mem::take(&mut kill.object_drops);
    out.cell_kills = std::mem::take(&mut kill.cell_kills);
    // Nested framing kills record the same cell in `cell_kills` and
    // `hit_cells`; the caller resolves `cell_kills` through `spawn_cell_kills`,
    // so drop `hit_cells` to keep the generic resolver from rolling the first
    // one a second time.
    kill.hit_cells.clear();
    out.tail = kill;
    out.shifted = shifted;
    if shifted {
        // The success cue rides `Some`, the `:52125` fall-through
        // `ShiftResult::refuse_cue`; the in-arm refusals queue nothing.
        if let Some(&(_, px, py)) = cues.iter().find(|c| c.0) {
            return (out, Some((px, py)));
        }
        return (out, None);
    }
    if let Some(&(_, px, py)) = cues.iter().find(|c| !c.0) {
        out.refuse_cue = Some((px, py));
    }
    (out, None)
}

/// `WorldGen.ShiftTallGate` (`WorldGen.cs:52254-52307`): the 1x5 tall gate
/// flips 388 (closed) ↔ 389 (open). `closing` picks the target kind;
/// `forced` skips the per-row `Collision.EmptyTile` gate (the wired caller;
/// the interaction path sends false). The success plays the pitched 8 at
/// `(x*16+16, y*16+16)` (`:52293`, app-side via the returned cue position).
/// The gate's `CoordinateHeights` are {18,16,16,16,18} (the registry def,
/// `TileObjectData.cs:2301`), full height 94 — the row walk finds the clicked
/// cell's row inside the style block.
///
/// The body lives in [`shift::shift_tall_gate`] (a18-e3-1 / a18-e5-2: ONE
/// implementation, the canonical W4-c42 body re-exported as
/// `shift_tall_gate_wired`): the style/alternate `GetTileData(388, style, 0)`
/// decode (a18-e3-3) and the `Wiring.SkipWire` column
/// (`:52279-52285`, collected into [`ShiftResult::wire_skips`], a18-e3-2)
/// are the canonical ones. This entry only adapts the
/// `(bool, drops, wire_skips, cues)` seam onto [`ShiftResult`]; the
/// `full_height <= 0` guard lives in the canonical `edit/shift.rs`
/// (a18-e3-9 closed).
pub fn shift_tall_gate(
    world: &mut World,
    x: i32,
    y: i32,
    closing: bool,
    forced: bool,
    cell_blocked: &dyn Fn(i32, i32) -> bool,
    rng: &mut UnifiedRandom,
) -> (ShiftResult, Option<(i32, i32)>) {
    let mut out = ShiftResult::default();
    let mut cues: Vec<(bool, i32, i32)> = Vec::new();
    // A06-0032 — whole tail `TileKill` (see `ShiftResult::tail`).
    let mut kill = TileKill::default();
    let shifted = shift::shift_tall_gate_kill(
        world,
        x,
        y,
        closing,
        forced,
        cell_blocked,
        &mut kill,
        Some(&mut out.wire_skips),
        &mut cues,
        rng,
    );
    out.object_drops = std::mem::take(&mut kill.object_drops);
    out.cell_kills = std::mem::take(&mut kill.cell_kills);
    kill.hit_cells.clear();
    out.tail = kill;
    out.shifted = shifted;
    if let Some(&(_, px, py)) = cues.iter().find(|c| c.0) {
        return (out, Some((px, py)));
    }
    (out, None)
}

/// The validated `WorldGen.OpenDoor` plan ([`open_door_prepare`]): the
/// opening column (`num7`), the 2x3 write geometry/frame rows and the
/// cut / 165 / drip cells the C# `:38125-38132` loop kills. Split out for the
/// `19` client reader (A09-0260): it replays each cell's `KillTile_PlaySounds`
/// + `KillTile_MakeTileDust` BEFORE the core kill, then `PlaySound(8)`, then
/// [`open_door_commit`] (write + 4x4 `TileFrame`), matching the C# order.
pub struct OpenDoorPlan {
    num: i32,
    num6: i32,
    num2: i32,
    num8: i32,
    cache: [(u8, bool, bool); 3],
    /// The opening-column cells of the C# `:38125-38132` kill loop, in order.
    pub cut_cells: Vec<(i32, i32)>,
}

/// `WorldGen.OpenDoor` (`WorldGen.cs:38046-38202`): turns the closed door
/// (tile 10) covering `(i, j)` into the open door (tile 11) leaning to
/// `direction` (+1 right, -1 left). No `KillTile` on the door cells — the
/// six open-door cells are written directly; `KillTile` appears only in the
/// validate-cleanup helper and the cut/drip sweep in the opening column.
/// `drops` collects the object destructions of those kills (vanilla's
/// `Item.NewItem` side effects). `false` = refused, door cells untouched.
/// `wire_skips` collects the `Wiring.SkipWire` cells of the `:38133-38141`
/// block (the caller passes `Some` only while `Wiring.running`, the C#
/// `Main.netMode != 1 && Wiring.running` gate; the interaction/NPC callers
/// pass `None`). The wired caller inserts them into its skip set after the
/// call (order-identical: the C# skips precede the writes and the trailing
/// reframe reads no skip state). The Option shape is f11's §1 seam, adopted
/// by the research/95 union-exec (W4-c42).
/// `rng` threads the caller's ACTIVE `genRand` stream (W4-g83 contract §2):
/// the validate-cleanup and cut/drip `KillTile`s' framing dispatch draws its
/// seaweed tip re-rolls on it. Split into [`open_door_prepare`] →
/// [`open_door_kill_cut_cells`] → [`open_door_commit`] (same behavior;
/// `open_door` is the one-call form).
pub fn open_door(
    world: &mut World,
    i: i32,
    j: i32,
    direction: i32,
    drops: &mut Vec<ObjectDrop>,
    wire_skips: Option<&mut Vec<(i32, i32)>>,
    rng: &mut UnifiedRandom,
) -> bool {
    let Some(plan) = open_door_prepare(world, i, j, direction, drops, rng) else {
        return false;
    };
    open_door_kill_cut_cells(world, &plan, drops, rng);
    open_door_commit(world, &plan, wire_skips)
}

/// The pre-kill half of `WorldGen.OpenDoor` (`WorldGen.cs:38046-38124`):
/// validates the 1x3 closed door, decodes frames/paint, applies the world-edge
/// guard and the opening-column blocker scan. `drops`/`rng` feed the
/// validation kills only; `cut_cells` names the cells to kill next.
pub fn open_door_prepare(
    world: &mut World,
    i: i32,
    j: i32,
    direction: i32,
    drops: &mut Vec<ObjectDrop>,
    rng: &mut UnifiedRandom,
) -> Option<OpenDoorPlan> {
    // The per-cell null-init guards (:38049-38064) are managed-Tile engine
    // noise; the port reads through `World::tile`'s `Option` instead.
    let tile = *world.tile(i, j)?;
    if tile.kind != 10 {
        return None; // :38066-38069
    }
    if is_locked_door(&tile) {
        return None; // :38070-38073 → IsLockedDoor :69947
    }
    // Frame decode (:38074-38088): `frameY` splits into a 54 px style row
    // (`num4`) and an 18 px in-door row (`num3`); `frameX >= 54` carries
    // horizontal door styles that shift the open door's sheet cell.
    let mut num3 = i32::from(tile.frame_y);
    let mut num4 = 0i32;
    let mut num2 = 0i32;
    while num3 >= 54 {
        num3 -= 54;
        num4 += 1;
    }
    if tile.frame_x >= 54 {
        let num5 = i32::from(tile.frame_x) / 54;
        num4 += 36 * num5;
        num2 += 72 * num5;
    }
    let num = j - num3 / 18; // :38088 — the door's top row
    // :38090-38093 — the 1x3 closed door must be intact, or whatever matches
    // is killed and the open refused. C# validates BEFORE the direction split
    // and the blocker scan (no bounds guard ahead of it; OpenDoor has none).
    if !validate_tile_square(world, i, num, 1, 3, 10, drops, rng) {
        return None;
    }
    // `:38106-38116` — the opening column (`num6`) and the target column
    // (`num7`); `num2` takes the +36 sheet half for a left-hand open.
    let num7;
    let num6;
    if direction == -1 {
        num6 = i - 1; // :38106-38112
        num2 += 36;
        num7 = i - 1;
    } else {
        num6 = i; // :38112-38116
        num7 = i + 1;
    }
    // Fail-neutral world-edge guard (port deviation — C# `OpenDoor` has no
    // bounds guard and its direct `Main.tile[...]` indexing would throw);
    // `CanPlace`'s 5-tile margin makes the case unreachable in play. Placed
    // AFTER the validate so the cleanup kills match the C# order (a18-e3-6).
    if !world.in_bounds(num6, num) || !world.in_bounds(num6 + 1, num + 2) {
        return None;
    }
    // `BlockColorAndCoating` caches (:38094-38104), read before any write at
    // column `i` (the clicked hinge column), one per door row. Each row
    // carries the closed door's paint AND the coating
    // (`color`/`fullbrightBlock`/`invisibleBlock`, `TileColorCache.cs`), so
    // opening a glowing/echo-coated door keeps both halves (ED-13).
    let mut cache = [(0u8, false, false); 3];
    for dy in 0..3usize {
        if let Some(t) = world.tile(i, num + dy as i32) {
            cache[dy] = (
                t.paint(),
                t.fullbright_block(),
                world.invisible_block(i, num + dy as i32),
            );
        }
    }
    // The opening column must hold no real blocker (:38117-38124): active
    // tiles that are not cut / 165 / drip refuse the open.
    for k in num..num + 3 {
        if let Some(t) = world.tile(num7, k) {
            if t.active()
                && !crate::tileobject::tile_cut(t.kind)
                && t.kind != 165
                && !crate::tileobject::is_drip_tile(t.kind)
            {
                return None;
            }
        }
    }
    // Cut / 165 / drip tiles in the way die with a full `KillTile`
    // (:38125-38132; default flags — no suppression exists in the C# body).
    let mut cut_cells = Vec::new();
    for l in num..num + 3 {
        if let Some(t) = world.tile(num7, l) {
            if t.active()
                && (crate::tileobject::tile_cut(t.kind)
                    || t.kind == 165
                    || crate::tileobject::is_drip_tile(t.kind))
            {
                cut_cells.push((num7, l));
            }
        }
    }
    Some(OpenDoorPlan {
        num,
        num6,
        num2,
        num8: num4 % 36 * 54, // :38142 — the open door's style row
        cache,
        cut_cells,
    })
}

/// The cut / 165 / drip `KillTile(num7, l)` loop of the prepared plan
/// (`WorldGen.cs:38125-38132`): each cell's full core kill on `rng`, its
/// drops appended. Exposed so a caller can interleave its own
/// `KillTile_PlaySounds`/`KillTile_MakeTileDust` BEFORE each core kill.
pub fn open_door_kill_cut_cells(
    world: &mut World,
    plan: &OpenDoorPlan,
    drops: &mut Vec<ObjectDrop>,
    rng: &mut UnifiedRandom,
) {
    for &(x, y) in &plan.cut_cells {
        if let Some(t) = world.tile(x, y) {
            if t.active()
                && (crate::tileobject::tile_cut(t.kind)
                    || t.kind == 165
                    || crate::tileobject::is_drip_tile(t.kind))
            {
                if let Some(kill) = kill_tile(world, x, y, false, rng) {
                    drops.extend(kill.object_drops);
                }
            }
        }
    }
}

/// The post-sound write half of `WorldGen.OpenDoor` (`WorldGen.cs:38133-
/// 38201`): wiring skips, the 2x3 open-door write with the cached paint/
/// coating, and the trailing 4x4 `TileFrame` walk.
pub fn open_door_commit(
    world: &mut World,
    plan: &OpenDoorPlan,
    wire_skips: Option<&mut Vec<(i32, i32)>>,
) -> bool {
    let (num, num6, num2, num8, cache) = (plan.num, plan.num6, plan.num2, plan.num8, plan.cache);
    // `Wiring.SkipWire` ×6 (:38133-38141) — the `Wiring.running`-gated block;
    // the wired caller collects them through `wire_skips` (the §1 Option
    // seam), the interaction path has no running flood.
    if let Some(skips) = wire_skips {
        for dy in 0..3 {
            skips.push((num6, num + dy));
            skips.push((num6 + 1, num + dy));
        }
    }
    // `SoundEngine.PlaySound(8, i*16, j*16)` (:38143) — app-side, via
    // `TileInteraction::DoorOpened`, BEFORE this write/reframe.
    // The 2x3 open door (:38144-38193): `frameX = num2 + dx*18`, `frameY =
    // num8 + dy*18`, `UseBlockColors(cache)` row by row.
    for dy in 0..3i32 {
        for dx in 0..2i32 {
            let (paint, fullbright, invisible) = cache[dy as usize];
            let t = world.tile_mut(num6 + dx, num + dy).unwrap();
            t.flags |= crate::tile::FLAG_ACTIVE;
            t.kind = 11;
            t.frame_y = (num8 + dy * 18) as i16;
            t.frame_x = (num2 + dx * 18) as i16;
            // `UseBlockColors(cache)` (`:38148-38193`, ED-13): paint + coating.
            t.set_paint(paint);
            if fullbright {
                t.flags |= crate::tile::FLAG_FULLBRIGHT;
            } else {
                t.flags &= !crate::tile::FLAG_FULLBRIGHT;
            }
            touch(world, num6 + dx, num + dy);
            world.set_invisible_block(num6 + dx, num + dy, invisible);
        }
    }
    // The trailing `WorldGen.TileFrame` 4x4 loop (`WorldGen.cs:38194-38200`:
    // x `num6-1..=num6+2`, y `num-1..=num+2`, `resetFrame` default false):
    // door cells keep their frames (frame-important), neighbours re-derive
    // theirs. The cited tail is a bare `TileFrame` walk — `Framing.WallFrame`
    // is NOT part of it (`framing.rs`'s contract), so the tile-only rectangle
    // entry is used and the wall behind the door is left alone (a18-e4-5).
    ensure_frame_important(world, 11);
    framing::reframe_tiles_rect(world, num6 - 1, num - 1, num6 + 2, num + 2);
    true
}

/// `WorldGen.CloseDoor` (`WorldGen.cs:32115-32220`): turns the open door
/// (tile 11) covering `(i, j)` back into the closed door (tile 10) at the
/// hinge column the open frames encode. `forced` skips the `Collision.
/// EmptyTile` occupancy gate (the wired caller, `Wiring.cs:1463`); the
/// interaction path sends `false`. `cell_blocked` is the player/NPC overlap
/// check of `EmptyTile` (`Collision.cs:1359` — with `ignoreTiles: true` the
/// tile check is skipped, entities are not). `wire_skips` collects the
/// `Wiring.SkipWire` cells of the `:32205-32210` block (the caller passes
/// `Some` only while `Wiring.running`; the f11 §1 Option seam, adopted by
/// the research/95 union-exec — the C# skips precede the trailing reframe,
/// which reads no skip state, so collecting them out and inserting after
/// the call is order-identical).
/// `rng` threads the caller's ACTIVE `genRand` stream (W4-g83 contract §2,
/// the [`open_door`] note).
pub fn close_door(
    world: &mut World,
    i: i32,
    j: i32,
    forced: bool,
    cell_blocked: &dyn Fn(i32, i32) -> bool,
    drops: &mut Vec<ObjectDrop>,
    wire_skips: Option<&mut Vec<(i32, i32)>>,
    rng: &mut UnifiedRandom,
) -> bool {
    let Some(tile) = world.tile(i, j) else {
        return false;
    };
    let frame_x = i32::from(tile.frame_x); // :32124
    if tile.kind != 11 {
        return false; // :32126-32129
    }
    // Frame decode (:32130-32143). `num5` is written but never read in the
    // decompile — kept out; `num6` is the closed-door style offset the hinge
    // cell receives.
    let mut num4 = i32::from(tile.frame_y);
    while num4 >= 54 {
        num4 -= 54;
    }
    let mut num6 = 0i32;
    if frame_x >= 72 {
        num6 += 54 * (frame_x / 72);
    }
    let num3 = j - num4 / 18; // :32143 — the door's top row
    // `switch (frameX % 72)` (:32144-32162): which column of the open pair is
    // the hinge (`num2`) and which way the door swung (`num`, only -1 is
    // tested). The C# default case leaves `num = 0`, `num2 = i`.
    let mut num2 = i;
    let mut num = 0i32;
    match frame_x % 72 {
        0 => {
            num2 = i;
            num = 1;
        }
        18 => {
            num2 = i - 1;
            num = 1;
        }
        36 => {
            num2 = i + 1;
            num = -1;
        }
        54 => {
            num2 = i;
            num = -1;
        }
        _ => {}
    }
    let mut num7 = num2; // :32163-32167 — the pair's left column
    if num == -1 {
        num7 = num2 - 1;
    }
    // `Collision.EmptyTile(num2, k, ignoreTiles: true)` (:32168-32177): with
    // `ignoreTiles` the tile check is skipped — only player/NPC overlap can
    // refuse the close (:1359-1378). `forced` (the wired caller,
    // `Wiring.cs:1463`) skips the gate.
    if !forced {
        for k in num3..num3 + 3 {
            if cell_blocked(num2, k) {
                return false;
            }
        }
    }
    // :32178-32181 — the 2x3 open door must be intact, or whatever matches is
    // killed and the close refused.
    if !validate_tile_square(world, num7, num3, 2, 3, 11, drops, rng) {
        return false;
    }
    // The write (:32182-32204): the hinge column becomes the closed door —
    // `frameX = genRand.Next(3) * 18 + num6`, drawn PER row (`:32196` is
    // inside the 2x3 write loop, so a close consumes three `Next(3)`
    // draws) — `frameY` deliberately NOT rewritten (vanilla quirk), and the
    // other column deactivates. ED-12: the active `genRand` stream is the
    // caller's (`rng`), not a constant 0.
    for l in num7..num7 + 2 {
        for m in num3..num3 + 3 {
            let Some(t) = world.tile_mut(l, m) else {
                continue;
            };
            if t.active() && t.kind == 11 {
                if l == num2 {
                    t.kind = 10;
                    // `frameX = genRand.Next(3) * 18 + num6` (`:32196`, ED-12).
                    t.frame_x = (num6 + rng.next_range(0, 3) * 18) as i16;
                } else {
                    t.flags &= !crate::tile::FLAG_ACTIVE;
                }
                touch(world, l, m);
            }
        }
    }
    // `Wiring.SkipWire` ×3 (:32205-32210) — the `Wiring.running`-gated block;
    // the wired caller collects them through `wire_skips` (the §1 Option
    // seam), the interaction path has no running flood.
    if let Some(skips) = wire_skips {
        for dy in 0..3i32 {
            skips.push((num2, num3 + dy));
        }
    }
    // The trailing `WorldGen.TileFrame` 3x4 loop (`WorldGen.cs:32211-32217`:
    // x `num2-1..=num2+1`, y `num3-1..=num3+2`, `resetFrame` default false) —
    // a bare `TileFrame` walk, no `Framing.WallFrame` (`framing.rs`'s
    // contract), so the tile-only rectangle entry: the wall behind the door
    // is not re-autotiled and keeps its paint/coating (a18-e4-5).
    ensure_frame_important(world, 10);
    framing::reframe_tiles_rect(world, num2 - 1, num3 - 1, num2 + 1, num3 + 2);
    // `SoundEngine.PlaySound(9, i*16, j*16)` (:32218) — app-side, via
    // `TileInteraction::DoorClosed`.
    true
}

/// The verdict of the read-only door twins ([`open_door_would_succeed`],
/// [`close_door_would_succeed`], [`shift_tall_gate_would_succeed`], a18-e4-2).
/// The C# town arms call the real `WorldGen.OpenDoor`/`CloseDoor`/
/// `ShiftTallGate` INLINE (`NPC.cs:54049-54073` etc.), so the
/// `ValidateTileSquareIsActiveAndOfType` cleanup kills run even when the
/// toggle then refuses. The adapter records the op for [`CleanupOnly`] too;
/// only [`Refused`] (a pre-validate gate) means the real body never touches
/// the world.
///
/// [`CleanupOnly`]: DoorPrediction::CleanupOnly
/// [`Refused`]: DoorPrediction::Refused
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DoorPrediction {
    /// A refusing gate (kind / lock / entity / edge / blocker) stops the
    /// real body before its first world write.
    Refused,
    /// The gates pass but the intact-square check fails: the real body kills
    /// every matching cell of the mismatching square (drops collected) and
    /// returns `false`.
    CleanupOnly,
    /// The real body runs the toggle.
    Succeeds,
}

/// Read-only `WorldGen.ValidateTileSquareIsActiveAndOfType`
/// (`WorldGen.cs:38294-38341`): `true` when every cell is in-world, active
/// and of `kind`. The mutating [`validate_tile_square`] additionally kills
/// every matching cell of a mismatching square (with its drops).
///
/// The prediction is NOT free of the cleanup: the town-NPC adapter
/// (`crate::npc_ai_town`'s `PredictedTownDoors`) records a door op whenever
/// the pre-validate gates pass ([`DoorPrediction::CleanupOnly`] included), so
/// `apply_town_door_ops` always runs the real body and its
/// `ValidateTileSquareIsActiveAndOfType` kills are replayed (a18-e4-2).
fn square_is_active_and_of_kind(world: &World, x: i32, y: i32, width: i32, height: i32, kind: u16) -> bool {
    for i in 0..width {
        for jj in 0..height {
            let (cx, cy) = (x + i, y + jj);
            if !world.in_bounds(cx, cy) {
                return false;
            }
            if !world.tile(cx, cy).is_some_and(|t| t.active() && t.kind == kind) {
                return false;
            }
        }
    }
    true
}

/// The read-only twin of [`open_door`] — the town-NPC arm calls
/// `WorldGen.OpenDoor` INLINE (`NPC.cs:54049-54073`) while it only holds
/// `&World`, so the port's adapter predicts the result here and applies the
/// mutation right after the arm returns (the `TownDoorOps` seam). Every
/// gate the real body tests before its first write is mirrored exactly; the
/// cleanup kills of the real body are side effects the apply pass performs —
/// so a broken square answers [`DoorPrediction::CleanupOnly`], never
/// `Refused` (a18-e4-2).
pub fn open_door_would_succeed(world: &World, i: i32, j: i32, direction: i32) -> DoorPrediction {
    let Some(tile) = world.tile(i, j) else {
        return DoorPrediction::Refused;
    };
    if tile.kind != 10 || is_locked_door(tile) {
        return DoorPrediction::Refused; // :38066-38073
    }
    // The frame decode (:38074-38088) — only the row matters to the gates.
    let mut num3 = i32::from(tile.frame_y);
    while num3 >= 54 {
        num3 -= 54;
    }
    let num = j - num3 / 18;
    let (num6, num7) = if direction == -1 {
        (i - 1, i - 1) // :38106-38112
    } else {
        (i, i + 1) // :38112-38116
    };
    // The real body's order (C# `OpenDoor` :38090-38124, mirrored by the
    // port's `open_door`): the validate (which kills a mismatching square),
    // THEN the port's fail-neutral edge guard (C# has no bounds guard), THEN
    // the blocker scan — so a mismatching square is `CleanupOnly` whatever
    // the blockers hold (a18-e4-2). An out-of-world square is C#'s
    // `ValidateTileSquareIsActiveAndOfType` InWorld head (:38303-38306):
    // `false` with no kills, so `Refused`.
    if !(0..3).all(|dy| world.in_bounds(i, num + dy)) {
        return DoorPrediction::Refused;
    }
    if !square_is_active_and_of_kind(world, i, num, 1, 3, 10) {
        return DoorPrediction::CleanupOnly; // :38090-38093 — the real call kills
    }
    if !world.in_bounds(num6, num) || !world.in_bounds(num6 + 1, num + 2) {
        return DoorPrediction::Refused; // port edge guard (deviation; no C# gate)
    }
    for k in num..num + 3 {
        // The real body's `if let Some(t)` treats an out-of-world cell as no
        // blocker.
        let Some(t) = world.tile(num7, k) else {
            continue;
        };
        if t.active()
            && !crate::tileobject::tile_cut(t.kind)
            && t.kind != 165
            && !crate::tileobject::is_drip_tile(t.kind)
        {
            return DoorPrediction::Refused; // :38117-38124
        }
    }
    DoorPrediction::Succeeds
}

/// The read-only twin of [`close_door`] — see [`open_door_would_succeed`].
/// Mirrors the frame decode + the entity gate + the intact 2×3 pair
/// (`:32124-32181`); the real call re-runs them before the write.
pub fn close_door_would_succeed(
    world: &World,
    i: i32,
    j: i32,
    cell_blocked: &dyn Fn(i32, i32) -> bool,
) -> DoorPrediction {
    let Some(tile) = world.tile(i, j) else {
        return DoorPrediction::Refused;
    };
    if tile.kind != 11 {
        return DoorPrediction::Refused; // :32126-32129
    }
    let frame_x = i32::from(tile.frame_x);
    let mut num4 = i32::from(tile.frame_y);
    while num4 >= 54 {
        num4 -= 54;
    }
    let num3 = j - num4 / 18;
    let (mut num2, mut num) = (i, 0i32);
    match frame_x % 72 {
        0 => {
            num2 = i;
            num = 1;
        }
        18 => {
            num2 = i - 1;
            num = 1;
        }
        36 => {
            num2 = i + 1;
            num = -1;
        }
        54 => {
            num2 = i;
            num = -1;
        }
        _ => {}
    }
    let num7 = if num == -1 { num2 - 1 } else { num2 };
    // The real body's order (:32168-32181): the entity gate, THEN the
    // validate — a broken 2×3 pair is `CleanupOnly` (the real call kills).
    for k in num3..num3 + 3 {
        if cell_blocked(num2, k) {
            return DoorPrediction::Refused; // :32168-32177
        }
    }
    if !square_is_active_and_of_kind(world, num7, num3, 2, 3, 11) {
        return DoorPrediction::CleanupOnly; // :32178-32181 — the real call kills
    }
    DoorPrediction::Succeeds
}

/// The read-only twin of [`shift_tall_gate`] — see
/// [`open_door_would_succeed`]. Mirrors the source-kind gate, the style/row
/// decode, the intact source square and the entity-free rows
/// (`WorldGen.cs:52254-52292`).
pub fn shift_tall_gate_would_succeed(
    world: &World,
    x: i32,
    y: i32,
    closing: bool,
    cell_blocked: &dyn Fn(i32, i32) -> bool,
) -> DoorPrediction {
    let source: u16 = if closing { 389 } else { 388 };
    let Some(tile) = world.tile(x, y) else {
        return DoorPrediction::Refused;
    };
    if tile.kind != source {
        return DoorPrediction::Refused; // :52256-52262
    }
    let style = i32::from(tile.frame_x) / 18;
    let Some(base) = crate::tileobject::def_for_tile(388) else {
        return DoorPrediction::Refused;
    };
    // `:52263-52274` — the 2-arg `GetTileData(388, point.X)` decode (alternate 0);
    // the twin must match the real body's style/alternate row walk
    // (a18-e3-3), or the prediction disagrees with the apply pass.
    let Some(data) = crate::tileobject::get_tile_data(base, style, 0) else {
        return DoorPrediction::Refused;
    };
    let full_h = data.coordinate_full_height();
    if full_h <= 0 {
        return DoorPrediction::Refused;
    }
    let mut row = 0usize;
    let mut num2 = i32::from(tile.frame_y) % full_h;
    while row < data.coordinate_heights.len() && num2 - data.coordinate_heights[row] >= 0 {
        num2 -= data.coordinate_heights[row];
        row += 1;
    }
    let gy = y - row as i32;
    // The real body's order (:52275-52292): the validate, THEN the entity
    // rows — a broken source square is `CleanupOnly` (the real call kills).
    if !square_is_active_and_of_kind(world, x, gy, data.width, data.height, source) {
        return DoorPrediction::CleanupOnly; // :52275-52278 — the real call kills
    }
    for k in 0..data.height {
        if cell_blocked(x, gy + k) {
            return DoorPrediction::Refused; // :52286-52292
        }
    }
    DoorPrediction::Succeeds
}

/// `WorldGen.ValidateTileSquareIsActiveAndOfType` (`WorldGen.cs:38294-38341`):
/// `true` when every cell of the `width`×`height` square at `(x, y)` is
/// active and of `kind`. Otherwise every matching cell is `KillTile`d (full
/// cascade — drops collected) and `false` returned; an out-of-world square
/// returns `false` without killing (`WorldGen.InWorld`, `:9688`).
/// `pub`: the campfire light toggle (`wiring::try_toggle_light`) shares it.
pub fn validate_tile_square(
    world: &mut World,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    kind: u16,
    drops: &mut Vec<ObjectDrop>,
    rng: &mut UnifiedRandom,
) -> bool {
    // :38297-38318 — an out-of-world square refuses without killing
    // (`WorldGen.InWorld`); a mismatched cell marks the square dirty.
    let mut mismatch = false;
    'check: for i in 0..width {
        for jj in 0..height {
            let (cx, cy) = (x + i, y + jj);
            if !world.in_bounds(cx, cy) {
                return false;
            }
            if !world.is_active(cx, cy) || world.tile(cx, cy).is_some_and(|t| t.kind != kind) {
                mismatch = true;
                break 'check;
            }
        }
    }
    if mismatch {
        // :38319-38339 — every active matching cell dies with a full
        // `KillTile` (default flags — the cascade runs, drops are collected).
        for i in 0..width {
            for jj in 0..height {
                let (cx, cy) = (x + i, y + jj);
                if world.is_active(cx, cy) && world.tile(cx, cy).is_some_and(|t| t.kind == kind) {
                    if let Some(kill) = kill_tile(world, cx, cy, false, rng) {
                        drops.extend(kill.object_drops);
                    }
                }
            }
        }
        return false;
    }
    true
}

/// Mirrors `Main.tileFrameImportant[type]` for the door kind a toggle writes
/// (`Main.cs:7637-7638` — a boot-time static both door tiles carry; `place`
/// mirrors the same flag for its own def, `tileobject.rs` DW-1.3, and the
/// toggle switches kinds under the same guarantee).
fn ensure_frame_important(world: &mut World, kind: u16) {
    if world.frame_important.len() <= kind as usize {
        world
            .frame_important
            .resize(crate::tiledata::TILE_COUNT, false);
    }
    world.frame_important[kind as usize] = true;
}

/// `WorldGen.IsLockedDoor` (`WorldGen.cs:69947-69954`): the golden-door
/// frames (tile 10, `frameY` 594-646, `frameX` < 54). The wooden door never
/// matches; `OpenDoor` calls it, and the tile-use unlock arm reads the
/// indexed overload (`:69942-69945`, W4-g24).
pub fn is_locked_door(tile: &Tile) -> bool {
    tile.kind == 10 && (594..=646).contains(&tile.frame_y) && tile.frame_x < 54
}

/// The indexed `IsLockedDoor(x, y)` overload (`WorldGen.cs:69942-69945`):
/// an out-of-world cell reads false (the C# `Main.tile` read would throw;
/// the tile-use caller only reaches it with an active in-world cell).
pub fn is_locked_door_at(world: &World, x: i32, y: i32) -> bool {
    world.tile(x, y).is_some_and(is_locked_door)
}

fn liquid_flags(flags: u8) -> u8 {
    use crate::tile::{FLAG_LIQUID_HONEY, FLAG_LIQUID_LAVA, FLAG_LIQUID_SHIMMER};
    flags & (FLAG_LIQUID_LAVA | FLAG_LIQUID_HONEY | FLAG_LIQUID_SHIMMER)
}

/// Marks the cell as changed for the caches (`World::revision`, chunk occupancy).
fn touch(world: &mut World, x: i32, y: i32) {
    world.revision = world.revision.wrapping_add(1);
    world.mark_chunk(x, y);
}

/// `WorldGen.SolidTileNoAttach(i, j)` (`WorldGen.cs:71272-71289`): active,
/// solid, NOT `tileNoAttach`, flat (`slope == 0`, not half brick), not
/// actuated. An out-of-world cell reads FALSE: the C# `Main.tile[i, j]` index
/// throws and the `catch` (`:71285-71287`) falls through to `return false`
/// (`:71288`). The null arm (`:71276-71279`) is an in-bounds null slot, which
/// the dense Rust tile storage has no counterpart of (c2977). The torch
/// placement support gate reads it (`Player.cs:41513-41537`).
pub fn solid_tile_no_attach(world: &World, x: i32, y: i32) -> bool {
    world.tile(x, y).is_some_and(|t| {
        t.active()
            && crate::tiledata::TILE_SOLID.has(t.kind)
            && !crate::torch::no_attach_pub(t.kind)
            && t.slope() == 0
            && !t.half_brick()
            && !t.inactive()
    })
}

fn after_edit(world: &mut World, x: i32, y: i32) -> Vec<crate::torch::TorchKill> {
    after_edit_with(world, x, y, true)
}

/// [`after_edit`] with the C# `SquareTileFrame(i, j, resetFrame)` flag
/// threaded (`WorldGen.cs:81694-81705`): the exact 3x3 nine-`TileFrame`
/// walk (reset only at the centre). Most edits run the default
/// `resetFrame: true`, but the actuation/lily-pad move tails call
/// `SquareTileFrame(..., resetFrame: false)` (`Wiring.cs:3217`/`:3228`,
/// `WorldGen.cs:59262`/`:59286`) - the centre tile/wall variant must be
/// reused, not re-rolled. B3-13.
fn after_edit_with(world: &mut World, x: i32, y: i32, reset: bool) -> Vec<crate::torch::TorchKill> {
    world.recompute_column_surface(x);
    // `SquareTileFrame` (`WorldGen.cs:81694-81705`) is the TILE walk only;
    // `Framing.WallFrame` belongs to the separate `SquareWallFrame`
    // (`:81707-81718`). A tile edit therefore must not re-autotile the wall
    // behind the cell (the vine/seaweed/support arms keep the mini-cave
    // wall frame; `edit/wall.rs` calls `reframe_area` for its own wall
    // writes).
    framing::reframe_tiles_area(world, x, y, 1, reset)
}

/// The 3×3-only tail alias: `WorldGen.SquareTileFrame` is exactly nine
/// `TileFrame` calls (`WorldGen.cs:81694-81705`), the same walk as
/// [`after_edit_with`] (radius 1). Kept for the callers that name the 3×3
/// explicitly (`paintCoatTile`, `WorldGen.cs:44591`/`:44606` — a18-ptx1-2).
fn after_edit_3x3(world: &mut World, x: i32, y: i32) -> Vec<crate::torch::TorchKill> {
    after_edit_3x3_with(world, x, y, false)
}

/// [`after_edit_3x3`] with the C# `SquareTileFrame(i, j, resetFrame)` flag
/// threaded: the radius-1 (3x3) tile-only tail matching `WorldGen.SquareTileFrame`'s
/// nine `TileFrame` calls (`WorldGen.cs:81694-81705`) for reset=true callers.
fn after_edit_3x3_with(
    world: &mut World,
    x: i32,
    y: i32,
    reset: bool,
) -> Vec<crate::torch::TorchKill> {
    world.recompute_column_surface(x);
    framing::reframe_tiles_area(world, x, y, 1, reset)
}


// Gate merge (i31 ⨉ i42): the i42 torch-flatten copies of
// `WorldGen.SlopeTile`/`CanPoundTile` are folded into the i31
// `edit::hammer` canonical family (`slope_tile(world, x, y, 0, false,
// chest_gate)` — the full `:80768-80803` form incl. the `SquareTileFrame`
// cascade; the i42 copy's bare `reframe_area` was the placement-route
// slice). The torch flatten's caller (`flatten_torch_supports`) passes the
// real chest gate and keeps its app-side Dig cue.

#[cfg(test)]
mod tests {
    #![allow(non_snake_case)] // DW-IDs are part of the test names (traceability)
    use super::*;
    use crate::tile::FLAG_ACTIVE;

    // W4-g83: the edit entries thread the caller's ACTIVE genRand stream
    // (the door ops' cleanup KillTile framing dispatch). The witnesses pin
    // door state/drops, not streams — a fresh seed-0 stream per call.
    pub(super) fn rng() -> UnifiedRandom {
        UnifiedRandom::new(0)
    }

    pub(super) fn ground_world() -> World {
        let mut w = World::new("t".into(), 32, 32);
        w.frame_important = vec![false; 754];
        for x in 0..32 {
            for y in 20..32 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.compute_column_surface();
        w.compute_chunks();
        w
    }

    /// c2977 — `WorldGen.SolidTileNoAttach` (`WorldGen.cs:71272-71289`): the
    /// out-of-world `Main.tile[i, j]` read throws and the `catch`
    /// (`:71285-71287`) falls through to `return false` (`:71288`). Only an
    /// in-bounds active solid (not `tileNoAttach`, flat, not actuated) is
    /// `true`.
    #[test]
    fn c2977_solid_tile_no_attach_reads_false_out_of_world() {
        let mut w = object_world(); // 40x40, kind-1 stone floor at y = 20
        assert!(solid_tile_no_attach(&w, 10, 20), "active flat stone");
        assert!(!solid_tile_no_attach(&w, 10, 19), "air");
        for (x, y) in [(-1, 20), (40, 20), (10, -1), (10, 40)] {
            assert!(!solid_tile_no_attach(&w, x, y), "out of world ({x}, {y})");
        }
        w.tile_mut(10, 20).unwrap().set_slope(1);
        assert!(!solid_tile_no_attach(&w, 10, 20), "sloped");
        w.tile_mut(10, 20).unwrap().set_slope(0);
        w.tile_mut(10, 20).unwrap().flags &= !FLAG_ACTIVE;
        assert!(!solid_tile_no_attach(&w, 10, 20), "inactive");
    }

    /// W4-g24 — `WorldGen.UnlockDoor` (`WorldGen.cs:38015-38044`): the
    /// column walk finds the frameY-594 top from ANY of the three rows and
    /// shifts all three `+54`; a wooden door (frameY < 594) aborts with no
    /// write, and the returned top anchors the app's middle-row Unlock cue.
    #[test]
    fn w4_g24_unlock_door_walks_to_the_locked_top_and_shifts() {
        let mut w = object_world();
        // The locked golden door at column 10, rows 17-19 (frameY 594/612/630).
        set_object_cell(&mut w, 10, 17, 10, 0, 594);
        set_object_cell(&mut w, 10, 18, 10, 0, 612);
        set_object_cell(&mut w, 10, 19, 10, 0, 630);
        assert!(is_locked_door(w.tile(10, 19).unwrap()));
        // A click on the BOTTOM row walks up two cells to the 594 top.
        assert_eq!(unlock_door(&mut w, 10, 19), Some(17));
        assert_eq!(w.tile(10, 17).unwrap().frame_y, 648);
        assert_eq!(w.tile(10, 18).unwrap().frame_y, 666);
        assert_eq!(w.tile(10, 19).unwrap().frame_y, 684);
        // The unlocked frames are no longer locked (`:69949-69951`'s band).
        assert!(!is_locked_door(w.tile(10, 17).unwrap()));
        // A second call finds no 594 top — the walk aborts, nothing shifts.
        assert_eq!(unlock_door(&mut w, 10, 17), None);
        assert_eq!(w.tile(10, 17).unwrap().frame_y, 648);
        // The wooden door (frameY 0-36) aborts on the first step down.
        let mut w2 = object_world();
        set_object_cell(&mut w2, 10, 17, 10, 0, 0);
        set_object_cell(&mut w2, 10, 18, 10, 0, 18);
        set_object_cell(&mut w2, 10, 19, 10, 0, 36);
        assert_eq!(unlock_door(&mut w2, 10, 19), None);
        assert_eq!(w2.tile(10, 19).unwrap().frame_y, 36);
        // An empty cell answers None (`:38018-38021`).
        assert_eq!(unlock_door(&mut w2, 20, 10), None);
    }

    /// W4-g24 — `WorldGen.ShiftTrapdoor` (`WorldGen.cs:51976-52127`): the
    /// 2x2 open (386) flips to the 2x1 closed (387) on the X==0 arm (the
    /// bottom row becomes the closed pair, the top row clears), the cue at
    /// the 2x2 centre; the reverse flip writes the 2x2 with the above/below
    /// sheet halves and carries the closed cells' paint.
    #[test]
    fn w4_g24_trapdoor_flips_both_ways_with_the_arm_cues() {
        let mut w = object_world();
        // The open 2x2 at (10, 18)-(11, 19), style 0 (frameX 0/18, frameY
        // 0/18 — the X==0 arm: frameX/36 == 0).
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            set_object_cell(&mut w, 10 + dx, 18 + dy, 386, (dx * 18) as i16, (dy * 18) as i16);
        }
        // The open 387's `CheckTrapDoor` side anchors: the trailing
        // `TileFrame` tears an anchorless trapdoor down (`WorldGen.cs:52144`).
        set_active(&mut w, 9, 19, 1);
        set_active(&mut w, 12, 19, 1);
        let free = |_: i32, _: i32| false;
        // Close (player_above = true → the door closes below): the bottom
        // row (y 19) becomes 387, the top row (y 18) clears.
        let (res, cue) = shift_trapdoor(&mut w, 10, 18, true, -1, &free, &mut rng());
        assert!(res.shifted);
        assert_eq!(cue, Some((10 * 16 + 16, 18 * 16 + 16)), "the 2x2 centre");
        assert_eq!(w.tile(10, 19).unwrap().kind, 387);
        assert_eq!(w.tile(11, 19).unwrap().kind, 387);
        assert!(!w.tile(10, 18).unwrap().active(), "the top row cleared");
        // Re-open from the closed pair (player_above = true → the 2x2 grows
        // DOWN, rows 19-20; frameX carries the +36 above-half). The C# close
        // branch's destination-row gate (`:52078-52085`) refuses an active
        // non-cut cell, so the two floor cells the 2x2 will occupy are cleared
        // first (a downward flip into the stone floor is unreachable in play).
        for x in [10i32, 11] {
            let i = w.index(x, 20);
            w.tiles[i] = Tile::default();
        }
        // a18-e5-1 — the `BlockColorAndCoating` carry is only observable when
        // the closed cells carry a non-zero cache: the re-open reads each
        // column's closed cell (`:52105`) and writes it onto BOTH rows
        // of the 2x2. Paint + Glow + Echo, one per column.
        w.tile_mut(10, 19).unwrap().set_paint(7);
        w.tile_mut(10, 19).unwrap().flags |= crate::tile::FLAG_FULLBRIGHT;
        w.tile_mut(11, 19).unwrap().set_paint(9);
        w.set_invisible_block(11, 19, true);
        let (res, cue) = shift_trapdoor(&mut w, 10, 19, true, -1, &free, &mut rng());
        assert!(res.shifted);
        assert_eq!(cue, Some((10 * 16 + 16, 19 * 16)));
        assert_eq!(w.tile(10, 19).unwrap().kind, 386);
        assert_eq!(w.tile(10, 19).unwrap().frame_x, 36, "the above half");
        assert_eq!(w.tile(10, 20).unwrap().kind, 386);
        assert_eq!(w.tile(11, 20).unwrap().frame_x, 36 + 18);
        // The closed cell's paint/coating lands on its whole column, the new
        // bottom row included (`UseBlockColors` per column, `:52102-52115`).
        assert_eq!(w.tile(10, 19).unwrap().paint(), 7, "column 0 paint");
        assert_eq!(w.tile(10, 20).unwrap().paint(), 7, "column 0 bottom paint");
        assert!(
            w.tile(10, 20).unwrap().fullbright_block(),
            "column 0 Glow carry"
        );
        assert_eq!(w.tile(11, 19).unwrap().paint(), 9, "column 1 paint");
        assert_eq!(w.tile(11, 20).unwrap().paint(), 9, "column 1 bottom paint");
        assert!(w.invisible_block(11, 20), "column 1 Echo carry");
        // The wrong-kind fall-through refuses with the 9 cue at the cell.
        let mut w2 = object_world();
        set_active(&mut w2, 10, 18, 1);
        let (res, cue) = shift_trapdoor(&mut w2, 10, 18, true, -1, &free, &mut rng());
        assert!(!res.shifted);
        assert!(cue.is_none());
        assert_eq!(res.refuse_cue, Some((10 * 16, 18 * 16)));
        // An entity in the closing row refuses the close (no cue — the
        // in-arm return, not the fall-through).
        let mut w3 = object_world();
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            set_object_cell(&mut w3, 10 + dx, 18 + dy, 386, (dx * 18) as i16, (dy * 18) as i16);
        }
        let blocked = |x: i32, y: i32| (x, y) == (10, 19);
        let (res, cue) = shift_trapdoor(&mut w3, 10, 18, true, -1, &blocked, &mut rng());
        assert!(!res.shifted);
        assert!(cue.is_none());
        assert!(res.refuse_cue.is_none(), "the in-arm refuse is silent");
        assert_eq!(w3.tile(10, 19).unwrap().kind, 386, "nothing shifted");
    }

    /// W4-g24 — `WorldGen.ShiftTallGate` (`WorldGen.cs:52254-52307`): the
    /// 1x5 column flips 388↔389 from ANY member row (the CoordinateHeights
    /// row walk), frames kept; the cue at the second-row centre; an entity
    /// in any row refuses unless forced.
    #[test]
    fn w4_g24_tall_gate_flips_from_any_row_and_gates_on_entities() {
        let mut w = object_world();
        // The closed gate at column 10, rows 14-18. The 5 CoordinateHeights
        // [18,16,16,16,18] (`TileObjectData.cs:2301`; tiles 388/389 at
        // `:2323-2325`) stride by `height + CoordinatePadding` (2 px) in
        // `TileObject.Place` (`tileobject.rs:2120`), so the real placement grid
        // is 0/20/38/56/74 (full height 94 = 84 + 5*2) — not the raw
        // height prefix (a18-e5-3).
        let fys = [0i16, 20, 38, 56, 74];
        for (row, fy) in fys.iter().enumerate() {
            set_object_cell(&mut w, 10, 14 + row as i32, 388, 0, *fy);
        }
        // `CheckTallGate`'s top/bottom `SolidTile` anchors (`WorldGen.cs:52221`):
        // the trailing `TileFrame` tears an anchorless gate down.
        set_active(&mut w, 10, 13, 1);
        set_active(&mut w, 10, 19, 1);
        let free = |_: i32, _: i32| false;
        // A click on the MIDDLE row (16, frameY 38) walks up two rows.
        let (res, cue) = shift_tall_gate(&mut w, 10, 16, false, false, &free, &mut rng());
        assert!(res.shifted);
        assert_eq!(cue, Some((10 * 16 + 16, 14 * 16 + 16)));
        for row in 0..5 {
            let t = w.tile(10, 14 + row).unwrap();
            assert_eq!(t.kind, 389, "row {row} flipped");
            assert_eq!(t.frame_y, fys[row as usize], "the frame kept");
        }
        // The reverse (closing) flips back.
        let (res, _) = shift_tall_gate(&mut w, 10, 14, true, false, &free, &mut rng());
        assert!(res.shifted);
        assert_eq!(w.tile(10, 18).unwrap().kind, 388);
        // An entity in the top row refuses; forced skips the gate.
        let blocked = |x: i32, y: i32| (x, y) == (10, 14);
        let (res, cue) = shift_tall_gate(&mut w, 10, 16, false, false, &blocked, &mut rng());
        assert!(!res.shifted);
        assert!(cue.is_none());
        let (res, _) = shift_tall_gate(&mut w, 10, 16, false, true, &blocked, &mut rng());
        assert!(res.shifted, "forced skips the entity gate");
    }

    /// Wall 350 (`WallID.UnbreakableBlockWall`, `WallID.cs:769`) is refused by
    /// the PLAYER gates, not by the two edit primitives. `Player.CanPlayerSmashWall`
    /// head-returns false on 350 (`Player.cs:46396-46399`) and the app's hammer
    /// tick consults it (`world_sim/editing.rs:2035`), so a player can never
    /// hammer it. `WorldGen.KillWall` itself has NO 350 test — its only wall
    /// guard is `wall <= 0` (`WorldGen.cs:60977-60980`) — so a direct call
    /// breaks 350 like any other wall (A18-w1-4; the old fold of the caller's
    /// gate into `kill_wall` was dropped). Both halves are pinned here.
    #[test]
    fn unbreakable_wall_blocks_wall_and_tile_edits() {
        let mut w = ground_world();
        let i = w.index(10, 15);
        w.tiles[i].wall = WALL_UNBREAKABLE;
        w.compute_chunks();
        assert!(
            !can_player_smash_wall(&w, 10, 15),
            "the hammer gate refuses wall 350"
        );
        // The primitive is the C# `WorldGen.KillWall`, which is ungated.
        assert_eq!(
            break_wall(&mut w, 10, 15),
            Some(WALL_UNBREAKABLE),
            "direct KillWall has no 350 test"
        );
        assert_eq!(w.tile(10, 15).unwrap().wall, 0, "the primitive removed it");
        // A tile in front of the wall: `WorldGen.KillTile` itself has NO
        // wall-350 test — head is only the bounds guard + `!tile.active()`
        // (`WorldGen.cs:64145-64160`) then `CheckTileBreakability`
        // (`:64165`, whose body `:62980-63067` has no wall check either), so a
        // direct kill succeeds and the wall survives the tail rebuild
        // (`tile.type = 0; tile.inActive(false); SquareTileFrame(i, j)`,
        // `:64546-64548`). The wall-350 refusal lives in `CanKillTile`
        // (`:62835-62842`, the pick gate) and `IsTileReplaceable` (`:62941`),
        // not in `KillTile` (B3-20/21). The port mirrors that:
        // `remove_tile`/`kill_tile` ungated, `can_kill_tile` gated.
        let i = w.index(10, 20);
        w.tiles[i].wall = WALL_UNBREAKABLE;
        w.compute_chunks();
        assert!(
            !can_kill_tile(&w, 10, 20, |_, _| false),
            "CanKillTile refuses wall 350"
        );
        assert!(
            kill_tile(&mut w, 10, 20, true, &mut rng()).is_some(),
            "KillTile itself is ungated and removes the tile"
        );
        assert!(!w.tile(10, 20).unwrap().active(), "the tile is gone");
        assert_eq!(
            w.tile(10, 20).unwrap().wall,
            WALL_UNBREAKABLE,
            "the unbreakable wall survives the tile kill"
        );
        assert!(
            !can_player_smash_wall(&w, 10, 20),
            "the hammer gate still refuses the exposed 350"
        );
        assert_eq!(
            break_wall(&mut w, 10, 20),
            Some(WALL_UNBREAKABLE),
            "direct KillWall removes the surviving 350"
        );
        assert_eq!(w.tile(10, 20).unwrap().wall, 0);
    }

    // ---- W4-g79: the paint/coating world writes ----------------------------

    /// `WorldGen.paintTile` (`WorldGen.cs:44548-44570`): an active tile takes
    /// the colour; a same-colour repaint and an inactive cell refuse.
    #[test]
    fn w4_g79_paint_tile_writes_the_colour_and_refuses_a_repaint() {
        let mut w = ground_world();
        assert!(paint_tile(&mut w, 10, 20, 1), "the unpainted floor takes Red");
        assert_eq!(w.tile(10, 20).unwrap().paint(), 1);
        assert!(!paint_tile(&mut w, 10, 20, 1), "the same colour refuses");
        assert!(paint_tile(&mut w, 10, 20, 30), "Negative over Red lands");
        assert_eq!(w.tile(10, 20).unwrap().paint(), 30);
        // An inactive cell (above the floor) refuses.
        assert!(!paint_tile(&mut w, 10, 15, 1));
    }

    /// `WorldGen.paintWall` (`WorldGen.cs:44668-44690`): a walled cell takes
    /// the colour; a wall-less cell and a same-colour repaint refuse.
    #[test]
    fn w4_g79_paint_wall_writes_the_colour_and_needs_a_wall() {
        let mut w = ground_world();
        let i = w.index(10, 15);
        w.tiles[i].wall = 4;
        assert!(paint_wall(&mut w, 10, 15, 9), "the wood wall takes Blue");
        assert_eq!(w.wall_paint(10, 15), 9);
        assert!(!paint_wall(&mut w, 10, 15, 9), "the same colour refuses");
        // A wall-less cell refuses even when active.
        assert!(!paint_wall(&mut w, 10, 20, 1));
    }

    /// `WorldGen.paintCoatTile` (`WorldGen.cs:44572-44618`): the Glow (1) and
    /// Echo (2) bits set once, the clear (0) arm needs at least one bit, and an
    /// unknown id refuses. The Glow bit rides the tile flag, the Echo bit the
    /// extras byte.
    #[test]
    fn w4_g79_paint_coat_tile_sets_glow_and_echo_then_clears() {
        let mut w = ground_world();
        assert!(paint_coat_tile(&mut w, 10, 20, 1, &mut rng()), "Glow lands");
        assert!(w.tile(10, 20).unwrap().fullbright_block());
        assert!(!paint_coat_tile(&mut w, 10, 20, 1, &mut rng()), "Glow already set refuses");
        assert!(paint_coat_tile(&mut w, 10, 20, 2, &mut rng()), "Echo lands beside Glow");
        assert!(w.invisible_block(10, 20));
        assert!(paint_coat_tile(&mut w, 10, 20, 0, &mut rng()), "the clear arm takes both");
        assert!(!w.tile(10, 20).unwrap().fullbright_block());
        assert!(!w.invisible_block(10, 20));
        assert!(!paint_coat_tile(&mut w, 10, 20, 0, &mut rng()), "nothing left to clear");
        assert!(!paint_coat_tile(&mut w, 10, 20, 3, &mut rng()), "an unknown id refuses");
        // An inactive cell refuses every id.
        assert!(!paint_coat_tile(&mut w, 10, 15, 1, &mut rng()));
    }

    /// `WorldGen.paintCoatWall` (`WorldGen.cs:44620-44666`): the wall's Glow
    /// and Echo bits set once and clear together; a wall-less cell refuses.
    #[test]
    fn w4_g79_paint_coat_wall_sets_glow_and_echo_then_clears() {
        let mut w = ground_world();
        let i = w.index(10, 15);
        w.tiles[i].wall = 4;
        assert!(paint_coat_wall(&mut w, 10, 15, 1), "Glow lands on the wall");
        assert!(w.fullbright_wall(10, 15));
        assert!(!paint_coat_wall(&mut w, 10, 15, 1), "Glow already set refuses");
        assert!(paint_coat_wall(&mut w, 10, 15, 2), "Echo lands beside Glow");
        assert!(w.invisible_wall(10, 15));
        assert!(paint_coat_wall(&mut w, 10, 15, 0), "the clear arm takes both");
        assert!(!w.fullbright_wall(10, 15));
        assert!(!w.invisible_wall(10, 15));
        assert!(!paint_coat_wall(&mut w, 10, 15, 0), "nothing left to clear");
        // A wall-less cell refuses.
        assert!(!paint_coat_wall(&mut w, 10, 20, 1));
    }

    // ---- Phase 2 (DW-2.1 / DW-2.4): the item-use placement route -----------

    /// 40x40 world with a stone floor at y = 20 — deep enough inside the world
    /// for `CanPlace`'s 5-tile edge margin (`TileObject.cs:215`).
    pub(super) fn object_world() -> World {
        let mut w = World::new("t".into(), 40, 40);
        w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        for x in 0..40 {
            let i = w.index(x, 20);
            w.tiles[i] = Tile {
                kind: 1,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        w.compute_column_surface();
        w.compute_chunks();
        w
    }

    /// `object_world` plus a stone ceiling at y = 16 — a 3-tall doorway
    /// opening (rows 17..=19) for the door tests.
    pub(super) fn doorway_world() -> World {
        let mut w = object_world();
        for x in 0..40 {
            let i = w.index(x, 16);
            w.tiles[i] = Tile {
                kind: 1,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        w.compute_column_surface();
        w.compute_chunks();
        w
    }

    pub(super) fn set_active(w: &mut World, x: i32, y: i32, kind: u16) {
        let i = w.index(x, y);
        w.tiles[i] = Tile {
            kind,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
    }

    #[test]
    fn the_candle_toggle_flips_the_lit_frame() {
        // `Player.cs:32679-32691`: `frameX += (frameX > 0) ? -18 : 18`.
        let mut w = object_world();
        assert!(place_item_tile(&mut w, 10, 19, 14, 0, 1));
        assert!(place_item_tile(&mut w, 11, 17, 33, 0, 1));
        assert_eq!(w.tile(11, 17).unwrap().frame_x, 0);
        let blocked = |_: i32, _: i32| false;
        let hit = interact_at(&mut w, 11, 17, 1, &blocked, &mut rng());
        assert!(matches!(hit, TileInteraction::CandleToggled));
        assert_eq!(w.tile(11, 17).unwrap().frame_x, 18);
        let hit = interact_at(&mut w, 11, 17, 1, &blocked, &mut rng());
        assert!(matches!(hit, TileInteraction::CandleToggled));
        assert_eq!(w.tile(11, 17).unwrap().frame_x, 0);
    }

    /// B4-1 — the candle family is five ids in the C# right-click arm
    /// (`Player.cs:32679-32691`: 33/49/174/372/646). The registry's
    /// `Interaction::Candle` overlay must carry all five, so each one flips
    /// its `frameX` by ±18 instead of falling into `StationInteract`.
    #[test]
    fn b4_1_every_candle_family_member_toggles() {
        for kind in [33u16, 49, 174, 372, 646] {
            let mut w = object_world();
            set_object_cell(&mut w, 11, 17, kind, 0, 0);
            let blocked = |_: i32, _: i32| false;
            let hit = interact_at(&mut w, 11, 17, 1, &blocked, &mut rng());
            assert!(
                matches!(hit, TileInteraction::CandleToggled),
                "kind {kind} dispatched as {hit:?}"
            );
            assert_eq!(w.tile(11, 17).unwrap().frame_x, 18, "kind {kind} on");
            let hit = interact_at(&mut w, 11, 17, 1, &blocked, &mut rng());
            assert!(matches!(hit, TileInteraction::CandleToggled));
            assert_eq!(w.tile(11, 17).unwrap().frame_x, 0, "kind {kind} off");
        }
    }

    /// W4-f41 — the party monolith dispatch (`Player.cs:32579-32585`): the
    /// kind-literal arm answers `PartyMonolithToggle` for any active 455
    /// cell and writes NO world state (the mech cue, the manual-party
    /// toggle and the achievement edge are the app layer's).
    #[test]
    fn w4_f41_the_party_monolith_dispatches_the_toggle() {
        let mut w = object_world();
        set_active(&mut w, 10, 19, 455);
        let revision = w.revision;
        let blocked = |_: i32, _: i32| false;
        let hit = interact_at(&mut w, 10, 19, 1, &blocked, &mut rng());
        assert!(matches!(hit, TileInteraction::RightClickToggle { kind: 455, .. }));
        assert!(w.tile(10, 19).unwrap().active(), "no world write");
        assert_eq!(w.revision, revision);
        // An inactive cell never reaches the chain (`TileInteractionsCheck`
        // gates on active tiles only, `Player.cs:32326-32337`).
        let i = w.index(10, 19);
        w.tiles[i].flags &= !FLAG_ACTIVE;
        let hit = interact_at(&mut w, 10, 19, 1, &blocked, &mut rng());
        assert!(matches!(hit, TileInteraction::None));
    }

    /// W4-f41 final sweep — the monolith's ITEM-USE placement half
    /// (`Item.cs:28112-28122`: 3747 `createTile = 455`, consumable,
    /// placeStyle 0; `ObjectData/TileObjectData.cs:4102-4104`: Style3x3 +
    /// DrawYOffset 2 — origin (1, 2), the SWTSS+Table bottom anchor over
    /// the width, `UsesCustomCanPlace` true with NO hook): the click at
    /// the bottom-centre writes the 3x3 object through the registry
    /// route, and every cell answers the right-click toggle. The break
    /// records are the kill.rs witnesses' half.
    #[test]
    fn w4_f41_the_monolith_item_places_the_3x3_and_toggles() {
        let mut w = object_world();
        assert!(
            crate::tileobject::routes_through_tile_object(455, 0),
            "the CustomPlace route (ObjectData/TileObjectData.cs:3102/4102)"
        );
        // Clicking (11, 19) with origin (1, 2) → the object spans
        // x 10..=12, y 17..=19 (the bottom-centre click, as vanilla).
        assert!(place_item_tile(&mut w, 11, 19, 455, 0, 1));
        for dy in 0..3i32 {
            for dx in 0..3i32 {
                let t = w.tile(10 + dx, 17 + dy).unwrap();
                assert!(t.active(), "cell ({dx},{dy}) written");
                assert_eq!(t.kind, 455);
                assert_eq!(
                    (t.frame_x, t.frame_y),
                    ((dx * 18) as i16, (dy * 18) as i16),
                    "the style-0 frames"
                );
            }
        }
        // Every cell of the placed object answers the toggle dispatch
        // (`Player.cs:32579-32585`'s kind test).
        let blocked = no_blocker as fn(i32, i32) -> bool;
        assert!(matches!(
            interact_at(&mut w, 12, 17, 1, &blocked, &mut rng()),
            TileInteraction::RightClickToggle { kind: 455, .. }
        ));
        // A floating click (no solid floor under the object) is refused —
        // the bottom anchor gate, and the world stays unchanged.
        let mut w2 = object_world();
        assert!(!place_item_tile(&mut w2, 11, 10, 455, 0, 1));
        assert!(!w2.tile(11, 10).unwrap().active());
    }

    #[test]
    fn the_chair_sit_decodes_the_seat() {
        // `GameContent/PlayerSittingHelper.cs:164-184` + `:319-321`: the seat is the
        // chair's bottom cell centre shifted `direction * 6`; the facing is
        // -1 on the left-facing frame (frameX == 0).
        let mut w = object_world();
        assert!(place_item_tile(&mut w, 10, 19, 15, 0, -1)); // the left style
        let blocked = |_: i32, _: i32| false;
        // Clicking the chair's bottom cell (y 19; the top is 18).
        let hit = interact_at(&mut w, 10, 19, 1, &blocked, &mut rng());
        let TileInteraction::ChairSit {
            seat_x,
            seat_y,
            direction,
            ..
        } = hit
        else {
            panic!("not a chair sit");
        };
        assert!(
            (seat_x - (10.0 * 16.0 + 8.0 - 6.0)).abs() < 0.01,
            "{seat_x}"
        );
        assert!((seat_y - (19.0 * 16.0 + 16.0)).abs() < 0.01, "{seat_y}");
        assert_eq!(direction, -1);
        // The right-facing chair flips both.
        let mut w2 = object_world();
        assert!(place_item_tile(&mut w2, 10, 19, 15, 0, 1));
        let hit = interact_at(&mut w2, 10, 19, 1, &blocked, &mut rng());
        let TileInteraction::ChairSit {
            seat_x, direction, ..
        } = hit
        else {
            panic!("not a chair sit");
        };
        assert!((seat_x - (10.0 * 16.0 + 8.0 + 6.0)).abs() < 0.01);
        assert_eq!(direction, 1);
    }

    #[test]
    fn the_bed_decodes_the_spawn_cell_and_the_halves() {
        // `Player.cs:32955-33002`: the left-facing bed at (11, 19) spans
        // columns 10-13; the bottom half (`frameX % 72 < 36`) targets the spawn cell
        // `x + 2`, the top half sleeps.
        let mut w = object_world();
        assert!(place_item_tile(&mut w, 11, 19, 79, 0, -1));
        let blocked = |_: i32, _: i32| false;
        // The bottom-left cell (10, 19): frameX 0 → the bottom side; the spawn
        let hit = interact_at(&mut w, 10, 19, 1, &blocked, &mut rng());
        let TileInteraction::BedInteract {
            set_spawn,
            spawn_x,
            spawn_y,
        } = hit
        else {
            panic!("not a bed interact");
        };
        // The bottom half (`frameX % 72 < 36`): the spawn cell decodes to
        // `myX - frameX/18 + 2 = 12`, the floor row `myY - 1 + 2 = 20`.
        assert!(set_spawn);
        assert_eq!(spawn_x, 12);
        assert_eq!(spawn_y, 20);
        // The sleep half: the RIGHT columns (frameX >= 36 — the vanilla keys
        // the halves on frameX only, `IsHoveringOverABottomSideOfABed`).
        let hit = interact_at(&mut w, 12, 18, 1, &blocked, &mut rng());
        let TileInteraction::BedSleep {
            anchor_x,
            anchor_y,
            direction,
            bed_style,
        } = hit
        else {
            panic!("not a bed sleep");
        };
        // `GetSleepingTargetInfo` (`GameContent/PlayerSleepingHelper.cs:193-225`): the
        // clicked cell (12, 18) carries frameX 36 (the bed placed at
        // (11, 19) spans columns 10-13) → the bed's leftmost column is
        // `12 - 36 % 72 / 18 = 10`; the unflipped bed faces -1 with the
        // anchor column `10 + 1 = 11`, row `18 + 1`.
        assert_eq!(anchor_x, 184.0);
        assert_eq!(anchor_y, 320.0);
        assert_eq!(direction, -1);
        assert_eq!(bed_style, 0);
    }

    #[test]
    fn the_sleep_decode_follows_the_bed_facing_and_style() {
        // `PlayerSleepingHelper.GetSleepingTargetInfo` (`:193-225`): the
        // unflipped bed (frameX/72 == 0) faces -1 with the anchor column
        // `leftmost + 1`; the flipped one (frameX/72 == 1) faces +1 with
        // `leftmost + 2`; `frameY % 36 != 0` reads the row above and the
        // style is `frameY / 36` (36 alone is style 1 row 0 — the shift
        // needs `frameY = 54`).
        let mut w = object_world();
        for (fx, fy) in [(0i16, 0i16), (72, 0), (0, 54)] {
            let i = w.index(10, 20);
            w.tiles[i] = Tile {
                kind: 79,
                frame_x: fx,
                frame_y: fy,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
            let (anchor_x, anchor_y, direction, bed_style) =
                sleeping_target_info(&w, 10, 20).expect("the bed decodes");
            match fx {
                0 if fy == 0 => {
                    assert_eq!((anchor_x, anchor_y), (184.0, 352.0));
                    assert_eq!(direction, -1);
                    assert_eq!(bed_style, 0);
                }
                72 => {
                    assert_eq!((anchor_x, anchor_y), (200.0, 352.0));
                    assert_eq!(direction, 1);
                    assert_eq!(bed_style, 0);
                }
                _ => {
                    // frameY 36: the row reads up (`num--`) and the style is 1.
                    assert_eq!((anchor_x, anchor_y), (184.0, 336.0));
                    assert_eq!(direction, -1);
                    assert_eq!(bed_style, 1);
                }
            }
        }
    }

    #[test]
    fn the_sit_decode_covers_the_furniture_family() {
        // `PlayerSittingHelper.GetSittingTargetInfo` (`:145-323`): the
        // per-kind seat anchors and the `seatDownOffset` table.
        let mut w = object_world();
        let put = |w: &mut World, kind: u16, fx: i16, fy: i16| {
            let i = w.index(10, 20);
            w.tiles[i] = Tile {
                kind,
                frame_x: fx,
                frame_y: fy,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
        };
        // The left-facing chair (15): direction -1, `num3 = 6`.
        put(&mut w, 15, 0, 0);
        assert_eq!(
            sitting_target_info(&w, 10, 20, 1),
            Some((162.0, 352.0, -1, (0.0, 0.0)))
        );
        // The chair's style 27 (`frameY / 40 == 27`): `seatDownOffset.Y = 4`.
        put(&mut w, 15, 0, 27 * 40);
        assert_eq!(
            sitting_target_info(&w, 10, 20, 1),
            Some((162.0, 352.0, -1, (0.0, 4.0)))
        );
        // The toilet (497) shares the chair arm.
        put(&mut w, 497, 0, 0);
        assert_eq!(
            sitting_target_info(&w, 10, 20, 1),
            Some((162.0, 352.0, -1, (0.0, 0.0)))
        );
        // The throne (102): `frameX / 18 == 0` → `num++`, `frameY / 18 == 0`
        // → `num2 += 2`, the facing follows the player, `num3 = 0`.
        put(&mut w, 102, 0, 0);
        assert_eq!(
            sitting_target_info(&w, 10, 20, 1),
            Some((184.0, 384.0, 1, (0.0, 0.0)))
        );
        // The picnic table (487): `frameX % 72 / 18 == 0` → `num7 <= 1` so
        // `(num7 <= 1).ToDirectionInt()` is +1; `seatDownOffset.Y--`.
        put(&mut w, 487, 0, 0);
        assert_eq!(
            sitting_target_info(&w, 10, 20, 1),
            Some((168.0, 352.0, 1, (0.0, -1.0)))
        );
        // The bench (89), style 0 (`frameX / 54 == 0`): the side pick with
        // the player facing -1 takes `vector`, `+= zero2` (1, 0), and the
        // position shift `zero` (-1, 0).
        put(&mut w, 89, 0, 0);
        assert_eq!(
            sitting_target_info(&w, 10, 20, -1),
            Some((167.0, 352.0, -1, (-3.0, 1.0)))
        );
        // The bench's style 24: `vector`/`vector2` collapse to (0, -4).
        put(&mut w, 89, 24 * 54, 0);
        assert_eq!(
            sitting_target_info(&w, 10, 20, -1),
            Some((167.0, 352.0, -1, (1.0, -4.0)))
        );
    }

    #[test]
    fn the_clock_reads_the_time() {
        // `Player.cs:33035-33070`: noon (time 27000, day) → the `Game.Time`
        // row (`en-US` "Time: {0}") wraps the `GameUI.TimePastMorning`
        // suffix ("PM") → "Time: 12:00 PM".
        let mut w = object_world();
        w.time = 27000.0;
        w.day_time = true;
        assert!(place_item_tile(&mut w, 10, 19, 104, 0, 1));
        let blocked = |_: i32, _: i32| false;
        let hit = interact_at(&mut w, 10, 19, 1, &blocked, &mut rng());
        let TileInteraction::ClockRead { text } = hit else {
            panic!("not a clock read");
        };
        assert_eq!(text, "Time: 12:00 PM");
        // Morning with a leading-zero minute: time 2250 → 5:07 AM.
        let mut w = object_world();
        w.time = 2250.0;
        w.day_time = true;
        assert!(place_item_tile(&mut w, 10, 19, 104, 0, 1));
        let hit = interact_at(&mut w, 10, 19, 1, &blocked, &mut rng());
        let TileInteraction::ClockRead { text } = hit else {
            panic!("not a clock read");
        };
        assert_eq!(text, "Time: 5:07 AM");
    }

    #[test]
    fn the_clock_read_resolves_the_live_language_rows() {
        // `Player.cs:33035-33070` goes through `Language.GetTextValue`:
        // de-DE "Game.Time" = "Zeit: {0}", "TimeAtMorning" = "Vormittag",
        // "TimePastMorning" = "Nachmittag".
        let mut w = object_world();
        w.time = 27000.0;
        w.day_time = true;
        assert!(place_item_tile(&mut w, 10, 19, 104, 0, 1));
        let blocked = |_: i32, _: i32| false;
        let de: &dyn Fn(&str, &[String]) -> String = &|key, args| match key {
            "GameUI.TimeAtMorning" => "Vormittag".to_string(),
            "GameUI.TimePastMorning" => "Nachmittag".to_string(),
            "Game.Time" => format!("Zeit: {}", args[0]),
            _ => key.to_string(),
        };
        let hit = interact_at_with_lang(&mut w, 10, 19, 1, &blocked, &mut rng(), de);
        let TileInteraction::ClockRead { text } = hit else {
            panic!("not a clock read");
        };
        assert_eq!(text, "Zeit: 12:00 Nachmittag");
    }

    #[test]
    fn test_DW_2_4_door_click_points() {
        // Targeting the middle cell of the opening resolves the mid
        // alternate; the whole 3-tall door is written with column frames
        // (0, 18, 36 — `coordinate_heights` 16 + padding 2).
        let mut w = doorway_world();
        assert!(place_item_tile(&mut w, 10, 18, 10, 0, 1));
        for (y, frame_y) in [(17i32, 0i16), (18, 18), (19, 36)] {
            let t = w.tile(10, y).unwrap();
            assert!(t.active() && t.kind == 10, "door cell {y}");
            assert_eq!(t.frame_y, frame_y, "door frame row {y}");
        }
        // Targeting the bottom cell resolves the bottom-origin alternate.
        let mut w2 = doorway_world();
        assert!(place_item_tile(&mut w2, 10, 19, 10, 0, 1));
        for y in 17..=19 {
            assert!(w2.tile(10, y).unwrap().active(), "door cell {y}");
        }
    }

    // ---- Phase 3 (DW-3.1 / DW-3.3): the KillTile destruction cascade -------

    /// Writes a synthetic object cell with explicit frames (the DW-3.3
    /// sanctioned construction for states no item route produces).
    pub(super) fn set_object_cell(w: &mut World, x: i32, y: i32, kind: u16, frame_x: i16, frame_y: i16) {
        let i = w.index(x, y);
        w.tiles[i] = Tile {
            kind,
            frame_x,
            frame_y,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        // `Main.tileFrameImportant[type]` is a static every vanilla world
        // honours — `place` mirrors it into `world.frame_important` (Phase 1
        // DW-1.3) and a loaded save carries it — so synthetic states must set
        // it too, or `reframe_area` mangles the frames the cascade reads.
        if w.frame_important.len() <= kind as usize {
            w.frame_important.resize(crate::tiledata::TILE_COUNT, false);
        }
        w.frame_important[kind as usize] = true;
    }

    /// Converts a freshly placed closed door into the open state with the
    /// frames `WorldGen.OpenDoor` writes (:38144-38193): `frameX = num2 +
    /// dx*18` (`num2` 0 for the right leaf, 36 for the left), `frameY =
    /// dy*18` for style row 0.
    pub(super) fn open_the_door(w: &mut World, left_leaf: bool) -> Vec<(i32, i32)> {
        let (x0, num2) = if left_leaf { (9, 36) } else { (10, 0) };
        let mut cells = Vec::new();
        for dy in 0..3i32 {
            for dx in 0..2i32 {
                set_object_cell(
                    w,
                    x0 + dx,
                    17 + dy,
                    11,
                    num2 + (dx * 18) as i16,
                    (dy * 18) as i16,
                );
                cells.push((x0 + dx, 17 + dy));
            }
        }
        cells
    }

    #[test]
    fn test_object_tiles_at_resolves_origins_through_the_frames() {
        // The anchor lookup generalizes the C# per-type frame math
        // (`WorldGen.cs:87948-87966` etc.): any cell of the object resolves
        // the same top-left origin.
        let mut w = object_world();
        assert!(place_item_tile(&mut w, 14, 19, 21, 0, 1)); // chest origin (14, 18)
        for cell in [(14i32, 18i32), (15, 18), (14, 19), (15, 19)] {
            let tiles = crate::tileobject::object_tiles_at(&w, cell.0, cell.1).unwrap();
            assert_eq!(tiles.origin.x, 14, "chest cell {cell:?}");
            assert_eq!(tiles.origin.y, 18, "chest cell {cell:?}");
            assert_eq!(tiles.def.kind, 21);
            let mut got: Vec<(i32, i32)> = tiles.cells().collect();
            got.sort_unstable();
            assert_eq!(
                got,
                vec![(14, 18), (14, 19), (15, 18), (15, 19)],
                "cells() of the 2x2 chest"
            );
        }
        // Inactive and unregistered cells resolve to nothing.
        assert!(crate::tileobject::object_tiles_at(&w, 20, 19).is_none());
        assert!(crate::tileobject::object_tiles_at(&w, 200, 200).is_none());
        // The open door's left leaf (frameX 54): dx = 54/18 % 2 = 1 → origin
        // one column left — matches the C# `frameX % 72` case 54 mapping
        // (:87962-87965).
        let mut w2 = doorway_world();
        assert!(place_item_tile(&mut w2, 10, 18, 10, 0, 1));
        open_the_door(&mut w2, true);
        let tiles = crate::tileobject::object_tiles_at(&w2, 10, 18).unwrap();
        assert_eq!(tiles.def.kind, 11);
        assert_eq!((tiles.origin.x, tiles.origin.y), (9, 17));
    }

    /// A fresh closed door at column 10 (rows 17-19) through the placement
    /// route — the frames `open_door` decodes: `frameX` 0, `frameY`
    /// 0/18/36.
    fn closed_door_world() -> World {
        let mut w = doorway_world();
        assert!(place_item_tile(&mut w, 10, 18, 10, 0, 1));
        w
    }

    fn cells_of(w: &World, cells: &[(i32, i32)]) -> Vec<(bool, u16, i16, i16)> {
        cells
            .iter()
            .map(|&(x, y)| {
                let t = w.tile(x, y).unwrap();
                (t.active(), t.kind, t.frame_x, t.frame_y)
            })
            .collect()
    }

    fn no_blocker(_: i32, _: i32) -> bool {
        false
    }

    /// W4-g4 — `WorldGen.ShiftTallGate` (`WorldGen.cs:52254-52307`): the
    /// wired tall-gate body (the c42 canonical `edit::shift::shift_tall_gate`,
    /// re-exported as `shift_tall_gate_wired`), the ONLY implementation since
    /// the `edit::shift_tall_gate` duplicate became a delegator (a18-e3-1;
    /// the old `..._direct_frames` / `shift_tall_gate_with_drops` witnesses
    /// pinned that dead copy — a18-e6-1 / a18-e6-2). The 1×5 style-0 object
    /// at column 10, rows 14..18; frameY on the real placement grid (the
    /// [18,16,16,16,18] coordinate-heights prefix + 2px padding →
    /// 0/20/38/56/74).
    #[test]
    fn w4_g4_shift_tall_gate_opens_the_closed_gate() {
        let mut w = doorway_world();
        for (k, y) in (14..=18).enumerate() {
            set_active(&mut w, 10, y, 388);
            let fy = [0i16, 20, 38, 56, 74][k];
            w.tile_mut(10, y).unwrap().frame_y = fy;
        }
        // `CheckTallGate`'s top/bottom `SolidTile` anchors (`WorldGen.cs:52221`).
        set_active(&mut w, 10, 13, 1);
        set_active(&mut w, 10, 19, 1);
        let mut drops = Vec::new();
        let mut cues = Vec::new();
        assert!(shift_tall_gate_wired(
            &mut w, 10, 18, false, false, &no_blocker, &mut drops, None, &mut cues, &mut rng()
        ));
        for y in 14..=18 {
            let t = w.tile(10, y).unwrap();
            assert!(t.active() && t.kind == 389, "gate row {y} opens to 389");
        }
        // The cue queues at the ADJUSTED top centre (`:52293`).
        assert_eq!(cues, vec![(true, 10 * 16 + 16, 14 * 16 + 16)]);
        // The open gate shifts back to closed (388) with `closing: true`.
        assert!(shift_tall_gate_wired(
            &mut w, 10, 18, true, false, &no_blocker, &mut drops, None, &mut cues, &mut rng()
        ));
        for y in 14..=18 {
            assert_eq!(w.tile(10, y).unwrap().kind, 388, "gate row {y} closes");
        }
        // a18-e6-12 — the close direction plays the SAME cue at the same site
        // (`:52293`, one play site for both directions).
        assert_eq!(
            cues,
            vec![
                (true, 10 * 16 + 16, 14 * 16 + 16),
                (true, 10 * 16 + 16, 14 * 16 + 16),
            ],
            "the close half queues its cue"
        );
        // A blocked cell refuses the shift (the occupancy gate).
        let blocked = |_: i32, _: i32| true;
        assert!(!shift_tall_gate_wired(
            &mut w, 10, 18, false, false, &blocked, &mut drops, None, &mut cues, &mut rng()
        ));
        assert_eq!(w.tile(10, 18).unwrap().kind, 388, "the blocked shift leaves the gate");
        // `forced` skips the occupancy gate.
        assert!(shift_tall_gate_wired(
            &mut w, 10, 18, false, true, &blocked, &mut drops, None, &mut cues, &mut rng()
        ));
        assert_eq!(w.tile(10, 18).unwrap().kind, 389, "the forced shift opens");
        // A non-gate cell refuses outright — an ACTIVE stone cell, so the
        // KIND gate is what refuses (the old air probe never reached it,
        // a18-e6-3), and the refusal writes nothing.
        set_active(&mut w, 12, 18, 1);
        assert!(!shift_tall_gate_wired(
            &mut w, 12, 18, false, false, &no_blocker, &mut drops, None, &mut cues, &mut rng()
        ));
        assert!(w.tile(12, 18).unwrap().active(), "the refusal leaves the stone");
        assert_eq!(w.tile(12, 18).unwrap().kind, 1);
    }

    /// W4-g4 / a18-e6-7 — the `ValidateTileSquareIsActiveAndOfType` cleanup
    /// (`WorldGen.cs:38294-38341`, the `:52275-52278` gate): a broken column
    /// cell refuses the shift AND kills the remaining gate cells.
    #[test]
    fn w4_g4_shift_tall_gate_kills_a_broken_column_and_refuses() {
        let mut w = doorway_world();
        for (k, y) in (14..=18).enumerate() {
            set_active(&mut w, 10, y, 388);
            w.tile_mut(10, y).unwrap().frame_y = [0i16, 20, 38, 56, 74][k];
        }
        // Break the middle row: the 1×5 square no longer validates.
        let broken = w.index(10, 16);
        w.tiles[broken] = crate::tile::Tile::default();
        let mut drops = Vec::new();
        let mut cues = Vec::new();
        assert!(!shift_tall_gate_wired(
            &mut w, 10, 18, false, false, &no_blocker, &mut drops, None, &mut cues, &mut rng()
        ));
        assert!(cues.is_empty(), "a validate refusal queues no cue");
        // The cleanup kills every matching cell of the square.
        for y in [14, 15, 17, 18] {
            assert!(!w.tile(10, y).unwrap().active(), "row {y} cleaned up");
        }
    }

    #[test]
    fn test_DW_4_2_open_door_right_leaf_frames() {
        // `WorldGen.OpenDoor` direction +1 (`WorldGen.cs:38144-38193`): the
        // hinge column stays at i with `frameX = num2` (0) and the leaf opens
        // into i+1 with `frameX = num2 + 18`; `frameY` rows 0/18/36.
        let mut w = closed_door_world();
        w.tile_mut(10, 17).unwrap().set_paint(3);
        w.tile_mut(10, 18).unwrap().set_paint(5);
        let mut drops = Vec::new();
        assert!(open_door(&mut w, 10, 18, 1, &mut drops, None, &mut rng()));
        assert!(drops.is_empty());
        let row_paint = [3u8, 5, 0]; // cache rows (:38094-38104)
        for (k, y, fy) in [(0usize, 17i32, 0i16), (1, 18, 18), (2, 19, 36)] {
            let hinge = w.tile(10, y).unwrap();
            assert!(hinge.active() && hinge.kind == 11, "hinge row {y}");
            assert_eq!((hinge.frame_x, hinge.frame_y), (0, fy), "hinge row {y}");
            // `UseBlockColors(cache)`: each written row takes its own closed
            // door row's paint.
            assert_eq!(hinge.paint(), row_paint[k], "hinge paint row {y}");
            let leaf = w.tile(11, y).unwrap();
            assert!(leaf.active() && leaf.kind == 11, "leaf row {y}");
            assert_eq!((leaf.frame_x, leaf.frame_y), (18, fy), "leaf row {y}");
            assert_eq!(leaf.paint(), row_paint[k], "leaf paint row {y}");
        }
        // Nothing else changed: probe the neighbours the open must leave
        // alone — the ceiling stone above and the floor stone below (the old
        // (12,18) probe was air before AND after the call, so it proved
        // nothing — a18-e6-6).
        assert!(
            w.tile(12, 16).unwrap().active() && w.tile(12, 16).unwrap().kind == 1,
            "the ceiling is untouched"
        );
        assert!(
            w.tile(11, 20).unwrap().active() && w.tile(11, 20).unwrap().kind == 1,
            "the floor is untouched"
        );
        // The wall behind the door is not re-autotiled by the open tail
        // (`TileFrame` only — a18-e4-5); the fixture carries no wall, so the
        // cells behind the leaf stay wall-less.
        assert_eq!(w.tile(11, 18).unwrap().wall, 0);
    }

    #[test]
    fn test_DW_4_2_open_door_left_leaf_frames() {
        // Direction -1 (:38106-38112): the door leans left — hinge column
        // i-1 gets `frameX = 36`, column i `frameX = 54`.
        let mut w = closed_door_world();
        w.tile_mut(10, 17).unwrap().set_paint(3);
        // ED-13 — the `BlockColorAndCoating` cache carries the Glow/Echo
        // coating, not just paint (`TileColorCache.cs`), so the opened rows
        // must keep both halves.
        w.tile_mut(10, 17).unwrap().flags |= crate::tile::FLAG_FULLBRIGHT;
        w.set_invisible_block(10, 17, true);
        let mut drops = Vec::new();
        assert!(open_door(&mut w, 10, 18, -1, &mut drops, None, &mut rng()));
        for (y, fy) in [(17i32, 0i16), (18, 18), (19, 36)] {
            let hinge = w.tile(9, y).unwrap();
            assert!(hinge.active() && hinge.kind == 11, "hinge row {y}");
            assert_eq!((hinge.frame_x, hinge.frame_y), (36, fy), "hinge row {y}");
            let leaf = w.tile(10, y).unwrap();
            assert!(leaf.active() && leaf.kind == 11, "leaf row {y}");
            assert_eq!((leaf.frame_x, leaf.frame_y), (54, fy), "leaf row {y}");
        }
        // The paint caches are read at column `i` before `num6` is
        // reassigned (:38094-38104), so direction -1 carries the closed
        // door's paint onto the new hinge column too.
        assert_eq!(w.tile(10, 17).unwrap().paint(), 3);
        assert_eq!(w.tile(9, 17).unwrap().paint(), 3);
        // ED-13 — the coating travels with the paint on both written columns
        // and only on the cached row.
        assert!(w.tile(9, 17).unwrap().fullbright_block(), "hinge Glow row 0");
        assert!(w.tile(10, 17).unwrap().fullbright_block(), "leaf Glow row 0");
        assert!(w.invisible_block(9, 17), "hinge Echo row 0");
        assert!(w.invisible_block(10, 17), "leaf Echo row 0");
        assert!(!w.tile(9, 18).unwrap().fullbright_block(), "row 1 uncoated");
        assert!(!w.invisible_block(9, 18), "row 1 uncoated");
    }

    #[test]
    fn test_DW_4_2_close_door_hinge_from_both_leaves() {
        // Right leaf (`frameX % 72 == 0`/`18`, `:32144-32162`): the hinge is
        // the pair's left column and becomes the closed door; the other
        // column deactivates. `frameY` is deliberately not rewritten — the
        // style-0 open rows equal the closed rows, so the frames come out as
        // a fresh placement's.
        for click in [(10i32, 18i32), (11, 18)] {
            let mut w = doorway_world();
            open_the_door(&mut w, false);
            let mut drops = Vec::new();
            // ED-12 — the close draws `genRand.Next(3)` once per hinge row
            // (`:32196`). This witness pins the three resulting frames as a
            // LITERAL: `UnifiedRandom::new(0)` yields `Next(3)` = 2, 2, 2 for
            // the first three draws (the .NET subtractive generator's seed-0
            // sequence; `Random(0).Next()` = 1559595546), so the closed frames
            // are 36/36/36. A mirror of the same stream would only re-check the
            // draw count, never the value (a18-e6-4).
            let mut r = rng();
            let variants: [i16; 3] = [36, 36, 36];
            assert!(
                close_door(
                    &mut w,
                    click.0,
                    click.1,
                    false,
                    &no_blocker,
                    &mut drops,
                    None,
                    &mut r
                )
            );
            assert!(drops.is_empty());
            let written: Vec<_> = (0..3)
                .flat_map(|dy| [(10, 17 + dy), (11, 17 + dy)])
                .collect();
            let got = cells_of(&w, &written);
            for (k, (active, kind, fx, fy)) in got.iter().enumerate() {
                if k % 2 == 0 {
                    assert!(*active && *kind == 10, "hinge cell {k}");
                    assert_eq!(*fx, variants[k / 2], "hinge cell {k} (ED-12 genRand variant)");
                    // `frameY` is not rewritten (:32182-32196): the style-0
                    // open rows 0/18/36 stay.
                    assert_eq!(*fy, (k / 2) as i16 * 18, "hinge cell {k}");
                } else {
                    assert!(!*active, "leaf cell {k}");
                }
            }
        }
        // Left leaf (`frameX % 72 == 36`/`54`): hinge is the pair's RIGHT
        // column (`num2 = i` for 54, `i + 1` for 36).
        let mut w = doorway_world();
        open_the_door(&mut w, true);
        let mut drops = Vec::new();
        let mut r = rng();
        // Seed-0 literal, as above (a18-e6-4).
        let variants: [i16; 3] = [36, 36, 36];
        assert!(close_door(&mut w, 10, 18, false, &no_blocker, &mut drops, None, &mut r));
        for dy in 0..3i32 {
            let hinge = w.tile(10, 17 + dy).unwrap();
            assert!(hinge.active() && hinge.kind == 10, "left hinge row {dy}");
            assert_eq!(hinge.frame_x, variants[dy as usize], "left hinge row {dy}");
            assert!(!w.tile(9, 17 + dy).unwrap().active(), "left leaf row {dy}");
        }
    }

    #[test]
    fn test_DW_4_2_door_toggle_round_trip() {
        // Closed → open → close → open, all through the dispatcher — the
        // repeated-click (toggle) edge case; frames identical each open.
        let mut w = closed_door_world();
        let blocked = no_blocker as fn(i32, i32) -> bool;
        let expected = [(0i16, 0i16), (18, 0), (0, 18), (18, 18), (0, 36), (18, 36)];
        for round in 0..2 {
            match interact_at(&mut w, 10, 18, 1, &blocked, &mut rng()) {
                TileInteraction::DoorOpened { object_drops } => {
                    assert!(object_drops.is_empty());
                }
                other => panic!("round {round}: expected DoorOpened, got {other:?}"),
            }
            let mut got = Vec::new();
            for dy in 0..3i32 {
                for dx in 0..2i32 {
                    let t = w.tile(10 + dx, 17 + dy).unwrap();
                    got.push((t.frame_x, t.frame_y));
                }
            }
            assert_eq!(got, expected, "round {round}");
            if round == 0 {
                match interact_at(&mut w, 11, 18, 1, &blocked, &mut rng()) {
                    TileInteraction::DoorClosed { object_drops } => {
                        assert!(object_drops.is_empty());
                    }
                    other => panic!("expected DoorClosed, got {other:?}"),
                }
                assert!(w.tile(10, 18).unwrap().active() && w.tile(10, 18).unwrap().kind == 10);
            }
        }
    }

    #[test]
    fn test_DW_4_2_open_door_blocked_by_solid() {
        // A real blocker in the opening column refuses the open and leaves
        // the door untouched (:38117-38124).
        let mut w = closed_door_world();
        for y in 17..=19 {
            set_active(&mut w, 11, y, 1);
        }
        let mut drops = Vec::new();
        assert!(!open_door(&mut w, 10, 18, 1, &mut drops, None, &mut rng()));
        assert!(drops.is_empty());
        for y in 17..=19 {
            let t = w.tile(10, y).unwrap();
            assert!(t.active() && t.kind == 10, "door row {y}");
            assert_eq!(
                (t.frame_x, t.frame_y),
                (0, (y - 17) as i16 * 18),
                "door row {y}"
            );
        }
        // The opposite direction's column is free — the open succeeds there
        // (the dispatcher-level retry is DW-4.1's test).
        assert!(open_door(&mut w, 10, 18, -1, &mut drops, None, &mut rng()));
    }

    #[test]
    fn test_DW_4_2_open_door_kills_cut_tiles_in_the_way() {
        // Cut tiles in the opening column die with a full `KillTile`
        // (:38125-38132) and the open proceeds.
        let mut w = closed_door_world();
        set_active(&mut w, 11, 18, 3); // kind 3 ∈ Main.tileCut
        let mut drops = Vec::new();
        assert!(open_door(&mut w, 10, 18, 1, &mut drops, None, &mut rng()));
        assert!(drops.is_empty()); // a cut plant carries no object drop
        let t = w.tile(11, 18).unwrap();
        assert!(t.active() && t.kind == 11);
    }

    #[test]
    fn test_DW_4_2_close_door_blocked_by_entity() {
        // `Collision.EmptyTile(ignoreTiles: true)` (`Collision.cs:1361`):
        // entities refuse the close, `forced` (the wired caller's flag)
        // ignores them.
        let mut w = doorway_world();
        open_the_door(&mut w, false);
        let blocked = |x: i32, y: i32| x == 10 && y == 18;
        let mut drops = Vec::new();
        assert!(!close_door(&mut w, 10, 18, false, &blocked, &mut drops, None, &mut rng()));
        assert!(w.tile(10, 18).unwrap().kind == 11, "door stays open");
        assert!(close_door(&mut w, 10, 18, true, &blocked, &mut drops, None, &mut rng()));
        assert!(w.tile(10, 18).unwrap().kind == 10, "forced closes");
    }

    #[test]
    fn test_DW_4_2_wrong_kind_returns_false() {
        // Cross-kind calls refuse without touching the world (:38066/:32126).
        let mut w = closed_door_world();
        let mut drops = Vec::new();
        // An ACTIVE non-door cell refuses on the KIND guard (:38066) — the
        // old (40, 40) probe left the world and only exercised the bounds
        // guard (a18-e6-10).
        set_active(&mut w, 12, 18, 1);
        assert!(!open_door(&mut w, 12, 18, 1, &mut drops, None, &mut rng()));
        assert!(w.tile(12, 18).unwrap().active() && w.tile(12, 18).unwrap().kind == 1);
        assert!(!close_door(&mut w, 10, 18, false, &no_blocker, &mut drops, None, &mut rng()));
        let mut w2 = doorway_world();
        open_the_door(&mut w2, false);
        assert!(!open_door(&mut w2, 10, 18, 1, &mut drops, None, &mut rng()));
        // The out-of-world probe (its own case): the `World::tile` read is
        // `None`, so the refusal is fail-neutral.
        assert!(!open_door(&mut w2, 40, 40, 1, &mut drops, None, &mut rng()));
    }

    #[test]
    fn test_DW_4_2_style_offset_frames() {
        // A style-1 closed door (`frameY` 54/72/90, the C# `num4`/`num8`
        // decode, :38074-38142): the open door lands in sheet row 54.
        let mut w = doorway_world();
        for (dy, fy) in [(0i32, 54i16), (1, 72), (2, 90)] {
            set_object_cell(&mut w, 10, 17 + dy, 10, 0, fy);
        }
        let mut drops = Vec::new();
        assert!(open_door(&mut w, 10, 17, 1, &mut drops, None, &mut rng()));
        for dy in 0..3i32 {
            let t = w.tile(10, 17 + dy).unwrap();
            assert_eq!(t.frame_y, 54 + dy as i16 * 18, "style row {dy}");
            assert_eq!(t.frame_x, 0);
            let leaf = w.tile(11, 17 + dy).unwrap();
            assert_eq!(leaf.frame_x, 18);
        }
    }

    /// a18-e6-8 — `WorldGen.CloseDoor`'s horizontal-style offset
    /// (`:32138-32143`: `num6 += 54 * (frameX / 72)`): a closed door whose
    /// sheet column is 54 opens to the frameX 72/90 pair, and the close must
    /// put the hinge back on the style-54 base plus the `Next(3)` variant.
    #[test]
    fn test_DW_4_2_style_offset_close_restores_the_hinge_style() {
        let mut w = doorway_world();
        // The closed door at frameX 54 (the style-1 sheet column).
        for dy in 0..3i32 {
            set_object_cell(&mut w, 10, 17 + dy, 10, 54, dy as i16 * 18);
        }
        let mut drops = Vec::new();
        assert!(open_door(&mut w, 10, 18, 1, &mut drops, None, &mut rng()));
        // `:38082-38087`: `num2 += 72 * (frameX / 54)` — the open pair sits
        // on the frameX 72/90 columns.
        for dy in 0..3i32 {
            assert_eq!(w.tile(10, 17 + dy).unwrap().frame_x, 72, "hinge row {dy}");
            assert_eq!(w.tile(11, 17 + dy).unwrap().frame_x, 90, "leaf row {dy}");
        }
        assert!(close_door(&mut w, 10, 18, false, &no_blocker, &mut drops, None, &mut rng()));
        for dy in 0..3i32 {
            let hinge = w.tile(10, 17 + dy).unwrap();
            assert!(hinge.active() && hinge.kind == 10, "hinge row {dy}");
            let fx = hinge.frame_x;
            // `num6 = 54 * (frameX / 72) = 54`, then `+ Next(3) * 18`.
            assert!(
                (54..108).contains(&fx) && (fx - 54) % 18 == 0,
                "hinge row {dy} keeps the style-54 base ({fx})"
            );
            assert_eq!(hinge.frame_y, dy as i16 * 18, "hinge row {dy} frameY");
        }
    }

    /// a18-e6-9 — the locked golden door (`IsLockedDoor`, `WorldGen.cs:
    /// 69947-69954`): `:38070-38073` refuses the open through both entries,
    /// writes nothing and drops nothing, while the click is still consumed
    /// (`DoorBlocked`).
    #[test]
    fn test_DW_4_2_open_door_refuses_the_locked_golden_door() {
        let mut w = doorway_world();
        for (dy, fy) in [(0i32, 594i16), (1, 612), (2, 630)] {
            set_object_cell(&mut w, 10, 17 + dy, 10, 0, fy);
        }
        assert!(is_locked_door(w.tile(10, 18).unwrap()));
        let mut drops = Vec::new();
        assert!(!open_door(&mut w, 10, 18, 1, &mut drops, None, &mut rng()));
        assert!(drops.is_empty());
        for (dy, fy) in [(0i32, 594i16), (1, 612), (2, 630)] {
            let t = w.tile(10, 17 + dy).unwrap();
            assert!(t.active() && t.kind == 10, "locked row {dy} untouched");
            assert_eq!((t.frame_x, t.frame_y), (0, fy), "locked row {dy}");
        }
        match interact_at(&mut w, 10, 18, 1, &no_blocker, &mut rng()) {
            TileInteraction::DoorBlocked { object_drops } => assert!(object_drops.is_empty()),
            other => panic!("expected DoorBlocked for the locked door, got {other:?}"),
        }
        assert_eq!(w.tile(10, 17).unwrap().frame_y, 594, "nothing shifted");
    }

    #[test]
    fn test_DW_4_2_partial_door_validate_cleanup() {
        // `ValidateTileSquareIsActiveAndOfType` (:38294-38341): a door with a
        // broken cell has its remaining door cells killed (full `KillTile` —
        // the cascade records the object destruction) and the open refused.
        let mut w = closed_door_world();
        let broken = w.index(10, 19);
        w.tiles[broken] = crate::tile::Tile::default();
        let mut drops = Vec::new();
        assert!(!open_door(&mut w, 10, 18, 1, &mut drops, None, &mut rng()));
        for y in 17..=19 {
            assert!(!w.tile(10, y).unwrap().active(), "row {y} cleaned up");
        }
        assert_eq!(drops.len(), 1);
        assert_eq!(drops[0].tile_kind, 10);
        // The drop record sits at the `Check*` visit cell the cascade ran
        // from (Phase 3's `square_tile_frame` order).
        assert_eq!((drops[0].x, drops[0].y), (10, 18));
    }

    #[test]
    fn test_DW_4_1_interact_at_ignores_non_interaction_tiles() {
        // The fall-through contract: a stone tile, an air cell and a chest
        // (registry kind with `Interaction::None`). The C# tail
        // (`Player.cs:33597-33603`) hands every reached tile to the crafting
        // station probe — the active tiles answer `StationInteract`, the air
        // cell never reaches the dispatcher (`None`); the app layer resolves
        // whether the probed kind is a station.
        let mut w = closed_door_world();
        assert!(place_item_tile(&mut w, 14, 19, 21, 0, 1));
        let blocked = no_blocker as fn(i32, i32) -> bool;
        assert!(matches!(
            interact_at(&mut w, 10, 20, 1, &blocked, &mut rng()),
            TileInteraction::StationInteract { kind: 1 }
        ));
        assert!(matches!(
            interact_at(&mut w, 12, 18, 1, &blocked, &mut rng()),
            TileInteraction::None
        ));
        assert!(matches!(
            interact_at(&mut w, 14, 19, 1, &blocked, &mut rng()),
            TileInteraction::StationInteract { kind: 21 }
        ));
    }

    /// A 40x40 world with a placed 3x3 extractinator at origin (9, 17)
    /// (the `kind` route — 219 or 642 — so the frames come from
    /// `TileObject.Place`).
    fn extractinator_world(kind: u16) -> World {
        let mut w = World::new("e".into(), 40, 40);
        w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        for x in 0..40 {
            let i = w.index(x, 20);
            w.tiles[i] = Tile {
                kind: 1,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        w.compute_column_surface();
        w.compute_chunks();
        let def = crate::tileobject::def_for_tile(kind).unwrap();
        let inst = crate::tileobject::can_place(
            &w,
            10,
            19,
            def,
            0,
            1,
            None,
            &mut crate::unified_random::UnifiedRandom::new(0),
            None,
        )
        .unwrap();
        assert!(crate::tileobject::place(
            &mut w,
            &inst,
            &mut crate::unified_random::UnifiedRandom::new(0)
        ));
        // Clear the floor cells the object now covers is NOT done by Place; the
        // object's own cells are what the dispatch reads.
        w
    }

    #[test]
    fn test_M7_EXTRACT_1_interact_at_dispatches_the_extractinators() {
        // M7-EXTRACT-1: the C# arm gates `type == 219 || type == 642` inside
        // `PlaceThing_ItemInExtractinator` (`Player.cs:42064-42097`), and the
        // registry answers both through the `Extractinator` tag. This witness
        // PLACES both objects (the old comment claimed both while placing
        // one — a18-e6-11); the held-item semantics are the app's.
        let mut w = extractinator_world(219);
        assert!(matches!(
            crate::tileobject::def_for_tile(642).map(|d| d.interaction),
            Some(crate::tileobject::Interaction::Extractinator)
        ));
        let blocked = no_blocker as fn(i32, i32) -> bool;
        assert!(matches!(
            interact_at(&mut w, 11, 18, 1, &blocked, &mut rng()),
            TileInteraction::Extractinator
        ));
        // The cells keep their frames (the extraction only consumes the item).
        let t = w.tile(11, 18).unwrap();
        // (11, 18) is the object's middle row, right column of the (9, 17)
        // origin — frames (36, 18), untouched by the dispatch.
        assert_eq!((t.kind, t.frame_x, t.frame_y), (219, 36, 18));
        // The 642 object answers the SAME dispatch (its `:42090` kind arm).
        let mut w642 = extractinator_world(642);
        assert!(matches!(
            interact_at(&mut w642, 11, 18, 1, &blocked, &mut rng()),
            TileInteraction::Extractinator
        ));
        assert_eq!(w642.tile(11, 18).unwrap().kind, 642);
        // An unrelated tile (the stone floor below) is still `None` (the
        // registry gate) — but every cell of the object answers Extractinator,
        // the way the C# kind test does.
        assert!(matches!(
            interact_at(&mut w, 9, 17, 1, &blocked, &mut rng()),
            TileInteraction::Extractinator
        ));
        // The non-extractinator cell reaches the C#'s station tail
        // (`Player.cs:33597-33603`).
        assert!(matches!(
            interact_at(&mut w, 5, 20, 1, &blocked, &mut rng()),
            TileInteraction::StationInteract { .. }
        ));
    }

    // W4-c39 exec (research/114 §1h): the cake-dispatch witness DROPPED
    // with the `CakeEat` route — f34's `StationBuff` dispatch witness
    // (`621 => Some((192, 7_200))`) covers the surviving arm.

    #[test]
    fn test_DW_4_1_interact_at_dispatches_door_kinds() {
        let mut w = closed_door_world();
        let blocked = no_blocker as fn(i32, i32) -> bool;
        assert!(matches!(
            interact_at(&mut w, 10, 18, 1, &blocked, &mut rng()),
            TileInteraction::DoorOpened { .. }
        ));
        assert!(w.tile(10, 17).unwrap().kind == 11, "opened");
        assert!(matches!(
            interact_at(&mut w, 10, 18, 1, &blocked, &mut rng()),
            TileInteraction::DoorClosed { .. }
        ));
        assert!(w.tile(10, 17).unwrap().kind == 10, "closed");
    }

    #[test]
    fn test_DW_4_1_interact_at_retries_opposite_direction() {
        // `Player.cs:33151-33165`: open with the facing; while the tile is
        // still a closed door, retry with the opposite direction.
        let mut w = closed_door_world();
        for y in 17..=19 {
            set_active(&mut w, 11, y, 1);
        }
        let blocked = no_blocker as fn(i32, i32) -> bool;
        match interact_at(&mut w, 10, 18, 1, &blocked, &mut rng()) {
            TileInteraction::DoorOpened { object_drops } => assert!(object_drops.is_empty()),
            other => panic!("expected DoorOpened via retry, got {other:?}"),
        }
        for dy in 0..3i32 {
            let hinge = w.tile(9, 17 + dy).unwrap();
            assert!(hinge.active() && hinge.kind == 11);
            assert_eq!(hinge.frame_x, 36);
        }
    }

    #[test]
    fn test_DW_4_1_interact_at_blocked_door_consumes_without_drops() {
        // Both directions blocked: the click is still consumed (vanilla sets
        // `flag2` before attempting, `Player.cs:33107`) — `DoorBlocked` with
        // no drops and no world change.
        let mut w = closed_door_world();
        for y in 17..=19 {
            set_active(&mut w, 9, y, 1);
            set_active(&mut w, 11, y, 1);
        }
        let blocked = no_blocker as fn(i32, i32) -> bool;
        match interact_at(&mut w, 10, 18, 1, &blocked, &mut rng()) {
            TileInteraction::DoorBlocked { object_drops } => assert!(object_drops.is_empty()),
            other => panic!("expected DoorBlocked, got {other:?}"),
        }
        assert!(w.tile(10, 17).unwrap().kind == 10, "door intact");
    }

    #[test]
    fn test_DW_4_3_open_door_survives_missing_wall() {
        // Vanilla's `OpenDoor` has no wall/support check — a door whose wall
        // was mined away still opens (the closed-door square check is
        // type-only, `WorldGen.cs:38090-38093`).
        let mut w = closed_door_world();
        for y in 17..=19 {
            let t = w.tile_mut(10, y).unwrap();
            t.wall = 0; // no wall behind the door anywhere
        }
        let mut drops = Vec::new();
        assert!(open_door(&mut w, 10, 18, 1, &mut drops, None, &mut rng()));
        assert!(w.tile(10, 17).unwrap().kind == 11);
    }

    #[test]
    fn test_DW_4_3_broken_door_interaction_cleans_up_and_blocks() {
        // Right-clicking a partially-broken door through the dispatcher: the
        // validate cleanup kills the rest (drop recorded) and the click is
        // consumed without a cue (`DoorBlocked`).
        let mut w = closed_door_world();
        let broken = w.index(10, 19);
        w.tiles[broken] = crate::tile::Tile::default();
        let blocked = no_blocker as fn(i32, i32) -> bool;
        match interact_at(&mut w, 10, 18, 1, &blocked, &mut rng()) {
            TileInteraction::DoorBlocked { object_drops } => {
                assert_eq!(object_drops.len(), 1);
                assert_eq!(object_drops[0].tile_kind, 10);
            }
            other => panic!("expected DoorBlocked, got {other:?}"),
        }
    }

    // ---- M1.4-TO-4 phase 1 (DW-1.1 / DW-1.3 / DW-1.5): the seed and
    // planter-box placement paths -------------------------------------------

    /// The stone floor of `object_world` repainted to `kind` — the soil row
    /// `PlaceAlch`/the planter-box case judge.
    pub(super) fn soil_world(kind: u16) -> World {
        let mut w = object_world();
        for x in 0..40 {
            let i = w.index(x, 20);
            w.tiles[i].kind = kind;
        }
        w.compute_column_surface();
        w.compute_chunks();
        w
    }

    pub(super) fn set_liquid(w: &mut World, x: i32, y: i32, amount: u8, lava: bool) {
        let ti = w.index(x, y);
        let t = &mut w.tiles[ti];
        t.liquid = amount;
        if lava {
            t.flags |= crate::tile::FLAG_LIQUID_LAVA;
        }
    }

    /// The C# soil table of `PlaceAlch` (`WorldGen.cs:45818-45917`) — style →
    /// the soils it accepts (78/380 included in every style; the old
    /// `:45393-45441` citation was stale — a18-e1-4).
    pub(super) const ALCH_SOIL_TABLE: [(i32, &[u16]); 7] = [
        (0, &[2, 477, 492, 78, 380, 109]),
        (1, &[60, 78, 380]),
        (2, &[0, 59, 78, 380]),
        (3, &[661, 662, 203, 199, 23, 25, 78, 380]),
        (4, &[53, 78, 380, 116]),
        (5, &[57, 633, 78, 380]),
        (6, &[78, 380, 147, 161, 163, 164, 200]),
    ];

    #[test]
    fn test_store_1_bank_tiles_resolve_the_interaction() {
        // `Player.cs:33370-33400`'s num74 switch and its -2..-5 conversion
        // (`:33436-33453`, the 491 arm gated by `disableVoidBag < 0` at
        // `:33449`): 29 -> -2, 97 -> -3, 463 -> -4, 491 -> -5. The port's
        // interact_at returns BankOpen for each literal (the defs carry
        // Interaction::Bank too).
        for (kind, chest) in [(29, -2), (97, -3), (463, -4), (491, -5)] {
            let mut w = soil_world(2);
            set_object_cell(&mut w, 10, 20, kind, 0, 0);
            let hit = interact_at(&mut w, 10, 20, 1, &|_, _| false, &mut rng());
            assert!(
                matches!(hit, TileInteraction::BankOpen { bank } if bank == chest),
                "tile {kind} opens chest {chest}"
            );
        }
        // An ordinary tile: the C# station tail answers (`Player.cs:33597-33603`).
        let mut w = soil_world(2);
        let hit = interact_at(&mut w, 10, 20, 1, &|_, _| false, &mut rng());
        assert!(matches!(hit, TileInteraction::StationInteract { .. }));
    }

    #[test]
    fn w4_e28_the_station_buff_arms_dispatch_the_grants() {
        // W4-e28 — `Player.cs:32895-32900`: tile 125 (Crystal Ball) grants
        // buff 29 for 108000 ticks; `:32931-32936`: tile 287 (Ammo Box)
        // grants buff 93 for 108000. Both consume the click; the buff slots
        // and the cue are the app's, the dispatch only carries the row.
        for (kind, buff) in [(125u16, 29), (287u16, 93)] {
            let mut w = object_world();
            set_active(&mut w, 10, 19, kind);
            let blocked = no_blocker as fn(i32, i32) -> bool;
            match interact_at(&mut w, 10, 19, 1, &blocked, &mut rng()) {
                TileInteraction::StationBuff {
                    kind: k,
                    buff_type,
                    buff_time,
                } => {
                    assert_eq!(k, kind, "the carried tile kind");
                    assert_eq!(buff_type, buff, "tile {kind}");
                    assert_eq!(buff_time, 108000, "the 30-minute grant");
                }
                other => panic!("expected StationBuff for {kind}, got {other:?}"),
            }
            // No world write: the cell keeps its kind and frame.
            let t = w.tile(10, 19).unwrap();
            assert_eq!((t.kind, t.frame_x, t.frame_y), (kind, 0, 0));
        }
        // The neighbouring kinds keep the station tail (no over-capture).
        let mut w = object_world();
        set_active(&mut w, 10, 19, 126);
        assert!(matches!(
            interact_at(&mut w, 10, 19, 1, &no_blocker, &mut rng()),
            TileInteraction::StationInteract { .. }
        ));
    }

    #[test]
    fn w4_f34_the_five_neighbour_station_arms_dispatch_the_grants() {
        // W4-f34 — the census's remaining `TileInteractionsUse` station
        // buffs, verbatim rows (`Player.cs:32901-32930`): 621 Slice of Cake
        // → buff 192 for 7200 ticks + Item2 (:32901-32906), 464 War Table →
        // 348 + Item4 (:32907-32912), 699 Dead Cells Potion Station → 366 +
        // Item179 (:32913-32918), 377 Sharpening Station → 159 + Item37
        // (:32919-32924), 354 Bewitching Table → 150 + Item4
        // (:32925-32930). All consume the click; no world write.
        for (kind, buff, time) in [
            (621u16, 192, 7_200),
            (464, 348, 108_000),
            (699, 366, 108_000),
            (377, 159, 108_000),
            (354, 150, 108_000),
        ] {
            let mut w = object_world();
            set_active(&mut w, 10, 19, kind);
            let blocked = no_blocker as fn(i32, i32) -> bool;
            match interact_at(&mut w, 10, 19, 1, &blocked, &mut rng()) {
                TileInteraction::StationBuff {
                    kind: k,
                    buff_type,
                    buff_time,
                } => {
                    assert_eq!(k, kind, "the carried tile kind");
                    assert_eq!(buff_type, buff, "tile {kind}");
                    assert_eq!(buff_time, time, "tile {kind}'s grant duration");
                }
                other => panic!("expected StationBuff for {kind}, got {other:?}"),
            }
            // No world write: the cell keeps its kind and frame.
            let t = w.tile(10, 19).unwrap();
            assert_eq!((t.kind, t.frame_x, t.frame_y), (kind, 0, 0));
        }
        // The inactive cell of a station kind is invisible to the use path
        // (`TileInteractionsCheck`, `Player.cs:32326-32337`).
        let mut w = object_world();
        let i = w.index(10, 19);
        w.tiles[i] = Tile {
            kind: 699,
            ..Default::default()
        };
        assert!(matches!(
            interact_at(&mut w, 10, 19, 1, &no_blocker, &mut rng()),
            TileInteraction::None
        ));
    }

    // ---- Phase 2 (M1.4-BG-21): the dial triggers (356/663) -----------------

    #[test]
    fn dw_2_1_lmb_sundial_arms_fast_forward_with_cooldown() {
        // `Player.cs:32937-32945`: the click on tile 356 fires
        // `Main.Sundialing()` (SP branch, `Main.cs:6452-6465`) — the
        // FF-to-dawn flag arms and the 8-day cooldown starts.
        let mut w = object_world();
        set_active(&mut w, 10, 19, 356);
        let blocked = no_blocker as fn(i32, i32) -> bool;
        match interact_at(&mut w, 10, 19, 1, &blocked, &mut rng()) {
            TileInteraction::DialStarted { sundial } => assert!(sundial),
            other => panic!("expected DialStarted, got {other:?}"),
        }
        assert!(w.fast_forward_to_dawn);
        assert!(!w.fast_forward_to_dusk);
        assert_eq!(w.sundial_cooldown, 8);
        assert_eq!(w.moondial_cooldown, 0);
    }

    #[test]
    fn dw_2_2_retrigger_while_dialing_is_consumed_without_effect() {
        // `Player.cs:32939-32940`: the second click while
        // `fastForwardTimeToDawn` runs is still consumed (`flag2`) but the
        // gate refuses — no state change, no cue.
        let mut w = object_world();
        set_active(&mut w, 10, 19, 356);
        let blocked = no_blocker as fn(i32, i32) -> bool;
        assert!(matches!(
            interact_at(&mut w, 10, 19, 1, &blocked, &mut rng()),
            TileInteraction::DialStarted { .. }
        ));
        match interact_at(&mut w, 10, 19, 1, &blocked, &mut rng()) {
            TileInteraction::DialRefused => {}
            other => panic!("expected DialRefused, got {other:?}"),
        }
        assert!(w.fast_forward_to_dawn, "the first dial still runs");
        assert_eq!(w.sundial_cooldown, 8, "the cooldown did not restart");
    }

    #[test]
    fn dw_2_3_cooldown_blocks_the_dial_without_cue() {
        // `Player.cs:32940`: `Main.sundialCooldown == 0` is the gate's other
        // conjunct — a running cooldown refuses the dial (consumed silently,
        // no cue since `SoundID.Item4` sits behind the gate).
        let mut w = object_world();
        set_active(&mut w, 10, 19, 356);
        w.sundial_cooldown = 3;
        let blocked = no_blocker as fn(i32, i32) -> bool;
        match interact_at(&mut w, 10, 19, 1, &blocked, &mut rng()) {
            TileInteraction::DialRefused => {}
            other => panic!("expected DialRefused, got {other:?}"),
        }
        assert!(!w.fast_forward_to_dawn);
        assert_eq!(w.sundial_cooldown, 3, "the cooldown did not reset");
    }

    #[test]
    fn dw_2_4_moondial_mirrors_sundial() {
        // `Player.cs:32946-32954` + `Main.Moondialing` (`Main.cs:6467-6480`):
        // tile 663 arms the FF-to-dusk and its own 8-day cooldown.
        let mut w = object_world();
        set_active(&mut w, 10, 19, 663);
        let blocked = no_blocker as fn(i32, i32) -> bool;
        match interact_at(&mut w, 10, 19, 1, &blocked, &mut rng()) {
            TileInteraction::DialStarted { sundial } => assert!(!sundial),
            other => panic!("expected DialStarted, got {other:?}"),
        }
        assert!(w.fast_forward_to_dusk);
        assert!(!w.fast_forward_to_dawn);
        assert_eq!(w.moondial_cooldown, 8);
        assert_eq!(w.sundial_cooldown, 0);

        // The refused mirror: a re-click mid-dial is consumed, changes
        // nothing (`:32949`).
        match interact_at(&mut w, 10, 19, 1, &blocked, &mut rng()) {
            TileInteraction::DialRefused => {}
            other => panic!("expected DialRefused, got {other:?}"),
        }
        assert!(w.fast_forward_to_dusk);
        assert_eq!(w.moondial_cooldown, 8);
    }

    #[test]
    fn a06_0026_client_dial_skips_local_fast_forward_and_cue_gate() {
        // `Player.cs:32937-32954` + `Main.cs:6454-6460`/`:6469-6475`
        // (A06-0026): on a `Main.netMode == 1` client the dial branch plays
        // the cue but `Main.Sundialing`/`Moondialing` return before arming
        // the fast-forward/cooldown; the 51 send is app-side.
        let blocked = no_blocker as fn(i32, i32) -> bool;
        // Sundial with cooldown 0: fired, no local world write.
        let mut w = object_world();
        set_active(&mut w, 10, 19, 356);
        match interact_at_with_net(&mut w, 10, 19, 1, &blocked, &mut rng(), true) {
            TileInteraction::DialStarted { sundial } => assert!(sundial),
            other => panic!("expected DialStarted, got {other:?}"),
        }
        assert!(!w.fast_forward_to_dawn, "client never arms the local FF");
        assert_eq!(w.sundial_cooldown, 0, "client never starts the local cooldown");

        // Client with a running cooldown: the outer `netMode == 1` disjunct
        // still enters the arm (cue plays); the inner `cooldown == 0` gate in
        // `Main.Sundialing` leaves the send app-side, world untouched.
        let mut w = object_world();
        set_active(&mut w, 10, 19, 356);
        w.sundial_cooldown = 3;
        match interact_at_with_net(&mut w, 10, 19, 1, &blocked, &mut rng(), true) {
            TileInteraction::DialStarted { sundial } => assert!(sundial),
            other => panic!("expected DialStarted, got {other:?}"),
        }
        assert!(!w.fast_forward_to_dawn);
        assert_eq!(w.sundial_cooldown, 3, "the client cooldown is untouched");

        // Client with the FF flag already armed: the outer gate is false —
        // refused, no cue (`:32940`).
        let mut w = object_world();
        set_active(&mut w, 10, 19, 663);
        w.fast_forward_to_dusk = true;
        match interact_at_with_net(&mut w, 10, 19, 1, &blocked, &mut rng(), true) {
            TileInteraction::DialRefused => {}
            other => panic!("expected DialRefused, got {other:?}"),
        }
        assert_eq!(w.moondial_cooldown, 0);

        // Moondial mirror with cooldown 0: fired, no local write.
        let mut w = object_world();
        set_active(&mut w, 10, 19, 663);
        match interact_at_with_net(&mut w, 10, 19, 1, &blocked, &mut rng(), true) {
            TileInteraction::DialStarted { sundial } => assert!(!sundial),
            other => panic!("expected DialStarted, got {other:?}"),
        }
        assert!(!w.fast_forward_to_dusk);
        assert_eq!(w.moondial_cooldown, 0);
    }

    #[test]
    fn dw_2_6_adjacent_tiles_route_to_the_station_tail_and_air_is_none() {
        // The dispatcher routes on the clicked cell's own kind: the active
        // tiles beside/under the dial (the stone (11, 19), the floor (10, 20))
        // reach the C#'s unconditional station tail (`Player.cs:33597-33603`)
        // as `StationInteract`, only the air cell (12, 19) is `None` — the
        // old name/test claimed all three fell through (a18-e7-3).
        let mut w = object_world();
        set_active(&mut w, 10, 19, 356);
        set_active(&mut w, 11, 19, 1); // stone next to the sundial
        let blocked = no_blocker as fn(i32, i32) -> bool;
        for (x, y, air) in [(11i32, 19i32, false), (10, 20, false), (12, 19, true)] {
            let hit = interact_at(&mut w, x, y, 1, &blocked, &mut rng());
            if air {
                assert!(matches!(hit, TileInteraction::None), "({x}, {y}) is air");
            } else {
                assert!(
                    matches!(hit, TileInteraction::StationInteract { .. }),
                    "({x}, {y}) probes the station tail"
                );
            }
        }
        assert!(!w.fast_forward_to_dawn && !w.fast_forward_to_dusk);
        assert_eq!(w.sundial_cooldown, 0);
        assert_eq!(w.moondial_cooldown, 0);
    }

    /// W4-e10 — the right-click toggle family (`Player.cs:32529-32585`):
    /// the music box 139, the campfire 215, the fountain 207 and the party
    /// centre 455 answer `RightClickToggle` with the CLICKED cell (the
    /// Mech-28 click's position, the app half plays it); the nine monolith
    /// kinds answer `MonolithToggle` (their own variant, a18-e2-3). The
    /// campfire's 3×2 frameY flip is the core's; a partial campfire is KILLED
    /// by the validate cleanup (a18-e2-2 / a18-e7-5).
    #[test]
    fn w4_e10_the_right_click_toggle_family_routes_with_the_clicked_cell() {
        let blocked = no_blocker as fn(i32, i32) -> bool;
        for kind in [139u16, 207, 455] {
            let mut w = object_world();
            set_active(&mut w, 10, 19, kind);
            match interact_at(&mut w, 10, 19, 1, &blocked, &mut rng()) {
                TileInteraction::RightClickToggle {
                    x,
                    y,
                    kind: k,
                    object_drops,
                } => {
                    assert_eq!((x, y, k), (10, 19, kind));
                    assert!(object_drops.is_empty(), "no cleanup drop for {kind}");
                }
                other => panic!("kind {kind}: expected RightClickToggle, got {other:?}"),
            }
        }
        // The nine monolith kinds route to their own variant (the app arm's
        // `use_switch_monolith` flip is the wired body).
        for kind in [410u16, 480, 509, 657, 658, 720, 721, 725, 733] {
            let mut w = object_world();
            set_active(&mut w, 10, 19, kind);
            match interact_at(&mut w, 10, 19, 1, &blocked, &mut rng()) {
                TileInteraction::MonolithToggle { x, y } => assert_eq!((x, y), (10, 19)),
                other => panic!("kind {kind}: expected MonolithToggle, got {other:?}"),
            }
        }
        // The campfire: a full 3×2 at (9..12, 18..20), lit (anchor frameY
        // 0), each cell carrying its sprite frame (frameX (x-9)*18,
        // frameY (y-18)*18) — the click on the middle cell (10, 19)
        // decodes the anchor (9, 18) and flips every cell's frameY +36.
        let mut w = object_world();
        for x in 9..12 {
            for y in 18..20 {
                set_active(&mut w, x, y, 215);
                let i = w.index(x, y);
                w.tiles[i].frame_x = ((x - 9) * 18) as i16;
                w.tiles[i].frame_y = ((y - 18) * 18) as i16;
            }
        }
        match interact_at(&mut w, 10, 19, 1, &blocked, &mut rng()) {
            TileInteraction::RightClickToggle { kind: 215, .. } => {}
            other => panic!("campfire: expected RightClickToggle, got {other:?}"),
        }
        for x in 9..12 {
            for y in 18..20 {
                assert_eq!(
                    w.tile_frame_y(x, y),
                    (y - 18) * 18 + 36,
                    "the lit->unlit flip ({x},{y})"
                );
            }
        }
        // The re-click flips back (`frameY >= 36` -> -36).
        assert!(matches!(
            interact_at(&mut w, 10, 19, 1, &blocked, &mut rng()),
            TileInteraction::RightClickToggle { kind: 215, .. }
        ));
        assert_eq!(w.tile_frame_y(9, 18), 0);
        // A partial campfire (one cell missing): the click is consumed and
        // `WorldGen.ValidateTileSquareIsActiveAndOfType` (`:32545` →
        // `WorldGen.cs:38294-38330`) KILLS the rest of the square — the old
        // read-only scan kept them (the deviation a18-e2-2 / a18-e7-5).
        let mut w2 = object_world();
        for x in 9..12 {
            for y in 18..20 {
                if (x, y) != (11, 19) {
                    set_active(&mut w2, x, y, 215);
                    let i = w2.index(x, y);
                    w2.tiles[i].frame_x = ((x - 9) * 18) as i16;
                    w2.tiles[i].frame_y = ((y - 18) * 18) as i16;
                }
            }
        }
        match interact_at(&mut w2, 10, 19, 1, &blocked, &mut rng()) {
            TileInteraction::RightClickToggle {
                kind: 215,
                object_drops,
                ..
            } => assert!(
                !object_drops.is_empty(),
                "the cleanup kills surface their items (a18-e7-5)"
            ),
            other => panic!("campfire: expected RightClickToggle, got {other:?}"),
        }
        // The anchor decodes from the clicked cell's frame (18, 18) → (9, 18);
        // the 3×2 square is 9..12 × 18..20.
        for x in 9..12 {
            for y in 18..20 {
                assert!(
                    !w2.tile(x, y).unwrap().active(),
                    "the mismatching square is cleaned up ({x}, {y})"
                );
            }
        }
    }

    /// W4-e10 — the buff-station family (`Player.cs:32895-32936`): the seven
    /// right-click buff tiles answer the station-buff route (W4-f34's
    /// `StationBuff { kind, buff_type, buff_time }`) BEFORE the dial branches
    /// in the C# if/else-if chain — and the chain is followed by the
    /// UNCONDITIONAL crafting-filter tail (`:33597-33603`), so 125 also opens
    /// the filtered crafting UI. 699 also counts as a Bone Welder
    /// (`TileCountsAs` 699→13). The `kind` field lets the app side run that
    /// tail (a18-e2-1 — the app half is `doors.rs`'s
    /// `crafting_filter_tail`); this witness pins the dispatch.
    #[test]
    fn w4_e10_the_buff_station_family_routes_before_the_station_tail() {
        let blocked = no_blocker as fn(i32, i32) -> bool;
        for (kind, buff, time) in [
            (125u16, 29, 108_000),
            (621, 192, 7_200),
            (464, 348, 108_000),
            (699, 366, 108_000),
            (377, 159, 108_000),
            (354, 150, 108_000),
            (287, 93, 108_000),
        ] {
            let mut w = object_world();
            set_active(&mut w, 10, 19, kind);
            match interact_at(&mut w, 10, 19, 1, &blocked, &mut rng()) {
                TileInteraction::StationBuff {
                    kind: k,
                    buff_type,
                    buff_time,
                } => {
                    assert_eq!(k, kind, "the carried tile kind");
                    assert_eq!(buff_type, buff, "tile {kind}");
                    assert_eq!(buff_time, time, "tile {kind}");
                }
                other => panic!("kind {kind}: expected StationBuff, got {other:?}"),
            }
        }
        // An inactive station cell is invisible (`TileInteractionsCheck`).
        let mut w = object_world();
        let i = w.index(10, 19);
        w.tiles[i] = Tile {
            kind: 125,
            ..Default::default()
        };
        assert!(matches!(
            interact_at(&mut w, 10, 19, 1, &blocked, &mut rng()),
            TileInteraction::None
        ));
    }

    #[test]
    fn inactive_dial_tile_has_no_interaction() {
        // `TileInteractionsCheck` gates on active tiles only
        // (`Player.cs:32326-32337`): an inactive dial cell is invisible to
        // the use path.
        let mut w = object_world();
        let i = w.index(10, 19);
        w.tiles[i] = Tile {
            kind: 356,
            ..Default::default()
        }; // no FLAG_ACTIVE
        let blocked = no_blocker as fn(i32, i32) -> bool;
        assert!(matches!(
            interact_at(&mut w, 10, 19, 1, &blocked, &mut rng()),
            TileInteraction::None
        ));
        assert!(!w.fast_forward_to_dawn);
    }

    /// A06-0002 — `Player.cs:32749-32894`: the old weapon rack 334, the gem
    /// lock 440 (column → gem, row → on/off) and the six tile-entity kinds
    /// answer their own variants instead of falling into `StationInteract`.
    #[test]
    fn a06_0002_interact_at_dispatches_weapon_rack_gem_lock_and_te_kinds() {
        let blocked = no_blocker as fn(i32, i32) -> bool;
        // 334: `WeaponRackUse` carrying the clicked cell.
        let mut w = object_world();
        set_object_cell(&mut w, 10, 19, 334, 0, 0);
        match interact_at(&mut w, 10, 19, 1, &blocked, &mut rng()) {
            TileInteraction::WeaponRackUse { x, y } => assert_eq!((x, y), (10, 19)),
            other => panic!("kind 334: expected WeaponRackUse, got {other:?}"),
        }
        // 440: `frameX / 54` picks the gem (0→1526, 1→1524, 2→1525,
        // 3→1523, 4→1522, 5→1527, 6→3643), `frameY / 54` picks the branch.
        for (col, gem) in [
            (0i16, 1526u16),
            (1, 1524),
            (2, 1525),
            (3, 1523),
            (4, 1522),
            (5, 1527),
            (6, 3643),
        ] {
            for (row, off_y) in [(0i16, 0i16), (1, 54i16)] {
                let mut w = object_world();
                set_object_cell(&mut w, 10, 19, 440, col * 54, off_y);
                match interact_at(&mut w, 10, 19, 1, &blocked, &mut rng()) {
                    TileInteraction::GemLockUse {
                        x,
                        y,
                        row: r,
                        gem: g,
                    } => {
                        assert_eq!((x, y), (10, 19));
                        assert_eq!(r, i32::from(row), "col {col}");
                        assert_eq!(g, Some(gem), "col {col} gem");
                    }
                    other => panic!("kind 440 col {col}: expected GemLockUse, got {other:?}"),
                }
            }
        }
        // The six TE tiles: `TileEntityUse` carrying the clicked cell + kind.
        for kind in [395u16, 698, 520, 471, 470, 475] {
            let mut w = object_world();
            set_object_cell(&mut w, 10, 19, kind, 0, 0);
            match interact_at(&mut w, 10, 19, 1, &blocked, &mut rng()) {
                TileInteraction::TileEntityUse { x, y, kind: k } => {
                    assert_eq!((x, y, k), (10, 19, kind))
                }
                other => panic!("kind {kind}: expected TileEntityUse, got {other:?}"),
            }
        }
    }
}
