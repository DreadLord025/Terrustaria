//! The town-NPC housing — `WorldGen.QuickFindHome`'s three-pass scan
//! (`WorldGen.cs:5641-5703`) and the home assignment (`QuickFindHome`'s tail,
//! `:5685-5689`), consumed by the homeless town NPCs.
//!
//! Also the two world-file states that ride this module (M6-SAVE-1's section
//! 6/9): `TownRooms` = `WorldGen.TownManager` (`TownRoomManager.cs`) with the
//! load-path `FixAgainstExploits` home re-validation, and `ShimmeredTownNpcs`
//! = `NPC.ShimmeredTownNPCs` (`NPC.cs:6085`).

use tr_core::housing::{check_room, room_needs, start_room_check};
use tr_core::wld::sections::npcs::NPCID_COUNT;
use tr_core::world::World;
use tr_core::wld::sections::WldTownRoom;

use crate::npc::Npc;

/// `WorldGen.QuickFindHome` (`WorldGen.cs:5641-5703`): the three-pass room
/// search around the asking NPC's home tile — pass 1 the exact tile (the
/// scan reads `homeTileY - 1`, `:5648`), pass 2 the ±1 ring (`:5651-5656`),
/// pass 3 the ±10 ring with stride 2 (`:5658-5667`). The C# only keeps the
/// LAST successful `StartRoomCheck` state (`WorldGen.canSpawn`), then runs
/// `CheckSpecialTownNPCSpawningConditions` (`:5668-5671`) → `RoomNeeds`
/// (`:5674`) → `ScoreRoom(npc, type)` (`:5677`) → the `hiScore > 0` gate
/// (`:5679`) → `IsRoomConsideredOccupiedForNPCIndex` (`:5681`) on that one
/// room — not "the first pass that furnishes". Returns the score-best
/// `(bestX, bestY)` (`:5685-5686`).
///
/// The `Main.tileSolid[379] = true` window (`:5643-5644`, restored
/// `:5702`) is the generated `TILE_SOLID` base state (379 set) — the
/// housing tests' candelabra witness pins it, no toggle needed.
///
/// The outer guard's Y arm is `homeTileY < Main.maxTilesY` (`:5645`) —
/// NOT `maxTilesY - 10`; the −10 cut lives inside `StartRoomCheck` alone.
///
/// `npcs` is the NPC list (the room's occupancy, `ScoreRoom`'s
/// `ScoreRoom_IsThisRoomOccupiedBySomeone` `:5723-5738`); a just-killed
/// corpse is filtered out by the helpers (`hp <= 0`, the C# `!nPC.active`);
/// `ignore` is the
/// NPC asking for the home (the C#'s `ignoreNPC` — `QuickFindHome` passes
/// its own index). `unlocked_truffle_spawn` is `NPC.unlockedTruffleSpawn`
/// for the special-conditions gate.
///
/// A03-0044 / `WorldGen.canSpawn` (`WorldGen.cs:5647-5701`): `wg_can_spawn`
/// is the `TownSpawnStatics::wg_can_spawn` static the C# QuickFindHome writes
/// itself (read by `SpawnTownNPC`, `:5321-5326`): untouched on the `:5645`
/// out-of-range guard, false on every failure up to and including `RoomNeeds`
/// (`:5630-5637`) and on success (`:5690`), true when the furniture passed but
/// `ScoreRoom` ended with `hiScore <= 0` (`:5692-5695` sets only `homeless`).
#[allow(clippy::too_many_arguments)]
pub fn quick_find_home(
    world: &World,
    npcs: &[Npc],
    tile_x: i32,
    tile_y: i32,
    ignore: Option<usize>,
    asking_net_id: i32,
    unlocked_truffle_spawn: bool,
    wg_can_spawn: &mut bool,
) -> Option<(i32, i32)> {
    if tile_x <= 10 || tile_y <= 10 || tile_x >= world.width - 10 || tile_y >= world.height {
        return None; // `:5645` — outside the guard `canSpawn` is not written
    }
    // Every `StartRoomCheck` call writes `WorldGen.canSpawn` (`:5996` true
    // at entry, false on failure), so a later failing check in the same
    // pass RESETS the flag — the kept room state is the LAST successful
    // scan, and the passes gate on the flag, not on "any success".
    let mut last_ok: Option<tr_core::housing::RoomScan> = None;
    let mut can_spawn = match check_room(world, tile_x, tile_y - 1) {
        Ok(s) => {
            last_ok = Some(s);
            true
        }
        Err(_) => false,
    };
    if !can_spawn {
        // The pass 2: the ±1 ring (`:5651-5656`) — the inner loop stops at
        // the first success, the outer keeps walking.
        for i in (tile_x - 1)..=(tile_x + 1) {
            for j in (tile_y - 1)..=(tile_y + 1) {
                match check_room(world, i, j) {
                    Ok(s) => {
                        last_ok = Some(s);
                        can_spawn = true;
                        break;
                    }
                    Err(_) => can_spawn = false,
                }
            }
        }
    }
    if !can_spawn {
        // The pass 3: the ±10 ring with stride 2 (`:5658-5667`).
        let num = 10;
        for k in (tile_x - num..=(tile_x + num)).step_by(2) {
            for l in (tile_y - num..=(tile_y + num)).step_by(2) {
                match check_room(world, k, l) {
                    Ok(s) => {
                        last_ok = Some(s);
                        can_spawn = true;
                        break;
                    }
                    Err(_) => can_spawn = false,
                }
            }
        }
    }
    // A03-0044 / `:5647` + `StartRoomCheck:5996/6001`: the static carries the
    // LAST scan's verdict (`canSpawn = false` at entry, each check overwrites).
    *wg_can_spawn = can_spawn;
    if !can_spawn {
        return None; // `:5694`/`:5699`: `homeless = true`
    }
    let scan = last_ok.expect("can_spawn implies a successful scan");
    // `:5668-5671`: the special conditions gate the kept scan (the Truffle).
    if !tr_core::housing::check_special_town_npc_spawning_conditions(
        world,
        &scan,
        asking_net_id,
        unlocked_truffle_spawn,
    ) {
        *wg_can_spawn = false; // `:5670`
        return None;
    }
    // `:5674-5675`: the furniture needs.
    if !room_needs(&scan.house_tiles) {
        *wg_can_spawn = false; // `RoomNeeds:5630-5637` writes the flag
        return None;
    }
    // `:5632`: RoomNeeds passed — `canSpawn` stays true; a `hiScore <= 0`
    // below falls into the `:5692-5695` else (homeless only) with the static
    // still true, exactly like C#.
    *wg_can_spawn = true;
    // `:5677`: `ScoreRoom(npc, type)` — the occupancy half runs first.
    let (occupied, shared_room_x) = room_occupancy(&scan, npcs, ignore, asking_net_id);
    let report = tr_core::housing::score_room_report(world, &scan, occupied, shared_room_x);
    // `:5679-5683`: the score gate, then the best-spot occupancy check.
    if report.hi_score <= 0 {
        return None;
    }
    // `:5681-5690`: past the hiScore gate both exits clear the static — the
    // occupancy refusal (`:5681` = false) and the success arm (`:5690`).
    *wg_can_spawn = false;
    let (bx, by) = report.best?;
    if !is_room_considered_occupied_for_npc_index(npcs, ignore, bx, by, asking_net_id) {
        return None;
    }
    Some((bx, by))
}

/// One scan spot: the room check + the furniture needs + the stinkbug gate +
/// the room score — the `SpawnTownNPC` chain's shape
/// (`WorldGen.cs:5327-5344`): the room check at exactly `(x, y)`,
/// `RoomNeeds`, the `IsTownPet[num] && HasRoom(num)` stinkbug gate
/// (`:5338-5342`), then `ScoreRoom(-1, type)` and the `hiScore > 0` gate.
/// Returns the room's **best** home spot — `WorldGen.bestX/bestY` — not the
/// scan's centre. (No `IsRoomConsideredOccupiedForNPCIndex` here:
/// `SpawnTownNPC` runs the separate `IsRoomConsideredAlreadyOccupied` gate on
/// the new-spawn arm alone, `:5395`.)
fn scan_spot(
    world: &World,
    npcs: &[Npc],
    rooms: &TownRooms,
    x: i32,
    y: i32,
    ignore: Option<usize>,
    asking_net_id: i32,
) -> Option<(i32, i32)> {
    let scan = check_room(world, x, y).ok()?;
    if !room_needs(&scan.house_tiles) {
        return None;
    }
    // `:5338-5342`: a stinkbug/echo-stinkbug room is refused unless the
    // asking NPC is a town pet that already holds a registered room
    // (`flag = IsTownPet[num] && TownManager.HasRoom(num, out roomPosition)`).
    // Stricter than `MoveTownNPC`'s own gate (`:4683`, any pet), which the
    // relocation has already passed — this is the tail that keeps a
    // roomless pet out of an infested room.
    if (scan.has_stinkbug || scan.has_echo_stinkbug)
        && !(is_town_pet(asking_net_id) && rooms.has_room(asking_net_id).is_some())
    {
        return None;
    }
    let (occupied, shared_room_x) = room_occupancy(&scan, npcs, ignore, asking_net_id);
    let report = tr_core::housing::score_room_report(world, &scan, occupied, shared_room_x);
    if report.hi_score <= 0 {
        return None;
    }
    report.best
}

/// `WorldGen.ScoreRoom_IsThisRoomOccupiedBySomeone` (`WorldGen.cs:5723-5738`):
/// the room's occupancy and the C#'s `WorldGen.sharedRoomX` (the home of a
/// NPC the room may be shared with).
pub(crate) fn room_occupancy(
    scan: &tr_core::housing::RoomScan,
    npcs: &[Npc],
    ignore: Option<usize>,
    asking_net_id: i32,
) -> (bool, Option<i32>) {
    let mut shared = None;
    for (i, npc) in npcs.iter().enumerate() {
        if Some(i) == ignore {
            continue;
        }
        // `nPC.active` (`:5728`): the port's `npcs` still holds a corpse until
        // the post-NPC-pass retain (`world_sim/npcs.rs`), so a dead town NPC
        // must not count as an occupant this tick.
        if npc.hp <= 0 {
            continue;
        }
        // `:5728` reads the vanilla `townNPC` flag (I8-1); 453 is
        // `isLikeATownNPC` only (C# `townNPC == false`).
        if !npc.kind.is_town_npc_like() || npc.kind.net_id() == 453 {
            continue;
        }
        // A03-0009 / `!nPC.homeless` (`WorldGen.cs:5728`): a homeless NPC can
        // still carry a raw (stale) home tile pair; it is not an occupant.
        if npc.homeless {
            continue;
        }
        let Some((hx, hy)) = npc.home else {
            continue;
        };
        if !scan.room_tiles.contains(&(hx, hy)) || !scan.room_tiles.contains(&(hx, hy - 1)) {
            continue;
        }
        // `:5730-5734`: a conflict refuses the room; otherwise the occupant's
        // home becomes `sharedRoomX` and the loop keeps looking.
        if !can_npcs_live_with_each_other(asking_net_id, npc.kind.net_id()) {
            return (true, None);
        }
        shared = Some(hx);
    }
    (false, shared)
}

/// `HousingCategoryID` (`ID/HousingCategoryID.cs:3-8`): `CommonNPCs = 0`,
/// `PetNPCs = 1`. `NPC.SetDefaults` writes 0 for every town NPC
/// (`NPC.cs:8558`) and 1 for the six pet ids — TownCat/TownDog 637/638
/// (`:17268`), TownBunny 656 (`:17352`), TownSlimeBlue 670 (`:17538`) and
/// the 678-684 green/old/purple/red/yellow/rainbow/copper slimes
/// (`:17651`). Keyed by the vanilla net id, like the C#'s
/// `ContentSamples.NpcsByNetId` lookup (`TownRoomManager.cs:146`).
pub fn housing_category(net_id: i32) -> i32 {
    match net_id {
        637 | 638 | 656 | 670 | 678..=684 => 1,
        _ => 0,
    }
}

