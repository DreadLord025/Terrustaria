//! W4-d119 phase 2 — the homeless arrival pair and the town-spawn machinery.
//!
//! The d119 relocation lane (`town_rehome.rs`) ported the RELOCATION-ONLY arm
//! of `WorldGen.SpawnTownNPC` (`WorldGen.cs:5317-5371`) and explicitly parked
//! this pair as out of scope; the Lead's follow-up puts it in scope:
//!
//! * [`spawn_homeless_npc`] — `WorldGen.SpawnHomelessNPC`
//!   (`WorldGen.cs:4943-5112`): the prioritized town type arrives at the world
//!   edge near a resident's home when no house is free, `homeless` +
//!   `homelessDespawn` armed, then one `QuickFindHome` pass. Called from
//!   `Main.UpdateTime` (`Main.cs:66658`) on the `UpdateTime` stream.
//! * [`unspawn_homeless_npc`] — `WorldGen.UnspawnHomelessNPC`
//!   (`WorldGen.cs:5114-5157`): the first `homelessDespawn` NPC leaves at
//!   night once no player stands in its safe-range box (`Main.cs:66886`).
//! * [`spawn_town_npc`] — the FULL `WorldGen.SpawnTownNPC`
//!   (`WorldGen.cs:5317-5524`): the relocation arm PLUS the new-spawn tail
//!   (the stored-room alternate spot, the `IsRoomConsideredAlreadyOccupied`
//!   gate, the player safe-range scan, the 500-step surface spiral, `NewNPC`,
//!   the arrival chat/NO_HOBO/unlock switch and the `LastFoundHouse` write).
//! * [`is_there_a_spawnable_prioritized_town_npc`] —
//!   `WorldGen.IsThereASpawnablePrioritizedTownNPC` (`WorldGen.cs:4788-4826`).
//! * [`try_spawning_town_npc_gate`] — `WorldGen.TrySpawningTownNPC`
//!   (`WorldGen.cs:75701-75714`): the per-tile-update arrival driver the
//!   growth walkers call (`:73303` overground / `:74628` underground, the
//!   inactive-tile arms). WIRED (W4-d119 escalation 1) through the tr-core
//!   walker seam [`tr_core::growth::try_spawning_town_npc`]: the pure
//!   walkers push `(x, y)` spawn-requests onto a shared queue and
//!   [`drain_town_spawn_requests`] runs the full `SpawnTownNPC` at the
//!   `UpdateWorldGen` slot (`world_sim/growth.rs`).
//!
//! RNG census (exact slots):
//! * `SpawnHomelessNPC` (`UpdateTime` stream — `Main.cs:66884-66900` runs
//!   inside `Main.UpdateTime` under the `UpdateTime` swap, `Main.cs:18075`):
//!   the cadence roll `Next(27000/dayRate)` (`Main.cs:66896`, caller), the
//!   house pick `Next(num2)` (`:5001`), up to 30 roofline picks
//!   `Next(minValue, num4+1)` (`:5021`, first accepted pick breaks), the
//!   `NewNPC` naming (`:5093` → `GiveTownUniqueDataToNPCsThatNeedIt`,
//!   `NPC.cs:81821-81830`: two draws for a legacy-profile town type, three
//!   for the license pets; the `:4973` retry `SpawnTownNPC` names on the
//!   same stream), and the chat-variant `Next(6)` (`:5108`). The gates, the
//!   roofline walks, the surface spiral and `QuickFindHome` draw NOTHING.
//!   Full homeless arm: 1 + k (1 <= k <= 30) + n (naming) + 1 draws, plus
//!   the caller's cadence roll.
//! * `UnspawnHomelessNPC`: ZERO draws.
//! * `SpawnTownNPC`: the `NewNPC` naming draws (`GiveTownUniqueDataToNPCsThatNeedIt`,
//!   `NPC.cs:81818-81835`) ride the ACTIVE stage stream — the walker drain
//!   (`:75710`, `TrySpawningTownNPC`) sits inside
//!   `SwapRandom("UpdateWorldGen")` (`Main.cs:18082-18085`), the
//!   `SpawnHomelessNPC` retry (`:4973`) in `Main.UpdateTime`
//!   (`Main.cs:18075`). `TownSpawnNameDraw` carries the resolved stream + the
//!   shimmer table into the W4-f43b tail helper
//!   (`town_arrival_pets::spawn_town_tail_unique_data`); the f38
//!   `npc_names::give_town_unique_data` stays for the starter-Guide /
//!   rescue / travelling-merchant seams.
//!   `NewNPC`'s `getGoodWorld` `Next(3)` roll (`NPC.cs:81731`, A03-0049)
//!   draws on the active stage stream BEFORE the naming draws, on both
//!   `NewNPC` sites when the world carries `FOR_THE_WORTHY`.
//! * `TrySpawningTownNPC`: ONE `Next(4)` draw, and only when the picked
//!   tile's wall is 34 (blue dungeon wall) AND the delay gate passed
//!   (`WorldGen.cs:75706`), on the `UpdateWorldGen` stream.
//! * `IsThereASpawnablePrioritizedTownNPC`: ZERO draws.
//! * The `Main.tileSolid[379]` windows (`:4969-4982`, `:5643`, `:75708-75711`)
//!   need no toggle where 379 is solid: the generated `TILE_SOLID` base table
//!   already carries 379 (the d118 candelabra witness pins it). Across
//!   `UpdateTime` 379 is forced FALSE (`Main.cs:18033`) and restored true at
//!   `Main.cs:18079` (before `UpdateWorldGen`), so the `SpawnHomelessNPC`
//!   roofline/surface scans and `Collision.SolidTiles` exclude 379
//!   (`tile_solid_for(.., false)`, A03-0048); `SpawnTownNPC` keeps it solid.

use tr_core::housing::{check_room, room_needs, score_room_report, RoomScan};
use tr_core::tiledata::{TILE_SOLID, TILE_SOLID_TOP};
use tr_core::world::World;
use tr_core::UnifiedRandom;

use crate::npc::{Npc, NpcKind};
use crate::town::{self, room_occupancy, TownRooms};
use crate::town_arrival::ArrivalState;

/// `WorldGen.homelessSpawnTimeout` / `LastFoundHouse` / `npcSpawnDelay` /
/// `npcSpawnPeriod` / `canSpawn` / `currentlyTryingToUseAlternateHousingSpot`
/// (`WorldGen.cs:4148`/`:4224`/`:4142`/`:4144`/`:4186`/`:4226`) — the six
/// statics the spawn machinery carries between calls. `clearWorld`
/// (`WorldGen.cs:6973-6974`) resets `LastFoundHouse` to `Point.Zero` and
/// arms the timeout to 54000 (a 15-minute day at 60 Hz).
#[derive(Debug)]
pub(crate) struct TownSpawnStatics {
    /// `WorldGen.homelessSpawnTimeout` — decremented once per
    /// `WorldGen.UpdateWorld` call while positive (`:72313-72316`).
    pub(crate) homeless_spawn_timeout: i32,
    /// `WorldGen.LastFoundHouse` — the last `SpawnTownNPC` call that found a
    /// house but spawned nobody (`:5522`); `Point.Zero` at world clear.
    pub(crate) last_found_house: (i32, i32),
    /// `WorldGen.npcSpawnDelay` (`:4142`) — `TrySpawningTownNPC`'s counter.
    pub(crate) npc_spawn_delay: i32,
    /// `WorldGen.npcSpawnPeriod` (`:4144`) — `20 * GetWorldUpdateRate()`,
    /// re-armed every `UpdateWorld` head (`:72317`).
    pub(crate) npc_spawn_period: i32,
    /// `WorldGen.canSpawn` (`:4186`) — the sticky room-check flag.
    pub(crate) wg_can_spawn: bool,
    /// `WorldGen.currentlyTryingToUseAlternateHousingSpot` (`:4226`) — the
    /// stored-room recursion guard (`:5378-5391`).
    pub(crate) alternate_spot: bool,
}

impl Default for TownSpawnStatics {
    fn default() -> Self {
        Self {
            // `WorldGen.clearWorld` (`WorldGen.cs:6973-6974`).
            homeless_spawn_timeout: 54000,
            last_found_house: (0, 0),
            npc_spawn_delay: 0,
            npc_spawn_period: 0,
            wg_can_spawn: false,
            alternate_spot: false,
        }
    }
}

/// `TownNPCSpawnResult` (`Enums/TownNPCSpawnResult.cs:3-11`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TownNpcSpawnResult {
    Blocked,
    Successful,
    RelocatedHomeless,
    BlockedInfiHousing,
    /// The fixed-200-slot cap (`WorldGen.cs:5468-5470`) — the port's live
    /// list is a Vec, so the arm is unreachable (kept for the 1:1 shape).
    #[allow(dead_code)]
    BlockedTooManyNPCs,
    FoundHouseNoSpawn,
}

/// `Main.tileSolid[kind]` for the town-spawn scans: `bubble_solid: false` is
/// the `UpdateTime` window (`Main.cs:18033` forces `tileSolid[379] = false`,
/// restored true at `Main.cs:18079`), where `SpawnHomelessNPC`
/// (`WorldGen.cs:5010-5068`) and `SpawnTravelNPC` run; `true` is the
/// `tileSolid[379] = true` windows (`WorldGen.cs:4969-4982`, `:5643`,
/// `:75708-75711`) and `UpdateWorldGen`, where `SpawnTownNPC` runs (A03-0048).
fn tile_solid_for(kind: u16, bubble_solid: bool) -> bool {
    TILE_SOLID.has(kind) && (bubble_solid || kind != 379)
}

/// `WorldGen.SolidTile(int, int)` (`WorldGen.cs:70872-70893`, `noDoors =
/// false`): a null tile is SOLID; the cell is solid when
/// `active && tileSolid && !tileSolidTop && !halfBrick && slope == 0 &&
/// !inActive`. The C# out-of-bounds indexer throws into the catch (false);
/// the port's dense grid returns `None` only out of bounds, so `None` maps
/// to the throw arm (the null arm is unreachable in the port). Only the
/// `UpdateTime` callers (the roofline walks, `WorldGen.cs:5010`/`:5215`) read
/// it, so Bubble 379 is non-solid there (A03-0048 / `Main.cs:18033`).
fn worldgen_solid_tile(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    t.active()
        && tile_solid_for(t.kind, false)
        && !TILE_SOLID_TOP.has(t.kind)
        && !t.half_brick()
        && t.slope() == 0
        && !t.inactive()
}

/// `Collision.SolidTiles(startX, endX, startY, endY)`
/// (`Collision.cs:3468-3500`): the edge guards block, a null cell returns
/// false, a cell blocks on `active && !inActive && tileSolid && !tileSolidTop`
/// (the d118 verbatim shape, `housing::solid_tiles_in_box`'s twin — d118
/// rewrote that fn at its tip, so the merge keeps d118's housing.rs copy and
/// NEVER takes g44's housing.rs wholesale; research/87 RETIRE §5 blob census,
/// consumed receipt in research/333 §3). `bubble_solid` selects the
/// `Main.tileSolid[379]` state of the caller (A03-0048: false in the
/// `UpdateTime` homeless surface scan, true in the `SpawnTownNPC` spiral).
fn collision_solid_tiles(
    world: &World,
    x0: i32,
    x1: i32,
    y0: i32,
    y1: i32,
    bubble_solid: bool,
) -> bool {
    if x0 < 0 || x1 >= world.width || y0 < 0 || y1 >= world.height - 40 {
        return true;
    }
    for x in x0..=x1 {
        for y in y0..=y1 {
            let Some(t) = world.tile(x, y) else {
                return false;
            };
            if t.active()
                && !t.inactive()
                && tile_solid_for(t.kind, bubble_solid)
                && !TILE_SOLID_TOP.has(t.kind)
            {
                return true;
            }
        }
    }
    false
}

/// The safe-range rectangle around a tile centre (`WorldGen.cs:5403`,
/// `:5070`, `:5141`): `new Rectangle(tx*16 + 8 - sWidth/2 - safeRangeX,
/// ty*16 + 8 - sHeight/2 - safeRangeY, sWidth + safeRangeX*2, sHeight +
/// safeRangeY*2)` with the `NPC.safeRangeX/Y` statics written by
/// `GetSpawnArea` (`NPC.cs:936-960`; base 62/39, inflated by held 1254/1299
/// or `player.scope`), read through [`crate::spawner::last_safe_range`].
fn safe_range_rect_for(tx: i32, ty: i32, safe_x: i32, safe_y: i32) -> (f32, f32, f32, f32) {
    (
        (tx * 16 + 8 - 960 - safe_x) as f32,
        (ty * 16 + 8 - 600 - safe_y) as f32,
        (1920 + safe_x * 2) as f32,
        (1200 + safe_y * 2) as f32,
    )
}

fn safe_range_rect(tx: i32, ty: i32) -> (f32, f32, f32, f32) {
    let (safe_x, safe_y) = crate::spawner::last_safe_range();
    safe_range_rect_for(tx, ty, safe_x, safe_y)
}

