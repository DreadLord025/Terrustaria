//! The tile-entity simulation pass (`TileEntity.PerformUpdates`, driven from
//! `WorldGen.cs:72278`'s `UpdateWorld`): the logic sensors are the first
//! `RequiresUpdates` half (M7-TE-2). The training dummy's state machine lives
//! in `tr_core::tile_entities` too — its NPC half waits for the roster's
//! `NPCID.TargetDummy` (488) landing with the M4-NPC families.

use crate::app::App;

/// Whether any `RequiresUpdates` tile entity is present: only
/// `TELogicSensor` (`TELogicSensor.cs:165`) and `TETrainingDummy`
/// (`TETrainingDummy.cs:105`) set the flag, so the `UpdateEntities` walk of
/// `TileEntity.PerformUpdates` (`TileEntity.cs:52-60`) is empty otherwise.
fn has_updating_tile_entities(world: &tr_core::world::World) -> bool {
    world.tile_entities.entities().any(|e| {
        matches!(
            &e.data,
            tr_core::tile_entities::TeData::Logic { .. }
                | tr_core::tile_entities::TeData::Dummy(_)
        )
    })
}

/// Fixed 60 Hz TE stepping. The sensors scan their state; the trips fire
/// through `HitSwitch` after the scan (`UpdateEndInternal`'s order), the
/// PlayerAbove trips blocking the teleporter iteration for their hit.
pub(crate) fn update_tile_entities(app: &mut App, dt: f32) {
    // C1055 — `TileEntity.PerformUpdates` (`TileEntity.cs:52-60`) only walks
    // `UpdateEntities` (`RequiresUpdates` = TELogicSensor / TETrainingDummy).
    // A world with neither has an empty pass: keep the fixed-stepper
    // accumulator/catch-up contract but skip building player boxes and the
    // entity/projectile snapshots.
    if !has_updating_tile_entities(&app.world) {
        app.te_step.tick(dt.min(0.25), |_| {});
        app.te_step.cap_backlog();
        return;
    }
    // `TELogicSensor.FillPlayerHitboxes` (`TELogicSensor.cs:71-78`): every
    // active `!dead && !ghost` player's `getRect()` (`Player.cs:42518-42521`
    // = `new Rectangle((int)position.X, (int)position.Y, width, height)`) —
    // the LIVE `p.width`/`p.height`, not the 20×42 constants (mounts shrink
    // the width and boost the height, `player.rs:20601-20635`).
    // F221 c2911: `TETrainingDummy.FillPlayerHitboxes`
    // (`TETrainingDummy.cs:83-91`) filters ONLY `Main.player[i].active` — a
    // dead/ghost player's box still activates a dummy — so that scan keeps
    // its own all-active slice.
    let mut player_boxes: Vec<(i32, i32, i32, i32)> = Vec::new();
    let mut dummy_boxes: Vec<(i32, i32, i32, i32)> = Vec::new();
    if let Some(p) = app.player.as_ref() {
        let live = (p.x as i32, p.y as i32, p.width as i32, p.height as i32);
        if !p.dead && !p.ghost {
            player_boxes.push(live);
        }
        // `Main.player[i].active` only (`TETrainingDummy.cs:87`).
        dummy_boxes.push(live);
    }
    for peer in app.remote_players.values() {
        // Every peer in the map is `Main.player[i].active` (C# runs
        // `Player.Update` for each active slot, so `getRect()`/`dead`/`ghost`
        // are live for remote slots too). `TELogicSensor.FillPlayerHitboxes`
        // (`TELogicSensor.cs:74`): `active && !dead && !ghost` — the peer's
        // `ghost` is bitsByte27 bit 6 (`MessageBuffer.cs:1039`), its `dead` is
        // the synced `Player.dead`. `TETrainingDummy.FillPlayerHitboxes`
        // (`TETrainingDummy.cs:85-87`): `active` ONLY (dead/ghost still count).
        // Both take `player.getRect()` = the live `width`/`height`
        // (`Player.cs:42518-42521`, `ResizeHitbox` `:29450-29465`), which
        // `PlayerNet::hitbox` derives from the synced state (base 20×42, the
        // mount's `PlayerSize` override). F221 c2912 (c26950-c26952).
        let peer_box = peer.hitbox();
        if !peer.dead && !peer.control_flags_b.get(6) {
            player_boxes.push(peer_box);
        }
        dummy_boxes.push(peer_box);
    }
    // The §8.2 door echoes defer past the step (the send-half needs `&mut App`).
    let mut door_echoes: Vec<(u8, i32, i32, i32)> = Vec::new();
    // A05-0082 / A05-0083 — the host TE broadcasts also defer past the step
    // (the send-half is whole-`App`): `20 SendTileSquare` per sensor whose
    // `ChangeState` rewrote its LED, `86 TileEntitySharing` per dummy
    // `Activate`/`Deactivate`, `59 HitSwitch` per sensor trip.
    let mut sensor_tile_squares: Vec<(i16, i16)> = Vec::new();
    let mut tile_entity_sends: Vec<u32> = Vec::new();
    let mut switch_sends: Vec<(i16, i16)> = Vec::new();
    app.te_step.tick(dt.min(0.25), |_| {
        let world = &mut app.world;
        // C1055 — an earlier step of this catch-up frame may have removed the
        // last sensor (`SanityCheck` → `Kill`); the rest of the frame is an
        // empty pass.
        if !has_updating_tile_entities(world) {
            return;
        }
        let day = world.day_time;
        // C1056 — the outer player-box slices are read-only here; borrow them
        // directly instead of cloning two Vecs on every fixed step.
        let boxes = &player_boxes;
        let dummy_player_boxes = &dummy_boxes;
        let wiring = &mut app.wiring;
        // `TileEntity.PerformUpdates` (`TileEntity.cs:52-60`): `UpdateStart`
        // (the sensor boxes, built above) → EVERY TE's `Update` → `UpdateEnd`.
        // `TELogicSensor.Update` ONLY queues its trips (`TELogicSensor.cs:
        // 106-152`); `UpdateEndInternal` (`:82-104`) fires them through
        // `Wiring.HitSwitch`, whose gates read the live entity boxes — so the
        // trip flush and the entity-box stamp come AFTER the training dummies'
        // `Update` (which spawns NPC 488), never before it (c26953/c26954).
        // The pre-dummy snapshot still serves the `Kill` path's `HitSwitch`
        // (`:343-368`), which the C# fires during `Update`.
        let start_boxes = crate::world_sim::wiring::collect_entity_boxes(
            app.player.as_ref(),
            &app.npcs,
            &app.remote_players,
        );
        wiring.set_entity_boxes(start_boxes);
        crate::world_sim::wiring::stamp_wiring_projectiles(
            &mut *wiring,
            &app.projectiles,
        );
        let mut pending = tr_core::tile_entities::scan_logic_sensors(world, wiring, day, boxes);
        // A05-0083 — `ChangeState` (`TELogicSensor.cs:141-144`): the host
        // sends `SendTileSquare(-1, Position.X, Position.Y)` (1×1) for every
        // sensor whose LED/`On` changed.
        sensor_tile_squares.extend(pending.changed.drain(..));
        // A05-0083 — `TELogicSensor.Kill` (`TELogicSensor.cs:364-368`) sends
        // `59 HitSwitch` unconditionally after its `HitSwitch` (no netMode
        // guard: `SendData` returns in SP, goes up from a client, broadcasts
        // on the host).
        switch_sends.extend(pending.kill_hits.drain(..));
        // A05-0083 — `ChangeState` (`TELogicSensor.cs:145-148`): the trip is
        // queued only when `Main.netMode != 1`; a client never runs the
        // sensor's `HitSwitch` locally (the host's `59` replays it there).
        if matches!(app.net, crate::app::NetRole::Client(_)) {
            pending.trips.clear();
        }
        // `TELogicSensor.Kill` (`:338-369`) fires its `HitSwitch` during
        // `Update`, so its switch/door cues drain here, before the dummies.
        drain_wire_sounds(&mut app.audio, wiring, &mut app.rngs);
        // a03-TE3-3 — `TETrainingDummy.Update` (`TETrainingDummy.cs:43-75`),
        // the other `RequiresUpdates` half of `TileEntity.PerformUpdates`,
        // which had no caller. The C# `ClearBoxes` zeroes `npcSlotsFull` every
        // pass (`:36-41`), so the flag starts false; a spawn that hits
        // `Main.maxNPCs` leaves its dummy untied (`:132-136`). The tie check
        // is `!active || type != 488 || ai[0] != Position.X || ai[1] !=
        // Position.Y` (`:47`); the port stores the NPC's stable `uid` in the
        // TE slot and re-checks it here (the compacting `app.npcs` has no
        // stable array slot), with the anchor stamped into `ai[0]`/`ai[1]`
        // below exactly like `Activate` (`:137-138`).
        // A05-0082 — `Deactivate` (`TETrainingDummy.cs:147-157`) broadcasts
        // `86 TileEntitySharing` with the dummy TE's `ID`; remember the tied
        // `(TE id, npc uid)` pairs before the core clears the lost ties.
        let dummy_ties: Vec<(u32, i32)> = world
            .tile_entities
            .entities()
            .filter_map(|e| match &e.data {
                tr_core::tile_entities::TeData::Dummy(npc) if *npc != -1 => {
                    Some((e.id, *npc))
                }
                _ => None,
            })
            .collect();
        let (dummy_spawns, dummy_deactivated) =
            tr_core::tile_entities::update_training_dummies_full(
                world,
                dummy_player_boxes,
                |tie| {
                    app.npcs.iter().any(|n| {
                        n.kind == crate::npc::NpcKind::TargetDummy && n.uid as i32 == tie
                    })
                },
                false,
            );
        // `Deactivate` (`:147-153`): `Main.npc[npc].active = false` — the
        // port's quiet cull (the `despawn_expired` retain, the ghost/style-27
        // convention).
        for tie in dummy_deactivated {
            // A05-0082 — `Deactivate` (`:154-157`): the host broadcasts `86`
            // for this dummy right after clearing its tie.
            if let Some((te_id, _)) = dummy_ties.iter().find(|(_, npc)| *npc == tie) {
                tile_entity_sends.push(*te_id);
            }
            if let Some(n) = app
                .npcs
                .iter_mut()
                .find(|n| n.kind == crate::npc::NpcKind::TargetDummy && n.uid as i32 == tie)
            {
                n.despawn_timer = 0;
                n.net_update = true;
            }
        }
        // `Activate` (`:129-145`): `NPC.NewNPC(Position.X*16+16,
        // Position.Y*16+48, 488, 100)` — the bottom-centre spawn, the anchor
        // copied into `ai[0]`/`ai[1]`, `netUpdate = true`, then the tie id
        // poked back into the entity.
        let ftw = world
            .seeds
            .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
        let mut next_uid = app.next_npc_uid;
        for (px, py) in dummy_spawns {
            // `NPC.NewNPC`'s For-the-Worthy roll (`NPC.cs:81731-81741`:
            // `if (Main.getGoodWorld && Main.rand.Next(3) != 0)`) is the
            // method's FIRST statement — BEFORE `GetAvailableNPCSlot`
            // (`:81742`) and the `Main.maxNPCs` refusal (`:81773`) — so a
            // capped attempt spends the draw too. The TE pass runs inside
            // `WorldGen.UpdateWorld` under the `UpdateWorldGen` swap
            // (`Main.cs:18082-18085`). c26957/c26958.
            if ftw {
                let _ = app
                    .rngs
                    .stream(crate::app::RngKey::UpdateWorldGen)
                    .next_max(3);
            }
            let (w, h) = crate::npc::NpcKind::TargetDummy.size();
            let mut n = crate::npc::Npc::new(
                crate::npc::NpcKind::TargetDummy,
                px as f32 - w * 0.5,
                py as f32 - h,
                1,
                0.0,
            );
            let (ax, ay) = ((px - 16) / 16, (py - 48) / 16);
            let uid = next_uid;
            n.ai[0] = ax as f32; // `:137`
            n.ai[1] = ay as f32; // `:138`
            n.net_update = true; // `:139`
            n.uid = uid;
            // `NPC.GetAvailableNPCSlot` (`NPC.cs:81776-81807`): dead rows are
            // not live occupants and a `CanBeReplacedByOtherNPCs` row is
            // overwritten — `place_new_npc` is the port's exact slot search; a
            // full roster returns `Main.maxNPCs` (`:132-136`), leaving this
            // dummy untied without consuming the uid. C0614.
            if !crate::npc::place_new_npc(&mut app.npcs, n) {
                break;
            }
            next_uid += 1;
            tr_core::tile_entities::set_dummy_npc(world, ax as i16, ay as i16, uid as i32);
            // A05-0082 — `Activate` (`:140-144`): after `npc = num`, the host
            // broadcasts `86` for this dummy's `ID`.
            if let Some(e) = world.tile_entities.get_at(ax as i16, ay as i16) {
                tile_entity_sends.push(e.id);
            }
        }
        app.next_npc_uid = next_uid;
        // `TileEntity.UpdateEnd` (`TileEntity.cs:70-76`): the entity-box
        // snapshot the switch gates read is taken after every TE's `Update`
        // (the dummies spawned above are in it), then the sensor trips fire
        // (`TELogicSensor.cs:85-93`). The parts form: the whole-`app` helper
        // would capture `*app` against the `te_step` borrow.
        let entity_boxes = crate::world_sim::wiring::collect_entity_boxes(
            app.player.as_ref(),
            &app.npcs,
            &app.remote_players,
        );
        wiring.set_entity_boxes(entity_boxes);
        crate::world_sim::wiring::stamp_wiring_projectiles(
            &mut *wiring,
            &app.projectiles,
        );
        // `UpdateEndInternal` (`TELogicSensor.cs:82-95`): each `tripPoint` runs
        // end to end — `Wiring.blockPlayerTeleportationForOneIteration =
        // Item2`, `Wiring.HitSwitch` (its Mech-28 click and the wire flood's
        // door cues play inside that call), then the next trip. The sound
        // cues therefore drain per trip, not all clicks then all doors
        // (c26959). `TileEntity.PerformUpdates` runs from
        // `WorldGen.UpdateWorld` (`WorldGen.cs:72278`) under the
        // `UpdateWorldGen` swap (`Main.cs:18082`), so the pitch draws ride
        // that stream.
        tr_core::tile_entities::flush_logic_sensor_trips(world, wiring, pending, |w, tx, ty| {
            // A05-0083 — `UpdateEndInternal` (`TELogicSensor.cs:89-92`): after
            // each trip's `HitSwitch` the host sends `59 HitSwitch` at the
            // trip anchor.
            switch_sends.push((tx, ty));
            drain_wire_sounds(&mut app.audio, w, &mut app.rngs)
        });
        // The §8.2 echoes: SP discards (the C# `SendData` netMode-0
        // return); the queue must still drain so it never lingers.
        for (n, x, y, d) in app.wiring.take_door_echoes() {
            door_echoes.push((n as u8, x, y, d));
        }
    });
    // A05-0083 — `TELogicSensor.ChangeState` (`TELogicSensor.cs:141-144`):
    // `SendTileSquare(-1, Position.X, Position.Y)` from the host (netMode 2;
    // `send_tile_square_echo` is a host-only no-op in SP/client).
    for (x, y) in sensor_tile_squares {
        app.send_tile_square_echo(x as i32, y as i32, 1, 1);
    }
    // A05-0082 — `TETrainingDummy.Activate`/`Deactivate`
    // (`TETrainingDummy.cs:141-144`/`:154-157`): the host broadcasts `86`
    // `TileEntitySharing` for the dummy TE (host-only; SP `SendData` no-op).
    for id in tile_entity_sends {
        app.sync_tile_entity_net(id);
    }
    for (n, x, y, d) in door_echoes {
        app.send_door_toggle(n, x, y, d);
    }
    // A05-0083 — `TELogicSensor.UpdateEndInternal` (`TELogicSensor.cs:89-92`):
    // the host broadcasts `59 HitSwitch` per trip (SP no-op; trips were
    // cleared on the client role above).
    for (x, y) in switch_sends {
        app.send_hit_switch(x as i32, y as i32);
    }
    app.te_step.cap_backlog();
}

