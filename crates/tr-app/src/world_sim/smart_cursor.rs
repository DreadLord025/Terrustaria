//! The app-side smart-cursor seam — the `SmartCursorHelper.SmartCursorLookup`
//! call site (`Player.cs:25627`, `decompiled/Terraria/GameContent/SmartCursorHelper.cs`):
//! the once-per-frame re-point of the tile
//! target before the mining/placement arms run.
//!
//! The vanilla lookup runs inside `Player.Update`'s item check with the
//! player's held item and the `TileReachCheckSettings.Simple` region; the
//! port builds the same inputs from the `App` state, runs the core module's
//! chain, and hands the re-pointed cell back to the editing path. The
//! module's continuity locks live on `App` (`SmartCursorHelper`'s two
//! static `Point?` fields) and are reset by the lookup itself.

use crate::app::App;
use tr_core::smart_cursor::{self, Lookup};

/// The smart cursor's gate — the vanilla runtime state
/// (`Main.SmartCursorIsUsed` → `Main.SmartCursorWanted_Mouse`,
/// `Main.cs:3083-3099`/`:2193`): the press-edge flag flipped by the
/// left-Control toggle — `Main.cSmart` (`Main.cs:2185`),
/// `Player.TryToToggleSmartCursor` (`Player.cs:29053-29083`) — with
/// the `TR_SMARTCURSOR=0` pin as the debug kill switch.
///
/// The persisted `settings.smart_cursor_toggle` is the toggle-mode flag
/// (`Main.cSmartCursorModeIsToggleAndNotHold`, `Main.cs:2191`) and is
/// deliberately **not** read here: vanilla's wanted state defaults off
/// (`Main.cs:2193`) and is runtime-only.
pub(crate) fn enabled(app: &App) -> bool {
    static OFF: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let off = OFF.get_or_init(|| {
        std::env::var("TR_SMARTCURSOR")
            .map(|v| v == "0" || v.eq_ignore_ascii_case("off") || v.eq_ignore_ascii_case("false"))
            .unwrap_or(false)
    });
    app.smart_cursor_used && !*off
}

/// The held item's smart-cursor port fields — the C# reads
/// `Item.type/createTile/createWall/placeStyle/pick/axe/hammer` off the
/// held item.
fn item_port(app: &App) -> smart_cursor::ItemPort {
    let held = &app.inventory[app.selected];
    let (place_style, pick, axe, hammer) = match crate::registry::get(held.kind) {
        Some(d) => (d.place_style, d.pick as i32, d.axe as i32, d.hammer as i32),
        None => (0, 0, 0, 0),
    };
    smart_cursor::ItemPort {
        kind: held.kind,
        create_tile: crate::registry::place_tile(held.kind).map_or(-1, |t| t as i32),
        create_wall: crate::registry::place_wall(held.kind).map_or(-1, |t| t as i32),
        place_style,
        pick,
        axe,
        hammer,
    }
}

/// `SmartCursorHelper.cs:94-99` — the reach boost: the held item's
/// `tileBoost` plus the builder `blockRange` for the placing items
/// (`createWall > 0 || createTile > 0 || tileWand > 0`).
fn tile_boost(app: &App) -> i32 {
    let held = &app.inventory[app.selected];
    let def = crate::registry::get(held.kind);
    let mut num = def.map_or(0, |d| d.tile_boost);
    let create_tile = crate::registry::place_tile(held.kind).map_or(-1, |t| t as i32);
    let create_wall = crate::registry::place_wall(held.kind).map_or(-1, |t| t as i32);
    let tile_wand = def.map_or(-1, |d| d.tile_wand);
    if create_wall > 0 || create_tile > 0 || tile_wand > 0 {
        if let Some(p) = app.player.as_ref() {
            num += p.block_range;
        }
    }
    num
}

/// `Utils.Clamp(value, 10, maxTiles - 10)` (`Utils.cs:223-231`, the
/// `SmartCursorHelper.cs:86-87`/`:100-103` tile clamps): the C# generic
/// clamp tests the max first and the min second, so a degenerate world
/// (max < min) keeps the max instead of panicking. The port's worlds are
/// always larger, but the order is reproduced exactly.
fn clamp_tile(v: i32, max_tiles: i32) -> i32 {
    let max = max_tiles - 10;
    if v > max {
        max
    } else if v < 10 {
        10
    } else {
        v
    }
}

/// `TileReachCheckSettings.Simple.GetTileRegion` (`TileReachCheckSettings.cs:
/// 53-62`, over `GetRanges` `:28-51`): the reach rect around the player uses
/// the player's LIVE `tileRangeX/Y` (the journey/accessory/Toolbox grants in
/// `Player::tile_range_x/y`), times the Simple multiplier 1, capped at the
/// 20-tile `TileReachLimit`, plus the tool `tile_boost` (the C# `TB`). The
/// C# call site then clamps all four edges (`SmartCursorHelper.cs:100-103`).
fn reachable_rect(player: &crate::player::Player, tile_boost: i32) -> (i32, i32, i32, i32) {
    let x =
        (player.tile_range_x() as i32).min(smart_cursor::SIMPLE_TILE_REACH_LIMIT) + tile_boost;
    let y =
        (player.tile_range_y() as i32).min(smart_cursor::SIMPLE_TILE_REACH_LIMIT) + tile_boost;
    let lx = (player.x / 16.0) as i32 - x;
    // `TileReachCheckSettings.cs:59` — HX uses the LIVE `player.width`
    // (`(position.X + width) / 16`), not the 20 px `player::WIDTH` default.
    let hx = ((player.x + player.width) / 16.0).ceil() as i32 - 1 + x;
    let ly = (player.y / 16.0) as i32 - y;
    let hy = ((player.y + player.height) / 16.0).ceil() as i32 - 1 + y;
    (lx, ly, hx, hy)
}