/// `Rectangle.Intersects` against every active player's hitbox
/// (`(int)position.X, (int)position.Y, width, height` — the C# truncates):
/// the `for (int i = 0; i < 255; i++)` scans (`WorldGen.cs:5404-5411`,
/// `:5071-5078`, `:5142-5149`) veto on ANY active player (A03-0046).
fn player_in_rect(players: &[(f32, f32, f32, f32)], r: (f32, f32, f32, f32)) -> bool {
    let (rx, ry, rw, rh) = r;
    players.iter().any(|&(px, py, pw, ph)| {
        let (px, py) = (px as i32 as f32, py as i32 as f32);
        px < rx + rw && px + pw > rx && py < ry + rh && py + ph > ry
    })
}

/// The `Main.player[0..255]` active hitboxes for the safe-range scans
/// (A03-0046 / `WorldGen.cs:5404`, `:5071`, `:5142`): the local player plus
/// every `remote_players` peer (`PlayerNet::hitbox` is the peer's `getRect()`,
/// mount-sized; map membership is `Main.player[i].active`).
fn player_hitboxes(
    player: Option<&crate::player::Player>,
    peers: &std::collections::HashMap<u32, crate::net::PlayerNet>,
) -> Vec<(f32, f32, f32, f32)> {
    let mut rects = Vec::with_capacity(1 + peers.len());
    if let Some(p) = player {
        rects.push((p.x, p.y, p.width, p.height));
    }
    for peer in peers.values() {
        let (x, y, w, h) = peer.hitbox();
        rects.push((x as f32, y as f32, w as f32, h as f32));
    }
    rects
}

/// `NPC.AnyNPCs(type)` — the port's liveness is `hp > 0` on the live list.
fn any_npcs(npcs: &[Npc], net_id: i32) -> bool {
    npcs.iter().any(|n| n.hp > 0 && n.kind.net_id() == net_id)
}

/// `WorldGen.IsThereASpawnablePrioritizedTownNPC` (`WorldGen.cs:4788-4826`):
/// first the room's registered occupants (`TownManager.AddOccupantsToList`,
/// `:4790-4799`) — the first occupant type whose `canSpawn` entry is open,
/// with no resident and passing the special conditions wins. Then the
/// type-order walk (`:4801-4823`): a resident CLEARS the `canSpawn` entry;
/// `HasRoomQuick` or `IsTownPet` returns at once; the prioritized type is
/// only the fallback result. Returns the vanilla type id (the C#'s `num`,
/// `-1` → `None`). ZERO draws.
///
/// The port's `can_spawn` table is LADDER-indexed, so the type-order walk
/// visits the modelled kinds sorted by net id (unmodelled ids carry no
/// entry — the C# table's false rows).
pub(crate) fn is_there_a_spawnable_prioritized_town_npc(
    world: &World,
    scan: &RoomScan,
    state: &mut ArrivalState,
    rooms: &TownRooms,
    npcs: &[Npc],
    best: (i32, i32),
    unlocked_truffle_spawn: bool,
) -> Option<i32> {
    let special = |id: i32| {
        tr_core::housing::check_special_town_npc_spawning_conditions(
            world,
            scan,
            id,
            unlocked_truffle_spawn,
        )
    };
    // `:4790-4799`: the occupants at the scored spot, in registration order.
    for id in rooms.occupants_at(best) {
        let kind = crate::npc::kind_from_net_id(id).map(|(k, _)| k);
        let open = kind.is_some_and(|k| state.can_spawn(k));
        if open && !any_npcs(npcs, id) && special(id) {
            return Some(id);
        }
    }
    // `:4801-4823`: the type-order walk over the modelled entries.
    let mut ladder: Vec<NpcKind> = crate::town_arrival::LADDER.to_vec();
    ladder.sort_by_key(|k| k.net_id());
    let mut result = None;
    let prioritized = state.prioritized.map_or(0, |k| k.net_id());
    for kind in ladder {
        let id = kind.net_id();
        if !state.can_spawn(kind) || !special(id) {
            continue;
        }
        if any_npcs(npcs, id) {
            // `:4807-4811`: a resident closes the entry.
            state.clear_can_spawn(kind);
            continue;
        }
        if rooms.has_room_quick(id) {
            return Some(id);
        }
        if town::is_town_pet(id) {
            return Some(id);
        }
        if id == prioritized {
            result = Some(id);
        }
    }
    result
}

/// `WorldGen.TrySpawningTownNPC`'s gate (`WorldGen.cs:75701-75714`): the
/// invasion/eclipse guard, the `++npcSpawnDelay >= npcSpawnPeriod` counter
/// (reset on fire), and the blue-dungeon-wall `Next(4) == 0` roll — the ONE
/// draw, and only when `wall == 34`. Returns whether `SpawnTownNPC(x, y)`
/// should run.
///
/// W4-d119 escalation 1: WIRED through the tr-core walker seam
/// ([`tr_core::growth::try_spawning_town_npc`] + [`TownSpawnWalker`]) — the
/// growth walkers' inactive-tile arms (`:73303`/`:74628`) push `(x, y)`
/// spawn-requests onto the shared queue and `world_sim/growth.rs` drains it
/// at the `UpdateWorldGen` slot into [`spawn_town_npc`]. This app-side gate
/// stays as the statics-carrier form the drain's witness pins (the tr-core
/// gate is the same logic with the queue push instead of the bool return).
pub(crate) fn try_spawning_town_npc_gate(
    wall: u16,
    invasion_type: i32,
    eclipse: bool,
    statics: &mut TownSpawnStatics,
    rng: &mut UnifiedRandom,
) -> bool {
    // `:75703`: `Main.invasionType <= 0 && !Main.eclipse &&
    // ++WorldGen.npcSpawnDelay >= WorldGen.npcSpawnPeriod`.
    if invasion_type > 0 || eclipse {
        return false;
    }
    statics.npc_spawn_delay += 1;
    if statics.npc_spawn_delay < statics.npc_spawn_period {
        return false;
    }
    statics.npc_spawn_delay = 0;
    // `:75706`: `Main.tile[x, y].wall != 34 || Main.rand.Next(4) == 0` —
    // the short-circuit means a non-34 wall draws NOTHING.
    wall != 34 || rng.next_max(4) == 0
}

/// The walker drain's result: the NO_HOBO (8) count (one per
/// `Successful`/`RelocatedHomeless`) and the freshly-arrived kinds
/// (`Successful` only) so the caller can fire the per-type event (`:5489`
/// Truffle → 18) and the roster achievement (`:5518`) once its `&mut App`
/// borrow releases.
pub(crate) struct TownSpawnDrain {
    pub(crate) nohobo: u32,
    pub(crate) arrivals: Vec<NpcKind>,
}

/// The app drain of the walkers' `TrySpawningTownNPC` spawn-request queue
/// (W4-d119 escalation 1): each queued `(x, y)` runs the FULL
/// [`spawn_town_npc`] (`WorldGen.cs:5317-5524`) — the C#'s inline call at
/// `:75710`, deferred to the `UpdateWorldGen` slot because the tr-core
/// walkers have no NPC store. The `tileSolid[379]` window
/// (`:75708-75711`) needs no toggle — the generated `TILE_SOLID` base table
/// already carries 379. The call sits inside `SwapRandom("UpdateWorldGen")`
/// (`Main.cs:18082-18085`), so the `NewNPC` naming draws (`:5467`) resolve
/// the seam on `RngKey::UpdateWorldGen`, not `UpdateTime` (F278 c2374).
pub(crate) fn drain_town_spawn_requests(
    requests: &[(i32, i32)],
    world: &mut World,
    npcs: &mut Vec<Npc>,
    rooms: &mut TownRooms,
    state: &mut ArrivalState,
    statics: &mut TownSpawnStatics,
    players: &[(f32, f32, f32, f32)],
    _unlocked_truffle_spawn: bool,
    chat: &mut crate::chat::ChatMonitor,
    mut naming: Option<&mut TownSpawnNaming<'_>>,
) -> TownSpawnDrain {
    let mut drained = TownSpawnDrain {
        nohobo: 0,
        arrivals: Vec::new(),
    };
    for &(x, y) in requests {
        // `WorldGen.cs:5490`: `NPC.unlockedTruffleSpawn` is the live static —
        // read it per request, not once before the drain: a Truffle arrival
        // inside this loop flips `world.unlocked_truffle_spawn` for the next
        // request (audit c25119).
        let unlocked_truffle_spawn = world.unlocked_truffle_spawn;
        // `:75710`: `WorldGen.SpawnTownNPC(x, y)` — the default
        // `canSpawnNewTownNPC: true`.
        let before = npcs.len();
        // The walker drain runs inside `SwapRandom("UpdateWorldGen")`
        // (`Main.cs:18082-18085`): `NewNPC`'s naming (`:5467`) debits the
        // `UpdateWorldGen` stream, not `UpdateTime` (F278 c2374).
        let mut seam = naming.as_mut().map(|n| {
            let shimmered = n.shimmered;
            TownSpawnNameDraw {
                rng: n.rngs.stream(crate::app::RngKey::UpdateWorldGen),
                shimmered: Some(shimmered),
            }
        });
        let out = spawn_town_npc(
            world,
            npcs,
            rooms,
            state,
            statics,
            x,
            y,
            true,
            players,
            unlocked_truffle_spawn,
            chat,
            seam.as_mut(),
        );
        match out {
            TownNpcSpawnResult::Successful => {
                drained.nohobo += 1;
                if let Some(n) = npcs.get(before) {
                    drained.arrivals.push(n.kind);
                }
            }
            TownNpcSpawnResult::RelocatedHomeless => drained.nohobo += 1,
            _ => {}
        }
    }
    drained
}

/// The inline per-request form of the walker drain (audit c25114-c25118):
/// runs the full `WorldGen.SpawnTownNPC(x, y)` (`WorldGen.cs:5317-5524`) with
/// its caller-side follow-ups (`:5576` NO_HOBO on `Successful`/
/// `RelocatedHomeless`, `:5580` Truffle → IT_CAN_TALK 18, `:5609` the roster
/// achievement on `Successful`) AT THE C# call point inside the tile loop
/// (`:73303`/`:74628`), so the room-scoring and naming draws debit the
/// `UpdateWorldGen` stream before the next tile pick.
pub(crate) fn spawn_town_npc_inline(app: &mut crate::app::App, x: i32, y: i32) {
    // `:5490`: the live `NPC.unlockedTruffleSpawn` flag is read per call.
    let unlocked_truffle_spawn = app.world.unlocked_truffle_spawn;
    // A03-0046 / `WorldGen.cs:5404-5411`: the safe-range scans see the local
    // player plus every live remote peer (`Main.player[0..255].active`).
    let players = player_hitboxes(app.player.as_ref(), &app.remote_players);
    let before = app.npcs.len();
    let mut seam = TownSpawnNameDraw {
        rng: app.rngs.stream(crate::app::RngKey::UpdateWorldGen),
        shimmered: Some(&app.shimmered_npcs),
    };
    let out = spawn_town_npc(
        &mut app.world,
        &mut app.npcs,
        &mut app.town_rooms,
        &mut app.town_arrival,
        &mut app.town_spawn,
        x,
        y,
        true,
        &players,
        unlocked_truffle_spawn,
        &mut app.chat,
        Some(&mut seam),
    );
    match out {
        TownNpcSpawnResult::Successful => {
            let kind = app.npcs.get(before).map(|n| n.kind);
            // `:5576`: one NO_HOBO (8) per arrival.
            let _ = app.notify_progression_net(8);
            // `:5580`: the Truffle's arrival fires IT_CAN_TALK (18), latches
            // `unlockedTruffleSpawn` and re-pushes the world info
            // (`NetMessage.SendData(7)`, `WorldGen.cs:5488-5492`, A03-0047).
            if kind == Some(NpcKind::Truffle) {
                let _ = app.notify_progression_net(18);
                app.net_world_repush();
            }
            // `:5609`: every Successful arrival re-runs the roster achievement.
            crate::app::achievement_hooks::check_real_estate_and_town_slimes(app);
        }
        TownNpcSpawnResult::RelocatedHomeless => {
            let _ = app.notify_progression_net(8);
        }
        _ => {}
    }
}

/// The roofline span around a home tile (`WorldGen.cs:5006-5018`, the
/// `SpawnHomelessNPC` walks; `SpawnTravelNPC:5217-5226` is the same shape):
/// walk left while the floor cell is `SolidTile || tileSolidTop` and the
/// three cells above are each `!active || !tileSolid || tileSolidTop`; the
/// right walk is the `for` twin. Both callers run in `UpdateTime`, where
/// `Main.tileSolid[379] = false` (`Main.cs:18033`), so Bubble 379 is
/// non-solid (A03-0048). Returns `(minValue, num4)` — the inclusive pick
/// band. ZERO draws.
pub(crate) fn roofline_span(world: &World, best_x: i32, best_y: i32) -> (i32, i32) {
    let standable = |x: i32| -> bool {
        let floor_ok = worldgen_solid_tile(world, x, best_y)
            || world
                .tile(x, best_y)
                .is_some_and(|t| TILE_SOLID_TOP.has(t.kind));
        if !floor_ok {
            return false;
        }
        (1..=3).all(|k| {
            world.tile(x, best_y - k).is_none_or(|t| {
                !t.active() || !tile_solid_for(t.kind, false) || TILE_SOLID_TOP.has(t.kind)
            })
        })
    };
    let mut min_x = best_x;
    let mut x = best_x;
    while x > best_x - 10 && standable(x) {
        min_x = x;
        x -= 1;
    }
    let mut max_x = best_x;
    let mut l = best_x;
    while l < best_x + 10 && standable(l) {
        max_x = l;
        l += 1;
    }
    (min_x, max_x)
}