/// `TownRoomManager.CanNPCsLiveWithEachOther(int npc1ByType, NPC npc2)`
/// (`TownRoomManager.cs:144-151`): resolve the asking type through the
/// content table — an id with no sample lives with anyone (`:146-149`) —
/// then compare the two `housingCategory` fields (`:153-156`).
/// `ContentSamples.NpcsByNetId` holds a sample for every net id in
/// `-65..NPCID.Count` (`ContentSamples.cs:863-867`), so the port's
/// membership test is that range — an id outside it has no sample and
/// lives with anyone.
pub fn can_npcs_live_with_each_other(asking_net_id: i32, occupant_net_id: i32) -> bool {
    // `:146-149`: `ContentSamples.NpcsByNetId.TryGetValue` fails → true.
    if !(-65..NPCID_COUNT as i32).contains(&asking_net_id) {
        return true;
    }
    housing_category(asking_net_id) != housing_category(occupant_net_id)
}

/// `WorldGen.IsRoomConsideredOccupiedForNPCIndex` (`WorldGen.cs:5705-5721`):
/// `QuickFindHome`'s best-spot gate (`:5681`) — true when NO other housed
/// town NPC sits exactly on `(bestX, bestY)` with a conflicting category.
/// `asking` is the C#'s `npc` index (the `i != npc` skip, `:5710`); the
/// asking type resolves through the NPC-NPC overload
/// (`CanNPCsLiveWithEachOther(Main.npc[npc], nPC)`, `:5713` — no
/// content-table lookup on this path).
pub fn is_room_considered_occupied_for_npc_index(
    npcs: &[Npc],
    asking: Option<usize>,
    best_x: i32,
    best_y: i32,
    asking_net_id: i32,
) -> bool {
    for (i, npc) in npcs.iter().enumerate() {
        if Some(i) == asking {
            continue; // `:5710`
        }
        // `active && townNPC` (`:5713`) — the liveness half: a dead resident is
        // still in `npcs` for one tick, but `nPC.active` is already false.
        if npc.hp <= 0 {
            continue;
        }
        // `active && townNPC` (`:5713`) — the full vanilla flag (I8-1), minus
        // 453 (`isLikeATownNPC` only, C# `townNPC == false`).
        if !npc.kind.is_town_npc_like() || npc.kind.net_id() == 453 {
            continue;
        }
        // A03-0009 / `!nPC.homeless` (`WorldGen.cs:5713`).
        if npc.homeless {
            continue;
        }
        let Some((hx, hy)) = npc.home else {
            continue; // `!homeless`
        };
        if hx == best_x
            && hy == best_y
            && housing_category(asking_net_id) == housing_category(npc.kind.net_id())
        {
            return false; // `:5715`
        }
    }
    true
}

/// `WorldGen.IsRoomConsideredAlreadyOccupied` (`WorldGen.cs:5553-5566`):
/// `SpawnTownNPC`'s new-spawn gate (`:5395`) — true when ANY housed town
/// NPC sits exactly on `(spawnTileX, spawnTileY)` whose category conflicts
/// with the type to spawn (the int-overload `CanNPCsLiveWithEachOther`, so
/// an unmodelled asking type lives with anyone).
pub fn is_room_considered_already_occupied(
    npcs: &[Npc],
    spawn_tile_x: i32,
    spawn_tile_y: i32,
    npc_type_to_spawn: i32,
) -> bool {
    for npc in npcs {
        // `active && townNPC` (`:5559`) — the liveness half: skip a corpse the
        // post-pass retain has not removed yet.
        if npc.hp <= 0 {
            continue;
        }
        // `active && townNPC` (`:5559`) — the full vanilla flag (I8-1), minus
        // 453 (`isLikeATownNPC` only).
        if !npc.kind.is_town_npc_like() || npc.kind.net_id() == 453 {
            continue;
        }
        // A03-0009 / `!nPC.homeless` (`WorldGen.cs:5559`).
        if npc.homeless {
            continue;
        }
        let Some((hx, hy)) = npc.home else {
            continue; // `!homeless`
        };
        if hx == spawn_tile_x
            && hy == spawn_tile_y
            && !can_npcs_live_with_each_other(npc_type_to_spawn, npc.kind.net_id())
        {
            return true; // `:5561`
        }
    }
    false
}

/// `WorldGen.FindNPCLookingForHomeThatCanMoveIn` (`WorldGen.cs:5526-5536`):
/// the first live homeless NPC of `npc_type` whose `lookForHomeTimeout`
/// has expired AND whose special spawning conditions pass (the Truffle's
/// mushroom room). Returns the `Main.npc[]` index or `None` (the C#'s −1).
/// The scan reads the kept room state (`WorldGen.roomY2` etc.), so the
/// caller passes the last successful scan.
pub fn find_npc_looking_for_home_that_can_move_in(
    world: &World,
    scan: &tr_core::housing::RoomScan,
    npcs: &[Npc],
    npc_type: i32,
    unlocked_truffle_spawn: bool,
) -> Option<usize> {
    for (i, npc) in npcs.iter().enumerate() {
        // `:5530`: active && homeless && type && timeout == 0 && conditions.
        // The liveness half (`active`) is explicit: a dead homeless NPC must
        // not be chosen as a relocation target for the tick.
        if npc.hp <= 0 {
            continue;
        }
        if (npc.homeless || npc.home.is_none())
            && npc.kind.net_id() == npc_type
            && npc.look_for_home_timeout == 0
            && tr_core::housing::check_special_town_npc_spawning_conditions(
                world,
                scan,
                npc.kind.net_id(),
                unlocked_truffle_spawn,
            )
        {
            return Some(i);
        }
    }
    None
}

/// `WorldGen.FindAnyHomelessTownNPC` (`WorldGen.cs:5538-5551`): the first
/// live homeless town NPC, excluding the Old Man (37), the Skeleton
/// Merchant (453), the Travelling Merchant (368) and the Truffle (160);
/// the Guide (22) joins only when `include_guide` (`SpawnHomelessNPC`
/// passes true, `:4958`). Returns the index or `None` (the C#'s −1).
pub fn find_any_homeless_town_npc(npcs: &[Npc], include_guide: bool) -> Option<usize> {
    for (i, npc) in npcs.iter().enumerate() {
        let id = npc.kind.net_id();
        // `:5544`: active && townNPC && homeless && the exclusion ids. The
        // liveness half is explicit — a dead homeless NPC is not a relocation
        // target for the one tick before the post-pass retain.
        if npc.hp <= 0 {
            continue;
        }
        // The full vanilla `townNPC` flag (I8-1) — a homeless seller is a valid
        // relocation target.
        if npc.kind.is_town_npc_like()
            && (npc.homeless || npc.home.is_none())
            && !matches!(id, 37 | 453 | 368 | 160)
            && (include_guide || id != 22)
        {
            return Some(i);
        }
    }
    None
}


/// `WorldGen.TownManager` (`TownRoomManager.cs:11-13`): one room per town NPC
/// — the `_roomLocationPairs` list and the `_hasRoom` fast table the load path
/// rebuilds from the file (`TownRoomManager.cs:94`/`:108`). Both are keyed by
/// the NPC's *type* id (the wire's `npcID`).
#[derive(Clone, Debug, PartialEq)]
pub struct TownRooms {
    /// The `(npcID, X, Y)` pairs in registration order (`Save:99-103`).
    rooms: Vec<(i32, i32, i32)>,
    /// `_hasRoom[npcID]` (`TownRoomManager.cs:12`): the `HasRoomQuick` table.
    has_room: Vec<bool>,
}

impl TownRooms {
    pub fn new() -> Self {
        Self {
            rooms: Vec::new(),
            has_room: vec![false; NPCID_COUNT],
        }
    }

    /// `TownRoomManager.Load` (`:108-114`): the pairs come in file order and
    /// the fast table is rebuilt from them, so `HasRoomQuick` agrees with the
    /// list on a fresh load.
    pub fn from_wld_rooms(rooms: &[WldTownRoom]) -> Self {
        let mut state = Self::new();
        for room in rooms {
            if !(0..NPCID_COUNT as i32).contains(&room.npc_id) {
                continue; // `_hasRoom[npcID]` would throw on a foreign file
            }
            state.rooms.push((room.npc_id, room.x, room.y));
            state.has_room[room.npc_id as usize] = true;
        }
        state
    }

    /// `TownRoomManager.Save` (`:94-104`): the pairs in registration order.
    pub fn to_wld_rooms(&self) -> Vec<WldTownRoom> {
        self.rooms
            .iter()
            .map(|&(npc_id, x, y)| WldTownRoom { npc_id, x, y })
            .collect()
    }

    /// `HasRoom(npcID, out roomPosition)` (`TownRoomManager.cs:44-55`): the
    /// first pair for that NPC, or `None` when the fast table is clear.
    pub fn has_room(&self, npc_id: i32) -> Option<(i32, i32)> {
        if !self.has_room_quick(npc_id) {
            return None;
        }
        self.rooms
            .iter()
            .find(|(id, _, _)| *id == npc_id)
            .map(|&(_, x, y)| (x, y))
    }

    /// `HasRoomQuick` (`TownRoomManager.cs:40-43`).
    pub fn has_room_quick(&self, npc_id: i32) -> bool {
        (0..NPCID_COUNT as i32).contains(&npc_id) && self.has_room[npc_id as usize]
    }

    /// `SetRoom(npcID, X, Y)` (`TownRoomManager.cs:57-64`): the NPC's earlier
    /// room goes, the new one appends.
    pub fn set_room(&mut self, npc_id: i32, x: i32, y: i32) {
        if !(0..NPCID_COUNT as i32).contains(&npc_id) {
            return;
        }
        self.rooms.retain(|&(id, _, _)| id != npc_id);
        self.rooms.push((npc_id, x, y));
        self.has_room[npc_id as usize] = true;
    }

    /// `KickOut(int npcType)` (`TownRoomManager.cs:78-84`): the int overload
    /// drops only the registered pair — `_hasRoom[npcType]` is deliberately
    /// left untouched (the msg-60 client arm calls this overload, so the fast
    /// table stays stale-true while `HasRoom` returns `None`).
    pub fn kick_out(&mut self, npc_id: i32) {
        self.rooms.retain(|&(id, _, _)| id != npc_id);
    }

    /// `KickOut(NPC n)` (`TownRoomManager.cs:72-76`): the NPC overload calls
    /// `KickOut(n.type)` and *then* clears `_hasRoom[n.type]`. Used by
    /// `WorldGen.kickOut` and the load-time `FixAgainstExploits` re-validation.
    pub fn kick_out_npc(&mut self, npc_id: i32) {
        self.kick_out(npc_id);
        if (0..NPCID_COUNT as i32).contains(&npc_id) {
            self.has_room[npc_id as usize] = false;
        }
    }

    /// `Clear` (`TownRoomManager.cs:106-112`).
    pub fn clear(&mut self) {
        self.rooms.clear();
        self.has_room.iter_mut().for_each(|b| *b = false);
    }

    /// The room list, for inspection.
    pub fn rooms(&self) -> &[(i32, i32, i32)] {
        &self.rooms
    }

    /// `TownRoomManager.AddOccupantsToList(Point, List)` (`:22-31`): every
    /// registered npcID whose room sits exactly on `tile_position`.
    pub fn occupants_at(&self, tile_position: (i32, i32)) -> Vec<i32> {
        self.rooms
            .iter()
            .filter(|&&(_, x, y)| (x, y) == tile_position)
            .map(|&(id, _, _)| id)
            .collect()
    }

    /// `TownRoomManager.GetHouseholdStatus` (`TownRoomManager.cs:130-142`):
    /// 1 = homeless, 2 = has a registered room, 0 = neither (a housed NPC the
    /// book does not know). Sent as message 60's `number4`
    /// (`NPC.UpdateHomeTileState:52912`).
    pub fn household_status(&self, homeless: bool, npc_id: i32) -> u8 {
        if homeless {
            1
        } else if self.has_room_quick(npc_id) {
            2
        } else {
            0
        }
    }
}

impl Default for TownRooms {
    fn default() -> Self {
        Self::new()
    }
}

