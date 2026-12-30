//! The wiring tick (plan stage A4): the `Wiring.UpdateMech` cooldown queue,
//! the teleport events' entity half (`Wiring.Teleport`, `Wiring.cs:3203-3266`)
//! and — since M7-WIRE-2 — the device effects' app half: the statue spawns,
//! the trap emissions and the device shots.
//!
//! The engine half (`Wiring::update`, the frame decodes, the `CheckMech`
//! gates and the roll order) lives in `tr-core/src/wiring.rs`.

use glam::Vec2;

use crate::app::App;
use crate::npc::Npc;
use crate::npc::NpcKind;
use crate::player::Player;

/// The research/95 §8.1 entity-half stamp: copies the live player/NPC
/// rectangles into the wiring engine right before a trip entry
/// (`hit_switch`/`trip_wire`/plate poke/sensor scan/`update`). The C#
/// `Collision.EmptyTile(ignoreTiles: true)` reads `Main.player`/`Main.npc`
/// at gate time (`Collision.cs:1361-1383`); the flood never moves entities
/// itself (the teleport events drain AFTER the step), so a per-entry
/// snapshot is order-identical. C0622 — the C# player gate is
/// `active && !dead && !ghost` (`:1370`): the local player is filtered by
/// `!dead && !ghost` and the peers by `!dead && !ghost` (`control_flags_b`
/// bit 6, `MessageBuffer.cs:1041`). The local player box is the live
/// `Player.width`/`height` (`Entity.Hitbox`, `Entity.cs:171-176`; resized
/// by mounts/`ResizeHitbox`, `Player.cs:29450-29464`); the peer box is
/// `PlayerNet::hitbox()` (the same live size, mount override included). The
/// NPC box is `Npc::size()` (the live override — King Slime's hp-scaled
/// body, the `Rectangle((int)position.X, …, width, height)` truth);
/// `hp > 0` stands in for `Main.npc[l].active` (`Collision.cs:1377`).
pub(crate) fn stamp_wiring_entity_boxes(app: &mut App) {
    let boxes = collect_entity_boxes(app.player.as_ref(), &app.npcs, &app.remote_players);
    app.wiring.set_entity_boxes(boxes);
    // `BirthdayParty.PartyIsUp` (`GenuineParty || ManualParty`,
    // `BirthdayParty.cs:23-33`) is read LIVE at the `HitWireSingle` statue
    // site (`Wiring.cs:2376-2388`); mirror the app's `WorldEvents` book at the
    // same pre-trip stamp as the entity boxes so a trip that runs before the
    // next `update_wiring` tick (net/save party toggle, genuine-party start)
    // sees the current state.
    app.wiring
        .set_party_state(app.world_events.manual_party, app.world_events.genuine_party);
    stamp_wiring_projectiles(&mut app.wiring, &app.projectiles);
    // The `NPC.MechSpawn` NPC snapshot for the core style-28 cap
    // (`Wiring.cs:2427`): `(x, y, cs_id)` of the active NPCs, stamped at the
    // same entry as the collision boxes so the `SelectRandom` roll draws
    // inline in the flood.
    let npcs: Vec<(f32, f32, u16)> = app
        .npcs
        .iter()
        .filter(|n| n.hp > 0)
        // A05-0073 — `NPC.MechSpawn` scans only `i < Main.maxNPCs`
        // (`NPC.cs:7459`): the snapshot stops at the first 200 live rows.
        .take(crate::npc_ai_style59::MAX_NPCS as usize)
        .map(|n| (n.x, n.y, n.kind.cs_id()))
        .collect();
    app.wiring.set_npc_mech_snapshot(npcs);
}

/// c29497 — the projectile-pool stamp (the C# `HitWireSingle` cases 137/338
/// scan the live `Main.projectile` pool): the active fountain anchors
/// (419-422, `ai[0]/ai[1]`) and the spiky-ball (185) Centers, copied into the
/// wiring engine before a trip entry so the core draws the `-7`/`338` rolls
/// inline at the hit position and evaluates the caps at hit time.
pub(crate) fn stamp_wiring_projectiles(
    wiring: &mut tr_core::wiring::Wiring,
    projectiles: &crate::projectile::ProjectilePool,
) {
    let mut fountains = Vec::new();
    let mut spiky = Vec::new();
    for p in projectiles.slots().iter().filter(|p| p.active) {
        if (419..=422).contains(&p.kind) {
            fountains.push((p.ai[0], p.ai[1]));
        }
        if p.kind == crate::projectile::TRAP_SPIKY_BALL {
            spiky.push(p.center());
        }
    }
    wiring.set_fountain_anchors(fountains);
    wiring.set_spiky_ball_centers(spiky);
}

/// The parts form for sites inside a player borrow (the `p` alias borrows
/// `app.player` only — the wiring/npcs/peers fields stay disjoint).
pub(crate) fn collect_entity_boxes(
    player: Option<&crate::player::Player>,
    npcs: &[Npc],
    peers: &std::collections::HashMap<u32, crate::net::PlayerNet>,
) -> Vec<(f32, f32, f32, f32)> {
    let mut boxes = Vec::new();
    // C0622 — `Collision.cs:1370`: `active && !dead && !ghost`.
    if let Some(p) = player.filter(|p| !p.dead && !p.ghost) {
        boxes.push((p.x, p.y, p.width, p.height));
    }
    // `Main.npc[l].active` (`Collision.cs:1377`): the port's inactive Npc is
    // `hp <= 0` (a dead NPC stays in `app.npcs` until the next npcs_phase
    // retain, while the projectile/item phases can kill it before wiring runs).
    for n in npcs.iter().filter(|n| n.hp > 0) {
        let (w, h) = n.size();
        boxes.push((n.x, n.y, w, h));
    }
    for peer in peers.values() {
        // C0622 — `Collision.cs:1370-1373`: the peer's `dead` flag and ghost
        // bit (`control_flags_b` bit 6), with the live `Player.getRect()`
        // size (`PlayerNet::hitbox`, mount override included).
        if !peer.dead && !peer.control_flags_b.get(6) {
            let (x, y, w, h) = peer.hitbox();
            boxes.push((x as f32, y as f32, w as f32, h as f32));
        }
    }
    boxes
}

/// `PressurePlateHelper.UpdatePlayerPosition`
/// (`GameContent/PressurePlateHelper.cs:51-92`): the **weighted** pressure plates
/// (428) — the ones that stay pressed while the player stands on them.
///
/// The C#'s shape: the old tile list (the tiles the player covered last
/// tick, inset by one pixel) and the new one, the player's box deflated by
/// one pixel and the same box at the last position. A plate is *pressed*
/// when the player's box reaches the plate's lower ten pixels and it was not
/// reached before, and *released* when the player left it — each transition
/// fires the plate's switch (`PokeLocation`, `GameContent/PressurePlateHelper.cs:156-164`).
///
/// The C#'s helper keeps the last position per player; the port takes it as
/// a parameter (the sim captures the player's `prev_x`/`prev_y` before the
/// tick's movement — the same position the C#'s `PlayerLastPosition` holds).
/// `Wiring.IsHopperInRangeOf` (`Wiring.cs:2690-2716`, W4-g15 lane 5): the
/// drop's hitbox inflated by `HopperGrabHitboxSize/2` (192/2 = 96 per axis,
/// `Wiring.cs:75`) scanned for an active wired Hopper (tile 21/467 with
/// `anyWire()`). A banned-in-inventory kind (`ID/ItemID.cs:70`) never counts.
/// The C#'s `FindOwner` (`WorldItem.cs:243`) uses it to drop the reservation
/// when the nearest player's grab rect misses the drop but a hopper covers
/// it — the MP ownership lane's input. The port's SP host owns every drop,
/// so the predicate is the seam the MP `FindOwner` reads when it lands.
pub(crate) fn is_hopper_in_range_of(world: &tr_core::world::World, drop: &crate::item::ItemDrop) -> bool {
    if crate::chest::banned_in_inventory(drop.kind) {
        return false;
    }
    // `hitbox.Inflate(96, 96)` — the box grows 96 per side.
    let left = (drop.pos.x as i32) - 96;
    let top = (drop.pos.y as i32) - 96;
    let right = (drop.pos.x as i32) + crate::item::SIZE as i32 + 96;
    let bottom = (drop.pos.y as i32) + crate::item::SIZE as i32 + 96;
    // `TopLeft().ToTileCoordinates().ClampedInWorld()` — the int >>4 tile
    // coords clamped to the world bounds.
    let x0 = (left >> 4).clamp(0, world.width - 1);
    let y0 = (top >> 4).clamp(0, world.height - 1);
    let x1 = (right >> 4).clamp(0, world.width - 1);
    let y1 = (bottom >> 4).clamp(0, world.height - 1);
    for i in x0..=x1 {
        for j in y0..=y1 {
            if let Some(t) = world.tile(i, j) {
                if t.active() && (t.kind == 21 || t.kind == 467) && world.wires.any_at(i, j) {
                    return true;
                }
            }
        }
    }
    false
}

pub(crate) fn update_pressure_plates(
    wiring: &mut tr_core::wiring::Wiring,
    world: &mut tr_core::world::World,
    player_x: f32,
    player_y: f32,
    last_x: f32,
    last_y: f32,
    width: f32,
    height: f32,
    player: u8,
) {
    // `Collision.GetTilesIn` over the two boxes, each inset by one pixel
    // (`GameContent/PressurePlateHelper.cs:55-56`).
    let old_tiles = tr_core::wind::get_tiles_in(
        world,
        (last_x + 1.0, last_y + 1.0),
        (last_x + width - 1.0, last_y + height - 1.0),
    );
    let new_tiles = tr_core::wind::get_tiles_in(
        world,
        (player_x + 1.0, player_y + 1.0),
        (player_x + width - 1.0, player_y + height - 1.0),
    );
    // The player's box (`Player.Hitbox`, `:57-62`): the C# rectangle truncates
    // the float position to int, then `Inflate(-1,-1)` grows the origin by one.
    let hit = (
        (player_x as i32) as f32 + 1.0,
        (player_y as i32) as f32 + 1.0,
        width - 2.0,
        height - 2.0,
    );
    // `hitbox2` starts from the current `Hitbox` but overwrites X/Y with the
    // int-truncated last position (`:59-62`).
    let old_hit = (
        (last_x as i32) as f32 + 1.0,
        (last_y as i32) as f32 + 1.0,
        width - 2.0,
        height - 2.0,
    );
    // The plate's own rect: the tile's lower ten pixels (`Rectangle(0, 0, 16,
    // 10)`, `y * 16 + 16 - height` at `GameContent/PressurePlateHelper.cs:17`/:69-71).
    let plate_rect = |x: i32, y: i32| (x as f32 * 16.0, y as f32 * 16.0 + 6.0, 16.0, 10.0);
    let intersects = |r: (f32, f32, f32, f32), b: (f32, f32, f32, f32)| -> bool {
        // `Rectangle.Intersects` (XNA): the strict overlap test.
        r.0 < b.0 + b.2 && r.0 + r.2 > b.0 && r.1 < b.1 + b.3 && r.1 + r.3 > b.1
    };
    // The release pass (`:68-81`): the plate the player left.
    for &(px, py) in &old_tiles {
        if !world
            .tile(px, py)
            .is_some_and(|t| t.active() && t.kind == 428)
        {
            continue;
        }
        if !intersects(hit, plate_rect(px, py)) && !new_tiles.contains(&(px, py)) {
            wiring.release_plate_for(world, px, py, player);
        }
    }
    // The press pass (`:82-95`): the plate the player reached.
    for &(px, py) in &new_tiles {
        if !world
            .tile(px, py)
            .is_some_and(|t| t.active() && t.kind == 428)
        {
            continue;
        }
        if intersects(hit, plate_rect(px, py))
            && (!old_tiles.contains(&(px, py)) || !intersects(old_hit, plate_rect(px, py)))
        {
            wiring.press_plate_for(world, px, py, player);
        }
    }
}

/// `PressurePlateHelper.Update` (`Main.cs:17763-17765`): the load-time
/// wake-up (F-14). The C# pokes every `PressurePlatesPressed` entry and clears
/// the dict while `NeedsFirstUpdate` (`GameContent/PressurePlateHelper.cs:19-31`); this
/// runs between `UpdateWorld_SpawnNPCs` (`:17759`) and `UpdateWorld_NPCs`
/// (`:17767`). The pokes queue `HitSwitch` clicks/doors, played on the
/// `UpdatePressurePlates` stream (the C# `SwapRandom` at the call site).
pub(crate) fn update_pressure_plate_wakeup(app: &mut App) {
    // c27097: `PressurePlateHelper.Update` runs under
    // `SwapRandom("UpdatePressurePlates")` (`Main.cs:17763-17765`), so the
    // core's own `Main.rand` draws inside the poked `hit_switch` (lever reframe
    // etc.) join that named stream instead of the private wiring RNG.
    std::mem::swap(
        app.wiring.rand_mut(),
        app.rngs.stream(crate::app::RngKey::UpdatePressurePlates),
    );
    app.wiring.pressure_plate_wakeup(&mut app.world);
    std::mem::swap(
        app.wiring.rand_mut(),
        app.rngs.stream(crate::app::RngKey::UpdatePressurePlates),
    );
    for cue in app.wiring.take_sound_cues() {
        match cue {
            tr_core::wiring::SoundCue::SwitchClick(px, py) => {
                let _ = app.audio.play_switch_click(
                    px as f32,
                    py as f32,
                    app.rngs.stream(crate::app::RngKey::UpdatePressurePlates),
                );
            }
            tr_core::wiring::SoundCue::Door(open, px, py) => {
                let _ = app.audio.play_door_sound(
                    open,
                    px as f32,
                    py as f32,
                    app.rngs.stream(crate::app::RngKey::UpdatePressurePlates),
                );
            }
        }
    }
    // `PokeLocation`'s `SendData(59, -1, -1, null, x, y)`
    // (`GameContent/PressurePlateHelper.cs:162`): host broadcast / client send.
    for (x, y) in app.wiring.take_hit_switch_echoes() {
        app.send_hit_switch(x, y);
    }
}

/// One deferred teleport replay entry (`c2929`). The C# `Wiring.Teleport`
/// walk (`Wiring.cs:3218-3257`) replays **per pad**: inside each pad's
/// iteration the player loop (`:3227-3243`) runs before the NPC loop
/// (`:3245-3256`), so the effect order is pair → pad → player → NPCs. The
/// statue teleports (`Wiring.cs:2512`/`:2540`) ride the same `NPC.Teleport`
/// seam. One insertion-ordered list preserves that sequence across the drain.
enum TeleportReplay {
    Player(crate::main_dust::PlayerTeleportReq),
    /// A05-0088 — a remote peer's pad move (`Wiring.cs:3227-3243`): the host
    /// moves `Main.player[j]` and broadcasts `SendData(65, ..., 0, j, x, y)`.
    Peer { slot: u32, new_x: f32, new_y: f32 },
    Npc(crate::main_dust::NpcTeleportReq),
}

/// One pad pair's entity half (`Wiring.Teleport`, `Wiring.cs:3209-3265`): the
/// pad boxes are the 48×48 rectangles at `(x*16, y*16-48)` (`:3209-3217`) and
/// the C# walks BOTH pads (`for i = 0, 1`), so an entity on either pad is sent
/// to the other. Within each pad the player loop (`:3227-3243`) runs before
/// the NPC pool in index order (`:3245-3256`); the `teleporting` flag set by
/// the first pass keeps the just-arrived entity from being sent back (the
/// port's `player_done`/`npc_done`), and the NPC gates are `lifeMax > 5`,
/// `!boss`, `!noTileCollide` and the `TeleportationImmune` set (`:3247-3250`).
/// Every hit queues its effect replay (Entry at the OLD box, Exit at the NEW,
/// `Entry-at-OLD → move → Exit-at-NEW`); `move_now` (c27092) is the in-flood
/// hook path: the movement core runs HERE, at the C# `Teleport()` point
/// (`:3237`/`:3253`), so `LogicGatePass` and the later mechs of the same
/// `UpdateMech` pass read the moved positions. Returns whether an entity moved
/// (the hook caller re-stamps the entity boxes).
fn queue_pad_pair(
    player: &mut Option<Player>,
    peers: &mut std::collections::HashMap<u32, crate::net::PlayerNet>,
    npcs: &mut [Npc],
    replays: &mut Vec<TeleportReplay>,
    from: (f32, f32),
    to: (f32, f32),
    block_player: bool,
    move_now: bool,
) -> bool {
    let pad = |p: (f32, f32)| ((p.0 * 16.0) as i32, (p.1 * 16.0) as i32 - 48);
    let (ax, ay) = pad(from);
    let (bx, by) = pad(to);
    let mut moved = false;
    let mut player_done = false;
    // A05-0088 — `Wiring.cs:3229-3232`: `Main.player[j].teleporting` stays set
    // across both pad iterations of one `Teleport()` call, so each remote
    // peer can move at most once per pair.
    let mut peer_done: Vec<u32> = Vec::new();
    let mut npc_done: Vec<usize> = Vec::new();
    for (ox, oy, dx, dy) in [
        (ax, ay, (bx - ax) as f32, (by - ay) as f32),
        (bx, by, (ax - bx) as f32, (ay - by) as f32),
    ] {
        // `TeleporterHitboxIntersects` (`Wiring.cs:3268-3276`): the union of
        // the 48×48 box and the entity box fits both spans.
        let hits = |ex: f32, ey: f32, ew: f32, eh: f32| {
            let ux0 = ox.max(ex as i32);
            let uy0 = oy.max(ey as i32);
            let ux1 = (ox + 48).min((ex as f32 + ew) as i32);
            let uy1 = (oy + 48).min((ey as f32 + eh) as i32);
            ux1 >= ux0 && uy1 >= uy0
        };
        // `Wiring.cs:3225`: the one-iteration player-teleport block is read by
        // `Teleport()` BEFORE `LogicGatePass` clears it (`:714-717`); the core
        // snapshots the flag into the event at queue time (the NPC loop below
        // stays ungated per C#).
        if !player_done && !block_player {
            if let Some(p) = player.as_mut() {
                let px = p.x;
                let py = p.y;
                // `TeleporterHitboxIntersects` reads `Main.player[j].Hitbox`
                // (`Wiring.cs:3229`), the live `width`/`height`
                // (`Entity.cs:171-176`), not the default constants.
                let pw = p.width;
                let ph = p.height;
                if !p.dead && hits(px, py, pw, ph) {
                    player_done = true;
                    p.queue_teleport_effect(px + dx, py + dy, 0, 0);
                    if let Some((ox2, oy2, nx, ny, style, e2, ei, mult)) =
                        p.take_teleport_effect()
                    {
                        replays.push(TeleportReplay::Player(
                            crate::main_dust::PlayerTeleportReq {
                                old_x: ox2,
                                old_y: oy2,
                                new_x: nx,
                                new_y: ny,
                                style,
                                extra_info2: e2,
                                extra_info: ei,
                                mult,
                                key: crate::app::RngKey::UpdateWorldGen,
                            },
                        ));
                        if move_now {
                            // `Wiring.cs:3237`: `Main.player[j].Teleport(vector2)`
                            // — the move at the pad's hit point (style 0).
                            p.teleport_move_inline_latch(nx, ny, style);
                            moved = true;
                        }
                    }
                }
            }
        }
        // A05-0088 — `Wiring.cs:3227-3243`: the player loop walks all 255
        // slots, so remote peers under their own slots move too. The host
        // copy moves inline (the hook re-stamps the boxes) and the `65
        // TeleportEntity` kind 0 for the peer's slot drains with the replay.
        // Membership is `active`; `!dead` + `hp > 0` mirror the C# gate and
        // `PlayerNet::hitbox()` the live `Main.player[j].Hitbox`.
        if !block_player {
            let mut slots: Vec<u32> = peers.keys().copied().collect();
            slots.sort_unstable();
            for slot in slots {
                if peer_done.contains(&slot) {
                    continue;
                }
                let Some(peer) = peers.get_mut(&slot) else {
                    continue;
                };
                if peer.dead || peer.hp <= 0 {
                    continue;
                }
                let (hx, hy, hw, hh) = peer.hitbox();
                if hits(hx as f32, hy as f32, hw as f32, hh as f32) {
                    peer_done.push(slot);
                    let (old_x, old_y) = (peer.x, peer.y);
                    let (new_x, new_y) = (old_x + dx, old_y + dy);
                    replays.push(TeleportReplay::Peer { slot, new_x, new_y });
                    if move_now {
                        peer.x = new_x;
                        peer.y = new_y;
                        moved = true;
                    }
                }
            }
        }
        // `Wiring.cs:3245-3256`: the NPC gates — `lifeMax > 5`, `!boss`,
        // `!noTileCollide` and the `TeleportationImmune` set; each hit NPC
        // rides `NPC.Teleport` (`:3253`, the default style 0).
        for idx in 0..npcs.len() {
            if npc_done.contains(&idx) {
                continue;
            }
            let n = &npcs[idx];
            if n.max_hp > 5
                && n.hp > 0
                && !n.kind.is_boss_kind()
                && !n.kind.no_tile_collide()
                && !teleportation_immune(n.kind)
            {
                let (w, h) = n.size();
                if hits(n.x, n.y, w, h) {
                    npc_done.push(idx);
                    let (old_x, old_y) = (n.x, n.y);
                    replays.push(TeleportReplay::Npc(crate::main_dust::NpcTeleportReq {
                        index: idx,
                        old_x,
                        old_y,
                        new_x: old_x + dx,
                        new_y: old_y + dy,
                        style: 0,
                        extra_info: 0,
                        key: crate::app::RngKey::UpdateWorldGen,
                    }));
                    if move_now {
                        let n = &mut npcs[idx];
                        n.x = old_x + dx;
                        n.y = old_y + dy;
                        moved = true;
                    }
                }
            }
        }
    }
    moved
}