/// The 30-attempt roofline pick (`WorldGen.cs:5019-5035`): the first 20
/// attempts reject the ±1 band around the home tile, the last 10 accept
/// anything but the exact home tile. Each attempt draws
/// `Next(minValue, num4 + 1)`; the first accepted pick breaks. Returns the
/// new `bestX`.
fn roofline_pick(
    best_x: i32,
    min_x: i32,
    max_x: i32,
    rng: &mut UnifiedRandom,
) -> i32 {
    let mut best_x = best_x;
    for m in 0..30 {
        let num7 = rng.next_range(min_x, max_x + 1);
        if m < 20 {
            if num7 < best_x - 1 || num7 > best_x + 1 {
                best_x = num7;
                break;
            }
        } else if num7 != best_x {
            best_x = num7;
            break;
        }
    }
    best_x
}

/// The outward surface spiral (`WorldGen.cs:5039-5091`, the
/// `SpawnHomelessNPC` scan): `n = 20..500`, both sides at `bestX ± n*2`,
/// the column band `[max(bestY-n, 10), min(bestY+n, worldSurface))`; the
/// first active+solid cell whose three overhead cells are dry and whose
/// 3×3 overhead box is clear wins, unless a player stands in the safe-range
/// box. Bubble 379 is non-solid (`Main.cs:18033`, A03-0048). Returns
/// `(num8, num9)` — the C# keeps the LAST scanned cell even when nothing was
/// found (the `NewNPC` quirk, `:5093`). ZERO draws.
fn homeless_surface_scan(
    world: &World,
    best_x: i32,
    best_y: i32,
    players: &[(f32, f32, f32, f32)],
) -> (i32, i32) {
    let mut num8 = best_x;
    let mut num9 = best_y;
    // `:5039`: `!((double)num9 > Main.worldSurface)` — the whole scan skips
    // for an underground home.
    if (num9 as f64) > world.world_surface {
        return (num8, num9);
    }
    let mut found = false;
    for n in 20..500 {
        for side in 0..2 {
            num8 = if side != 0 { best_x - n * 2 } else { best_x + n * 2 };
            if num8 <= 10 || num8 >= world.width - 10 {
                continue;
            }
            let top = (best_y - n).max(10);
            // `:5048-5057`: the double bound is NOT truncated before the
            // `(double)num13 < num12` compare.
            let bottom = ((best_y + n) as f64).min(world.world_surface);
            let mut num13 = top;
            while (num13 as f64) < bottom {
                num9 = num13;
                let floor_solid = world.tile(num8, num9).is_some_and(|t| {
                    t.active() && !t.inactive() && tile_solid_for(t.kind, false)
                });
                if !floor_solid {
                    num13 += 1;
                    continue;
                }
                // `:5065`: the three overhead liquid cells + the solid box.
                let wet = (1..=3).any(|k| {
                    world
                        .tile(num8, num9 - k)
                        .is_some_and(|t| t.liquid != 0)
                });
                if wet
                    || collision_solid_tiles(world, num8 - 1, num8 + 1, num9 - 3, num9 - 1, false)
                {
                    break;
                }
                found = true;
                // `:5070-5078`: the player safe-range veto.
                if player_in_rect(players, safe_range_rect(num8, num9)) {
                    found = false;
                }
                break;
            }
            if found {
                break;
            }
        }
        if found {
            break;
        }
    }
    (num8, num9)
}

/// `NPC.NewNPC(source, X, Y, type, 1)`'s town placement
/// (`NPC.cs:81729-81751`): `Bottom = (X, Y)` — the port's top-left is
/// `(X - width/2, Y - height)`. The naming seam
/// (`GiveTownUniqueDataToNPCsThatNeedIt`) is applied by the callers
/// (`spawn_town_npc` and the `spawn_homeless_npc` edge arrival); this helper
/// keeps `given_name` empty. The `BlockedTooManyNPCs` slot cap has no port
/// analogue (the live list is a Vec, not the fixed 200-slot array) — the
/// push always succeeds.
fn new_town_npc(kind: NpcKind, bottom_x: i32, bottom_y: i32) -> Npc {
    let (w, h) = kind.size();
    let mut n = Npc::new(
        kind,
        bottom_x as f32 - w * 0.5,
        bottom_y as f32 - h,
        1,
        0.0,
    );
    n.hp = n.max_hp;
    n
}

/// `naming` is the `NPC.NewNPC` → `GiveTownUniqueDataToNPCsThatNeedIt` seam
/// (`NPC.cs:81748`/`:81818-81835`): the walker drain (the only caller with an
/// `App`) threads the named RNG streams + the shimmer table so a natural
/// arrival names himself and announces the FULL name (`:5484`); the pure
/// room-scan callers pass `None` and keep the empty name.
///
/// Constructed by `world_sim/growth.rs` (the walker drain's `UpdateWorldGen`
/// slot); the drain resolves it into a [`TownSpawnNameDraw`] on the
/// `UpdateWorldGen` stream, while `spawn_homeless_npc` builds its own seam on
/// the `UpdateTime` stream it already receives (`Main.cs:18075`).
pub(crate) struct TownSpawnNaming<'a> {
    pub rngs: &'a mut crate::app::rng::NamedRngs,
    pub shimmered: &'a crate::town::ShimmeredTownNpcs,
}

/// The per-call `GiveTownUniqueDataToNPCsThatNeedIt` seam: the active stage
/// RNG the name/variation draws debit (`WorldGen.genRand` aliases the active
/// `Main.rand`, `WorldGen.cs:4349`) and the `ShimmeredTownNPCs` table
/// (`NPC.cs:81826-81829`); both `NewNPC` call sites thread the live table,
/// so the post-roll `variation = 1` override (`:81829-81832`) applies.
pub(crate) struct TownSpawnNameDraw<'a> {
    rng: &'a mut UnifiedRandom,
    shimmered: Option<&'a crate::town::ShimmeredTownNpcs>,
}

/// The full `WorldGen.SpawnTownNPC(x, y, canSpawnNewTownNPC = true)`
/// (`WorldGen.cs:5317-5524`). `players` are the active player hitboxes
/// `(x, y, w, h)` scanned by the safe-range veto (`:5404`/`:5445`, A03-0046);
/// the NO_HOBO progression events (`:5368`, `:5485`) are the
/// CALLER's seam (`notify_progression_net` needs `&mut App`) — fire one per
/// `Successful`/`RelocatedHomeless` result. The unlock switch
/// (`:5486-5517`) latches all nine modelled flags (`160` Truffle, `17`
/// Merchant, `207` Dye Trader, `18` Nurse, `19` Arms Dealer, `38`
/// Demolitionist, `208` Party Girl, `663` Princess, `678` Green Slime);
/// `CheckAchievement_RealEstateAndTownSlimes` (`:5518`), the Truffle's
/// `NotifyProgressionEvent(18)` (`:5489`) and its `SendData(7)` world-info
/// re-push (`:5491`, A03-0047) are the caller's (`&mut App`) seam.
#[allow(clippy::too_many_arguments)]
pub(crate) fn spawn_town_npc(
    world: &mut World,
    npcs: &mut Vec<Npc>,
    rooms: &mut TownRooms,
    state: &mut ArrivalState,
    statics: &mut TownSpawnStatics,
    x: i32,
    y: i32,
    mut can_spawn_new: bool,
    players: &[(f32, f32, f32, f32)],
    unlocked_truffle_spawn: bool,
    chat: &mut crate::chat::ChatMonitor,
    mut naming: Option<&mut TownSpawnNameDraw<'_>>,
) -> TownNpcSpawnResult {
    // `:5319-5326`: the house-wall pick arms the sticky flag; a clear flag
    // blocks. The C# reads `Main.wallHouse[wall]` DIRECTLY here — since the
    // g44e dedupe `housing::is_house_wall` delegates to the ONE full-table
    // `edit::wall_house` copy (research/87 RETIRE §5, EXECUTED dd8a2f764),
    // so this call site is C#-correct with no local edit (the free :5319
    // gain the retire receipt names).
    let wall = world.tile(x, y).map(|t| t.wall).unwrap_or(0);
    if tr_core::housing::is_house_wall(wall) {
        statics.wg_can_spawn = true;
    }
    if !statics.wg_can_spawn {
        return TownNpcSpawnResult::Blocked;
    }
    // `:5327-5334`: StartRoomCheck + RoomNeeds (the check writes the flag).
    let scan = match check_room(world, x, y) {
        Ok(s) => {
            statics.wg_can_spawn = true;
            s
        }
        Err(_) => {
            statics.wg_can_spawn = false;
            return TownNpcSpawnResult::Blocked;
        }
    };
    if !room_needs(&scan.house_tiles) {
        // `RoomNeeds` writes the flag too (`WorldGen.cs:5630-5637`).
        statics.wg_can_spawn = false;
        return TownNpcSpawnResult::Blocked;
    }
    statics.wg_can_spawn = true;
    // `:5335-5336`: the prioritized type + the homeless mover.
    let mut num = state.prioritized.map_or(0, |k| k.net_id());
    let mut num2 = town::find_npc_looking_for_home_that_can_move_in(
        world,
        &scan,
        npcs,
        num,
        unlocked_truffle_spawn,
    );
    // `:5337-5342`: a town pet with a stored room is stinkbug-exempt.
    let pet_with_room = town::is_town_pet(num) && rooms.has_room(num).is_some();
    if (scan.has_stinkbug || scan.has_echo_stinkbug) && !pet_with_room {
        return TownNpcSpawnResult::Blocked;
    }
    // `:5343-5347`: ScoreRoom(-1, type).
    let (occupied, shared_room_x) = room_occupancy(&scan, npcs, None, num);
    let report = score_room_report(world, &scan, occupied, shared_room_x);
    if report.hi_score <= 0 {
        return TownNpcSpawnResult::Blocked;
    }
    let Some((mut best_x, mut best_y)) = report.best else {
        return TownNpcSpawnResult::Blocked;
    };
    // `:5348-5360`: a resident of the prioritized type blocks the new spawn;
    // otherwise the mover slot clears and the spawnable-type query runs.
    if tr_core::housing::check_special_town_npc_spawning_conditions(
        world,
        &scan,
        num,
        unlocked_truffle_spawn,
    ) && any_npcs(npcs, num)
    {
        can_spawn_new = false;
    } else {
        num2 = None;
        if can_spawn_new {
            let picked = is_there_a_spawnable_prioritized_town_npc(
                world,
                &scan,
                state,
                rooms,
                npcs,
                (best_x, best_y),
                unlocked_truffle_spawn,
            );
            num = picked.unwrap_or(0);
            can_spawn_new = num > 0;
        }
    }
    // `:5361-5371`: the relocation arm.
    if let Some(mover) = num2 {
        let prioritized = state.prioritized.map_or(0, |k| k.net_id());
        if let Some((k, _)) = crate::npc::kind_from_net_id(prioritized) {
            state.clear_can_spawn(k); // `:5363`
        }
        npcs[mover].home = Some((best_x, best_y));
        npcs[mover].homeless = false; // A03-0011 / `WorldGen.cs:5366`
        npcs[mover].homeless_despawn = false;
        // NO_HOBO (8) — the caller fires it (`:5368`).
        state.prioritized = None; // `:5369`
        return TownNpcSpawnResult::RelocatedHomeless;
    }
    // `:5372-5375`: a resident of the (possibly re-picked) type blocks.
    if any_npcs(npcs, state.prioritized.map_or(0, |k| k.net_id())) {
        can_spawn_new = false;
    }
    if can_spawn_new {
        let Some((kind, _)) = crate::npc::kind_from_net_id(num) else {
            return TownNpcSpawnResult::Blocked;
        };
        // `:5378-5391`: the stored-room alternate spot — one recursion,
        // bestX/bestY saved and restored around it.
        if let Some((rx, ry)) = rooms.has_room(num) {
            if !statics.alternate_spot {
                let (save_x, save_y) = (best_x, best_y);
                statics.alternate_spot = true;
                let inner = spawn_town_npc(
                    world,
                    npcs,
                    rooms,
                    state,
                    statics,
                    rx,
                    ry - 2,
                    true,
                    players,
                    unlocked_truffle_spawn,
                    chat,
                    naming.as_mut().map(|n| &mut **n),
                );
                statics.alternate_spot = false;
                best_x = save_x;
                best_y = save_y;
                if inner == TownNpcSpawnResult::Successful {
                    return inner;
                }
            }
        }
        // `:5392-5397`: the infi-housing gate — reads
        // `WorldGen.prioritizedTownNPCType`, NOT the re-picked num.
        let prioritized_id = state.prioritized.map_or(0, |k| k.net_id());
        if town::is_room_considered_already_occupied(npcs, best_x, best_y, prioritized_id) {
            return TownNpcSpawnResult::BlockedInfiHousing;
        }
        // `:5399-5412`: the player safe-range scan at the scored spot.
        let mut flag2 = !player_in_rect(players, safe_range_rect(best_x, best_y));
        // `:5392-5393` + `:5413-5466`: the spiral writes the LOCAL num5/num6
        // (seeded from bestX/bestY); bestX/bestY stay the scored spot — the
        // home tiles (`:5473-5474`) and the facing compare (`:5475-5482`)
        // read the ORIGINAL best, NewNPC reads the spiral result.
        let (mut num5, mut num6) = (best_x, best_y);
        if !flag2 && !((num6 as f64) > world.world_surface) {
            'spiral: for j in 1..500 {
                for k in 0..2 {
                    num5 = if k != 0 { best_x - j } else { best_x + j };
                    if num5 <= 10 || num5 >= world.width - 10 {
                        continue;
                    }
                    let top = (best_y - j).max(10);
                    let bottom = ((best_y + j) as f64).min(world.world_surface);
                    let mut l = top;
                    while (l as f64) < bottom {
                        num6 = l;
                        // SpawnTownNPC runs inside the `tileSolid[379] = true`
                        // windows (`:4969-4982`, `:75708-75711`) or
                        // UpdateWorldGen (`Main.cs:18079`), so Bubble is solid.
                        let solid = world.tile(num5, num6).is_some_and(|t| {
                            t.active() && !t.inactive() && tile_solid_for(t.kind, true)
                        });
                        if !solid {
                            l += 1;
                            continue;
                        }
                        if collision_solid_tiles(world, num5 - 1, num5 + 1, num6 - 3, num6 - 1, true)
                        {
                            break;
                        }
                        flag2 = true;
                        if player_in_rect(players, safe_range_rect(num5, num6)) {
                            flag2 = false;
                        }
                        break;
                    }
                    if flag2 {
                        break 'spiral;
                    }
                }
            }
        }
        // `:5467-5485`: NewNPC at (num5*16, num6*16), the home tiles = the
        // scored bestX/bestY, the facing, the arrival chat and NO_HOBO (the
        // caller's seam). The C# keeps the LAST scanned num5/num6 even when
        // nothing was found — the quirk is kept.
        let mut n = new_town_npc(kind, num5 * 16, num6 * 16);
        n.home = Some((best_x, best_y));
        if num5 < best_x {
            n.facing = 1;
        } else if num5 > best_x {
            n.facing = -1;
        }
        // `NPC.NewNPC` → `GiveTownUniqueDataToNPCsThatNeedIt`
        // (`NPC.cs:81748`/`:81818-81835`): the given name + variation, under
        // the active stage stream the seam carries (`UpdateWorldGen` for the
        // walker drain, `UpdateTime` for the `SpawnHomelessNPC` retry).
        if let Some(naming) = naming {
            // A03-0049 / `NPC.cs:81731`: `NewNPC`'s For-the-Worthy `Next(3)`
            // roll runs for every spawn (not only the 46/62 swaps) and
            // precedes `GiveTownUniqueDataToNPCsThatNeedIt` (`:81748`).
            crate::world_sim::npcs::ftw_new_npc_draw(
                &mut *naming.rng,
                world.seeds.contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY),
            );
            let shimmered = naming
                .shimmered
                .is_some_and(|table| table.is_shimmered(kind.net_id()));
            crate::town_arrival_pets::spawn_town_tail_unique_data(
                &mut n,
                shimmered,
                &mut *naming.rng,
            );
        }
        // `:5484`: `GetFullNetName` (I8-4 moved the arrival here; the walker
        // path now names him like the C# `NewNPC` does).
        let arrival_name = crate::npc_names::full_name(&n);
        npcs.push(n);
        state.clear_can_spawn(kind); // `:5472`
        crate::chat::broadcast_death_text(
            chat,
            &crate::lang::text_args("Announcement.HasArrived", &[arrival_name]),
            crate::chat::COLOR_NPC_TRAVEL,
        );
        // `:5486-5517`: the unlock switch. All nine modelled cases latch here,
        // in the C# case order (`WorldGen.cs:5488-5516`); the previous
        // immediate-arrival writer (`world_sim/npcs.rs`, removed with I8-4)
        // carried five of them, so restoring all nine keeps the arrival's
        // save bytes and the SpawnAllowed_* overrides C#-faithful.
        match num {
            160 => world.unlocked_truffle_spawn = true, // `:5488-5492`
            17 => world.unlocked_merchant_spawn = true, // `:5493-5495`
            207 => world.unlocked_dye_trader_spawn = true, // `:5496-5498`
            18 => world.unlocked_nurse_spawn = true,    // `:5499-5501`
            19 => world.unlocked_arms_dealer_spawn = true, // `:5502-5504`
            38 => world.unlocked_demolitionist_spawn = true, // `:5505-5507`
            208 => world.unlocked_party_girl = true,    // `:5508-5510`
            663 => world.unlocked_princess = true,      // `:5511-5513`
            678 => world.unlocked_slime_green_spawn = true, // `:5514-5516`
            _ => {}
        }
        state.prioritized = None; // `:5519`
        return TownNpcSpawnResult::Successful;
    }
    // `:5522-5523`: a house was found but nobody spawned.
    statics.last_found_house = (x, y);
    TownNpcSpawnResult::FoundHouseNoSpawn
}