/// Drains the wiring sound queues in emission order: the switch clicks the
/// `HitSwitch` calls queued (Mech-28, `Wiring.cs:339`/`:375`) then the wired
/// doors' open/close cues. Both draws ride the `UpdateWorldGen` stream
/// (`Main.cs:18082-18085`). Called after the scan (a `Kill`'s `HitSwitch`
/// plays during `Update`) and once per `tripPoint` in the `UpdateEnd` flush
/// (`TELogicSensor.cs:85-93`), so the per-trip C# order is kept (c26959).
fn drain_wire_sounds(
    audio: &mut crate::audio::Audio,
    wiring: &mut tr_core::wiring::Wiring,
    rngs: &mut crate::app::rng::NamedRngs,
) {
    for (px, py) in wiring.take_switch_clicks() {
        audio.play_switch_click(
            px as f32,
            py as f32,
            rngs.stream(crate::app::RngKey::UpdateWorldGen),
        );
    }
    // W4-c42 final (§8.4 drain-union finish): the sensor trips' wired
    // door/trapdoor/gate cues ride the SAME UpdateWorldGen stream.
    for (open, px, py) in wiring.take_door_cues() {
        audio.play_door_sound(
            open,
            px as f32,
            py as f32,
            rngs.stream(crate::app::RngKey::UpdateWorldGen),
        );
    }
}

