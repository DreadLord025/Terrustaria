//! The mid-game housing relocation driver (W4-d119) — the `WorldGen.UpdateWorld`
//! tail that re-homes a town NPC when its house is lost, plus the eviction
//! predicate. Three C# functions, in the `UpdateWorld` order (`WorldGen.cs:72263`):
//!
//! * [`update_prioritized_town_npc`] — `WorldGen.UpdatePrioritizedTownNPC`
//!   (`:72398-72412`): the first homeless town NPC whose `lookForHomeTimeout`
//!   has expired becomes `WorldGen.prioritizedTownNPCType`. RNG-free.
//! * [`check_for_houses_near_a_player`] — `WorldGen.CheckForHousesNearAPlayer`
//!   (`:72414-72445`): 300 random house-wall picks around the active player;
//!   the first pick runs `SpawnTownNPC(x, y, canSpawnNewTownNPC: false)` — the
//!   RELOCATION-ONLY arm (it moves an existing homeless NPC in, never spawns a
//!   new one). The picks ride `Main.rand` under the `UpdateWorldGen` swap
//!   (`Main.cs:18082`), i.e. the `UpdateWorldGen` named stream.
//! * [`is_npc_evictable`] — `WorldGen.IsNPCEvictable` (`:4763-4774`): the
//!   eviction predicate — no caller in 1.4.6.2 (the house-banner right-click
//!   calls `WorldGen.kickOut`, `Main.cs:41910`). RNG-free.
//!
//! The home-LOSS half is `Main.UpdateTime_SpawnTownNPCs`'s `QuickFindHome(k)`
//! call on every housed resident (`Main.cs:67454`), wired in
//! `world_sim/npcs.rs`; the `kickOut`/`moveRoom` primitives live in `town.rs`.
//!
//! RNG census (the whole driver): `UpdatePrioritizedTownNPC` and
//! `IsNPCEvictable` draw NOTHING; `CheckForHousesNearAPlayer` draws exactly two
//! `Main.rand.Next` per pick (`Utils.NextFromRectangle`, `Utils.cs:1273-1276`)
//! and `SpawnTownNPC`'s relocation arm draws nothing (`WorldGen.cs:5317-5370`,
//! `canSpawnNewTownNPC: false` short-circuits the spawn tail). The
//! `SpawnHomelessNPC`/`UnspawnHomelessNPC` pair (`Main.cs:66886-66898`,
//! `WorldGen.cs:4943-5249`) is the NEW-NPC homeless arrival/departure — out of
//! this relocation-only lane (recorded in ANALYSIS).

use tr_core::housing::{check_room, room_needs, score_room_report, RoomScan};
use tr_core::world::World;
use tr_core::UnifiedRandom;

use crate::npc::{Npc, NpcKind};
use crate::town::{room_occupancy, TownRooms};
use crate::town_arrival::ArrivalState;
use crate::town_spawn::TownSpawnStatics;

/// `WorldGen.UpdatePrioritizedTownNPC` (`WorldGen.cs:72398-72412`): unless the
/// prioritized type is already the Old Man (37), the first live homeless town
/// NPC with `lookForHomeTimeout == 0` and a type other than the Travelling
/// Merchant (368) / Truffle (160) becomes `WorldGen.prioritizedTownNPCType`.
/// The C# writes the static every call; the port parks the kind on
/// [`ArrivalState::prioritized`].
///
/// The C# reads the vanilla `townNPC` flag; [`NpcKind::is_town_npc_flag`]
/// is that set (it excludes the Skeleton Merchant (453), whose `SetDefaults`
/// row sets only `friendly = true`, never `townNPC`, `NPC.cs:14439-14453`).
/// RNG-free.
pub(crate) fn update_prioritized_town_npc(npcs: &[Npc], state: &mut ArrivalState) {
    // `:72400-72403`: `prioritizedTownNPCType == 37` returns without scanning;
    // the port parks that static on `prioritized`, and `NpcKind::OldMan` is
    // net id 37.
    if state.prioritized == Some(NpcKind::OldMan) {
        return;
    }
    for n in npcs {
        // `:72406`: active && homeless && townNPC && timeout == 0 && type
        // != 368 && type != 160. The live list still holds a corpse until the
        // post-NPC-pass retain (`world_sim/npcs.rs`), so the `active` half is
        // explicit — the same liveness guard as `town.rs:334`.
        if n.hp > 0
            && n.kind.is_town_npc_flag()
            && (n.homeless || n.home.is_none())
            && n.look_for_home_timeout == 0
            && !matches!(n.kind.net_id(), 368 | 160)
        {
            state.prioritized = Some(n.kind);
            return;
        }
    }
}