/// Fixed 60 Hz wiring stepping: the mech queue's timers/traps plus the
/// teleporter events computed by the last `TripWire` (`Wiring.cs:651-661`).
/// The engine half (`Wiring::update` + the pad pairs) lives in
/// `tr-core/src/wiring.rs`.
pub(crate) fn update_wiring(app: &mut App, dt: f32) {
    // Keep the `Wiring::net_mode` mirror (`Main.netMode`: 0 SP, 1 client,
    // 2 host) live for the `CheckMech`/`TripWire` client gates and the
    // `SetCurrentUser` tick reset.
    app.wiring
        .set_net_mode(crate::bug_net::app_net_mode(app) as i32);
    // The actuation cascade's object drops (`SquareTileFrame(resetFrame:
    // false)` inside `DeActive`/`ReActive`), resolved through
    // `registry::tile_drop` exactly like the break path's object drops.
    let mut actuation_drops = Vec::new();
    // c27867 — the trapdoor close's cut/drip kills' per-cell drops
    // (`KillTile_DropItems`): drained with the actuation drops and resolved
    // through `cell_drops`.
    let mut actuation_cell_kills = Vec::new();
    // The trap emissions (`HitWireSingle`'s case 137) and the device shots
    // (cannons/fireworks/explosives/mine/geyser/toilets) drain into the
    // spawn loop after the step — their caps read the projectile pool.
    let mut trap_requests = Vec::new();
    let mut device_shots = Vec::new();
    // `Animation.NewTemporaryAnimation` requests (349/593/594, `Wiring.cs:1706-
    // 1708`/`:1738-1742`/`:2444`/`:2583`): drained after the step onto the
    // app's shared registry (`App::new_temporary_animation`).
    let mut temporary_animation_requests = Vec::new();
    // The D8-residual device arms (W4-e20): the switch-track flips (314), the
    // hopper pulls (21/467) and the extractinator rolls (219/642).
    let mut switch_track_flips = Vec::new();
    let mut hopper_requests = Vec::new();
    let mut extractinator_requests = Vec::new();
    // THROW_A_PARTY (25) rides after the fixed step: the `98` broadcast needs
    // `&mut App`, which the wiring closure holds across its body.
    // The §8.2 door echoes defer past the step (the send-half needs `&mut App`).
    let mut door_echoes: Vec<(u8, i32, i32, i32)> = Vec::new();
    // The `SendTileSquare(-1, x, y, w, h)` (`UpdateMech` 144/411, PixelBoxPass)
    // and `SendData(59)` (`PokeLocation`) echoes; drained after the step.
    let mut tile_square_echoes: Vec<(i32, i32, i32, i32)> = Vec::new();
    let mut hit_switch_echoes: Vec<(i32, i32)> = Vec::new();
    let mut party_credits = 0;
    // W4-g11 — the pad teleports' effect replays (`Wiring.cs:3154`/`:3170`):
    // the movement cores ran inline (the C# order — the player first, then
    // the NPC pool walk); the Entry/Exit `TeleportEffect` pairs + the grants
    // drain after the step on the `UpdateWorldGen` stream (the same `&mut App`
    // constraint as the party credits). c2929 — one ordered list keeps the
    // C# `Wiring.Teleport` sequence (`Wiring.cs:3218-3257`): per pad, the
    // player(s) hit first, then the NPC pool in index order.
    let mut teleport_replays: Vec<TeleportReplay> = Vec::new();
    let mut wiring_step = std::mem::replace(
        &mut app.wiring_step,
        super::step::FixedStepper::new(1.0 / 60.0, 8),
    );
    wiring_step.tick(dt.min(0.25), |_| {
        // The §8.1 stamp: the timer re-trips inside `update` can shift
        // trapdoors/gates — the entity gate reads the live boxes.
        // The parts form: the whole-`app` helper would capture `*app`
        // against the `wiring_step` borrow.
        let boxes = collect_entity_boxes(app.player.as_ref(), &app.npcs, &app.remote_players);
        app.wiring.set_entity_boxes(boxes);
        let npcs: Vec<(f32, f32, u16)> = app
            .npcs
            .iter()
            .filter(|n| n.hp > 0)
            // A05-0073 — `NPC.MechSpawn` scans only `i < Main.maxNPCs`
            // (`NPC.cs:7459`): the snapshot stops at the first 200 live rows.
            .take(crate::npc_ai_style59::MAX_NPCS as usize)
            .map(|n| (n.x, n.y, n.kind.cs_id()))
            .collect();
        app.wiring.set_npc_mech_snapshot(npcs);
        stamp_wiring_projectiles(&mut app.wiring, &app.projectiles);
        // `BirthdayParty.PartyIsUp` at the `HitWireSingle` site
        // (`Wiring.cs:2376-2388`): the statue style-9 arm reads the live
        // party state — mirror the app's `WorldEvents` book in before the
        // step. The core now flips `party_manual` INLINE at the case-455
        // party centre (`Wiring.cs:2106-2108` → `ToggleManualParty`), so the
        // statue picks 46/540 in hit order inside the wire flood (c29520 —
        // the old pre-step snapshot + post-step re-resolve gap).
        app.wiring
            .set_party_state(app.world_events.manual_party, app.world_events.genuine_party);
        // c27096/c27097/c27100: C# runs `Wiring.UpdateMech` inside
        // `using (Main.SwapRandom("UpdateWorldGen"))` (`Main.cs:18082-18085`),
        // so EVERY `Main.rand` draw in the flood (faulty-lamp share,
        // `Utils.SelectRandom`, trap spreads, cannon/firework variants) reads
        // the single UpdateWorldGen stream. Swap that stream into the core
        // for the update and back out after: the canonical state stays in
        // `app.rngs`, the private `wiring.rand` is only the carrier.
        std::mem::swap(
            app.wiring.rand_mut(),
            app.rngs.stream(crate::app::RngKey::UpdateWorldGen),
        );
        {
            // c27092 — the `Wiring.Teleport()` entity half runs HERE, at the
            // C# point inside the flood (`Wiring.cs:651-661`): the pad walk
            // moves the live player/NPCs and re-stamps the entity boxes before
            // `PixelBoxPass`/`LogicGatePass` (`:664-665`) and the later mechs
            // of this `UpdateMech` pass, so their gates read the moved
            // positions. The Entry/Exit effects + grants still replay after
            // the step (`teleport_replays`).
            let mut hook = |wiring: &mut tr_core::wiring::Wiring,
                            event: ((f32, f32), (f32, f32), bool)| {
                let moved = queue_pad_pair(
                    &mut app.player,
                    &mut app.remote_players,
                    &mut app.npcs,
                    &mut teleport_replays,
                    event.0,
                    event.1,
                    event.2,
                    true,
                );
                if moved {
                    let boxes =
                        collect_entity_boxes(app.player.as_ref(), &app.npcs, &app.remote_players);
                    wiring.set_entity_boxes(boxes);
                }
            };
            app.wiring
                .update_with_teleport_hook(&mut app.world, &mut hook);
        }
        std::mem::swap(
            app.wiring.rand_mut(),
            app.rngs.stream(crate::app::RngKey::UpdateWorldGen),
        );
        // `HitWireSingle`'s case 455 (`Wiring.cs:2106-2108`) runs inline in
        // the wire flood: apply this trip's toggles to the app's `WorldEvents`
        // book and credit the up-state edge (`CheckForAchievement` —
        // THROW_A_PARTY (25) only when the party came up,
        // `BirthdayParty.cs:145-163`, S1-E-18f). The statue requests were
        // already tagged with 46/540 at hit time in the core.
        for _ in 0..app.wiring.take_party_toggles() {
            let was_up = crate::world_events::party_is_up(&app.world_events);
            app.world_events.manual_party = !app.world_events.manual_party;
            if !was_up && crate::world_events::party_is_up(&app.world_events) {
                party_credits += 1;
            }
        }
        // `HitWireSingle`'s statue case (105): the engine parses the style,
        // runs `CheckMech(30/600/300/900)` and emits the spawn request; the app
        // runs the `MechSpawn` caps against its entity lists and constructs the
        // ported kinds (`NPC.MechSpawn`, `NPC.cs:7454`; `Item.MechSpawn`,
        // `Item.cs:41576`).
        for spawn in app.wiring.take_statue_spawns() {
            match spawn {
                tr_core::wiring::StatueSpawn::Npc {
                    x,
                    y,
                    npc_id,
                    cap_ids,
                    cap_x,
                    cap_y,
                } => {
                    // `Wiring.cs:2376-2388`: the core already picked the bunny
                    // statue's 46/540 at the hit inside the flood (`PartyIsUp`
                    // live, `:2304-2307`) — no post-toggle re-resolve here.
                    // `NPC.MechSpawn` (`NPC.cs:7454-7542`): the caps over the
                    // app's npc list — 3 within 200 px, 6 within 600 px, 10
                    // global, grouped by the C#'s type families, measured from
                    // the statue body anchor `(cap_x, cap_y)`. Every id in
                    // `cap_ids` (the spawn id when empty) must pass.
                    let caps: Vec<u16> = cap_ids.iter().map(|&c| c as u16).collect();
                    if !crate::wiring_stub::npc_mech_spawn(
                        app.npcs
                            .iter()
                            .filter(|n| n.hp > 0)
                            // A05-0073 — `NPC.MechSpawn` (`NPC.cs:7459`) scans
                            // only the first `Main.maxNPCs` rows.
                            .take(crate::npc_ai_style59::MAX_NPCS as usize)
                            .map(|n| (n.x, n.y, n.kind.cs_id())),
                        &caps,
                        npc_id as u16,
                        cap_x as f32,
                        cap_y as f32,
                    ) {
                        continue;
                    }
                    if let Some(mut npc) = statue_npc(app, npc_id, x, y) {
                        // `Wiring.cs:2546-2552`: `value = 0`, `npcSlots = 0`,
                        // `SpawnedFromStatue`, `CanBeReplacedByOtherNPCs`.
                        npc.value_override = Some(0.0);
                        npc.npc_slots = 0.0;
                        npc.spawned_from_statue = true;
                        npc.can_be_replaced_by_other_npcs = true;
                        // A05-0073 — `NPC.NewNPC` -> `GetAvailableNPCSlot`
                        // (`NPC.cs:81776-81807`): append below 200 live rows,
                        // else overwrite the first replaceable row, else no
                        // spawn (`:81773`).
                        crate::npc::place_new_npc(&mut app.npcs, npc);
                    }
                }
                tr_core::wiring::StatueSpawn::BlockedPoof {
                    cap_x,
                    cap_y,
                    npc_id,
                    cap_ids,
                } => {
                    // `Wiring.cs:2347-2352` (styles 64/71), `:2403-2405` (style 16)
                    // and `:2471-2473` (style 50): `NPC.MechSpawn(num142, num143,
                    // num145)` passes, the body gate blocks → `Vector2 position =
                    // new Vector2(num142 - 4, num143 - 22) - new Vector2(10f)` →
                    // `Utils.PoofOfSmoke(position)` + `NetMessage.SendData(106,
                    // -1, -1, null, (int)position.X, position.Y)`. The cap ran
                    // BEFORE the body gate in the C# condition, so it gates the
                    // poof too.
                    let caps: Vec<u16> = cap_ids.iter().map(|&c| c as u16).collect();
                    if !crate::wiring_stub::npc_mech_spawn(
                        app.npcs
                            .iter()
                            .filter(|n| n.hp > 0)
                            // A05-0073 — `NPC.MechSpawn` (`NPC.cs:7459`) scans
                            // only the first `Main.maxNPCs` rows.
                            .take(crate::npc_ai_style59::MAX_NPCS as usize)
                            .map(|n| (n.x, n.y, n.kind.cs_id())),
                        &caps,
                        npc_id as u16,
                        cap_x as f32,
                        cap_y as f32,
                    ) {
                        continue;
                    }
                    // `(num142 - 4, num143 - 22) - (10, 10)` = `(cap_x - 14, cap_y - 32)`.
                    let poof_at = Vec2::new((cap_x - 14) as f32, (cap_y - 32) as f32);
                    // `HitWireSingle` runs inside `Wiring.UpdateMech`'s
                    // `Main.SwapRandom("UpdateWorldGen")` (`Main.cs:18082-18085`),
                    // so the host's inline `Utils.PoofOfSmoke` draws ride the
                    // UpdateWorldGen stream (the client replay of the `106`
                    // packet draws at message time on the bare stream).
                    let ctx = app.spawn_ctx();
                    let rng = app.rngs.stream(crate::app::RngKey::UpdateWorldGen);
                    let mut env = crate::npc_spawn_visuals::SpawnVisualsEnv {
                        world: &app.world,
                        dust: &mut app.dust,
                        dust_ctx: &ctx,
                        gore: &mut app.gore,
                        rng,
                        play_sound: &mut |_, _, _, _, _| {},
                    };
                    crate::npc_spawn_visuals::poof_of_smoke(&mut env, poof_at);
                    // `NetMessage.SendData(106, -1, ...)`: the host broadcasts the
                    // same packed `HalfVector2` the message carries (the `int
                    // number` truncates X toward zero).
                    if let crate::app::NetRole::Host(server) = &app.net {
                        server.broadcast(&crate::net::S2c::PoofOfSmoke(crate::net::PoofOfSmoke {
                            packed: crate::net::pack_half_vector2(
                                poof_at.x as i32 as f32,
                                poof_at.y,
                            ),
                        }));
                    }
                }
                tr_core::wiring::StatueSpawn::Item {
                    x,
                    y,
                    item_id,
                    cap_ids,
                    cap_x,
                    cap_y,
                } => {
                    // `Item.MechSpawn` (`Item.cs:41576-41606`): the same caps
                    // over the dropped items, rings 300/800 px, one exact type
                    // per cap id (the seasonal ids ride along — F6), measured
                    // from the statue body anchor `(cap_x, cap_y)`. The caps
                    // read the PRE-remap ids on the ground exactly as the C#
                    // does (`Wiring.cs:2458` checks 58/1734/1867 before the
                    // `NewItem` call).
                    let caps: Vec<u16> = cap_ids.iter().map(|&c| c as u16).collect();
                    if !crate::wiring_stub::item_mech_spawn(
                        app.items.iter().map(|d| (d.pos.x, d.pos.y, d.kind)),
                        &caps,
                        item_id as u16,
                        cap_x as f32,
                        cap_y as f32,
                    ) {
                        continue;
                    }
                    // S1-P-i52 — `Item.NewItem`'s seasonal remap
                    // (`Item.cs:41860-41906`): the heart statue drops the
                    // Candy Apple/Candy Cane under the seasonal flags, the
                    // star statue the Soul Cake/Sugar Plum. The shared
                    // `spawn_item_drop_centre` funnel owns the remap (one
                    // `Next(len)` draw on the wiring stream — `Main.rand` at
                    // the `HitWireSingle` site, the port's wiring-RNG stand-in,
                    // M7-WIRE-1 — BEFORE the `Prefix`/velocity draws; the
                    // resolved `Main.halloween`/`Main.xMas` come from the
                    // world's installed season mirror).
                    let kind = item_id as u16;
                    // `Wiring.cs:2460`: `Item.NewItem(..., num142, num143 - 16,
                    // 0, 0, 58)` — a zero-size rect whose centre is the spawn
                    // point, so the shared centre entry also carries the
                    // `Item.NewItem` velocity draws the old hand-built drop
                    // skipped (F5).
                    crate::world_sim::items::spawn_item_drop_centre(
                        &mut app.items,
                        app.rngs.stream(crate::app::RngKey::UpdateWorldGen),
                        kind,
                        1,
                        Vec2::new(x as f32, y as f32),
                    );
                }
                tr_core::wiring::StatueSpawn::Teleport { x, y, roster } => {
                    // `Wiring.cs:2488-2515`/`:2516-2543`: the collection (first
                    // 50 roster NPCs in index order), one roll from the core
                    // stream when the collection is non-empty, and only the
                    // rolled NPC moves — to `(x - width/2, y - height - 1)` with
                    // the roll's style 14 (`Wiring.cs:2512`/`:2540`). W4-g11
                    // final phase (g61b seam-4 fold, research/116 §5): the
                    // move rides `NPC.Teleport` (`NPC.cs:81035-81058`) through
                    // the SAME replay queue as the pads — style 14 has NO
                    // `TeleportEffect` arm (the switch falls through, zero
                    // dust), but the `teleportTime`/`teleportStyle` grants
                    // latch (`:81052-81053`) for the per-tick fade. The
                    // `SendData(65)` relay is the server arm — dropped.
                    let mut candidates = Vec::new();
                    for (idx, n) in app.npcs.iter().enumerate() {
                        if n.hp > 0 && roster.contains(&n.kind.cs_id()) {
                            candidates.push(idx);
                            if candidates.len() >= 50 {
                                break;
                            }
                        }
                    }
                    if candidates.is_empty() {
                        continue;
                    }
                    // F-12: the statue teleport pick rides `UpdateWorldGen`
                    // (the `Main.SwapRandom("UpdateWorldGen")` writer).
                    let roll = app
                        .rngs
                        .stream(crate::app::RngKey::UpdateWorldGen)
                        .next_max(candidates.len() as i32) as usize;
                    let slot = candidates[roll];
                    let (w, h) = app.npcs[slot].size();
                    // `Wiring.cs:2512`/`:2540`: the statue's `NPC.Teleport`
                    // moves the NPC INLINE during the wire flood with the C#
                    // integer `width / 2` / `height` (before the pad
                    // `Teleport()` walk at `:661` scans the moved box). Style
                    // 14 has no `TeleportEffect` arm — the whole observable is
                    // the move + the `:81052-81053` grants.
                    if let Some(n) = app.npcs.get_mut(slot) {
                        n.x = x as f32 - (w as i32 / 2) as f32;
                        n.y = y as f32 - (h as i32) as f32 - 1.0;
                        n.teleport_time = 1.0;
                        n.teleport_style_id = 14;
                    }
                    // `NPC.Teleport`'s server tail (`NPC.cs:82034-82037`,
                    // style 14 != 4): `SendData(65, -1, -1, null, 1, whoAmI,
                    // newPos.X, newPos.Y, 14)` — host-only inside the helper.
                    // A09-0029.
                    app.send_npc_teleport_65(
                        slot as u16,
                        x as f32 - (w as i32 / 2) as f32,
                        y as f32 - (h as i32) as f32 - 1.0,
                        14,
                    );
                }
                // W4-d3 — the boulder statue's projectile 99 (`Wiring.cs:2002-
                // 2010`): `NewProjectile((num89+1)*16, num90*16+28, 0, 0, 99,
                // 70, 10, myPlayer)`. The core emits the centre point; the
                // pool's `spawn_with_data_owned` takes the top-left, so the 31×31
                // box subtracts its half (`NewProjectile` `Projectile.cs:
                // 10876-10877`). The aiStyle-25 arm owns the roll. The merge
                // keep-one: e21's device-shot seam carried the same −15.5
                // half-box lift but rode `spawn_device_kind`/`spawn_with_data_ai`,
                // whose top-left convention left the anchor latent-buggy (the
                // C# `NewProjectile` centre needs d3's direct arm). Do NOT
                // widen `spawn_device_kind` — the blast/trap families share it.
                // C0620 — the C# owner is `Main.myPlayer` (`Wiring.cs:2083`),
                // the port's `App::local_id` (0 in SP/host, the client's own
                // slot in MP), not the pool's hardcoded 0.
                tr_core::wiring::StatueSpawn::Boulder { x, y } => {
                    app.projectiles.spawn_with_data_owned(
                        crate::projectile::BOULDER,
                        app.local_id as u8,
                        x as f32 - 15.5,
                        y as f32 - 15.5,
                        0.0,
                        0.0,
                        70,
                        10.0,
                        0.0,
                        0.0,
                    );
                }
            }
        }
        // The actuation cascade's object drops (`SquareTileFrame(resetFrame:
        // false)` inside `DeActive`/`ReActive`) are drained after the step —
        // spawning goes through `spawn_item_drop(&mut App)`, and passing the
        // whole `app` into the closure would break its disjoint capture of
        // `app.wiring_step`'s receiver borrow.
        actuation_drops.extend(app.wiring.take_actuation_drops_seq());
        actuation_cell_kills.extend(app.wiring.take_actuation_cell_kills());
        // R-12-5 driver 4 — the `XferWater` post-transfer `SquareTileFrame`
        // wakes (`Wiring.cs:512`/`:516`/`:521`): each touched pump cell's
        // 3×3 reframe re-queues its wet cells through `Liquid.AddWater`
        // (`WorldGen.cs:81344-81346`), so pump-teleported liquid joins the
        // settle lists and flows on the next `UpdateLiquid` pass. The
        // engine queues the positions; the 3×3 walk is `wake_around(r=1)`
        // (its dry/solid/checking guards are `AddWater`'s own). The C#
        // reframe also re-derives neighbour frames — the pump bodies keep
        // their frames (the transfer touches only liquid), so the liquid
        // wake is the whole observable here.
        for (px, py) in app.wiring.take_pump_wakes() {
            // F-12: the pump wake's draws join `UpdateWorldGen`.
            let rng = app.rngs.stream(crate::app::RngKey::UpdateWorldGen);
            app.liquids.wake_around(&mut app.world, rng, px, py, 1);
        }
        // c2930/c29508-c29511 (resolved): the core now pre-rolls the ceiling
        // spiky ball's spread and the fountain's `419 + Next(4)` INLINE at the
        // wire hit (`Wiring.cs:1546`, `:2030-2031`) against the stamped pool
        // (`stamp_wiring_projectiles`) + the flood's pending entries, so the
        // draws join the flood's `Wiring.rand` (= the `UpdateWorldGen` stream)
        // in wire-hit order; the drain below only re-checks the app-side
        // `BunnyCannonCanFire` spawn gate.
        // c27094/c27102: the requests carry the core's emission sequence and
        // are drained in ONE sequence-ordered pass below (the C# runs every
        // device, cap and `Main.rand` draw inline in wire-hit order).
        trap_requests.extend(app.wiring.take_trap_requests_seq());
        // The device shots (cannons, fireworks, explosives/mine/geyser/toilet).
        device_shots.extend(app.wiring.take_device_shots_seq());
        // The temporary-animation registrations (349/593/594).
        temporary_animation_requests.extend(app.wiring.take_temporary_animations());
        // The D8-residual device arms (W4-e20): the switch-track flips (314),
        // the hopper pulls (21/467) and the extractinator rolls (219/642). The
        // engine ran the case-314 CheckMech(5); the hopper/extractinator
        // anchors + CheckMech(60) + chest gates resolve app-side below.
        switch_track_flips.extend(app.wiring.take_switch_track_flips_seq());
        hopper_requests.extend(app.wiring.take_hopper_requests_seq());
        extractinator_requests.extend(app.wiring.take_extractinator_requests_seq());
        // The announcement box's texts (`HitWireSingle`'s case 425 →
        // `Main.NewTextMultiline`, `Wiring.cs:1202-1233`): the C# `Color.Pink`
        // chat line. `AnnouncementBoxRange == -1` announces unconditionally;
        // otherwise only a player within the range of the box's first cell
        // centre (`num7 * 16 + 16, num8 * 16 + 16`) hears it.
        for (bx, by, text) in app.wiring.take_announcement_events() {
            let in_range = app.world.announcement_box_range == -1
                || app.player.as_ref().is_some_and(|p| {
                    let (cx, cy) = p.center();
                    let dx = cx - (bx as f32 * 16.0 + 16.0);
                    let dy = cy - (by as f32 * 16.0 + 16.0);
                    (dx * dx + dy * dy).sqrt() <= app.world.announcement_box_range as f32
                });
            if in_range {
                // `Wiring.cs:1204`/`:1215`: `Main.NewTextMultiline(..., pink, 460)`.
                app.chat.new_text_with_limit(text, [255, 192, 203], 460);
            }
        }
        // `Wiring.Teleport()` per registered pad pair (`Wiring.cs:3203-3266`):
        // every living player/NPC standing in a pad's 48×48 box moves to the
        // other pad. The events still queued here come from trips without the
        // synchronous hook (edit-time `hit_switch`/`trip_wire` entries); the
        // `update` trips were consumed in the hook. Same entity half as the
        // hook (`queue_pad_pair`): the move runs at the C# point and the
        // Entry/Exit effects replay after the step. The `teleporting`
        // re-entry flag and the MP section sync are single-player no-ops.
        for (from, to, block_player) in app.wiring.take_teleport_events() {
            let _ = queue_pad_pair(
                &mut app.player,
                &mut app.remote_players,
                &mut app.npcs,
                &mut teleport_replays,
                from,
                to,
                block_player,
                true,
            );
        }
        // S1-E-21i — the timer expiries' Mech-28 clicks (`UpdateMech`'s
        // case-144 `HitSwitch`, `Wiring.cs:2159`'s port; `WorldGen.cs:72277`
        // calls `Wiring.UpdateMech` from `UpdateWorld`): the wiring tick
        // rides the `UpdateWorldGen` swap (`Main.cs:18082-18085` →
        // `UpdateWorld_WorldGenAndInvasion`), so the pitch draws use that
        // stream — drained at the step tail like the statue spawns.
        // c27093: the switch clicks (`PlaySound(28)`, timer/switch
        // `HitSwitch`) and the door cues (`PlaySound(8/9)`, `HitWireSingle`'s
        // door arms) are played from ONE cue list in the wire flood's hit
        // order (the C# runs both inline inside `HitWireSingle`), on the
        // `UpdateWorldGen` stage stream (`Main.cs:18082-18085`).
        for cue in app.wiring.take_sound_cues() {
            match cue {
                tr_core::wiring::SoundCue::SwitchClick(px, py) => {
                    let _ = app.audio.play_switch_click(
                        px as f32,
                        py as f32,
                        app.rngs.stream(crate::app::RngKey::UpdateWorldGen),
                    );
                }
                tr_core::wiring::SoundCue::Door(open, px, py) => {
                    let _ = app.audio.play_door_sound(
                        open,
                        px as f32,
                        py as f32,
                        app.rngs.stream(crate::app::RngKey::UpdateWorldGen),
                    );
                }
            }
        }
        // The §8.2 echoes (f11 §8.2 drain re-point): the send-half rides
        // `send_door_toggle` — SP's `Off` arm is the C# `SendData` netMode-0
        // return (`NetMessage.cs:341-344`); in MP the echo reaches the wire
        // at the site that produced it. The apply/relay dispatch is g48's
        // `net_apply.rs` (its own lane's union).
        for (n, x, y, d) in app.wiring.take_door_echoes() {
            door_echoes.push((n as u8, x, y, d));
        }
        tile_square_echoes.extend(app.wiring.take_tile_square_echoes());
        hit_switch_echoes.extend(app.wiring.take_hit_switch_echoes());
    });
    // C0624 — `Main.cs:17294-17295` clamps the wiring accumulator after every
    // update; the port's `FixedStepper` caps the kept backlog at `max_steps`
    // steps (`step.rs::cap_backlog`, the same call `world_tick_step` and
    // `app.te_step` make). Without it a sustained frame time above 8/60 s
    // grows `wiring_step`'s residual without bound, so wiring runs a permanent
    // 8-step catch-up every frame and never recovers after FPS normalises.
    wiring_step.cap_backlog();
    app.wiring_step = wiring_step;
    // c29515 — the burnt-out logic gates' smoke poofs (`Wiring.cs:824-826`):
    // `Utils.PoofOfSmoke` at `(lampX, i) * 16 - (10, 10)` on the
    // `UpdateWorldGen` stream (the wiring tick's swap) plus the host `106`
    // broadcast (`SendData(106, -1, -1, null, (int)x, y)`).
    for (px, py) in app.wiring.take_logic_poofs() {
        let poof_ctx = app.spawn_ctx();
        let rng = app.rngs.stream(crate::app::RngKey::UpdateWorldGen);
        {
            let mut env = crate::npc_spawn_visuals::SpawnVisualsEnv {
                world: &app.world,
                dust: &mut app.dust,
                dust_ctx: &poof_ctx,
                gore: &mut app.gore,
                rng,
                play_sound: &mut |_, _, _, _, _| {},
            };
            crate::npc_spawn_visuals::poof_of_smoke(&mut env, Vec2::new(px, py));
        }
        app.send_poof_of_smoke(px, py);
    }
    // `Animation.NewTemporaryAnimation` (`Animation.cs:102-118`): the local
    // queue plus the host-only msg-77 relay; 593/594 carry the site's extra
    // `NetMessage.SendTemporaryAnimation` (`Wiring.cs:1708`/`:1742`, `relay`).
    for req in temporary_animation_requests {
        app.new_temporary_animation(req.animation_type, req.tile_type, req.x, req.y);
        if req.relay {
            app.send_temporary_animation(req.animation_type, req.tile_type, req.x, req.y);
        }
    }
    // W4-g11 — the pad teleports' effect replays in insertion order:
    // c2929 keeps the C# `Wiring.Teleport` sequence (`Wiring.cs:3218-3257`),
    // per pad the player first, then the NPC pool in index order, all on the
    // `UpdateWorldGen` stream. The moves DEFER to the replays (the C# order
    // Entry-at-OLD, move, Exit-at-NEW); nothing between the trip and this
    // drain probes the entity positions.
    for req in teleport_replays {
        match req {
            TeleportReplay::Player(req) => {
                let (nx, ny) = (req.new_x, req.new_y);
                crate::main_dust::player_teleport(app, req);
                // `Wiring.cs:3237-3242`: `Main.player[j].Teleport(vector2);
                // if (Main.netMode == 2) NetMessage.SendData(65, -1, -1, null,
                // 0, j, vector2.X, vector2.Y);` — host-only by the helper's
                // role dispatch (A09-0029).
                app.send_player_teleport_65(nx, ny, 0, 0, None);
            }
            TeleportReplay::Peer { slot, new_x, new_y } => {
                // A05-0088 — `Wiring.cs:3237-3242`: `Main.player[j].Teleport`
                // writes the position, zeroes `netOffset` and latches
                // `teleportTime = 1f`/`teleportStyle = 0`; the server then
                // sends `SendData(65, -1, -1, null, 0, j, vector2.X,
                // vector2.Y)` (host only; `NetMessage.cs:1114-1117` bumps the
                // peer's unacknowledged counter since ignoreClient = -1).
                let now = app.game_update_count;
                if let Some(peer) = app.remote_players.get_mut(&slot) {
                    peer.x = new_x;
                    peer.y = new_y;
                    peer.off_x = 0.0;
                    peer.off_y = 0.0;
                    peer.teleport_time = 1.0;
                    peer.teleport_style_id = 0;
                    peer.teleport_tick = now;
                }
                let out = crate::net::TeleportEntity {
                    entity: slot as i16,
                    x: new_x,
                    y: new_y,
                    style: 0,
                    kind: 0,
                    get_pos_from_player: false,
                    extra_info: None,
                };
                if let crate::app::NetRole::Host(server) = &app.net {
                    server.broadcast(&crate::net::S2c::TeleportEntity(out));
                }
                if matches!(&app.net, crate::app::NetRole::Host(_)) {
                    app.note_teleport_broadcast(&out, None);
                }
            }
            TeleportReplay::Npc(req) => {
                let (idx, nx, ny, st) =
                    (req.index as u16, req.new_x, req.new_y, req.style as u8);
                crate::main_dust::npc_teleport(app, req);
                // `NPC.Teleport`'s server tail (`NPC.cs:82034-82037`): the pad
                // walk passes style 0 (`Wiring.cs:3253`). A09-0029.
                app.send_npc_teleport_65(idx, nx, ny, st);
            }
        }
    }
    for (n, x, y, d) in door_echoes {
        app.send_door_toggle(n, x, y, d);
    }
    for (x, y) in hit_switch_echoes {
        app.send_hit_switch(x, y);
    }
    for (x, y, w, h) in tile_square_echoes {
        app.send_tile_square_echo(x, y, w, h);
    }
    for _ in 0..party_credits {
        let _ = app.notify_progression_net(25);
    }
    // c27094/c27102: every deferred wiring-side effect the core emitted during
    // the `HitWireSingle` flood carries the core's monotonic emission sequence
    // (`Wiring::next_emit_seq`). The C# executes each device, cap and
    // `Main.rand` draw inline in wire-hit order, so the six families drain
    // through ONE sequence-ordered pass instead of the old per-family buckets
    // (actuation drops -> traps -> device shots -> switch flips -> hoppers ->
    // extractinators). The statue spawns still drain in the pre-step closure
    // (q00151's window) - residual recorded in the audit result q00152.
    enum WireDrain {
        Drop(u64, tr_core::edit::ObjectDrop),
        Trap(u64, tr_core::wiring::TrapRequest),
        Device(u64, tr_core::wiring::DeviceShot),
        SwitchFlip(u64, i32, i32),
        Hopper(u64, i32, i32, u16),
        Extractinator(u64, i32, i32, u16),
    }
    impl WireDrain {
        fn seq(&self) -> u64 {
            match self {
                WireDrain::Drop(s, _)
                | WireDrain::Trap(s, _)
                | WireDrain::Device(s, _)
                | WireDrain::SwitchFlip(s, _, _)
                | WireDrain::Hopper(s, _, _, _)
                | WireDrain::Extractinator(s, _, _, _) => *s,
            }
        }
    }
    let mut drains: Vec<WireDrain> = Vec::with_capacity(
        actuation_drops.len()
            + trap_requests.len()
            + device_shots.len()
            + switch_track_flips.len()
            + hopper_requests.len()
            + extractinator_requests.len(),
    );
    drains.extend(
        actuation_drops
            .into_iter()
            .map(|(seq, drop)| WireDrain::Drop(seq, drop)),
    );
    drains.extend(
        trap_requests
            .into_iter()
            .map(|(seq, req)| WireDrain::Trap(seq, req)),
    );
    drains.extend(
        device_shots
            .into_iter()
            .map(|(seq, shot)| WireDrain::Device(seq, shot)),
    );
    drains.extend(
        switch_track_flips
            .into_iter()
            .map(|(seq, i, j)| WireDrain::SwitchFlip(seq, i, j)),
    );
    drains.extend(
        hopper_requests
            .into_iter()
            .map(|(seq, i, j, kind)| WireDrain::Hopper(seq, i, j, kind)),
    );
    drains.extend(
        extractinator_requests
            .into_iter()
            .map(|(seq, i, j, kind)| WireDrain::Extractinator(seq, i, j, kind)),
    );
    // Stable sort: the shared emission sequence IS the C# wire-hit order.
    drains.sort_by_key(|d| d.seq());
    // The actuation drops spawn after the fixed step (see the drain comment
    // above); the trap requests and the device shots spawn right after (their
    // caps read the pool). The trap emissions spawn after the fixed step
    // (`NewProjectile` with the knockback 2f, `Wiring.cs:1990-1992`). The trap
    // darts, the spiky ball 185, the spear 186 (aiStyle 37) and the flame jet
    // 187 (aiStyle 38) spawn through the pool since W4-d4 (the f19 F3 fix +
    // the 38 arm). The jet is stock friendly/hostile FALSE (`Projectile.cs
    // :2741-2751`) — the spawn site flips the pool's friendly-true default
    // off; its damage rides the 188 children. The
    // ceiling −7 arm emits one identical `Spear` request twice: the C#
    // evaluates its cap ONCE before both spawns, so identical requests share
    // one cap decision (and therefore one pool scan).
    let mut decided: Vec<(tr_core::wiring::TrapRequest, f32, f32)> = Vec::new();
    let mut blocked: Vec<tr_core::wiring::TrapRequest> = Vec::new();
    for drain in drains {
        match drain {
            WireDrain::Drop(_, drop) => {
        if let Some(id) = crate::registry::object_drop(drop.tile_kind, drop.style) {
            // The spawn joins the wiring block's own seeded stream (the
            // S1-L-6c contract; the C# truth is `UpdateWorldGen` — ANALYSIS).
            // The position is the C# `Item.NewItem` rect CENTRE (the g78
            // FIX-ONCE, `ObjectDrop::spawn_center_px`).
            // F-12: the actuation drops' `Item.NewItem` draws ride the
            // `UpdateWorldGen` stream (the `Main.cs:18082` swap).
            let rng = app.rngs.stream(crate::app::RngKey::UpdateWorldGen);
            // W4-g78 FIX-ONCE (research/375 §2) × g34 (research/204 §7.4, the
            // batch-H keep-one): the actuation cascade's `Check*` drops spawn
            // at the C# rect CENTRE (the obsolete `Item.NewItem` overload's
            // `X + Width/2`, `Item.cs:49651`). The rect census is g34's
            // superset `spawn_center_px` (32×32 furniture / 16×16 doors +
            // on-table / 48×32 oasis-echo + worm-cages); this uncontested
            // actuation site keeps g78's centre-accurate `spawn_item_drop_centre`
            // drain (the box-centre convention, the exact-centre witness).
            let (cx, cy) = drop.spawn_center_px();
            // `spawn_item_drop_centre` subtracts `SIZE/2` with `x_bias = 0`
            // (`items.rs`), so the 16×16 `WorldItem` box's centre lands on
            // the C# rect centre exactly (`Item.cs:49651`: `X + Width/2`);
            // no +1 px tile-entry fudge applies on this entry.
            crate::world_sim::items::spawn_item_drop_centre(
                &mut app.items,
                rng,
                id,
                1,
                glam::Vec2::new(cx, cy),
            );
        }
            }
            // The trap emissions (`HitWireSingle`'s case 137).
            WireDrain::Trap(_, req) => {
        let allow = match req {
            tr_core::wiring::TrapRequest::Shot { .. } => true,
            tr_core::wiring::TrapRequest::Spear { deferred_roll, .. } => {
                if !deferred_roll {
                    // c29497: the core now runs the proximity cap at wire-hit
                    // time (the stamped pool + this flood's pending balls) and
                    // rolls the spread inline; the request is ready to spawn.
                    true
                } else if blocked.contains(&req) {
                    false
                } else if decided.iter().any(|(r, _, _)| *r == req) {
                    true
                } else {
                    let allow = spear_cap_allows(app, &req);
                    if allow {
                        // `Wiring.cs:1954-1957`: the ceiling arm rolls only
                        // after the proximity cap passes. The roll happens once
                        // for the request pair (F2 shares one roll set).
                        let (vx, vy) = match req {
                            tr_core::wiring::TrapRequest::Spear {
                                deferred_roll: true,
                                ..
                            } => {
                                // c27095/c27096: `Wiring.cs:2030-2031` — both
                                // spread rolls are `Main.rand` draws under
                                // `SwapRandom("UpdateWorldGen")`
                                // (`Main.cs:18082-18085`), not the private
                                // wiring RNG.
                                let rng = app.rngs.stream(crate::app::RngKey::UpdateWorldGen);
                                let sx = (rng.next_max(41) - 20) as f32 * 0.05;
                                let sy = 4.0 + rng.next_max(21) as f32 * 0.05;
                                (sx, sy)
                            }
                            tr_core::wiring::TrapRequest::Spear { vx, vy, .. } => (vx, vy),
                            tr_core::wiring::TrapRequest::Shot { .. } => unreachable!(),
                        };
                        decided.push((req, vx, vy));
                    } else {
                        // `Wiring.cs:1977-1981`: the shared tail spawns once
                        // whenever `num95 != 0`. The `-7` arm sets
                        // `num95 = 185` BEFORE its cap (`:1944`), so a BLOCKED
                        // cap still spawns one degenerate artifact — the
                        // untouched `vector3 = (0,0)`, `speedX = speedY = 0`,
                        // `damage4 = 0` — through that tail. One pair member
                        // reaches this arm (the identical second is
                        // `blocked.contains` above).
                        if matches!(
                            req,
                            tr_core::wiring::TrapRequest::Spear {
                                deferred_roll: true,
                                ..
                            }
                        ) {
                            let _ = spawn_device_kind(
                                app,
                                crate::projectile::TRAP_SPIKY_BALL,
                                0.0,
                                0.0,
                                0.0,
                                0.0,
                                0,
                                2.0,
                                0.0,
                                0.0,
                            );
                        }
                        blocked.push(req);
                    }
                    allow
                }
            }
        };
        if !allow {
            continue;
        }
        match req {
            tr_core::wiring::TrapRequest::Shot {
                x,
                y,
                vx,
                vy,
                kind,
                damage,
            } => {
                let slot = spawn_device_kind(app, kind, x, y, vx, vy, damage, 2.0, 0.0, 0.0);
                // W4-d4 - the flame jet 187 is stock `friendly = false`
                // (`Projectile.cs:2741-2751` sets neither flag); the pool's
                // spawn defaults friendly true, so the site flips it off
                // (the jet damages nothing itself - the 188 children do).
                if kind == crate::projectile::FLAMETHROWER_TRAP {
                    if let Some(s) = slot {
                        app.projectiles.slots_mut()[s].friendly = false;
                    }
                }
            }
            // The `count_kind` is the cap's counting type (F1: 0 on the
            // floor), NOT the spawn kind - every arm of the family fires the
            // spiky ball (185). Deferred requests read their resolved pair.
            tr_core::wiring::TrapRequest::Spear {
                x, y, damage, vx, vy, ..
            } => {
                let (vx, vy) = decided
                    .iter()
                    .find(|(r, _, _)| *r == req)
                    .map_or((vx, vy), |(_, a, b)| (*a, *b));
                let _ = spawn_device_kind(
                    app,
                    crate::projectile::TRAP_SPIKY_BALL,
                    x,
                    y,
                    vx,
                    vy,
                    damage,
                    2.0,
                    0.0,
                    0.0,
                );
            }
        }
            }
            // The device shots spawn after the fixed step (`NewProjectile`,
            // `Wiring.cs:1413` snowball / `WorldGen.cs:62174` rocket / `:1522` cannon /
            // `:1499` mine / `:3113` geyser / `:1504` toilet). The families whose
            // aiStyle is not ported (the rockets 167+/415-418, the fountain 419-422,
            // the cannonball 162, the bunny 281, the snowball 166, the geyser 654, the
            // toilet 733) drop here with the ANALYSIS note; the explosive blast
            // families (108/164/178/601) spawn through the pool.
            WireDrain::Device(_, shot) => {
        // `Wiring.cs:1532-1544`: the fountain's dedupe — an active
        // `aiStyle == 73` projectile with the same `ai[0]/ai[1]` anchor skips
        // the shot; E5-3: the `419 + Next(4)` kind roll runs only AFTER the
        // dedupe passes (`if (!flag5)`), so a live fountain draws nothing.
        let kind = if shot.deferred_roll {
            if fountain_anchored(app, shot.ai0, shot.ai1) {
                continue;
            }
            // c27100/c27101: `Wiring.cs:1546` — `419 + Main.rand.Next(4)`
            // under `SwapRandom("UpdateWorldGen")` (`Main.cs:18082-18085`),
            // not the private wiring RNG.
            app.rngs
                .stream(crate::app::RngKey::UpdateWorldGen)
                .next_max(4) as u16
                + 419
        } else {
            shot.kind
        };
        // `WorldGen.cs:51204-51211`: `BunnyCannonCanFire` refuses only the
        // spawn — the cooldowns were already assigned in the engine.
        if kind == crate::projectile::CANNON_BUNNY && !bunny_cannon_can_fire(app) {
            continue;
        }
        let _ = spawn_device_kind(
            app,
            kind,
            shot.x,
            shot.y,
            shot.vx,
            shot.vy,
            shot.damage,
            shot.knock_back,
            shot.ai0,
            shot.ai1,
        );
            }
            // The switch-track flips (`HitWireSingle` case 314 →
            // `Minecart.FlipSwitchTrack`, `Wiring.cs:1748-1753`/`Minecart.cs:1296-1319`):
            // the engine's CheckMech(5) already gated the request; the flip reads
            // the track-frame table. The C# then sends `NetMessage.SendTileSquare(-1, i, j)`
            // after the type-0 swap with a back (`Minecart.cs:1328`) and the type-2
            // reframe (`:1333`); the host 1×1 echo relays the section range
            // (SP/client no-op in C#, netMode 0).
            WireDrain::SwitchFlip(_, i, j) => {
                if crate::minecart::flip_switch_track(&mut app.world, i, j) {
                    app.send_tile_square_echo(i, j, 1, 1);
                }
            }
            // The hopper pulls (`HitWireSingle` cases 21/467 → `Wiring.Hopper`,
            // `Wiring.cs:2718-2759`) and the extractinator rolls (cases 219/642 →
            // `Wiring.Extractinator`, `:2633-2664`): the anchor, CheckMech(60) and
            // the chest gates resolve here (the chest store + item pool live
            // app-side).
            WireDrain::Hopper(_, i, j, kind) => hopper_pull(app, i, j, kind),
            WireDrain::Extractinator(_, i, j, kind) => extractinator_roll(app, i, j, kind),
        }
    }
    // c27867 — the trapdoor close's cut/drip kills' per-cell
    // `KillTile_DropItems` (`WorldGen.cs:52094-52100`) resolve through
    // `cell_drops` on the same `UpdateWorldGen` stream.
    crate::world_sim::editing::spawn_cell_kills(
        app,
        &actuation_cell_kills,
        Some(crate::app::RngKey::UpdateWorldGen),
    );
    // c29497: the flood-local pending pool entries were counted by later
    // hits of the same flood; the spawned projectiles are now live and join
    // the next entry's stamp.
    app.wiring.clear_pending_pool();
}

