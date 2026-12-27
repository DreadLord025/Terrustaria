//! The actuation/wire tool family of the editing loop (S1-K-4d): the wrench
//! family, the wire cutter, the Actuator item and the Actuation Rod
//! (`Player.ItemCheck_UseWiringTools`, `Player.cs:47243-47412`), moved verbatim
//! out of `world_sim/editing.rs`; `use_wiring_tool` is re-exported from
//! `editing`, so the `update_editing` caller seam is unchanged.

use tr_core::{TILE_PX, edit};

use crate::app::App;

use super::super::items::spawn_item_drop_centre;

/// `ItemID.Wire` (530) (`ID/ItemID.cs:2743`) — the resource the wiring
/// tools consume: the wrenches place wires and burn a Wire item from the
/// inventory, never the tool itself (`Player.cs:47263-47270`).
pub(crate) const WIRE_ITEM: u16 = 530;

/// `ItemID.Actuator` (849) (`ID/ItemID.cs`) — the item the wire cutter drops
/// when it removes an actuator (`WorldGen.KillActuator`, `WorldGen.cs:58619`)
/// and the resource the Actuator tool consumes on placement.
pub(crate) const ACTUATOR_ITEM: u16 = 849;

/// The wiring tools of `Player.ItemCheck_UseWiringTools`
/// (`Player.cs:47243-47412`) — the wrench family, the cutter, the actuator
/// and (W4-f11, fold-133) the Multicolor Wrench's single-cell mass operation.
///
/// The Grand Design (3611) drag rides projectile 651
/// (`Projectile.cs:72053-72066`) — the projectile family is unported, so
/// only the 3625 click arm (`Player.cs:47396-47411`) lands here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WiringTool {
    /// The wrench family: 509 red, 850 blue, 851 green, 3612 yellow.
    Place(tr_core::wiring::WireColor),
    /// 510 — the wire cutter.
    Cut,
    /// 849 — the actuator.
    Actuator,
    /// 3620 — the Actuation Rod.
    ActuationRod,
    /// 3625 — the Multicolor Wrench (`Player.cs:47396-47411`).
    MulticolorWrench,
}

/// The tool kind → its action (`ItemID`, `ID/ItemID.cs:2701-2743/:3381-3385/
/// :8907`).
fn wiring_tool(kind: u16) -> Option<WiringTool> {
    use tr_core::wiring::WireColor;
    Some(match kind {
        509 => WiringTool::Place(WireColor::Red),
        850 => WiringTool::Place(WireColor::Blue),
        851 => WiringTool::Place(WireColor::Green),
        3612 => WiringTool::Place(WireColor::Yellow),
        510 => WiringTool::Cut,
        849 => WiringTool::Actuator,
        3620 => WiringTool::ActuationRod,
        3625 => WiringTool::MulticolorWrench,
        _ => return None,
    })
}

/// Whether `kind` is one of the wiring tools of `ItemCheck_UseWiringTools`
/// (`Player.cs:47245`): the wrench family, the wire cutter, the Actuator, the
/// Actuation Rod and the Multicolor Wrench.
pub(crate) fn is_wiring_tool(kind: u16) -> bool {
    wiring_tool(kind).is_some()
}

/// The C# wire-stock scan (`Player.cs:47263-47270`, the same loop at
/// `:47285`/`:47307`/`:47329`): `for (int i = 0; i < 58; i++)` over the 50
/// grid slots and the 4 coin + 4 ammo cells (C# indices 50..57, `app.equip`).
/// Returns `(which, index)`: 0 grid, 1 coin, 2 ammo.
fn wire_slot(app: &App) -> Option<(u8, usize)> {
    if let Some(i) = app
        .inventory
        .iter()
        .position(|s| s.kind == WIRE_ITEM && s.count > 0)
    {
        return Some((0, i));
    }
    if let Some(i) = app
        .equip
        .coins
        .iter()
        .position(|s| s.kind == WIRE_ITEM && s.count > 0)
    {
        return Some((1, i));
    }
    app.equip
        .ammo
        .iter()
        .position(|s| s.kind == WIRE_ITEM && s.count > 0)
        .map(|i| (2, i))
}

