//! The tile-entity simulation pass (`TileEntity.PerformUpdates`, driven from
//! `WorldGen.cs:72278`'s `UpdateWorld`): the logic sensors are the first
//! `RequiresUpdates` half (M7-TE-2). The training dummy's state machine lives
//! in `tr_core::tile_entities` too — its NPC half waits for the roster's
//! `NPCID.TargetDummy` (488) landing with the M4-NPC families.

use crate::app::App;

/// Fixed 60 Hz TE stepping. The sensors scan their state; the trips fire
/// through `HitSwitch` after the scan (`UpdateEndInternal`'s order), the
/// PlayerAbove trips blocking the teleporter iteration for their hit.
pub(crate) fn update_tile_entities(app: &mut App, dt: f32) {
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
    app.te_step.tick(dt.min(0.25), |_| {
        let day = app.world.day_time;
        let boxes = player_boxes.clone();
        let dummy_player_boxes = dummy_boxes.clone();
        let world = &mut app.world;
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
        let pending = tr_core::tile_entities::scan_logic_sensors(world, wiring, day, &boxes);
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
        let (dummy_spawns, dummy_deactivated) =
            tr_core::tile_entities::update_training_dummies_full(
                world,
                &dummy_player_boxes,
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
        let npc_cap = crate::npc_ai_style59::MAX_NPCS as usize;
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
            if app.npcs.len() >= npc_cap {
                // `:132-136`: the capped `NewNPC` leaves this dummy untied.
                break;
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
            next_uid += 1;
            n.ai[0] = ax as f32; // `:137`
            n.ai[1] = ay as f32; // `:138`
            n.net_update = true; // `:139`
            n.uid = uid;
            app.npcs.push(n);
            tr_core::tile_entities::set_dummy_npc(world, ax as i16, ay as i16, uid as i32);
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
        tr_core::tile_entities::flush_logic_sensor_trips(world, wiring, pending, |w| {
            drain_wire_sounds(&mut app.audio, w, &mut app.rngs)
        });
        // The §8.2 echoes: SP discards (the C# `SendData` netMode-0
        // return); the queue must still drain so it never lingers.
        for (n, x, y, d) in app.wiring.take_door_echoes() {
            door_echoes.push((n as u8, x, y, d));
        }
    });
    for (n, x, y, d) in door_echoes {
        app.send_door_toggle(n, x, y, d);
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
}