/// The C#'s `NPC.NewNPC` (`NPC.cs:81729-81774`): the entity is constructed at
/// the request's anchor as its **bottom-center** (`nPC.Bottom = (X, Y)`), with
/// `SetDefaults` standing in for the port's `Npc::new`. c2931: every C# statue
/// id resolves through the same vanilla-type table the save/net `SetDefaults`
/// seam reads (`kind_from_net_id`, `npc/data.rs` — built from every ported
/// kind's `cs_id` and `WIRE_IDS`), so the whole `Wiring.cs:2227-2430` id set
/// spawns instead of the old 15-id match silently dropping the rest after the
/// core had spent its rolls. An id with no ported kind still drops (the
/// roster gap is the ANALYSIS subset note).
fn statue_npc(app: &mut App, npc_id: i16, x: i32, y: i32) -> Option<Npc> {
    // `NPC.NewNPC` (`NPC.cs:81731-81741`): `if (Main.getGoodWorld &&
    // Main.rand.Next(3) != 0) { if (Type == 46) Type = 614; if (Type == 62)
    // Type = 66; }`. The `&&` short-circuits, so the `UpdateWorldGen` draw
    // (the `Wiring.UpdateMech` swap) happens only on For-the-Worthy worlds.
    let ftw = app
        .world
        .seeds
        .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
    let npc_id = crate::world_sim::projectiles::new_npc_ftw_type(
        ftw,
        app.rngs.stream(crate::app::RngKey::UpdateWorldGen),
        npc_id as u16,
    ) as i16;
    let (kind, _) = crate::npc::kind_from_net_id(npc_id as i32)?;
    let (w, h) = kind.size();
    // `NPC` ctor leaves `direction = 0` and `NewNPC` writes no direction
    // (`NPC.cs:8390-8393`); `NewNPC` stamps `timeLeft = (int)(activeTime *
    // 1.25)` = 937 (`NPC.cs:81751`).
    let mut npc = Npc::new(kind, x as f32 - w * 0.5, y as f32 - h, 0, 0.0);
    npc.stamp_new_npc_window();
    Some(npc)
}