/// `Player.CanDoWireStuffHere` (`Player.cs:47414-47437`): the wire may go on
/// any tile in the world except the unbreakable wall (350) and — while the
/// Golem still lives — the temple's own wall (87).
fn can_do_wire_stuff_here(app: &App, tx: i32, ty: i32) -> bool {
    if !app.world.in_bounds(tx, ty) {
        return false;
    }
    let Some(t) = app.world.tile(tx, ty) else {
        return false;
    };
    if t.wall == 350 {
        return false;
    }
    // `!NPC.downedGolemBoss` (`Player.cs:47425-47435`): in a dual-dungeons
    // world a temple-style wall above the surface refuses the wires, and the
    // plain wall-87 arm covers the classic world. S1-D-3: the flag DOES exist
    // (`world.downed_golem`, the body's death chain writes it).
    if !app.world.downed_golem {
        if app
            .world
            .micro_seeds
            .contains(tr_core::seeds::MicroSeedFlags::DUAL_DUNGEONS)
            && (ty as f64) > app.world.world_surface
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

/// A09-0034 / `Player.cs:47279`, `:47301-47392` (`NetMessage.SendData(17,
/// -1, -1, null, kind, tileTargetX, tileTargetY)`): the wiring tools' single
/// cell `17 TileEdit` (value/style 0). A client sends the `17` body to the
/// host (`C2s::TileEdit`, which the host's `case 17` applies and relays); the
/// host broadcasts `S2c::TileEdit` to every client (the C# server's
/// `SendData(17, -1, -1, ...)` reaches all peers); single-player does nothing.
fn send_wire_edit(app: &App, tx: i32, ty: i32, kind: u8) {
    let edit = crate::net::TileEdit {
        kind,
        x: tx as i16,
        y: ty as i16,
        value: 0,
        style: 0,
    };
    match &app.net {
        crate::app::NetRole::Client(client) => client.send(&crate::net::C2s::TileEdit(edit)),
        crate::app::NetRole::Host(server) => server.broadcast(&crate::net::S2c::TileEdit(edit)),
        crate::app::NetRole::Off => {}
    }
}

/// The `17` kind of a wire placement (`Player.cs:47279` red 5, `:47301` blue
/// 10, `:47323` green 12, `:47345` yellow 16; `MessageBuffer.cs:1239-1286`).
fn place_wire_edit_kind(color: tr_core::wiring::WireColor) -> u8 {
    use tr_core::wiring::WireColor;
    match color {
        WireColor::Red => 5,
        WireColor::Blue => 10,
        WireColor::Green => 12,
        WireColor::Yellow => 16,
    }
}

/// The `17` kind of a wire cut (`Player.cs:47358-47373`: yellow 17, green 13,
/// blue 11, red 6; `MessageBuffer.cs:1243-1289`).
fn kill_wire_edit_kind(color: tr_core::wiring::WireColor) -> u8 {
    use tr_core::wiring::WireColor;
    match color {
        WireColor::Red => 6,
        WireColor::Blue => 11,
        WireColor::Green => 13,
        WireColor::Yellow => 17,
    }
}

/// `Player.ItemCheck_UseWiringTools` (`Player.cs:47243-47412`): the wrench
/// family places the wires, the cutter takes them off and the Actuator item
/// turns the tile into an actuator. The tools consume a Wire item (530) from
/// the inventory — never the tool itself.
///
/// Returns whether the click was consumed.
pub(crate) fn use_wiring_tool(app: &mut App, tx: i32, ty: i32) -> bool {
    let kind = app.inventory[app.selected].kind;
    let Some(tool) = wiring_tool(kind) else {
        return false;
    };
    if !can_do_wire_stuff_here(app, tx, ty) {
        return false;
    }
    match tool {
        WiringTool::Place(color) => {
            // The C#'s inventory scan for the Wire item (530)
            // (`Player.cs:47263-47270` — `for (int i = 0; i < 58; i++)`): the
            // first carry slot that holds one — the 50 grid slots, then the
            // 4 coin + 4 ammo cells the port keeps in `app.equip` (C#
            // indices 50..57).
            let Some((which, slot)) = wire_slot(app) else {
                return false;
            };
            if !edit::place_wire(&mut app.world, tx, ty, color) {
                return false;
            }
            let cell = match which {
                0 => &mut app.inventory[slot],
                1 => &mut app.equip.coins[slot],
                _ => &mut app.equip.ammo[slot],
            };
            cell.count -= 1;
            if cell.count == 0 {
                *cell = crate::item::EMPTY_SLOT;
            }
            wire_placed_feedback(app, tx, ty);
            // `Player.cs:47279`/`:47301`/`:47323`/`:47345`: SendData(17, kind).
            send_wire_edit(app, tx, ty, place_wire_edit_kind(color));
            true
        }
        WiringTool::Cut => {
            // The C#'s cutter order (`Player.cs:47348-47375`): the ACTUATOR
            // first (`KillActuator`, :47350), then the yellow wire, the green,
            // the blue and the red. Each successful kill is its own arm.
            if edit::kill_actuator(&mut app.world, tx, ty) {
                // `WorldGen.KillActuator` (`WorldGen.cs:58611-58628`): the
                // `PlaySound(0)` (case-0 variation + pitch draws) FIRST, then
                // the drop (`Item.NewItem(..., 849)`, `:58619`), then the five
                // type-50 dust puffs (`:58621-58624`). The cutter runs in
                // `Player.ItemCheck` (`Player.cs:47350`) — every draw rides
                // the `UpdatePlayers` stream in that order.
                wire_cut_feedback(app, tx, ty);
                // A09-0034 / `WorldGen.cs:58617` (`if (Main.netMode != 1)`):
                // a client spawns no drop — the host's `17` kind 9 spawn
                // owns the item and syncs it back as `21`.
                if !matches!(app.net, crate::app::NetRole::Client(_)) {
                    let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
                    // `Item.NewItem(source, i * 16, j * 16, 16, 16, 849)`: the
                    // rect overload centres the 16×16 `WorldItem` at
                    // `(i*16+8, j*16+8)` (`Item.cs:41841-41843`) -> the box left
                    // edge is `i*16` (c25071; the old tile entry added +1 px).
                    spawn_item_drop_centre(
                        &mut app.items,
                        rng,
                        ACTUATOR_ITEM,
                        1,
                        glam::Vec2::new(tx as f32 * TILE_PX + 8.0, ty as f32 * TILE_PX + 8.0),
                    );
                }
                // A06-0073 / `Dust.cs:94-97`: the host (`netMode == 2`)
                // refuses every `Dust.NewDust` before any draw, and these
                // calls' arguments (`new Vector2(i*16, j*16), 16, 16, 50`)
                // draw nothing — skip the puffs and the stream entirely.
                if !matches!(app.net, crate::app::NetRole::Host(_)) {
                    let ctx = app.spawn_ctx();
                    let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
                    tr_core::worldgen_dust::kill_actuator_dust(tx, ty, rng, &mut app.dust, &ctx, &app.world);
                }
                // `Player.cs:47353`: SendData(17, 9) (`KillActuator`).
                send_wire_edit(app, tx, ty, 9);
                return true;
            }
            use tr_core::wiring::WireColor;
            for color in [
                WireColor::Yellow,
                WireColor::Green,
                WireColor::Blue,
                WireColor::Red,
            ] {
                if edit::kill_wire(&mut app.world, tx, ty, color) {
                    // `WorldGen.KillWire` (`WorldGen.cs:58711-58728`): the
                    // `PlaySound(0)` (case-0 variation + pitch draws) FIRST,
                    // then the drop (`Item.NewItem(..., 530)`, `:58719`),
                    // then the five type-50 dust puffs (`:58721-58724`; the
                    // 2/3/4 twins are byte-identical). The cutter runs in
                    // `Player.ItemCheck` (`Player.cs:47355-47374`) — every
                    // draw rides `UpdatePlayers` in that order.
                    wire_cut_feedback(app, tx, ty);
                    // A09-0034 / `WorldGen.cs:58717` (`if (Main.netMode != 1)`):
                    // no client-side drop; the host's `17` kind 6/11/13/17
                    // spawn owns the item and syncs it back as `21`.
                    if !matches!(app.net, crate::app::NetRole::Client(_)) {
                        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
                        // Same rect-centre spawn as the actuator drop (`:58719`,
                        // `Item.cs:41841-41843`): box left = `i*16` (c25071).
                        spawn_item_drop_centre(
                            &mut app.items,
                            rng,
                            WIRE_ITEM,
                            1,
                            glam::Vec2::new(tx as f32 * TILE_PX + 8.0, ty as f32 * TILE_PX + 8.0),
                        );
                    }
                    // A06-0073 / `Dust.cs:94-97`: host refuses before any draw.
                    if !matches!(app.net, crate::app::NetRole::Host(_)) {
                        let ctx = app.spawn_ctx();
                        let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
                        tr_core::worldgen_dust::kill_wire_dust(tx, ty, rng, &mut app.dust, &ctx, &app.world);
                    }
                    // `Player.cs:47358-47373`: SendData(17, 17/13/11/6).
                    send_wire_edit(app, tx, ty, kill_wire_edit_kind(color));
                    return true;
                }
            }
            false
        }
        WiringTool::ActuationRod => {
            // `Player.cs:47381-47395`: the rod flips the tile's actuator
            // state — the tile must carry the actuator bit, and the lock
            // keeps the rod to one actuation per HOLD (the lock clears only
            // on `releaseUseItem`, `Player.cs:18903-18906`, run at the
            // `update_player` seam — not per tick).
            let Some(inactive) = app.world.tile(tx, ty).map(|t| t.inactive()) else {
                return false;
            };
            let Some(p) = app.player.as_mut() else {
                return false;
            };
            // The C#'s gate (`Player.cs:47387`): the rod acts when the lock
            // is free or when the lock's setting matches the tile's current
            // state — the lock keeps one tile from flipping twice.
            if p.actuation_rod_lock && p.actuation_rod_lock_setting != inactive {
                return false;
            }
            // c25072 — `Player.ItemCheck` runs under the `UpdatePlayers` swap
            // (`Main.cs:17754-17757`): `Wiring.Actuate` -> `DeActive`/
            // `ReActive` -> `WorldGen.SquareTileFrame`'s `genRand` is
            // `Main.rand` (`WorldGen.cs:4349`) and the `KillTile`/
            // `Item.NewItem` drops spawn INLINE on that same stream — never
            // the wiring tick's own stream / the deferred `UpdateWorldGen`
            // drain.
            let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
            let Some(drops) = app.wiring.actuate_with_rng(&mut app.world, tx, ty, rng) else {
                return false;
            };
            for drop in drops {
                if let Some(id) = crate::registry::object_drop(drop.tile_kind, drop.style) {
                    let (cx, cy) = drop.spawn_center_px();
                    let rng = app.rngs.stream(crate::app::RngKey::UpdatePlayers);
                    crate::world_sim::items::spawn_item_drop_centre(
                        &mut app.items,
                        rng,
                        id,
                        1,
                        glam::Vec2::new(cx, cy),
                    );
                }
            }
            let now_inactive = app.world.tile(tx, ty).map_or(inactive, |t| t.inactive());
            if now_inactive == inactive {
                return false;
            }
            p.actuation_rod_lock = true;
            // `Player.cs:47390`: the lock remembers the state the tile had
            // before the actuation.
            p.actuation_rod_lock_setting = inactive;
            // `Player.cs:47392`: SendData(17, 19).
            send_wire_edit(app, tx, ty, 19);
            true
        }
        WiringTool::MulticolorWrench => {
            // `Player.cs:47396-47411` (W4-f11, fold-133): the single-cell mass
            // operation. The `CheckCanUse_Inner` throttle (`:52735-52738`) refuses
            // 3611/3625 while `wireOperationsCooldown` stands — no positive
            // setter exists in 1.4.5.8, but the gate keeps the shape.
            if app
                .player
                .as_ref()
                .is_some_and(|p| p.wire_operations_cooldown > 0)
            {
                return false;
            }
            // `Settings.ToolMode &= ~MultiToolMode.Actuator` (`:47401`) — the
            // wrench never places actuators; the bit is stripped for the
            // operation and restored after (`:47410`). The port passes the
            // masked mode straight through (no global to restore).
            let mode = app.wire_tool_mode & !tr_core::smart_cursor::multi_tool_mode::ACTUATOR;
            // A09-0034 / `Player.cs:47402-47409`: on a client the masked mode
            // rides `109 MassWireOperation` to the host (the host runs the
            // operation on the sender's inventory and answers with the two
            // `110` bills) and NOTHING is applied locally; single-player and
            // the host's own local use run `Wiring.MassWireOperation` here.
            if let crate::app::NetRole::Client(client) = &app.net {
                client.send(&crate::net::C2s::MassWireOperation(
                    crate::net::MassWireOperation {
                        start_x: tx as i16,
                        start_y: ty as i16,
                        end_x: tx as i16,
                        end_y: ty as i16,
                        tool_mode: mode,
                    },
                ));
                return true;
            }
            // `ApplyItemTime(sItem)` (`:47399`) rides the caller's plain
            // wiring-tool cadence (the wrench's 5-tick useTime,
            // `Item.cs:32673`), like the other arms.
            crate::world_sim::wiring::mass_wire_operation(
                app,
                (tx, ty),
                (tx, ty),
                mode,
                crate::app::RngKey::UpdatePlayers,
                app.player.as_ref().is_some_and(|p| p.facing == 1),
            );
            true
        }
        WiringTool::Actuator => {
            // `WorldGen.PlaceActuator` (`Player.cs:47376-47379`; the item arm
            // at `:47376`: `sItem.type == 849 && sItem.stack > 0 &&
            // WorldGen.PlaceActuator(num, num2)`). The branch itself
            // decrements nothing, but the Actuator IS `consumable`
            // (`Item.cs:11331`) and `ApplyItemTime` (:47378) sets
            // `itemTime == itemTimeMax`, so the generic consumable block
            // (`Player.cs:43691-43736`, same tick, after `ItemCheck_OwnerOnlyCode`)
            // burns one — not ranged/coin, `CanConsumeConsumableItem` true
            // (:5496), no `ForceConsumption` override (:413). The v1 port kept
            // the stack whole; that was WRONG.
            //
            // c2783: the `stack > 0` guard precedes `PlaceActuator`: a
            // degenerate 0-count slot places nothing, plays no feedback and
            // arms no cadence.
            //
            // c25076: C# keeps the drained slot at kind 849 / count 0 through
            // the swing (`item.stack--` leaves the type, `:43728-43735`) and
            // only `TurnToAir`s it at the animation-zero head (`:43234-43238`:
            // `itemAnimation == 0 && item.IsAir && type != 0`).
            if app.inventory[app.selected].count == 0 {
                if app.swing <= 0.0 {
                    app.inventory[app.selected] = crate::item::EMPTY_SLOT;
                }
                return false;
            }
            if !edit::place_actuator(&mut app.world, tx, ty) {
                return false;
            }
            let slot = &mut app.inventory[app.selected];
            slot.count = slot.count.saturating_sub(1);
            wire_placed_feedback(app, tx, ty);
            // `Player.cs:47379`: SendData(17, 8) (`PlaceActuator`).
            send_wire_edit(app, tx, ty, 8);
            true
        }
    }
}

/// The wiring tools' placement/cut feedback (W4-c14/W4-g24, c25077): the
/// ten identical `SoundEngine.PlaySound(0, i * 16, j * 16)` sites inside
/// `WorldGen.PlaceActuator`/`KillActuator` (`WorldGen.cs:58604`/`:58615`)
/// and the four `PlaceWireN`/`KillWireN` pairs (`:58704`/`:58715`/`:58734`/
/// `:58745`/`:58764`/`:58775`/`:58794`/`:58805`) — every one is the same
/// int-overload case 0 (`LegacySoundPlayer.cs:440-452`): the `Next(3)` Dig
/// variation pick + the `Next(-10, 11) * 0.01` pitch on the caller's
/// `UpdatePlayers` stream (the tools run in `Player.ItemCheck_UseWiringTools`,
/// `Player.cs:47243-47412`, under the `Main.cs:17754` swap), only AFTER the
/// attenuation gate (`play_place_sound`, the S1-E-21b path). The Dig slot
/// Stop/re-creates (research/32 D1/D4); the `17` TileEdit send lives in
/// `send_wire_edit` (A09-0034, `Player.cs:47279-47392`).
pub(super) fn wire_placed_feedback(app: &mut App, tx: i32, ty: i32) {
    app.audio.play_place_sound(
        (0, 1),
        tx as f32 * TILE_PX,
        ty as f32 * TILE_PX,
        app.rngs.stream(crate::app::RngKey::UpdatePlayers),
    );
}

/// The cutter's feedback: the byte-identical Dig-0 site family
/// (`WorldGen.KillActuator`/`KillWire` — `WorldGen.cs:58615`/`:58715`/...)
/// BEFORE the drop; one shared helper body (c25077).
fn wire_cut_feedback(app: &mut App, tx: i32, ty: i32) {
    wire_placed_feedback(app, tx, ty);
}

#[cfg(test)]
mod tests {
    use super::super::tests::{object_world, slot};
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use tr_core::tile::FLAG_ACTIVE;

    /// The Actuation Rod (3620) flips the tile's actuator state
    /// (`Player.cs:47381-47395` → `Wiring.Actuate`, `Wiring.cs:390-405`),
    /// and the rod's lock keeps it from flipping the same tile twice
    /// (`Player.cs:47387-47390`).
    #[test]
    fn the_actuation_rod_flips_the_actuator_tile() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = object_world();
        app.player = Some(crate::player::Player::spawn(&app.world));
        // A stone block carrying the actuator bit at (10, 19).
        let i = app.world.index(10, 19);
        app.world.tiles[i].kind = 1;
        app.world.tiles[i].flags |= FLAG_ACTIVE | tr_core::tile::FLAG_ACTUATOR;
        app.inventory[app.selected] = slot(3620, 1);
        assert!(use_wiring_tool(&mut app, 10, 19), "the rod flips the tile");
        assert!(
            app.world.tile(10, 19).unwrap().inactive(),
            "the tile went off"
        );
        assert!(
            !use_wiring_tool(&mut app, 10, 19),
            "the rod's lock refuses the second flip"
        );
    }

    /// A tile without the actuator bit refuses the rod (`Wiring.cs:391-393`).
    #[test]
    fn the_actuation_rod_needs_an_actuator_tile() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = object_world();
        app.player = Some(crate::player::Player::spawn(&app.world));
        let i = app.world.index(10, 19);
        app.world.tiles[i].kind = 1;
        app.world.tiles[i].flags |= FLAG_ACTIVE;
        app.inventory[app.selected] = slot(3620, 1);
        assert!(!use_wiring_tool(&mut app, 10, 19));
        assert!(!app.world.tile(10, 19).unwrap().inactive());
    }

    /// The rod's lock is per-HOLD, not per-tick: `ResetEffects` clears it only
    /// while `releaseUseItem` rides (`Player.cs:18802-18804`). A held button
    /// keeps the lock across ticks; the release re-arms it. The v1 port cleared
    /// the lock every tick, letting a held rod re-flip each tick.
    #[test]
    fn the_rod_lock_survives_a_held_button_and_clears_on_release() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = object_world();
        app.player = Some(crate::player::Player::spawn(&app.world));
        let i = app.world.index(10, 19);
        app.world.tiles[i].kind = 1;
        app.world.tiles[i].flags |= FLAG_ACTIVE | tr_core::tile::FLAG_ACTUATOR;
        app.inventory[app.selected] = slot(3620, 1);
        assert!(use_wiring_tool(&mut app, 10, 19), "first flip");
        assert!(app.player.as_ref().unwrap().actuation_rod_lock, "locked");
        // A tick with the button STILL held (`mine_released = false`): the lock
        // survives — the rod cannot flip again this hold.
        app.mine_down = true;
        app.mine_released = false;
        crate::world_sim::player::update_player(&mut app, 1.0 / 60.0);
        assert!(
            app.player.as_ref().unwrap().actuation_rod_lock,
            "the held button keeps the lock"
        );
        assert!(!use_wiring_tool(&mut app, 10, 19), "no second flip while held");
        // The button releases (`mine_released = true`): the next ResetEffects
        // clears the lock, re-arming the rod.
        app.mine_down = false;
        app.mine_released = true;
        crate::world_sim::player::update_player(&mut app, 1.0 / 60.0);
        assert!(
            !app.player.as_ref().unwrap().actuation_rod_lock,
            "the release cleared the lock"
        );
        assert!(use_wiring_tool(&mut app, 10, 19), "the rod flips again");
    }

    /// W4-g24 — the wiring-tool Dig-0 upgrade: the ten `PlaySound(0, ...)`
    /// sites (`WorldGen.cs:58015`/`:58026`/`:58115`/`:58126`/`:58145`/
    /// `:58156`/`:58175`/`:58186`/`:58205`/`:58216`) now draw the case-0
    /// `Next(3)` variation + `Next(-10, 11)` pitch on `UpdatePlayers`
    /// (`LegacySoundPlayer.cs:442`/:450`), only after the attenuation gate.
    /// The placement arm draws EXACTLY two (no drop follows); the cutter
    /// draws the two cue rolls BEFORE the drop's own rolls (the C# plays
    /// inside `KillWireN` before `Item.NewItem`).
    #[test]
    fn w4_g24_the_wiring_dig_cue_draws_two_on_update_players() {
        use tr_core::wiring::WireColor;
        let mut app = flow_app(None, vec![], vec![]);
        app.world = object_world();
        app.inventory[app.selected] = slot(509, 1);
        app.inventory[10] = slot(WIRE_ITEM, 3);
        // The placement: exactly the two case-0 draws, no drop rolls. The
        // flow app seeds every stream at 0 (`NamedRngs::new(0)`), so a
        // fresh-seed replay of the two rolls pins the draw count.
        assert!(use_wiring_tool(&mut app, 10, 19));
        let mut replay = tr_core::UnifiedRandom::new(0);
        let _ = replay.next_range(0, 3);
        let _ = replay.next_range(-10, 11);
        // The live stream's next value matches the two-draw replay's next.
        let live_next = app.rngs.stream(crate::app::RngKey::UpdatePlayers).peek();
        assert_eq!(live_next, replay.peek(), "exactly two case-0 draws");
        // The cutter: the cue's two draws precede the drop's rolls. Seed a
        // wire, cut it, and confirm the stream advanced past two draws (the
        // drop adds its own velocity/prefix rolls on top).
        let mut app2 = flow_app(None, vec![], vec![]);
        app2.world = object_world();
        app2.world.wires.set(10, 19, WireColor::Red, true);
        app2.inventory[app2.selected] = slot(510, 1);
        let start = app2.rngs.stream(crate::app::RngKey::UpdatePlayers).peek();
        assert!(use_wiring_tool(&mut app2, 10, 19));
        let after = app2.rngs.stream(crate::app::RngKey::UpdatePlayers).peek();
        assert_ne!(start, after, "the cutter drew on UpdatePlayers");
        assert!(app2.items.iter().any(|d| d.kind == WIRE_ITEM), "the drop");
    }

    // --- the wiring tools (`ItemCheck_UseWiringTools`) -------------------

    /// The wrench places the red wire and burns one Wire item
    /// (`Player.cs:47260-47280` — the inventory scan and `PlaceWire`).
    #[test]
    fn the_wrench_places_a_wire_and_consumes_one_wire_item() {
        use tr_core::wiring::WireColor;
        let mut app = flow_app(None, vec![], vec![]);
        app.world = object_world();
        app.inventory[app.selected] = slot(509, 1); // the Wrench
        app.inventory[10] = slot(WIRE_ITEM, 3); // three Wire items
        assert!(use_wiring_tool(&mut app, 10, 19));
        assert!(
            app.world.wires.get(10, 19, WireColor::Red),
            "the red wire is on the tile"
        );
        assert_eq!(app.inventory[10].count, 2, "one wire consumed");
        assert_eq!(app.inventory[app.selected].count, 1, "the tool stays");
    }

    /// Without a Wire item the wrench has nothing to burn (`Player.cs:47271`).
    #[test]
    fn the_wrench_without_a_wire_item_places_nothing() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = object_world();
        app.inventory[app.selected] = slot(509, 1);
        assert!(!use_wiring_tool(&mut app, 10, 19));
        assert!(!app.world.wires.get(10, 19, tr_core::wiring::WireColor::Red));
    }

    /// The four wrenches place their own colour (`ItemID`, `ItemID.cs:2701-
    /// 2743/:3381-3385/:8907`).
    #[test]
    fn each_wrench_places_its_own_colour() {
        use tr_core::wiring::WireColor;
        for (kind, color) in [
            (509u16, WireColor::Red),
            (850, WireColor::Blue),
            (851, WireColor::Green),
            (3612, WireColor::Yellow),
        ] {
            let mut app = flow_app(None, vec![], vec![]);
            app.world = object_world();
            app.inventory[app.selected] = slot(kind, 1);
            app.inventory[10] = slot(WIRE_ITEM, 1);
            assert!(use_wiring_tool(&mut app, 10, 19), "tool {kind}");
            assert!(app.world.wires.get(10, 19, color), "tool {kind}");
        }
    }

    /// The cutter takes the wire off and drops the Wire item
    /// (`WorldGen.KillWire`, `WorldGen.cs:58122-58140`).
    #[test]
    fn the_cutter_removes_the_wire_and_drops_it() {
        use tr_core::wiring::WireColor;
        let mut app = flow_app(None, vec![], vec![]);
        app.world = object_world();
        app.world.wires.set(10, 19, WireColor::Red, true);
        app.inventory[app.selected] = slot(510, 1); // the Wire Cutter
        assert!(use_wiring_tool(&mut app, 10, 19));
        assert!(!app.world.wires.get(10, 19, WireColor::Red));
        assert!(
            app.items.iter().any(|d| d.kind == WIRE_ITEM),
            "the wire drops as an item"
        );
    }

    /// The cutter's FIRST arm is `KillActuator` (`Player.cs:47350`): a tile
    /// carrying both an actuator and a wire loses the ACTUATOR (dropping item
    /// 849, `WorldGen.cs:58030`), not the wire — the v1 port skipped this arm
    /// and cut the wire instead.
    #[test]
    fn the_cutter_removes_the_actuator_before_any_wire() {
        use tr_core::wiring::WireColor;
        let mut app = flow_app(None, vec![], vec![]);
        app.world = object_world();
        let i = app.world.index(10, 19);
        app.world.tiles[i].kind = 1;
        app.world.tiles[i].flags |= FLAG_ACTIVE | tr_core::tile::FLAG_ACTUATOR;
        app.world.wires.set(10, 19, WireColor::Red, true);
        app.inventory[app.selected] = slot(510, 1);
        assert!(use_wiring_tool(&mut app, 10, 19));
        assert!(
            app.world.tile(10, 19).unwrap().flags & tr_core::tile::FLAG_ACTUATOR == 0,
            "the actuator came off"
        );
        assert!(
            app.world.wires.get(10, 19, WireColor::Red),
            "the wire stays — the actuator arm won"
        );
        assert!(
            app.items.iter().any(|d| d.kind == ACTUATOR_ITEM),
            "the actuator drops as item 849"
        );
        assert!(
            !app.items.iter().any(|d| d.kind == WIRE_ITEM),
            "no wire dropped"
        );
    }

    /// The cutter's wire order is yellow → green → blue → red
    /// (`Player.cs:47355-47374`): with several colours on one tile the yellow
    /// goes first.
    #[test]
    fn the_cutter_takes_the_yellow_wire_first() {
        use tr_core::wiring::WireColor;
        let mut app = flow_app(None, vec![], vec![]);
        app.world = object_world();
        for c in [WireColor::Red, WireColor::Blue, WireColor::Green, WireColor::Yellow] {
            app.world.wires.set(10, 19, c, true);
        }
        app.inventory[app.selected] = slot(510, 1);
        assert!(use_wiring_tool(&mut app, 10, 19));
        assert!(!app.world.wires.get(10, 19, WireColor::Yellow), "yellow gone");
        assert!(app.world.wires.get(10, 19, WireColor::Red), "red stays");
        assert!(app.world.wires.get(10, 19, WireColor::Green), "green stays");
        assert!(app.world.wires.get(10, 19, WireColor::Blue), "blue stays");
    }

    /// The Actuator item turns the tile into an actuator (`WorldGen.
    /// PlaceActuator`, `WorldGen.cs:58600-58609`) and burns ONE from the stack:
    /// the branch (`Player.cs:47376-47379`) decrements nothing itself, but the
    /// Actuator is `consumable` (`Item.cs:11331`) and `ApplyItemTime` sets
    /// `itemTime == itemTimeMax`, so the generic consumable block
    /// (`Player.cs:43691-43736`) spends one the same tick. The v1 port kept the
    /// stack whole — that was WRONG.
    #[test]
    fn the_actuator_item_marks_the_tile_and_consumes_one() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = object_world();
        app.inventory[app.selected] = slot(849, 3);
        assert!(use_wiring_tool(&mut app, 10, 19));
        let t = app.world.tile(10, 19).unwrap();
        assert!(t.flags & tr_core::tile::FLAG_ACTUATOR != 0, "the actuator bit");
        assert_eq!(app.inventory[app.selected].count, 2, "one actuator consumed");
        // c25076: the last one leaves kind 849 / count 0 (IsAir) through the
        // swing (`Player.cs:43728-43735`); `TurnToAir` runs at the
        // animation-zero head (`:43234-43238`).
        app.inventory[app.selected] = slot(849, 1);
        let j = app.world.index(11, 19);
        app.world.tiles[j].kind = 1;
        app.world.tiles[j].flags |= FLAG_ACTIVE;
        assert!(use_wiring_tool(&mut app, 11, 19));
        assert_eq!(app.inventory[app.selected].kind, 849, "type kept through the swing");
        assert_eq!(app.inventory[app.selected].count, 0, "0-stack is IsAir");
        // The animation is over (`swing == 0`): the next check TurnsToAir.
        assert!(!use_wiring_tool(&mut app, 11, 19));
        assert_eq!(app.inventory[app.selected].kind, 0, "the slot went to air");
    }

    /// c2783: `Player.cs:47376` gates the Actuator arm on `sItem.type == 849
    /// && sItem.stack > 0 && WorldGen.PlaceActuator(num, num2)`: a degenerate
    /// 0-count slot must place nothing (no actuator bit, no feedback).
    #[test]
    fn c2783_a_zero_count_actuator_slot_places_nothing() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = object_world();
        app.inventory[app.selected] = slot(849, 0);
        assert!(
            !use_wiring_tool(&mut app, 10, 19),
            "a 0-stack Actuator refuses (`:47376` stack > 0)"
        );
        let t = app.world.tile(10, 19).unwrap();
        assert!(
            t.flags & tr_core::tile::FLAG_ACTUATOR == 0,
            "no actuator placed from a 0-count slot"
        );
        assert_eq!(app.inventory[app.selected].count, 0);
    }

    /// W4-c14 - the placement feedback's RNG contract: `PlaceWire`'s Dig-0
    /// (`WorldGen.cs:58115`) draws the case-0 `Next(3)` variation + the
    /// `Next(-10, 11)` pitch (`LegacySoundPlayer.cs:442-450`) on the
    /// `UpdatePlayers` stream, only when audible; a muted listener draws
    /// NOTHING (the gate precedes the switch).
    #[test]
    fn w4_c14_the_wire_placement_dig_draws_ride_the_player_stream() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = object_world();
        app.inventory[app.selected] = slot(509, 1);
        app.inventory[10] = slot(WIRE_ITEM, 1);
        let mut witness = app.rngs.stream(crate::app::RngKey::UpdatePlayers).clone();
        let _ = witness.next_range(0, 3);
        let _ = witness.next_range(-10, 11);
        assert!(use_wiring_tool(&mut app, 10, 19));
        assert_eq!(
            app.rngs.stream(crate::app::RngKey::UpdatePlayers).peek(),
            witness.peek(),
            "exactly the case-0 two draws"
        );
        // Muted: the placement still lands but the feedback draws nothing.
        let mut app = flow_app(None, vec![], vec![]);
        app.world = object_world();
        app.inventory[app.selected] = slot(509, 1);
        app.inventory[10] = slot(WIRE_ITEM, 1);
        let mut l = crate::sound::Listener {
            camera_center: (0.0, 0.0),
            sound_volume: 0.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: false,
        };
        l.camera_center = (10.0 * TILE_PX, 19.0 * TILE_PX);
        app.audio.set_listener(l);
        let peek = app.rngs.stream(crate::app::RngKey::UpdatePlayers).peek();
        assert!(use_wiring_tool(&mut app, 10, 19));
        assert_eq!(
            app.rngs.stream(crate::app::RngKey::UpdatePlayers).peek(),
            peek,
            "the muted play is draw-free"
        );
    }

    /// W4-c14 - the cutter's Dig-0 (`WorldGen.KillWire` `:58126`): the
    /// cue's two case-0 draws precede the drop's own draws on the
    /// `UpdatePlayers` stream (the C# plays before `Item.NewItem`), and a
    /// refused cut (no wire on the cell) draws nothing.
    #[test]
    fn w4_c14_the_cutter_dig_draws_precede_the_drop() {
        use tr_core::wiring::WireColor;
        let mut app = flow_app(None, vec![], vec![]);
        app.world = object_world();
        app.world.wires.set(10, 19, WireColor::Red, true);
        app.inventory[app.selected] = slot(510, 1);
        // The witness: the cue's two draws, then the drop's own spend
        // (captured by replaying the same call on a twin app).
        let mut twin = flow_app(None, vec![], vec![]);
        twin.world = object_world();
        twin.world.wires.set(10, 19, WireColor::Red, true);
        twin.inventory[twin.selected] = slot(510, 1);
        {
            let rng = twin.rngs.stream(crate::app::RngKey::UpdatePlayers);
            let _ = rng.next_range(0, 3);
            let _ = rng.next_range(-10, 11);
            super::super::super::items::spawn_item_drop(
                &mut twin.items,
                rng,
                WIRE_ITEM,
                1,
                10,
                19,
            );
            // `WorldGen.KillWire`'s five type-50 puffs (`:58132-58135`)
            // follow the drop on the same stream.
            let ctx = twin.spawn_ctx();
            let rng = twin.rngs.stream(crate::app::RngKey::UpdatePlayers);
            tr_core::worldgen_dust::kill_wire_dust(
                10,
                19,
                rng,
                &mut twin.dust,
                &ctx,
                &twin.world,
            );
        }
        assert!(use_wiring_tool(&mut app, 10, 19));
        assert_eq!(
            app.rngs.stream(crate::app::RngKey::UpdatePlayers).peek(),
            twin.rngs.stream(crate::app::RngKey::UpdatePlayers).peek(),
            "the cue's draws precede the drop's"
        );
        let peek = app.rngs.stream(crate::app::RngKey::UpdatePlayers).peek();
        // A refused cut draws nothing.
        assert!(!use_wiring_tool(&mut app, 10, 19), "the wire is gone");
        assert_eq!(
            app.rngs.stream(crate::app::RngKey::UpdatePlayers).peek(),
            peek,
            "the refusal is draw-free"
        );
    }

    /// `Player.CanDoWireStuffHere` (`Player.cs:47414-47437`): the temple wall
    /// (87) refuses the wires while the Golem lives - and ACCEPTS them once
    /// `downedGolemBoss` rides (S1-D-3: the flag exists; the v1 kept the arm
    /// closed forever).
    #[test]
    fn the_temple_wall_refuses_the_wires() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = object_world();
        app.inventory[app.selected] = slot(509, 1);
        app.inventory[10] = slot(WIRE_ITEM, 1);
        let i = app.world.index(10, 19);
        app.world.tiles[i].wall = 87;
        assert!(!use_wiring_tool(&mut app, 10, 19));
        assert!(!app.world.wires.get(10, 19, tr_core::wiring::WireColor::Red));
        // The Golem downed: the same wall now wires (`:47431`'s gate opens).
        app.world.downed_golem = true;
        assert!(use_wiring_tool(&mut app, 10, 19));
        assert!(app.world.wires.get(10, 19, tr_core::wiring::WireColor::Red));
    }

    /// W4-f11 (fold-133) — the Multicolor Wrench (3625,
    /// `Player.cs:47396-47411`): the single-cell mass operation places the
    /// ToolMode channels (Actuator stripped, `:47401`) and bills the wire
    /// stock. The default ToolMode is Red (`WiresUI.cs:94`).
    #[test]
    fn the_multicolor_wrench_places_the_tool_mode_channels() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = object_world();
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.inventory[app.selected] = slot(3625, 1);
        app.inventory[10] = slot(WIRE_ITEM, 5);
        // The Actuator bit is stripped even when set (`:47401`).
        app.wire_tool_mode = tr_core::smart_cursor::multi_tool_mode::RED
            | tr_core::smart_cursor::multi_tool_mode::ACTUATOR;
        assert!(use_wiring_tool(&mut app, 10, 19));
        assert!(
            app.world.wires.get(10, 19, tr_core::wiring::WireColor::Red),
            "the red channel placed"
        );
        assert!(
            app.world.tile(10, 19).unwrap().flags & tr_core::tile::FLAG_ACTUATOR == 0,
            "the actuator bit was stripped"
        );
        assert_eq!(app.inventory[10].count, 4, "one wire billed");
        // The tool itself is never consumed.
        assert_eq!(app.inventory[app.selected].kind, 3625);
    }

    /// W4-f11 (fold-133) — the wrench's cut mode (`ToolMode & Cutter`): the
    /// cell's wires come off and the cached kills drop at the player's
    /// centre (`Item.DropCache`, `Wiring.cs:3325-3326`), never billed.
    #[test]
    fn the_multicolor_wrench_cut_drops_the_cached_kills() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = object_world();
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.inventory[app.selected] = slot(3625, 1);
        app.world.wires.set(10, 19, tr_core::wiring::WireColor::Red, true);
        app.wire_tool_mode = tr_core::smart_cursor::multi_tool_mode::RED
            | tr_core::smart_cursor::multi_tool_mode::CUTTER;
        assert!(use_wiring_tool(&mut app, 10, 19));
        assert!(!app.world.wires.get(10, 19, tr_core::wiring::WireColor::Red));
        assert!(
            app.items.iter().any(|d| d.kind == WIRE_ITEM),
            "the cached wire kill dropped"
        );
    }

    /// W4-f11 (fold-133) — the `wireOperationsCooldown` gate
    /// (`Player.cs:52735-52738`): a standing cooldown refuses the 3625 use
    /// outright.
    #[test]
    fn the_wire_operations_cooldown_refuses_the_wrench() {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = object_world();
        let mut p = crate::player::Player::spawn(&app.world);
        p.wire_operations_cooldown = 3;
        app.player = Some(p);
        app.inventory[app.selected] = slot(3625, 1);
        app.inventory[10] = slot(WIRE_ITEM, 5);
        assert!(!use_wiring_tool(&mut app, 10, 19));
        assert!(!app.world.wires.get(10, 19, tr_core::wiring::WireColor::Red));
    }

    /// A09-0034 / `Player.cs:47279-47392`, `:47402-47409`: the wiring tools'
    /// `SendData(17, ..., kind, tileTargetX, tileTargetY)` kinds and the
    /// Grand Design's `109 MassWireOperation` branch on the net role.
    ///
    /// The kind/body half is pure: the per-tool kinds match C# (`PlaceWire`
    /// 5/10/12/16, `KillActuator` 9, `KillWire*` 6/11/13/17, `PlaceActuator`
    /// 8, `Actuate` 19), each encodes as a `17` frame with `value = 0,
    /// style = 0` and round-trips through `C2s::TileEdit`/`S2c::TileEdit`;
    /// the `109` frame carries the masked mode. The role-routing half is a
    /// source scan (a live Client/Host pair would need a TCP socket): every
    /// successful arm routes through `send_wire_edit`, and the 3625 client
    /// arm sends `C2s::MassWireOperation` and returns before the local apply.
    #[test]
    fn a09_0034_wiring_tools_send_17_and_109() {
        use crate::net::{id, C2s, MassWireOperation, NetReader, S2c, TileEdit};
        use tr_core::wiring::WireColor;
        // The per-colour `17` kinds (`Player.cs:47279`/`:47301`/`:47323`/
        // `:47345` place; `:47358-47373` cut).
        assert_eq!(place_wire_edit_kind(WireColor::Red), 5);
        assert_eq!(place_wire_edit_kind(WireColor::Blue), 10);
        assert_eq!(place_wire_edit_kind(WireColor::Green), 12);
        assert_eq!(place_wire_edit_kind(WireColor::Yellow), 16);
        assert_eq!(kill_wire_edit_kind(WireColor::Red), 6);
        assert_eq!(kill_wire_edit_kind(WireColor::Blue), 11);
        assert_eq!(kill_wire_edit_kind(WireColor::Green), 13);
        assert_eq!(kill_wire_edit_kind(WireColor::Yellow), 17);
        // Every kind the tools emit rides the reference `17` body
        // (`MessageBuffer.cs:1171-1177`): byte kind, short x, short y,
        // short value 0, byte style 0; decodes back as `TileEdit` in both
        // directions (host `case 17`, client `S2c::TileEdit`).
        for kind in [5u8, 6, 8, 9, 10, 11, 12, 13, 16, 17, 19] {
            let edit = TileEdit { kind, x: 10, y: 19, value: 0, style: 0 };
            let expected = [kind, 10, 0, 19, 0, 0, 0, 0];
            for frame in [C2s::TileEdit(edit).encode(), S2c::TileEdit(edit).encode()] {
                assert_eq!(frame[2], id::TILE_EDIT, "kind {kind} rides 17");
                assert_eq!(&frame[3..], &expected[..], "kind {kind} body");
            }
            match C2s::decode(id::TILE_EDIT, &mut NetReader::new(&expected)).expect("c2s decode") {
                C2s::TileEdit(t) => assert_eq!(t, edit),
                other => panic!("expected 17, got {}", other.msg_id()),
            }
            match S2c::decode(id::TILE_EDIT, &mut NetReader::new(&expected)).expect("s2c decode") {
                S2c::TileEdit(t) => assert_eq!(t, edit),
                other => panic!("expected 17, got {:?}", other.msg_id()),
            }
        }
        // `109` carries the masked tool mode (`Player.cs:47401-47404`).
        let m = MassWireOperation { start_x: 10, start_y: 19, end_x: 10, end_y: 19, tool_mode: 1 };
        let f = C2s::MassWireOperation(m).encode();
        assert_eq!(f[2], id::MASS_WIRE_OPERATION);
        match C2s::decode(f[2], &mut NetReader::new(&f[3..])).expect("109 decode") {
            C2s::MassWireOperation(d) => assert_eq!(d, m),
            other => panic!("expected 109, got {}", other.msg_id()),
        }
        // Role routing: the send helper is Client -> `C2s::TileEdit`, Host ->
        // `S2c::TileEdit` broadcast, Off -> no-op; every success arm sends.
        let src = include_str!("wiring.rs");
        let body = &src[..src.find("#[cfg(test)]").expect("test module")];
        assert!(body.contains(
            "crate::app::NetRole::Client(client) => client.send(&crate::net::C2s::TileEdit(edit)),"
        ));
        assert!(body.contains(
            "crate::app::NetRole::Host(server) => server.broadcast(&crate::net::S2c::TileEdit(edit)),"
        ));
        for call in [
            "send_wire_edit(app, tx, ty, place_wire_edit_kind(color));",
            "send_wire_edit(app, tx, ty, 9);",
            "send_wire_edit(app, tx, ty, kill_wire_edit_kind(color));",
            "send_wire_edit(app, tx, ty, 19);",
            "send_wire_edit(app, tx, ty, 8);",
        ] {
            assert!(body.contains(call), "missing send: {call}");
        }
        // 3625: the client branch sends `109` with the masked mode and
        // returns before the local `mass_wire_operation`.
        let client_branch = body
            .find("if let crate::app::NetRole::Client(client) = &app.net {")
            .expect("3625 client branch");
        let send_109 = body
            .find("crate::net::C2s::MassWireOperation(")
            .expect("109 send");
        assert!(client_branch < send_109, "109 sits in the client branch");
        let after_send = &body[send_109..];
        let local_apply = after_send
            .find("crate::world_sim::wiring::mass_wire_operation(")
            .expect("local mass_wire_operation");
        let branch_tail = &after_send[..local_apply];
        assert!(branch_tail.contains("tool_mode: mode"), "masked mode rides 109");
        assert!(branch_tail.contains("return true;"), "the client skips the local apply");
    }

    /// A06-0073 / `Dust.cs:94-97`: `KillActuator`/`KillWire` dust is refused
    /// on the host (`Main.netMode == 2`) before any `Dust.NewDust` draw, while
    /// the world edit and the host-side drop (`Item.NewItem`, `netMode != 1`)
    /// still run. The host listener (`listener.server = true`, frame.rs host)
    /// mutes the positioned cue, so the cutter spends nothing on the stream.
    #[test]
    fn a06_0073_cutter_host_refuses_dust_before_any_draw() {
        use tr_core::wiring::WireColor;
        let host_listener = || crate::sound::Listener {
            camera_center: (10.0 * TILE_PX, 19.0 * TILE_PX),
            sound_volume: 1.0,
            ambient_volume: 1.0,
            quiet_ambient_sounds: false,
            game_menu: false,
            generating_or_loading: false,
            server: true,
        };
        // Actuator arm.
        let mut app = flow_app(None, vec![], vec![]);
        app.world = object_world();
        app.gfx_quality.max_dust_to_draw = 6000;
        app.audio.set_listener(host_listener());
        let i = app.world.index(10, 19);
        app.world.tiles[i].kind = 1;
        app.world.tiles[i].flags |= FLAG_ACTIVE | tr_core::tile::FLAG_ACTUATOR;
        app.inventory[app.selected] = slot(510, 1);
        app.net = crate::app::NetRole::Host(crate::net::Server::start(0, String::new()).unwrap());
        let dust_before = app.dust.slots().iter().filter(|d| d.active).count();
        assert!(use_wiring_tool(&mut app, 10, 19), "the host cuts the actuator");
        assert!(
            app.world.tile(10, 19).unwrap().flags & tr_core::tile::FLAG_ACTUATOR == 0,
            "the actuator came off"
        );
        assert!(
            app.items.iter().any(|d| d.kind == ACTUATOR_ITEM),
            "netMode != 1: the host still spawns the 849 drop"
        );
        assert_eq!(
            app.dust.slots().iter().filter(|d| d.active).count(),
            dust_before,
            "netMode == 2: no dust puffs on the host"
        );
        // Wire arm.
        let mut app = flow_app(None, vec![], vec![]);
        app.world = object_world();
        app.gfx_quality.max_dust_to_draw = 6000;
        app.audio.set_listener(host_listener());
        app.world.wires.set(10, 19, WireColor::Red, true);
        app.inventory[app.selected] = slot(510, 1);
        app.net = crate::app::NetRole::Host(crate::net::Server::start(0, String::new()).unwrap());
        let dust_before = app.dust.slots().iter().filter(|d| d.active).count();
        assert!(use_wiring_tool(&mut app, 10, 19), "the host cuts the wire");
        assert!(!app.world.wires.get(10, 19, WireColor::Red), "the wire came off");
        assert!(
            app.items.iter().any(|d| d.kind == WIRE_ITEM),
            "netMode != 1: the host still spawns the 530 drop"
        );
        assert_eq!(
            app.dust.slots().iter().filter(|d| d.active).count(),
            dust_before,
            "netMode == 2: no dust puffs on the host"
        );
        // The two cutter dust arms carry the host pre-draw gate; the item
        // drop's own RNG draws are legitimate host work.
        let src = include_str!("wiring.rs").replace("\r\n", "\n");
        let prod = &src[..src.find("mod tests {").expect("tests module")];
        let host_gate = "if !matches!(app.net, crate::app::NetRole::Host(_)) {";
        assert_eq!(
            prod.matches(host_gate).count(),
            2,
            "actuator + wire cutter dust arms refuse the host before any draw"
        );
    }
}