/// `WorldGen.UnspawnHomelessNPC` (`WorldGen.cs:5114-5157`): the FIRST live
/// `homelessDespawn` NPC; a housed / non-town one only clears the flag.
/// With no active player (local + `remote_players` peers, `Main.player[0..255]`,
/// A03-0046) in the safe-range box around its centre tile it departs:
/// the `Lang.misc[35]` broadcast, `active = false`, `life = 0`,
/// `SendData(23)` (the port's removal rides the cadence despawn path, the
/// `unspawn_travel_npc` precedent). ZERO draws.
pub(crate) fn unspawn_homeless_npc(
    npcs: &mut Vec<Npc>,
    player: Option<&crate::player::Player>,
    peers: &std::collections::HashMap<u32, crate::net::PlayerNet>,
    chat: &mut crate::chat::ChatMonitor,
) {
    // `:5116-5124`: the first ACTIVE (`hp > 0`) homelessDespawn NPC.
    let Some(mut num) = npcs.iter().position(|n| n.hp > 0 && n.homeless_despawn) else {
        return;
    };
    // `:5129-5133`: `!homeless || !active || !townNPC` clears the flag.
    // The port's `home.is_none()` is `homeless`; the live list is active.
    if (!npcs[num].homeless && npcs[num].home.is_some()) || !npcs[num].kind.is_town_npc_flag() {
        npcs[num].homeless_despawn = false;
        num = usize::MAX; // the C#'s `num = -1`
    }
    if num == usize::MAX {
        return;
    }
    // `:5138-5139`: `(int)(Center.X / 16f)` — truncation, not the shift.
    let (cx, cy) = npcs[num].center();
    let tx = (cx / 16.0) as i32;
    let ty = (cy / 16.0) as i32;
    // `:5141-5149`: the safe-range veto scans every active player slot.
    let hitboxes = player_hitboxes(player, peers);
    if player_in_rect(&hitboxes, safe_range_rect(tx, ty)) {
        return;
    }
    // `:5152`: `NetworkText.FromKey(Lang.misc[35].Key, Main.npc[num].GetFullNetName())`
    // — the given name + type title while named, else `TypeName`
    // (`NPC.cs:6760-6770`/`:7383-7390`).
    let name = crate::npc_names::full_name(&npcs[num]);
    crate::chat::broadcast_death_text(
        chat,
        &crate::lang::text_args("LegacyMisc.35", &[name]),
        crate::chat::COLOR_NPC_TRAVEL,
    );
    npcs.remove(num);
}

/// `WorldGen.cs:5093-5111`'s chat roll + announcement on the type-0 arm: a
/// relocation inside the `:4973` retry zeroed `prioritizedTownNPCType`
/// (`:5369`), and `:4973` returns only on `Successful`, so the C# still draws
/// `Main.rand.Next(6)` (`:5108`), runs `QuickFindHome(num15)` (`:5107`, whose
/// success clears `homeless`, fires `NotifyProgressionEvent(8)` and switches
/// the key to `Announcement.HasArrived`), and broadcasts with
/// `Main.npc[num15].GetFullNetName()` (`:5111`) — for type 0 that is
/// `Lang.GetNPCName(0)` = `LocalizedText.Empty` (`Lang.cs:180-189`).
fn broadcast_type_zero_homeless_arrival(
    rng: &mut UnifiedRandom,
    chat: &mut crate::chat::ChatMonitor,
    housed: bool,
) {
    let num16 = rng.next_max(6);
    let key = if housed {
        "Announcement.HasArrived".to_string()
    } else {
        format!("Announcement.HomelessArrived_{num16}")
    };
    crate::chat::broadcast_death_text(
        chat,
        &crate::lang::text_args(&key, &[String::new()]),
        crate::chat::COLOR_NPC_TRAVEL,
    );
}