#[cfg(test)]
mod w4_c42_final_tests {
    //! W4-c42 FINAL — the §8.4 drain-union finish: the sensor trips'
    //! wired door cues play on the UpdateWorldGen stream HERE (the site
    //! drained only the switch clicks before — a sensor-tripped door cue
    //! lingered into the next stage's drain). WRITTEN NOT RUN (code-only).

    use super::*;
    use tr_core::tile::{FLAG_ACTIVE, Tile};
    use tr_core::tile_entities::TeKind;
    use tr_core::wiring::WireColor;

    /// A night sensor (423, frameY 18) wired to an open door (11) at
    /// column 14. The world is DAY (the sensor Off); the pass flips the
    /// day flag to night → the sensor trips → the door closes → the close
    /// cue must drain in THIS pass (the queue is empty after), not linger.
    #[test]
    fn c42_the_sensor_trip_drains_its_door_cues_on_the_worldgen_stream() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        let mut w = tr_core::world::World::new("t".into(), 64, 64);
        // The sensor at (10, 20), check = night (frameY 18). The entity's
        // check rides `figure_sensor_state` (the core rig's shape —
        // `place_unchecked` alone stores check 0).
        let i = w.index(10, 20);
        w.tiles[i] = Tile { kind: 423, frame_y: 18, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
        w.tile_entities.place_unchecked(TeKind::LogicSensor, 10, 20);
        let mut tes = std::mem::take(&mut w.tile_entities);
        let initial = tr_core::tile_entities::figure_sensor_state(&mut tes, &w, 10, 20, &[], true);
        w.tile_entities = tes;
        assert!(!initial, "day: the night sensor starts Off");
        // The open door pair at columns 14/15, rows 17-19.
        for row in 0..3i32 {
            for (col, fx) in [(14i32, 0i16), (15, 18)] {
                let k = w.index(col, 17 + row);
                w.tiles[k] = Tile { kind: 11, frame_x: fx, frame_y: (row * 18) as i16, ..Default::default() };
                w.tiles[k].flags |= FLAG_ACTIVE;
            }
        }
        // The red wire line from the sensor along row 20, then UP column
        // 15 into the door's leaf cell (15, 18) — the flood fires
        // `HitWireSingle` on every wired cell it reaches.
        for x in 10..=15 {
            w.wires.set(x, 20, WireColor::Red, true);
        }
        w.wires.set(15, 19, WireColor::Red, true);
        w.wires.set(15, 18, WireColor::Red, true);
        w.day_time = true; // day — the night sensor starts Off
        app.world = w;
        // Night falls: the sensor's state flips, the trip closes the door.
        app.world.day_time = false;
        update_tile_entities(&mut app, 1.0 / 60.0);
        assert_eq!(app.world.tile(14, 18).unwrap().kind, 10, "the door closed");
        // The cue drained HERE (the §8.4 finish) — nothing lingers.
        assert!(app.wiring.take_door_cues().is_empty(), "the close cue drained in-pass");
        // The forced close's echo drained too (the §8.2 SP discard).
        assert!(app.wiring.take_door_echoes().is_empty());
    }

