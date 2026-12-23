//! The tile-entity simulation pass (`TileEntity.PerformUpdates`, driven from
//! `WorldGen.cs:72278`'s `UpdateWorld`): the logic sensors are the first
//! `RequiresUpdates` half (M7-TE-2). The training dummy's state machine lives
//! in `tr_core::tile_entities` too — its NPC half waits for the roster's
//! `NPCID.TargetDummy` (488) landing with the M4-NPC families.

use crate::app::App;

use crate::player;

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
    let (pw, ph) = (player::WIDTH as i32, player::HEIGHT as i32);
    if let Some(p) = app.player.as_ref() {
        let live = (p.x as i32, p.y as i32, p.width as i32, p.height as i32);
        if !p.dead && !p.ghost {
            player_boxes.push(live);
        }
        // `Main.player[i].active` only (`TETrainingDummy.cs:87`).
        dummy_boxes.push(live);
    }
    for peer in app.remote_players.values() {
        // `PlayerNet` carries no `ghost` / live width-height sync; `hp > 0`
        // is the port's live gate (the same one `collect_entity_boxes` uses)
        // and the 20×42 constants stand in for the unsynced size.
        if peer.hp > 0 {
            let peer_box = (peer.x as i32, peer.y as i32, pw, ph);
            player_boxes.push(peer_box);
            dummy_boxes.push(peer_box);
        }
    }
    // The §8.2 door echoes defer past the step (the send-half needs `&mut App`).
    let mut door_echoes: Vec<(u8, i32, i32, i32)> = Vec::new();
    app.te_step.tick(dt.min(0.25), |_| {
        let day = app.world.day_time;
        let boxes = player_boxes.clone();
        let dummy_player_boxes = dummy_boxes.clone();
        // The §8.1 stamp: the sensor trips fire `HitSwitch` after the scan
        // — a wired trapdoor/gate on the line reads the live entity boxes.
        // The parts form: the whole-`app` helper would capture `*app`
        // against the `te_step` borrow.
        let entity_boxes = crate::world_sim::wiring::collect_entity_boxes(
            app.player.as_ref(),
            &app.npcs,
            &app.remote_players,
        );
        app.wiring.set_entity_boxes(entity_boxes);
        let world = &mut app.world;
        let wiring = &mut app.wiring;
        tr_core::tile_entities::update_logic_sensors(world, wiring, day, &boxes);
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
        let mut next_uid = app.next_npc_uid;
        for (px, py) in dummy_spawns {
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
        // S1-E-21i — the sensors' Mech-28 clicks (the logic sensor's
        // `UpdateEndInternal` fires `HitSwitch`, `TileEntity.cs` via
        // `tr_core::tile_entities`): `TileEntity.PerformUpdates` runs from
        // `WorldGen.UpdateWorld` (`WorldGen.cs:72278`, `:72263`) under the
        // `UpdateWorldGen` swap (`Main.cs:18082`), so the pitch draws
        // ride that stream — drained right after the scan, the trips'
        // play order matching the scan order.
        for (px, py) in app.wiring.take_switch_clicks() {
            app.audio.play_switch_click(
                px as f32,
                py as f32,
                app.rngs.stream(crate::app::RngKey::UpdateWorldGen),
            );
        }
        // W4-c42 final (§8.4 drain-union finish): the sensor trips' wired
        // door/trapdoor/gate cues ride the SAME UpdateWorldGen stream —
        // this site drained only the switch clicks, so a sensor-tripped
        // door cue lingered until the next stage's drain (wrong stream).
        for (open, px, py) in app.wiring.take_door_cues() {
            app.audio.play_door_sound(
                open,
                px as f32,
                py as f32,
                app.rngs.stream(crate::app::RngKey::UpdateWorldGen),
            );
        }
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
}