/// The spiky ball's proximity cap (`Wiring.cs:1818-1862`/`:1983-2036`): the
/// 200 base count decrements by the distance rings measured from the
/// request's cap anchor `(i*16+8, j*18+8)` — the 18 is verbatim (F3) —
/// against each matching projectile's **Center** (`Main.projectile[..].Center`,
/// `:1823`/`:1989`), counting the request's `count_kind` projectiles. 0 on
/// the floor (F1: `ProjectileID.None`, which no live slot can hold — the cap
/// is a no-op by construction), 185 on the ceiling.
fn spear_cap_allows(app: &App, req: &tr_core::wiring::TrapRequest) -> bool {
    let (cap_x, cap_y, count_kind) = match *req {
        tr_core::wiring::TrapRequest::Spear {
            cap_x,
            cap_y,
            count_kind,
            ..
        } => (cap_x, cap_y, count_kind),
        tr_core::wiring::TrapRequest::Shot { .. } => return true,
    };
    let mut count = 200;
    for p in app.projectiles.slots().iter().filter(|p| p.active) {
        if p.kind != count_kind {
            continue;
        }
        let (cx, cy) = p.center();
        let dx = cap_x - cx;
        let dy = cap_y - cy;
        let dist = (dx * dx + dy * dy).sqrt();
        count -= if dist < 50.0 {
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
    count > 0
}

/// `ItemID.Sets.ItemsThatShouldNotBeInInventory` (`ID/ItemID.cs:70`) — the
/// hopper's grab gate (`Wiring.cs:2692`/`:2748`). Same set as `chest.rs`'s
/// `BANNED_IN_INVENTORY` (the save-side air rule). The W4-c42 final aliases
/// the core copy (`wiring::ITEMS_THAT_SHOULD_NOT_BE_IN_INVENTORY`, the
/// `is_hopper_in_range_of` port's gate — one copy, research/95 §8.9; the
/// e20 inline list dedupes to the alias at the batch-H merge).
const HOPPER_BANNED: &[u16] = tr_core::wiring::ITEMS_THAT_SHOULD_NOT_BE_IN_INVENTORY;

/// `Utils.CoinsCount` (`Utils.cs:1054-1079`): the copper-equivalent value of
/// the coin slots (71×1, 72×100, 73×10000, 74×1000000). No ignore slots here.
fn coins_count(slots: &[crate::item::ItemSlot]) -> i64 {
    let mut total = 0i64;
    for s in slots {
        total += match s.kind {
            71 => i64::from(s.count),
            72 => i64::from(s.count) * 100,
            73 => i64::from(s.count) * 10_000,
            74 => i64::from(s.count) * 1_000_000,
            _ => 0,
        };
    }
    total
}

/// `Utils.CoinsSplit` (`Utils.cs:1081-1092`): the four-denomination split
/// `[copper, silver, gold, platinum]` of a copper-equivalent count.
fn coins_split(count: i64) -> [i64; 4] {
    let mut out = [0i64; 4];
    let mut acc = 0i64;
    let mut denom = 1_000_000i64;
    for idx in (0..4).rev() {
        out[idx] = (count - acc) / denom;
        acc += out[idx] * denom;
        denom /= 100;
    }
    out
}

/// `Wiring.TryMoveCoinsInChest` (`Wiring.cs:2784-2840`): the hopper's coin arm.
/// The chest's coins plus the drop's value (`value / 5 * stack`) are re-split
/// into denominations and laid into the first air/coin slots (scanned high→low
/// so platinum lands first); a slot shortfall returns false (no mutation). On
/// success every old coin is cleared and the new stacks written, the drop gone.
fn try_move_coins_in_chest(
    drop_kind: u16,
    drop_count: u32,
    // `&mut Vec`, not `&mut [_]`: the write-back grows the slot Vec
    // (`Chest.Resize`, `Chest.cs:118-130`) — a slice has no `resize`
    // (the research/266 compile blocker; the e20 `a2d6cdad0` shape).
    slots: &mut Vec<crate::item::ItemSlot>,
    max_items: usize,
) -> bool {
    if !crate::registry::is_coin(drop_kind) {
        return false;
    }
    let value = i64::from(crate::registry::get(drop_kind).map_or(0, |d| d.value));
    let total = coins_count(&slots[..max_items.min(slots.len())])
        + value / 5 * i64::from(drop_count);
    let split = coins_split(total);
    // `:2797-2815`: reserve one slot per non-zero denomination, high→low,
    // skipping occupied non-coin slots; a shortfall aborts before any write.
    let mut targets = [usize::MAX; 4];
    let mut cursor = 0usize;
    for idx in (0..4).rev() {
        if split[idx] == 0 {
            continue;
        }
        loop {
            if cursor >= max_items {
                return false;
            }
            let air = slots.get(cursor).is_none_or(|s| s.kind == 0 || s.count == 0);
            if air || crate::registry::is_coin(slots.get(cursor).map_or(0, |s| s.kind)) {
                break;
            }
            cursor += 1;
        }
        targets[idx] = cursor;
        cursor += 1;
    }
    // `:2817-2823`: clear every existing coin.
    let take = max_items.min(slots.len());
    for s in slots.iter_mut().take(take) {
        if crate::registry::is_coin(s.kind) {
            *s = crate::item::EMPTY_SLOT;
        }
    }
    // `:2824-2837`: write the new stacks (capped at the denomination maxStack).
    for idx in (0..4).rev() {
        if split[idx] == 0 {
            continue;
        }
        let kind = 71 + idx as u16;
        let max = i64::from(crate::registry::max_stack(kind));
        let stack = split[idx].min(max);
        let t = targets[idx];
        if t >= slots.len() {
            slots.resize(t + 1, crate::item::EMPTY_SLOT);
        }
        slots[t] = crate::item::ItemSlot {
            kind,
            name: crate::registry::name(kind),
            count: stack as u32,
            prefix: 0,
        };
    }
    true
}

/// `Wiring.TryAddingToStack` (`Wiring.cs:2855-2881`): merge the drop into a
/// matching chest stack up to its maxStack. Returns `num > 0` — true on ANY
/// merge (the C# `:2880`), even a partial one: the drop keeps its remainder
/// and `TryToPutItemInChest` returns true (the hopper then marks the drop
/// placed; the C# `worldItem.stack` carries the leftover, but the hopper's
/// `SyncItem`/visualize run regardless — the port consumes the whole drop on
/// a successful place, the single-player fold). The `chestItem.type == 0`
/// clone arm (`:2873-2879`) is unreachable here (a type-0 slot fails
/// `CanStack` first), so it is not ported.
fn try_adding_to_stack(
    drop_kind: u16,
    drop_prefix: u16,
    drop_count: &mut u32,
    slot: &mut crate::item::ItemSlot,
) -> bool {
    let max = crate::registry::max_stack(slot.kind);
    if slot.count >= max || slot.kind != drop_kind || slot.prefix != drop_prefix {
        return false;
    }
    let room = max - slot.count;
    let take = (*drop_count).min(room);
    if take == 0 {
        return false;
    }
    *drop_count -= take;
    slot.count += take;
    true
}

/// `Wiring.TryToPutItemInChest` (`Wiring.cs:2761-2782`): coins ride the coin
/// arm; otherwise the first stack merge, then the first empty slot. Returns
/// `(placed, remaining, via_empty_slot)` — `placed` is the C# bool (any merge
/// or empty-slot fill), `remaining` is the drop's leftover stack (the C#
/// `worldItem.stack` after the partial merge; 0 when fully consumed /
/// `TurnToAir`), `via_empty_slot` marks the `TryAddingToEmptySlot` arm so the
/// caller runs its `PlaySound(7)` (`:2848`) on the wiring stream.
fn try_put_item_in_chest(
    drop: &crate::item::ItemDrop,
    // `&mut Vec` for the same `Chest.Resize` growth (research/266).
    slots: &mut Vec<crate::item::ItemSlot>,
    max_items: usize,
) -> (bool, u32, bool) {
    if crate::registry::is_coin(drop.kind) {
        let placed = try_move_coins_in_chest(drop.kind, drop.count, slots, max_items);
        // `TryMoveCoinsInChest` always `TurnToAir`s the drop on success
        // (`Wiring.cs:2838`); a failure leaves it untouched. No cue on this
        // arm — only `TryAddingToEmptySlot` plays (`:2848`).
        return (placed, if placed { 0 } else { drop.count }, false);
    }
    let mut left = drop.count;
    // `:2767-2773`: the stack-merge pass over the chest's slots. A partial
    // merge returns true with a remainder (the C# `num > 0`, `:2880`).
    let take = max_items.min(slots.len());
    for slot in slots.iter_mut().take(take) {
        if try_adding_to_stack(drop.kind, drop.prefix, &mut left, slot) {
            return (true, left, false);
        }
    }
    // `:2774-2780`: the first empty slot takes the whole (remaining) drop —
    // `TryAddingToEmptySlot` (`:2842-2853`): clone + `newAndShiny = false`
    // fold + `PlaySound(7)` (the caller's cue, see the hopper).
    for idx in 0..max_items {
        let air = slots.get(idx).is_none_or(|s| s.kind == 0 || s.count == 0);
        if air {
            if idx >= slots.len() {
                slots.resize(idx + 1, crate::item::EMPTY_SLOT);
            }
            slots[idx] = crate::item::ItemSlot {
                kind: drop.kind,
                name: crate::registry::name(drop.kind),
                count: left,
                prefix: drop.prefix,
            };
            return (true, 0, true);
        }
    }
    (false, drop.count, false)
}

/// `Wiring.Hopper` (`Wiring.cs:2718-2759`, `HitWireSingle` cases 21/467): the
/// 2×2 anchor from the negative frame offsets, `CheckMech(60)`, the locked /
/// in-use gates, then every ground item inside the 192×192 grab box centred on
/// the chest is pulled into the chest (`TryToPutItemInChest`); a successful
/// pull sorts the chest (`ItemSorting.SortInventory`, withSync/withFeedback
/// false). The C#'s `VisualizeChestTransfer` → `Spawn_ItemTransfer` visuals
/// are unported, but its `Main.rand` draws (`ParticleOrchestrator.cs:2695-2697`)
/// and the `AskForChestToEatItem` timer (`Chest.cs:3571-3580`) are kept.
fn hopper_pull(app: &mut App, i: i32, j: i32, kind: u16) {
    let Some(tile) = app.world.tile(i, j).copied() else {
        return;
    };
    if tile.kind != kind {
        return;
    }
    // `:2723-2730`: the anchor — `frameX % 36 != 0` steps left, `frameY % 36
    // != 0` steps up.
    let mut ax = i;
    let mut ay = j;
    if tile.frame_x % 36 != 0 {
        ax -= 1;
    }
    if tile.frame_y % 36 != 0 {
        ay -= 1;
    }
    // `:2731-2739`: CheckMech(60), the locked tile, the chest's existence and
    // the in-use gate.
    if !app.wiring.check_mech(ax, ay, 60) || crate::chest::is_locked(&app.world, ax, ay) {
        return;
    }
    let open = app.open_chest_indices();
    let Some(idx) = crate::chest::find_chest(&app.world_chests, ax, ay) else {
        return;
    };
    if crate::chest::using_chest_any(&app.world_chests, idx, &open) {
        return;
    }
    // `:2741`: the 192×192 grab box centred on `(ax*16+16, ay*16+16)`
    // (`HopperGrabHitboxSize`, `Wiring.cs:75`; `Utils.CenteredRectangle`
    // floors the top-left, `Utils.cs:961-964`).
    let cx = ax as f32 * 16.0 + 16.0;
    let cy = ay as f32 * 16.0 + 16.0;
    let (gx, gy) = ((cx - 96.0) as i32 as f32, (cy - 96.0) as i32 as f32);
    let max_items = app.world_chests[idx].max_items;
    let mut pulled = false;
    // `:2744-2754`: the 400-slot item scan — active, local-reserved, not banned,
    // box-intersecting, and placeable. The port's single player folds the
    // `playerIndexTheItemIsReservedFor == Main.myPlayer` gate to "all drops".
    for drop in app.items.iter_mut() {
        if drop.count == 0 || HOPPER_BANNED.contains(&drop.kind) {
            continue;
        }
        // `worldItem.Hitbox.Intersects(value)` — the strict-`<` rectangle test
        // (edge-touching does not intersect, `Rectangle.Intersects`).
        if !crate::item::rects_intersect(drop.pos.x, drop.pos.y, crate::item::SIZE, crate::item::SIZE, gx, gy, 192.0, 192.0) {
            continue;
        }
        // The chest's slot Vec directly (the empty-slot / coin arms grow it —
        // `Chest.Resize`, `Chest.cs:118-130`); `chest_slots_mut` erases to a
        // slice, which cannot resize (research/266, the e20 `a2d6cdad0`
        // routing). `find_chest` above returned this live index.
        let slots = &mut app.world_chests[idx].slots;
        let (placed, remaining, via_empty_slot) = try_put_item_in_chest(drop, slots, max_items);
        if placed {
            // `:2848` — `TryAddingToEmptySlot`'s `SoundEngine.PlaySound(7)`:
            // the case-7 pitch draw (`Next(-10, 11) * 0.01`,
            // `LegacySoundPlayer.cs:725`) rides the wiring stream (the
            // `HitWireSingle` site's `Main.rand`, the S1-L-6c contract) —
            // played only on the empty-slot fill, never on a stack merge or
            // the coin arm (W4-f11 fidelity port, research-71 §3b.1).
            if via_empty_slot {
                app.audio.play_pickup_sound(
                    false,
                    app.rngs.stream(crate::app::RngKey::UpdateWorldGen),
                );
            }
            // `:2752` — `Chest.VisualizeChestTransfer` →
            // `ParticleOrchestrator.Spawn_ItemTransfer` (`:2695-2697`): the
            // particle system is unported, but C# still draws on `Main.rand`
            // here — `Next(60, 80)`, then `NextVector2Square(-1, 1)` (two
            // `NextDouble`s) on the UpdateWorldGen stream — and the
            // `Next(60, 80)` value feeds `Chest.AskForChestToEatItem`
            // (`Chest.cs:3571-3580`, duration `num + 10`). Consume the same
            // draws and set the timer so the RNG stream stays aligned.
            let num = app
                .rngs
                .stream(crate::app::RngKey::UpdateWorldGen)
                .next_range(60, 80);
            let eat = num + 10;
            if eat > app.world_chests[idx].eating_animation_time {
                app.world_chests[idx].eating_animation_time = eat;
            }
            let _ = crate::orchestrator_dust::next_vector2_square(
                app.rngs.stream(crate::app::RngKey::UpdateWorldGen),
                -1.0,
                1.0,
            );
            // `:2866-2871`: the drop's stack carries the leftover (a partial
            // merge); `TurnToAir` only when it emptied. `SyncItem` is a net
            // effect (no port).
            drop.count = remaining;
            if remaining == 0 {
                drop.kind = 0;
            }
            pulled = true;
        }
    }
    // `:2755-2758`: a successful pull sorts the chest (no sync, no feedback).
    if pulled {
        let mult = app.player.as_ref().map_or([1.0; 4], |p| {
            [p.melee_damage, p.ranged_damage, p.magic_damage, p.minion_damage]
        });
        if let Some(slots) = crate::chest::chest_slots_mut(&mut app.world_chests, idx) {
            crate::item_sorting::sort(slots, &[], false, mult);
        }
    }
}

/// `Wiring.TryFindChestForExtractinator` (`Wiring.cs:2666-2688`): the first
/// unlocked chest in the 8×8 region around the 3×3 anchor (`lookupX-2 ..
/// lookupX+5`, `lookupY-2 .. lookupY+5`), scanned row-major.
fn find_chest_for_extractinator(app: &App, ax: i32, ay: i32) -> Option<usize> {
    for x in ax - 2..=ax + 5 {
        for y in ay - 2..=ay + 5 {
            if crate::chest::is_locked(&app.world, x, y) {
                continue;
            }
            if let Some(idx) = crate::chest::find_chest(&app.world_chests, x, y) {
                return Some(idx);
            }
        }
    }
    None
}

/// `Wiring.Extractinator` (`Wiring.cs:2633-2664`, `HitWireSingle` cases
/// 219/642): the 3×3 anchor from `frameX/Y % 54 / 18`, `CheckMech(60)`, the
/// nearby-chest search and the in-use gate, then the LAST non-air chest slot
/// rolls through `ExtractinatorHelper.RollExtractinatorDrop`; a positive output
/// consumes one input and spawns the drop at the anchor (`Item.NewItem`,
/// 32×32 box). The roll + drop draw ride the wiring stream (the `HitWireSingle`
/// `Main.rand` site, the S1-L-6c contract).
fn extractinator_roll(app: &mut App, i: i32, j: i32, kind: u16) {
    let Some(tile) = app.world.tile(i, j).copied() else {
        return;
    };
    if tile.kind != kind {
        return;
    }
    // `:2559-2560`: the 3×3 anchor.
    let ax = i - i32::from(tile.frame_x % 54 / 18);
    let ay = j - i32::from(tile.frame_y % 54 / 18);
    // `:2561-2564`: CheckMech(60), the chest search, the in-use gate.
    if !app.wiring.check_mech(ax, ay, 60) {
        return;
    }
    let open = app.open_chest_indices();
    let Some(idx) = find_chest_for_extractinator(app, ax, ay) else {
        return;
    };
    if crate::chest::using_chest_any(&app.world_chests, idx, &open) {
        return;
    }
    // `:2567-2583`: the last non-air slot rolls; a positive output consumes one
    // input and spawns the drop, then breaks (one extraction per wire hit).
    let max_items = app.world_chests[idx].max_items;
    let slots = crate::chest::chest_slots_mut(&mut app.world_chests, idx)
        .expect("the chest exists");
    for slot_idx in (0..max_items.min(slots.len())).rev() {
        let (in_kind, in_count) = (slots[slot_idx].kind, slots[slot_idx].count);
        if in_kind == 0 || in_count == 0 {
            continue;
        }
        let mode = tr_core::extract::extractinator_mode(in_kind);
        let (item_type, stack) = tr_core::extract::roll_extractinator_drop(
            mode,
            kind,
            app.world.hard_mode,
            app.rngs.stream(crate::app::RngKey::UpdateWorldGen),
        );
        if item_type > 0 {
            // `:2575-2578`: `--item2.stack <= 0` → TurnToAir.
            if in_count <= 1 {
                slots[slot_idx] = crate::item::EMPTY_SLOT;
            } else {
                slots[slot_idx].count = in_count - 1;
            }
            // `:2579`: `Item.NewItem(source, num*16, num2*16, 32, 32, ...)` —
            // the centre is `(ax*16+16, ay*16+16)`.
            crate::world_sim::items::spawn_item_drop_centre(
                &mut app.items,
                app.rngs.stream(crate::app::RngKey::UpdateWorldGen),
                item_type as u16,
                stack.max(1) as u32,
                Vec2::new(ax as f32 * 16.0 + 16.0, ay as f32 * 16.0 + 16.0),
            );
            break;
        }
    }
}

/// `WorldGen.BunnyCannonCanFire` (`WorldGen.cs:51229-51270`): at least one free
/// NPC slot (of the first 100) survives the live type-281 projectiles and the
/// live type-614 bunnies, and neither family reaches 4. A05-0090: the port's
/// npc list can still hold dead rows (`hp <= 0`) until the next retain (see
/// `collect_entity_boxes`); the C# `!nPC.active` test counts those rows as
/// FREE slots and never as type-614 bunnies (`WorldGen.cs:51239-51250`).
fn bunny_cannon_can_fire(app: &App) -> bool {
    let mut free = 100i32;
    let mut bunnies = 0;
    // `WorldGen.cs:51236-51251`: only the first 100 slots are scanned; inactive
    // (dead) rows count as free, live type-614 NPCs (the For-the-Worthy bunny
    // remap) count toward the 4 cap before the projectile scan.
    for n in app.npcs.iter().take(100) {
        if n.hp <= 0 {
            continue; // `!nPC.active` -> `num2++`, not a type-614 bunny
        }
        free -= 1;
        if n.kind == NpcKind::ExplosiveBunny {
            bunnies += 1;
            if bunnies >= 4 {
                return false;
            }
        }
    }
    for p in app.projectiles.slots().iter().filter(|p| p.active) {
        if p.kind == crate::projectile::CANNON_BUNNY {
            bunnies += 1;
            if bunnies >= 4 {
                return false;
            }
            free -= 1;
            if free <= 0 {
                return false;
            }
        }
    }
    free >= 1
}

/// The fountain's dedupe (`Wiring.cs:1531-1538`): an active projectile of the
/// fountain family anchored at `(ai0, ai1)` blocks a new one.
fn fountain_anchored(app: &App, ai0: f32, ai1: f32) -> bool {
    app.projectiles
        .slots()
        .iter()
        .filter(|p| p.active)
        .any(|p| (419..=422).contains(&p.kind) && p.ai[0] == ai0 && p.ai[1] == ai1)
}

/// `NPCID.Sets.TeleportationImmune` (`ID/NPCID.cs:4775`): the Old One's Army
/// band, net ids 548-549 and 551-578 (550 is not in the set).
fn teleportation_immune(kind: NpcKind) -> bool {
    matches!(kind.net_id(), 548..=549 | 551..=578)
}

/// The shared spawn: the port's pool when the family has `ProjData`, a silent
/// drop otherwise (the ANALYSIS note lists the missing aiStyle families).
/// Returns the spawned slot so the caller can apply the C# `SetDefaults`
/// flags the pool's spawn defaults overwrite (the flame jet's
/// friendly-false flip — the W4-d4 drain lift, keep-one union).
fn spawn_device_kind(
    app: &mut App,
    kind: u16,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    damage: i32,
    knock_back: f32,
    ai0: f32,
    ai1: f32,
) -> Option<usize> {
    let Some(data) = crate::projectile::proj_data(kind) else {
        // The family's aiStyle is not ported (the ANALYSIS census).
        return None;
    };
    // `Projectile.NewProjectile` positions the projectile CENTRED on the
    // passed point (`Projectile.cs:10876-10877`: `position.X = X - width *
    // 0.5f`), and every wiring caller (`Wiring.cs:1979/2038/3080/3115`,
    // `ShootFromCannon` `:50699`) passes that centre. The pool's `pos` is the
    // top-left, so subtract the half-box once at this seam — the boulder arm
    // already does its own -15.5 and does not come through here.
    let x = x - data.w * 0.5;
    let y = y - data.h * 0.5;
    // C0620 — every wiring device spawn passes `owner = Main.myPlayer`:
    // `Wiring.cs:1416` (snowball cannon), `:1505` (toilet), `:1547`
    // (firework fountain), `:2035`/`:2053` (trap emissions), `:2083` (boulder
    // statue, its direct statue arm above), `:2112` (explosive), `:3163` (mine),
    // `:3198` (geyser), and the wire cannon's `fromWire` replay
    // (`WorldGen.cs:51220-51225`). The port mirrors `Main.myPlayer` as
    // `App::local_id` (0 in SP/host, the client's own slot in MP).
    let owner = app.local_id as u8;
    let slot = app
        .projectiles
        .spawn_with_data_ai_owned(kind, owner, x, y, vx, vy, damage, knock_back, ai0, ai1);
    // c2936 — `Projectile.cs:7066-7079` (type 654, Geyser Trap): `friendly =
    // true; hostile = true;` (`:7075-7076`), alongside `trap = true` and
    // `penetrate = -1` (`:7077-7078`). The spawn seam already yields that pair
    // from `spawn_with_data_ai_owned` (the `set_defaults_friendly` row plus
    // `set_defaults_hostile`, which lists 654), so the explicit write here is a
    // defensive mirror of `SetDefaults`.
    if kind == crate::projectile::GEYSER_TRAP {
        if let Some(s) = slot {
            let p = &mut app.projectiles.slots_mut()[s];
            p.friendly = true;
            p.hostile = true;
        }
    }
    slot
}

/// `Player.CanDoWireStuffHere` (`Player.cs:47414-47437`), the world-resolved
/// form the mass-wire core predicate takes - the same gate as
/// `world_sim/editing/wiring.rs::can_do_wire_stuff_here` (the wall-350
/// refusal, the dual-dungeons temple-style gate plus the wall-87 temple gate
/// while the Golem lives).
fn can_do_wire_stuff_here_world(world: &tr_core::world::World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    if t.wall == 350 {
        return false;
    }
    if !world.downed_golem {
        if world
            .micro_seeds
            .contains(tr_core::seeds::MicroSeedFlags::DUAL_DUNGEONS)
            && (y as f64) > world.world_surface
            && tr_core::worldgen::dungeon_styles::wall_is_temple_style(t.wall)
        {
            return false;
        }
        if t.wall == 87 {
            return false;
        }
    }
    true
}

/// `Player.ConsumeItem(type)` (`Player.cs:9338-9377`, forward order, no void
/// bag): one item off the FIRST matching carry cell; a drained cell turns
/// to air (`SetDefaults(0)`). The C# scans `inventory[0..58]` (the 50 carry
/// slots + the 4 coin + 4 ammo slots ride indices 50-57); the port keeps
/// them split (`App.inventory` / `App.equip.coins` / `App.equip.ammo`), so
/// the scan chains them in the C#'s index order.
fn consume_one(
    inventory: &mut [crate::item::ItemSlot],
    equip: &mut crate::inv::EquipSlots,
    kind: u16,
) -> bool {
    let cells = inventory
        .iter_mut()
        .chain(equip.coins.iter_mut())
        .chain(equip.ammo.iter_mut());
    for slot in cells {
        if slot.count > 0 && slot.kind == kind {
            slot.count -= 1;
            if slot.count == 0 {
                *slot = crate::item::EMPTY_SLOT;
            }
            return true;
        }
    }
    false
}

/// `Wiring.MassWireOperation` (`Wiring.cs:419-453`), the app half of the
/// W4-f11 residual (4) (fold-133; the module home is this file on the union
/// tree — f11's `wiring_devices.rs` never existed here, research/95 §10
/// item 4): the 58-slot stock census (530 wire / 849 actuator), the core's
/// L-shaped rectangle walk (`mass_wire_operation_inner`), then the bill.
/// `Main.netMode == 2` sends the two msg-110 bills (`:441-442`) — the port
/// is single-player, so the `ConsumeItem` loops (`:445-452`) run directly
/// (the i51 netMode-0 fold). The cut half's cached `Kill*` drops
/// (`Item.DropCache`, `:3325-3326`) spawn at `master.Center` with zero
/// spread on the caller's stage stream — the use path rides
/// `UpdatePlayers` (the `world_sim/editing/wiring.rs` cutter precedent).
/// `drop_rng` is the f11 §8.4(a) stream param (batch-H): the 3625 use arm
/// passes `UpdatePlayers` (behaviour frozen); the Grand Design's kite
/// Kill-hook drain passes `UpdateProjectiles` (the Kill's stage,
/// `Main.cs:17775`) — that drain lands at the d13/g81 pool-seam union.
pub(crate) fn mass_wire_operation(
    app: &mut App,
    ps: (i32, i32),
    pe: (i32, i32),
    mode: u8,
    drop_rng: crate::app::RngKey,
    dir: bool,
) {
    // `:423-433` — the stock census over the 58 carry slots.
    let mut wire_count: i32 = 0;
    let mut actuator_count: i32 = 0;
    for slot in app
        .inventory
        .iter()
        .chain(app.equip.coins.iter())
        .chain(app.equip.ammo.iter())
    {
        if slot.kind == 530 {
            wire_count += slot.count as i32;
        }
        if slot.kind == 849 {
            actuator_count += slot.count as i32;
        }
    }
    let (num, num2) = (wire_count, actuator_count);
    // `:436` — `master.Center` is the drop point, `master.direction == 1`
    // the walk direction. c2932 — `Item.DropCache` feeds the obsolete rect
    // overload `NewItem(reason, (int)pos.X, (int)pos.Y, (int)spread.X,
    // (int)spread.Y, t, num2)` (`Item.cs:467`, `:41841-41843`), so the
    // spawn centre is the INT-truncated player centre (`(int)pos.X/Y`), not
    // the fractional `Vector2` (`master.Center` keeps the f32 pair only
    // until that cast).
    let drop_point = app.player.as_ref().map_or((0.0, 0.0), |p| {
        let (cx, cy) = p.center();
        ((cx as i32) as f32, (cy as i32) as f32)
    });
    // `master.direction == 1` — supplied by the caller (the Wire Kite drain
    // passes the pre-`ChangeDir` facing snapshot, `Wiring.cs:436`).
    let mut cut_cache = (0i32, 0i32);
    // c25073/c25074 — the C# `MassWireOperationStep` (`Wiring.cs:3436-3504`)
    // calls `WorldGen.Place*`/`Kill*`, each of which plays
    // `SoundEngine.PlaySound(0, i*16, j*16)` and — Kill* only — spawns five
    // type-50 dusts (`WorldGen.cs:58604-58624`/`58704-58724`). Both ride
    // `Main.rand` under the caller's swap (the stage stream `drop_rng`).
    // Collect the per-channel edits in walk order and replay that feedback
    // before the `Item.DropCache` spawn below.
    let mut edits: Vec<(u8, i32, i32)> = Vec::new();
    tr_core::wiring::mass_wire_operation_inner_emit(
        &mut app.world,
        ps,
        pe,
        dir,
        mode,
        &mut wire_count,
        &mut actuator_count,
        &can_do_wire_stuff_here_world,
        &mut cut_cache,
        &mut |kind: u8, x: i32, y: i32| edits.push((kind, x, y)),
    );
    for (kind, x, y) in edits {
        // A05-0064 / `Wiring.cs:3437-3500`: every successful step calls
        // `NetMessage.SendData(17, -1, -1, null, b14, pt.X, pt.Y)`. On the
        // host (`netMode == 2`) that reaches every client; the off arm is
        // single-player (SendData no-op) and a client never reaches this
        // local apply from the 3625 arm (it sent `109` and returned).
        if let crate::app::NetRole::Host(server) = &app.net {
            server.broadcast(&crate::net::S2c::TileEdit(crate::net::TileEdit {
                kind,
                x: x as i16,
                y: y as i16,
                value: 0,
                style: 0,
            }));
        }
        // `PlaySound(0)` inside every Place*/Kill* (`Wiring.cs:3437-3500`;
        // place 5/12/10/16/8, cut 6/13/11/17/9).
        let _ = app.audio.play_place_sound(
            (0, 1),
            x as f32 * tr_core::TILE_PX,
            y as f32 * tr_core::TILE_PX,
            app.rngs.stream(drop_rng),
        );
        if matches!(kind, 6 | 9 | 11 | 13 | 17) {
            let ctx = app.spawn_ctx();
            let rng = app.rngs.stream(drop_rng);
            if kind == 9 {
                tr_core::worldgen_dust::kill_actuator_dust(
                    x, y, rng, &mut app.dust, &ctx, &app.world,
                );
            } else {
                tr_core::worldgen_dust::kill_wire_dust(
                    x, y, rng, &mut app.dust, &ctx, &app.world,
                );
            }
        }
    }
    // `:437-452` — the bill: `num - wireCount` wires, `num2 - actuatorCount`
    // actuators, each a `ConsumeItem` call (a no-op when the stock ran dry).
    for _ in 0..(num - wire_count) {
        consume_one(&mut app.inventory, &mut app.equip, 530);
    }
    for _ in 0..(num2 - actuator_count) {
        consume_one(&mut app.inventory, &mut app.equip, 849);
    }
    // `Item.DropCache(reason, dropPoint, Vector2.Zero, 530/849)`
    // (`Wiring.cs:3407-3409` → `Item.cs:450-469`): the cached kills drop in
    // `maxStack` chunks; the spawn centre is the truncated `drop_point`
    // above (`NewItem`'s `X + 0/2, Y + 0/2`, `Item.cs:41843`). The port's
    // `spawn_item_drop_centre` carries the `Item.NewItem` velocity rolls
    // (the zero-spread C# call still draws them) on the caller's `drop_rng`
    // stage stream (f11 §8.4(a)).
    for (kind, total) in [(530u16, cut_cache.0), (849u16, cut_cache.1)] {
        let mut left = total;
        while left > 0 {
            let chunk = left.min(crate::registry::max_stack(kind) as i32);
            left -= chunk;
            crate::world_sim::items::spawn_item_drop_centre(
                &mut app.items,
                app.rngs.stream(drop_rng),
                kind,
                chunk as u32,
                Vec2::new(drop_point.0, drop_point.1),
            );
        }
    }
}

/// `WorldGen.ShootFromCannon`'s client replay (`WorldGen.cs:51112-51227`,
/// the `108` reader's `fromWire: true` arm, `MessageBuffer.cs:3758-3773`,
/// W4-g50): the ammo→kind/speed map, the angle 0..8 velocity table
/// normalized to that speed, the `(x+2, y+2)*16` anchor with the ammo-4/5
/// offsets, the cannonball's `ai0=1` (ammo 5) / bunny's `ai1=owner+1` (ammo 2),
/// the `BunnyCannonCanFire` gate, then the pool spawn owned by the local player.
/// The engine's private `shoot_from_cannon` queues a `DeviceShot` for the
/// wiring tick; this net replay spawns directly (the C# `NewProjectile`
/// runs inside the message handler).
pub(crate) fn replay_wired_cannon_shot(
    app: &mut App,
    x: i32,
    y: i32,
    angle: i32,
    ammo: i32,
    damage: i32,
    knock_back: f32,
) {
    // `WorldGen.cs:51117-51135`: the projectile kind and the speed in units/tick.
    let (kind, speed) = match ammo {
        2 => (281u16, 14.0f32),
        3 => (178, 14.0),
        4 | 5 => (601, 3.0),
        _ => (162, 14.0),
    };
    // `:51136-51145`: the cannonball (ammo 5) carries `ai0 = 1`, the bunny
    // (ammo 2) `ai1 = owner + 1` (the local player's slot).
    let ai0 = if ammo == 5 { 1.0 } else { 0.0 };
    let ai1 = if ammo == 2 {
        app.local_id as f32 + 1.0
    } else {
        0.0
    };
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
    let mut vx_pos = (x + 2) as f32 * 16.0;
    let mut vy_pos = (y + 2) as f32 * 16.0;
    // `:51195-51202`: the explosive variant's +5 offsets.
    if ammo == 4 || ammo == 5 {
        if angle == 4 {
            vx_pos += 5.0;
        }
        vy_pos += 5.0;
    }
    // `:51203-51211`: the bunny cannon's spawn gate.
    if ammo == 2 && !bunny_cannon_can_fire(app) {
        return;
    }
    // `:51212-51214`: the direction normalized to `speed`.
    let norm = (num2 * num2 + num3 * num3).sqrt();
    let scale = speed / norm;
    let (vx, vy) = (num2 * scale, num3 * scale);
    // `:51225`: `NewProjectile` owned by the local player (`fromWire` folds
    // `owner = Main.myPlayer`, `:51220-51223`; C0620 — `spawn_device_kind`
    // passes `app.local_id` as the owner).
    spawn_device_kind(app, kind, vx_pos, vy_pos, vx, vy, damage, knock_back, ai0, ai1);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use tr_core::tile::{FLAG_ACTIVE, Tile};

    fn world() -> tr_core::world::World {
        tr_core::world::World::new("t".into(), 64, 64)
    }

    /// The weighted pressure plate (428) under the player's feet: the
    /// player stands on it, then leaves.
    #[test]
    fn the_weighted_plate_presses_and_releases() {
        let mut w = world();
        let i = w.index(10, 19);
        w.tiles[i].kind = 428; // the WeightedPressurePlate
        w.tiles[i].flags |= FLAG_ACTIVE;
        let mut wiring = tr_core::wiring::Wiring::new();
        // The player's box [168, 188] x [278, 320]; the plate's own rect is
        // its tile's lower ten pixels (`PressurePlateHelper.cs:11`/:70-71)
        // — 310..320 — which the player's deflated box (279..319) reaches.
        let px = 10.0 * 16.0 + 8.0;
        let py = 20.0 * 16.0 - 42.0;
        // The player arrives from above: the old position was off the plate.
        update_pressure_plates(&mut wiring, &mut w, px, py, px, py - 64.0, 20.0, 42.0, 0);
        assert!(wiring.plate_is_pressed(10, 19), "the plate is held");
        // Standing still changes nothing.
        update_pressure_plates(&mut wiring, &mut w, px, py, px, py, 20.0, 42.0, 0);
        assert!(wiring.plate_is_pressed(10, 19), "still held");
        // The player walks away: the plate releases.
        update_pressure_plates(&mut wiring, &mut w, px, py - 128.0, px, py, 20.0, 42.0, 0);
        assert!(!wiring.plate_is_pressed(10, 19), "the plate released");
    }

    /// W4-g15 lane 5 — `Wiring.IsHopperInRangeOf` (`Wiring.cs:2690-2716`):
    /// a wired Hopper (21/467) inside the drop's 96-px-inflated box counts;
    /// an unwired one, a non-hopper wired tile, or a banned-in-inventory
    /// kind does not.
    #[test]
    fn w4_g15_the_hopper_range_scan_finds_wired_hoppers() {
        let mut w = world();
        // A wired Hopper (21) at tile (12, 20) — within 96 px of a drop at
        // tile (10, 20) (the box spans 10*16-96 .. 10*16+14+96).
        let i = w.index(12, 20);
        w.tiles[i] = Tile { kind: 21, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
        w.wires.set(12, 20, tr_core::wiring::WireColor::Red, true);
        let d = crate::item::ItemDrop::new(2, 1, 0, 10.0 * 16.0, 20.0 * 16.0, 0.0, 0.0, 0.0);
        assert!(is_hopper_in_range_of(&w, &d), "the wired hopper counts");
        // Unwire it: no count.
        w.wires.set(12, 20, tr_core::wiring::WireColor::Red, false);
        assert!(!is_hopper_in_range_of(&w, &d), "an unwired hopper does not count");
        // A banned kind (58, the heart) never counts even over a wired hopper.
        w.wires.set(12, 20, tr_core::wiring::WireColor::Red, true);
        let heart = crate::item::ItemDrop::new(58, 1, 0, 10.0 * 16.0, 20.0 * 16.0, 0.0, 0.0, 0.0);
        assert!(!is_hopper_in_range_of(&w, &heart), "a banned kind refuses");
        // A wired non-hopper (a chest 21 is the hopper; a torch 4 is not).
        let i = w.index(12, 20);
        w.tiles[i].kind = 4;
        assert!(!is_hopper_in_range_of(&w, &d), "a wired torch is not a hopper");
        // The 467 variant counts too.
        w.tiles[i].kind = 467;
        assert!(is_hopper_in_range_of(&w, &d), "the 467 hopper counts");
    }

    /// The standard device rig: the device at (10, 20) with the given frame,
    /// the wired switch at (8, 20) and the red wire line between them.
    fn world_with_device(kind: u16, frame_x: i16, frame_y: i16) -> tr_core::world::World {
        let mut w = world();
        let i = w.index(10, 20);
        w.tiles[i] = Tile {
            kind,
            frame_x,
            frame_y,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        let si = w.index(8, 20);
        w.tiles[si] = Tile {
            kind: 135,
            ..Default::default()
        };
        w.tiles[si].flags |= FLAG_ACTIVE;
        for x in [8, 9, 10] {
            w.wires.set(x, 20, tr_core::wiring::WireColor::Red, true);
        }
        w
    }

    fn app_with(kind: u16, frame_x: i16, frame_y: i16) -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = world_with_device(kind, frame_x, frame_y);
        app
    }

    /// One trip plus one wiring tick: the trip accumulates the requests, the
    /// tick drains them (the player's use path runs the trip).
    fn trip_and_tick(app: &mut App) {
        // c29497: the hit-time pool scan reads the stamped live pool.
        stamp_wiring_projectiles(&mut app.wiring, &app.projectiles);
        app.wiring.trip_wire(&mut app.world, 8, 20, 1, 1);
        update_wiring(app, 1.0 / 60.0);
    }

    /// Research/95 §8.1 (f11 §8.5 row 5, batch-H re-shape onto the c42
    /// stamped-boxes stamp): an NPC standing in a tall-gate row refuses the
    /// wired shift through `trip_wire`'s real flood; the same trip with the
    /// NPC moved away opens the gate; the touching-edges-free rectangle
    /// math pins the stamp's `Rectangle.Intersects` semantics (the legs
    /// c42's own pins lack). WRITTEN NOT RUN (code-only).
    #[test]
    fn w4_f11_the_npc_box_blocks_the_wired_tall_gate() {
        let rig = || {
            let mut app = app_with(388, 0, 0);
            // Extend the gate to its full 1×5 column (rows 20..=24) and
            // run the wire down it (the flood reaches every row).
            let steps = [20, 18, 18, 18, 20];
            let mut fy = 0i16;
            for dy in 0..5i32 {
                let i = app.world.index(10, 20 + dy);
                app.world.tiles[i] = Tile { kind: 388, frame_x: 0, frame_y: fy, ..Default::default() };
                app.world.tiles[i].flags |= FLAG_ACTIVE;
                fy += steps[dy as usize] as i16;
            }
            // `WorldGen.CheckTallGate` (`WorldGen.cs:52190-52252`): the
            // trailing `TileFrame` (`:52299-52305`) tears an unanchored gate
            // down — the 1x5 column needs `SolidTile` anchors above (10, 19)
            // and below (10, 25).
            for ay in [19, 25] {
                let i = app.world.index(10, ay);
                app.world.tiles[i] = Tile { kind: 1, ..Default::default() };
                app.world.tiles[i].flags |= FLAG_ACTIVE;
            }
            app
        };
        // An NPC parked over row 22 (its box intersects the gate column).
        let mut blocked = rig();
        let npc = npc_of(NpcKind::Zombie, 10.0 * 16.0, 22.0 * 16.0);
        blocked.npcs.push(npc);
        stamp_wiring_entity_boxes(&mut blocked);
        blocked.wiring.trip_wire(&mut blocked.world, 8, 20, 1, 1);
        assert_eq!(blocked.world.tile(10, 20).unwrap().kind, 388, "the NPC refused the shift");
        // The same rig, the NPC one column over — free, the gate opens.
        let mut free = rig();
        let npc = npc_of(NpcKind::Zombie, 12.0 * 16.0, 22.0 * 16.0);
        free.npcs.push(npc);
        stamp_wiring_entity_boxes(&mut free);
        free.wiring.trip_wire(&mut free.world, 8, 20, 1, 1);
        assert_eq!(free.world.tile(10, 20).unwrap().kind, 389, "the gate opened");
        // The snapshot rectangle math: touching edges are free (XNA
        // `Rectangle.Intersects`), strict overlap blocks. A 20×42 player
        // at (32, 32) spans [32,52]×[32,74].
        let mut app = rig();
        let mut player = crate::player::Player::spawn(&app.world);
        player.x = 32.0;
        player.y = 32.0;
        app.player = Some(player);
        // The stamp's rectangle math through the REAL flood: a closed
        // trapdoor (386, styleX 0) at each probe cell — the open needs the
        // destination row free (`WorldGen.cs:51995-51998`). Only the overlapping
        // cell (2,2) refuses; the touching-edge (1,2) and past-the-edge
        // (4,2) cells shift open.
        let probe = |app: &mut App, x: i32, y: i32| -> bool {
            for dx in 0..2i32 {
                for dy in 0..2i32 {
                    let i = app.world.index(x + dx, y + dy);
                    app.world.tiles[i] = Tile {
                        kind: 386,
                        frame_x: (dx * 18) as i16,
                        frame_y: (dy * 18) as i16,
                        ..Default::default()
                    };
                    app.world.tiles[i].flags |= FLAG_ACTIVE;
                }
            }
            // The C# flood pre-skips its SEED cells, so the device cell must
            // be reached as a neighbour: wire the row and trip the rightmost
            // cell (a stand-in switch).
            for wx in [x, x + 1, x + 2] {
                app.world.wires.set(wx, y, tr_core::wiring::WireColor::Red, true);
            }
            // `WorldGen.CheckTrapDoor` for the open 387
            // (`WorldGen.cs:52139-52145`): `CheckTileAnchors(x, y + 1, 2, 1,
            // 1, SolidTile)` — the trailing `TileFrame` destroys an unanchored
            // open trapdoor, so the bottom row at `y + 1` needs solid side
            // anchors at `(x - 1, y + 1)` and `(x + 2, y + 1)`.
            for ax in [x - 1, x + 2] {
                let i = app.world.index(ax, y + 1);
                app.world.tiles[i] = Tile { kind: 1, ..Default::default() };
                app.world.tiles[i].flags |= FLAG_ACTIVE;
            }
            stamp_wiring_entity_boxes(app);
            app.wiring
                .trip_wire(&mut app.world, x + 2, y, 1, 1);
            // The 386 2x2 opens DOWNWARD: the closed 2x1 (387) lands on the
            // BOTTOM row (`WorldGen.cs:52008-52013`), so probe there.
            app.world
                .tile(x, y + 1)
                .is_some_and(|t| t.active() && t.kind == 387)
        };
        let mut put_player = |a: &mut App, px: f32| {
            let mut pl = crate::player::Player::spawn(&a.world);
            pl.x = px;
            pl.y = 32.0;
            a.player = Some(pl);
        };
        assert!(probe(&mut app, 4, 2), "the 2x2 at x=64 is past the player box's right edge - free");
        // Touching edges are free (XNA `Rectangle.Intersects`): the player
        // at x=48 spans [48,68] and only touches cell (2,3)'s right edge 48.
        let mut app2 = rig();
        put_player(&mut app2, 48.0);
        assert!(probe(&mut app2, 1, 2), "the touching edge at x=48 is free");
        // Past the edge: the player from x=64 is 16 px clear of the 2x2 at x=48.
        let mut app_past = rig();
        put_player(&mut app_past, 64.0);
        assert!(probe(&mut app_past, 1, 2), "x=64 is past the box's right edge - free");
        let mut app3 = rig();
        put_player(&mut app3, 32.0);
        assert!(!probe(&mut app3, 2, 2), "the player box overlaps cell (2,2) - refused");
    }

    /// R-12-5 driver 4 (written, NOT run): the e21 pump/settle compose —
    /// `XferWater`'s `SquareTileFrame` wakes (`Wiring.cs:512`/`:516`/`:521`
    /// → `WorldGen.cs:4477` `Liquid.AddWater`) feed the teleported liquid
    /// into the settle lists, and the runtime pump driver flows it on the
    /// next pass. Without the wake seam the out-body water would sit
    /// forever (no active entry owns it).
    #[test]
    fn r_12_5_the_pump_transfer_wakes_the_settle_and_the_water_flows() {
        let mut app = app_with(135, 0, 0); // any device rig; rebuilt below
        // The pump rig on the 64×64 test world: in pump (10,10) over 200
        // water, out pump (20,10), the switch (9,10), red wire between.
        {
            let w = &mut app.world;
            let put = |w: &mut tr_core::world::World, x: i32, kind: u16, liquid: u8| {
                let i = w.index(x, 10);
                w.tiles[i] = Tile { kind, frame_x: 18, frame_y: 18, liquid, ..Default::default() };
                w.tiles[i].flags |= FLAG_ACTIVE;
                w.wires.set(x, 10, tr_core::wiring::WireColor::Red, true);
            };
            put(w, 10, 142, 200);
            put(w, 20, 143, 0);
            put(w, 9, 135, 0);
            for x in 11..20 {
                w.wires.set(x, 10, tr_core::wiring::WireColor::Red, true);
            }
            // A floor two rows under the out body so the woken blob has
            // a deterministic landing (the shaft-free open grid would
            // fall it past the probe row).
            for x in 0..64 {
                let i = w.index(x, 12);
                w.tiles[i] = Tile { kind: 1, ..Default::default() };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        // The fixture's LiquidSystem is sized for the 8×8 flow world —
        // rebuild it for the swapped grid (the App::new construction).
        app.liquids = tr_core::liquid::LiquidSystem::new(&app.world);
        assert_eq!(app.liquids.active_len(), 0, "nothing queued before the trip");
        app.wiring.trip_wire(&mut app.world, 9, 10, 1, 1);
        assert_eq!(app.world.tile(19, 10).unwrap().liquid, 200, "the transfer landed");
        // The C# `XferWater` -> `SquareTileFrame` -> `Liquid.AddWater`
        // (`Wiring.cs:512-521`, `WorldGen.cs:4477`) queues the wet cell
        // inside the trip; the port drains the pump wakes in the same 60 Hz
        // wiring tick (`update_wiring`), before any liquid consumer, so the
        // cell is queued on the trip tick.
        update_wiring(&mut app, 1.0 / 60.0);
        assert!(
            app.liquids.active_len() > 0,
            "the SquareTileFrame wake queued the out-body water on the trip tick"
        );
        // Two 60 Hz liquid ticks = one UpdateLiquid pass (the skipCount
        // driver): the woken blob falls out of the pump body.
        crate::world_sim::liquids::update_liquids(&mut app, 1.0 / 60.0);
        crate::world_sim::liquids::update_liquids(&mut app, 1.0 / 60.0);
        assert!(
            app.world.tile(19, 11).unwrap().liquid > 0,
            "the teleported water flows on the settle pass"
        );
    }

    fn npc_of(kind: crate::npc::NpcKind, x: f32, y: f32) -> crate::npc::Npc {
        let mut npc = crate::npc::Npc::new(kind, x, y, 1, 0.0);
        npc.hp = npc.max_hp;
        npc
    }

    /// W4-g78 FIX-ONCE (research/375 §2) — the actuation drain spawns the
    /// popped object at the C# rect CENTRE: the work bench (18, the 2×1
    /// `Check2x1` `WorldGen.cs:47590-47594`'s 32×32) over the actuated block at
    /// (10, 21) drops its item centred at `(10*16+16, 20*16+16)` = (176,
    /// 336), NOT the old top-left feed's box centre (168, 327).
    #[test]
    fn w4_g78_the_actuation_drop_spawns_at_the_rect_centre() {
        let mut app = flow_app(None, vec![], vec![]);
        let mut w = world();
        w.frame_important = vec![false; tr_core::tiledata::TILE_COUNT];
        // The actuator block at (10, 21), wired to the switch at (8, 21).
        let bi = w.index(10, 21);
        w.tiles[bi] = Tile { kind: 1, ..Default::default() };
        w.tiles[bi].flags |= FLAG_ACTIVE | tr_core::tile::FLAG_ACTUATOR;
        w.wires.set(10, 21, tr_core::wiring::WireColor::Red, true);
        w.wires.set(9, 21, tr_core::wiring::WireColor::Red, true);
        let si = w.index(8, 21);
        w.tiles[si] = Tile { kind: 135, ..Default::default() };
        w.tiles[si].flags |= FLAG_ACTIVE;
        w.wires.set(8, 21, tr_core::wiring::WireColor::Red, true);
        // The bench pair on top (frameX 0/18 — the left origin at (10, 20)).
        for (x, fx) in [(10, 0i16), (11, 18)] {
            let i = w.index(x, 20);
            w.tiles[i] = Tile { kind: 18, frame_x: fx, ..Default::default() };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        app.world = w;
        app.wiring.trip_wire(&mut app.world, 8, 21, 1, 1);
        update_wiring(&mut app, 1.0 / 60.0);
        let bench = app
            .items
            .iter()
            .find(|d| d.kind == crate::registry::tile_drop(18, 0).unwrap())
            .expect("the bench drop spawned");
        assert_eq!(bench.center(), glam::Vec2::new(176.0, 336.0));
    }

    /// S1-E-18f — `BirthdayParty.ToggleManualParty`'s up-state edge fires
    /// `CheckForAchievement` (`BirthdayParty.cs:157-164`, `:167-173`), which
    /// credits THROW_A_PARTY (25); the down edge credits nothing.
    #[test]
    fn s1_e_18f_the_party_centre_fires_throw_a_party() {
        let mut app = app_with(455, 0, 0);
        trip_and_tick(&mut app);
        assert!(app.world_events.manual_party, "the toggle raised the party");
        assert!(
            progression(&app, 25),
            "a party coming up credits THROW_A_PARTY"
        );
        // The mirror: a party already up, a trip takes it down — `PartyIsUp`
        // falls, so `CheckForAchievement`'s `if (PartyIsUp)` never fires.
        let mut down = app_with(455, 0, 0);
        down.world_events.manual_party = true;
        trip_and_tick(&mut down);
        assert!(!down.world_events.manual_party, "the toggle lowered it");
        assert!(
            !progression(&down, 25),
            "bringing the party down credits nothing"
        );
    }

    /// Whether the `PROGRESSION_EVENT_<id>` condition (`AchievementCondition
    /// .Name`, the save key) is completed on any row.
    fn progression(app: &App, id: u32) -> bool {
        let key = format!("PROGRESSION_EVENT_{id}");
        app.achievements
            .list
            .iter()
            .flat_map(|a| a.conditions.iter())
            .any(|c| c.name == key && c.completed)
    }

    #[test]
    fn dw_4_1_the_new_data_rows_and_the_ai_spawn() {
        // DW-4.1: the device families whose aiStyle is ported carry their
        // verbatim `SetDefaults` slice, and `spawn_with_data_ai` writes the
        // C#'s `ai0/ai1` arguments (the fireworks fountain's anchor).
        let mine = crate::projectile::proj_data(crate::projectile::LANDMINE_BLAST).unwrap();
        assert_eq!((mine.w, mine.h), (128.0, 128.0));
        assert_eq!(mine.ai_style, 16);
        assert_eq!(mine.time_left, 2);
        let blast = crate::projectile::proj_data(crate::projectile::EXPLOSIVES_BLAST).unwrap();
        assert_eq!((blast.w, blast.h), (260.0, 260.0));
        assert!(blast.trap);
        assert!(!blast.tile_collide);
        let bomb = crate::projectile::proj_data(crate::projectile::CANNON_BOMB).unwrap();
        assert_eq!(bomb.time_left, 2);
        let explosive = crate::projectile::proj_data(crate::projectile::CANNON_EXPLOSIVE).unwrap();
        assert_eq!(explosive.extra_updates, 30);
        let venom = crate::projectile::proj_data(crate::projectile::TRAP_VENOM_DART).unwrap();
        assert_eq!((venom.w, venom.h), (10.0, 10.0));
        assert_eq!(venom.ai_style, 1);
        // The renamed trap family keeps its verbatim values.
        assert_eq!(crate::projectile::TRAP_SPEAR, 186);
        assert_eq!(crate::projectile::TRAP_SPIKY_BALL, 185);
        assert_eq!(crate::projectile::TRAP_VENOM_DART, 980);
        let mut pool = crate::projectile::ProjectilePool::new();
        let slot = pool
            .spawn_with_data_ai(
                crate::projectile::EXPLOSIVES_BLAST,
                1.0,
                2.0,
                0.0,
                0.0,
                500,
                10.0,
                7.0,
                9.0,
            )
            .expect("a free slot");
        assert_eq!(pool.slots()[slot].ai[0], 7.0);
        assert_eq!(pool.slots()[slot].ai[1], 9.0);
        assert_eq!(pool.slots()[slot].damage, 500);
    }

    #[test]
    fn dw_4_3_the_slime_statue_spawns_at_the_verbatim_bottom_center() {
        // `Wiring.cs:2221-2222` (`num142`, `num143` — the body's bottom edge) and
        // `NPC.NewNPC`'s `Bottom = (X, Y)` (`NPC.cs:81729`): the ported kind
        // lands with its top-left at the anchor minus half its box.
        let mut app = app_with(105, 4 * 36, 0); // style 4 → the Blue Slime, y − 12
        trip_and_tick(&mut app);
        assert_eq!(app.npcs.len(), 1, "the slime spawns");
        let npc = &app.npcs[0];
        let (w, h) = npc.kind.size();
        let anchor_x = 10.0 * 16.0 + 16.0;
        let anchor_y = (20.0 + 3.0) * 16.0 - 12.0;
        assert!(
            (npc.x - (anchor_x - w * 0.5)).abs() < 0.01,
            "bottom-center x: {} vs {}",
            npc.x,
            anchor_x - w * 0.5
        );
        assert!(
            (npc.y - (anchor_y - h)).abs() < 0.01,
            "bottom-center y: {} vs {}",
            npc.y,
            anchor_y - h
        );
        assert!(npc.spawned_from_statue, "Wiring.cs:2550");
    }

    #[test]
    fn dw_4_3_the_wraith_statue_spawns_npc_82() {
        // `Wiring.cs:2288-2290`: style 66 → `num145 = 82` (`NPCID.Wraith`);
        // `Wiring.cs:2341-2346`: `CheckMech(30) && NPC.MechSpawn(num142,
        // num143, 82)` → `NPC.NewNPC(..., num142, num143, 82)`. The first
        // table's anchor (`num142 = num139*16+16`, `num143 = (num138+3)*16`,
        // `:2221-2222`) is the bottom-center, with no second-table −12 offset.
        let mut app = app_with(105, 66 * 36, 0); // style 66 → the Wraith (82)
        trip_and_tick(&mut app);
        assert_eq!(app.npcs.len(), 1, "the Wraith spawns");
        let npc = &app.npcs[0];
        assert_eq!(npc.kind, NpcKind::Wraith);
        assert_eq!(npc.kind.cs_id(), 82);
        let (w, h) = npc.kind.size();
        let anchor_x = 10.0 * 16.0 + 16.0;
        let anchor_y = (20.0 + 3.0) * 16.0;
        assert!(
            (npc.x - (anchor_x - w * 0.5)).abs() < 0.01,
            "bottom-center x: {} vs {}",
            npc.x,
            anchor_x - w * 0.5
        );
        assert!(
            (npc.y - (anchor_y - h)).abs() < 0.01,
            "bottom-center y: {} vs {}",
            npc.y,
            anchor_y - h
        );
        assert!(npc.spawned_from_statue, "Wiring.cs:2550");
    }

    /// c2931 — style 60 (`Wiring.cs:2268-2270`: `case 60: num145 = 148;`,
    /// `NPCID.Penguin`, `NPCID.cs:11367`) spawns the Penguin through the
    /// generic C# id resolution instead of dropping. The first table's spawn
    /// anchor (`NewNPC(..., num142, num143, 148)`, `Wiring.cs:2341-2346`) is
    /// the bottom-center with no `-12` offset. Replaces F311's placeholder
    /// witness (`style 60` was treated as unrostered before c2931).
    #[test]
    fn c2931_the_style_60_statue_spawns_the_penguin() {
        let mut app = app_with(105, 60 * 36, 0);
        trip_and_tick(&mut app);
        assert_eq!(app.npcs.len(), 1, "the Penguin spawns instead of dropping");
        let npc = &app.npcs[0];
        assert_eq!(npc.kind, NpcKind::Penguin);
        assert_eq!(npc.kind.cs_id(), 148);
        let (w, h) = npc.kind.size();
        let anchor_x = 10.0 * 16.0 + 16.0;
        let anchor_y = (20.0 + 3.0) * 16.0;
        assert!(
            (npc.x - (anchor_x - w * 0.5)).abs() < 0.01,
            "bottom-center x: {} vs {}",
            npc.x,
            anchor_x - w * 0.5
        );
        assert!(
            (npc.y - (anchor_y - h)).abs() < 0.01,
            "bottom-center y: {} vs {}",
            npc.y,
            anchor_y - h
        );
        assert!(npc.spawned_from_statue, "Wiring.cs:2550");
    }

    /// c2931 — the extended statue map: ids the old 15-arm match dropped now
    /// resolve to their ported C# kinds (`Wiring.cs:2227-2430`): style 5 →
    /// 73 GoblinScout (`:2229-2231`), style 13 → 24 FireImp (`:2232-2234`),
    /// style 58 → 300 Mouse (`:2262-2264`), style 18 → 67 Crab
    /// (`:2408-2413`), style 23 → 63 BlueJellyfish (`:2414-2419`).
    #[test]
    fn c2931_the_extended_statue_ids_spawn_their_kinds() {
        for (style, kind_id, want) in [
            (5i16, 73u16, NpcKind::GoblinScout),
            (13, 24, NpcKind::FireImp),
            (18, 67, NpcKind::Crab),
            (23, 63, NpcKind::BlueJellyfish),
            (58, 300, NpcKind::Mouse),
        ] {
            let mut app = app_with(105, style * 36, 0);
            trip_and_tick(&mut app);
            assert_eq!(app.npcs.len(), 1, "style {style} (id {kind_id}) spawns");
            assert_eq!(app.npcs[0].kind, want, "style {style}");
            assert_eq!(app.npcs[0].kind.cs_id(), kind_id, "style {style}");
        }
    }

    #[test]
    fn w4_e21_the_bunny_statue_spawns_the_plain_bunny() {
        // The Bunny statue = style 9 (`Wiring.cs:2376-2388`): no party → the
        // plain bunny 46 at the verbatim bottom-center anchor (y − 12). The
        // kind is now rostered (`NpcKind::Bunny`, the 18x20 aiStyle-7 critter).
        let mut app = app_with(105, 9 * 36, 0);
        trip_and_tick(&mut app);
        assert_eq!(app.npcs.len(), 1, "the bunny spawns");
        let npc = &app.npcs[0];
        assert_eq!(npc.kind, NpcKind::Bunny);
        assert_eq!(npc.kind.cs_id(), 46);
        let (w, h) = npc.kind.size();
        let anchor_x = 10.0 * 16.0 + 16.0;
        let anchor_y = (20.0 + 3.0) * 16.0 - 12.0;
        assert!((npc.x - (anchor_x - w * 0.5)).abs() < 0.01, "bottom-center x");
        assert!((npc.y - (anchor_y - h)).abs() < 0.01, "bottom-center y");
        assert!(npc.spawned_from_statue, "Wiring.cs:2550");
    }

    #[test]
    fn w4_e21_the_bunny_statue_spawns_the_party_bunny_while_the_party_is_up() {
        // `BirthdayParty.PartyIsUp` (`Wiring.cs:2376-2388`): the party bunny
        // 540 replaces the plain bunny 46. The core reads the live mirror at
        // the `HitWireSingle` site (`Wiring.cs:2304-2307`), so the app mirrors
        // the party state in at the pre-trip stamp (`set_party_state`).
        let mut app = app_with(105, 9 * 36, 0);
        app.world_events.manual_party = true;
        stamp_wiring_entity_boxes(&mut app);
        trip_and_tick(&mut app);
        assert_eq!(app.npcs.len(), 1, "the party bunny spawns");
        let npc = &app.npcs[0];
        assert_eq!(npc.kind, NpcKind::PartyBunny);
        assert_eq!(npc.kind.cs_id(), 540);
        assert!(npc.spawned_from_statue, "Wiring.cs:2550");
    }

    #[test]
    fn w4_e21_the_bunny_group_cap_counts_both_bunny_kinds() {
        // `NPC.MechSpawn`'s bunny group (`NPC.cs:7477-7483`): 46/540/303/337
        // count together. Ten live bunnies (the global cap) block the statue
        // even though the request is the party bunny 540 and the live ones
        // are the plain 46 — the group, not the exact type.
        let mut app = app_with(105, 9 * 36, 0);
        app.world_events.manual_party = true;
        for i in 0..10 {
            let mut npc = npc_of(NpcKind::Bunny, 400.0 + i as f32 * 4.0, 400.0);
            npc.spawned_from_statue = true;
            app.npcs.push(npc);
        }
        trip_and_tick(&mut app);
        assert_eq!(app.npcs.len(), 10, "the bunny-group cap blocks the 11th");
    }

    #[test]
    fn e5_1_the_style_28_statue_spawns_a_bird_after_the_cap() {
        // `Wiring.cs:2426-2431`: style 28 = `CheckMech(30)` → `MechSpawn(74)`
        // → `Utils.SelectRandom({74,297,298})` at the statue's hit position in
        // the flood. The bird trio is ported, so the rolled result is an
        // observable spawn.
        let mut app = app_with(105, 28 * 36, 0);
        stamp_wiring_entity_boxes(&mut app);
        trip_and_tick(&mut app);
        assert_eq!(app.npcs.len(), 1, "the bird spawns");
        let npc = &app.npcs[0];
        assert!(
            matches!(npc.kind, NpcKind::Bird | NpcKind::BirdBlue | NpcKind::BirdRed),
            "style 28 rolls only the bird trio, got {:?}",
            npc.kind
        );
        assert!(npc.spawned_from_statue, "Wiring.cs:2550");
    }

    #[test]
    fn e5_1_the_style_28_cap_blocks_the_eleventh_bird() {
        // `NPC.MechSpawn`'s bird group (74/297/298, `NPC.cs:7470-7476`): ten
        // live birds hit the global cap; the roll never runs (the cap is checked
        // before the draw, `Wiring.cs:2427-2429`) and no new bird spawns.
        let mut app = app_with(105, 28 * 36, 0);
        for i in 0..10 {
            let mut npc = npc_of(NpcKind::Bird, 400.0 + i as f32 * 4.0, 400.0);
            npc.spawned_from_statue = true;
            app.npcs.push(npc);
        }
        stamp_wiring_entity_boxes(&mut app);
        trip_and_tick(&mut app);
        assert_eq!(app.npcs.len(), 10, "the bird-group cap blocks the 11th");
    }

    #[test]
    fn e5_2_a_blocked_ceiling_cap_still_emits_the_zero_artifact() {
        // `Wiring.cs:1983-2037` (case -7): `num96 = 185` is set before the
        // cap (`:1984-2036`), so a blocked cap still spawns the tail
        // (`:2051-2054`) once with the untouched
        // `vector3 = (0,0)`, speed 0 and damage 0.
        let mut app = app_with(137, 0, -126); // kind 137, frameY −126 → variant −7
        // Four 185s within 50 px of the cap anchor `(10*16+8, 20*18+8)`:
        // 200 − 4*50 = 0, the cap blocks.
        for k in 0..4 {
            app.projectiles.spawn_with_data(
                crate::projectile::TRAP_SPIKY_BALL,
                168.0 + k as f32,
                368.0,
                0.0,
                0.0,
                0,
                2.0,
            );
        }
        trip_and_tick(&mut app);
        // The untouched (0,0) request is the projectile CENTRE
        // (`Projectile.cs:10943-10944`), so the 14x14 ball's top-left is
        // (-7,-7).
        let (half_w, half_h) = crate::projectile::proj_data(crate::projectile::TRAP_SPIKY_BALL)
            .map_or((7.0, 7.0), |d| (d.w * 0.5, d.h * 0.5));
        let artifacts: Vec<_> = app
            .projectiles
            .slots()
            .iter()
            .filter(|p| {
                p.active
                    && p.kind == crate::projectile::TRAP_SPIKY_BALL
                    && (p.pos.x + half_w).abs() < 0.01
                    && (p.pos.y + half_h).abs() < 0.01
            })
            .collect();
        assert_eq!(artifacts.len(), 1, "the vanilla tail artifact spawns once");
        assert_eq!(artifacts[0].damage, 0, "damage4 stayed 0");
    }

    #[test]
    fn dw_4_3_the_item_caps_filter_by_type() {
        // `Item.MechSpawn` (`Item.cs:41576-41606`) counts only the requested
        // type: ten unrelated items must not block the heart statue.
        let mut app = app_with(105, 37 * 36, 0); // the heart statue (item 58)
        for i in 0..10 {
            app.items.push(crate::item::ItemDrop {
                kind: 999 + i,
                count: 1,
                shimmer_time: 0.0,
                shimmered: false,
                shimmer_pending: false,
                shimmer_wet: false,
                wet: false,
                honey_wet: false,
                lava_wet: false,
                wet_count: 0,
                splash_due: None,
                repulsion_brake: false,
                repulsion_pre_vel: None,
                prefix: 0,
                pos: Vec2::new(160.0, 320.0),
                vel: Vec2::ZERO,
                age: 0.0,
                phase: 0.0,
                grab_delay_time: 0,
                grab_delay_player: 0,
                enemy_grab_delay_time: 0,
                being_grabbed: false,
                on_conveyor: false,
                age_ticks: 0,
                item_frame_counter: 0,
                instanced: false,
                inner: crate::item::ItemInner::default(),
            });
        }
        trip_and_tick(&mut app);
        assert_eq!(app.items.len(), 11, "the heart drops despite the noise");
        let heart = app.items.last().unwrap();
        assert_eq!(heart.kind, 58, "the C# ItemID.Heart");
        // `Wiring.cs:2460`: `Item.NewItem(source, num142, num143 - 16, 0, 0,
        // 58)` — the zero-size rect centres at `(num142, num143 - 16)`, and
        // `spawn_item_drop_centre` then places the 16x16 box at `centre -
        // SIZE/2` (`Item.NewItem`'s `position = X - width*0.5`).
        let anchor_y = (20.0 + 3.0) * 16.0 - 16.0 - crate::item::SIZE * 0.5;
        assert!(
            (heart.pos.y - anchor_y).abs() < 0.01,
            "the item anchor: {} vs {}",
            heart.pos.y,
            anchor_y
        );
        // The 600-tick cooldown holds the second trip.
        trip_and_tick(&mut app);
        assert_eq!(app.items.len(), 11, "the 600-tick cooldown holds");
    }

    // ---- S1-P-i52 — the statue drops' seasonal remap (written, NOT run) ----

    /// `Item.NewItem`'s remap at the statue drain (`Item.cs:41860-41906`
    /// via `Wiring.cs:2460`/`:2479`): the Halloween season drops the
    /// Candy Apple 1734 / Soul Cake 1735, the Christmas season the
    /// Candy Cane 1867 / Sugar Plum 1868 — deterministically, no remap
    /// roll. The classic out-of-season world keeps 58/184 (the dw_4_3 pin).
    /// The FOLLOWING `Item.NewItem` still draws its `Prefix` + velocity pair
    /// (`Item.cs:41922`/`:41941-41942`) on the same stream.
    /// W4-f39: the remap reads the RESOLVED `World.halloween`/`xmas` (the
    /// endless seed produces them via `forceHalloweenForever`); the test
    /// sets the resolved flag the seed would yield.
    #[test]
    fn s1_p_i52_the_statue_drops_remap_under_the_seasonal_seeds() {
        for (statue_style, halloween_kind, xmas_kind) in
            [(37i16, 1734u16, 1867u16), (2, 1735, 1868)]
        {
            // Halloween alone.
            let mut app = app_with(105, statue_style * 36, 0);
            app.world.halloween = true;
            crate::world_sim::items::install_season_flags(&app.world);
            // F-12: the statue remap rides the `UpdateWorldGen` stream. The
            // single-season remap is draw-free (`Item.cs:41882-41906`), but
            // the `Item.NewItem` spawn itself carries the `Prefix` roll and
            // the velocity pair (`Item.cs:41922`/`:41941-41942`) on that stream.
            let key = crate::app::RngKey::UpdateWorldGen;
            let mut expect = app.rngs.stream(key).clone();
            let _ = crate::prefix::roll_prefix(halloween_kind, -1, &mut expect);
            let _ = expect.next_range(-30, 31);
            let _ = expect.next_range(-40, -15);
            trip_and_tick(&mut app);
            assert_eq!(app.items.len(), 1);
            assert_eq!(app.items[0].kind, halloween_kind, "style {statue_style} halloween");
            assert_eq!(
                *app.rngs.stream(key),
                expect,
                "the deterministic remap draws nothing; the spawn carries Prefix + the velocity pair"
            );
            // Christmas alone.
            let mut app = app_with(105, statue_style * 36, 0);
            app.world.xmas = true;
            crate::world_sim::items::install_season_flags(&app.world);
            let mut expect = app.rngs.stream(key).clone();
            let _ = crate::prefix::roll_prefix(xmas_kind, -1, &mut expect);
            let _ = expect.next_range(-30, 31);
            let _ = expect.next_range(-40, -15);
            trip_and_tick(&mut app);
            assert_eq!(app.items[0].kind, xmas_kind, "style {statue_style} christmas");
            assert_eq!(*app.rngs.stream(key), expect);
        }
    }

    /// Both seasons: ONE `Next(2)` on the wiring stream per statue drop
    /// (`Item.cs:41875`/`:41879` — `NextFromList`, `Utils.cs:1240-1243`),
    /// consumed AFTER the caps passed, then the `Item.NewItem` spawn's
    /// `Prefix` + velocity pair (`Item.cs:41922`/`:41941-41942`). The anniversary
    /// seed wins with a `Next(3)` (`Item.cs:41864`/`:41868`).
    #[test]
    fn s1_p_i52_the_both_seasons_statue_drop_draws_once_on_the_wiring_stream() {
        use tr_core::unified_random::UnifiedRandom;
        let key = crate::app::RngKey::UpdateWorldGen;
        let mut app = app_with(105, 37 * 36, 0);
        app.world.halloween = true;
        app.world.xmas = true;
        crate::world_sim::items::install_season_flags(&app.world);
        // F-12: seed the `UpdateWorldGen` stream (the production stream).
        *app.rngs.stream(key) = UnifiedRandom::new(11);
        let mut twin = UnifiedRandom::new(11);
        let want = [1734u16, 1867][twin.next_max(2) as usize];
        // The `Item.NewItem` spawn follows the pick on the same stream:
        // `Prefix` (`Item.cs:41922`) then the velocity pair (`Item.cs:41941-41942`).
        let _ = crate::prefix::roll_prefix(want, -1, &mut twin);
        let _ = twin.next_range(-30, 31);
        let _ = twin.next_range(-40, -15);
        trip_and_tick(&mut app);
        assert_eq!(app.items.len(), 1);
        assert_eq!(app.items[0].kind, want, "the Next(2) pick");
        assert_eq!(app.rngs.stream(key).peek(), twin.peek(), "the pick + the spawn draws");
        // The anniversary world: Next(3), list {1734, 1867, 58}.
        let mut app = app_with(105, 37 * 36, 0);
        app.world
            .seeds
            .insert(tr_core::seeds::SeedFlags::TENTH_ANNIVERSARY);
        crate::world_sim::items::install_season_flags(&app.world);
        *app.rngs.stream(key) = UnifiedRandom::new(11);
        let mut twin = UnifiedRandom::new(11);
        let want = [1734u16, 1867, 58][twin.next_max(3) as usize];
        let _ = crate::prefix::roll_prefix(want, -1, &mut twin);
        let _ = twin.next_range(-30, 31);
        let _ = twin.next_range(-40, -15);
        trip_and_tick(&mut app);
        assert_eq!(app.items[0].kind, want, "the anniversary Next(3) pick");
        assert_eq!(app.rngs.stream(key).peek(), twin.peek());
    }

    /// A CAP-blocked statue spawn consumes NO remap draw — the C# evaluates
    /// `Item.MechSpawn` before `Item.NewItem` (`Wiring.cs:2458`'s `&&`
    /// chain), so the seasonal roll never runs when the caps refuse.
    #[test]
    fn s1_p_i52_the_capped_statue_spawn_draws_no_remap_roll() {
        let mut app = app_with(105, 37 * 36, 0);
        app.world.halloween = true;
        app.world.xmas = true;
        // Ten hearts on the ground at the anchor: the global cap refuses.
        for _ in 0..10 {
            app.items.push(crate::item::ItemDrop::new(
                58, 1, 0, 160.0, 320.0, 0.0, 0.0, 0.0,
            ));
        }
        let key = crate::app::RngKey::UpdateWorldGen;
        let peek = app.rngs.stream(key).peek();
        trip_and_tick(&mut app);
        assert_eq!(app.items.len(), 10, "the cap refused the spawn");
        assert_eq!(app.rngs.stream(key).peek(), peek, "no remap draw on a refusal");
    }

    #[test]
    fn dw_4_4_the_teleport_statue_moves_only_the_rolled_npc() {
        // `Wiring.cs:2516-2543`: the roster collection (≤50, index order), the
        // single roll from the core stream, and the move of the rolled NPC
        // only — to `(x - w/2, y - h - 1)`.
        // Roster B (`Wiring.cs:2516-2543`) is the town NPCs — the Nurse (18)
        // and the Dryad (20) are ported.
        let mut app = app_with(105, 41 * 36, 0);
        app.npcs.push(npc_of(crate::npc::NpcKind::Nurse, 100.0, 100.0));
        app.npcs.push(npc_of(crate::npc::NpcKind::Dryad, 200.0, 200.0));
        // A dead roster NPC never collects.
        let mut dead = npc_of(crate::npc::NpcKind::Nurse, 300.0, 300.0);
        dead.hp = 0;
        app.npcs.push(dead);
        // The roll from the same seeded stream, computed independently. F-12:
        // the statue pick draws from `RngKey::UpdateWorldGen` (`Main.rand` at
        // the `Wiring.UpdateMech` site), not the engine-internal wiring stream.
        use tr_core::unified_random::UnifiedRandom;
        *app.rngs.stream(crate::app::RngKey::UpdateWorldGen) = UnifiedRandom::new(5);
        let roll = {
            let mut probe = UnifiedRandom::new(5);
            probe.next_max(2)
        };
        trip_and_tick(&mut app);
        let picked = roll as usize;
        let other = 1 - picked;
        let other_original = if other == 0 { 100.0 } else { 200.0 };
        assert_eq!(
            app.npcs[other].x, other_original,
            "the unpicked NPC stays put"
        );
        let anchor_x = 10.0 * 16.0 + 16.0;
        let anchor_y = (20.0 + 3.0) * 16.0;
        let moved = &app.npcs[picked];
        let (w, h) = moved.kind.size();
        assert!(
            (moved.x - (anchor_x - w * 0.5)).abs() < 0.01,
            "the moved NPC's x: {} vs {}",
            moved.x,
            anchor_x - w * 0.5
        );
        assert!(
            (moved.y - (anchor_y - h - 1.0)).abs() < 0.01,
            "the moved NPC's y: {} vs {}",
            moved.y,
            anchor_y - h - 1.0
        );
        // W4-g11 final phase (g61b seam-4 fold, research/116 §5): the move
        // rides the `NPC.Teleport` replay — style 14 has NO TeleportEffect
        // arm (zero dust, the wiring stream spends only the roster roll),
        // but the `teleportTime`/`teleportStyle` grants latch
        // (`NPC.cs:82032-82033`) for the per-tick fade.
        assert_eq!(moved.teleport_time, 1.0, "the teleport time latches");
        assert_eq!(moved.teleport_style_id, 14, "the statue's style 14");
        assert_eq!(
            app.npcs[other].teleport_time, 0.0,
            "the unpicked NPC never teleports"
        );
        assert!(
            !app.dust.slots().iter().any(|d| d.active),
            "style 14 draws no TeleportEffect dust"
        );
    }

    #[test]
    fn dw_4_4_an_empty_roster_rolls_and_moves_nothing() {
        // The C# rolls only when the collection is non-empty — an empty
        // roster (roster A holds no ported kind yet) is a no-op.
        let mut app = app_with(105, 40 * 36, 0);
        app.npcs.push(npc_of(crate::npc::NpcKind::Slime, 100.0, 100.0));
        trip_and_tick(&mut app);
        assert_eq!((app.npcs[0].x, app.npcs[0].y), (100.0, 100.0));
    }

    /// W4-g11 wiring — the pad pair's `Player.Teleport`/`NPC.Teleport`
    /// (`Wiring.cs:3237`/`:3253`, the default style 0): both entities move by
    /// the pad delta, the Entry/Exit effect pairs draw type-159 dust on the
    /// `UpdateWorldGen` stream (the wiring tick's swap), and the
    /// `teleportTime`/`teleportStyle` grants land. Union-exec: the camera
    /// transition is armed by the REPLAY (`player_teleport`, gap 5 — the
    /// pad's inline arm retired; style 0 → delay 0).
    #[test]
    fn w4_g11_the_pads_teleport_with_the_effect_pair() {
        let mut app = flow_app(None, vec![], vec![]);
        let mut w = world();
        // The two pads + the wire line + the switch (the tr-core
        // `two_pads_register_and_emit_one_event` rig).
        let put_pad = |w: &mut tr_core::world::World, x: i32, y: i32| {
            let i = w.index(x, y);
            w.tiles[i] = Tile { kind: 235, ..Default::default() };
            w.tiles[i].flags |= FLAG_ACTIVE;
            w.wires.set(x, y, tr_core::wiring::WireColor::Red, true);
        };
        put_pad(&mut w, 10, 20);
        put_pad(&mut w, 30, 24);
        let i = w.index(9, 20);
        w.tiles[i] = Tile { kind: 135, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
        w.wires.set(9, 20, tr_core::wiring::WireColor::Red, true);
        for x in 10..=30 {
            w.wires.set(x, 20, tr_core::wiring::WireColor::Red, true);
        }
        for y in 21..=24 {
            w.wires.set(30, y, tr_core::wiring::WireColor::Red, true);
        }
        app.world = w;
        app.gfx_quality.max_dust_to_draw = 6000;
        // The player stands in pad A's 48×48 box ([160,208]×[272,320]).
        let mut p = crate::player::Player::spawn(&app.world);
        p.x = 170.0;
        p.y = 278.0;
        app.player = Some(p);
        // The camera covers BOTH pad boxes (the NewDust off-screen cull,
        // `Dust.cs:97-101`: the view + the 400 margin must reach the Exit
        // box at (490, 342)).
        app.camera = Vec2::new(330.0, 310.0);
        // The Nurse (max_hp > 5, not a boss) stands in the same box.
        app.npcs.push(npc_of(crate::npc::NpcKind::Nurse, 170.0, 278.0));
        let stream_before = app.rngs.stream(crate::app::RngKey::UpdateWorldGen).clone();
        let players_before = app.rngs.stream(crate::app::RngKey::UpdatePlayers).clone();
        // The trip registers the pair and emits ONE event (`Wiring.cs:651-661`);
        // the drain below consumes it. The events are taken BEFORE the tick so
        // the switch's mech re-trip inside `wiring.update` cannot register a
        // second pair into the same drain (the C# re-trip rides the NEXT
        // update's teleport walk).
        app.wiring.trip_wire(&mut app.world, 9, 20, 1, 1);
        let events = app.wiring.take_teleport_events();
        assert_eq!(events.len(), 1, "both pads registered → one teleport");
        app.wiring.push_teleport_event_for_test(events[0]);
        update_wiring(&mut app, 1.0 / 60.0);
        // The pad delta: (30-10)*16 = 320 x, (24-20)*16 = 64 y.
        let p = app.player.as_ref().unwrap();
        assert_eq!((p.x, p.y), (490.0, 342.0));
        assert_eq!(p.teleport_time, 1.0);
        assert_eq!(p.teleport_style_id, 0);
        // The replay armed the camera transition (style 0 → delay 0).
        assert_eq!(app.camera_state.camera_lerp, 0.1);
        assert_eq!(app.camera_state.camera_lerp_time_toggle, 0);
        assert!(app.player.as_mut().unwrap().take_teleport_effect().is_none(), "the drain consumed the pair");
        assert_eq!((app.npcs[0].x, app.npcs[0].y), (490.0, 342.0));
        assert_eq!(app.npcs[0].teleport_time, 1.0);
        assert_eq!(app.npcs[0].teleport_style_id, 0);
        // The effects drew type-159 dust (the style-0 sparkle) on the
        // UpdateWorldGen stream ONLY.
        let sparkles = app
            .dust
            .slots()
            .iter()
            .filter(|d| d.active && d.dust_type == 159)
            .count();
        assert!(sparkles > 0, "the Entry/Exit pairs drew dust");
        assert_ne!(
            app.rngs.stream(crate::app::RngKey::UpdateWorldGen).clone(),
            stream_before,
            "the wiring stream advanced"
        );
        assert_eq!(
            app.rngs.stream(crate::app::RngKey::UpdatePlayers).clone(),
            players_before,
            "the player stream stayed untouched"
        );
    }

    /// c2928 — the §8.1 stamp copies the live `Player.width`/`height`
    /// (`Entity.Hitbox`, `Entity.cs:171-176`; resized by mounts/`ResizeHitbox`,
    /// `Player.cs:29450-29464`), not the default `WIDTH`/`HEIGHT` constants.
    #[test]
    fn c2928_the_entity_stamp_uses_the_live_player_size() {
        let mut app = flow_app(None, vec![], vec![]);
        let mut p = crate::player::Player::spawn(&app.world);
        p.x = 100.0;
        p.y = 200.0;
        p.width = 14.0;
        p.height = 52.0;
        app.player = Some(p);
        let boxes = collect_entity_boxes(app.player.as_ref(), &app.npcs, &app.remote_players);
        assert_eq!(
            boxes,
            vec![(100.0, 200.0, 14.0, 52.0)],
            "the stamp copies the live width/height"
        );
    }

    /// c2928 — `Wiring.Teleport` tests `Main.player[j].Hitbox`
    /// (`Wiring.cs:3229`), the live `width`/`height` (`Entity.cs:171-176`).
    /// A 4-px-wide player at x=150 misses pad A's box `[160, 208)`; the old
    /// constant `WIDTH` (20) would have hit and moved it.
    #[test]
    fn c2928_the_teleporter_uses_the_live_player_size() {
        let pad_pair = ((10.0f32, 20.0f32), (30.0f32, 24.0f32));
        let mut app = flow_app(None, vec![], vec![]);
        app.world = world();
        let mut p = crate::player::Player::spawn(&app.world);
        p.x = 150.0;
        p.y = 278.0;
        p.width = 4.0;
        p.height = 42.0;
        app.player = Some(p);
        app.wiring
            .push_teleport_event_for_test((pad_pair.0, pad_pair.1, false));
        update_wiring(&mut app, 1.0 / 60.0);
        let p = app.player.as_ref().unwrap();
        assert_eq!(
            (p.x, p.y),
            (150.0, 278.0),
            "the live 4-px box misses pad A"
        );
        assert_eq!(p.teleport_time, 0.0, "no teleport was queued");
        // The same top-left with a 12-px live width reaches pad A's box
        // (`150 + 12 >= 160`) and teleports by the pad delta (+320, +64).
        app.player.as_mut().unwrap().width = 12.0;
        app.wiring
            .push_teleport_event_for_test((pad_pair.0, pad_pair.1, false));
        update_wiring(&mut app, 1.0 / 60.0);
        let p = app.player.as_ref().unwrap();
        assert_eq!((p.x, p.y), (470.0, 342.0), "the live box hits the pad");
        assert_eq!(p.teleport_time, 1.0);
    }

    /// c27083-c27091 — the one-iteration player-teleport block is snapshotted
    /// into the event at `Teleport()` time (`Wiring.cs:3225`): the player arm
    /// is skipped while the NPC arm still moves (`:3245-3256`).
    #[test]
    fn c2928_blocked_pad_event_skips_the_player_but_moves_the_npc() {
        let pad_pair = ((10.0f32, 20.0f32), (30.0f32, 24.0f32));
        let mut app = flow_app(None, vec![], vec![]);
        app.world = world();
        let mut p = crate::player::Player::spawn(&app.world);
        p.x = 170.0;
        p.y = 278.0;
        app.player = Some(p);
        app.npcs.push(npc_of(crate::npc::NpcKind::Nurse, 170.0, 278.0));
        app.wiring
            .push_teleport_event_for_test((pad_pair.0, pad_pair.1, true));
        update_wiring(&mut app, 1.0 / 60.0);
        let p = app.player.as_ref().unwrap();
        assert_eq!((p.x, p.y), (170.0, 278.0), "blocked player stays on pad A");
        assert_eq!(p.teleport_time, 0.0);
        assert_eq!(
            (app.npcs[0].x, app.npcs[0].y),
            (490.0, 342.0),
            "the NPC arm is ungated per Wiring.cs:3245-3256"
        );
    }

    /// c2929 — the W4-g11 pad replay order. C# `Wiring.Teleport` loops the
    /// two pads (`Wiring.cs:3218-3257`): within each pad `i` the players
    /// (`:3227-3243`) run before the NPC pool (`:3245-3256`). A pair with
    /// the player on pad B and the NPC on pad A therefore replays the NPC's
    /// pad-A teleport FIRST, then the player's pad-B teleport — the old
    /// all-players-then-all-NPCs drain produced the reverse order. The
    /// first dust slots record the replay order: the NPC's Entry effect
    /// (pad A, x < 300) precedes the player's (pad B, x >= 480).
    #[test]
    fn c2929_the_pad_replays_keep_the_per_pad_player_then_npc_order() {
        let mut app = flow_app(None, vec![], vec![]);
        let mut w = world();
        let put_pad = |w: &mut tr_core::world::World, x: i32, y: i32| {
            let i = w.index(x, y);
            w.tiles[i] = Tile { kind: 235, ..Default::default() };
            w.tiles[i].flags |= FLAG_ACTIVE;
            w.wires.set(x, y, tr_core::wiring::WireColor::Red, true);
        };
        put_pad(&mut w, 10, 20);
        put_pad(&mut w, 30, 24);
        let i = w.index(9, 20);
        w.tiles[i] = Tile { kind: 135, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
        w.wires.set(9, 20, tr_core::wiring::WireColor::Red, true);
        for x in 10..=30 {
            w.wires.set(x, 20, tr_core::wiring::WireColor::Red, true);
        }
        for y in 21..=24 {
            w.wires.set(30, y, tr_core::wiring::WireColor::Red, true);
        }
        app.world = w;
        app.gfx_quality.max_dust_to_draw = 6000;
        app.camera = Vec2::new(330.0, 310.0);
        // The player stands on pad B ([480,528]×[336,384]), the NPC on
        // pad A ([160,208]×[272,320]).
        let mut p = crate::player::Player::spawn(&app.world);
        p.x = 490.0;
        p.y = 342.0;
        app.player = Some(p);
        app.npcs.push(npc_of(crate::npc::NpcKind::Nurse, 170.0, 278.0));
        app.wiring.trip_wire(&mut app.world, 9, 20, 1, 1);
        let events = app.wiring.take_teleport_events();
        assert_eq!(events.len(), 1, "both pads registered → one teleport");
        app.wiring.push_teleport_event_for_test(events[0]);
        update_wiring(&mut app, 1.0 / 60.0);
        // Both entities swapped pads by the delta (±320, ±64).
        let p = app.player.as_ref().unwrap();
        assert_eq!((p.x, p.y), (170.0, 278.0), "the player moved to pad A");
        assert_eq!(
            (app.npcs[0].x, app.npcs[0].y),
            (490.0, 342.0),
            "the NPC moved to pad B"
        );
        // The first live dust slot is the NPC's Entry effect at the OLD
        // pad-A position (x in [160,208]) — it replayed before the player's.
        let first = app
            .dust
            .slots()
            .iter()
            .find(|d| d.active)
            .expect("the teleports drew dust");
        assert!(
            first.position.x < 300.0,
            "the pad-A NPC Entry effect replays before the pad-B player (first dust x = {})",
            first.position.x
        );
    }

    #[test]
    fn dw_4_2_the_ceiling_spiky_ball_cap_counts_kind_185() {
        // `Wiring.cs:1983-2036`: the ceiling arm's cap counts live SpikyBallTrap
        // (185) projectiles within the rings; four near ones exhaust the 200
        // base and block both identical requests. The cap anchor is
        // `(i*16+8, j*18+8)` = (168, 368) for the trap at (10, 20); the four
        // 185s' CENTERS sit ~40 px below it (pos (161, 321+k) → center
        // (168, 328+k), distance 40−k < 50, each −50).
        let mut app = app_with(137, 18, -7 * 18);
        for k in 0..4 {
            app.projectiles
                .spawn_with_data(
                    crate::projectile::TRAP_SPIKY_BALL,
                    161.0,
                    321.0 + k as f32,
                    0.0,
                    0.0,
                    40,
                    2.0,
                )
                .expect("a free slot");
        }
        trip_and_tick(&mut app);
        let live = app
            .projectiles
            .slots()
            .iter()
            .filter(|p| p.active && p.kind == crate::projectile::TRAP_SPIKY_BALL)
            .count();
        assert_eq!(
            live, 5,
            "both requests are blocked, but the shared tail still emits the (0,0) artifact"
        );
        // `Projectile.NewProjectile` centres the box on the passed point
        // (`Projectile.cs:10943-10944`: `position = X - width*0.5`), so the
        // untouched (0,0) request lands the 14x14 ball's top-left at (-7,-7).
        let (half_w, half_h) = crate::projectile::proj_data(crate::projectile::TRAP_SPIKY_BALL)
            .map_or((7.0, 7.0), |d| (d.w * 0.5, d.h * 0.5));
        let artifact = app
            .projectiles
            .slots()
            .iter()
            .find(|p| {
                p.active
                    && p.kind == crate::projectile::TRAP_SPIKY_BALL
                    && (p.pos.x + half_w).abs() < 0.01
                    && (p.pos.y + half_h).abs() < 0.01
            })
            .expect("the blocked-cap artifact centred on the untouched vector3 (0,0)");
        assert_eq!(artifact.damage, 0, "damage4 stayed 0 (`:1771`)");
        assert!(
            artifact.vel.x.abs() < 0.01 && artifact.vel.y.abs() < 0.01,
            "speedX/speedY stayed 0"
        );
    }

    #[test]
    fn dw_4_2_the_ceiling_spiky_ball_fires_twice_when_clear() {
        // F2: with a clear pool the ceiling arm's two identical requests both
        // spawn — two live 185s after the drain (the inner NewProjectile at
        // `Wiring.cs:2035` plus the shared `num96 != 0` tail at `:2051-2054`),
        // under the one shared cap decision (c2934).
        let mut app = app_with(137, 18, -7 * 18);
        trip_and_tick(&mut app);
        let live = app
            .projectiles
            .slots()
            .iter()
            .filter(|p| p.active && p.kind == crate::projectile::TRAP_SPIKY_BALL)
            .count();
        assert_eq!(live, 2, "one cap decision, two spawns");
    }

    /// The temple style-2 flame trap (`Wiring.cs:1772-1801`'s variant 2,
    /// frameY 36): the jet 187 now SPAWNS through the drain (the W4-g43
    /// row + the W4-d4 machine, keep-one union) with the C#'s stock
    /// friendly/hostile FALSE — the spawn site flips the pool's
    /// friendly-true default off (`Projectile.cs:2775-2785` sets neither
    /// flag; the jet's damage rides its 188 children). frameX 18 → +1 X:
    /// the jet CENTRE is `(10*16+8+10, 20*16+8)` = (178, 328); the 6x6 box
    /// lands at (175, 325) (`Projectile.cs:10943-10944`) with velocity (5, 0),
    /// damage 40, knockback 2. WRITTEN NOT RUN (code-only).
    #[test]
    fn w4_g43_the_flame_trap_spawns_the_jet_friendly_false() {
        let mut app = app_with(137, 18, 2 * 18);
        trip_and_tick(&mut app);
        let jet = app
            .projectiles
            .slots()
            .iter()
            .find(|p| p.active && p.kind == crate::projectile::FLAMETHROWER_TRAP)
            .expect("the 187 jet spawns (the style-2 trap fires)");
        // `Wiring.cs:1778`: `vector3 = (i*16+8+10*num111, j*16+8)`, the
        // frameX-18 arm → center (178, 328); `Projectile.NewProjectile`
        // subtracts the 6x6 half-box (`Projectile.cs:10943-10944`) → (175, 325).
        assert_eq!(jet.pos, Vec2::new(175.0, 325.0), "the centred +10 px X offset");
        assert_eq!(jet.vel, Vec2::new(5.0, 0.0), "the flame speed 5");
        assert_eq!(jet.damage, 40);
        assert_eq!(jet.knock_back, 2.0, "the shared trap knockback 2f");
        assert!(!jet.friendly, "the spawn site flips the friendly default off");
        assert_eq!(jet.time_left, 60, "the row's 60-tick life");
    }

    #[test]
    fn dw_4_2_the_spiky_ball_cap_measures_from_the_verbatim_anchor_to_center() {
        // F3 (`Wiring.cs:1819`/`:1950`): the cap measures from `(i*16+8,
        // j*18+8)` — the 18 is verbatim — against the projectile's Center
        // (`pos + half-box`), NOT the spawn point against `pos`. The trap at
        // (10, 20): cap anchor (168, 368), spawn point (168, 342). Four 185s
        // at pos (161, 392+k) → CENTER (168, 399+k): the new reading measures
        // |368 − (399+k)| = 31+k < 50 (each −50, count 0 → BLOCKED); the old
        // spawn-point/pos reading measured hypot(7, 342−(392+k)) ≈ 50.5+ ≥ 50
        // (each −15, count 140 → ALLOWED). So this fixture discriminates the
        // fix: the verbatim anchor + Center reading blocks both requests.
        let mut app = app_with(137, 18, -7 * 18);
        for k in 0..4 {
            app.projectiles
                .spawn_with_data(
                    crate::projectile::TRAP_SPIKY_BALL,
                    161.0,
                    392.0 + k as f32,
                    0.0,
                    0.0,
                    40,
                    2.0,
                )
                .expect("a free slot");
        }
        trip_and_tick(&mut app);
        let live = app
            .projectiles
            .slots()
            .iter()
            .filter(|p| p.active && p.kind == crate::projectile::TRAP_SPIKY_BALL)
            .count();
        assert_eq!(
            live, 5,
            "the verbatim anchor + Center reading blocks both; the tail still emits the artifact"
        );
    }

    #[test]
    fn dw_4_2_the_floor_spiky_ball_cap_never_blocks() {
        // F1: the floor arm counts `ProjectileID.None` (0) — no live slot can
        // hold kind 0, so the cap is a no-op and the shot lands.
        let mut app = app_with(137, 18, 3 * 18);
        trip_and_tick(&mut app);
        let live = app
            .projectiles
            .slots()
            .iter()
            .filter(|p| p.active && p.kind == crate::projectile::TRAP_SPIKY_BALL)
            .count();
        assert_eq!(live, 1, "the floor cap never blocks");
    }

    #[test]
    fn dw_4_2_the_bunny_gate_blocks_only_the_spawn() {
        // `WorldGen.cs:51204-51211`: `BunnyCannonCanFire` refuses only the
        // spawn. H2-9 gave the ExplosiveBunny 281 its `SetDefaults` row, so
        // with a clear pool the wired cannon's shot now lands instead of dropping.
        let mut app = app_with(209, 72 + 18, 54); // the bunny cannon's firing cell
        trip_and_tick(&mut app);
        let bunnies = app
            .projectiles
            .slots()
            .iter()
            .filter(|p| p.active && p.kind == 281)
            .count();
        assert_eq!(bunnies, 1, "the ported 281 family lands the cannon shot");
    }

    #[test]
    fn dw_4_2_the_bunny_gate_refuses_at_four_live_bunnies() {
        // `WorldGen.cs:51204-51211` gate + `WorldGen.cs:51229-51270`
        // `BunnyCannonCanFire`: four live type-281 bunnies refuse the spawn
        // (the cooldowns were already assigned in the engine).
        let mut app = app_with(209, 72 + 18, 54); // the bunny cannon's firing cell
        for k in 0..4 {
            app.projectiles
                .spawn_with_data(
                    crate::projectile::CANNON_BUNNY,
                    400.0 + k as f32,
                    400.0,
                    0.0,
                    0.0,
                    0,
                    2.0,
                )
                .expect("a free slot");
        }
        trip_and_tick(&mut app);
        let bunnies = app
            .projectiles
            .slots()
            .iter()
            .filter(|p| p.active && p.kind == 281)
            .count();
        assert_eq!(bunnies, 4, "the four live bunnies refuse the fifth spawn");
    }

    #[test]
    fn dw_4_2_the_fountain_dedupe_blocks_the_anchor() {
        // `Wiring.cs:1525-1548`: the dedupe scans the pool for an active
        // `aiStyle == 73` projectile with the same `ai[0]/ai[1]` anchor
        // (`:1538`: `ai[0] == (float)num70 && ai[1] == (float)num69`) and
        // skips the shot when found (`if (!flag5)` `:1544-1548`, including
        // the `419 + Main.rand.Next(4)` roll). The wired fountain (tile 338,
        // anchor (10, 20)) spawns ONE live 419-422 fountain; after the
        // 30-tick `CheckMech(30)` cooldown expires a second trip is still
        // blocked by the dedupe, leaving the active count unchanged (c2935).
        let mut app = app_with(338, 0, 0);
        assert!(!fountain_anchored(&app, 10.0, 20.0), "an empty pool anchors nothing");
        trip_and_tick(&mut app);
        assert_eq!(
            app.projectiles.slots().iter().filter(|p| p.active).count(),
            1,
            "the ported fountain family spawns once"
        );
        assert!(
            fountain_anchored(&app, 10.0, 20.0),
            "the spawned fountain carries the tile anchor ai[0]/ai[1]"
        );
        let anchored = app
            .projectiles
            .slots()
            .iter()
            .filter(|p| p.active && (419..=422).contains(&p.kind))
            .count();
        assert_eq!(anchored, 1, "one active 419-422 fountain");
        // Drain the CheckMech(30) cooldown, then trip again: the C# pool
        // scan (`flag5`) must block the second shot.
        for _ in 0..60 {
            update_wiring(&mut app, 1.0 / 60.0);
        }
        trip_and_tick(&mut app);
        assert!(
            fountain_anchored(&app, 10.0, 20.0),
            "the anchor still reads the live fountain"
        );
        let anchored_after = app
            .projectiles
            .slots()
            .iter()
            .filter(|p| p.active && (419..=422).contains(&p.kind))
            .count();
        assert_eq!(
            anchored_after, anchored,
            "the dedupe blocks the re-trip (active 419-422 count unchanged)"
        );
        assert_eq!(
            app.projectiles.slots().iter().filter(|p| p.active).count(),
            1,
            "no second fountain projectile spawned"
        );
    }

    /// A chest at `(x, y)` holding the given slots (the hopper/extractinator
    /// fixtures). The chest tile is a plain container (21, frame 0 — unlocked).
    fn chest_at(app: &mut App, x: i32, y: i32, slots: Vec<crate::item::ItemSlot>) -> usize {
        let i = app.world.index(x, y);
        app.world.tiles[i] = tr_core::tile::Tile {
            kind: 21,
            ..Default::default()
        };
        app.world.tiles[i].flags |= FLAG_ACTIVE;
        let idx = crate::chest::create_chest(&mut app.world_chests, x, y);
        app.world_chests[idx].slots = slots;
        idx
    }

    fn slot(kind: u16, count: u32) -> crate::item::ItemSlot {
        crate::item::ItemSlot { kind, name: "", count, prefix: 0 }
    }

    #[test]
    fn dw_e20_the_switch_track_flips_front_and_back() {
        // `Minecart.FlipSwitchTrack` (`Minecart.cs:1296-1319`): a normal track
        // (frame 1 straight, type 0) with a back frame swaps front/back. The
        // device at (10, 20) carries front 1 / back 5; the wire hit flips them.
        let mut app = app_with(314, 1, 5);
        trip_and_tick(&mut app);
        assert_eq!(app.world.tile_frame_x(10, 20), 5, "front takes the back");
        assert_eq!(app.world.tile_frame_y(10, 20), 1, "back takes the front");
    }

    #[test]
    fn dw_e20_the_hopper_pulls_a_ground_item_into_the_chest() {
        // `Wiring.Hopper` (`Wiring.cs:2718-2759`): the 2×2 chest at (10, 20),
        // a dirt drop inside the 192×192 grab box is pulled in and the chest
        // sorted. The hopper tile (21) is the chest's own anchor cell.
        let mut app = app_with(21, 0, 0);
        let idx = chest_at(&mut app, 10, 20, vec![]);
        // A dirt drop at the chest centre (well inside the grab box).
        app.items.push(crate::item::ItemDrop::new(
            2, 5, 0, 10.0 * 16.0 + 16.0, 20.0 * 16.0 + 16.0, 0.0, 0.0, 0.0,
        ));
        trip_and_tick(&mut app);
        assert_eq!(app.items[0].count, 0, "the drop was consumed");
        let slots = crate::chest::chest_slots(&app.world_chests, idx).unwrap();
        assert!(slots.iter().any(|s| s.kind == 2 && s.count == 5), "the dirt landed");
    }

    #[test]
    fn dw_e20_the_hopper_merges_coins_into_denominations() {
        // `Wiring.TryMoveCoinsInChest` (`Wiring.cs:2784-2840`): a copper drop
        // (71, value 5 → 1 copper each) merges with the chest's coins and the
        // total re-splits. 150 copper in the chest + a 60-copper drop = 210 →
        // 2 silver (200) + 10 copper.
        let mut app = app_with(21, 0, 0);
        let idx = chest_at(&mut app, 10, 20, vec![slot(71, 150)]);
        app.items.push(crate::item::ItemDrop::new(
            71, 60, 0, 10.0 * 16.0 + 16.0, 20.0 * 16.0 + 16.0, 0.0, 0.0, 0.0,
        ));
        trip_and_tick(&mut app);
        assert_eq!(app.items[0].count, 0, "the coin drop was consumed");
        let slots = crate::chest::chest_slots(&app.world_chests, idx).unwrap();
        let copper: u32 = slots.iter().filter(|s| s.kind == 71).map(|s| s.count).sum();
        let silver: u32 = slots.iter().filter(|s| s.kind == 72).map(|s| s.count).sum();
        assert_eq!((copper, silver), (10, 2), "210 copper = 2 silver + 10 copper");
    }

    #[test]
    fn dw_e20_the_hopper_partial_merge_keeps_the_remainder() {
        // `Wiring.TryAddingToStack` (`Wiring.cs:2855-2881`): a partial merge
        // returns `num > 0` (true) and the drop keeps its remainder. Dirt
        // maxStack 9999; a chest slot at 9990 takes 9 of a 20-drop, leaving 11
        // on the ground (the C# `worldItem.stack` carries the leftover).
        let mut app = app_with(21, 0, 0);
        let idx = chest_at(&mut app, 10, 20, vec![slot(2, 9990)]);
        app.items.push(crate::item::ItemDrop::new(
            2, 20, 0, 10.0 * 16.0 + 16.0, 20.0 * 16.0 + 16.0, 0.0, 0.0, 0.0,
        ));
        trip_and_tick(&mut app);
        assert_eq!(app.items[0].count, 11, "the remainder stays on the ground");
        assert_eq!(app.items[0].kind, 2, "the drop is still active");
        let slots = crate::chest::chest_slots(&app.world_chests, idx).unwrap();
        assert_eq!(slots[0].count, 9999, "the chest stack filled to maxStack");
    }

    /// W4-c42 SEAL (research/266 re-pick receipt): the hopper slot arms take
    /// `&mut Vec<ItemSlot>` and GROW it (`Chest.Resize`, `Chest.cs:118-130`) —
    /// the slice signatures could not `resize` (E0599, the compile blocker
    /// e20 fixed at `a2d6cdad0`). Both growth sites pinned directly: the
    /// empty-slot fill past `slots.len()` (`Wiring.cs:2693-2699`) and the
    /// coin write-back past `slots.len()` (`:2741-2754`). The whole-app
    /// path rides `dw_e20_the_hopper_pulls_a_ground_item_into_the_chest`
    /// (its chest starts `vec![]`). WRITTEN NOT RUN (code-only).
    #[test]
    fn w4_c42_the_hopper_slot_arms_grow_the_chest_vec() {
        // Empty-slot arm: one FULL dirt stack, a fresh dirt drop — the merge
        // pass finds no room, slot 1 is air beyond len → resize(2) + write.
        let mut slots = vec![slot(2, 9999)];
        let drop = crate::item::ItemDrop::new(2, 5, 0, 0.0, 0.0, 0.0, 0.0, 0.0);
        let (placed, remaining, via_empty_slot) = try_put_item_in_chest(&drop, &mut slots, 40);
        assert!((placed, remaining, via_empty_slot) == (true, 0, true));
        assert_eq!(slots.len(), 2, "the empty-slot arm grew the Vec");
        assert_eq!((slots[1].kind, slots[1].count), (2, 5));
        // Coin arm: an EMPTY Vec, 100 copper → 1 silver at target 0 →
        // resize(1) + write (the high→low reservation skips zero splits).
        let mut coins: Vec<crate::item::ItemSlot> = vec![];
        assert!(try_move_coins_in_chest(71, 100, &mut coins, 40));
        assert_eq!(coins.len(), 1, "the coin write-back grew the Vec");
        assert_eq!((coins[0].kind, coins[0].count), (72, 1));
    }

    #[test]
    fn dw_e20_the_extractinator_rolls_the_last_chest_slot() {
        // `Wiring.Extractinator` (`Wiring.cs:2633-2664`): the 3×3 extractinator
        // at (10, 20), a chest nearby holding silt (424, mode 0). The last slot
        // rolls; a positive output consumes one input and spawns a drop. The
        // wiring RNG is seeded so the roll is deterministic — silt's coin arm
        // (`num7 = 1`, `Next(0, 2) == 0`) fires on the first draw for seed 7.
        let mut app = app_with(219, 0, 0);
        // F-12: the extractinator roll rides `UpdateWorldGen`.
        *app.rngs.stream(crate::app::RngKey::UpdateWorldGen) =
            tr_core::UnifiedRandom::new(7);
        // The chest sits at (12, 20) — inside the 8×8 search region around the
        // anchor (10, 20), and NOT on the extractinator's own cells.
        let idx = chest_at(&mut app, 12, 20, vec![slot(424, 3)]);
        trip_and_tick(&mut app);
        let slots = crate::chest::chest_slots(&app.world_chests, idx).unwrap();
        assert_eq!(slots[0].count, 2, "one silt consumed");
        assert!(!app.items.is_empty(), "the roll spawned a drop");
    }

    #[test]
    fn dw_e20_the_extractinator_skips_a_non_extractable_slot() {
        // `ExtractinatorHelper.RollExtractinatorDrop` mode −1 (`ExtractinatorHelper.cs:20-23`):
        // a non-extractable input (dirt, 2) rolls nothing — the slot is untouched
        // and no drop spawns. The scan continues to earlier slots; with only the
        // dirt slot the whole hit is a no-op.
        let mut app = app_with(219, 0, 0);
        // F-12: the extractinator roll rides `UpdateWorldGen`.
        *app.rngs.stream(crate::app::RngKey::UpdateWorldGen) =
            tr_core::UnifiedRandom::new(7);
        let idx = chest_at(&mut app, 12, 20, vec![slot(2, 3)]);
        trip_and_tick(&mut app);
        let slots = crate::chest::chest_slots(&app.world_chests, idx).unwrap();
        assert_eq!(slots[0].count, 3, "the dirt is untouched");
        assert!(app.items.is_empty(), "no drop from a mode -1 roll");
    }

    /// W4-f11 fidelity port (research-71 §3b.1): `TryAddingToEmptySlot`'s
    /// `PlaySound(7)` (`Wiring.cs:2848`) — the empty-slot hopper fill draws
    /// `Next(-10, 11)` (`LegacySoundPlayer.cs:725`), and every successful
    /// `TryToPutItemInChest` then runs `VisualizeChestTransfer` →
    /// `Spawn_ItemTransfer` (`ParticleOrchestrator.cs:2695-2697`:
    /// `Next(60, 80)` + two `NextDouble`s) on the UpdateWorldGen stream:
    /// 4 draws on the empty-slot fill, 3 on the stack-merge and coin arms.
    #[test]
    fn w4_f11_the_hopper_empty_slot_fill_draws_the_case7_pitch() {
        use tr_core::unified_random::UnifiedRandom;
        // Empty chest → the dirt drop enters via the empty-slot arm.
        let key = crate::app::RngKey::UpdateWorldGen;
        let mut app = app_with(21, 0, 0);
        // F-12: the case-7 pitch rides `UpdateWorldGen`.
        *app.rngs.stream(key) = UnifiedRandom::new(7);
        let idx = chest_at(&mut app, 10, 20, vec![]);
        app.items.push(crate::item::ItemDrop::new(
            2, 5, 0, 10.0 * 16.0 + 16.0, 20.0 * 16.0 + 16.0, 0.0, 0.0, 0.0,
        ));
        let mut witness = UnifiedRandom::new(7);
        let _ = witness.next_range(-10, 11);
        let _ = witness.next_range(60, 80);
        let _ = witness.next_double();
        let _ = witness.next_double();
        trip_and_tick(&mut app);
        let slots = crate::chest::chest_slots(&app.world_chests, idx).unwrap();
        assert!(slots.iter().any(|s| s.kind == 2 && s.count == 5), "the dirt landed");
        assert_eq!(
            app.rngs.stream(key).peek(),
            witness.peek(),
            "the case-7 pitch + 3 VisualizeChestTransfer draws (empty-slot fill)"
        );
        assert!(
            app.world_chests[idx].eating_animation_time >= 70,
            "AskForChestToEatItem sets the eat timer to Next(60, 80) + 10"
        );
        // The stack-merge arm plays no cue, but still runs the transfer
        // particle's 3 draws (`Next(60, 80)` + two `NextDouble`s).
        let before = app.rngs.stream(key).peek();
        let _ = witness.next_range(60, 80);
        let _ = witness.next_double();
        let _ = witness.next_double();
        app.items.push(crate::item::ItemDrop::new(
            2, 3, 0, 10.0 * 16.0 + 16.0, 20.0 * 16.0 + 16.0, 0.0, 0.0, 0.0,
        ));
        // Drain the 60-tick hopper cooldown, then re-hit.
        for _ in 0..60 {
            update_wiring(&mut app, 1.0 / 60.0);
        }
        trip_and_tick(&mut app);
        let slots = crate::chest::chest_slots(&app.world_chests, idx).unwrap();
        assert!(slots.iter().any(|s| s.kind == 2 && s.count == 8), "the merge ran");
        assert_ne!(app.rngs.stream(key).peek(), before, "the merge advanced the stream");
        assert_eq!(
            app.rngs.stream(key).peek(),
            witness.peek(),
            "the stack merge draws the 3 transfer-particle draws"
        );
        // The coin arm also runs the 3 transfer draws (no cue).
        let before = app.rngs.stream(key).peek();
        let _ = witness.next_range(60, 80);
        let _ = witness.next_double();
        let _ = witness.next_double();
        app.items.push(crate::item::ItemDrop::new(
            71, 4, 0, 10.0 * 16.0 + 16.0, 20.0 * 16.0 + 16.0, 0.0, 0.0, 0.0,
        ));
        for _ in 0..60 {
            update_wiring(&mut app, 1.0 / 60.0);
        }
        trip_and_tick(&mut app);
        let slots = crate::chest::chest_slots(&app.world_chests, idx).unwrap();
        assert!(slots.iter().any(|s| s.kind == 71 && s.count == 4), "the coins landed");
        assert_ne!(app.rngs.stream(key).peek(), before, "the coin arm advanced the stream");
        assert_eq!(
            app.rngs.stream(key).peek(),
            witness.peek(),
            "the coin arm draws the 3 transfer-particle draws"
        );
    }

    /// W4-f11 port (research-71 §3b.3): `Utils.CoinsSplit`
    /// (`Utils.cs:1081-1093`) — 1234567 copper → [67, 45, 23, 1]
    /// (platinum 1, gold 23, silver 45, copper 67).
    #[test]
    fn w4_f11_coins_split_matches_the_csharp_denominations() {
        assert_eq!(coins_split(1_234_567), [67, 45, 23, 1]);
        assert_eq!(coins_split(0), [0, 0, 0, 0]);
        assert_eq!(coins_split(100), [0, 1, 0, 0]);
        assert_eq!(coins_split(1_000_000), [0, 0, 0, 1]);
    }

    /// W4-f11 port (research-71 §3b.3), re-pointed at the kept `hopper_pull`
    /// body: the grab rect is 192×192 centred on `(ax*16+16, ay*16+16)`
    /// (`Wiring.cs:2741`, `HopperGrabHitboxSize` at `:75`; `Utils.CenteredRectangle`
    /// at `Utils.cs:961-964` floors the top-left). Anchor (10, 20) → centre (176, 336), box
    /// [80, 272) × [240, 432); the strict-`<` test excludes the touching edge.
    #[test]
    fn w4_f11_the_hopper_grab_rect_is_192_centred() {
        let (cx, cy) = (10.0 * 16.0 + 16.0, 20.0 * 16.0 + 16.0);
        assert_eq!((cx - 96.0, cy - 96.0), (80.0, 240.0), "the floored top-left");
        // The WorldItem hitbox is 16×16 (`WorldItem.cs:138`; `item::SIZE`), so
        // a drop at x 258 spans [258, 274) inside the [80, 272) box; the last
        // intersecting top-left x is 271.
        // Width-sensitive probe at the box's left edge: a 16×16 drop at x 66
        // spans [66, 82) and intersects [80, 272) — a 14-wide drop would end
        // at 80 and miss the strict-`<` test.
        let mut app = app_with(21, 0, 0);
        let idx = chest_at(&mut app, 10, 20, vec![]);
        app.items.push(crate::item::ItemDrop::new(
            2, 5, 0, 66.0, 330.0, 0.0, 0.0, 0.0,
        ));
        trip_and_tick(&mut app);
        assert_eq!(app.items[0].count, 0, "the 16-px drop at x 66 intersects [80, 272)");
        let slots = crate::chest::chest_slots(&app.world_chests, idx).unwrap();
        assert!(slots.iter().any(|s| s.kind == 2 && s.count == 5));
        let mut app = app_with(21, 0, 0);
        let idx = chest_at(&mut app, 10, 20, vec![]);
        app.items.push(crate::item::ItemDrop::new(
            2, 5, 0, 258.0, 330.0, 0.0, 0.0, 0.0,
        ));
        trip_and_tick(&mut app);
        assert_eq!(app.items[0].count, 0, "the inside-edge drop was grabbed");
        let slots = crate::chest::chest_slots(&app.world_chests, idx).unwrap();
        assert!(slots.iter().any(|s| s.kind == 2 && s.count == 5));
        // At x 272 the drop's left edge touches the box's right edge — the
        // strict-`<` `Rectangle.Intersects` refuses (474bc8b5's rule).
        let mut app = app_with(21, 0, 0);
        let idx = chest_at(&mut app, 10, 20, vec![]);
        app.items.push(crate::item::ItemDrop::new(
            2, 5, 0, 272.0, 330.0, 0.0, 0.0, 0.0,
        ));
        trip_and_tick(&mut app);
        assert_eq!(app.items[0].count, 5, "the touching-edge drop stays out");
        let slots = crate::chest::chest_slots(&app.world_chests, idx).unwrap();
        assert!(slots.iter().all(|s| s.count == 0), "the chest stayed empty");
    }

    /// W4-f11 port (research-71 §3b.3), re-pointed at `hopper_pull`: the
    /// locked gate (`Wiring.cs:2732`, `Chest.IsLocked`) — a golden chest
    /// (frameX 72, `Chest.cs:301-313`) refuses the grab; the drop stays.
    #[test]
    fn w4_f11_a_locked_chest_refuses_the_hopper() {
        let mut app = app_with(21, 0, 0);
        let idx = chest_at(&mut app, 10, 20, vec![]);
        // Lock the anchor tile (72 % 36 == 0 keeps the anchor at (10, 20)).
        let i = app.world.index(10, 20);
        app.world.tiles[i].frame_x = 72;
        app.items.push(crate::item::ItemDrop::new(
            2, 5, 0, 10.0 * 16.0 + 16.0, 20.0 * 16.0 + 16.0, 0.0, 0.0, 0.0,
        ));
        trip_and_tick(&mut app);
        assert_eq!(app.items[0].count, 5, "the locked chest kept the drop out");
        let slots = crate::chest::chest_slots(&app.world_chests, idx).unwrap();
        assert!(slots.iter().all(|s| s.count == 0), "nothing entered");
    }

    /// Re-route the fixture's red wire around the anchor cell (10, 20) so
    /// ONLY the far cell (11, 21) is wired: 8→9 (row 20), up to row 19,
    /// across to column 11, down to (11, 21). The non-anchor witnesses hit
    /// the device through its bottom-right / centre cell alone.
    fn wire_only_far_cell(app: &mut App) {
        app.world.wires.set(10, 20, tr_core::wiring::WireColor::Red, false);
        for (x, y) in [(9, 19), (10, 19), (11, 19), (11, 20), (11, 21)] {
            app.world.wires.set(x, y, tr_core::wiring::WireColor::Red, true);
        }
    }

    /// W4-f11 port (research-71 §3b.3), re-pointed at `hopper_pull`: the 2×2
    /// anchor (`Wiring.cs:2723-2730`) — hitting the bottom-right chest cell
    /// (11, 21) with frameX/Y 18 (both mod-36 non-zero) resolves the anchor
    /// (10, 20) and pulls into THAT chest.
    #[test]
    fn w4_f11_the_hopper_resolves_its_2x2_anchor() {
        let mut app = app_with(21, 0, 0);
        let idx = chest_at(&mut app, 10, 20, vec![]);
        // The bottom-right chest cell — the only wired device cell.
        let i = app.world.index(11, 21);
        app.world.tiles[i] = Tile { kind: 21, frame_x: 18, frame_y: 18, ..Default::default() };
        app.world.tiles[i].flags |= FLAG_ACTIVE;
        wire_only_far_cell(&mut app);
        app.items.push(crate::item::ItemDrop::new(
            2, 5, 0, 10.0 * 16.0 + 16.0, 20.0 * 16.0 + 16.0, 0.0, 0.0, 0.0,
        ));
        trip_and_tick(&mut app);
        assert_eq!(app.items[0].count, 0, "the non-anchor hit pulled the drop");
        let slots = crate::chest::chest_slots(&app.world_chests, idx).unwrap();
        assert!(slots.iter().any(|s| s.kind == 2 && s.count == 5), "the anchor chest took it");
    }

    /// W4-f11 port (research-71 §3b.3), re-pointed at `extractinator_roll`:
    /// the 3×3 anchor (`Wiring.cs:2636-2639`) — hitting the centre cell
    /// (11, 21) with frameX/Y 18 resolves (10, 20) (`18 % 54 / 18 == 1`);
    /// the kind rides the request (the 642 chlorophyte variant runs too):
    /// the 642 sub-case feeds a mode-3 moss input (4354) so it reaches the
    /// `ExtractinatorHelper.cs:194-244` `num6 != -1 && block == 642` branch —
    /// seed 18 rolls Next(0,10)==1 then Next(0,5)==0 → 4354 (Lava Moss),
    /// whereas kind 219 can only roll the common set 4349-4353 (`:245-268`).
    /// Poop Block (5395, mode 4) always yields (the seed roll or the dirt
    /// fallback, `ExtractinatorHelper.cs:269-288`), so the consume is
    /// draw-independent.
    #[test]
    fn w4_f11_the_extractinator_resolves_its_3x3_anchor_and_kind() {
        let mut app = app_with(219, 0, 0);
        // Move the device to the centre cell (11, 21); anchor → (10, 20).
        let old = app.world.index(10, 20);
        app.world.tiles[old] = Tile::default();
        let i = app.world.index(11, 21);
        app.world.tiles[i] = Tile { kind: 219, frame_x: 18, frame_y: 18, ..Default::default() };
        app.world.tiles[i].flags |= FLAG_ACTIVE;
        wire_only_far_cell(&mut app);
        let idx = chest_at(&mut app, 12, 20, vec![slot(5395, 3)]);
        trip_and_tick(&mut app);
        let slots = crate::chest::chest_slots(&app.world_chests, idx).unwrap();
        assert_eq!(slots[0].count, 2, "the non-anchor hit consumed one input");
        assert!(!app.items.is_empty(), "the roll spawned a drop");
        // The chlorophyte variant (642) rides its own kind through the seam:
        // a mode-3 moss input (4354) reaches the 642-only branch
        // (`ExtractinatorHelper.cs:194-244`); seed 18 rolls Next(0,10)==1 →
        // Next(0,5)==0 → 4354 Lava Moss (kind 219 only rolls 4349-4353).
        let mut app = app_with(642, 0, 0);
        *app.rngs.stream(crate::app::RngKey::UpdateWorldGen) =
            tr_core::UnifiedRandom::new(18);
        let idx = chest_at(&mut app, 12, 20, vec![slot(4354, 3)]);
        trip_and_tick(&mut app);
        let slots = crate::chest::chest_slots(&app.world_chests, idx).unwrap();
        assert_eq!(slots[0].count, 2, "the 642 arm ran");
        assert!(
            app.items.iter().any(|d| d.kind == 4354),
            "the 642-only rare moss branch yielded 4354 (Lava Moss)"
        );
    }

    /// W4-f11 port (research-71 §3b.3), re-pointed at the e20 request seam:
    /// the switch track's `CheckMech(5)` (`Wiring.cs:1748-1753`) blocks an
    /// immediate re-hit, and AFTER expiry the flip runs again (the e20 core
    /// witness pins the refusal only — this pins the post-expiry re-fire).
    #[test]
    fn w4_f11_the_switch_track_flips_and_the_cooldown_gates_the_rehit() {
        let mut app = app_with(314, 1, 5);
        trip_and_tick(&mut app);
        assert_eq!(app.world.tile_frame_x(10, 20), 5, "front took the back");
        assert_eq!(app.world.tile_frame_y(10, 20), 1, "back took the front");
        // The mech is queued (5 ticks) — an immediate re-trip is refused.
        trip_and_tick(&mut app);
        assert_eq!(app.world.tile_frame_x(10, 20), 5, "the cooldown blocked the re-flip");
        // Drain the cooldown, then re-trip — the flip runs again.
        for _ in 0..5 {
            update_wiring(&mut app, 1.0 / 60.0);
        }
        trip_and_tick(&mut app);
        assert_eq!(app.world.tile_frame_x(10, 20), 1, "after the cooldown the flip runs again");
        assert_eq!(app.world.tile_frame_y(10, 20), 5);
    }

    /// W4-f11 port (research-71 §3b.3), re-pointed at `hopper_pull`'s drain
    /// gate: `CheckMech(60)` (`Wiring.cs:2732`) refuses an immediate re-hit;
    /// after 60 ticks the pull runs again.
    #[test]
    fn w4_f11_the_hopper_cooldown_gates_the_rehit() {
        let mut app = app_with(21, 0, 0);
        let idx = chest_at(&mut app, 10, 20, vec![]);
        app.items.push(crate::item::ItemDrop::new(
            2, 5, 0, 10.0 * 16.0 + 16.0, 20.0 * 16.0 + 16.0, 0.0, 0.0, 0.0,
        ));
        trip_and_tick(&mut app);
        assert_eq!(app.items[0].count, 0, "the first pull ran");
        // A second drop arrives inside the 60-tick window — refused.
        app.items.push(crate::item::ItemDrop::new(
            2, 7, 0, 10.0 * 16.0 + 16.0, 20.0 * 16.0 + 16.0, 0.0, 0.0, 0.0,
        ));
        trip_and_tick(&mut app);
        assert_eq!(app.items[1].count, 7, "the cooldown blocked the second pull");
        // Drain the cooldown — the same drop now enters.
        for _ in 0..60 {
            update_wiring(&mut app, 1.0 / 60.0);
        }
        trip_and_tick(&mut app);
        assert_eq!(app.items[1].count, 0, "after the cooldown the pull runs again");
        let slots = crate::chest::chest_slots(&app.world_chests, idx).unwrap();
        let dirt: u32 = slots.iter().filter(|s| s.kind == 2).map(|s| s.count).sum();
        assert_eq!(dirt, 12, "both drops landed");
    }

    /// W4-e20 research-71 §6 census — the hopper INPUT side is COMPLETE as
    /// the ground-item scan: C# `Wiring.Hopper` (`Wiring.cs:2718-2759`) has
    /// NO chest-above / container-input arm — its only input is the
    /// `Main.item[400]` walk inside the 192×192 grab box (`:2744-2754`),
    /// which `hopper_pull` ports verbatim. A drop resting ABOVE the chest
    /// (outside the tile, inside the box) is pulled exactly like one at the
    /// centre — the input is the box, not chest adjacency. The
    /// `IsHopperInRangeOf` helper (`:2690-2716`, the `WireState::any`
    /// consumer) is the MP-only reservation gate (`WorldItem.cs:237-247`:
    /// `Main.netMode != 0` guards the whole arm) — SP-discarded, recorded.
    #[test]
    fn dw_e20_the_hopper_input_is_the_grab_box_not_chest_adjacency() {
        let mut app = app_with(21, 0, 0);
        let idx = chest_at(&mut app, 10, 20, vec![]);
        // A drop one tile ABOVE the chest's top edge — y = 20*16 − 14 = 306,
        // box rows [240, 432): well inside, no chest contact.
        app.items.push(crate::item::ItemDrop::new(
            2, 4, 0, 10.0 * 16.0 + 8.0, 20.0 * 16.0 - 14.0, 0.0, 0.0, 0.0,
        ));
        trip_and_tick(&mut app);
        assert_eq!(app.items[0].count, 0, "the above-chest drop was grabbed");
        let slots = crate::chest::chest_slots(&app.world_chests, idx).unwrap();
        assert!(slots.iter().any(|s| s.kind == 2 && s.count == 4));
        // A second chest stacked directly ABOVE the hopper chest contributes
        // NOTHING — there is no container-input arm in the C# (the scan reads
        // only `Main.item`, never another chest's slots).
        let above = chest_at(&mut app, 10, 18, vec![slot(3, 50)]);
        for _ in 0..60 {
            update_wiring(&mut app, 1.0 / 60.0);
        }
        trip_and_tick(&mut app);
        let slots = crate::chest::chest_slots(&app.world_chests, above).unwrap();
        assert_eq!(slots[0].count, 50, "the chest above is untouched — no input arm");
        let slots = crate::chest::chest_slots(&app.world_chests, idx).unwrap();
        let stone: u32 = slots.iter().filter(|s| s.kind == 3).map(|s| s.count).sum();
        assert_eq!(stone, 0, "nothing transferred chest-to-chest");
    }

    /// W4-f11 port (research-71 §3b.3), re-pointed at `extractinator_roll`'s
    /// drain gate: `CheckMech(60)` (`Wiring.cs:2561`) refuses an immediate
    /// re-hit; after 60 ticks the roll runs again. Poop Block (mode 4) always
    /// yields, so the consume count is draw-independent.
    #[test]
    fn w4_f11_the_extractinator_cooldown_gates_the_rehit() {
        let mut app = app_with(219, 0, 0);
        let idx = chest_at(&mut app, 12, 20, vec![slot(5395, 3)]);
        trip_and_tick(&mut app);
        let slots = crate::chest::chest_slots(&app.world_chests, idx).unwrap();
        assert_eq!(slots[0].count, 2, "the first roll consumed one");
        trip_and_tick(&mut app);
        let slots = crate::chest::chest_slots(&app.world_chests, idx).unwrap();
        assert_eq!(slots[0].count, 2, "the cooldown blocked the second roll");
        for _ in 0..60 {
            update_wiring(&mut app, 1.0 / 60.0);
        }
        trip_and_tick(&mut app);
        let slots = crate::chest::chest_slots(&app.world_chests, idx).unwrap();
        assert_eq!(slots[0].count, 1, "after the cooldown the roll runs again");
    }

    /// W4-d13 — the geyser device-shot chain end to end (`Wiring.cs:3167-3201`
    /// → the 654 row `Projectile.cs:7066-7079`): the trip fires the
    /// column with the C#'s 20 dmg / 2 knockback / ±8 velocity, the spawn
    /// carries the aiStyle-126 row (30x30, penetrate -1, trap, alpha 255),
    /// and the stock `friendly = true; hostile = true;` pair (`:7075-7076`)
    /// is written by the spawn seam (c2936; the old witness pinned
    /// `friendly = false`). Cross-file note: the `Damage()` player-contact
    /// dispatch (`projectile.rs:48748`) must still route friendly+hostile
    /// rows by `hostile` for the EVP hurt to land.
    #[test]
    fn w4_d13_the_geyser_trip_spawns_the_hostile_column() {
        // The up variant (frameX 0 → column 0 < 2): the jet at
        // ((num2+1)*16, j*16) with vy -8.
        let mut app = app_with(443, 0, 0);
        trip_and_tick(&mut app);
        let cols: Vec<_> = app
            .projectiles
            .slots()
            .iter()
            .filter(|p| p.active && p.kind == crate::projectile::GEYSER_TRAP)
            .collect();
        assert_eq!(cols.len(), 1, "the geyser fires one column");
        let c = cols[0];
        assert_eq!(c.damage, 20, "the C# damage");
        assert_eq!(c.knock_back, 2.0, "the C# knockback");
        assert_eq!(c.vel, glam::Vec2::new(0.0, -8.0), "the up jet");
        assert_eq!((c.w, c.h), (30.0, 30.0), "the row box");
        assert_eq!(c.penetrate, -1, "the column pierces");
        assert!(c.trap, "the trap flag");
        assert_eq!(c.alpha, 255);
        assert!(c.friendly, "C# type 654 sets friendly = true (Projectile.cs:7075)");
        assert!(c.hostile, "C# type 654 sets hostile = true (Projectile.cs:7076)");
        // The down variant (frameX 72 → column 2): vy +8, one row lower.
        let mut down = app_with(443, 72, 0);
        trip_and_tick(&mut down);
        let d = down
            .projectiles
            .slots()
            .iter()
            .find(|p| p.active && p.kind == crate::projectile::GEYSER_TRAP)
            .expect("the down column");
        assert_eq!(d.vel, glam::Vec2::new(0.0, 8.0), "the down jet");
        assert!(
            d.friendly && d.hostile,
            "the C# friendly+hostile pair holds for the down variant"
        );
    }

    /// W4-f11 (4) (fold-133) — `ConsumeItem`'s forward scan
    /// (`Player.cs:9338-9360`): the FIRST matching carry cell drains one; a
    /// zeroed cell turns to air. The coin/ammo slots ride after the 50 carry
    /// slots.
    #[test]
    fn w4_f11_consume_one_takes_the_first_matching_cell() {
        use crate::item::{EMPTY_SLOT, ItemSlot};
        let mut inv = [EMPTY_SLOT; crate::item::INV];
        let mut equip = crate::inv::EquipSlots::empty();
        inv[3] = ItemSlot { kind: 530, name: "", count: 2, prefix: 0 };
        inv[7] = ItemSlot { kind: 530, name: "", count: 5, prefix: 0 };
        assert!(consume_one(&mut inv, &mut equip, 530));
        assert_eq!(inv[3].count, 1, "the first cell drained one");
        assert_eq!(inv[7].count, 5, "the later cell untouched");
        assert!(consume_one(&mut inv, &mut equip, 530));
        assert_eq!(inv[3].kind, 0, "the drained cell turned to air");
        assert!(consume_one(&mut inv, &mut equip, 530));
        assert_eq!(inv[7].count, 4, "the scan moved to the next cell");
        // An empty stock refuses.
        let mut empty = [EMPTY_SLOT; crate::item::INV];
        assert!(!consume_one(&mut empty, &mut equip, 530));
    }

    /// W4-f11 (4) (fold-133) — the mass operation's bill
    /// (`Wiring.cs:437-452`): the placed channels consume the wire stock;
    /// the single-player fold runs the `ConsumeItem` loops directly (no
    /// msg-110 round trip).
    #[test]
    fn w4_f11_the_mass_operation_bills_the_placed_channels() {
        use crate::app::flow::front_flow_tests::flow_app;
        use tr_core::tile::{Tile, FLAG_ACTIVE};
        let mut app = flow_app(None, vec![], vec![]);
        app.world = tr_core::world::World::new("t".into(), 40, 40);
        app.player = Some(crate::player::Player::spawn(&app.world));
        // A stone row at y=19 for the walk.
        for x in 5..=15 {
            let i = app.world.index(x, 19);
            app.world.tiles[i] = Tile { kind: 1, ..Default::default() };
            app.world.tiles[i].flags |= FLAG_ACTIVE;
        }
        app.inventory[0] = crate::item::ItemSlot { kind: 530, name: "", count: 10, prefix: 0 };
        let mode = tr_core::smart_cursor::multi_tool_mode::RED
            | tr_core::smart_cursor::multi_tool_mode::BLUE;
        mass_wire_operation(&mut app, (10, 19), (10, 19), mode, crate::app::RngKey::UpdatePlayers, true);
        assert!(app.world.wires.get(10, 19, tr_core::wiring::WireColor::Red));
        assert!(app.world.wires.get(10, 19, tr_core::wiring::WireColor::Blue));
        assert_eq!(app.inventory[0].count, 8, "two channels billed two wires");
    }

    /// A05-0064 / `Wiring.cs:3437-3500` (`MassWireOperationStep`): each emitted
    /// edit sends `NetMessage.SendData(17, -1, -1, null, b14, pt.X, pt.Y)`.
    /// The single-tool 17s and the client's `109` arm are covered by
    /// `editing::wiring::tests::a09_0034_wiring_tools_send_17_and_109`; this
    /// pins the host's own local 3625 apply: the emitted edits are broadcast
    /// as `S2c::TileEdit` on the Host arm (a client never reaches the local
    /// apply; SP `Off` sends nothing).
    #[test]
    fn a05_0064_host_local_mass_wire_operation_broadcasts_17_edits() {
        let src = include_str!("wiring.rs");
        let body = &src[..src.find("#[cfg(test)]").expect("test module")];
        let start = body.find("pub(crate) fn mass_wire_operation(").expect("mass fn");
        let f = &body[start..];
        let edit_loop = f.find("for (kind, x, y) in edits {").expect("edit loop");
        let tail = &f[edit_loop..];
        let audio = tail
            .find("let _ = app.audio.play_place_sound(")
            .expect("audio replay");
        let host_gate = tail
            .find("if let crate::app::NetRole::Host(server) = &app.net {")
            .expect("host gate");
        let broadcast = tail
            .find("server.broadcast(&crate::net::S2c::TileEdit(crate::net::TileEdit {")
            .expect("17 broadcast");
        assert!(host_gate < broadcast, "the 17 broadcast is Host-gated");
        assert!(broadcast < audio, "the broadcast rides the edit replay loop");
        // The host arm still applies the local edit and bills the stock.
        let mut app = flow_app(None, vec![], vec![]);
        app.world = tr_core::world::World::new("t".into(), 40, 40);
        app.player = Some(crate::player::Player::spawn(&app.world));
        let i = app.world.index(10, 19);
        app.world.tiles[i].kind = 1;
        app.world.tiles[i].flags |= FLAG_ACTIVE;
        app.inventory[0] = crate::item::ItemSlot { kind: 530, name: "", count: 4, prefix: 0 };
        app.net = crate::app::NetRole::Host(crate::net::Server::start(0, String::new()).unwrap());
        let mode = tr_core::smart_cursor::multi_tool_mode::RED
            | tr_core::smart_cursor::multi_tool_mode::BLUE;
        mass_wire_operation(&mut app, (10, 19), (10, 19), mode, crate::app::RngKey::UpdatePlayers, true);
        assert!(app.world.wires.get(10, 19, tr_core::wiring::WireColor::Red));
        assert!(app.world.wires.get(10, 19, tr_core::wiring::WireColor::Blue));
        assert_eq!(app.inventory[0].count, 2, "two channels billed on the host");
    }

    /// c2932 — `Item.DropCache` casts its position to int before the
    /// obsolete `NewItem` rect overload (`Item.cs:450-469`: `NewItem(reason,
    /// (int)pos.X, (int)pos.Y, (int)spread.X, (int)spread.Y, t, num2)` →
    /// `new Vector2(X + Width / 2, Y + Height / 2)`, `:41843`; `Wiring.cs:3407-
    /// 3409` passes `master.Center`). The wire drop's centre is the TRUNCATED
    /// player centre, not the fractional f32 one.
    #[test]
    fn c2932_drop_cache_truncates_the_centre_to_int() {
        use crate::app::flow::front_flow_tests::flow_app;
        use tr_core::tile::{Tile, FLAG_ACTIVE};
        let mut app = flow_app(None, vec![], vec![]);
        app.world = tr_core::world::World::new("t".into(), 40, 40);
        let mut p = crate::player::Player::spawn(&app.world);
        p.x = 100.6;
        p.y = 200.7;
        app.player = Some(p);
        let (cx, cy) = app.player.as_ref().unwrap().center();
        assert_ne!(cx.fract(), 0.0, "the fixture centre is fractional");
        assert_ne!(cy.fract(), 0.0, "the fixture centre is fractional");
        let i = app.world.index(10, 19);
        app.world.tiles[i] = Tile { kind: 1, ..Default::default() };
        app.world.tiles[i].flags |= FLAG_ACTIVE;
        app.world.wires.set(10, 19, tr_core::wiring::WireColor::Red, true);
        let mode = tr_core::smart_cursor::multi_tool_mode::RED
            | tr_core::smart_cursor::multi_tool_mode::CUTTER;
        mass_wire_operation(&mut app, (10, 19), (10, 19), mode, crate::app::RngKey::UpdatePlayers, true);
        let drop = app
            .items
            .iter()
            .find(|d| d.kind == 530)
            .expect("the cut wire drops");
        assert_eq!(
            drop.center(),
            Vec2::new((cx as i32) as f32, (cy as i32) as f32),
            "the C# DropCache truncates (int)pos.X / (int)pos.Y"
        );
    }


    /// c25073/c25074 — the mass step calls the `WorldGen.Place*`/`Kill*`
    /// sites (`Wiring.cs:3436-3498`), whose `PlaySound(0, i*16, j*16)`
    /// (`WorldGen.cs:58604`/`:58615`/`:58704`/`:58715`) and five type-50
    /// dusts per Kill* (`:58621-58624`/`:58721-58724`) ride `Main.rand` on
    /// the caller's stage stream.
    #[test]
    fn c25073_the_mass_cut_plays_dig_and_spawns_five_dust() {
        use crate::app::flow::front_flow_tests::flow_app;
        use tr_core::tile::{Tile, FLAG_ACTIVE};
        let mut app = flow_app(None, vec![], vec![]);
        app.world = tr_core::world::World::new("t".into(), 40, 40);
        app.player = Some(crate::player::Player::spawn(&app.world));
        let mut l = crate::sound::Listener {
            camera_center: (0.0, 0.0),
            sound_volume: 1.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        };
        l.camera_center = (10.0 * tr_core::TILE_PX, 19.0 * tr_core::TILE_PX);
        app.audio.set_listener(l);
        let i = app.world.index(10, 19);
        app.world.tiles[i] = Tile { kind: 1, ..Default::default() };
        app.world.tiles[i].flags |= FLAG_ACTIVE;
        app.world.wires.set(10, 19, tr_core::wiring::WireColor::Red, true);
        let mode = tr_core::smart_cursor::multi_tool_mode::RED
            | tr_core::smart_cursor::multi_tool_mode::CUTTER;
        let before = app.rngs.stream(crate::app::RngKey::UpdatePlayers).peek();
        mass_wire_operation(&mut app, (10, 19), (10, 19), mode, crate::app::RngKey::UpdatePlayers, true);
        let dust = app.dust.slots().iter().filter(|d| d.active).count();
        assert_eq!(dust, 5, "KillWire's five type-50 puffs");
        let after = app.rngs.stream(crate::app::RngKey::UpdatePlayers).peek();
        assert_ne!(before, after, "the Dig-0 + dust draws hit the stage stream");
    }

    /// W4-f11 — the d13 activation contract's composition (research/235):
    /// the Grand Design's kite Kill passes the RAW ToolMode (the Actuator
    /// bit NOT stripped — `Projectile.cs:73343`; only the 3625 click arm masks,
    /// `Player.cs:47400-47410`) and the `UpdateProjectiles` stage stream (the
    /// Kill runs inside that swap, `Main.cs:17775`). The apply places the
    /// actuator alongside the wire and bills both stocks. WRITTEN NOT RUN.
    #[test]
    fn w4_f11_the_kite_apply_keeps_the_actuator_bit_and_the_proj_stream() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = tr_core::world::World::new("t".into(), 40, 40);
        app.player = Some(crate::player::Player::spawn(&app.world));
        for x in 5..=15 {
            let i = app.world.index(x, 19);
            app.world.tiles[i] = tr_core::tile::Tile { kind: 1, ..Default::default() };
            app.world.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        app.inventory[0] = crate::item::ItemSlot { kind: 530, name: "", count: 10, prefix: 0 };
        app.inventory[1] = crate::item::ItemSlot { kind: 849, name: "", count: 10, prefix: 0 };
        // The RAW mode: Red + Actuator (the wrench arm would strip it).
        let mode = tr_core::smart_cursor::multi_tool_mode::RED
            | tr_core::smart_cursor::multi_tool_mode::ACTUATOR;
        mass_wire_operation(&mut app, (10, 19), (10, 19), mode, crate::app::RngKey::UpdateProjectiles, true);
        assert!(app.world.wires.get(10, 19, tr_core::wiring::WireColor::Red));
        let t = app.world.tile(10, 19).unwrap();
        assert!(t.flags & tr_core::tile::FLAG_ACTUATOR != 0, "the actuator landed unmasked");
        assert_eq!(app.inventory[0].count, 9, "one wire billed");
        assert_eq!(app.inventory[1].count, 9, "one actuator billed");
    }

    /// A05-0088 — `Wiring.Teleport`'s player loop (`Wiring.cs:3227-3243`)
    /// walks every remote peer too: the host moves the peer's copy, latches
    /// `teleportTime`/`Style`, and broadcasts `65 TeleportEntity` kind 0 for
    /// the peer's slot (`note_teleport_broadcast` bumps its ack counter); a
    /// dead peer is skipped.
    #[test]
    fn a05_0088_pad_walk_moves_remote_peers_and_sends_65() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = tr_core::world::World::new("pads".into(), 64, 64);
        app.net = crate::app::NetRole::Host(crate::net::Server::start(0, String::new()).unwrap());
        // Pad A at (10, 20) is the box [160,208)x[272,320); pad B at (30, 24).
        let mut peer = crate::net::PlayerNet { id: 7, ..Default::default() };
        peer.x = 170.0;
        peer.y = 278.0;
        app.remote_players.insert(7, peer);
        let mut dead = crate::net::PlayerNet { id: 8, ..Default::default() };
        dead.x = 170.0;
        dead.y = 278.0;
        dead.dead = true;
        app.remote_players.insert(8, dead);
        let mut away = crate::net::PlayerNet { id: 9, ..Default::default() };
        away.x = 1000.0;
        away.y = 1000.0;
        app.remote_players.insert(9, away);
        app.wiring
            .push_teleport_event_for_test(((10.0, 20.0), (30.0, 24.0), false));
        update_wiring(&mut app, 1.0 / 60.0);
        // The pad delta: (30-10)*16 = 320 x, (24-20)*16 = 64 y.
        let peer = app.remote_players.get(&7).expect("peer 7");
        assert_eq!((peer.x, peer.y), (490.0, 342.0), "the peer took the pad");
        assert_eq!(peer.teleport_time, 1.0, "Teleport latches teleportTime");
        assert_eq!(peer.teleport_style_id, 0, "pad style 0");
        assert_eq!(
            app.net_unacked_teleports.get(&7),
            Some(&1),
            "the host broadcast 65 kind 0 for the peer slot"
        );
        let dead = app.remote_players.get(&8).expect("peer 8");
        assert_eq!((dead.x, dead.y), (170.0, 278.0), "dead peer is skipped");
        assert_eq!(app.net_unacked_teleports.get(&8), None, "no 65 for the dead peer");
        let away = app.remote_players.get(&9).expect("peer 9");
        assert_eq!((away.x, away.y), (1000.0, 1000.0), "peer off the pads stays");
        assert_eq!(app.net_unacked_teleports.get(&9), None, "no 65 off the pads");
    }

    /// A05-0090 — `WorldGen.BunnyCannonCanFire` (`WorldGen.cs:51236-51251`):
    /// dead (inactive) NPC rows still in `app.npcs` count as FREE slots and
    /// never as type-614 bunnies; four LIVE bunnies still refuse.
    #[test]
    fn a05_0090_bunny_cannon_can_fire_ignores_dead_npc_rows() {
        let mut app = flow_app(None, vec![], vec![]);
        app.npcs.clear();
        let bunny = |hp: i32| {
            let mut n = npc_of(crate::npc::NpcKind::ExplosiveBunny, 100.0, 100.0);
            n.hp = hp;
            n
        };
        // Three live + one dead type-614: only 3 active bunnies, dead slot free.
        app.npcs.push(bunny(10));
        app.npcs.push(bunny(10));
        app.npcs.push(bunny(10));
        app.npcs.push(bunny(0));
        assert!(bunny_cannon_can_fire(&app), "the dead type-614 row is not counted");
        // The fourth live bunny trips the 4-bunny cap.
        app.npcs[3].hp = 10;
        assert!(!bunny_cannon_can_fire(&app), "4 live bunnies refuse the shot");
        // 100 dead rows are 100 free slots (the old count saw 0 free).
        app.npcs.clear();
        for _ in 0..100 {
            app.npcs.push(bunny(0));
        }
        assert!(bunny_cannon_can_fire(&app), "dead rows leave the slots free");
    }

    /// C0620 — the wire cannon's `108` replay (`WorldGen.cs:51112-51227`, the
    /// `fromWire: true` arm: owner = `Main.myPlayer`, `:51220-51225`) and the
    /// shared wiring device spawn (`Projectile.NewProjectile(..., Main.myPlayer)`,
    /// `Wiring.cs:1416`/`:1505`/`:1547`/`:2035`/`:2053`/`:2112`/`:3163`/
    /// `:3198`) carry the local player's slot (`App::local_id`) as `owner`, not
    /// the hardcoded 0; the bunny cannon's `ai1 = owner + 1` agrees with it.
    #[test]
    fn a5_c0620_wiring_spawns_owner_is_local_player() {
        let mut app = flow_app(None, vec![], vec![]);
        app.local_id = 3;
        // ammo 0 = cannonball (162), ammo 2 = bunny cannon (281).
        replay_wired_cannon_shot(&mut app, 10, 10, 0, 0, 50, 2.0);
        replay_wired_cannon_shot(&mut app, 10, 10, 0, 2, 50, 2.0);
        let slots = app.projectiles.slots();
        let ball = slots
            .iter()
            .find(|p| p.active && p.kind == 162)
            .expect("the cannonball spawned");
        assert_eq!(ball.owner, 3, "cannonball owner = Main.myPlayer (local_id)");
        let bunny = slots
            .iter()
            .find(|p| p.active && p.kind == 281)
            .expect("the bunny cannon shot spawned");
        assert_eq!(bunny.owner, 3, "bunny owner = Main.myPlayer (local_id)");
        assert_eq!(bunny.ai[1], 4.0, "ai1 = owner + 1");
        // The shared device spawn (trap emissions / blast device shots):
        // same owner.
        let slot = spawn_device_kind(
            &mut app,
            crate::projectile::BOULDER,
            100.0,
            100.0,
            0.0,
            0.0,
            70,
            10.0,
            0.0,
            0.0,
        )
        .expect("the device projectile spawned");
        assert_eq!(app.projectiles.slots()[slot].owner, 3, "device spawn owner");
    }

    /// C0622 — `Collision.EmptyTile(ignoreTiles: true)` (`Collision.cs:1368-
    /// 1373`): the entity snapshot skips the local ghost/dead player, dead and
    /// ghost peers (`control_flags_b` bit 6), and uses the live player sizes
    /// (`Player.width`/`height`, `PlayerNet::hitbox` with the mount override).
    #[test]
    fn a5_c0622_entity_boxes_filter_ghost_dead_and_use_live_hitboxes() {
        let w = world();
        let mut p = crate::player::Player::spawn(&w);
        p.x = 10.0;
        p.y = 20.0;
        let empty: std::collections::HashMap<u32, crate::net::PlayerNet> =
            std::collections::HashMap::new();
        p.ghost = true;
        assert!(
            collect_entity_boxes(Some(&p), &[], &empty).is_empty(),
            "a local ghost does not block the cell"
        );
        p.ghost = false;
        p.dead = true;
        assert!(
            collect_entity_boxes(Some(&p), &[], &empty).is_empty(),
            "the dead local player is filtered"
        );
        p.dead = false;
        p.width = 28.0;
        p.height = 50.0;
        assert_eq!(
            collect_entity_boxes(Some(&p), &[], &empty),
            vec![(10.0, 20.0, 28.0, 50.0)],
            "the local player uses the live width/height"
        );
        // Peers: one live mounted peer (Bat 56 → 20×18 `player_size_override`,
        // `hitbox()` truncates 100.9/200.9), one dead and one ghost peer.
        let mut peers = std::collections::HashMap::new();
        let mut live = crate::net::PlayerNet { id: 1, ..Default::default() };
        live.x = 100.9;
        live.y = 200.9;
        live.mount_type = 56;
        live.control_flags_b.set(7, true);
        peers.insert(1, live);
        let mut dead = crate::net::PlayerNet { id: 2, ..Default::default() };
        dead.x = 100.0;
        dead.y = 200.0;
        dead.dead = true;
        peers.insert(2, dead);
        let mut ghost = crate::net::PlayerNet { id: 3, ..Default::default() };
        ghost.x = 100.0;
        ghost.y = 200.0;
        ghost.control_flags_b.set(6, true);
        peers.insert(3, ghost);
        assert_eq!(
            collect_entity_boxes(None, &[], &peers),
            vec![(100.0, 200.0, 20.0, 18.0)],
            "only the live mounted peer box (peer.hitbox()) is stamped"
        );
    }

    /// C0624 — the wiring fixed stepper caps its kept backlog after the tick
    /// (the port's `FixedStepper::cap_backlog`, same as `world_tick_step`/
    /// `te_step`; `Main.cs:17294-17295` clamps the C# accumulator): sustained
    /// frame times above 8/60 s must not grow the residual past 8 steps.
    #[test]
    fn a5_c0624_wiring_stepper_caps_backlog() {
        let mut app = flow_app(None, vec![], vec![]);
        app.npcs.clear();
        for _ in 0..5 {
            update_wiring(&mut app, 0.25);
        }
        let cap = 8.0 / 60.0;
        let residual = app.wiring_step.residual();
        assert!(
            residual <= cap + 1e-4,
            "the wiring accumulator is capped at 8 steps: {residual} > {cap}"
        );
        assert!(residual > 0.0, "the kept backlog survives the cap");
    }
}