/// One `SpawnTownNPC(x, y, canSpawnNewTownNPC: false)` relocation attempt
/// (`WorldGen.cs:5317-5524`): the room check + furniture + stinkbug + score
/// gates, then `FindNPCLookingForHomeThatCanMoveIn` moves an existing homeless
/// NPC of the prioritized type into the scored spot. With
/// `canSpawnNewTownNPC: false` the new-spawn tail (`:5372-5520`) is
/// unreachable, so this returns only `RelocatedHomeless` or `None`
/// (`Blocked`/`FoundHouseNoSpawn`).
///
/// The sticky `WorldGen.canSpawn` writes (`:5321`, StartRoomCheck `:5996`/
/// `:6001`, RoomNeeds `:5630-5637`) are mirrored onto `statics.wg_can_spawn`
/// exactly like the full `town_spawn::spawn_town_npc`, and the
/// `FoundHouseNoSpawn` fall-through writes `statics.last_found_house = (x, y)`
/// (`:5522-5523`) for the `SpawnHomelessNPC` retry (`:4973`).
/// Returns the relocated NPC's index, or `None`.
#[allow(clippy::too_many_arguments)]
fn spawn_town_npc_relocate(
    world: &World,
    npcs: &mut [Npc],
    rooms: &mut TownRooms,
    state: &mut ArrivalState,
    statics: &mut TownSpawnStatics,
    x: i32,
    y: i32,
    unlocked_truffle_spawn: bool,
) -> Option<usize> {
    // `:5319-5326`: the house-wall pick arms the sticky flag; a clear flag
    // blocks (the caller only calls on a house wall, so it passes).
    let wall = world.tile(x, y).map(|t| t.wall).unwrap_or(0);
    if tr_core::edit::wall_house(wall) {
        statics.wg_can_spawn = true;
    }
    if !statics.wg_can_spawn {
        return None;
    }
    // `:5327-5334`: StartRoomCheck + RoomNeeds (both write the sticky flag).
    let scan: RoomScan = match check_room(world, x, y) {
        Ok(s) => {
            statics.wg_can_spawn = true;
            s
        }
        Err(_) => {
            statics.wg_can_spawn = false;
            return None;
        }
    };
    if !room_needs(&scan.house_tiles) {
        // `RoomNeeds` writes the flag too (`WorldGen.cs:5630-5637`).
        statics.wg_can_spawn = false;
        return None;
    }
    statics.wg_can_spawn = true;
    // `:5335-5336`: the prioritized type (0 when unset) + the homeless NPC
    // that can move in. `WorldGen.SpawnTownNPC` relocates only
    // `prioritizedTownNPCType`, which the C# sets from `townNPC`-flagged NPCs
    // (`WorldGen.cs:72406`; the arrival ladder `Main.cs:67798-67955`). The
    // Skeleton Merchant (453) is `isLikeATownNPC` only (`townNPC == false`,
    // `NPC.cs:14439-14453`), so a stale/foreign priority must not let the
    // mover lookup relocate it.
    let prioritized = state.prioritized;
    let num = prioritized.map_or(0, |k| k.net_id());
    let mover = if prioritized.is_some_and(|k| k.is_town_npc_flag()) {
        crate::town::find_npc_looking_for_home_that_can_move_in(
            world,
            &scan,
            npcs,
            num,
            unlocked_truffle_spawn,
        )
    } else {
        None
    };
    // `:5338-5342`: the stinkbug gates — a town pet with a stored room is
    // exempt. The port's housing set has no pet kind, so `flag` is false and
    // any stinkbug blocks.
    let pet_with_room =
        crate::town::is_town_pet(num) && rooms.has_room(num).is_some();
    if (scan.has_stinkbug || scan.has_echo_stinkbug) && !pet_with_room {
        return None;
    }
    // `:5343-5347`: ScoreRoom(-1, type) — no ignoreNPC, so the mover's own
    // (homeless) home does not occupy; the occupancy scan skips homeless NPCs.
    let (occupied, shared_room_x) = room_occupancy(&scan, npcs, None, num);
    let report = score_room_report(world, &scan, occupied, shared_room_x);
    if report.hi_score <= 0 {
        return None;
    }
    // `:5348-5360`: with a resident of the prioritized type `num2` keeps the
    // mover; otherwise it resets to -1, and `canSpawnNewTownNPC: false` skips
    // the repick, so the call falls to `:5522-5523` — `FoundHouseNoSpawn`
    // records the house in `WorldGen.LastFoundHouse` for the
    // `SpawnHomelessNPC` retry.
    let Some((bx, by)) = report.best else {
        statics.last_found_house = (x, y);
        return None;
    };
    let Some(mover) = mover else {
        statics.last_found_house = (x, y);
        return None;
    };
    // `:5361-5370`: the relocation arm — `townNPCCanSpawn[type]` cleared,
    // home = bestX/bestY, homeless cleared, homelessDespawn cleared, NO_HOBO
    // (8), prioritized zeroed. The caller fires the progression event (it
    // needs `&mut App`).
    if let Some(kind) = prioritized {
        state.clear_can_spawn(kind); // `:5363`
    }
    npcs[mover].home = Some((bx, by));
    npcs[mover].homeless = false; // A03-0011 / `WorldGen.cs:5366`
    npcs[mover].homeless_despawn = false;
    // I8-21 — `WorldGen.cs:5361-5370` writes only
    // `townNPCCanSpawn[type]`, `homeTileX/Y`, `homeless`, `homelessDespawn`,
    // the event-8 notification and `prioritizedTownNPCType = 0`; it does NOT
    // call `TownManager.SetRoom`. In single player `SendData` is a no-op
    // (`NetMessage.cs:83-86`), so the `UpdateHomeTileState` msg 60 never
    // loops back; `SetRoom` is reached only from `moveRoom` (a manual
    // banner move) or world load. Registering the relocated room here
    // added `.wld` house rows vanilla never has (and fed `HasRoomQuick`).
    state.prioritized = None;
    Some(mover)
}