/// `WorldGen.SpawnHomelessNPC` (`WorldGen.cs:4943-5112`) — the field-level
/// driver (the `UpdateTime` cadence roll is the CALLER's, `Main.cs:66896`;
/// `rng` is the `UpdateTime` stream). Gates: eclipse / night / a started
/// invasion / no prioritized type / a live `homelessSpawnTimeout`; at least
/// one housed resident (37/453/368 excluded); no homeless town NPC anywhere
/// (`FindAnyHomelessTownNPC`, Guide included); no live NPC of the
/// prioritized type. Then the `LastFoundHouse` retry (a `Successful` result
/// arms the 54000-tick timeout), else the edge arrival: a random resident's
/// home, the roofline pick, the surface spiral, `NewNPC` homeless +
/// `homelessDespawn`, one `QuickFindHome`, and the `Next(6)` chat variant.
/// Returns the NO_HOBO (8) count — the caller fires the progression events
/// (the `notify_progression_net` &mut App seam).
///
/// Naming (F278 c2375/c2376): both `NewNPC` sites — the `:4973` retry
/// `SpawnTownNPC` (`:5467`) and the edge arrival (`:5093`) — run inside
/// `Main.UpdateTime` (`Main.cs:66898`/`:18075`), so their
/// `GiveTownUniqueDataToNPCsThatNeedIt` draws (`NPC.cs:81821-81830`) debit
/// `rng` (the `UpdateTime` stream) in C# order: the retry's draws inside
/// `SpawnTownNPC`, the edge arrival's right after `NewNPC`, both before the
/// `:5108` `Next(6)`. `shimmered` is the live `ShimmeredTownNPCs` table
/// (`NPC.cs:81826-81829`), applied as the post-roll `variation = 1`
/// override at both sites (`audit c21868/c21872/c21873/c21874`).
///
/// Port model note: `Npc.home` conflates homeless + homeTile — the arrival's
/// anchor feeds the immediate `QuickFindHome` and is recorded on
/// `Npc.home_anchor` (audit c21856), which later re-scans read when `home`
/// is `None` (`audit c21870`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn spawn_homeless_npc(
    world: &mut World,
    npcs: &mut Vec<Npc>,
    rooms: &mut TownRooms,
    arrival: &mut ArrivalState,
    statics: &mut TownSpawnStatics,
    player: Option<&crate::player::Player>,
    peers: &std::collections::HashMap<u32, crate::net::PlayerNet>,
    rng: &mut UnifiedRandom,
    shimmered: &crate::town::ShimmeredTownNpcs,
    chat: &mut crate::chat::ChatMonitor,
) -> u32 {
    let mut nohobo = 0u32;
    // `:4945`: the gate chain.
    if world.eclipse
        || !world.day_time
        || (world.invasion_type > 0 && world.invasion_delay == 0 && world.invasion_size > 0)
        || arrival.prioritized.is_none()
        || statics.homeless_spawn_timeout > 0
    {
        return nohobo;
    }
    // `:4949-4957`: the housed-resident count (37/453/368 excluded; the
    // port's `is_town_resident` carries 368, so it is filtered here).
    // A03-0001 / `WorldGen.cs:4953`: `!nPC.homeless` is the housing gate.
    let housed = npcs
        .iter()
        .filter(|n| {
            n.hp > 0
                && n.kind.is_town_resident()
                && !n.homeless
                && !matches!(n.kind.net_id(), 37 | 453 | 368)
        })
        .count();
    // `:4958`: no residents, or a homeless town NPC already exists.
    if housed == 0 || town::find_any_homeless_town_npc(npcs, true).is_some() {
        return nohobo;
    }
    let prioritized0 = arrival.prioritized.unwrap();
    // `:4962-4968`: a live NPC of the prioritized type blocks.
    if any_npcs(npcs, prioritized0.net_id()) {
        return nohobo;
    }
    // A03-0046 / `WorldGen.cs:5071-5078`, `:5404-5411`, `:5445-5452`: the
    // safe-range veto scans every active player slot (local + remote peers).
    let players = player_hitboxes(player, peers);
    // `:4969-4982`: the LastFoundHouse retry (the tileSolid[379] window is
    // the base table state — no toggle). A Successful result arms the
    // timeout and returns; every other result falls through. The retry runs
    // in `Main.UpdateTime` (`Main.cs:66898`/`:18075`), so its `NewNPC`
    // naming (`:5467`) draws from the `UpdateTime` stream handed in as `rng`.
    let (lx, ly) = statics.last_found_house;
    let retry = {
        let mut naming = TownSpawnNameDraw {
            rng: &mut *rng,
            shimmered: Some(shimmered),
        };
        spawn_town_npc(
            world,
            npcs,
            rooms,
            arrival,
            statics,
            lx,
            ly,
            true,
            &players,
            world.unlocked_truffle_spawn,
            chat,
            Some(&mut naming),
        )
    };
    if retry == TownNpcSpawnResult::Successful {
        statics.homeless_spawn_timeout = 54000;
        return nohobo + 1;
    }
    if retry == TownNpcSpawnResult::RelocatedHomeless {
        nohobo += 1;
    }
    // C# `:4973` returns ONLY on `Successful`: every other result — including
    // the relocation, which zeroed `prioritizedTownNPCType` at `:5369` —
    // falls through `:4984-5111`. The home pick, the roofline picks, the
    // `Next(6)` roll and the broadcast therefore run for the type-0 case too;
    // the port reads the live slot here, mirroring C#.
    let prioritized = arrival.prioritized;
    // `:4984-4996`: the housed residents' home tiles (37 excluded, the
    // C#'s array walk; the port keeps the live-list order).
    let homes: Vec<(i32, i32)> = npcs
        .iter()
        .filter(|n| {
            n.hp > 0
                && n.kind.is_town_npc_flag()
                && n.kind.net_id() != 37
                && !n.homeless
                && n.home.is_some()
        })
        .map(|n| n.home.unwrap())
        .collect();
    if homes.is_empty() {
        return nohobo;
    }
    // `:5001`: `Main.rand.Next(num2)` — the house pick.
    let pick = rng.next_max(homes.len() as i32) as usize;
    let (mut best_x, best_y) = homes[pick];
    // `:5006-5035`: the roofline span + the 30-attempt pick.
    let (min_x, max_x) = roofline_span(world, best_x, best_y);
    best_x = roofline_pick(best_x, min_x, max_x, rng);
    // `:5039-5091`: the surface spiral.
    let (num8, num9) = homeless_surface_scan(world, best_x, best_y, &players);
    // `:5093`: `NPC.NewNPC(..., prioritizedTownNPCType, 1)` — after a
    // relocation the C# passes type 0 (`SetDefaults(0)` is a nameless
    // `townNPC=false` NPC with no `NpcKind` in the port,
    // `kind_from_net_id(0) == None`). The persistent type-0 record is a
    // documented deviation (`docs/ANALYSIS.md`); its `QuickFindHome(0)` scan
    // still runs at the `(bestX, bestY)` anchor (zero draws, special
    // conditions pass for type 0) and selects the `:5110` key / NO_HOBO.
    let Some(prioritized) = prioritized else {
        let unlocked_truffle_spawn = world.unlocked_truffle_spawn;
        let housed = town::quick_find_home(
            world,
            npcs,
            best_x,
            best_y,
            None,
            0,
            unlocked_truffle_spawn,
            &mut statics.wg_can_spawn,
        )
        .is_some();
        if housed {
            nohobo += 1; // `:5689` NotifyProgressionEvent(8)
        }
        broadcast_type_zero_homeless_arrival(rng, chat, housed);
        return nohobo;
    };
    // `:5093-5107`: NewNPC, the home tiles, homeless + homelessDespawn, the
    // facing. The port's home Option: the anchor feeds QuickFindHome below.
    let mut n = new_town_npc(prioritized, num8 * 16, num9 * 16);
    // `:5094-5095`: `homeTileX = bestX; homeTileY = bestY;` — the anchor
    // survives a failed `QuickFindHome` (c21856).
    n.home_anchor = Some((best_x, best_y));
    // A03-0049 / `NPC.cs:81731`: `NewNPC`'s For-the-Worthy `Next(3)` roll
    // precedes `GiveTownUniqueDataToNPCsThatNeedIt` (`:81748`) and runs for
    // every spawn, not only the 46/62 swaps.
    crate::world_sim::npcs::ftw_new_npc_draw(
        rng,
        world.seeds.contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY),
    );
    // `NPC.NewNPC` → `GiveTownUniqueDataToNPCsThatNeedIt` (`NPC.cs:81748`/
    // `:81818-81835`): the name + variation draws ride the active
    // `UpdateTime` stream (`Main.cs:18075`; `WorldGen.genRand` aliases
    // `Main.rand`, `WorldGen.cs:4349`) before the `:5108` `Next(6)`; the
    // `ShimmeredTownNPCs[type]` post-roll override (`:81829-81832`) rides
    // the live table threaded from the caller.
    crate::town_arrival_pets::spawn_town_tail_unique_data(
        &mut n,
        shimmered.is_shimmered(prioritized.net_id()),
        &mut *rng,
    );
    n.homeless = true; // `:5096`
    n.homeless_despawn = true; // `:5097`
    if num8 < best_x {
        n.facing = 1;
    } else if num8 > best_x {
        n.facing = -1;
    }
    npcs.push(n);
    let idx = npcs.len() - 1;
    // `:5107`: QuickFindHome(num15) — the three-pass scan around the anchor.
    let unlocked_truffle_spawn = world.unlocked_truffle_spawn;
    if let Some((hx, hy)) = town::quick_find_home(
        world,
        npcs,
        best_x,
        best_y,
        Some(idx),
        prioritized.net_id(),
        unlocked_truffle_spawn,
        &mut statics.wg_can_spawn,
    ) {
        npcs[idx].home = Some((hx, hy));
        npcs[idx].home_anchor = Some((hx, hy));
        npcs[idx].homeless = false;
        npcs[idx].homeless_despawn = false;
        nohobo += 1;
    }
    // `:5108-5111`: the Next(6) chat variant — drawn even when the NPC just
    // housed (the key picks HasArrived instead).
    let num16 = rng.next_max(6);
    let key = if npcs[idx].homeless {
        format!("Announcement.HomelessArrived_{num16}")
    } else {
        "Announcement.HasArrived".to_string()
    };
    // `:5111`: `Main.npc[num15].GetFullNetName()` — the given name + type
    // title while named, else `TypeName` (`NPC.cs:7383-7390`).
    let name = crate::npc_names::full_name(&npcs[idx]);
    crate::chat::broadcast_death_text(
        chat,
        &crate::lang::text_args(&key, &[name]),
        crate::chat::COLOR_NPC_TRAVEL,
    );
    nohobo
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_world_helpers::{build_furnished_room, ground};

    fn guide(home: Option<(i32, i32)>) -> Npc {
        let mut n = Npc::new(NpcKind::Guide, 65.0 * 16.0, 106.0 * 16.0, 1, 0.0);
        n.home = home;
        n.hp = n.max_hp;
        n
    }

    /// The field-level driver's harness: the homeless gates + the edge
    /// arrival through one call shape.
    struct Harness {
        world: World,
        npcs: Vec<Npc>,
        rooms: TownRooms,
        arrival: ArrivalState,
        statics: TownSpawnStatics,
        rng: UnifiedRandom,
        shimmered: crate::town::ShimmeredTownNpcs,
        chat: crate::chat::ChatMonitor,
    }

    impl Harness {
        fn new() -> Self {
            Self {
                world: ground(),
                npcs: Vec::new(),
                rooms: TownRooms::new(),
                arrival: ArrivalState::new(),
                statics: TownSpawnStatics::default(),
                rng: UnifiedRandom::new(42),
                shimmered: crate::town::ShimmeredTownNpcs::new(),
                chat: crate::chat::ChatMonitor::default(),
            }
        }

        fn spawn(&mut self) -> u32 {
            spawn_homeless_npc(
                &mut self.world,
                &mut self.npcs,
                &mut self.rooms,
                &mut self.arrival,
                &mut self.statics,
                None,
                &std::collections::HashMap::new(),
                &mut self.rng,
                &self.shimmered,
                &mut self.chat,
            )
        }
    }

    /// `WorldGen.cs:4945`: the gate chain — a live timeout, the night,
    /// an eclipse, a started invasion or no prioritized type each block the
    /// arrival before any draw.
    #[test]
    fn the_homeless_gates_block_before_any_draw() {
        let mut h = Harness::new();
        h.arrival.prioritized = Some(NpcKind::Merchant);
        h.npcs.push(guide(Some((65, 106))));
        let pristine = h.rng.clone();
        // The fresh-world timeout (54000, clearWorld) blocks.
        h.spawn();
        assert_eq!(h.rng, pristine);
        assert_eq!(h.npcs.len(), 1);
        // Timeout expired but night blocks.
        h.statics.homeless_spawn_timeout = 0;
        h.world.day_time = false;
        h.spawn();
        assert_eq!(h.rng, pristine);
        // Day but eclipse blocks.
        h.world.day_time = true;
        h.world.eclipse = true;
        h.spawn();
        assert_eq!(h.rng, pristine);
        // A started invasion blocks.
        h.world.eclipse = false;
        h.world.invasion_type = 1;
        h.world.invasion_delay = 0;
        h.world.invasion_size = 10;
        h.spawn();
        assert_eq!(h.rng, pristine);
        assert_eq!(h.npcs.len(), 1, "no arrival through any gate");
    }

    /// `WorldGen.cs:4958-4968`: an existing homeless town NPC (Guide
    /// included) or a live NPC of the prioritized type blocks the arrival.
    #[test]
    fn an_existing_homeless_or_resident_type_blocks() {
        let mut h = Harness::new();
        h.statics.homeless_spawn_timeout = 0;
        h.arrival.prioritized = Some(NpcKind::Merchant);
        h.npcs.push(guide(Some((65, 106))));
        // A homeless Guide blocks (includeGuide: true, `:4958`).
        h.npcs.push(guide(None));
        let pristine = h.rng.clone();
        h.spawn();
        assert_eq!(h.rng, pristine);
        assert_eq!(h.npcs.len(), 2);
        // Swap the homeless Guide for a resident Merchant: the type gate.
        h.npcs.pop();
        let mut merchant = Npc::new(NpcKind::Merchant, 0.0, 0.0, 1, 0.0);
        merchant.home = Some((70, 106));
        merchant.hp = merchant.max_hp;
        h.npcs.push(merchant);
        h.spawn();
        assert_eq!(h.rng, pristine);
        assert_eq!(h.npcs.len(), 2);
    }

    /// A03-0001 / `WorldGen.cs:4953`: the housed-resident census reads
    /// `!nPC.homeless`, not the presence of a home tile pair. A homeless
    /// Truffle (160 is excluded from `FindAnyHomelessTownNPC`) that still
    /// carries a stale home pair is NOT a housed resident: the `num == 0`
    /// gate refuses before any draw.
    #[test]
    fn a03_0001_homeless_with_stale_home_is_not_a_housed_resident() {
        let mut h = Harness::new();
        h.world.day_time = true;
        h.statics.homeless_spawn_timeout = 0;
        h.arrival.prioritized = Some(NpcKind::Merchant);
        let mut truffle = Npc::new(NpcKind::Truffle, 65.0 * 16.0, 106.0 * 16.0, 1, 0.0);
        truffle.home = Some((65, 106)); // stale pair stays on a homeless NPC
        truffle.homeless = true;
        truffle.hp = truffle.max_hp;
        h.npcs.push(truffle);
        let pristine = h.rng.clone();
        h.spawn();
        assert_eq!(h.rng, pristine, "zero housed residents: no draw");
        assert_eq!(h.npcs.len(), 1, "no arrival through the empty census");
    }

    /// `WorldGen.cs:5001-5111`'s RNG census: the full edge-arrival arm draws
    /// the house pick (1), k roofline picks (1 <= k <= 30), the `NewNPC`
    /// naming (`:5093` → `GiveTownUniqueDataToNPCsThatNeedIt`: the Merchant's
    /// `getNewNPCName` draw + the legacy profile's `GetNameForVariant`
    /// re-name = 2, `NPC.cs:81823-81825`) and the chat variant (1) — the twin
    /// replays the exact stream prefix on `UpdateTime`.
    #[test]
    fn the_edge_arrival_draws_pick_plus_roofline_plus_chat() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut h = Harness::new();
        h.world.day_time = true;
        h.statics.homeless_spawn_timeout = 0;
        h.arrival.prioritized = Some(NpcKind::Merchant);
        h.npcs.push(guide(Some((65, 106))));
        h.spawn();
        assert_eq!(h.npcs.len(), 2, "the Merchant arrived");
        let arrival = &h.npcs[1];
        assert_eq!(arrival.kind, NpcKind::Merchant);
        assert!(arrival.homeless_despawn || arrival.home.is_some());
        assert!(
            !arrival.given_name.is_empty(),
            "the edge arrival names himself (`NPC.cs:81823`)"
        );
        // `:5111`: `GetFullNetName()` — the given name + type title.
        let full = crate::npc_names::full_name(arrival);
        assert!(
            full.contains(" the Merchant"),
            "the full name rides the announcement: {full}"
        );
        assert!(
            h.chat
                .messages
                .iter()
                .any(|m| m.text.contains(&full)
                    && m.color == crate::chat::COLOR_NPC_TRAVEL),
            "the arrival broadcast carries GetFullNetName (`:5111`): {:?}",
            h.chat.messages.iter().map(|m| &m.text).collect::<Vec<_>>()
        );
        // Twin: replay the census on a fresh stream — 1 house pick, the
        // roofline picks until the first accepted one, the 2 naming draws,
        // 1 chat roll.
        let mut twin = UnifiedRandom::new(42);
        let _ = twin.next_max(1); // Next(num2), one resident home
        let (min_x, max_x) = roofline_span(&h.world, 65, 106);
        let mut best_x = 65;
        for m in 0..30 {
            let roll = twin.next_range(min_x, max_x + 1);
            if m < 20 {
                if roll < best_x - 1 || roll > best_x + 1 {
                    best_x = roll;
                    break;
                }
            } else if roll != best_x {
                best_x = roll;
                break;
            }
        }
        // `NPC.cs:81823-81825`: `getNewNPCName(17)` then the legacy profile's
        // `GetNameForVariant` re-name — two `MerchantNames` draws.
        let names = crate::lang::category_size("MerchantNames") as i32;
        let _ = twin.next_max(names);
        let _ = twin.next_max(names);
        let _ = twin.next_max(6);
        assert_eq!(
            h.rng, twin,
            "exactly 1 + k + 2 naming + 1 draws on the UpdateTime stream"
        );
    }

    /// F278 c2374 — the walker drain's `NewNPC` naming debits the
    /// `UpdateWorldGen` stream (`TrySpawningTownNPC` → `SpawnTownNPC` runs
    /// inside `SwapRandom("UpdateWorldGen")`, `Main.cs:18082-18085`), NOT
    /// `UpdateTime`; the Guide's two `GuideNames` draws are the whole debit.
    #[test]
    fn the_walker_drain_names_on_the_update_world_gen_stream() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut w = ground();
        build_furnished_room(&mut w, 60, 100, 12, 9);
        let mut npcs: Vec<Npc> = Vec::new();
        let mut rooms = TownRooms::new();
        let mut state = ArrivalState::new();
        state.prioritized = Some(NpcKind::Guide);
        state.set_can_spawn(NpcKind::Guide);
        let mut statics = TownSpawnStatics::default();
        let mut chat = crate::chat::ChatMonitor::default();
        let seed = 42;
        let mut rngs = crate::app::NamedRngs::new(seed);
        let shimmered = crate::town::ShimmeredTownNpcs::new();
        let mut naming = TownSpawnNaming {
            rngs: &mut rngs,
            shimmered: &shimmered,
        };
        let drained = drain_town_spawn_requests(
            &[(65, 105)],
            &mut w,
            &mut npcs,
            &mut rooms,
            &mut state,
            &mut statics,
            &[],
            false,
            &mut chat,
            Some(&mut naming),
        );
        assert_eq!(drained.nohobo, 1);
        assert_eq!(drained.arrivals, vec![NpcKind::Guide]);
        assert!(!npcs[0].given_name.is_empty(), "the Guide names himself");
        // `UpdateTime` untouched (not even lazily created); the naming draws
        // land on `UpdateWorldGen`: two `GuideNames` draws.
        assert!(
            !rngs.is_created(crate::app::RngKey::UpdateTime),
            "the walker naming must not create/debit the UpdateTime stream"
        );
        let mut twin = UnifiedRandom::new(seed);
        let names = crate::lang::category_size("GuideNames") as i32;
        let _ = twin.next_max(names);
        let _ = twin.next_max(names);
        assert_eq!(
            *rngs.stream(crate::app::RngKey::UpdateWorldGen),
            twin,
            "exactly two GuideNames draws on the UpdateWorldGen stream"
        );
    }

    /// F278 c2375 (a11-046) — a `Successful` `LastFoundHouse` retry
    /// (`WorldGen.cs:4973`) names the arrival on the caller's `UpdateTime`
    /// stream (`Main.cs:66898`/`:18075`) and announces the FULL name
    /// (`:5484`); the Merchant's two `MerchantNames` draws are the whole
    /// retry debit.
    #[test]
    fn the_homeless_retry_names_on_the_update_time_stream() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut h = Harness::new();
        build_furnished_room(&mut h.world, 60, 100, 12, 9);
        h.world.day_time = true;
        h.statics.homeless_spawn_timeout = 0;
        h.statics.last_found_house = (65, 105);
        h.arrival.prioritized = Some(NpcKind::Merchant);
        h.arrival.set_can_spawn(NpcKind::Merchant);
        h.npcs.push(guide(Some((20, 20))));
        let ret = h.spawn();
        assert_eq!(ret, 1, "the Successful retry counts one NO_HOBO");
        assert_eq!(h.statics.homeless_spawn_timeout, 54000, "the timeout armed");
        let merchant = h
            .npcs
            .iter()
            .find(|n| n.kind == NpcKind::Merchant)
            .expect("the retry arrival");
        assert!(
            !merchant.given_name.is_empty(),
            "the retry arrival names himself (`:5467`)"
        );
        let expected = crate::lang::text_args(
            "Announcement.HasArrived",
            &[crate::npc_names::full_name(merchant)],
        );
        assert!(
            h.chat
                .messages
                .iter()
                .any(|m| m.text == expected && m.color == crate::chat::COLOR_NPC_TRAVEL),
            "the HasArrived broadcast carries GetFullNetName (`:5484`): {:?}",
            h.chat.messages.iter().map(|m| &m.text).collect::<Vec<_>>()
        );
        // Twin: exactly the two naming draws on the UpdateTime stream.
        let mut twin = UnifiedRandom::new(42);
        let names = crate::lang::category_size("MerchantNames") as i32;
        let _ = twin.next_max(names);
        let _ = twin.next_max(names);
        assert_eq!(
            h.rng, twin,
            "the retry naming debits UpdateTime: 2 MerchantNames draws"
        );
    }

    /// F278 c2375 (a11-049) — the type-0 arm of the C# `:4984-5111`
    /// fall-through (a relocation inside the `:4973` retry zeroes
    /// `prioritizedTownNPCType`, `:5369`): the `:5108` `Next(6)` draw and the
    /// `:5111` broadcast with the empty type name (`Lang.GetNPCName(0)` is
    /// `LocalizedText.Empty`), keyed by the `QuickFindHome(0)` outcome
    /// (`:5110`: `HomelessArrived_{n}` vs `HasArrived`). The arm sits behind
    /// the `:4962-4968` gate (any live NPC of the prioritized type returns
    /// before the retry), so the tail is exercised directly.
    #[test]
    fn the_type_zero_homeless_tail_draws_next6_and_broadcasts() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut rng = UnifiedRandom::new(42);
        let mut chat = crate::chat::ChatMonitor::default();
        broadcast_type_zero_homeless_arrival(&mut rng, &mut chat, false);
        let mut twin = UnifiedRandom::new(42);
        let num16 = twin.next_max(6);
        assert_eq!(rng, twin, "one Next(6) draw (`:5108`)");
        let expected = crate::lang::text_args(
            &format!("Announcement.HomelessArrived_{num16}"),
            &[String::new()],
        );
        assert_eq!(chat.messages.len(), 1);
        assert_eq!(
            chat.messages[0].text, expected,
            "GetFullNetName of type 0 is the empty type name (`:5111`)"
        );
        assert_eq!(chat.messages[0].color, crate::chat::COLOR_NPC_TRAVEL);
        // A successful QuickFindHome(0) (`:5685-5690`) flips the key to
        // HasArrived; the Next(6) draw still happens (`:5108`).
        let mut rng = UnifiedRandom::new(42);
        let mut chat = crate::chat::ChatMonitor::default();
        broadcast_type_zero_homeless_arrival(&mut rng, &mut chat, true);
        let mut twin = UnifiedRandom::new(42);
        let _ = twin.next_max(6);
        assert_eq!(rng, twin, "one Next(6) draw even when housed");
        assert_eq!(chat.messages.len(), 1);
        assert_eq!(
            chat.messages[0].text,
            crate::lang::text_args("Announcement.HasArrived", &[String::new()]),
            "the housed type-0 key (`:5110`)"
        );
    }

    /// Audit 4 c21868/c21872/c21873/c21874 — `GiveTownUniqueDataToNPCsThatNeedIt`
    /// forces `townNpcVariationIndex = 1` when `ShimmeredTownNPCs[Type]` is
    /// set (`NPC.cs:81829-81832`); both homeless `NewNPC` sites (the `:4973`
    /// retry and the edge arrival) must read the live table.
    #[test]
    fn a_shimmered_homeless_arrival_keeps_variation_one() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // Edge arrival (`:5093`).
        let mut h = Harness::new();
        h.world.day_time = true;
        h.statics.homeless_spawn_timeout = 0;
        h.arrival.prioritized = Some(NpcKind::Merchant);
        h.npcs.push(guide(Some((65, 106))));
        h.shimmered.set_shimmered(NpcKind::Merchant.net_id(), true);
        h.spawn();
        let edge = h
            .npcs
            .iter()
            .find(|n| n.kind == NpcKind::Merchant)
            .expect("the edge arrival");
        assert_eq!(
            edge.variation_index, 1,
            "ShimmeredTownNPCs[17] forces variation 1 (`NPC.cs:81829-81832`)"
        );
        // LastFoundHouse retry (`:5467`).
        let mut r = Harness::new();
        build_furnished_room(&mut r.world, 60, 100, 12, 9);
        r.world.day_time = true;
        r.statics.homeless_spawn_timeout = 0;
        r.statics.last_found_house = (65, 105);
        r.arrival.prioritized = Some(NpcKind::Merchant);
        r.arrival.set_can_spawn(NpcKind::Merchant);
        r.npcs.push(guide(Some((20, 20))));
        r.shimmered.set_shimmered(NpcKind::Merchant.net_id(), true);
        assert_eq!(r.spawn(), 1, "the Successful retry counts NO_HOBO");
        let retry = r
            .npcs
            .iter()
            .find(|n| n.kind == NpcKind::Merchant)
            .expect("the retry arrival");
        assert_eq!(
            retry.variation_index, 1,
            "the retry naming seam also carries the live shimmer table"
        );
    }

    /// `WorldGen.cs:5114-5157`: the first homelessDespawn NPC departs at
    /// night with no player near; a housed one only clears the flag; a
    /// player in the safe-range box vetoes the departure. ZERO draws.
    #[test]
    fn the_homeless_departure_is_the_safe_range_veto() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut npcs = vec![guide(None)];
        npcs[0].homeless_despawn = true;
        let mut chat = crate::chat::ChatMonitor::default();
        // No player: the departure runs.
        unspawn_homeless_npc(&mut npcs, None, &std::collections::HashMap::new(), &mut chat);
        assert!(npcs.is_empty(), "the homeless NPC departed");
        assert_eq!(chat.messages.len(), 1, "the Lang.misc[35] broadcast");
        // `:5152`: `Main.npc[num].GetFullNetName()` — a named Guide departs
        // under "{given} the Guide", not the bare type name (`:7383-7390`).
        let mut named = guide(None);
        named.given_name = "Andrew".into();
        named.homeless_despawn = true;
        let expected = crate::npc_names::full_name(&named);
        assert!(expected.contains(" the Guide"), "full name: {expected}");
        let mut npcs = vec![named];
        let mut chat = crate::chat::ChatMonitor::default();
        unspawn_homeless_npc(&mut npcs, None, &std::collections::HashMap::new(), &mut chat);
        assert_eq!(chat.messages.len(), 1);
        assert!(
            chat.messages[0].text.contains(&expected),
            "the departure carries GetFullNetName (`:5152`): {:?}",
            chat.messages[0].text
        );
        assert_eq!(chat.messages[0].color, crate::chat::COLOR_NPC_TRAVEL);
        // A housed homelessDespawn NPC only clears the flag (`:5129-5133`).
        let mut housed = guide(Some((65, 106)));
        housed.homeless_despawn = true;
        let mut npcs = vec![housed];
        unspawn_homeless_npc(&mut npcs, None, &std::collections::HashMap::new(), &mut chat);
        assert_eq!(npcs.len(), 1);
        assert!(!npcs[0].homeless_despawn, "the flag cleared, no departure");
        // A player inside the box vetoes (`:5141-5149`).
        let mut n = guide(None);
        n.homeless_despawn = true;
        let mut npcs = vec![n];
        let mut player = crate::player::Player::spawn(&ground());
        let (cx, cy) = npcs[0].center();
        player.x = cx;
        player.y = cy;
        unspawn_homeless_npc(&mut npcs, Some(&player), &std::collections::HashMap::new(), &mut chat);
        assert_eq!(npcs.len(), 1, "the player's presence keeps the NPC");
    }

    /// `WorldGen.cs:75701-75714`: the delay counter gates the spawn; the
    /// Next(4) draw fires ONLY on a wall-34 tile (the short-circuit).
    #[test]
    fn the_try_spawning_gate_counts_and_draws_only_on_wall_34() {
        let mut statics = TownSpawnStatics {
            npc_spawn_period: 20,
            ..Default::default()
        };
        let mut rng = UnifiedRandom::new(7);
        let pristine = rng.clone();
        // 19 sub-period calls: no fire, no draw (wall 0).
        for _ in 0..19 {
            assert!(!try_spawning_town_npc_gate(0, 0, false, &mut statics, &mut rng));
        }
        assert_eq!(rng, pristine, "a non-34 wall draws nothing");
        // The 20th fires with no draw.
        assert!(try_spawning_town_npc_gate(0, 0, false, &mut statics, &mut rng));
        assert_eq!(statics.npc_spawn_delay, 0, "the counter reset");
        assert_eq!(rng, pristine);
        // Wall 34 draws the Next(4) on the fire tick.
        for _ in 0..19 {
            try_spawning_town_npc_gate(34, 0, false, &mut statics, &mut rng);
        }
        let _ = try_spawning_town_npc_gate(34, 0, false, &mut statics, &mut rng);
        let mut twin = UnifiedRandom::new(7);
        let _ = twin.next_max(4);
        assert_eq!(rng, twin, "exactly one Next(4) on the wall-34 fire");
        // The invasion/eclipse guards skip before the counter.
        let before = statics.npc_spawn_delay;
        assert!(!try_spawning_town_npc_gate(0, 1, false, &mut statics, &mut rng));
        assert!(!try_spawning_town_npc_gate(0, 0, true, &mut statics, &mut rng));
        assert_eq!(statics.npc_spawn_delay, before);
    }

    /// The Truffle's room gate helper: 100 glowing-mushroom blocks inside
    /// the tested-room window (`CheckSpecialTownNPCSpawningConditions`,
    /// `WorldGen.cs:4885-4898`, threshold 100), outside the room so the
    /// score/room scan is untouched.
    fn room_with_mushrooms() -> World {
        let mut w = ground();
        // `Main.NoFunctionalSurface` (`worldSurface <= 30`) skips the Truffle's
        // surface gate (`WorldGen.cs:4881`), leaving only the mushroom count.
        w.world_surface = 30.0;
        build_furnished_room(&mut w, 60, 105, 12, 9);
        // 100 glowing mushrooms anywhere inside the tested-room window
        // (`check_special_town_npc_spawning_conditions`, threshold 100). They
        // sit above the room so the flood-fill/score is untouched.
        let mut placed = 0;
        'outer: for x in 16..116 {
            for y in 66..100 {
                let i = w.index(x, y);
                if !w.tiles[i].active() {
                    w.tiles[i] = tr_core::Tile {
                        kind: 71,
                        ..Default::default()
                    };
                    w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
                    placed += 1;
                    if placed == tr_core::housing::MUSHROOM_TILE_THRESHOLD {
                        break 'outer;
                    }
                }
            }
        }
        // Sanity: the fixture must clear the Truffle's mushroom gate.
        let scan = tr_core::housing::check_room(&w, 65, 108).unwrap();
        assert!(
            tr_core::housing::check_special_town_npc_spawning_conditions(&w, &scan, 160, false),
            "room_with_mushrooms: placed {placed}, gate closed; scan x {}..{} y {}..{}",
            scan.x1,
            scan.x2,
            scan.y1,
            scan.y2
        );
        w
    }

    fn unlock_flag(w: &World, kind: NpcKind) -> bool {
        match kind {
            NpcKind::Merchant => w.unlocked_merchant_spawn,
            NpcKind::Nurse => w.unlocked_nurse_spawn,
            NpcKind::ArmsDealer => w.unlocked_arms_dealer_spawn,
            NpcKind::Demolitionist => w.unlocked_demolitionist_spawn,
            NpcKind::DyeTrader => w.unlocked_dye_trader_spawn,
            NpcKind::PartyGirl => w.unlocked_party_girl,
            NpcKind::Princess => w.unlocked_princess,
            NpcKind::TownSlimeGreen => w.unlocked_slime_green_spawn,
            NpcKind::Truffle => w.unlocked_truffle_spawn,
            _ => false,
        }
    }

    /// P1 (review) — every `Successful` arrival latches its `unlocked*Spawn`
    /// flag (`WorldGen.cs:5486-5517`, all nine cases). Before the arrival the
    /// flag is false; after it, true. The removed immediate-arrival path in
    /// `world_sim/npcs.rs` carried five of these writers, so this pins the
    /// restored switch.
    #[test]
    fn every_town_arrival_latches_its_unlock_flag() {
        for kind in [
            NpcKind::Merchant,
            NpcKind::DyeTrader,
            NpcKind::Nurse,
            NpcKind::ArmsDealer,
            NpcKind::Demolitionist,
            NpcKind::PartyGirl,
            NpcKind::Princess,
            NpcKind::TownSlimeGreen,
            NpcKind::Truffle,
        ] {
            let mut w = room_with_mushrooms();
            let mut npcs: Vec<Npc> = Vec::new();
            let mut rooms = TownRooms::new();
            let mut state = ArrivalState::new();
            state.prioritized = Some(kind);
            state.set_can_spawn(kind);
            let mut statics = TownSpawnStatics::default();
            let mut chat = crate::chat::ChatMonitor::default();
            assert!(!unlock_flag(&w, kind), "{kind:?}: the flag starts false");
            let out = spawn_town_npc(
                &mut w,
                &mut npcs,
                &mut rooms,
                &mut state,
                &mut statics,
                65,
                108,
                true,
                &[],
                false,
                &mut chat,
                None,
            );
            assert_eq!(out, TownNpcSpawnResult::Successful, "{kind:?} arrives");
            assert!(
                unlock_flag(&w, kind),
                "{kind:?}: the arrival latches its unlock flag (`:5486-5517`)"
            );
        }
    }

    /// `WorldGen.cs:5317-5524`: a house-wall pick with an open canSpawn
    /// entry and a furnished room spawns the prioritized type, writes the
    /// room home, clears the entry + prioritized and broadcasts HasArrived.
    #[test]
    fn the_full_spawn_places_the_prioritized_type_in_the_room() {
        let mut w = ground();
        build_furnished_room(&mut w, 60, 100, 12, 9);
        let mut npcs: Vec<Npc> = Vec::new();
        let mut rooms = TownRooms::new();
        let mut state = ArrivalState::new();
        state.prioritized = Some(NpcKind::Guide);
        state.set_can_spawn(NpcKind::Guide);
        let mut statics = TownSpawnStatics::default();
        let mut chat = crate::chat::ChatMonitor::default();
        let out = spawn_town_npc(
            &mut w, &mut npcs, &mut rooms, &mut state, &mut statics,
            65, 105, true, &[], false, &mut chat, None,
        );
        assert_eq!(out, TownNpcSpawnResult::Successful);
        assert_eq!(npcs.len(), 1);
        assert_eq!(npcs[0].kind, NpcKind::Guide);
        let (hx, hy) = npcs[0].home.expect("the arrival writes its home");
        assert!((60..=71).contains(&hx) && (100..=108).contains(&hy));
        assert!(!state.can_spawn(NpcKind::Guide), "the entry closed");
        assert_eq!(state.prioritized, None, "the prioritized slot zeroed");
        assert_eq!(chat.messages.len(), 1, "the HasArrived broadcast");
    }

    /// `WorldGen.cs:5522-5523`: a house found with no spawnable type writes
    /// LastFoundHouse and returns FoundHouseNoSpawn — the SpawnHomelessNPC
    /// retry anchor.
    #[test]
    fn a_house_with_no_spawn_writes_last_found_house() {
        let mut w = ground();
        build_furnished_room(&mut w, 60, 100, 12, 9);
        let mut npcs: Vec<Npc> = Vec::new();
        let mut rooms = TownRooms::new();
        let mut state = ArrivalState::new(); // prioritized = None
        let mut statics = TownSpawnStatics::default();
        let mut chat = crate::chat::ChatMonitor::default();
        let out = spawn_town_npc(
            &mut w, &mut npcs, &mut rooms, &mut state, &mut statics,
            65, 105, true, &[], false, &mut chat, None,
        );
        assert_eq!(out, TownNpcSpawnResult::FoundHouseNoSpawn);
        assert_eq!(statics.last_found_house, (65, 105));
        assert!(npcs.is_empty());
    }

    /// W4-d119 escalation 1 — the walker drain: each queued `(x, y)` runs the
    /// full `SpawnTownNPC` (`WorldGen.cs:75710`); a `Successful` arrival counts
    /// one NO_HOBO, a `FoundHouseNoSpawn` writes LastFoundHouse and counts none.
    #[test]
    fn the_walker_drain_runs_the_full_spawn_per_request() {
        let mut w = ground();
        build_furnished_room(&mut w, 60, 100, 12, 9);
        build_furnished_room(&mut w, 90, 100, 12, 9);
        let mut npcs: Vec<Npc> = Vec::new();
        let mut rooms = TownRooms::new();
        let mut state = ArrivalState::new();
        state.prioritized = Some(NpcKind::Guide);
        state.set_can_spawn(NpcKind::Guide);
        let mut statics = TownSpawnStatics::default();
        let mut chat = crate::chat::ChatMonitor::default();
        // One request at the furnished room: the Guide arrives (NO_HOBO 1).
        let drained = drain_town_spawn_requests(
            &[(65, 105)],
            &mut w, &mut npcs, &mut rooms, &mut state, &mut statics,
            &[], false, &mut chat, None,
        );
        assert_eq!(drained.nohobo, 1);
        assert_eq!(drained.arrivals, vec![NpcKind::Guide]);
        assert_eq!(npcs.len(), 1);
        assert_eq!(npcs[0].kind, NpcKind::Guide);
        // A second request at the OTHER room with the prioritized slot now
        // empty: the house is found but nobody spawns — LastFoundHouse
        // writes, NO_HOBO stays 0. (The first room would be `Blocked`: an
        // occupied same-category room scores -1, `WorldGen.cs:5790-5795`
        // -> `:5344-5347`, which never reaches the `:5522` write.)
        let drained = drain_town_spawn_requests(
            &[(95, 105)],
            &mut w, &mut npcs, &mut rooms, &mut state, &mut statics,
            &[], false, &mut chat, None,
        );
        assert_eq!(drained.nohobo, 0);
        assert!(drained.arrivals.is_empty());
        assert_eq!(statics.last_found_house, (95, 105));
        assert_eq!(npcs.len(), 1, "no second copy spawned");
    }

    /// `WorldGen.cs:4788-4826`: the type-order walk — a resident clears its
    /// own canSpawn entry; HasRoomQuick returns at once; the prioritized
    /// type is only the fallback.
    #[test]
    fn the_spawnable_query_walks_types_and_clears_residents() {
        let mut w = ground();
        build_furnished_room(&mut w, 60, 100, 12, 9);
        let scan = check_room(&w, 65, 105).unwrap();
        let mut state = ArrivalState::new();
        state.set_can_spawn(NpcKind::Guide);
        state.set_can_spawn(NpcKind::Merchant);
        state.prioritized = Some(NpcKind::Merchant);
        let mut rooms = TownRooms::new();
        // A resident Guide: his entry clears, the Merchant (priorized, no
        // room, not a pet) is the fallback result.
        let npcs = vec![guide(Some((65, 106)))];
        let got = is_there_a_spawnable_prioritized_town_npc(
            &w, &scan, &mut state, &rooms, &npcs, (65, 106), false,
        );
        assert_eq!(got, Some(17), "the Merchant fallback");
        assert!(!state.can_spawn(NpcKind::Guide), "the resident closed his entry");
        // A stored Merchant room wins outright (`:4812-4815`).
        rooms.set_room(17, 65, 106);
        let got = is_there_a_spawnable_prioritized_town_npc(
            &w, &scan, &mut state, &rooms, &npcs, (65, 106), false,
        );
        assert_eq!(got, Some(17));
    }

    /// A03-0011 / `WorldGen.cs:5364-5367`: the relocation arm clears BOTH
    /// `homeless` and `homelessDespawn` alongside the new home tiles.
    #[test]
    fn a03_0011_spawn_town_npc_relocation_clears_homeless() {
        let mut w = ground();
        build_furnished_room(&mut w, 60, 100, 12, 9);
        let mut mover = guide(None);
        mover.homeless = true;
        mover.homeless_despawn = true;
        let mut npcs = vec![mover];
        let mut rooms = TownRooms::new();
        let mut state = ArrivalState::new();
        state.prioritized = Some(NpcKind::Guide);
        state.set_can_spawn(NpcKind::Guide);
        let mut statics = TownSpawnStatics::default();
        let mut chat = crate::chat::ChatMonitor::default();
        let out = spawn_town_npc(
            &mut w, &mut npcs, &mut rooms, &mut state, &mut statics,
            65, 105, false, &[], false, &mut chat, None,
        );
        assert_eq!(out, TownNpcSpawnResult::RelocatedHomeless);
        assert_eq!(npcs.len(), 1, "no new NPC spawned");
        assert!(npcs[0].home.is_some(), "the relocation writes the new home");
        assert!(!npcs[0].homeless, "homeless clears (`WorldGen.cs:5366`)");
        assert!(!npcs[0].homeless_despawn, "homelessDespawn clears (`:5367`)");
        assert!(!state.can_spawn(NpcKind::Guide), "the entry closed");
        assert_eq!(state.prioritized, None, "the prioritized slot zeroed");
    }

    /// A03-0046 / `WorldGen.cs:5071-5078`, `:5142-5149`, `:5404-5411`: the
    /// safe-range scans are `for (int i = 0; i < 255; i++)` loops over EVERY
    /// active player — a remote peer in the box vetoes the spawn/departure
    /// even when the local player is far away.
    #[test]
    fn a03_0046_remote_player_vetoes_town_safe_range_scan() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        let mut player = crate::player::Player::spawn(&ground());
        player.x = 0.0;
        player.y = 0.0;
        let mut npc = guide(None);
        npc.homeless_despawn = true;
        let (cx, cy) = npc.center();
        let mut peers = std::collections::HashMap::new();
        peers.insert(
            9u32,
            crate::net::PlayerNet {
                id: 9,
                x: cx,
                y: cy,
                hp: 100,
                max_hp: 100,
                ..Default::default()
            },
        );
        let rects = player_hitboxes(Some(&player), &peers);
        assert_eq!(rects.len(), 2, "local player + one active peer");
        assert_eq!(rects[0], (player.x, player.y, player.width, player.height));
        assert_eq!(
            rects[1],
            (cx as i32 as f32, cy as i32 as f32, crate::player::WIDTH, crate::player::HEIGHT),
            "peer hitbox = PlayerNet::hitbox (getRect, int-truncated)"
        );
        // The local player at (0,0) is outside the box around tile (65,106);
        // the remote peer inside it still vetoes the rect.
        assert!(player_in_rect(&rects, safe_range_rect(65, 106)));
        let local_only = player_hitboxes(Some(&player), &std::collections::HashMap::new());
        assert!(!player_in_rect(&local_only, safe_range_rect(65, 106)));
        // UnspawnHomelessNPC: the remote peer keeps the homeless NPC.
        let mut npcs = vec![npc];
        let mut chat = crate::chat::ChatMonitor::default();
        unspawn_homeless_npc(&mut npcs, None, &peers, &mut chat);
        assert_eq!(npcs.len(), 1, "remote player in the safe-range box vetoes");
        assert!(chat.messages.is_empty());
        unspawn_homeless_npc(&mut npcs, None, &std::collections::HashMap::new(), &mut chat);
        assert!(npcs.is_empty(), "no player in the box: the NPC departs");
    }

    /// A03-0047 / `WorldGen.cs:5488-5492`: the Truffle arrival switch fires
    /// IT_CAN_TALK (18), latches `unlockedTruffleSpawn` and sends
    /// `NetMessage.SendData(7)` — the inline walker path must call
    /// `app.net_world_repush()` right after `notify_progression_net(18)`.
    /// Source-scan: the Host broadcast itself needs a live `Server` socket.
    #[test]
    fn a03_0047_truffle_arrival_repushes_world_info() {
        let src = include_str!("town_spawn.rs").replace("\r\n", "\n");
        let start = src
            .find("pub(crate) fn spawn_town_npc_inline(app: &mut crate::app::App, x: i32, y: i32)")
            .expect("spawn_town_npc_inline present");
        let end = src[start..]
            .find("\n}\n")
            .map(|i| start + i)
            .expect("spawn_town_npc_inline body closes");
        let body = &src[start..end];
        let truffle_at = body
            .find("if kind == Some(NpcKind::Truffle)")
            .expect("Truffle arm present");
        let arm = &body[truffle_at..];
        let notify_at = arm
            .find("app.notify_progression_net(18)")
            .expect("progression 18 in the Truffle arm");
        let repush_at = arm
            .find("app.net_world_repush()")
            .expect("SendData(7) re-push in the Truffle arm");
        assert!(
            notify_at < repush_at,
            "the world-info re-push follows NotifyProgressionEvent(18) (`WorldGen.cs:5489-5491`)"
        );
    }

    /// A03-0048 / `Main.cs:18033`/`:18079`, `WorldGen.cs:5010-5068`: across
    /// `UpdateTime` the Bubble tile 379 is non-solid, so the SpawnHomelessNPC
    /// roofline/surface scans must not use it as floor or overhead blocker,
    /// while the base table keeps 379 solid for the SpawnTownNPC paths.
    #[test]
    fn a03_0048_homeless_scans_treat_bubble_379_non_solid() {
        assert!(TILE_SOLID.has(379), "the base TILE_SOLID table carries 379");
        assert!(!TILE_SOLID_TOP.has(379), "379 is not tileSolidTop");
        assert!(!tile_solid_for(379, false), "UpdateTime: tileSolid[379] = false");
        assert!(tile_solid_for(379, true), "the 379=true windows/SpawnTownNPC");
        assert!(tile_solid_for(1, false), "stone stays solid");
        let bubble = |w: &mut World, x: i32, y: i32| {
            let i = w.index(x, y);
            w.tiles[i] = tr_core::Tile {
                kind: 379,
                ..Default::default()
            };
            w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        };
        // Roofline (`:5010`): the C# `while (num6 > bestX - 10 && standable)`
        // stops at bestX - 9 on a clean floor -> (56, 74); a Bubble at the
        // home floor cell is not a floor.
        let mut w = ground();
        assert_eq!(roofline_span(&w, 65, 120), (56, 74));
        bubble(&mut w, 65, 120);
        assert_eq!(
            roofline_span(&w, 65, 120),
            (65, 65),
            "Bubble 379 floor is non-solid in the UpdateTime roofline walk"
        );
        // Roofline overhead (`:5010`): a Bubble above the floor does not stop
        // the walk (it is `!tileSolid[379]`).
        let mut w = ground();
        bubble(&mut w, 66, 117);
        assert_eq!(roofline_span(&w, 65, 120), (56, 74));
        // Surface scan (`:5061`, `:5065`) on a clean column: the bubble cell
        // is skipped as floor, the stone below is picked and the bubble in
        // the 3x3 Collision.SolidTiles box is ignored.
        let mut w = World::new("t".into(), 200, 200);
        w.world_surface = 160.0;
        bubble(&mut w, 105, 120);
        let i = w.index(105, 121);
        w.tiles[i] = tr_core::Tile {
            kind: 1,
            ..Default::default()
        };
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        assert!(!collision_solid_tiles(&w, 105, 105, 120, 120, false));
        assert!(collision_solid_tiles(&w, 105, 105, 120, 120, true));
        assert_eq!(
            homeless_surface_scan(&w, 65, 120, &[]),
            (105, 121),
            "the bubble floor is skipped; the scan lands on the stone below"
        );
    }

    /// A03-0049 / `NPC.cs:81731-81741`: `NewNPC` draws `Main.rand.Next(3)`
    /// on For-the-Worthy worlds BEFORE the naming draws (`:81748`) on both
    /// town arrival sites (the edge `NewNPC` `:5093` and `SpawnTownNPC`'s
    /// `:5467`, here through the walker drain's naming seam).
    #[test]
    fn a03_0049_ftw_new_npc_draw_precedes_town_naming() {
        let _guard = crate::lang::test_lock()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        crate::lang::init(tr_core::localization::GameCulture::English);
        // Edge arrival (`SpawnHomelessNPC`, UpdateTime stream).
        let mut h = Harness::new();
        h.world.day_time = true;
        h.world
            .seeds
            .insert(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
        h.statics.homeless_spawn_timeout = 0;
        h.arrival.prioritized = Some(NpcKind::Merchant);
        h.npcs.push(guide(Some((65, 106))));
        h.spawn();
        assert_eq!(h.npcs.len(), 2, "the Merchant arrived on the FTW world");
        let mut twin = UnifiedRandom::new(42);
        let _ = twin.next_max(1); // house pick
        let (min_x, max_x) = roofline_span(&h.world, 65, 106);
        let mut best_x = 65;
        for m in 0..30 {
            let roll = twin.next_range(min_x, max_x + 1);
            if m < 20 {
                if roll < best_x - 1 || roll > best_x + 1 {
                    best_x = roll;
                    break;
                }
            } else if roll != best_x {
                best_x = roll;
                break;
            }
        }
        let _ = twin.next_max(3); // `NPC.cs:81731` getGoodWorld roll
        let names = crate::lang::category_size("MerchantNames") as i32;
        let _ = twin.next_max(names);
        let _ = twin.next_max(names);
        let _ = twin.next_max(6); // chat variant
        assert_eq!(
            h.rng, twin,
            "edge arrival on FTW: pick + roofline + Next(3) + naming + Next(6)"
        );
        // Walker drain (`SpawnTownNPC` on the UpdateWorldGen stream).
        let mut w = ground();
        w.seeds.insert(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
        build_furnished_room(&mut w, 60, 100, 12, 9);
        let mut npcs: Vec<Npc> = Vec::new();
        let mut rooms = TownRooms::new();
        let mut state = ArrivalState::new();
        state.prioritized = Some(NpcKind::Guide);
        state.set_can_spawn(NpcKind::Guide);
        let mut statics = TownSpawnStatics::default();
        let mut chat = crate::chat::ChatMonitor::default();
        let seed = 42;
        let mut rngs = crate::app::NamedRngs::new(seed);
        let shimmered = crate::town::ShimmeredTownNpcs::new();
        let mut naming = TownSpawnNaming {
            rngs: &mut rngs,
            shimmered: &shimmered,
        };
        let drained = drain_town_spawn_requests(
            &[(65, 105)],
            &mut w,
            &mut npcs,
            &mut rooms,
            &mut state,
            &mut statics,
            &[],
            false,
            &mut chat,
            Some(&mut naming),
        );
        assert_eq!(drained.nohobo, 1);
        assert_eq!(drained.arrivals, vec![NpcKind::Guide]);
        let mut twin = UnifiedRandom::new(seed);
        let _ = twin.next_max(3); // `NPC.cs:81731`
        let names = crate::lang::category_size("GuideNames") as i32;
        let _ = twin.next_max(names);
        let _ = twin.next_max(names);
        assert_eq!(
            *rngs.stream(crate::app::RngKey::UpdateWorldGen),
            twin,
            "SpawnTownNPC naming on FTW: Next(3) before the two GuideNames draws"
        );
        assert!(!rngs.is_created(crate::app::RngKey::UpdateTime));
    }

    /// A5-C0968 / `WorldGen.cs:5403` (also `:5070`, `:5141`): the town-NPC
    /// safe-range rect reads the live `NPC.safeRangeX/Y` statics (`spawner::
    /// last_safe_range`), not hardcoded base 62/39 — a Sniper/Binoculars/scope
    /// player widens the veto box.
    #[test]
    fn a5_c0968_safe_range_rect_uses_live_safe_range() {
        // Base pair (62, 39) around tile (65, 106).
        let base = safe_range_rect_for(65, 106, 62, 39);
        assert_eq!(
            base,
            (
                (65 * 16 + 8 - 960 - 62) as f32,
                (106 * 16 + 8 - 600 - 39) as f32,
                (1920 + 62 * 2) as f32,
                (1200 + 39 * 2) as f32,
            )
        );
        // Inflated pair (Sniper alone: 62+40=102, 39+25=64): wider by 40/25
        // per side, left/top shifted and width/height grown by twice that.
        let wide = safe_range_rect_for(65, 106, 102, 64);
        assert_eq!(wide.0, base.0 - 40.0);
        assert_eq!(wide.1, base.1 - 25.0);
        assert_eq!(wide.2, base.2 + 80.0);
        assert_eq!(wide.3, base.3 + 50.0);
        // The live wrapper reads the static pair (`spawner::last_safe_range`).
        let src = include_str!("town_spawn.rs").replace("\r\n", "\n");
        let start = src.find("fn safe_range_rect(").expect("safe_range_rect present");
        let body = &src[start..start + src[start..].find("\n}\n").expect("fn end")];
        assert!(body.contains("crate::spawner::last_safe_range()"));
        assert!(body.contains("safe_range_rect_for(tx, ty,"));
    }
}