/// `Player.cs:25627` — the lookup re-points the tile target; returns the
/// re-pointed `(x, y)` or `None` (nothing better was found). The
/// `screen_target` is the un-re-pointed cursor tile and `mouse` the mouse
/// world position.
///
/// `mouse`/`tx,ty` arrive from the caller's `App::mouse_world(screen)`
/// (`Main.MouseWorld`, `Main.cs:2747-2757` + `PlayerInput.SetZoom_MouseInWorld`,
/// `PlayerInput.cs:2563-2577`): `camera + (pointer - screen/2) / RenderZoom`.
/// The caller already applies the `ForcedMinimumZoom` factor the old bare
/// `GameZoomTarget` mapping missed (bug 44), so no rescale happens here — the
/// smart-cursor box drawn by `render/tile_outlines.rs` maps the cell back with
/// that same RenderZoom and stays 1:1 with the cursor.
pub(crate) fn repoint(app: &mut App, tx: i32, ty: i32, mouse: (f32, f32)) -> Option<(i32, i32)> {
    // `SmartCursorHelper.cs:63` — `Main.SmartCursorShowing = false` runs at
    // the head of every `SmartCursorLookup`, before the early returns.
    app.smart_interact.smart_cursor_showing = false;
    if !enabled(app) {
        // `SmartCursorHelper.cs:64-72` — the reset arm runs BEFORE the
        // `!Main.SmartCursorIsUsed` return: with the smart cursor off both
        // continuity locks clear. The core lookup never runs on this path
        // (`!enabled`), so its reset arm is unreachable here.
        app.smart_cursor.locked_desired_direction = None;
        app.smart_cursor.locked_continuity_coords = None;
        return None;
    }
    // `SmartCursorHelper.cs:86-87` — the screen target is `Utils.Clamp`ed to
    // the 10-tile world margin before any step or the block gate reads it.
    let (tx, ty) = (
        clamp_tile(tx, app.world.width),
        clamp_tile(ty, app.world.height),
    );
    let Some(player) = app.player.as_ref() else {
        return None;
    };
    let (start_x, start_y, end_x, end_y) = reachable_rect(player, tile_boost(app));
    // `:100-103` — the four reachable-rect edges get the same clamp.
    let (start_x, start_y, end_x, end_y) = (
        clamp_tile(start_x, app.world.width),
        clamp_tile(start_y, app.world.height),
        clamp_tile(end_x, app.world.width),
        clamp_tile(end_y, app.world.height),
    );
    // `SmartCursorHelper.cs:106-116` — the `_grappleTargets` fill: the
    // centers of the ATTACHED hooks in `player.grappling[0..grapCount]`
    // (`Projectile.cs:53615-53618`/`:53774-53775`), NOT every active
    // aiStyle-7 slot (an in-flight hook is not registered yet). The port's
    // `Projectiles::hook_reg(owner)` mirrors that list; the
    // slot's `grapple_center` is its `Center`.
    let (reg, count) = app.projectiles.hook_reg(app.local_id as u8);
    let grapple_centers: Vec<(f32, f32)> = reg[..count]
        .iter()
        .map(|&i| {
            let pr = &app.projectiles.slots()[i as usize];
            (pr.grapple_center.x, pr.grapple_center.y)
        })
        .collect();
    let grapple_targets = smart_cursor::grapple_target_cells(&grapple_centers);
    // `SmartCursorHelper.cs:177-191` — the item-type gate BEFORE the
    // inventory scan: no paint lookup for anything but the four tools.
    // `HeldItem => inventory[selectedItem]` (`Player.cs:3853`) — an emptied
    // slot is `SetDefaults(0)` air, so the count gate is the port's IsAir.
    let held_kind = app.inventory[app.selected].kind;
    let (paint_lookup, paint_coating_lookup) =
        if matches!(held_kind, 1071 | 1543 | 1072 | 1544) && app.inventory[app.selected].count > 0 {
            match crate::item::find_paint_or_coating(&app.inventory, &app.equip) {
                Some(s) => {
                    let d = crate::registry::get(s.kind);
                    (
                        d.map_or(0, |d| d.paint as u32),
                        d.map_or(0, |d| d.paint_coating as u32),
                    )
                }
                None => (0, 0),
            }
        } else {
            (0, 0)
        };
    // `Main.player[0..255)` / `Main.npc[0..Main.maxNPCs)` — the entity
    // hitboxes `Step_Boulders` (`SmartCursorHelper.cs:941-949`) and
    // `Collision.EmptyTile` (`Collision.cs:1368-1381`) veto against: the
    // local player (`active && !dead && !ghost`), the remote peers (not
    // dead; A05-0160 / `Collision.cs:1370` also excludes `ghost` —
    // `control_flags_b` bit 6, `MessageBuffer.cs:1041`) and the live NPCs
    // (`hp > 0`).
    let mut player_hitboxes = Vec::new();
    if !player.dead && !player.ghost {
        player_hitboxes.push(smart_cursor::PlayerHitbox {
            position: (player.x, player.y),
            width: player.width as i32,
            height: player.height as i32,
        });
    }
    for peer in app.remote_players.values() {
        if !peer.dead && !peer.control_flags_b.get(6) {
            let (x, y, w, h) = peer.hitbox();
            player_hitboxes.push(smart_cursor::PlayerHitbox {
                position: (x as f32, y as f32),
                width: w,
                height: h,
            });
        }
    }
    let npc_hitboxes: Vec<smart_cursor::PlayerHitbox> = app
        .npcs
        .iter()
        .filter(|n| n.hp > 0)
        .map(|n| {
            let (w, h) = n.size();
            smart_cursor::PlayerHitbox {
                position: (n.x, n.y),
                width: w as i32,
                height: h as i32,
            }
        })
        .collect();
    // A05-0162 / `SmartCursorHelper.cs:2517-2571` — the mine-solids vote's
    // client tie-break: `Main.netMode == 1` gates the neighbour-miner scan
    // over `Main.player[0..255)`.
    let is_mp_client = crate::bug_net::app_net_mode(app) == 1;
    let mp_miners = if is_mp_client {
        mp_miner_counts(app, player)
    } else {
        Default::default()
    };
    let lookup = Lookup {
        grapple_targets,
        item: item_port(app),
        mouse,
        screen_target: (tx, ty),
        start_x,
        start_y,
        end_x,
        end_y,
        weather: tr_core::growth::WeatherCtx {
            raining: app.rain.is_raining(),
            cloud_alpha: app.rain.visual_alpha(),
            // `Main.remixWorld` — the world's REMIX seed flag (`WorldGen.cs:66797-66805`).
            remix_world: app.world.seeds.contains(tr_core::seeds::SeedFlags::REMIX),
        },
        // `TryFindingPaintInplayerInventory` (`SmartCursorHelper.cs:177-191`,
        // called at `:93`): only the held brush/roller reads the inventory —
        // `Player.FindPaintOrCoating` (`Player.cs:42327-42344`)'s pick fills
        // both lookups (`coatingLookup = item.paintCoating; paintLookup =
        // item.paint`), every other held kind keeps 0/0 (W4-g79).
        paint_lookup,
        paint_coating_lookup,
        smart_blocks_enabled: app.settings.smart_blocks,
        // `Player.SmartCursorSettings.SmartAxeAfterPickaxe` (`Player.cs:333-334`)
        // — the persisted Smart Cursor Priority row (`settings.smart_axe_first`,
        // `IngameOptions.cs:1399-1440`): false runs the axe step before the
        // pickaxe family, true after it (`SmartCursorHelper.cs:118-128`).
        smart_axe_after_pickaxe: app.settings.smart_axe_first,
        // `Player.controlUseItem` — the continuity lock's held-button
        // condition. C# sets it from MouseLeft only (`TriggersSet.cs:837-843`);
        // MouseRight is `controlUseTile` (`:865-868`), the port's `place_down`.
        use_item_held: app.mine_down,
        // `WiresUI.Settings.ToolMode` (`WiresUI.cs:23`) — the multicolor
        // wrench's channel bitfield, owned by the App since S1-W4-g81
        // (the radial's petal clicks XOR it, `ui/wires_ui.rs`).
        tool_mode: app.wire_tool_mode,
        // `SmartCursorHelper.cs:1506-1507` / `:1518` — `Step_ActuationRod`
        // reads `providedInfo.player.ActuationRodLock` / `…LockSetting`
        // (the port's live Player fields, written by the rod arm
        // `editing/wiring.rs:200-203` and cleared on release).
        actuation_rod_lock: player.actuation_rod_lock,
        actuation_rod_lock_setting: player.actuation_rod_lock_setting,
        // `PlayerInput.UsingGamepad` — always false: the port has no gamepad
        // input layer (keyboard+mouse only, docs/ANALYSIS.md "Smart cursor");
        // A05-0161: the gamepad branches stay parked with it.
        using_gamepad: false,
        gamepad_idle: false,
        // `Player.gravDir` — the port has no gravity flip (1.0).
        grav_dir: 1.0,
        // `Player.direction` — the live facing (`player.facing`: 1 = right,
        // -1 = left). The gamepad override (the only reader) stays off until
        // the port grows gamepad input.
        direction: player.facing,
        // A05-0162 / `Main.netMode == 1` — the live net mode, not a
        // singleplayer constant (`SmartCursorHelper.cs:2517-2571`).
        is_mp_client,
        mp_miners,
        player_position: (player.x, player.y),
        // `Step_Pickaxe_MineSolids` takes the LIVE `player.width` in C#
        // (`SmartCursorHelper.cs:124`), not the 20 px default.
        player_width: player.width as i32,
        player_height: player.height as i32,
        player_hitboxes,
        npc_hitboxes,
    };
    let found = smart_cursor::smart_cursor_lookup(&app.world, &lookup, -1, -1, &mut app.smart_cursor);
    // `SmartCursorHelper.cs:1684`/`:1726` — `Step_Hammers`' commit writes
    // `player.poundRelease = false`; the core reports it through
    // `ContinuityState::hammer_hit`, applied to the app latch here before the
    // mining/hammer arms of this tick read it.
    if app.smart_cursor.hammer_hit {
        app.pound_release = false;
    }
    // `SmartCursorHelper.cs:159-161` — a claimed cell writes
    // `Main.SmartCursorX/Y` and raises `Main.SmartCursorShowing`.
    if let Some((x, y)) = found {
        app.smart_interact.smart_cursor_x = x;
        app.smart_interact.smart_cursor_y = y;
        app.smart_interact.smart_cursor_showing = true;
    }
    found
}