/// `WorldGen.CheckForHousesNearAPlayer` (`WorldGen.cs:72414-72445`): for the
/// one active player the C# selects this tick (`GameUpdateCount %
/// ActivePlayersCount`; the port has a single player, so it runs every tick),
/// build the view rectangle around the player's centre tile, inflate it by
/// `MaxWorldViewSize / 32` (1920/32 = 60, 1200/32 = 37 — `Main.cs:762`),
/// clamp it to the world with a 10-tile fluff, then make 300 random picks. The
/// first pick whose wall is a house wall runs the relocation-only
/// `SpawnTownNPC` and breaks.
///
/// The picks draw `Main.rand.Next(rect.Left, rect.Right)` then
/// `Next(rect.Top, rect.Bottom)` (`Utils.NextFromRectangle`, `Utils.cs:1275`)
/// on the `UpdateWorldGen` stream — exactly two draws per pick, up to 300.
/// `statics` carries the sticky `WorldGen.canSpawn` and `LastFoundHouse`
/// writes the relocation `SpawnTownNPC` call performs (`:5321`/`:5996`/
/// `:5630-5637`/`:5522-5523`).
/// Returns the relocated NPC's index (the caller fires NO_HOBO), or `None`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn check_for_houses_near_a_player(
    world: &World,
    npcs: &mut [Npc],
    rooms: &mut TownRooms,
    state: &mut ArrivalState,
    statics: &mut TownSpawnStatics,
    player_center: Option<(f32, f32)>,
    unlocked_truffle_spawn: bool,
    rng: &mut UnifiedRandom,
) -> Option<usize> {
    let (cx, cy) = player_center?;
    // `:72429`: `Utils.CenteredRectangle(player.Center.ToTileCoordinates(),
    // Point.Zero)` — a 0×0 rectangle at the centre tile. `ToTileCoordinates`
    // is `(int)x >> 4` (`Utils.cs:1891-1894`), an arithmetic shift (floor for
    // negatives), unlike the port's usual `as i32` truncation.
    let tx = (cx as i32) >> 4;
    let ty = (cy as i32) >> 4;
    // `:72430`: inflate by MaxWorldViewSize/32 = (60, 37).
    let (left, top, right, bottom) = (tx - 60, ty - 37, tx + 60, ty + 37);
    // `:72431`: `WorldUtils.ClampToWorld(rect, 10)` (`WorldBuilding/
    // WorldUtils.cs:9-14`) — each edge clamps into `[10, max - 10]`.
    let (wx, wy) = (world.width, world.height);
    let clamp = |v: i32, max: i32| v.max(10).min(max - 10);
    let left = clamp(left, wx);
    let top = clamp(top, wy);
    let right = clamp(right, wx);
    let bottom = clamp(bottom, wy);
    // `:72432-72443`: 300 picks; the first house-wall pick runs the relocation.
    // `ClampToWorld` is monotonic, so `left <= right` and `top <= bottom` always
    // hold (they are equal on a very small world). The C# still draws both
    // `Next` samples for an empty band (`UnifiedRandom.cs:120-132`), so there is
    // no degenerate short-circuit: the stream must advance identically.
    for _ in 0..300 {
        let px = rng.next_range(left, right);
        let py = rng.next_range(top, bottom);
        let wall = world.tile(px, py).map(|t| t.wall).unwrap_or(0);
        if tr_core::edit::wall_house(wall) {
            return spawn_town_npc_relocate(
                world,
                npcs,
                rooms,
                state,
                statics,
                px,
                py,
                unlocked_truffle_spawn,
            );
        }
    }
    None
}

