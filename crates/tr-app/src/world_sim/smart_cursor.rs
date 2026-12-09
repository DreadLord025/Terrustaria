//! The app-side smart-cursor seam — the `SmartCursorHelper.SmartCursorLookup`
//! call site (`Player.cs:25446`): the once-per-frame re-point of the tile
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
/// `Main.cs:2011`/`:2889`): the press-edge flag flipped by the
/// left-Control toggle — `Main.cSmart` (`Main.cs:67175`),
/// `Player.TryToToggleSmartCursor` (`Player.cs:28814-28820`) — with
/// the `TR_SMARTCURSOR=0` pin as the debug kill switch.
///
/// The persisted `settings.smart_cursor_toggle` is the toggle-mode flag
/// (`Main.cSmartCursorModeIsToggleAndNotHold`, `Main.cs:67178`) and is
/// deliberately **not** read here: vanilla's wanted state defaults off
/// (`Main.cs:67179`) and is runtime-only.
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

/// `SmartCursorHelper.cs:94-101` — the reach boost: the held item's
/// `tileBoost` plus the builder `blockRange` for the placing items. The
/// port carries neither (both are potion/gizmo state), so the boost stays
/// 0.
fn tile_boost(app: &App) -> i32 {
    let _ = app; // tileBoost/blockRange unported — 0 either way
    0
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

/// The render zoom the world is actually drawn at — `Main.GameViewMatrix.
/// RenderZoom` (`Main.cs:61999`): the `ForcedMinimumZoom` floor
/// (`Main.cs:61989-61994`, `max(1, screenWidth / MaxWorldViewSize.X,
/// screenHeight / MaxWorldViewSize.Y)`) times the clamped `GameZoomTarget`
/// (the port's [`App::zoom`]). The pixel draw maps
/// `(world - camera) * this + screen/2`; the mouse inverse divides by the same
/// value.
fn render_zoom(app: &App) -> f32 {
    let (sw, sh) = app.screen_size();
    crate::app::App::forced_minimum_zoom((sw, sh)) * app.zoom
}

/// `Main.MouseWorld` (`Main.cs:2747-2757`) with `PlayerInput.SetZoom_MouseInWorld`
/// (`PlayerInput.cs:2528-2542`): `MouseWorld = screenPosition + screen/2 +
/// (raw - screen/2) / RenderZoom` = `camera + (raw - screen/2) / RenderZoom`.
///
/// `reported` is the caller's mapping with the bare `GameZoomTarget`
/// (`camera + (raw - screen/2) / GameZoomTarget`), so on a forced-minimum-zoom
/// view its camera-relative offset is `RenderZoom / GameZoomTarget` too large.
/// Rescaling it by `GameZoomTarget / RenderZoom` recovers the vanilla point
/// (pixel-exact: the same `ForcedMinimumZoom` term is the whole difference).
fn mouse_world_at_render_zoom(
    reported: (f32, f32),
    camera: (f32, f32),
    game_zoom: f32,
    render_zoom: f32,
) -> (f32, f32) {
    let scale = if render_zoom.abs() > f32::EPSILON {
        game_zoom / render_zoom
    } else {
        1.0
    };
    (
        camera.0 + (reported.0 - camera.0) * scale,
        camera.1 + (reported.1 - camera.1) * scale,
    )
}

/// `Player.cs:25446` — the lookup re-points the tile target; returns the
/// re-pointed `(x, y)` or `None` (nothing better was found). The
/// `screen_target` is the un-re-pointed cursor tile and `mouse` the mouse
/// world position.
///
/// `mouse`/`tx,ty` arrive from the caller's `App::zoom`-only mapping
/// (`world_sim/editing.rs`: `camera + (pointer - screen/2) / zoom`). Vanilla's
/// `Main.MouseWorld` divides the pointer by `Main.GameViewMatrix.RenderZoom`
/// instead (`Main.cs:2747-2757` + `PlayerInput.SetZoom_MouseInWorld`,
/// `PlayerInput.cs:2528-2542`), and `ForcedMinimumZoom` (`Main.cs:61989-61994`)
/// makes that product `bg_zoom * zoom` at a large backbuffer. This seam
/// re-derives the vanilla point/tile from the reported one (see
/// [`mouse_world_at_render_zoom`]) so the smart-cursor box drawn by
/// `render/tile_outlines.rs` — which already maps the cell back with that same
/// RenderZoom — stays 1:1 with the cursor (bug 44).
pub(crate) fn repoint(app: &mut App, tx: i32, ty: i32, mouse: (f32, f32)) -> Option<(i32, i32)> {
    // `SmartCursorHelper.cs:63` — `Main.SmartCursorShowing = false` runs at
    // the head of every `SmartCursorLookup`, before the early returns.
    app.smart_interact.smart_cursor_showing = false;
    if !enabled(app) {
        return None;
    }
    // `Main.MouseWorld` (`Main.cs:2747-2757` + `PlayerInput.cs:2528-2542`):
    // undo the caller's missing `ForcedMinimumZoom` factor. With the floor at
    // 1 the transforms agree and the caller's tile is authoritative; on a
    // 2560x1440/4K backbuffer the old tile sat `ForcedMinimumZoom` times too
    // far from the camera and the selection cell ran away from the cursor.
    let rz = render_zoom(app);
    let mouse = mouse_world_at_render_zoom(mouse, (app.camera.x, app.camera.y), app.zoom, rz);
    let (tx, ty) = if (rz - app.zoom).abs() < f32::EPSILON {
        (tx, ty)
    } else {
        (
            (mouse.0 / tr_core::TILE_PX).floor() as i32,
            (mouse.1 / tr_core::TILE_PX).floor() as i32,
        )
    };
    // `SmartCursorHelper.cs:86-87` — the screen target is `Utils.Clamp`ed to
    // the 10-tile world margin before any step or the block gate reads it.
    let (tx, ty) = (
        clamp_tile(tx, app.world.width),
        clamp_tile(ty, app.world.height),
    );
    let Some(player) = app.player.as_ref() else {
        return None;
    };
    let (start_x, start_y, end_x, end_y) = smart_cursor::reachable_rect(
        (player.x, player.y),
        crate::player::WIDTH as i32,
        player.height as i32,
        tile_boost(app),
    );
    // `:100-103` — the four reachable-rect edges get the same clamp.
    let (start_x, start_y, end_x, end_y) = (
        clamp_tile(start_x, app.world.width),
        clamp_tile(start_y, app.world.height),
        clamp_tile(end_x, app.world.width),
        clamp_tile(end_y, app.world.height),
    );
    // `SmartCursorHelper.cs:106-116` — the `_grappleTargets` fill: the
    // player's grappling projectiles' centers over 16. The hooks live in the
    // pool as aiStyle-7 slots (`AI_007_GrapplingHooks`), so the scan is the
    // same-owner walk over them; the slot's `pos` is its top-left, hence the
    // half-box offset to its center.
    let local = app.local_id as u8;
    let grapple_targets = smart_cursor::grapple_target_cells(
        &app.projectiles
            .slots()
            .iter()
            .filter(|pr| {
                pr.active
                    && pr.owner == local
                    && crate::projectile::proj_data(pr.kind).is_some_and(|d| d.ai_style == 7)
            })
            .map(|pr| (pr.grapple_center.x, pr.grapple_center.y))
            .collect::<Vec<_>>(),
    );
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
            // `Main.remixWorld` — no port state (the M5-SEED-2 arm).
            remix_world: false,
        },
        // `TryFindingPaintInplayerInventory` (`SmartCursorHelper.cs:177-191`,
        // called at `:93`): only the held brush/roller reads the inventory —
        // `Player.FindPaintOrCoating` (`Player.cs:41927-41944`)'s pick fills
        // both lookups (`coatingLookup = item.paintCoating; paintLookup =
        // item.paint`), every other held kind keeps 0/0 (W4-g79).
        paint_lookup,
        paint_coating_lookup,
        smart_blocks_enabled: app.settings.smart_blocks,
        // `Player.SmartCursorSettings.SmartAxeAfterPickaxe` (`Player.cs:333`)
        // — the port's settings do not carry the toggle yet; the default
        // (false) runs the axe step before the pickaxe family.
        smart_axe_after_pickaxe: false,
        // `Player.controlUseItem` — the continuity lock's held-button
        // condition.
        use_item_held: app.place_down || app.mine_down,
        // `WiresUI.Settings.ToolMode` (`WiresUI.cs:23`) — the multicolor
        // wrench's channel bitfield, owned by the App since S1-W4-g81
        // (the radial's petal clicks XOR it, `ui/wires_ui.rs`).
        tool_mode: app.wire_tool_mode,
        actuation_rod_lock: false,
        actuation_rod_lock_setting: false,
        using_gamepad: false,
        gamepad_idle: false,
        // `Player.gravDir` — the port has no gravity flip (1.0).
        grav_dir: 1.0,
        // `Player.direction` — the port's player has no facing field yet;
        // the gamepad override (the only reader) is off.
        direction: 1,
        // `Main.netMode == 1` — the port is singleplayer.
        is_mp_client: false,
        mp_miners: Default::default(),
        player_position: (player.x, player.y),
        player_width: crate::player::WIDTH as i32,
        player_height: player.height as i32,
    };
    let found = smart_cursor::smart_cursor_lookup(&app.world, &lookup, -1, -1, &mut app.smart_cursor);
    // `SmartCursorHelper.cs:159-161` — a claimed cell writes
    // `Main.SmartCursorX/Y` and raises `Main.SmartCursorShowing`.
    if let Some((x, y)) = found {
        app.smart_interact.smart_cursor_x = x;
        app.smart_interact.smart_cursor_y = y;
        app.smart_interact.smart_cursor_showing = true;
    }
    found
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

    #[test]
    fn the_lookup_carries_the_grapple_hook_cell() {
        // `SmartCursorHelper.cs:106-116` — the reach rect's off-screen gate
        // fills `_grappleTargets` from the player's grappling projectiles.
        // The hooks are aiStyle-7 pool slots owned by the local player, so the
        // test spawns one through `spawn_hook`; the torch step still
        // re-points (the targets only gate the pickaxe-solids walk).
        let mut app = wiring_app();
        app.projectiles.spawn_hook(
            crate::projectile::HOOK,
            glam::Vec2::new(40.0 * 16.0, 42.0 * 16.0),
            glam::Vec2::new(41.0 * 16.0, 42.0 * 16.0),
            16.0,
            0,
            0.0,
            app.local_id as u8,
            1,
        );
        let found = repoint(&mut app, 35, 41, (35.0 * 16.0 + 8.0, 41.0 * 16.0 + 8.0));
        assert_eq!(found, Some((35, 39)), "the torch step still re-points");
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

    /// Bug 44 — the mouse→world seam divides by `Main.GameViewMatrix.RenderZoom`
    /// (`Main.cs:61999`: `ForcedMinimumZoom * GameZoomTarget`), not by the bare
    /// GameZoomTarget. The caller's mapping is the latter, so on a
    /// forced-minimum-zoom view its offset is `RenderZoom / GameZoomTarget` too
    /// long and the selection cell ran away from the cursor.
    #[test]
    fn bug44_the_mouse_world_uses_the_render_zoom_1_to_1() {
        // `Main.MouseWorld` (`Main.cs:2747-2757`) via
        // `PlayerInput.SetZoom_MouseInWorld` (`PlayerInput.cs:2528-2542`):
        // ... = camera + (raw - screen/2) / RenderZoom.
        // `Main.DrawSmartCursor` (`Main.cs:46616-46617`) maps the cell back
        // with `GameViewMatrix.ZoomMatrix`, i.e. the same RenderZoom.
        let camera = (1600.0, 900.0);
        let screen = (1920.0, 1080.0);
        let raw = (960.0 + 800.0, 540.0); // 800 px right of the screen centre
        let game_zoom = 1.0;
        let render_zoom = 2.0; // ForcedMinimumZoom 2 (`Main.cs:61989-61994`)
        // The caller's App::zoom-only mapping (`world_sim/editing.rs`): 800 px.
        let reported = (
            camera.0 + (raw.0 - screen.0 * 0.5) / game_zoom,
            camera.1 + (raw.1 - screen.1 * 0.5) / game_zoom,
        );
        let corrected =
            mouse_world_at_render_zoom(reported, camera, game_zoom, render_zoom);
        assert_eq!(
            corrected,
            (camera.0 + 400.0, camera.1),
            "RenderZoom 2 halves the camera-relative offset"
        );
        // The tile containing the corrected point maps back through the draw
        // transform to the cursor's own screen rect (1:1).
        let tx = (corrected.0 / tr_core::TILE_PX).floor();
        let box_x = (tx * tr_core::TILE_PX - camera.0) * render_zoom + screen.0 * 0.5;
        assert!(
            box_x <= raw.0 && raw.0 < box_x + tr_core::TILE_PX * render_zoom,
            "the cell rect [{box_x}, {}) must contain the cursor x {}",
            box_x + tr_core::TILE_PX * render_zoom,
            raw.0
        );
        // Negative control: the un-corrected (App::zoom-only) tile does NOT
        // contain the cursor — this is the ratio bug that was reported.
        let bad_tx = (reported.0 / tr_core::TILE_PX).floor();
        let bad_x = (bad_tx * tr_core::TILE_PX - camera.0) * render_zoom + screen.0 * 0.5;
        assert!(
            !(bad_x <= raw.0 && raw.0 < bad_x + tr_core::TILE_PX * render_zoom),
            "the old App::zoom-only tile [{bad_x}, {}) must miss the cursor x {}",
            bad_x + tr_core::TILE_PX * render_zoom,
            raw.0
        );
        // Identity when ForcedMinimumZoom is 1 (`Main.cs:61989-61994`): the
        // caller's mapping is already exact and must not move.
        assert_eq!(
            mouse_world_at_render_zoom(reported, camera, game_zoom, game_zoom),
            reported,
            "no forced-minimum-zoom: the reported point stands"
        );
    }
}