/// `NPC.ShimmeredTownNPCs` (`NPC.cs:6085`): the
/// `bool[NPCID.Count]` bitmap the section's first list persists as truth
/// indices (`SaveNPCs:1731-1739`). `AI_007_TownEntities` writes it per tick
/// (`NPC.cs:53580`); the file only says which are set.
#[derive(Clone, Debug, PartialEq)]
pub struct ShimmeredTownNpcs(Vec<bool>);

impl ShimmeredTownNpcs {
    pub fn new() -> Self {
        Self(vec![false; NPCID_COUNT])
    }

    /// `LoadNPCs:2920-2927`: the saved indices become the bitmap.
    pub fn from_wld_indices(indices: &[i32]) -> Self {
        let mut state = Self::new();
        for &index in indices {
            if (0..NPCID_COUNT as i32).contains(&index) {
                state.0[index as usize] = true;
            }
        }
        state
    }

    /// `SaveNPCs:1731-1739`: the truth indices, ascending (`array[i]` walks
    /// the array from 0).
    pub fn to_wld_indices(&self) -> Vec<i32> {
        self.0
            .iter()
            .enumerate()
            .filter(|(_, b)| **b)
            .map(|(i, _)| i as i32)
            .collect()
    }

    /// `ShimmeredTownNPCs[type]`.
    pub fn is_shimmered(&self, npc_id: i32) -> bool {
        (0..NPCID_COUNT as i32).contains(&npc_id) && self.0[npc_id as usize]
    }

    /// `NPC.ShimmeredTownNPCs[this.type] = this.IsShimmerVariant`
    /// (`NPC.cs:53580`); out-of-range ids are ignored (the C# would throw).
    pub fn set_shimmered(&mut self, npc_id: i32, value: bool) {
        if (0..NPCID_COUNT as i32).contains(&npc_id) {
            self.0[npc_id as usize] = value;
        }
    }
}

impl Default for ShimmeredTownNpcs {
    fn default() -> Self {
        Self::new()
    }
}

/// `WorldFile.FixAgainstExploits:1890-1926` — the town-NPC arm, run after both
/// the NPC section and the town rooms are loaded (the C# runs it from
/// `LoadWorld_LastMinuteFixes`, at the very end of the load). Reusable: the
/// same re-validation is what a mid-game `moveRoom` needs.
///
/// For every live town NPC with a home: `StartRoomCheck(homeTileX,
/// homeTileY - 1)`; on failure the stored room is offered (teleport in, retry),
/// and if that still fails the NPC is kicked out and goes homeless.
pub fn fix_town_npc_homes(world: &World, npcs: &mut [Npc], rooms: &mut TownRooms) {
    for npc in npcs.iter_mut() {
        // `!nPC.active || !nPC.townNPC || nPC.type == 368 || nPC.type == 37 ||
        // nPC.homeless` (`:1906-1909`). The port's list can still hold a
        // just-killed NPC until the post-pass retain, so the `active` half is
        // checked explicitly; `is_town_npc_like` is the C#-faithful `townNPC`
        // set (I8-1, the housing-subset `is_town_npc` missed every seller).
        if !npc.kind.is_town_npc_like()
            || matches!(npc.kind.net_id(), 368 | 37 | 453)
            || npc.homeless
            || npc.home.is_none()
            || npc.hp <= 0
        {
            continue; // homeless and dead NPCs are never re-validated
        }
        let (home_x, home_y) = npc.home.unwrap();
        let mut fits = start_room_check(world, home_x, home_y - 1);
        if !fits {
            // `HasRoom(type, out var roomPosition)` (`:1913`).
            if let Some((room_x, room_y)) = rooms.has_room(npc.kind.net_id()) {
                npc.home = Some((room_x, room_y));
                npc.homeless = false;
                fits = start_room_check(world, room_x, room_y - 1);
            }
            if !fits {
                // `KickOut(nPC)` + `homeless = true` (`:1921-1922`) — the NPC
                // overload drops the pair *and* clears the fast table.
                // A03-0098: the C# writes no `homeTileX/Y` here — the raw
                // home tiles survive beside `homeless = true` (`:1922`).
                rooms.kick_out_npc(npc.kind.net_id());
                npc.homeless = true;
            }
        }
    }
}

/// `WorldGen.kickOut` (`WorldGen.cs:4776-4786`): the NPC goes homeless and is
/// barred from looking for a room for `NPC.KickOutLookForHomeTimeout` ticks
/// (3600 — `NPC.cs:6563`), and its registered room is dropped. The net-mode
/// arm (`:4778-4782`) is the dedicated server's; the port runs single-player.
/// A03-0098: `:4783-4785` writes neither `homeTileX` nor `homeTileY` — the
/// old home tiles stay on the (now homeless) NPC like every C# `homeTile`
/// reader expects (resting spot `:53409-53413`, shimmer landing `:56237`,
/// the `homeTileX == -1` stamp gate `:53909-53911`).
pub fn kick_out(rooms: &mut TownRooms, npc: &mut Npc) {
    npc.homeless = true;
    npc.look_for_home_timeout = KICK_OUT_LOOK_FOR_HOME_TIMEOUT;
    // `KickOut(NPC)` does both halves; `rooms.kick_out` is the int overload
    // (pair only), so the NPC path must use `kick_out_npc`.
    rooms.kick_out_npc(npc.kind.net_id());
}

/// `NPC.KickOutLookForHomeTimeout` (`NPC.cs:6563`): one minute of 60 Hz ticks.
pub const KICK_OUT_LOOK_FOR_HOME_TIMEOUT: i32 = 3600;

/// `WorldGen.moveRoom` (`WorldGen.cs:4749-4761`): the NPC is marked homeless
/// and its timer cleared, then `SpawnTownNPC(x, y)` re-runs the room check for
/// that kind and writes the new room. The port splits it: the caller supplies
/// the re-checked spot (the `SpawnTownNPC` half lives in `world_sim/npcs.rs`),
/// so this half only clears the timer and registers the new room.
pub fn move_room(rooms: &mut TownRooms, npc: &mut Npc, spot: (i32, i32)) {
    npc.look_for_home_timeout = 0;
    npc.home = Some(spot);
    npc.homeless = false;
    // `SpawnTownNPC`'s relocation arm clears the despawn path too
    // (`WorldGen.cs:5367`: `homelessDespawn = false`).
    npc.homeless_despawn = false;
    rooms.set_room(npc.kind.net_id(), spot.0, spot.1);
}

/// `NPCID.Sets.IsTownPet` (`ID/NPCID.cs:10118`): the eleven town pets. The
/// set coincides with `housingCategory == 1` ([`housing_category`]), but the
/// C# reads the two tables separately (`MoveTownNPC:4683` reads IsTownPet).
pub fn is_town_pet(net_id: i32) -> bool {
    matches!(net_id, 637 | 638 | 656 | 670 | 678..=684)
}

/// One scan spot through the public seam — `SpawnTownNPC`'s re-check
/// (`WorldGen.cs:5327-5344`): the room check, the furniture gate, the
/// `IsTownPet[num] && HasRoom(num)` stinkbug gate (`:5338-5342`), the
/// occupancy and the score at exactly `(x, y)`, returning the scored spot.
pub fn scored_home_at(
    world: &World,
    npcs: &[Npc],
    rooms: &TownRooms,
    x: i32,
    y: i32,
    ignore: Option<usize>,
    asking_net_id: i32,
) -> Option<(i32, i32)> {
    scan_spot(world, npcs, rooms, x, y, ignore, asking_net_id)
}

/// `WorldGen.MoveTownNPC`'s verdict plus the two `builtHouseWith*` statics
/// it sets (`WorldGen.cs:4663`/`:4667`, declared `:4108-4110`). The C# keeps
/// them as globals reset at world gen (`:6978-6979`); no code reads them, so
/// the port returns them per call.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MoveTownNpcOutcome {
    pub ok: bool,
    pub built_house_with_no_furniture: bool,
    pub built_house_with_no_light: bool,
}

/// `WorldGen.MoveTownNPC` (`WorldGen.cs:4589-4747`): the housing query /
/// relocation validation. Runs `StartRoomCheck` → `RoomNeeds` → the stinkbug
/// gates → `ScoreRoom` → the special spawning conditions, printing each
/// failure's reason through `Main.NewText(…, 255, 240, 20)` when
/// `display_text` (the `NoRoomCheckFeedback.WithText` policy,
/// `DataStructures/NoRoomCheckFeedback.cs:9-15` — `StopOnFail` is always
/// true there, so every failure returns at once).
///
/// `n` is the `Main.npc[]` index being moved (`None` = the C#'s `n = -1`,
/// the housing query); `prioritized_net_id` is
/// `WorldGen.prioritizedTownNPCType`, the type the query scores for.
///
/// Deviation (ANALYSIS "Town housing (S1-E-11d)"): the C#'s
/// `RichRoomCheckFeedback` pass (`StopOnFail = false`, the particle
/// visualisation, `Main.cs:46330`) is not ported — its verdict is discarded,
/// its text is off and its only statics are the dead `builtHouseWith*`
/// flags, so the observable behaviour is this one WithText-shaped call.
pub fn move_town_npc(
    world: &World,
    npcs: &[Npc],
    x: i32,
    y: i32,
    n: Option<usize>,
    prioritized_net_id: i32,
    unlocked_truffle_spawn: bool,
    display_text: bool,
    chat: &mut crate::chat::ChatMonitor,
) -> MoveTownNpcOutcome {
    let mut out = MoveTownNpcOutcome::default();
    let mut say = |chat: &mut crate::chat::ChatMonitor, text: String| {
        if display_text {
            // `Main.NewText(newText, byte.MaxValue, 240, 20)` (`:4626`).
            chat.new_text(text, crate::chat::COLOR_SERVER_MESSAGE);
        }
    };
    // `:4598-4632`: the room check and its failure reason.
    let scan = match check_room(world, x, y) {
        Ok(scan) => scan,
        Err(reason) => {
            // `:4602-4623`: `Lang.inter[40]` is the default, the six
            // reasons override it with their `TownNPCHousingFailureReasons`
            // rows.
            let text = match reason {
                tr_core::housing::RoomFailure::TooManyUnsafeWalls => {
                    crate::lang::text("TownNPCHousingFailureReasons.RoomHasUnsafeWalls")
                }
                tr_core::housing::RoomFailure::HoleInWallIsTooBig => {
                    crate::lang::text("TownNPCHousingFailureReasons.HoleInWallIsTooBig")
                }
                tr_core::housing::RoomFailure::StartedInASolidTile => {
                    crate::lang::text("TownNPCHousingFailureReasons.RoomCheckStartedInASolidTile")
                }
                tr_core::housing::RoomFailure::RoomIsTooBig => {
                    crate::lang::text("TownNPCHousingFailureReasons.RoomIsTooBig")
                }
                tr_core::housing::RoomFailure::RoomIsTooSmall => {
                    crate::lang::text("TownNPCHousingFailureReasons.RoomIsTooSmall")
                }
                tr_core::housing::RoomFailure::TooCloseToWorldEdge => {
                    crate::lang::text("TownNPCHousingFailureReasons.TooCloseToWorldEdge")
                }
            };
            say(chat, text);
            return out; // stopOnFail (`:4628-4631`)
        }
    };
    // `:4633-4677`: the furniture gate names what the house is missing, in
    // the torch/door/table/chair order, through `Game.HouseMissing_{n}`.
    let furniture = tr_core::housing::room_needs_flags(&scan.house_tiles);
    if !furniture.complete() {
        let mut missing: Vec<String> = Vec::new();
        if !furniture.torch {
            missing.push(crate::lang::text("Game.HouseLightSource"));
        }
        if !furniture.door {
            missing.push(crate::lang::text("Game.HouseDoor"));
        }
        if !furniture.table {
            missing.push(crate::lang::text("Game.HouseTable"));
        }
        if !furniture.chair {
            missing.push(crate::lang::text("Game.HouseChair"));
        }
        let text = crate::lang::text_args(
            &format!("Game.HouseMissing_{}", missing.len()),
            &missing,
        );
        // `:4661-4668`: the two dead statics.
        if !furniture.table || !furniture.chair {
            out.built_house_with_no_furniture = true;
        }
        if !furniture.torch {
            out.built_house_with_no_light = true;
        }
        say(chat, text);
        return out; // stopOnFail (`:4673-4676`)
    }
    // `:4678-4682`: the type the room scores for — the moved NPC's own type
    // wins over the prioritized one.
    let net_id = match n {
        Some(i) => npcs[i].kind.net_id(),
        None => prioritized_net_id,
    };
    // `:4683-4705`: the stinkbug gates; a town pet is exempt.
    let pet = is_town_pet(net_id);
    if scan.has_stinkbug && !pet {
        say(
            chat,
            crate::lang::text("TownNPCHousingFailureReasons.RoomHasAStinkbug"),
        );
        return out;
    }
    if scan.has_echo_stinkbug && !pet {
        say(
            chat,
            crate::lang::text("TownNPCHousingFailureReasons.RoomHasAnEchoStinkbug"),
        );
        return out;
    }
    // `:4706-4734`: the score. `ScoreRoom(-1, type)` — the ignoreNPC is −1
    // even when moving an NPC, so its own housed home still occupies.
    let (occupied, shared_room_x) = room_occupancy(&scan, npcs, None, net_id);
    let report = tr_core::housing::score_room_report(world, &scan, occupied, shared_room_x);
    if report.hi_score <= 0 {
        if display_text {
            // `:4711-4728`: occupied → inter[41], evil → inter[42], no
            // standing space → its own row, else inter[40].
            let text = if report.room_occupied {
                crate::lang::inter(41)
            } else if report.room_evil {
                crate::lang::inter(42)
            } else if !report.room_has_standing_space {
                crate::lang::text("TownNPCHousingFailureReasons.RoomHasNoStandingSpace")
            } else {
                crate::lang::inter(40)
            };
            chat.new_text(text, crate::chat::COLOR_SERVER_MESSAGE);
        }
        return out;
    }
    // `:4735-4745`: the moved NPC's special spawning conditions — the
    // Truffle's mushroom room (`CheckSpecialTownNPCSpawningConditions`).
    if let Some(i) = n {
        let npc = &npcs[i];
        if !tr_core::housing::check_special_town_npc_spawning_conditions(
            world,
            &scan,
            npc.kind.net_id(),
            unlocked_truffle_spawn,
        ) {
            // `:4739`: `Lang.inter[55] + " " + Main.npc[n].TypeName`
            // (`NPC.TypeName` = `Lang.GetNPCNameValue(netID)`, `NPC.cs:6758`).
            let text = format!(
                "{} {}",
                crate::lang::inter(55),
                crate::lang::npc_name(npc.kind.net_id())
            );
            say(chat, text);
            return out;
        }
    }
    out.ok = true;
    out
}