/// `WorldGen.IsNPCEvictable` (`WorldGen.cs:4763-4774`): the eviction predicate
/// (no caller in 1.4.6.2) — true when the local player's hitbox, inflated by
/// half the max world view size (960, 600), intersects the NPC's 16×16 home
/// tile. A negative index is never evictable. RNG-free.
///
/// `player_hitbox` is `(x, y, width, height)`; `home` is the NPC's
/// `(homeTileX, homeTileY)`. The C# reads `Main.npc[n].homeTileX/Y` even for a
/// homeless NPC (the banner draw only shows housed NPCs, so the gate is only
/// reached for them); the port passes the home explicitly.
pub(crate) fn is_npc_evictable(
    n: i32,
    player_hitbox: Option<(f32, f32, f32, f32)>,
    home: Option<(i32, i32)>,
) -> bool {
    if n < 0 {
        return false; // `:4765-4768`
    }
    let Some((px, py, pw, ph)) = player_hitbox else {
        return false;
    };
    let Some((hx, hy)) = home else {
        return false;
    };
    // `:4769`: `Main.LocalPlayer.Hitbox` — `new Rectangle((int)position.X,
    // (int)position.Y, width, height)` (`Entity.cs:171-176`), an int rectangle.
    let (px, py, pw, ph) = (px as i32, py as i32, pw as i32, ph as i32);
    // `:4769-4770`: `hitbox.Inflate(MaxWorldViewSize.X / 2, .Y / 2)`.
    let (ix, iy, iw, ih) = (px - 960, py - 600, pw + 1920, ph + 1200);
    // `:4772`: the 16×16 home-tile rectangle.
    let (bx, by) = (hx * 16, hy * 16);
    ix < bx + 16 && ix + iw > bx && iy < by + 16 && iy + ih > by
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::NpcKind;
    use crate::test_world_helpers::{build_furnished_room, ground};

    fn guide(x: f32, y: f32, home: Option<(i32, i32)>) -> Npc {
        let mut n = Npc::new(NpcKind::Guide, x, y, 1, 0.0);
        n.home = home;
        n.hp = n.max_hp;
        n
    }

    /// `UpdatePrioritizedTownNPC` (`WorldGen.cs:72404-72411`): the FIRST live
    /// homeless town NPC with an expired timer becomes the prioritized type;
    /// a housed NPC, a non-zero timer and the 368/160 exclusions all skip.
    #[test]
    fn the_prioritized_type_is_the_first_homeless_town_npc() {
        let mut state = ArrivalState::new();
        // A housed Guide is not prioritized.
        let housed = guide(0.0, 0.0, Some((60, 100)));
        update_prioritized_town_npc(&[housed], &mut state);
        assert_eq!(state.prioritized, None);
        // A homeless Guide with a live timer is gated (`:72406` timeout == 0).
        let mut gated = guide(0.0, 0.0, None);
        gated.look_for_home_timeout = 5;
        update_prioritized_town_npc(&[gated], &mut state);
        assert_eq!(state.prioritized, None);
        // The homeless Guide with an expired timer wins.
        let ready = guide(0.0, 0.0, None);
        update_prioritized_town_npc(&[ready], &mut state);
        assert_eq!(state.prioritized, Some(NpcKind::Guide));
        // First-in-list wins: a Merchant ahead of the Guide takes the slot.
        let merchant = {
            let mut n = Npc::new(NpcKind::Merchant, 0.0, 0.0, 1, 0.0);
            n.home = None;
            n.hp = n.max_hp;
            n
        };
        let mut state2 = ArrivalState::new();
        update_prioritized_town_npc(&[merchant, guide(0.0, 0.0, None)], &mut state2);
        assert_eq!(state2.prioritized, Some(NpcKind::Merchant));
    }

    /// The Travelling Merchant (368) is excluded from the prioritized scan
    /// (`WorldGen.cs:72406`), and a non-town NPC never qualifies.
    #[test]
    fn the_travelling_merchant_and_non_town_npcs_are_excluded() {
        let mut state = ArrivalState::new();
        let mut traveller = Npc::new(NpcKind::TravellingMerchant, 0.0, 0.0, 1, 0.0);
        traveller.home = None;
        traveller.hp = traveller.max_hp;
        let slime = Npc::new(NpcKind::Slime, 0.0, 0.0, 1, 0.0);
        update_prioritized_town_npc(&[traveller, slime], &mut state);
        assert_eq!(state.prioritized, None, "368 and the slime both skip");
    }

    /// `UpdatePrioritizedTownNPC` (`WorldGen.cs:72406`) requires the vanilla
    /// `townNPC` flag; the Skeleton Merchant (453) is `isLikeATownNPC` only
    /// (`friendly = true`, no `townNPC`, `NPC.cs:14439-14453`), so it never
    /// qualifies. The relocation arm also refuses a stale 453 priority.
    #[test]
    fn the_skeleton_merchant_is_neither_prioritized_nor_relocated() {
        let mut state = ArrivalState::new();
        let mut skeleton = Npc::new(NpcKind::SkeletonMerchant, 0.0, 0.0, 1, 0.0);
        skeleton.home = None;
        skeleton.hp = skeleton.max_hp;
        update_prioritized_town_npc(std::slice::from_ref(&skeleton), &mut state);
        assert_eq!(state.prioritized, None, "453 has townNPC == false");

        let mut w = ground();
        build_furnished_room(&mut w, 60, 100, 12, 9);
        let mut npcs = vec![Npc::new(
            NpcKind::SkeletonMerchant,
            66.0 * 16.0,
            104.0 * 16.0,
            1,
            0.0,
        )];
        npcs[0].home = None;
        npcs[0].hp = npcs[0].max_hp;
        let mut rooms = TownRooms::new();
        let mut state = ArrivalState::new();
        state.prioritized = Some(NpcKind::SkeletonMerchant);
        let mut rng = UnifiedRandom::new(1234);
        let moved = check_for_houses_near_a_player(
            &w,
            &mut npcs,
            &mut rooms,
            &mut state,
            &mut TownSpawnStatics::default(),
            Some((66.0 * 16.0, 104.0 * 16.0)),
            false,
            &mut rng,
        );
        assert!(moved.is_none(), "453 is not a relocation target");
        assert!(
            npcs[0].home.is_none(),
            "the Skeleton Merchant stays homeless"
        );
    }

    /// `CheckForHousesNearAPlayer` (`WorldGen.cs:72432-72443`): a house-wall
    /// pick runs the relocation-only `SpawnTownNPC` — a homeless Guide of the
    /// prioritized type moves into the scored spot and the prioritized slot
    /// zeroes (`:5363-5369`). The relocation arm writes the NPC's `home` only;
    /// it does NOT call `TownManager.SetRoom` (I8-21), so the room registry
    /// stays empty.
    #[test]
    fn a_house_wall_pick_relocates_the_homeless_guide() {
        let mut w = ground();
        build_furnished_room(&mut w, 60, 100, 12, 9);
        // The player stands inside the room so the view rect covers it.
        let center = (66.0 * 16.0, 104.0 * 16.0);
        let mut npcs = vec![guide(66.0 * 16.0, 104.0 * 16.0, None)];
        let mut rooms = TownRooms::new();
        let mut state = ArrivalState::new();
        state.prioritized = Some(NpcKind::Guide);
        let mut statics = TownSpawnStatics::default();
        let mut rng = UnifiedRandom::new(1234);
        let moved = check_for_houses_near_a_player(
            &w,
            &mut npcs,
            &mut rooms,
            &mut state,
            &mut statics,
            Some(center),
            false,
            &mut rng,
        );
        assert!(moved.is_some(), "a house-wall pick relocates the Guide");
        let i = moved.unwrap();
        assert!(npcs[i].home.is_some(), "the Guide is housed");
        let (hx, hy) = npcs[i].home.unwrap();
        assert!((60..=71).contains(&hx) && (100..=108).contains(&hy));
        assert!(!npcs[i].homeless_despawn);
        assert_eq!(
            rooms.has_room(22),
            None,
            "the relocation arm does not SetRoom (I8-21)"
        );
        assert_eq!(state.prioritized, None, "the prioritized slot zeroes");
        assert!(statics.wg_can_spawn, "StartRoomCheck/RoomNeeds clear canSpawn");
        assert_eq!(
            statics.last_found_house,
            (0, 0),
            "a relocation is not a FoundHouseNoSpawn"
        );
    }

    /// With no prioritized type the pick finds the house but relocates nobody
    /// (`SpawnTownNPC`'s `FindNPCLookingForHomeThatCanMoveIn(0)` returns −1,
    /// `WorldGen.cs:5336`), and the stream still advanced by the picks.
    #[test]
    fn no_prioritized_type_means_no_relocation() {
        let mut w = ground();
        build_furnished_room(&mut w, 60, 100, 12, 9);
        let mut npcs = vec![guide(66.0 * 16.0, 104.0 * 16.0, None)];
        let mut rooms = TownRooms::new();
        let mut state = ArrivalState::new(); // prioritized = None
        let mut statics = TownSpawnStatics::default();
        let mut rng = UnifiedRandom::new(1234);
        let before = rng.clone();
        let moved = check_for_houses_near_a_player(
            &w,
            &mut npcs,
            &mut rooms,
            &mut state,
            &mut statics,
            Some((66.0 * 16.0, 104.0 * 16.0)),
            false,
            &mut rng,
        );
        assert!(moved.is_none());
        assert!(npcs[0].home.is_none(), "the Guide stays homeless");
        assert_ne!(rng, before, "the picks still drew");
        // `:5522-5523`: room + score passed with no mover → FoundHouseNoSpawn
        // records LastFoundHouse and keeps the sticky canSpawn armed.
        assert_ne!(
            statics.last_found_house,
            (0, 0),
            "FoundHouseNoSpawn writes LastFoundHouse"
        );
        assert!(statics.wg_can_spawn);
    }

    /// `:72406` requires `Main.npc[i].active`: a dead homeless town NPC
    /// (hp <= 0, still in the list until the post-pass retain) must not take
    /// the prioritized slot ahead of a live one.
    #[test]
    fn a_dead_homeless_town_npc_is_not_prioritized() {
        let mut dead = guide(0.0, 0.0, None);
        dead.hp = 0;
        let mut state = ArrivalState::new();
        update_prioritized_town_npc(&[dead, guide(0.0, 0.0, None)], &mut state);
        assert_eq!(state.prioritized, Some(NpcKind::Guide));
        let mut dead_only = guide(0.0, 0.0, None);
        dead_only.hp = 0;
        let mut state2 = ArrivalState::new();
        update_prioritized_town_npc(&[dead_only], &mut state2);
        assert_eq!(state2.prioritized, None, "a corpse is never prioritized");
    }

    /// `SpawnTownNPC`'s StartRoomCheck/RoomNeeds failure clears the sticky
    /// `WorldGen.canSpawn` (`:5996`/`:6001`/`:5630-5637`), like the full
    /// `town_spawn::spawn_town_npc` path.
    #[test]
    fn a_failed_relocation_room_check_clears_the_sticky_can_spawn() {
        let w = ground();
        let mut npcs = vec![guide(66.0 * 16.0, 104.0 * 16.0, None)];
        let mut rooms = TownRooms::new();
        let mut state = ArrivalState::new();
        state.prioritized = Some(NpcKind::Guide);
        let mut statics = TownSpawnStatics {
            wg_can_spawn: true,
            ..TownSpawnStatics::default()
        };
        let moved = spawn_town_npc_relocate(
            &w,
            &mut npcs,
            &mut rooms,
            &mut state,
            &mut statics,
            20,
            20,
            false,
        );
        assert!(moved.is_none());
        assert!(!statics.wg_can_spawn);
        assert_eq!(statics.last_found_house, (0, 0));
    }

    /// A player far from any house wall: 300 picks, two draws each, no
    /// relocation (`WorldGen.cs:72432-72443`). The stream advanced by exactly
    /// 600 draws — the RNG census pin for the no-house arm.
    #[test]
    fn the_no_house_arm_draws_exactly_six_hundred() {
        let w = ground(); // no house walls anywhere
        let mut npcs = vec![guide(66.0 * 16.0, 104.0 * 16.0, None)];
        let mut rooms = TownRooms::new();
        let mut state = ArrivalState::new();
        state.prioritized = Some(NpcKind::Guide);
        let mut rng = UnifiedRandom::new(7);
        let moved = check_for_houses_near_a_player(
            &w,
            &mut npcs,
            &mut rooms,
            &mut state,
            &mut TownSpawnStatics::default(),
            Some((66.0 * 16.0, 104.0 * 16.0)),
            false,
            &mut rng,
        );
        assert!(moved.is_none());
        // Twin: 300 picks × Next(left,right) + Next(top,bottom), using the same
        // player-centred view rect (±60,±37) clamped to [10, size-10]
        // (`WorldGen.cs:72429-72434`, `Utils.cs:1275`).
        let (tx, ty) = (((66.0f32 * 16.0) as i32) >> 4, ((104.0f32 * 16.0) as i32) >> 4);
        let clamp = |v: i32, max: i32| v.max(10).min(max - 10);
        let left = clamp(tx - 60, w.width);
        let right = clamp(tx + 60, w.width);
        let top = clamp(ty - 37, w.height);
        let bottom = clamp(ty + 37, w.height);
        assert_eq!((left, right, top, bottom), (10, 126, 67, 141));
        let mut twin = UnifiedRandom::new(7);
        for _ in 0..300 {
            let _ = twin.next_range(left, right);
            let _ = twin.next_range(top, bottom);
        }
        assert_eq!(rng, twin, "exactly 600 draws, no more, no fewer");
    }

    /// `IsNPCEvictable` (`WorldGen.cs:4763-4774`): the inflated player hitbox
    /// (±960/±600) must intersect the 16×16 home tile. A negative index, a
    /// missing player or a missing home is never evictable.
    #[test]
    fn the_eviction_gate_is_the_inflated_hitbox_intersection() {
        let home = Some((100, 100)); // tile rect (1600,1600,16,16)
        let near = Some((1600.0, 1600.0, 20.0, 40.0));
        assert!(is_npc_evictable(0, near, home));
        // Far outside the ±960/±600 inflation.
        let far = Some((5000.0, 5000.0, 20.0, 40.0));
        assert!(!is_npc_evictable(0, far, home));
        assert!(!is_npc_evictable(-1, near, home), "negative index");
        assert!(!is_npc_evictable(0, None, home), "no player");
        assert!(!is_npc_evictable(0, near, None), "no home");
        // Just inside the inflation edge: the player 950px left of the home.
        let edge = Some((1600.0 - 950.0, 1600.0, 20.0, 40.0));
        assert!(is_npc_evictable(0, edge, home));
        // `Hitbox` truncates the position to int (`Entity.cs:175`): the
        // inflated right edge is 620 + 20 + 960 = 1600, not > the tile's 1600.
        let fractional = Some((620.9, 1600.0, 20.0, 40.0));
        assert!(!is_npc_evictable(0, fractional, home));
    }

    /// A03-0011 / `WorldGen.cs:5364-5367`: the relocation arm clears BOTH
    /// `homeless` and `homelessDespawn` alongside the new home tiles.
    #[test]
    fn a03_0011_relocation_clears_homeless_and_despawn() {
        let mut w = ground();
        build_furnished_room(&mut w, 60, 100, 12, 9);
        let center = (66.0 * 16.0, 104.0 * 16.0);
        let mut mover = guide(66.0 * 16.0, 104.0 * 16.0, None);
        mover.homeless = true;
        mover.homeless_despawn = true;
        let mut npcs = vec![mover];
        let mut rooms = TownRooms::new();
        let mut state = ArrivalState::new();
        state.prioritized = Some(NpcKind::Guide);
        let mut statics = TownSpawnStatics::default();
        let mut rng = UnifiedRandom::new(1234);
        let moved = check_for_houses_near_a_player(
            &w, &mut npcs, &mut rooms, &mut state, &mut statics,
            Some(center), false, &mut rng,
        );
        let i = moved.expect("a house-wall pick relocates the Guide");
        assert!(npcs[i].home.is_some(), "the Guide is housed");
        assert!(!npcs[i].homeless, "homeless clears (`WorldGen.cs:5366`)");
        assert!(!npcs[i].homeless_despawn, "homelessDespawn clears (`:5367`)");
    }
}