/// `SmartCursorHelper.cs:2517-2571` — the client-only miners scan over
/// `Main.player[0..255)`: a lower-id active non-dead pick-holder swinging
/// within 8 px increments `near_before`, within 80 px with |dY| ≤ 12
/// increments `far_before`; a higher-id one within 8 px increments
/// `near_after`. The port's `remote_players` entries are the active peers
/// (their records exist only while connected; `PlayerNet::active` is not
/// maintained — the `host_player_active` convention), and the local seat is
/// `local_id`. Centers use `getRect()` size (`PlayerNet::hitbox`), matching
/// `Entity.Center`; distances use `Vector2.Distance`'s `(float)sqrt(f32 sum)`.
fn mp_miner_counts(app: &App, player: &crate::player::Player) -> smart_cursor::MpMinerCounts {
    let (lx, ly) = player.center();
    let local_id = app.local_id;
    let mut counts = smart_cursor::MpMinerCounts::default();
    for (&id, peer) in &app.remote_players {
        if id == local_id || id >= 255 || peer.dead || peer.item_animation <= 0 {
            continue;
        }
        let held_slot = (peer.selected as u8).min(58);
        let held_pick = peer
            .inventory
            .get(&(held_slot as i16))
            .filter(|it| it.kind > 0)
            .and_then(|it| crate::registry::get(it.kind as u16))
            .map_or(0i32, |d| d.pick as i32);
        if held_pick <= 0 {
            continue;
        }
        let (_, _, w, h) = peer.hitbox();
        let cx = peer.x + w as f32 * 0.5;
        let cy = peer.y + h as f32 * 0.5;
        let dx = lx - cx;
        let dy = ly - cy;
        let dist = ((dx * dx + dy * dy) as f64).sqrt() as f32;
        if id < local_id {
            if dist <= 8.0 {
                counts.near_before += 1;
            }
            if dist <= 80.0 && dy.abs() <= 12.0 {
                counts.far_before += 1;
            }
        } else if dist <= 8.0 {
            counts.near_after += 1;
        }
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::item::ItemSlot;
    use crate::player::Player;
    use tr_core::tile::{FLAG_ACTIVE, Tile};

    /// A big world with a stone floor at y = 40, the player standing on it
    /// at tile (35, 40) and a torch in hand; the mouse at the tile below
    /// the cursor. The smart cursor is in use — the vanilla default is off
    /// (`Main.cs:67179`), so the lookup wiring is exercised with the runtime
    /// flag on (`gates_the_lookup` covers the off half).
    fn wiring_app() -> crate::app::App {
        let mut w = tr_core::World::new("w".into(), 120, 120);
        w.frame_important = vec![false; tr_core::tiledata::TILE_COUNT];
        for x in 0..120 {
            let i = w.index(x, 40);
            w.tiles[i] = Tile {
                kind: 1,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        let mut player = Player::spawn(&app.world);
        player.x = 35.0 * tr_core::TILE_PX;
        player.y = 40.0 * tr_core::TILE_PX;
        app.player = Some(player);
        app.smart_cursor_used = true;
        // The torch (item 8) in the selected slot.
        app.inventory[app.selected] = ItemSlot {
            kind: 8,
            name: "Torch",
            count: 1,
            prefix: 0,
        };
        app
    }

    /// A 200x150 empty world (the mine-solids/hammer beam's `InWorld` margin)
    /// with the player parked mid-world at (480, 660) and the smart cursor on.
    fn beam_app() -> crate::app::App {
        let mut w = tr_core::World::new("w".into(), 200, 150);
        w.frame_important = vec![false; tr_core::tiledata::TILE_COUNT];
        let mut app = flow_app(None, vec![], vec![]);
        app.world = w;
        let mut player = Player::spawn(&app.world);
        player.x = 480.0;
        player.y = 660.0;
        app.player = Some(player);
        app.smart_cursor_used = true;
        app
    }

    #[test]
    fn the_lookup_carries_the_grapple_hook_cell() {
        // `SmartCursorHelper.cs:106-116` — the reach rect's off-screen gate
        // fills `_grappleTargets` from the player's attached hooks
        // (`player.grappling[0..grapCount]`). `Step_Pickaxe_MineSolids`
        // (`:2449-2488`) skips a hooked cell, so the pickaxe beam reaches the
        // stone at (35, 41) with no hook and finds nothing once a hook latches
        // on that very cell — the lookup must carry the app's hook cell.
        let mut app = beam_app();
        let i = app.world.index(35, 41);
        app.world.tiles[i] = Tile {
            kind: 1,
            ..Default::default()
        };
        app.world.tiles[i].flags |= FLAG_ACTIVE;
        // The Iron Pickaxe (pick 40).
        app.inventory[app.selected] = ItemSlot {
            kind: 1,
            name: "Iron Pickaxe",
            count: 1,
            prefix: 0,
        };
        let mouse = (760.0, 681.0);
        assert_eq!(
            repoint(&mut app, 48, 41, mouse),
            Some((35, 41)),
            "the beam mines the stone on its way without a hook"
        );
        // Spawn the Hook (13) above the stone aimed down; the projectile pass
        // latches it on (35, 41) and registers it in `hook_reg`.
        app.projectiles.spawn_hook(
            crate::projectile::HOOK,
            glam::Vec2::new(35.0 * 16.0 + 8.0, 38.0 * 16.0),
            glam::Vec2::new(35.0 * 16.0 + 8.0, 42.0 * 16.0),
            16.0,
            0,
            0.0,
            app.local_id as u8,
            1,
        );
        let mut rng = tr_core::tile_light::FastRandom::new(1);
        for _ in 0..20 {
            app.projectiles.update(
                &mut app.world,
                &mut [],
                Some((490.0, 681.0)),
                None,
                None,
                crate::projectile::YoyoInputs::default(),
                crate::projectile::FlailInputs::default(),
                &mut rng,
                app.local_id as u8,
                false,
            );
        }
        let (reg, count) = app.projectiles.hook_reg(app.local_id as u8);
        assert_eq!(count, 1, "the hook latched and registered");
        let slot = &app.projectiles.slots()[reg[0] as usize];
        assert_eq!(
            (
                slot.grapple_center.x as i32 / 16,
                slot.grapple_center.y as i32 / 16
            ),
            (35, 41),
            "the hook's center cell is the beam's stone"
        );
        assert_eq!(
            repoint(&mut app, 48, 41, mouse),
            None,
            "the hooked cell is skipped, so the beam has no target"
        );
    }

    #[test]
    fn the_torch_lookup_repoints_above_the_floor() {
        // `Player.cs:25446` — the held torch's step re-points the cursor
        // from the floor cell (35, 41) to the empty cell above it (35, 39).
        let mut app = wiring_app();
        let found = repoint(&mut app, 35, 41, (35.0 * 16.0 + 8.0, 41.0 * 16.0 + 8.0));
        assert_eq!(
            found,
            Some((35, 39)),
            "the torch step re-points at the empty cell above the floor"
        );
        // A non-torch item cannot re-point (the pickaxe has no ported step
        // whose gate it passes).
        let mut axe_app = wiring_app();
        axe_app.inventory[axe_app.selected] = ItemSlot {
            kind: 1,
            name: "Iron Pickaxe",
            count: 1,
            prefix: 0,
        };
        assert_eq!(
            repoint(&mut axe_app, 35, 41, (35.0 * 16.0 + 8.0, 41.0 * 16.0 + 8.0)),
            None,
            "the pickaxe has no ported step"
        );
    }

    #[test]
    fn the_right_mouse_hold_resets_the_continuity_locks() {
        // `SmartCursorHelper.cs:64-68` resets both locks on
        // `!player.controlUseItem`; `controlUseItem` is MouseLeft only
        // (`TriggersSet.cs:837-843`) while MouseRight is `controlUseTile`
        // (`:865-868`) — the port's `place_down`. An RMB-only hold must clear
        // the locks; an LMB hold keeps them.
        let mut app = wiring_app();
        // Wood Platform 94 places platform tile 19 (`UsingSmartCursorWithContinuity`).
        app.inventory[app.selected] = ItemSlot {
            kind: 94,
            name: "Wood Platform",
            count: 1,
            prefix: 0,
        };
        let mouse = (35.0 * 16.0 + 8.0, 41.0 * 16.0 + 8.0);
        app.smart_cursor.locked_desired_direction = Some((1, 0));
        app.smart_cursor.locked_continuity_coords = Some((31, 39));
        // Only RMB (place_down = controlUseTile), LMB released.
        app.place_down = true;
        app.mine_down = false;
        let _ = repoint(&mut app, 35, 41, mouse);
        assert_eq!(
            app.smart_cursor.locked_desired_direction, None,
            "RMB-only resets the direction lock (:66)"
        );
        assert_eq!(
            app.smart_cursor.locked_continuity_coords, None,
            "RMB-only clears the coords lock (:67)"
        );
        // Counter-test: holding LMB keeps the locks.
        app.smart_cursor.locked_desired_direction = Some((1, 0));
        app.smart_cursor.locked_continuity_coords = Some((31, 39));
        app.place_down = false;
        app.mine_down = true;
        let _ = repoint(&mut app, 35, 41, mouse);
        assert_eq!(
            app.smart_cursor.locked_desired_direction,
            Some((1, 0)),
            "LMB keeps the direction lock"
        );
        assert_eq!(
            app.smart_cursor.locked_continuity_coords,
            Some((31, 39)),
            "LMB keeps the coords lock"
        );
    }

    #[test]
    fn the_smart_cursor_hammer_commit_clears_pound_release() {
        // `SmartCursorHelper.cs:1684`/`:1726` — `Step_Hammers`' commit writes
        // `player.poundRelease = false`. The core reports the commit through
        // `ContinuityState::hammer_hit`; `repoint` must apply it to the app's
        // `pound_release` latch.
        let mut app = beam_app();
        // The Iron Hammer (hammer 40).
        app.inventory[app.selected] = ItemSlot {
            kind: 7,
            name: "Iron Hammer",
            count: 1,
            prefix: 0,
        };
        // The beam's wall at (35, 41): the hammer commit clears the latch.
        let i = app.world.index(35, 41);
        app.world.tiles[i].wall = 1;
        app.pound_release = true;
        assert_eq!(
            repoint(&mut app, 48, 41, (760.0, 681.0)),
            Some((35, 41)),
            "the hammer beam commits the wall"
        );
        assert!(
            !app.pound_release,
            "the hammer commit clears poundRelease (:1684)"
        );
        // Negative control: no wall -> no commit -> the latch survives.
        let mut miss = beam_app();
        miss.inventory[miss.selected] = ItemSlot {
            kind: 7,
            name: "Iron Hammer",
            count: 1,
            prefix: 0,
        };
        miss.pound_release = true;
        assert_eq!(repoint(&mut miss, 48, 41, (760.0, 681.0)), None);
        assert!(miss.pound_release, "a hammer miss leaves the latch alone");
    }

    #[test]
    fn the_runtime_flag_gates_the_lookup() {
        // `Main.SmartCursorIsUsed` (`Main.cs:2889`) reads the runtime
        // `SmartCursorWanted_Mouse`, whose vanilla default is **off**
        // (`Main.cs:67179`) — a fresh app does not re-point.
        let mut app = wiring_app();
        app.smart_cursor_used = false;
        assert_eq!(
            repoint(&mut app, 35, 41, (35.0 * 16.0 + 8.0, 41.0 * 16.0 + 8.0)),
            None,
            "the runtime state off: no re-point"
        );
        // The press edge turns it on and the lookup runs. `Player.controlSmart`
        // is `Main.cSmart` — **LeftControl** (`Main.cs:67175`), not `cTorch`'s
        // LeftShift (`:67173`).
        app.world_key(winit::keyboard::KeyCode::ControlLeft);
        assert!(app.smart_cursor_used, "the Control press turns it on");
        assert_eq!(
            repoint(&mut app, 35, 41, (35.0 * 16.0 + 8.0, 41.0 * 16.0 + 8.0)),
            Some((35, 39)),
            "the runtime state on: the torch step re-points"
        );
        // The second press turns it back off and the lookup stands down.
        app.world_key(winit::keyboard::KeyCode::ControlLeft);
        assert!(!app.smart_cursor_used, "the second press turns it off");
        assert_eq!(
            repoint(&mut app, 35, 41, (35.0 * 16.0 + 8.0, 41.0 * 16.0 + 8.0)),
            None,
            "the runtime state off: no re-point"
        );
    }

    #[test]
    fn w4_g79_the_brush_lookup_repoints_at_the_unpainted_floor() {
        // `TryFindingPaintInplayerInventory` (`SmartCursorHelper.cs:93`/
        // `:177-191`): the held Paintbrush 1071 + Red Paint 1073 in the ammo
        // row fills paint_lookup = 1, so `Step_PaintBrush` (`:727-770`)
        // re-points at the closest block whose paint differs — the floor
        // row the mouse sits on. Without the paint the step stands down
        // (`:729`'s both-zero gate) and nothing else re-points a brush.
        let mut app = wiring_app();
        app.inventory[app.selected] = ItemSlot {
            kind: 1071,
            name: "Paintbrush",
            count: 1,
            prefix: 0,
        };
        assert_eq!(
            repoint(&mut app, 35, 40, (35.0 * 16.0 + 8.0, 40.0 * 16.0 + 8.0)),
            None,
            "no paint selected: the brush step refuses"
        );
        app.equip.ammo[0] = ItemSlot { kind: 1073, name: "Red Paint", count: 99, prefix: 0 };
        assert_eq!(
            repoint(&mut app, 35, 40, (35.0 * 16.0 + 8.0, 40.0 * 16.0 + 8.0)),
            Some((35, 40)),
            "the unpainted floor cell needs the paint"
        );
        // Paint the target cell red: the step no longer claims it, and the
        // closest other floor cell wins instead.
        let i = app.world.index(35, 40);
        app.world.tiles[i].set_paint(1);
        assert_eq!(
            repoint(&mut app, 35, 40, (35.0 * 16.0 + 8.0, 40.0 * 16.0 + 8.0)),
            Some((34, 40)),
            "the painted cell is skipped; the first closest neighbour wins"
        );
    }

    #[test]
    fn w4_g79_the_glow_coating_lookup_and_the_non_tool_gate() {
        // The coating half (`SmartCursorHelper.cs:186-189`): Glow Paint
        // 4668 fills paint_coating_lookup = 1 and the brush claims every
        // block without the Glow bit. A non-tool held kind never scans
        // (`:182`'s four-id gate) even with paint stocked.
        let mut app = wiring_app();
        app.inventory[app.selected] = ItemSlot {
            kind: 1543,
            name: "Spectre Paintbrush",
            count: 1,
            prefix: 0,
        };
        app.equip.ammo[2] = ItemSlot { kind: 4668, name: "Glow Paint", count: 99, prefix: 0 };
        assert_eq!(
            repoint(&mut app, 35, 40, (35.0 * 16.0 + 8.0, 40.0 * 16.0 + 8.0)),
            Some((35, 40)),
            "the un-Glowed floor needs the coating"
        );
        let i = app.world.index(35, 40);
        app.world.tiles[i].flags |= tr_core::tile::FLAG_FULLBRIGHT;
        assert_eq!(
            repoint(&mut app, 35, 40, (35.0 * 16.0 + 8.0, 40.0 * 16.0 + 8.0)),
            Some((34, 40)),
            "the Glow-coated cell is skipped"
        );
        // The torch does not read the paint inventory (`:182`).
        app.inventory[app.selected] = ItemSlot { kind: 8, name: "Torch", count: 1, prefix: 0 };
        assert_eq!(
            repoint(&mut app, 35, 41, (35.0 * 16.0 + 8.0, 41.0 * 16.0 + 8.0)),
            Some((35, 39)),
            "the torch step still runs its own re-point"
        );
    }

    #[test]
    fn the_persisted_toggle_is_not_the_runtime_state() {
        // `settings.smart_cursor_toggle` is the toggle-mode flag
        // (`Main.cSmartCursorModeIsToggleAndNotHold`, `Main.cs:67178`), not
        // the wanted state: it stays a saved key that no longer gates the
        // lookup either way.
        let mut app = wiring_app();
        app.settings.smart_cursor_toggle = false;
        assert_eq!(
            repoint(&mut app, 35, 41, (35.0 * 16.0 + 8.0, 41.0 * 16.0 + 8.0)),
            Some((35, 39)),
            "the setting off does not disable the runtime smart cursor"
        );
        let mut app = wiring_app();
        app.settings.smart_cursor_toggle = true;
        app.smart_cursor_used = false;
        assert_eq!(
            repoint(&mut app, 35, 41, (35.0 * 16.0 + 8.0, 41.0 * 16.0 + 8.0)),
            None,
            "the setting on does not enable the runtime smart cursor"
        );
    }

    /// Bug 44 / B04 — the mouse→world seam divides by
    /// `Main.GameViewMatrix.RenderZoom` (`Main.cs:61999`:
    /// `ForcedMinimumZoom * GameZoomTarget`), not by the bare GameZoomTarget,
    /// and `repoint` trusts that render-corrected point instead of rescaling
    /// it a second time. The negative control (bare zoom) must miss the cell.
    #[test]
    fn b04_the_mouse_world_uses_the_render_zoom_1_to_1() {
        // `Main.MouseWorld` (`Main.cs:2747-2757`) via
        // `PlayerInput.SetZoom_MouseInWorld` (`PlayerInput.cs:2563-2577`):
        // ... = camera + (raw - screen/2) / RenderZoom.
        // `Main.DrawSmartCursor` (`Main.cs:46616-46617`) maps the cell back
        // with `GameViewMatrix.ZoomMatrix`, i.e. the same RenderZoom.
        let mut app = wiring_app();
        let camera = glam::Vec2::new(1600.0, 900.0);
        let screen = glam::Vec2::new(3840.0, 2160.0); // ForcedMinimumZoom 2
        let raw = glam::Vec2::new(1920.0 + 800.0, 1080.0);
        app.camera = camera;
        app.mouse_pos = raw;
        app.zoom = 1.0;
        let corrected = app.mouse_world(screen);
        assert_eq!(
            corrected,
            camera + glam::Vec2::new(400.0, 0.0),
            "RenderZoom 2 halves the camera-relative offset"
        );
        // The tile containing the corrected point maps back through the draw
        // transform to the cursor's own screen rect (1:1).
        let render_zoom = 2.0;
        let tx = (corrected.x / tr_core::TILE_PX).floor();
        let box_x = (tx * tr_core::TILE_PX - camera.x) * render_zoom + screen.x * 0.5;
        assert!(
            box_x <= raw.x && raw.x < box_x + tr_core::TILE_PX * render_zoom,
            "the cell rect [{box_x}, {}) must contain the cursor x {}",
            box_x + tr_core::TILE_PX * render_zoom,
            raw.x
        );
        // Negative control: the bare-zoom tile does NOT contain the cursor —
        // the ratio bug the old call sites had.
        let bad = camera + (raw - screen * 0.5) / app.zoom;
        let bad_tx = (bad.x / tr_core::TILE_PX).floor();
        let bad_x = (bad_tx * tr_core::TILE_PX - camera.x) * render_zoom + screen.x * 0.5;
        assert!(
            !(bad_x <= raw.x && raw.x < bad_x + tr_core::TILE_PX * render_zoom),
            "the old App::zoom-only tile [{bad_x}, {}) must miss the cursor x {}",
            bad_x,
            raw.x
        );
    }

    /// F025 c2904 — `SmartCursorHelper.cs:94-99`: the smart-cursor reach
    /// boost is `item.tileBoost` plus `player.blockRange` ONLY for the
    /// placing items (`createWall > 0 || createTile > 0 || tileWand > 0`).
    #[test]
    fn f025_c2904_the_reach_boost_carries_tile_boost_and_block_range() {
        let mut app = wiring_app();
        // Torch (createTile 4): a placing item, tileBoost 0 -> the Builder
        // potion's blockRange (+1) is added.
        app.player.as_mut().unwrap().block_range = 1;
        assert_eq!(tile_boost(&app), 1, "torch + blockRange 1");
        // Wrench 509: tileBoost 20, createTile/createWall/tileWand all -1 ->
        // the blockRange gate is closed (C# `:95`), so 20 alone.
        app.inventory[app.selected] = ItemSlot {
            kind: 509,
            name: "Wrench",
            count: 1,
            prefix: 0,
        };
        assert_eq!(tile_boost(&app), 20, "wrench: tileBoost only");
        // Hive Wand 1129 (tileWand 1124, createTile 225): placing -> adds 1.
        app.inventory[app.selected] = ItemSlot {
            kind: 1129,
            name: "Hive Wand",
            count: 1,
            prefix: 0,
        };
        assert_eq!(tile_boost(&app), 1, "hive wand + blockRange 1");
        // Dirt Block 2 is TileID 0: the C# `createTile > 0` test excludes it.
        app.inventory[app.selected] = ItemSlot {
            kind: 2,
            name: "Dirt Block",
            count: 1,
            prefix: 0,
        };
        assert_eq!(tile_boost(&app), 0, "createTile 0 fails the `> 0` gate");
        // Iron Pickaxe 1: no tileBoost and no placement -> 0.
        app.inventory[app.selected] = ItemSlot {
            kind: 1,
            name: "Iron Pickaxe",
            count: 1,
            prefix: 0,
        };
        assert_eq!(tile_boost(&app), 0, "pickaxe: no boost");
    }

    /// F303 c2905 — `TileReachCheckSettings.cs:28-31`/`:53-62` +
    /// `SmartCursorHelper.cs:99-103`: the Simple reach rect uses the
    /// player's live `tileRangeX/Y` (journey `far_placement_range` or the
    /// accessory/Toolbox grants), not the hardcoded 5/3 default. The
    /// default 5-tile X reach stops the torch scan at column 41; with
    /// `far_placement_range` (18/14) the floor cell 15 columns right is in
    /// reach.
    #[test]
    fn f303_c2905_the_reach_rect_uses_the_player_tile_range() {
        let mut app = wiring_app();
        let mouse = (50.0 * 16.0 + 8.0, 39.0 * 16.0 + 8.0);
        assert_eq!(
            repoint(&mut app, 50, 39, mouse),
            Some((41, 39)),
            "default tileRangeX 5 stops the torch scan at column 41"
        );
        app.player.as_mut().unwrap().far_placement_range = true;
        assert_eq!(
            repoint(&mut app, 50, 39, mouse),
            Some((50, 39)),
            "farPlacementRange tileRangeX 18 reaches the floor cell at 50"
        );
    }

    /// F303 c2905 — `SmartCursorHelper.cs:64-72`: the continuity-lock
    /// reset runs at the head of every `SmartCursorLookup` BEFORE the
    /// `!Main.SmartCursorIsUsed` return, so the smart cursor being off
    /// clears both static locks (`_lockedDesiredDirection`/
    /// `_lockedContinuityCoords`) even though the lookup then stands down.
    #[test]
    fn f303_c2905_the_disabled_lookup_resets_the_continuity_locks() {
        let mut app = wiring_app();
        app.smart_cursor.locked_desired_direction = Some((1, 0));
        app.smart_cursor.locked_continuity_coords = Some((35, 39));
        app.smart_cursor_used = false;
        assert_eq!(
            repoint(&mut app, 35, 41, (35.0 * 16.0 + 8.0, 41.0 * 16.0 + 8.0)),
            None,
            "the runtime state off: no re-point"
        );
        assert_eq!(
            app.smart_cursor.locked_desired_direction, None,
            "the lock reset (:66)"
        );
        assert_eq!(
            app.smart_cursor.locked_continuity_coords, None,
            "the coords reset (:67)"
        );
    }

    /// F303 c2906 — `SmartCursorHelper.cs:1506-1507`/`:1518`: the actuation
    /// rod's smart-cursor filter reads `player.ActuationRodLock` /
    /// `ActuationRodLockSetting`; the app passes the live Player fields into
    /// the core lookup (`Step_ActuationRod` accepts only a cell whose
    /// `inActive()` matches the setting while locked).
    #[test]
    fn f303_c2906_the_actuation_rod_lock_comes_from_the_player() {
        let mut app = wiring_app();
        app.inventory[app.selected] = ItemSlot {
            kind: 3620,
            name: "Actuation Rod",
            count: 1,
            prefix: 0,
        };
        // An active actuated cell (inActive() == false) in the empty cell
        // above the floor: the rod's only target in reach.
        let i = app.world.index(35, 39);
        app.world.tiles[i] = Tile { kind: 1, ..Default::default() };
        app.world.tiles[i].flags |= FLAG_ACTIVE | tr_core::tile::FLAG_ACTUATOR;
        let mouse = (35.0 * 16.0 + 8.0, 39.0 * 16.0 + 8.0);
        assert_eq!(
            repoint(&mut app, 35, 39, mouse),
            Some((35, 39)),
            "the unlocked rod claims the actuated cell"
        );
        {
            let p = app.player.as_mut().unwrap();
            p.actuation_rod_lock = true;
            p.actuation_rod_lock_setting = false; // matches inActive() == false
        }
        assert_eq!(
            repoint(&mut app, 35, 39, mouse),
            Some((35, 39)),
            "the matching lock setting still claims the cell"
        );
        app.player.as_mut().unwrap().actuation_rod_lock_setting = true; // mismatch
        assert_eq!(
            repoint(&mut app, 35, 39, mouse),
            None,
            "the mismatched lock setting refuses the cell (:1518)"
        );
    }

    /// A05-0160 / `Collision.cs:1370` — `Collision.EmptyTile`'s player loop is
    /// `active && !dead && !ghost`: a ghost remote peer must not veto a clay
    /// pot candidate, while a non-ghost peer still does.
    #[test]
    fn a05_0160_ghost_remote_peer_does_not_veto_empty_tile() {
        let mut app = wiring_app();
        app.inventory[app.selected] = ItemSlot {
            kind: 222, // Clay Pot (createTile 78)
            name: "Clay Pot",
            count: 1,
            prefix: 0,
        };
        // The mouse sits on the (41, 39) floor-adjacent cell, the reach rect's
        // right edge; the peer box (656..676, 624..666) covers that cell
        // (656..672, 624..640) but not (40, 39) (640..656).
        let mouse = (41.0 * 16.0 + 8.0, 39.0 * 16.0 + 8.0);
        let mut peer = crate::net::PlayerNet {
            id: 7,
            x: 41.0 * 16.0,
            y: 39.0 * 16.0,
            ..Default::default()
        };
        peer.control_flags_b.set(6, true); // ghost (`MessageBuffer.cs:1041`)
        app.remote_players.insert(7, peer);
        assert_eq!(
            repoint(&mut app, 41, 39, mouse),
            Some((41, 39)),
            "a ghost peer does not veto the pot cell"
        );
        app.remote_players
            .get_mut(&7)
            .unwrap()
            .control_flags_b
            .set(6, false);
        assert_eq!(
            repoint(&mut app, 41, 39, mouse),
            Some((40, 39)),
            "a non-ghost peer vetoes the pot cell"
        );
    }

    /// A05-0161 — the port has no gamepad input layer (`PlayerInput.UsingGamepad`
    /// is always false, docs/ANALYSIS.md), so the gamepad branches stay parked;
    /// `Player.direction` however comes from the live `player.facing`, not a
    /// hardcoded right-facing constant.
    #[test]
    fn a05_0161_direction_comes_from_the_live_player_facing() {
        let src = include_str!("smart_cursor.rs").replace("\r\n", "\n");
        assert!(
            src.contains("direction: player.facing,"),
            "repoint passes the live Player.direction (player.facing)"
        );
    }

    /// A05-0162 / `SmartCursorHelper.cs:2517-2571` — the client-only tie-break
    /// counts: lower-id swinging pick-holders within 8 px (`near_before`) and
    /// within 80 px with |dY| ≤ 12 (`far_before`); higher-id ones within 8 px
    /// (`near_after`). Dead, non-swinging, non-pick and out-of-range peers do
    /// not count.
    #[test]
    fn a05_0162_mp_miner_counts_scan_lower_and_higher_ids() {
        let mut app = beam_app();
        app.local_id = 5;
        // Local centre: (480 + 10, 660 + 21) = (490, 681).
        let insert = |app: &mut crate::app::App,
                      id: u32,
                      dx: f32,
                      dy: f32,
                      anim: i16,
                      item: Option<i16>,
                      dead: bool| {
            let mut p = crate::net::PlayerNet {
                id,
                x: 480.0 + dx,
                y: 660.0 + dy,
                item_animation: anim,
                selected: 0,
                dead,
                ..Default::default()
            };
            if let Some(kind) = item {
                p.inventory.insert(
                    0,
                    crate::net::NetItem {
                        kind,
                        stack: 1,
                        ..Default::default()
                    },
                );
            }
            app.remote_players.insert(id, p);
        };
        // Lower id, same spot, swinging Iron Pickaxe (kind 1, pick 40):
        // counts in both near_before and far_before.
        insert(&mut app, 2, 0.0, 0.0, 10, Some(1), false);
        // Lower id, 40 px away horizontally: far_before only.
        insert(&mut app, 3, 40.0, 0.0, 10, Some(1), false);
        // Lower id, 40 px away with |dY| 20 > 12: far_before refuses.
        insert(&mut app, 4, 40.0, 20.0, 10, Some(1), false);
        // The local seat itself is skipped.
        insert(&mut app, 5, 0.0, 0.0, 10, Some(1), false);
        // Higher id, 3 px away, swinging pick: near_after.
        insert(&mut app, 7, 3.0, 0.0, 10, Some(1), false);
        // Not swinging (itemAnimation == 0): ignored.
        insert(&mut app, 8, 0.0, 0.0, 0, Some(1), false);
        // Swinging a torch (pick 0): ignored.
        insert(&mut app, 9, 0.0, 0.0, 10, Some(8), false);
        // Dead: ignored.
        insert(&mut app, 10, 0.0, 0.0, 10, Some(1), true);
        // Higher id, 40 px away: the high-id loop only counts <= 8 px.
        insert(&mut app, 11, 40.0, 0.0, 10, Some(1), false);
        let player = app.player.as_ref().unwrap();
        let c = mp_miner_counts(&app, player);
        assert_eq!(c.near_before, 1, "num13: lower-id miners within 8 px");
        assert_eq!(c.far_before, 2, "num14: lower-id miners within 80 px, |dY| <= 12");
        assert_eq!(c.near_after, 1, "num15: higher-id miners within 8 px");
        // The lookup is wired to the live net mode, not a constant.
        let src = include_str!("smart_cursor.rs").replace("\r\n", "\n");
        assert!(
            src.contains("let is_mp_client = crate::bug_net::app_net_mode(app) == 1;"),
            "is_mp_client reads the live Main.netMode"
        );
    }
}