    /// F221 c2910 — `TELogicSensor.FillPlayerHitboxes` (`TELogicSensor.cs:76`)
    /// and `TETrainingDummy.FillPlayerHitboxes` (`TETrainingDummy.cs:87`) use
    /// `player.getRect()` = `new Rectangle((int)position.X, (int)position.Y,
    /// width, height)` (`Player.cs:42518-42521`): the LIVE `p.width`/
    /// `p.height`, not the 20×42 constants. The PlayerAbove sensor's box
    /// starts at `x*16 - 33`, so at `px = x*16 - 44` only a 20px-wide player
    /// overlaps; an 8px mount width misses.
    #[test]
    fn f221_c2910_sensor_and_dummy_boxes_use_live_player_size() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        let mut w = tr_core::world::World::new("t".into(), 64, 64);
        let i = w.index(20, 20);
        w.tiles[i] = Tile {
            kind: 423,
            frame_y: 36, // PlayerAbove (`frameY / 18` = 2)
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        w.tile_entities.place_unchecked(TeKind::LogicSensor, 20, 20);
        let mut tes = std::mem::take(&mut w.tile_entities);
        let _ = tr_core::tile_entities::figure_sensor_state(&mut tes, &w, 20, 20, &[], true);
        w.tile_entities = tes;
        app.world = w;
        let mut p = crate::player::Player::spawn(&app.world);
        p.x = 20.0 * 16.0 - 44.0; // 276: box [276, 276+width) vs [287, 369)
        p.y = 20.0 * 16.0 - 161.0; // 159: box top of PlayerAbove
        p.width = 8.0;
        app.player = Some(p);
        update_tile_entities(&mut app, 1.0 / 60.0);
        assert_eq!(
            app.world.tile(20, 20).unwrap().frame_x,
            0,
            "8px width misses the sensor box"
        );
        app.player.as_mut().unwrap().width = 20.0;
        update_tile_entities(&mut app, 1.0 / 60.0);
        assert_eq!(
            app.world.tile(20, 20).unwrap().frame_x,
            18,
            "20px width reaches into the sensor box"
        );

        // The same live width on the training-dummy scan: the 32×48 box
        // inflated by 1600 starts at `-1280`; at `px = -1290` an 8px-wide
        // player ends at -1282 (no overlap), a 20px player at -1270 does.
        let dummy_world = || {
            let mut w = tr_core::world::World::new("t".into(), 64, 64);
            let i = w.index(20, 30);
            w.tiles[i] = Tile {
                kind: 378,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
            w.tile_entities
                .place_unchecked(TeKind::TrainingDummy, 20, 30);
            w
        };
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = dummy_world();
        let mut p = crate::player::Player::spawn(&app.world);
        p.x = -1290.0;
        p.y = 0.0;
        p.width = 8.0;
        app.player = Some(p);
        update_tile_entities(&mut app, 1.0 / 60.0);
        assert!(
            app.npcs.iter().all(|n| n.kind != crate::npc::NpcKind::TargetDummy),
            "8px width misses the inflated dummy box"
        );
        app.player.as_mut().unwrap().width = 20.0;
        update_tile_entities(&mut app, 1.0 / 60.0);
        assert!(
            app.npcs.iter().any(|n| n.kind == crate::npc::NpcKind::TargetDummy),
            "20px width reaches into the inflated dummy box"
        );
    }

    /// F221 c2911 — `TETrainingDummy.FillPlayerHitboxes`
    /// (`TETrainingDummy.cs:83-91`) takes every `Main.player[i].active`, with
    /// NO `!dead && !ghost` filter (unlike `TELogicSensor.cs:76`): a dead or
    /// ghost player still activates an untied dummy.
    #[test]
    fn f221_c2911_dummy_scan_keeps_dead_and_ghost_active_players() {
        for (dead, ghost) in [(true, false), (false, true)] {
            let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
            let mut w = tr_core::world::World::new("t".into(), 64, 64);
            let i = w.index(20, 30);
            w.tiles[i] = Tile {
                kind: 378,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
            w.tile_entities
                .place_unchecked(TeKind::TrainingDummy, 20, 30);
            app.world = w;
            let mut p = crate::player::Player::spawn(&app.world);
            p.x = 20.0 * 16.0;
            p.y = 30.0 * 16.0;
            p.dead = dead;
            p.ghost = ghost;
            app.player = Some(p);
            update_tile_entities(&mut app, 1.0 / 60.0);
            assert!(
                app.npcs
                    .iter()
                    .any(|n| n.kind == crate::npc::NpcKind::TargetDummy),
                "dead={dead} ghost={ghost}: TETrainingDummy takes active players only"
            );
        }
    }

    /// c26950-c26952 — remote peers follow the C# `FillPlayerHitboxes` rules:
    /// `TELogicSensor` takes `active && !dead && !ghost` with the live
    /// `getRect()` (`TELogicSensor.cs:74-76`), `TETrainingDummy` every active
    /// player, dead/ghost included (`TETrainingDummy.cs:85-87`); the peer's
    /// size is `PlayerNet::hitbox` (base 20×42; mount 61 Pixie → 8×14,
    /// `Player.cs:29450-29465`, `DelegateMethods.Mount.PixiePlayerSize`).
    #[test]
    fn c26950_remote_peer_boxes_take_dead_ghost_and_live_mount_size() {
        let sensor_trips = |peer: crate::net::PlayerNet| {
            let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
            let mut w = tr_core::world::World::new("t".into(), 64, 64);
            let i = w.index(20, 20);
            w.tiles[i] = Tile { kind: 423, frame_y: 36, ..Default::default() };
            w.tiles[i].flags |= FLAG_ACTIVE;
            w.tile_entities.place_unchecked(TeKind::LogicSensor, 20, 20);
            let mut tes = std::mem::take(&mut w.tile_entities);
            let _ = tr_core::tile_entities::figure_sensor_state(&mut tes, &w, 20, 20, &[], true);
            w.tile_entities = tes;
            app.world = w;
            app.remote_players.insert(1, peer);
            update_tile_entities(&mut app, 1.0 / 60.0);
            app.world.tile(20, 20).unwrap().frame_x == 18
        };
        let peer_at = |mount: u16| {
            let mut p = crate::net::PlayerNet { id: 1, x: 276.0, y: 159.0, ..Default::default() };
            if mount != 0 {
                p.mount_type = mount;
                p.control_flags_b.set(7, true);
            }
            p
        };
        assert!(sensor_trips(peer_at(0)), "the 20px base peer reaches the PlayerAbove box");
        assert!(!sensor_trips(peer_at(61)), "the Pixie mount's 8px width misses it");
        let mut dead = peer_at(0);
        dead.dead = true;
        assert!(!sensor_trips(dead), "a dead peer never trips TELogicSensor");
        let mut ghost = peer_at(0);
        ghost.control_flags_b.set(6, true);
        assert!(!sensor_trips(ghost), "a ghost peer never trips TELogicSensor");

        // `TETrainingDummy`: a dead remote peer's box is still in playerBoxes.
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        let mut w = tr_core::world::World::new("t".into(), 64, 64);
        let i = w.index(20, 30);
        w.tiles[i] = Tile { kind: 378, ..Default::default() };
        w.tiles[i].flags |= FLAG_ACTIVE;
        w.tile_entities.place_unchecked(TeKind::TrainingDummy, 20, 30);
        app.world = w;
        let mut dead = crate::net::PlayerNet {
            id: 1,
            x: 20.0 * 16.0,
            y: 30.0 * 16.0,
            ..Default::default()
        };
        dead.dead = true;
        app.remote_players.insert(1, dead);
        update_tile_entities(&mut app, 1.0 / 60.0);
        assert!(
            app.npcs.iter().any(|n| n.kind == crate::npc::NpcKind::TargetDummy),
            "a dead remote peer still activates the dummy"
        );
    }

    /// c26958 — `TETrainingDummy.Activate` → `NPC.NewNPC`: on a For-the-Worthy
    /// world the method's first statement spends one `Main.rand.Next(3)`
    /// (`NPC.cs:81731-81741`) on the `UpdateWorldGen` stream BEFORE the slot
    /// check, so every dummy activation advances that stream by one draw.
    #[test]
    fn c26958_dummy_activate_spends_the_ftw_next3_on_the_worldgen_stream() {
        let run = |dummy: bool| {
            let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
            let mut w = tr_core::world::World::new("t".into(), 64, 64);
            w.seeds = tr_core::seeds::SeedFlags::from(tr_core::seeds::SeedFlags::FOR_THE_WORTHY);
            if dummy {
                let i = w.index(20, 30);
                w.tiles[i] = Tile { kind: 378, ..Default::default() };
                w.tiles[i].flags |= FLAG_ACTIVE;
                w.tile_entities.place_unchecked(TeKind::TrainingDummy, 20, 30);
            }
            app.world = w;
            let mut p = crate::player::Player::spawn(&app.world);
            p.x = 20.0 * 16.0;
            p.y = 30.0 * 16.0;
            app.player = Some(p);
            update_tile_entities(&mut app, 1.0 / 60.0);
            app
        };
        let mut with_dummy = run(true);
        assert!(
            with_dummy
                .npcs
                .iter()
                .any(|n| n.kind == crate::npc::NpcKind::TargetDummy),
            "the For-the-Worthy dummy activated"
        );
        let mut without = run(false);
        assert_ne!(
            *with_dummy.rngs.stream(crate::app::RngKey::UpdateWorldGen),
            *without.rngs.stream(crate::app::RngKey::UpdateWorldGen),
            "the activation spends one Next(3) on the UpdateWorldGen stream"
        );
    }

    /// A05-0082 — `TETrainingDummy.Activate` / `Deactivate`
    /// (`TETrainingDummy.cs:141-144`, `:154-157`): both send
    /// `NetMessage.SendData(86, -1, -1, null, ID, Position.X, Position.Y)`
    /// when `Main.netMode != 1` (host broadcast; SP `SendData` no-op). The
    /// TE pass had no `86` at all; the dummy TE ids now ride the host-only
    /// `sync_tile_entity_net` (`broadcast_tile_entity`, the shared `86`
    /// writer). Source-scan for the deferred sends plus a host-role run.
    #[test]
    fn a05_0082_dummy_activate_and_deactivate_broadcast_86() {
        let src = include_str!("tile_entities.rs");
        let body = &src[..src.find("#[cfg(test)]").expect("test module")];
        let ties = body
            .find("let dummy_ties: Vec<(u32, i32)> = world")
            .expect("tie snapshot");
        let update = body
            .find("tr_core::tile_entities::update_training_dummies_full(")
            .expect("dummy update");
        assert!(
            ties < update,
            "the tied (TE id, npc) pairs are captured before the core clears lost ties"
        );
        let deact = body
            .find("for tie in dummy_deactivated {")
            .expect("deactivate loop");
        let deact_push = body[deact..]
            .find("tile_entity_sends.push(*te_id);")
            .expect("Deactivate 86 record");
        let set = body
            .find("tr_core::tile_entities::set_dummy_npc(world,")
            .expect("set_dummy_npc");
        let act_push = body[set..]
            .find("tile_entity_sends.push(e.id);")
            .expect("Activate 86 record");
        let drain = body
            .find("for id in tile_entity_sends {")
            .expect("86 drain");
        assert!(deact + deact_push < drain, "deactivate 86 is emitted");
        assert!(set + act_push < drain, "activate 86 is emitted");
        let tail = &body[drain..];
        assert!(
            tail.contains("app.sync_tile_entity_net(id);"),
            "86 goes through the host TileEntitySharing broadcast"
        );

        // Host role: the activation still ties the dummy and the deferred
        // `86` drain runs on the host path.
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        let mut w = tr_core::world::World::new("t".into(), 64, 64);
        let i = w.index(20, 30);
        w.tiles[i] = Tile {
            kind: 378,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        w.tile_entities
            .place_unchecked(TeKind::TrainingDummy, 20, 30);
        app.world = w;
        let mut p = crate::player::Player::spawn(&app.world);
        p.x = 20.0 * 16.0;
        p.y = 30.0 * 16.0;
        app.player = Some(p);
        app.net = crate::app::NetRole::Host(
            crate::net::Server::start(0, String::new()).unwrap(),
        );
        update_tile_entities(&mut app, 1.0 / 60.0);
        let uid = app
            .npcs
            .iter()
            .find(|n| n.kind == crate::npc::NpcKind::TargetDummy)
            .expect("dummy spawned")
            .uid;
        assert!(
            matches!(
                &app.world.tile_entities.get_at(20, 30).unwrap().data,
                tr_core::tile_entities::TeData::Dummy(npc) if *npc == uid as i32
            ),
            "the host activation ties the dummy TE to the spawned NPC"
        );
    }

    /// A05-0083 — `TELogicSensor` host broadcasts: `ChangeState` rewrites
    /// the LED/`On` and sends `SendTileSquare(-1, Position.X, Position.Y)`
    /// on netMode 2 (`TELogicSensor.cs:141-144`); `UpdateEndInternal` sends
    /// `59 HitSwitch` after each trip's `HitSwitch` (`:89-92`); a client
    /// queues no trips (`:145-148`, `Main.netMode != 1`).
    #[test]
    fn a05_0083_host_relays_sensor_led_square_and_hit_switch() {
        // Core: a state change reports its cell in `changed` and the flush
        // callback carries the trip anchor; a steady scan reports neither.
        let mut w = tr_core::world::World::new("t".into(), 64, 64);
        let i = w.index(10, 20);
        w.tiles[i] = Tile {
            kind: 423,
            frame_y: 18, // night sensor
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        w.tile_entities.place_unchecked(TeKind::LogicSensor, 10, 20);
        let mut tes = std::mem::take(&mut w.tile_entities);
        let initial = tr_core::tile_entities::figure_sensor_state(&mut tes, &w, 10, 20, &[], true);
        w.tile_entities = tes;
        assert!(!initial, "day: the night sensor starts Off");
        let mut wiring = tr_core::wiring::Wiring::new();
        let pending = tr_core::tile_entities::scan_logic_sensors(&mut w, &mut wiring, false, &[]);
        assert_eq!(
            pending.changed,
            vec![(10, 20)],
            "the d→night flip rewrites the LED (ChangeState)"
        );
        assert_eq!(pending.trips.len(), 1, "the night sensor trips on the rising edge");
        let mut fired = Vec::new();
        tr_core::tile_entities::flush_logic_sensor_trips(&mut w, &mut wiring, pending, |_, tx, ty| {
            fired.push((tx, ty));
        });
        assert_eq!(
            fired,
            vec![(10, 20)],
            "the trip callback sees the trip anchor for the 59 HitSwitch"
        );
        let steady = tr_core::tile_entities::scan_logic_sensors(&mut w, &mut wiring, false, &[]);
        assert!(steady.changed.is_empty(), "no change → no tile square");
        assert!(steady.trips.is_empty(), "no re-trip");

        // App wiring: the host relays `20` per changed cell and `59` per
        // trip, and the client role drops the queued trips.
        let src = include_str!("tile_entities.rs");
        let body = &src[..src.find("#[cfg(test)]").expect("test module")];
        let changed = body
            .find("sensor_tile_squares.extend(pending.changed.drain(..));")
            .expect("changed drain");
        let client_gate = body
            .find("if matches!(app.net, crate::app::NetRole::Client(_)) {")
            .expect("client trip gate");
        let trips_clear = body[client_gate..]
            .find("pending.trips.clear();")
            .expect("trip clear");
        let flush = body
            .find("tr_core::tile_entities::flush_logic_sensor_trips(")
            .expect("flush");
        let push = body[flush..]
            .find("switch_sends.push((tx, ty));")
            .expect("trip 59 record");
        let square_send = body
            .find("app.send_tile_square_echo(x as i32, y as i32, 1, 1);")
            .expect("20 send");
        let switch_send = body
            .find("app.send_hit_switch(x as i32, y as i32);")
            .expect("59 send");
        assert!(changed < flush, "changed cells drain before the flush");
        assert!(
            client_gate < flush && trips_clear < flush - client_gate,
            "client trips are cleared before the flush"
        );
        assert!(
            flush < square_send && flush < switch_send,
            "the 20/59 sends are deferred past the step"
        );
        assert!(
            flush + push < switch_send,
            "59 is emitted from the per-trip record after the flush"
        );
    }

    /// C0614 — `TETrainingDummy.Activate` → `NPC.NewNPC` uses
    /// `GetAvailableNPCSlot` (`NPC.cs:81776-81807`), the port's
    /// `place_new_npc`: a dead row (`hp <= 0`) is not counted against
    /// `Main.maxNPCs`, and a `CanBeReplacedByOtherNPCs` row is overwritten in
    /// place. The old `npcs.len() >= cap` gate treated both as full slots and
    /// left the dummy untied with no `86` record.
    #[test]
    fn a5_c0614_dummy_activation_uses_free_or_replaceable_slot() {
        let run = |fill: fn(&mut Vec<crate::npc::Npc>)| {
            let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
            let mut w = tr_core::world::World::new("t".into(), 64, 64);
            let i = w.index(20, 30);
            w.tiles[i] = Tile {
                kind: 378,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
            w.tile_entities
                .place_unchecked(TeKind::TrainingDummy, 20, 30);
            app.world = w;
            let mut p = crate::player::Player::spawn(&app.world);
            p.x = 20.0 * 16.0;
            p.y = 30.0 * 16.0;
            app.player = Some(p);
            for _ in 0..200 {
                app.npcs.push(crate::npc::Npc::new(
                    crate::npc::NpcKind::Bunny,
                    0.0,
                    0.0,
                    1,
                    0.0,
                ));
            }
            fill(&mut app.npcs);
            update_tile_entities(&mut app, 1.0 / 60.0);
            app
        };
        let tied = |app: &crate::app::App, uid: u32| {
            matches!(
                &app.world.tile_entities.get_at(20, 30).unwrap().data,
                tr_core::tile_entities::TeData::Dummy(npc) if *npc == uid as i32
            )
        };

        // 200 rows, one of them dead (hp == 0): live count is 199, so NewNPC
        // appends the dummy into the free slot.
        let app = run(|npcs| npcs[0].hp = 0);
        let uid = app
            .npcs
            .iter()
            .find(|n| n.kind == crate::npc::NpcKind::TargetDummy)
            .expect("dummy spawns over a dead row")
            .uid;
        assert_eq!(app.npcs.len(), 201, "the dead row does not occupy a live slot");
        assert!(tied(&app, uid), "the dummy TE is tied to the spawned NPC");

        // 200 live rows, one replaceable: the dummy overwrites that row.
        let app = run(|npcs| npcs[0].can_be_replaced_by_other_npcs = true);
        let uid = app
            .npcs
            .iter()
            .find(|n| n.kind == crate::npc::NpcKind::TargetDummy)
            .expect("dummy spawns over the replaceable row")
            .uid;
        assert_eq!(app.npcs.len(), 200, "the replaceable row is overwritten in place");
        assert!(
            !app.npcs
                .iter()
                .any(|n| n.kind == crate::npc::NpcKind::Bunny && n.can_be_replaced_by_other_npcs),
            "the replaceable bunny row was the slot replaced"
        );
        assert!(tied(&app, uid), "the dummy TE is tied to the replacement NPC");
    }

    /// C1055/C1056 — with no `RequiresUpdates` tile entity (no LogicSensor or
    /// TrainingDummy) the TE pass must skip the player-box clones and the
    /// entity/projectile snapshots (`TileEntity.PerformUpdates` walks an empty
    /// `UpdateEntities`), while still advancing the fixed stepper and capping
    /// its backlog.
    #[test]
    fn a5_c1055_c1056_empty_te_pass_skips_snapshots_and_clones() {
        let src = include_str!("tile_entities.rs");
        let body = &src[..src.find("#[cfg(test)]").expect("test module")];
        assert!(
            !body.contains("player_boxes.clone()") && !body.contains("dummy_boxes.clone()"),
            "no per-step Vec clones of the player boxes"
        );
        let early = body
            .find("if !has_updating_tile_entities(&app.world) {")
            .expect("empty-pass early return");
        let snapshot = body.find("collect_entity_boxes(").expect("entity snapshot");
        assert!(
            early < snapshot,
            "the empty pass returns before the entity/projectile snapshots"
        );

        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        assert!(!has_updating_tile_entities(&app.world));
        update_tile_entities(&mut app, 1.0);
        let cap = 8.0 / 60.0;
        let residual = app.te_step.residual();
        assert!(
            residual <= cap + 1e-4 && residual > 0.0,
            "the empty pass still advances and caps the TE stepper: {residual}"
        );

        let mut w = tr_core::world::World::new("t".into(), 32, 32);
        w.tile_entities.place_unchecked(TeKind::ItemFrame, 5, 5);
        assert!(
            !has_updating_tile_entities(&w),
            "an ItemFrame is not RequiresUpdates"
        );
        w.tile_entities.place_unchecked(TeKind::LogicSensor, 6, 6);
        assert!(
            has_updating_tile_entities(&w),
            "a LogicSensor requires updates"
        );
    }
}