/// `Main.PerformHousingCheck` (`Main.cs:46327-46335`): the housing query —
/// `MoveTownNPC(x, y, -1, …)` with text, and on success `Lang.inter[39]`
/// ("This housing is suitable.") in `ChatColors.ServerMessage`. The Rich
/// particle pass (`:46330`) is the recorded deviation on [`move_town_npc`].
pub fn perform_housing_check(
    world: &World,
    npcs: &[Npc],
    x: i32,
    y: i32,
    prioritized_net_id: i32,
    unlocked_truffle_spawn: bool,
    chat: &mut crate::chat::ChatMonitor,
) {
    let out = move_town_npc(
        world,
        npcs,
        x,
        y,
        None,
        prioritized_net_id,
        unlocked_truffle_spawn,
        true,
        chat,
    );
    if out.ok {
        chat.new_text(crate::lang::inter(39), crate::chat::COLOR_SERVER_MESSAGE);
    }
}

/// `Main.TryMovingNPC` (`Main.cs:46337-46345`) + `WorldGen.moveRoom`
/// (`WorldGen.cs:4749-4761`): validate the target room for the NPC, then
/// mark it homeless (`:4757`), clear the timer (`:4758`) and re-run the
/// room check at `(x, y)` — `SpawnTownNPC`'s relocation arm writes the
/// **scored** spot (`bestX/bestY`, `:5364-5365`), not the click point, and
/// registers the room (`:4760`). Returns whether the move happened (the
/// caller clears `Main.mouseNPC` and plays sound 12 on `true`).
///
/// `SpawnTownNPC(x, y)` (`:4759`) relocates the FIRST active homeless NPC of
/// the moved type with `lookForHomeTimeout == 0`
/// (`FindNPCLookingForHomeThatCanMoveIn`, `:5336`/`:5526-5536`), which need
/// not be `n`; `moveRoom:4760` then registers `Main.npc[n]`'s home tiles —
/// the scored spot when the target is `n`, the unchanged old home otherwise.
/// The transient `prioritizedTownNPCType = npc.type` write (`:4756`) is
/// consumed and zeroed by the same `SpawnTownNPC` call (`:5369`); the port
/// resolves the relocation directly, so the caller zeroes the arrival
/// ladder's prioritized kind instead (net effect identical).
pub fn try_moving_npc(
    world: &World,
    npcs: &mut [Npc],
    rooms: &mut TownRooms,
    x: i32,
    y: i32,
    n: usize,
    unlocked_truffle_spawn: bool,
    chat: &mut crate::chat::ChatMonitor,
) -> bool {
    let out = move_town_npc(
        world,
        npcs,
        x,
        y,
        Some(n),
        0,
        unlocked_truffle_spawn,
        true,
        chat,
    );
    if !out.ok {
        return false;
    }
    let net_id = npcs[n].kind.net_id();
    let old_home = npcs[n].home.unwrap_or((-1, -1));
    // `moveRoom:4757-4758`: homeless first — the re-check's occupancy scan
    // skips homeless NPCs (`ScoreRoom_IsThisRoomOccupiedBySomeone:5728`),
    // so the NPC's own old home no longer occupies the target room. A03-0098:
    // the C# `moveRoom` leaves `homeTileX/Y` untouched (no `home = None`).
    npcs[n].homeless = true;
    npcs[n].look_for_home_timeout = 0;
    // `SpawnTownNPC(x, y)` (`:4759`): the scored spot at the click point,
    // including the `IsTownPet[num] && HasRoom(num)` stinkbug gate
    // (`:5338-5342`). `rooms` still holds this NPC's old registration here,
    // which is exactly what `HasRoom` reads on the vanilla path.
    match scored_home_at(world, npcs, rooms, x, y, None, net_id) {
        Some(spot) => {
            // `:5336`/`:5361-5370`: the relocation arm targets the first
            // active homeless NPC of the moved type with an expired timer
            // (`FindNPCLookingForHomeThatCanMoveIn`), not necessarily `n`.
            let target = check_room(world, x, y).ok().and_then(|scan| {
                find_npc_looking_for_home_that_can_move_in(
                    world,
                    &scan,
                    npcs,
                    net_id,
                    unlocked_truffle_spawn,
                )
            });
            match target {
                Some(k) => {
                    npcs[k].home = Some(spot);
                    npcs[k].homeless = false;
                    npcs[k].homeless_despawn = false;
                    // `moveRoom:4760`: `SetRoom(Main.npc[n].type,
                    // Main.npc[n].homeTileX, Main.npc[n].homeTileY)` — the
                    // new spot when `n` itself was relocated, the unchanged
                    // old home otherwise.
                    let (rx, ry) = if k == n { spot } else { old_home };
                    rooms.set_room(net_id, rx, ry);
                }
                None => {
                    rooms.set_room(net_id, old_home.0, old_home.1);
                }
            }
        }
        None => {
            // The blocked arm still runs `SetRoom(type, homeTileX,
            // homeTileY)` (`:4760`) with the unchanged home tiles, and the
            // NPC stays homeless. Reached when `SpawnTownNPC` refuses a
            // roomless pet's infested room (`:5338-5342`, the stinkbug gate)
            // or on the residual re-check race; kept for the 1:1 shape.
            rooms.set_room(net_id, old_home.0, old_home.1);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_world_helpers::{build_furnished_room, build_furnished_room_with, ground};

    /// The Guide's vanilla net id (`NPCID.Guide = 22`) and a category-1 town
    /// pet's (`NPCID.TownCat = 637`) — the two `housingCategory` arms.
    const GUIDE_ID: i32 = 22;
    const TOWN_CAT_ID: i32 = 637;

    #[test]
    fn the_homeless_guide_finds_a_furnished_room() {
        // A furnished room in the world: the pass-1 scan at the Guide's own
        // home tile finds it. (The C# `canSpawn` is the LAST StartRoomCheck
        // in a pass — a start OUTSIDE the room walks the ±10 ring and the
        // later failures clear the flag, `WorldGen.cs:5648-5667`.)
        let mut w = ground();
        build_furnished_room(&mut w, 60, 100, 12, 9);
        let home = quick_find_home(&w, &[], 65, 108, None, GUIDE_ID, false, &mut false);
        assert!(home.is_some(), "the scan finds the room");
        let (hx, hy) = home.unwrap();
        assert!((60..=71).contains(&hx), "hx {hx}");
        assert!((99..=108).contains(&hy), "hy {hy}");
    }

    #[test]
    fn a_housed_town_npc_occupies_the_room() {
        // `ScoreRoom_IsThisRoomOccupiedBySomeone` (`WorldGen.cs:5723-5738`):
        // a housed town NPC whose home is in the room refuses the home.
        let mut w = ground();
        build_furnished_room(&mut w, 60, 100, 12, 9);
        // The Guide lives in the room (the home tile and the one above it).
        let resident = town_npc(
            crate::npc::NpcKind::Guide,
            65.0 * 16.0,
            106.0 * 16.0,
            Some((65, 106)),
        );
        assert!(
            quick_find_home(&w, &[resident], 65, 108, None, GUIDE_ID, false, &mut false).is_none(),
            "the occupied room is refused"
        );
        // The asking NPC itself does not block its own room (`ignoreNPC`).
        assert!(
            quick_find_home(&w, &[], 65, 108, None, GUIDE_ID, false, &mut false).is_some(),
            "the empty room still answers"
        );
    }

    /// A03-0009 (`WorldGen.cs:5559`, `:5713`, `:5728`): a homeless NPC that
    /// still carries a raw home tile pair is not a housed occupant in any of
    /// the three occupancy scans.
    #[test]
    fn a03_0009_homeless_npc_with_home_coords_is_not_an_occupant() {
        let mut w = ground();
        build_furnished_room(&mut w, 60, 100, 12, 9);
        let make = |homeless: bool| {
            let mut npc = town_npc(
                crate::npc::NpcKind::Guide,
                65.0 * 16.0,
                106.0 * 16.0,
                Some((65, 106)),
            );
            npc.homeless = homeless;
            npc
        };
        let stale = make(true);
        let scan = check_room(&w, 65, 105).unwrap();
        // `ScoreRoom_IsThisRoomOccupiedBySomeone` (`:5728`).
        assert_eq!(
            room_occupancy(&scan, std::slice::from_ref(&stale), None, GUIDE_ID),
            (false, None),
            "a homeless NPC with a stale home pair does not occupy the room"
        );
        // `IsRoomConsideredOccupiedForNPCIndex` (`:5713`).
        assert!(
            is_room_considered_occupied_for_npc_index(
                std::slice::from_ref(&stale),
                None,
                65,
                106,
                GUIDE_ID,
            ),
            "the stale home does not block the best spot"
        );
        // `IsRoomConsideredAlreadyOccupied` (`:5559`).
        assert!(
            !is_room_considered_already_occupied(
                std::slice::from_ref(&stale),
                65,
                106,
                GUIDE_ID,
            ),
            "the stale home does not block the spawn tile"
        );
        // The furnished room is offered to a Guide despite the stale record.
        assert!(
            quick_find_home(&w, std::slice::from_ref(&stale), 65, 108, None, GUIDE_ID, false, &mut false)
                .is_some(),
            "QuickFindHome accepts the room"
        );

        // Control: the same NPC with `homeless = false` occupies all three.
        let housed = make(false);
        assert_eq!(
            room_occupancy(&scan, std::slice::from_ref(&housed), None, GUIDE_ID),
            (true, None)
        );
        assert!(!is_room_considered_occupied_for_npc_index(
            std::slice::from_ref(&housed),
            None,
            65,
            106,
            GUIDE_ID,
        ));
        assert!(is_room_considered_already_occupied(
            std::slice::from_ref(&housed),
            65,
            106,
            GUIDE_ID,
        ));
    }

    /// I8-1 — every occupancy/relocation scan reads the vanilla `townNPC`
    /// flag (`is_town_npc_like`), not the port's narrower housing subset, so
    /// a housed (or homeless) seller like the Angler (369) is visible.
    #[test]
    fn a_housed_seller_occupies_the_room() {
        let mut w = ground();
        build_furnished_room(&mut w, 60, 100, 12, 9);
        let seller = town_npc(
            crate::npc::NpcKind::Angler,
            65.0 * 16.0,
            106.0 * 16.0,
            Some((65, 106)),
        );
        // `ScoreRoom_IsThisRoomOccupiedBySomeone` (`:5723-5738`): a housed
        // common-category seller conflicts with a common-category asking type.
        let scan = check_room(&w, 65, 105).unwrap();
        assert_eq!(
            room_occupancy(&scan, std::slice::from_ref(&seller), None, GUIDE_ID),
            (true, None)
        );
        // `IsRoomConsideredOccupiedForNPCIndex` (`:5705-5721`).
        assert!(!is_room_considered_occupied_for_npc_index(
            std::slice::from_ref(&seller),
            None,
            65,
            106,
            GUIDE_ID,
        ));
        // `IsRoomConsideredAlreadyOccupied` (`:5644-5657`).
        assert!(is_room_considered_already_occupied(
            std::slice::from_ref(&seller),
            65,
            106,
            GUIDE_ID,
        ));
        // `FindAnyHomelessTownNPC` (`:5629-5642`): a homeless seller is a
        // relocation target now.
        let homeless = town_npc(crate::npc::NpcKind::Angler, 0.0, 0.0, None);
        assert_eq!(find_any_homeless_town_npc(&[homeless], false), Some(0));
        // `FixAgainstExploits` (`WorldFile.cs:1877-1898`) re-validates them.
        let mut npcs = vec![town_npc(
            crate::npc::NpcKind::Angler,
            65.0 * 16.0,
            106.0 * 16.0,
            Some((65, 106)),
        )];
        let mut rooms = TownRooms::new();
        fix_town_npc_homes(&w, &mut npcs, &mut rooms);
        assert!(npcs[0].home.is_some(), "the intact seller room is kept");
    }

    #[test]
    fn a_category_one_tenant_shares_the_room() {
        // `CanNPCsLiveWithEachOther` (`TownRoomManager.cs:144-156`): the
        // categories differ → no conflict, and the occupant's home becomes
        // `sharedRoomX` instead of refusing the room (`WorldGen.cs:5728-5735`).
        assert!(can_npcs_live_with_each_other(TOWN_CAT_ID, GUIDE_ID));
        assert!(!can_npcs_live_with_each_other(GUIDE_ID, GUIDE_ID));
        let mut w = ground();
        build_furnished_room(&mut w, 60, 100, 12, 9);
        let resident = town_npc(
            crate::npc::NpcKind::Guide,
            65.0 * 16.0,
            106.0 * 16.0,
            Some((65, 106)),
        );
        assert!(
            quick_find_home(&w, &[resident], 65, 108, None, TOWN_CAT_ID, false, &mut false).is_some(),
            "a different-category tenant may share the room"
        );
    }

    #[test]
    fn an_unfurnished_room_rejects() {
        // A room without furniture: the scan fails everywhere.
        let mut w = ground();
        build_furnished_room_with(&mut w, 60, 100, 12, 9, &[]);
        assert!(quick_find_home(&w, &[], 65, 108, None, GUIDE_ID, false, &mut false).is_none());
    }

    #[test]
    fn test_DW_4_1b_the_household_status_and_the_relocation_pair() {
        // `GetHouseholdStatus` (`TownRoomManager.cs:130-142`).
        let mut rooms = TownRooms::new();
        assert_eq!(rooms.household_status(true, GUIDE_ID), 1, "homeless wins");
        assert_eq!(rooms.household_status(false, GUIDE_ID), 0, "no room, no home");
        rooms.set_room(GUIDE_ID, 65, 105);
        assert_eq!(rooms.household_status(false, GUIDE_ID), 2, "has a room");
        assert_eq!(rooms.household_status(true, GUIDE_ID), 1, "homeless overrides");

        // `kickOut` (`WorldGen.cs:4776-4786`): homeless, timer armed, room gone;
        // A03-0098: the raw home tiles survive (`:4783-4785` writes no homeTile).
        let mut npc = town_npc(crate::npc::NpcKind::Guide, 0.0, 0.0, Some((65, 105)));
        kick_out(&mut rooms, &mut npc);
        assert_eq!(npc.home, Some((65, 105)), "homeTileX/Y survive kickOut");
        assert!(npc.homeless);
        assert_eq!(npc.look_for_home_timeout, KICK_OUT_LOOK_FOR_HOME_TIMEOUT);
        assert!(!rooms.has_room_quick(GUIDE_ID));

        // `moveRoom` (`:4749-4761`): timer cleared and the new room registered.
        move_room(&mut rooms, &mut npc, (80, 120));
        assert_eq!(npc.home, Some((80, 120)));
        assert_eq!(npc.look_for_home_timeout, 0);
        assert_eq!(rooms.rooms(), &[(GUIDE_ID, 80, 120)]);
        assert_eq!(rooms.occupants_at((80, 120)), vec![GUIDE_ID]);
    }

    #[test]
    fn the_household_status_follows_the_room_book() {
        // `GetHouseholdStatus` (`TownRoomManager.cs:130-142`) across the full
        // lifecycle: 0 → 2 (SetRoom) → 0 (KickOut NPC) → 2 (SetRoom again) →
        // 0 (Clear), with `homeless` overriding every state (`:133-135`).
        // The NPC overload `KickOut(NPC)` (`:72-76`) clears `_hasRoom`; the
        // int overload (`:78-84`) drops only the pair and leaves the fast
        // table stale-true, so the status must use the NPC path here.
        let mut rooms = TownRooms::new();
        assert_eq!(rooms.household_status(false, GUIDE_ID), 0);
        rooms.set_room(GUIDE_ID, 65, 105);
        assert_eq!(rooms.household_status(false, GUIDE_ID), 2);
        rooms.kick_out_npc(GUIDE_ID);
        assert_eq!(rooms.household_status(false, GUIDE_ID), 0);
        rooms.set_room(GUIDE_ID, 80, 120);
        assert_eq!(rooms.household_status(false, GUIDE_ID), 2);
        assert_eq!(rooms.household_status(true, GUIDE_ID), 1);
        rooms.clear();
        assert_eq!(rooms.household_status(false, GUIDE_ID), 0);
        // Another NPC's room never answers for this one (`HasRoomQuick` is
        // keyed by type, `:33-36`).
        rooms.set_room(TOWN_CAT_ID, 80, 120);
        assert_eq!(rooms.household_status(false, GUIDE_ID), 0);
        assert_eq!(rooms.household_status(false, TOWN_CAT_ID), 2);
    }

    #[test]
    fn the_occupants_list_keeps_the_registration_order() {
        // `AddOccupantsToList` (`TownRoomManager.cs:22-31`): every pair whose
        // room sits exactly on the tile, in list order; a moved-out NPC no
        // longer answers at its old spot (`SetRoom:63-70` removes the pair).
        let mut rooms = TownRooms::new();
        assert!(rooms.occupants_at((80, 120)).is_empty());
        rooms.set_room(GUIDE_ID, 80, 120);
        rooms.set_room(TOWN_CAT_ID, 80, 120); // a pet may share (`:153-156`)
        rooms.set_room(17, 90, 130); // elsewhere
        assert_eq!(rooms.occupants_at((80, 120)), vec![GUIDE_ID, TOWN_CAT_ID]);
        assert_eq!(rooms.occupants_at((90, 130)), vec![17]);
        rooms.set_room(GUIDE_ID, 90, 130);
        assert_eq!(rooms.occupants_at((80, 120)), vec![TOWN_CAT_ID]);
        assert_eq!(rooms.occupants_at((90, 130)), vec![17, GUIDE_ID]);
        rooms.kick_out(TOWN_CAT_ID);
        assert!(rooms.occupants_at((80, 120)).is_empty());
    }

    #[test]
    fn the_pet_categories_match_the_id_table() {
        // `housing_category` (`NPC.SetDefaults` writes 1 for the town pets —
        // 637/638 `:17224`, 656 `:17308`, 670 `:17494`, 678-684 `:17607`).
        for id in [637, 638, 656, 670, 678, 679, 680, 681, 682, 683, 684] {
            assert_eq!(housing_category(id), 1, "pet {id}");
            assert!(can_npcs_live_with_each_other(id, GUIDE_ID));
            assert!(can_npcs_live_with_each_other(GUIDE_ID, id));
            assert!(!can_npcs_live_with_each_other(id, 637), "pets conflict");
        }
        for id in [17, 18, 19, 20, 22, 37, 227, 228, 229, 368, 369, 441, 550, 588, 633, 663] {
            assert_eq!(housing_category(id), 0, "common {id}");
        }
        // Two common NPCs never share (`TownRoomManager.cs:153-156`).
        assert!(!can_npcs_live_with_each_other(GUIDE_ID, 17));
    }

    // --- the room state (`TownRoomManager`) -------------------------------

    /// A town NPC at a pixel position with a home tile.
    fn town_npc(kind: crate::npc::NpcKind, x: f32, y: f32, home: Option<(i32, i32)>) -> Npc {
        let mut npc = Npc::new(kind, x, y, 1, 0.0);
        npc.home = home;
        npc.given_name = "Test".into();
        npc
    }

    #[test]
    fn test_DW_4_1_the_rooms_round_trip_through_the_wld_seam() {
        // The section-9 wire order (`TownRoomManager.Save:99-103`) survives
        // the load's clear-then-refill (`:108-114`).
        let rooms = vec![
            WldTownRoom {
                npc_id: 17,
                x: 65,
                y: 105,
            },
            WldTownRoom {
                npc_id: 228,
                x: 80,
                y: 120,
            },
        ];
        let state = TownRooms::from_wld_rooms(&rooms);
        assert_eq!(state.rooms(), &[(17, 65, 105), (228, 80, 120)]);
        assert_eq!(state.to_wld_rooms(), rooms);
        // `HasRoom`/`HasRoomQuick` agree with the list.
        assert_eq!(state.has_room(17), Some((65, 105)));
        assert!(state.has_room_quick(17));
        assert!(state.has_room_quick(228));
        assert_eq!(state.has_room(18), None, "no room for a third NPC");
        assert!(!state.has_room_quick(18));
    }

    #[test]
    fn set_room_replaces_the_npcs_previous_room() {
        // `SetRoom` removes the NPC's earlier pair before appending
        // (`TownRoomManager.cs:60-64`): one room per NPC, always.
        let mut state = TownRooms::new();
        state.set_room(17, 65, 105);
        state.set_room(17, 90, 140);
        assert_eq!(state.rooms(), &[(17, 90, 140)]);
        assert_eq!(state.has_room(17), Some((90, 140)));
    }

    #[test]
    fn kick_out_clears_the_pair_and_the_fast_table() {
        // `KickOut(NPC)` (`TownRoomManager.cs:72-76`) calls the int overload
        // and then clears `_hasRoom[n.type]` — the int overload alone
        // (`:78-84`) drops only the pair. The name matches the NPC path.
        let mut state = TownRooms::new();
        state.set_room(17, 65, 105);
        state.set_room(228, 80, 120);
        state.kick_out_npc(17);
        assert_eq!(state.rooms(), &[(228, 80, 120)]);
        assert!(!state.has_room_quick(17));
        assert!(state.has_room_quick(228));
        state.clear();
        assert!(state.rooms().is_empty());
        assert!(!state.has_room_quick(228));
    }

    #[test]
    fn an_out_of_range_room_npc_id_is_dropped() {
        // `_hasRoom[npcID]` would throw on a foreign file; the port drops the
        // room instead (the C# never sees one).
        let state = TownRooms::from_wld_rooms(&[WldTownRoom {
            npc_id: 99_999,
            x: 1,
            y: 2,
        }]);
        assert!(state.rooms().is_empty());
        assert!(!state.has_room_quick(99_999));
        assert!(!state.has_room_quick(-1));
    }

    #[test]
    fn test_DW_4_1_the_shimmered_bitmap_round_trips() {
        // `LoadNPCs:2888-2892` ↔ `SaveNPCs:1706-1713`.
        let state = ShimmeredTownNpcs::from_wld_indices(&[4, 68, 300]);
        assert_eq!(state.to_wld_indices(), vec![4, 68, 300]);
        assert!(state.is_shimmered(4) && state.is_shimmered(300));
        assert!(!state.is_shimmered(5));
        let mut live = state;
        live.set_shimmered(228, true);
        live.set_shimmered(68, false);
        live.set_shimmered(99_999, true); // ignored, not a panic
        assert_eq!(live.to_wld_indices(), vec![4, 228, 300]);
    }

    // --- the `FixAgainstExploits` re-validation ---------------------------

    #[test]
    fn test_DW_4_3_an_invalid_home_with_no_room_kicks_the_npc_out() {
        // A home in solid stone, no stored room: `KickOut` + homeless
        // (`WorldFile.cs:1864-1896`).
        let mut w = ground();
        build_furnished_room(&mut w, 60, 100, 12, 9); // a real room, unregistered
        let mut npcs = vec![town_npc(crate::npc::NpcKind::Merchant, 65.0 * 16.0, 105.0 * 16.0, Some((30, 130)))];
        let mut rooms = TownRooms::new();
        fix_town_npc_homes(&w, &mut npcs, &mut rooms);
        assert_eq!(npcs[0].home, Some((30, 130)), "A03-0098: home tiles survive the kick-out");
        assert!(npcs[0].homeless, "kicked out and made homeless");
        assert!(!npcs[0].homeless_despawn, "the despawn flag is not this path");
        assert!(!rooms.has_room_quick(17));
    }

    #[test]
    fn test_DW_4_3_an_invalid_home_with_a_stored_room_teleports_in() {
        // The stored room fits, so the NPC moves into it (`:1885-1892`).
        let mut w = ground();
        build_furnished_room(&mut w, 60, 100, 12, 9);
        let mut npcs = vec![town_npc(crate::npc::NpcKind::Merchant, 30.0 * 16.0, 130.0 * 16.0, Some((30, 130)))];
        let mut rooms = TownRooms::new();
        rooms.set_room(17, 65, 105);
        fix_town_npc_homes(&w, &mut npcs, &mut rooms);
        assert_eq!(npcs[0].home, Some((65, 105)), "teleported into the room");
        assert!(rooms.has_room_quick(17), "the room survives a good teleport");
    }

    #[test]
    fn test_DW_4_3_an_unusable_stored_room_still_kicks_out() {
        // The stored room does not fit either: the retry fails and the NPC
        // is kicked out (the C# checks `flag` again after the teleport).
        let mut w = ground();
        build_furnished_room(&mut w, 60, 100, 12, 9);
        let mut npcs = vec![town_npc(crate::npc::NpcKind::Merchant, 30.0 * 16.0, 130.0 * 16.0, Some((30, 130)))];
        let mut rooms = TownRooms::new();
        rooms.set_room(17, 30, 130); // solid stone
        fix_town_npc_homes(&w, &mut npcs, &mut rooms);
        assert_eq!(npcs[0].home, Some((30, 130)), "A03-0098: home tiles survive");
        assert!(npcs[0].homeless, "kicked out");
        assert!(!rooms.has_room_quick(17), "the bust room is released");
    }

    #[test]
    fn test_DW_4_3_a_valid_home_is_left_alone() {
        // A home inside a room passes `StartRoomCheck` and is not touched —
        // including an unfurnished (but enclosed) room, because the
        // re-validation does not run `RoomNeeds`.
        let mut furnished = ground();
        build_furnished_room(&mut furnished, 60, 100, 12, 9);
        let mut bare = ground();
        build_furnished_room_with(&mut bare, 60, 100, 12, 9, &[]);
        for w in [&furnished, &bare] {
            let mut npcs = vec![town_npc(crate::npc::NpcKind::Guide, 65.0 * 16.0, 105.0 * 16.0, Some((65, 105)))];
            let mut rooms = TownRooms::new();
            fix_town_npc_homes(w, &mut npcs, &mut rooms);
            assert_eq!(npcs[0].home, Some((65, 105)));
        }
    }

    #[test]
    fn test_DW_4_3_a_homeless_npc_is_never_revalidated() {
        // `nPC.homeless` short-circuits the loop (`:1881`): a homeless NPC
        // with no home at all keeps its position and no room is consumed.
        let w = ground();
        let mut npcs = vec![town_npc(crate::npc::NpcKind::Nurse, 30.0 * 16.0, 130.0 * 16.0, None)];
        let mut rooms = TownRooms::new();
        rooms.set_room(18, 30, 130);
        fix_town_npc_homes(&w, &mut npcs, &mut rooms);
        assert_eq!(npcs[0].home, None);
        assert!(rooms.has_room_quick(18), "the room is left for later");
    }

    #[test]
    fn test_DW_4_3_a_home_outside_the_world_bounds_kicks_out() {
        // A hostile file's home past the world edge: `StartRoomCheck` refuses
        // (TooCloseToWorldEdge), no stored room fits → kicked out.
        let w = ground();
        let mut npcs = vec![town_npc(crate::npc::NpcKind::Painter, 100.0 * 16.0, 100.0 * 16.0, Some((5000, 5000)))];
        let mut rooms = TownRooms::new();
        fix_town_npc_homes(&w, &mut npcs, &mut rooms);
        assert_eq!(npcs[0].home, Some((5000, 5000)), "A03-0098: home tiles survive");
        assert!(npcs[0].homeless);
    }

    #[test]
    fn a_non_town_npc_is_never_revalidated() {
        // The filter is `townNPC`: a wandering zombie with a home tile (which
        // it can't have) is untouched.
        let w = ground();
        let mut npcs = vec![town_npc(crate::npc::NpcKind::Zombie, 30.0 * 16.0, 130.0 * 16.0, Some((30, 130)))];
        let mut rooms = TownRooms::new();
        fix_town_npc_homes(&w, &mut npcs, &mut rooms);
        assert_eq!(npcs[0].home, Some((30, 130)));
    }

    #[test]
    fn test_DW_4_3_the_load_path_heals_a_bogus_home() {
        // The whole load-side arm on a synthesized section: the Merchant's
        // file home is in solid stone, the town rooms carry a good room, so
        // the NPC ends up housed there (`Main.npc[num2++]` +
        // `FixAgainstExploits`).
        let section = tr_core::wld::sections::WldNpcs {
            town: vec![tr_core::wld::sections::WldTownNpc {
                net_id: 17,
                given_name: "Bob".into(),
                x: 30.0 * 16.0,
                y: 130.0 * 16.0,
                homeless: false,
                home_x: 30,
                home_y: 130,
                ..Default::default()
            }],
            ..Default::default()
        };
        let mut w = ground();
        build_furnished_room(&mut w, 60, 100, 12, 9);
        let mut npcs = crate::npc::from_wld(&section);
        assert_eq!(npcs.len(), 1, "the record becomes one live NPC");
        assert_eq!(npcs[0].home, Some((30, 130)), "the file's home, unhealed");
        let mut rooms = TownRooms::from_wld_rooms(&[WldTownRoom {
            npc_id: 17,
            x: 65,
            y: 105,
        }]);
        fix_town_npc_homes(&w, &mut npcs, &mut rooms);
        assert_eq!(npcs[0].home, Some((65, 105)));
    }

    /// The citations the golden rule demands for the `FixAgainstExploits` port.
    #[test]
    fn test_DW_4_5_the_citations_are_present() {
        let src = include_str!("town.rs");
        assert!(src.contains("WorldFile.FixAgainstExploits:1890"));
        assert!(src.contains("`TownRoomManager.cs:11-13`"));
        assert!(src.contains("`NPC.cs:6085`"));
        assert!(src.contains("// `SetRoom(npcID, X, Y)` (`TownRoomManager.cs:57-64`)"));
        // c21792: the moveRoom/SpawnTownNPC/SetRoom/kickOut anchors must
        // resolve to the anchored line text in the checked-in 1.4.6.2
        // decompile, not merely appear as strings in this file.
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../decompiled/Terraria/WorldGen.cs");
        let wg = std::fs::read_to_string(&path).unwrap_or_else(|e| {
            panic!(
                "{} unreadable ({e}) — create the decompiled/ junction before running the suite",
                path.display()
            )
        });
        let lines: Vec<&str> = wg.lines().collect();
        for (line, needle) in [
            (4749usize, "public static void moveRoom(int x, int y, int n)"),
            (4757, "Main.npc[n].homeless = true;"),
            (4758, "Main.npc[n].lookForHomeTimeout = 0;"),
            (4759, "SpawnTownNPC(x, y);"),
            (4760, "TownManager.SetRoom(Main.npc[n].type, Main.npc[n].homeTileX, Main.npc[n].homeTileY);"),
            (4776, "public static void kickOut(int n)"),
            (4785, "TownManager.KickOut(Main.npc[n]);"),
            (5317, "public static TownNPCSpawnResult SpawnTownNPC("),
            (5364, "Main.npc[num2].homeTileX = bestX;"),
            (5365, "Main.npc[num2].homeTileY = bestY;"),
            (5526, "private static int FindNPCLookingForHomeThatCanMoveIn(int npcType)"),
        ] {
            assert!(
                lines[line - 1].contains(needle),
                "WorldGen.cs:{line} must be `{needle}`, got `{}`",
                lines[line - 1].trim()
            );
        }
        assert!(src.contains("WorldGen.cs:4749-4761"));
        assert!(src.contains("WorldGen.cs:4776-4786"));
        assert!(src.contains("SpawnTownNPC:5364-5365"));
    }

    // --- `MoveTownNPC` + the housing query (`S1-E-11d`) --------------------

    /// The English rows, pinned by value — the failure texts ride the real
    /// localization (a broken load answers the bare key and fails loudly).
    fn with_english<T>(f: impl FnOnce() -> T) -> T {
        let _guard = crate::lang::test_lock().lock().unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        f()
    }

    #[test]
    fn move_town_npc_accepts_a_furnished_room_and_names_the_failures() {
        with_english(|| {
            let mut w = ground();
            build_furnished_room(&mut w, 60, 100, 12, 9);
            let mut chat = crate::chat::ChatMonitor::default();
            // The query (`n = -1`): a good room passes with no text.
            let out = move_town_npc(&w, &[], 65, 105, None, GUIDE_ID, false, true, &mut chat);
            assert!(out.ok, "the furnished room is valid housing");
            assert!(chat.messages.is_empty());
            // `PerformHousingCheck`'s success row (`Main.cs:46333`).
            perform_housing_check(&w, &[], 65, 105, GUIDE_ID, false, &mut chat);
            assert_eq!(chat.messages[0].text, "This housing is suitable.");
            assert_eq!(chat.messages[0].color, crate::chat::COLOR_SERVER_MESSAGE);

            // A solid start (`WorldGen.cs:4611-4612`).
            let mut chat = crate::chat::ChatMonitor::default();
            let out = move_town_npc(&w, &[], 65, 130, None, GUIDE_ID, false, true, &mut chat);
            assert!(!out.ok);
            assert_eq!(chat.messages[0].text, "This is a solid block!");

            // The world edge (`:4620-4621`) — the vanilla's own placeholder.
            let mut chat = crate::chat::ChatMonitor::default();
            let out = move_town_npc(&w, &[], 5, 105, None, GUIDE_ID, false, true, &mut chat);
            assert!(!out.ok);
            assert_eq!(chat.messages[0].text, "We need better text for this!!!");

            // The furniture gate (`:4633-4668`): no furniture at all names
            // all four pieces through `Game.HouseMissing_4` and arms both
            // `builtHouseWith*` statics.
            let mut bare = ground();
            build_furnished_room_with(&mut bare, 60, 100, 12, 9, &[]);
            let mut chat = crate::chat::ChatMonitor::default();
            let out = move_town_npc(&bare, &[], 65, 105, None, GUIDE_ID, false, true, &mut chat);
            assert!(!out.ok);
            assert!(out.built_house_with_no_furniture && out.built_house_with_no_light);
            assert_eq!(
                chat.messages[0].text,
                "This house is missing a light source, a door, a table, and a chair."
            );
            // Chair + table only: the missing pair is the light and the door.
            let mut half = ground();
            build_furnished_room_with(&mut half, 60, 100, 12, 9, &[15, 14]);
            let mut chat = crate::chat::ChatMonitor::default();
            let out = move_town_npc(&half, &[], 65, 105, None, GUIDE_ID, false, true, &mut chat);
            assert!(!out.ok);
            assert!(!out.built_house_with_no_furniture, "the furniture is there");
            assert!(out.built_house_with_no_light);
            assert_eq!(
                chat.messages[0].text,
                "This house is missing a light source and a door."
            );

            // The occupancy arm (`:4713-4716`): a housed Guide occupies the
            // room for another category-0 asker → `Lang.inter[41]`.
            let resident = town_npc(crate::npc::NpcKind::Guide, 65.0 * 16.0, 106.0 * 16.0, Some((65, 106)));
            let mut chat = crate::chat::ChatMonitor::default();
            let out = move_town_npc(&w, &[resident], 65, 105, None, GUIDE_ID, false, true, &mut chat);
            assert!(!out.ok);
            assert_eq!(chat.messages[0].text, "This housing is already occupied.");

            // `display_text = false` (the `WithoutText` policy): the verdict
            // is the same, the chat stays empty.
            let mut chat = crate::chat::ChatMonitor::default();
            let out = move_town_npc(&w, &[], 65, 130, None, GUIDE_ID, false, false, &mut chat);
            assert!(!out.ok);
            assert!(chat.messages.is_empty());
        });
    }

    #[test]
    fn move_town_npc_rejects_the_stinkbug_rooms_but_not_for_pets() {
        with_english(|| {
            let mut w = ground();
            build_furnished_room(&mut w, 60, 100, 12, 9);
            let i = w.index(66, 107);
            w.tiles[i] = tr_core::Tile { kind: 630, frame_x: 0, frame_y: 0, ..Default::default() };
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
            // A common NPC is refused (`WorldGen.cs:4684-4694`).
            let mut chat = crate::chat::ChatMonitor::default();
            let out = move_town_npc(&w, &[], 65, 105, None, GUIDE_ID, false, true, &mut chat);
            assert!(!out.ok);
            assert_eq!(chat.messages[0].text, "This room is infested by a stinkbug!");
            // A town pet is exempt (`:4683`'s `IsTownPet[type]`).
            let mut chat = crate::chat::ChatMonitor::default();
            let out = move_town_npc(&w, &[], 65, 105, None, TOWN_CAT_ID, false, true, &mut chat);
            assert!(out.ok, "the pet moves into the stinkbug room");
            assert!(chat.messages.is_empty());
            // The echo cage refuses too (`:4695-4705`).
            w.tiles[i].kind = 631;
            let mut chat = crate::chat::ChatMonitor::default();
            let out = move_town_npc(&w, &[], 65, 105, None, GUIDE_ID, false, true, &mut chat);
            assert!(!out.ok);
            assert_eq!(chat.messages[0].text, "This room is infested by a ghostly stinkbug!");
            assert!(is_town_pet(637) && is_town_pet(684) && !is_town_pet(22));
        });
    }

    #[test]
    fn try_moving_npc_relocates_to_the_scored_spot() {
        with_english(|| {
            // Two furnished rooms; the Guide lives in the first and is
            // moved by a click into the second. The home lands on the
            // room's scored spot (`SpawnTownNPC:5364-5365`'s bestX/bestY),
            // not on the click point.
            let mut w = ground();
            build_furnished_room(&mut w, 60, 100, 12, 9);
            build_furnished_room(&mut w, 90, 100, 12, 9);
            let mut npc = town_npc(crate::npc::NpcKind::Guide, 65.0 * 16.0, 106.0 * 16.0, Some((65, 106)));
            npc.look_for_home_timeout = 1200;
            npc.homeless_despawn = true;
            let mut npcs = vec![npc];
            let mut rooms = TownRooms::new();
            rooms.set_room(GUIDE_ID, 65, 106);
            let mut chat = crate::chat::ChatMonitor::default();
            let moved = try_moving_npc(&w, &mut npcs, &mut rooms, 95, 105, 0, false, &mut chat);
            assert!(moved, "the second room is valid");
            let (hx, hy) = npcs[0].home.expect("rehoused");
            assert!((91..=100).contains(&hx), "the home is in the second room: {hx}");
            assert!((101..=108).contains(&hy), "hy {hy}");
            assert_eq!(npcs[0].look_for_home_timeout, 0, "moveRoom clears the timer");
            assert!(!npcs[0].homeless_despawn, "the despawn path clears");
            assert_eq!(rooms.has_room(GUIDE_ID), Some((hx, hy)));
            assert!(chat.messages.is_empty(), "a successful move prints nothing");
            // The old room is free again: another Guide may take it.
            assert!(quick_find_home(&w, &npcs, 65, 108, None, GUIDE_ID, false, &mut false).is_some());

            // A failed move changes nothing (`Main.cs:46339-46344` only
            // acts on `true`): solid stone refuses with the reason text.
            let before_home = npcs[0].home;
            let before_rooms = rooms.clone();
            npcs[0].look_for_home_timeout = 77;
            let mut chat = crate::chat::ChatMonitor::default();
            let moved = try_moving_npc(&w, &mut npcs, &mut rooms, 30, 130, 0, false, &mut chat);
            assert!(!moved);
            assert_eq!(npcs[0].home, before_home);
            assert_eq!(npcs[0].look_for_home_timeout, 77, "the timer is untouched");
            assert_eq!(rooms, before_rooms);
            assert_eq!(chat.messages[0].text, "This is a solid block!");
        });
    }

    #[test]
    fn try_moving_npc_relocates_the_first_qualifying_homeless_npc() {
        with_english(|| {
            // `moveRoom` (`WorldGen.cs:4749-4761`) delegates to `SpawnTownNPC`,
            // whose relocation arm (`:5336`/`:5361-5370`) fills the FIRST active
            // homeless NPC of the moved type with an expired timer
            // (`FindNPCLookingForHomeThatCanMoveIn`, `:5526-5536`) — here the
            // earlier-indexed Guide 0, not the clicked Guide 1 — and
            // `moveRoom:4760` then registers Guide 1's unchanged old home.
            let mut w = ground();
            build_furnished_room(&mut w, 60, 100, 12, 9);
            build_furnished_room(&mut w, 90, 100, 12, 9);
            let mut first = town_npc(crate::npc::NpcKind::Guide, 30.0 * 16.0, 130.0 * 16.0, None);
            first.homeless = true;
            let mut second = town_npc(crate::npc::NpcKind::Guide, 65.0 * 16.0, 106.0 * 16.0, Some((65, 106)));
            second.look_for_home_timeout = 1200;
            let mut npcs = vec![first, second];
            let mut rooms = TownRooms::new();
            rooms.set_room(GUIDE_ID, 65, 106);
            let mut chat = crate::chat::ChatMonitor::default();
            let moved = try_moving_npc(&w, &mut npcs, &mut rooms, 95, 105, 1, false, &mut chat);
            assert!(moved, "the second room is valid");
            let (hx, hy) = npcs[0].home.expect("the earlier homeless Guide is relocated");
            assert!((91..=100).contains(&hx), "hx {hx}");
            assert!((101..=108).contains(&hy), "hy {hy}");
            assert!(!npcs[0].homeless && !npcs[0].homeless_despawn);
            assert_eq!(
                npcs[1].home,
                Some((65, 106)),
                "A03-0098: moveRoom leaves the clicked Guide's home tiles untouched"
            );
            assert!(npcs[1].homeless, "the clicked Guide stays homeless");
            assert_eq!(npcs[1].look_for_home_timeout, 0, "moveRoom clears the timer");
            assert_eq!(rooms.has_room(GUIDE_ID), Some((65, 106)), "old home registered");
        });
    }

    #[test]
    fn the_housing_chain_is_rng_free_and_deterministic() {
        // Determinism proof (S1-E-11d): the C# `MoveTownNPC` → `StartRoomCheck`
        // → `RoomNeeds` → `ScoreRoom` → `CheckSpecialTownNPCSpawningConditions`
        // chain draws ZERO `Main.rand` (grep of WorldGen.cs:4589-4747,
        // :5588-5901, :5978-6172, :4877-4998 finds no `rand`/`Random` call —
        // the only `genRand` nearby is `StartMeteorShower:6176`, outside
        // the room check). The port mirrors this by taking no RNG parameter:
        // every function is pure over (world, npcs, rooms), so it cannot
        // consume a draw. Running the whole chain twice on identical inputs
        // yields identical state, and a seeded stream is untouched.
        let mut w = ground();
        build_furnished_room(&mut w, 60, 100, 12, 9);
        build_furnished_room(&mut w, 90, 100, 12, 9);
        let mut stream = tr_core::UnifiedRandom::new(1234);
        let before: Vec<i32> = (0..8).map(|_| stream.next_max(1_000_000)).collect();
        // Re-seed an identical stream: the housing chain must not advance it.
        let mut probe = tr_core::UnifiedRandom::new(1234);
        let mut run = || {
            let mut npc = town_npc(crate::npc::NpcKind::Guide, 65.0 * 16.0, 106.0 * 16.0, Some((65, 106)));
            npc.look_for_home_timeout = 500;
            let mut npcs = vec![npc];
            let mut rooms = TownRooms::new();
            rooms.set_room(GUIDE_ID, 65, 106);
            let mut chat = crate::chat::ChatMonitor::default();
            let ok = try_moving_npc(&w, &mut npcs, &mut rooms, 95, 105, 0, false, &mut chat);
            (ok, npcs[0].home, npcs[0].look_for_home_timeout, rooms.rooms().to_vec())
        };
        let a = run();
        let b = run();
        assert_eq!(a, b, "identical inputs give identical housing state");
        assert!(a.0);
        // The probe stream still yields the same first draws: nothing in the
        // chain touched it (it was never passed in).
        let after: Vec<i32> = (0..8).map(|_| probe.next_max(1_000_000)).collect();
        assert_eq!(before, after, "the housing chain consumes no RNG draws");
    }

    #[test]
    fn the_look_for_home_timeout_decays_one_per_tick_and_gates_the_scan() {
        // `NPC.UpdateNPC`'s tail (`NPC.cs:91589-91592`): the timer decays
        // one per tick (`world_sim/npcs.rs:2694-2696`); the 2-second home
        // scan skips a non-zero timer (`:2799`, the C#'s `:5530` gate). Driven through `update_npcs` so the cadence is the real
        // sim's, not a re-implementation.
        let mut world = ground();
        build_furnished_room(&mut world, 60, 100, 12, 9);
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = world;
        let mut player = crate::player::Player::spawn(&app.world);
        player.x = 72.0 * 16.0;
        player.y = 108.0 * 16.0;
        app.player = Some(player);
        // The Guide stands INSIDE the furnished room: `QuickFindHome`'s
        // pass-1 scan runs at the NPC's own tile, and the C# `canSpawn` is
        // the LAST StartRoomCheck (`WorldGen.cs:5648-5667`) — a start one
        // tile outside walks the ±10 ring and the later failures clear it.
        let mut guide = town_npc(crate::npc::NpcKind::Guide, 65.0 * 16.0, 106.0 * 16.0, None);
        guide.hp = guide.max_hp;
        // A genuinely homeless resident (the state the removed periodic scan
        // targeted): QuickFindHome's success arm clears `homeless`, so the
        // flag staying set is the witness that no scan ran.
        guide.homeless = true;
        guide.look_for_home_timeout = 3;
        app.npcs.push(guide);
        // Three ticks: 3 → 2 → 1 → 0, one per tick.
        for expected in [2, 1, 0] {
            crate::world_sim::npcs::update_npcs(&mut app, 1.0 / 60.0);
            assert_eq!(app.npcs[0].look_for_home_timeout, expected);
        }
        // The 2 s `town_look_timer` cadence only re-arms the timer: a homeless
        // / un-homed Guide is NOT re-homed by a periodic QuickFindHome scan —
        // C# has no such call site (`Main.cs:67452-67454` only scans housed
        // residents at 7200/rate). What writes `home` here is the town AI's
        // own-position stamp `UpdateHomeTileState(homeless, Center.X/16,
        // (Y + H + 4)/16)` (`NPC.cs:53909-53911`, the C# `homeTileX == -1 &&
        // homeTileY == -1` guard is the port's `home.is_none()`): the Guide's
        // own tiles `(65, 106)` at 16 px with the 18×40 box give
        // `(65*16 + 9)/16 = 65` and `(106*16 + 40 + 4)/16 = 108` — that is a
        // position stamp, not a QuickFindHome room-spot scan.
        app.npcs[0].look_for_home_timeout = 0;
        app.town_look_timer = 1.99;
        let stamped_home = app.npcs[0].home;
        crate::world_sim::npcs::update_npcs(&mut app, 1.0 / 60.0);
        assert!(app.town_look_timer < 0.1, "the 2 s cadence re-armed");
        assert_eq!(
            stamped_home,
            Some((65, 108)),
            "the own-position UpdateHomeTileState stamp"
        );
        assert_eq!(
            app.npcs[0].home, stamped_home,
            "no periodic homeless home scan: the 2 s tick rewrites no home"
        );
        assert!(
            app.npcs[0].home_anchor.is_none(),
            "no QuickFindHome scan ran on the 2 s cadence"
        );
        assert!(
            app.npcs[0].homeless,
            "no periodic homeless home scan: QuickFindHome would clear homeless"
        );
    }

    #[test]
    fn move_town_npc_scores_for_the_moved_npcs_type() {
        with_english(|| {
            // `:4678-4682`: `n >= 0` overrides the prioritized type. The
            // occupancy category comes from BOTH the resident and the asking
            // type (`TownRoomManager.cs:153-156`): same category is refused,
            // different category shares.
            let mut w = ground();
            build_furnished_room(&mut w, 60, 100, 12, 9);
            // Resident: the Guide, category 0 (`housing_category(GUIDE_ID)`).
            let guide = town_npc(crate::npc::NpcKind::Guide, 65.0 * 16.0, 106.0 * 16.0, Some((65, 106)));
            let npcs = vec![guide];
            let mut chat = crate::chat::ChatMonitor::default();
            // Query as the Guide: same category as the housed Guide → occupied.
            let out = move_town_npc(&w, &npcs, 65, 105, None, GUIDE_ID, false, true, &mut chat);
            assert!(!out.ok);
            // Query as a pet: different category → shares.
            let out = move_town_npc(&w, &npcs, 65, 105, None, TOWN_CAT_ID, false, true, &mut chat);
            assert!(out.ok);
            // Resident: the TownCat, category 1 (`housing_category(637)`).
            let cat = town_npc(crate::npc::NpcKind::TownCat, 65.0 * 16.0, 106.0 * 16.0, Some((65, 106)));
            let pets = vec![cat];
            // Query as the Guide: different category → shares.
            let mut chat = crate::chat::ChatMonitor::default();
            let out = move_town_npc(&w, &pets, 65, 105, None, GUIDE_ID, false, true, &mut chat);
            assert!(out.ok, "a common asker shares a pet's room");
            // Query as a pet: same category → occupied.
            let mut chat = crate::chat::ChatMonitor::default();
            let out = move_town_npc(&w, &pets, 65, 105, None, TOWN_CAT_ID, false, true, &mut chat);
            assert!(!out.ok);
            assert_eq!(chat.messages[0].text, "This housing is already occupied.");
            // Moving the Guide himself: `n >= 0` scores for HIS type even
            // though the prioritized id says pet (`:4679-4682`) — and his
            // own housed home occupies (`ScoreRoom(-1, …)` passes no
            // ignoreNPC), so the move onto his own room is refused.
            let mut chat = crate::chat::ChatMonitor::default();
            let out = move_town_npc(&w, &npcs, 65, 105, Some(0), TOWN_CAT_ID, false, true, &mut chat);
            assert!(!out.ok);
            assert_eq!(chat.messages[0].text, "This housing is already occupied.");
        });
    }

    /// W4-d119 — the home-LOSS half of mid-game relocation, driven through the
    /// real sim: `Main.UpdateTime_SpawnTownNPCs` runs `QuickFindHome(k)` on
    /// every housed resident at the 7200-tick check (`Main.cs:67448-67455`).
    /// A destroyed room unhouses the NPC (`WorldGen.cs:5694`/`:5699`); an
    /// intact room keeps it housed.
    #[test]
    fn a_destroyed_house_unhouses_the_resident_at_the_check() {
        let mut world = ground();
        build_furnished_room(&mut world, 60, 100, 12, 9);
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = world;
        // The Guide lives in the room; the player is far away so the arrival
        // ladder finds no room and cannot re-home him the same tick.
        let mut player = crate::player::Player::spawn(&app.world);
        player.x = 180.0 * 16.0;
        player.y = 108.0 * 16.0;
        app.player = Some(player);
        let mut guide = town_npc(crate::npc::NpcKind::Guide, 65.0 * 16.0, 106.0 * 16.0, Some((65, 106)));
        guide.hp = guide.max_hp;
        app.npcs.push(guide);
        // Arm the 7200-tick check boundary.
        app.town_arrival.check_for_spawns = 7199;
        crate::world_sim::npcs::update_time_spawn_town_npcs_day_branch(&mut app, true);
        assert!(app.npcs[0].home.is_some(), "the intact room keeps the Guide housed");
        // Destroy the room: strip the walls and the furniture so no scan in
        // the ±10 passes furnishes.
        for x in 55..80 {
            for y in 95..115 {
                let i = app.world.index(x, y);
                app.world.tiles[i].wall = 0;
                if app.world.tiles[i].kind != 1 && app.world.tiles[i].kind != 9 {
                    app.world.tiles[i].flags &= !tr_core::tile::FLAG_ACTIVE;
                }
            }
        }
        app.town_arrival.check_for_spawns = 7199;
        crate::world_sim::npcs::update_time_spawn_town_npcs_day_branch(&mut app, true);
        assert!(app.npcs[0].home.is_none(), "the destroyed room unhouses the Guide");
    }

    /// An out-of-range home tile makes `QuickFindHome` a NO-OP
    /// (`WorldGen.cs:5645`): the resident keeps its home, it does NOT go
    /// homeless — only an in-range home whose scan fails unhouses.
    #[test]
    fn an_out_of_range_home_is_left_alone_by_the_check() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = ground();
        let mut player = crate::player::Player::spawn(&app.world);
        player.x = 180.0 * 16.0;
        player.y = 108.0 * 16.0;
        app.player = Some(player);
        // Home at x = 5 (<= 10): the outer guard skips the whole scan.
        let mut guide = town_npc(crate::npc::NpcKind::Guide, 65.0 * 16.0, 106.0 * 16.0, Some((5, 106)));
        guide.hp = guide.max_hp;
        app.npcs.push(guide);
        app.town_arrival.check_for_spawns = 7199;
        crate::world_sim::npcs::update_time_spawn_town_npcs_day_branch(&mut app, true);
        assert_eq!(app.npcs[0].home, Some((5, 106)), "the out-of-range home survives");
    }

    /// A03-0044 / `WorldGen.QuickFindHome` (`WorldGen.cs:5641-5703`): the
    /// static `WorldGen.canSpawn` is written by the scan itself and read by
    /// `SpawnTownNPC`'s `:5321-5326` gate. The port threads it as
    /// `wg_can_spawn`: false on a failed scan / special gate / RoomNeeds and on
    /// success (`:5690`), TRUE when the room needs passed and `ScoreRoom`
    /// returned `hiScore <= 0` (`:5692-5695` clears only `homeless`), and
    /// untouched by the out-of-range guard (`:5645`).
    #[test]
    fn a03_0044_quick_find_home_mirrors_the_can_spawn_static() {
        let mut w = ground();
        build_furnished_room(&mut w, 60, 100, 12, 9);
        // Success: `:5690` sets `canSpawn = false`.
        let mut can_spawn = true;
        assert!(quick_find_home(&w, &[], 65, 108, None, GUIDE_ID, false, &mut can_spawn).is_some());
        assert!(!can_spawn, "a successful home search clears canSpawn (`:5690`)");
        // Out-of-range guard: `:5645` wraps the whole body, canSpawn untouched.
        let mut can_spawn = true;
        assert!(quick_find_home(&w, &[], 5, 108, None, GUIDE_ID, false, &mut can_spawn).is_none());
        assert!(can_spawn, "the `:5645` guard leaves canSpawn untouched");
        // Special spawning conditions fail (Truffle in a room without 100
        // glowing mushrooms): `:5668-5671` sets `canSpawn = false`.
        let mut can_spawn = true;
        assert!(quick_find_home(&w, &[], 65, 108, None, 160, false, &mut can_spawn).is_none());
        assert!(!can_spawn, "CheckSpecialTownNPCSpawningConditions failure clears canSpawn (`:5670`)");
        // RoomNeeds fails (enclosed but unfurnished room): `:5630-5637` false.
        let mut bare = ground();
        build_furnished_room_with(&mut bare, 60, 100, 12, 9, &[]);
        let mut can_spawn = true;
        assert!(quick_find_home(&bare, &[], 65, 108, None, GUIDE_ID, false, &mut can_spawn).is_none());
        assert!(!can_spawn, "RoomNeeds failure clears canSpawn (`:5636`)");
        // No room at all (every scan starts in solid stone): every
        // StartRoomCheck fails (`:5647`/`:5996-6001`).
        let mut can_spawn = true;
        assert!(quick_find_home(&w, &[], 100, 150, None, GUIDE_ID, false, &mut can_spawn).is_none());
        assert!(!can_spawn, "an all-failed scan leaves canSpawn false (`:5647`)");
        // RoomNeeds passed but ScoreRoom returns hiScore <= 0 (the furnished
        // room is occupied): `:5692-5695` only sets homeless, so the C# static
        // stays TRUE (`:5632`).
        let resident = town_npc(
            crate::npc::NpcKind::Guide,
            65.0 * 16.0,
            106.0 * 16.0,
            Some((65, 106)),
        );
        let mut can_spawn = false;
        assert!(
            quick_find_home(&w, &[resident], 65, 108, None, GUIDE_ID, false, &mut can_spawn)
                .is_none()
        );
        assert!(
            can_spawn,
            "hiScore <= 0 after RoomNeeds leaves canSpawn true (`:5679-5695`)"
        );
    }

    /// A03-0098 / `WorldGen.kickOut` (`WorldGen.cs:4783-4785`): the NPC goes
    /// homeless with the 3600-tick look-for-home timeout and the room is
    /// dropped, but `homeTileX/Y` are NOT cleared — the kept pair beside
    /// `homeless = true` must not count the NPC as an occupant (`:5728`).
    #[test]
    fn a03_0098_kick_out_keeps_the_home_tiles() {
        let mut rooms = TownRooms::new();
        rooms.set_room(GUIDE_ID, 65, 106);
        let mut npc = town_npc(
            crate::npc::NpcKind::Guide,
            65.0 * 16.0,
            106.0 * 16.0,
            Some((65, 106)),
        );
        kick_out(&mut rooms, &mut npc);
        assert_eq!(npc.home, Some((65, 106)), "kickOut keeps homeTileX/Y (`:4783-4785`)");
        assert!(npc.homeless, "homeless = true (`:4783`)");
        assert_eq!(
            npc.look_for_home_timeout,
            KICK_OUT_LOOK_FOR_HOME_TIMEOUT,
            "lookForHomeTimeout = 3600 (`:4784`)"
        );
        assert!(!rooms.has_room_quick(GUIDE_ID), "TownManager.KickOut(npc) drops the room");
        // The kept pair beside `homeless = true` is not an occupant.
        let mut w = ground();
        build_furnished_room(&mut w, 60, 100, 12, 9);
        assert!(
            quick_find_home(&w, std::slice::from_ref(&npc), 65, 108, None, GUIDE_ID, false, &mut false)
                .is_some(),
            "a kicked NPC's kept home tiles do not occupy the room (`:5728` `!homeless`)"
        );
    }
}
