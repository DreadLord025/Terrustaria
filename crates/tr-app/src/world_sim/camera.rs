//! Camera (plan stage A4): the free-fly WASD pan (with the `TR_PAN` benchmark
//! hook) and the swapchain size.

use glam::Vec2;
use tr_core::TILE_PX;
use winit::keyboard::KeyCode;

use crate::app::App;

/// The swapchain size in pixels (the deterministic fallback mirrors the
/// `TR_SHOT`/headless default of 1280x720).
pub(crate) fn screen_size(app: &App) -> (f32, f32) {
    app.gpu
        .as_ref()
        .map_or((1280.0, 720.0), |g| (g.config.width as f32, g.config.height as f32))
}

pub(crate) fn pan_camera(app: &mut App, dt: f32) {
    let mut dir = Vec2::ZERO;
    if app.keys.contains(&KeyCode::KeyA) || app.keys.contains(&KeyCode::ArrowLeft) {
        dir.x -= 1.0;
    }
    if app.keys.contains(&KeyCode::KeyD) || app.keys.contains(&KeyCode::ArrowRight) {
        dir.x += 1.0;
    }
    if app.keys.contains(&KeyCode::KeyW) || app.keys.contains(&KeyCode::ArrowUp) {
        dir.y -= 1.0;
    }
    if app.keys.contains(&KeyCode::KeyS) || app.keys.contains(&KeyCode::ArrowDown) {
        dir.y += 1.0;
    }
    if dir != Vec2::ZERO {
        app.camera += dir.normalize() * 900.0 * dt / app.zoom;
    }
    if let Some(step) = crate::env::pan_step() {
        app.camera.x += step * TILE_PX;
    }
}

/// The draw-time camera state the C# keeps on `Main` (`Main.cs:471-475`/
/// `:558`/`:1196-1198`): the teleport-transition lerp, its timer pair, the
/// object-tracking pan and the vestigial `DebugCameraPan` accumulator pair
/// (nothing writes them in 1.4.5.8 — only `DoDraw_UpdateCameraPosition`'s
/// decay arms run — but the arms are ported for the 1:1 shape).
#[derive(Default)]
pub(crate) struct CameraState {
    pub camera_lerp: f32,
    pub camera_lerp_timer: i32,
    pub camera_lerp_time_toggle: i32,
    pub current_pan: Vec2,
    pub camera_x: f32,
    pub camera_y: f32,
    /// `Main._panControlKeyAvailable` (`Main.cs:64464`, declared at `:2729`):
    /// the `Utils.JustBecameTrue(Main.mouseRight, ...)` latch (`Utils.cs:1245-1261`).
    /// It holds "released" (starts false; set true by a button-up sample), so
    /// the first press after launch does not read as an edge. The C# keeps it
    /// static; the single-player port keeps it on the camera state.
    pub pan_control_key_available: bool,
    /// `Player.hasClickPanOn` (`Player.cs:2838`): the Click-mode pan toggle.
    /// Single-player, so the camera state is the port seam.
    pub has_click_pan_on: bool,
    /// `Player.netCameraTarget` (`Player.cs:1608`, `Main.cs:64393/64407`):
    /// the object-tracking camera target published on the `13` body
    /// (`NetMessage.cs:492,511-514`), cleared at every `UpdateCameraPan`
    /// entry and set to the tracked point on the tracking arm (A05-0121).
    pub net_camera_target: Option<Vec2>,
    /// `Player.lastSyncedNetCameraTarget` (`Player.cs:1610`, latched by
    /// `OnControlsSynced` `:55160`): the target carried by the last sent `13`.
    pub last_synced_net_camera_target: Option<Vec2>,
}

impl CameraState {
    /// `Main.SetCameraLerp` (`Main.cs:3351-3356`).
    pub fn set_camera_lerp(&mut self, lerp: f32, time: i32) {
        self.camera_lerp = lerp;
        self.camera_lerp_timer = 0;
        self.camera_lerp_time_toggle = time;
    }
}

/// `Main.BlackFadeDist` (`Main.cs:3243`): `Camera.UnscaledSize.Length()/2 +
/// 100`.
pub(crate) fn black_fade_dist(app: &App) -> f32 {
    let (sw, sh) = screen_size(app);
    (sw * sw + sh * sh).sqrt() / 2.0 + 100.0
}

/// `SpriteViewMatrix.Rebuild`'s `Utils.Round(_zoom / (1/128)) * (1/128)`
/// (`SpriteViewMatrix.cs:149-153`): the 1/128-quantized zoom that
/// `SpriteViewMatrix.RenderZoom` exposes (`:98`).
fn quantized_zoom(zoom: f32) -> f32 {
    (zoom / (1.0 / 128.0)).round_ties_even() * (1.0 / 128.0)
}

/// `SpriteViewMatrix.Rebuild` (`SpriteViewMatrix.cs:149-153`) + `Camera`'s
/// derived size (`Graphics/Camera.cs:14`): the render zoom is quantized to
/// 1/128 (`Utils.Round(zoom/(1/128))*(1/128)`), the zoom-frame translation is
/// `round(V/2 − V/(2q))` (banker's) and `ScaledSize = V − translation*2`.
pub(crate) fn view_frame(screen: Vec2, zoom: f32) -> (Vec2, Vec2) {
    // `zoom` is `ForcedMinimumZoom * Clamp(GameZoomTarget, 1, 2)` >= 1
    // (`Main.cs:63704`), so the quantized divisor cannot reach zero.
    let q = quantized_zoom(zoom);
    let half = screen * 0.5;
    let translation = Vec2::new(
        (half.x - half.x / q).round_ties_even(),
        (half.y - half.y / q).round_ties_even(),
    );
    (translation, screen - translation * 2.0)
}

/// `Player.GetPanControlValues` (`Player.cs:6259-6280`): the scope/binocular
/// pan factors, in the C# arm order — plain scope 0.5, Sniper Rifle 2/3,
/// Sniper Rifle + scope 0.8, Binoculars 2/3/no-RMB. `scope` is the C#
/// `Player.scope` field (armed by `ApplyEquipFunctional`'s scope-accessory
/// arm, `:14989-14998`, cleared at `:18716`), ported on `Player.scope`.
fn pan_control_values(player: &crate::player::Player) -> (f32, bool) {
    let scope = player.scope;
    let mut pan_factor = -1.0f32;
    let mut needs_mouse_right = true;
    // `if (scope)` (`:6263-6266`).
    if scope {
        pan_factor = 0.5;
    }
    // `HeldItem.type == 1254` (Sniper Rifle) → 2/3 (`:6267-6270`).
    if player.held_item_kind == 1254 {
        pan_factor = 2.0 / 3.0;
    }
    // `HeldItem.type == 1254 && scope` (Sniper Rifle + scope) → 0.8
    // (`:6271-6274`).
    if player.held_item_kind == 1254 && scope {
        pan_factor = 0.8;
    }
    // `HeldItem.type == 1299` (Binoculars) → 2/3, no RMB (`:6275-6279`).
    if player.held_item_kind == 1299 {
        pan_factor = 2.0 / 3.0;
        needs_mouse_right = false;
    }
    (pan_factor, needs_mouse_right)
}

/// `Player.CanTogglePanControlModeWithInteract` (`Player.cs:6236-6257`): the
/// no-gamepad half. `PlayerInput.GrappleAndInteractAreShared` /
/// `GrappleInstructionOccupied` have no ported consumer yet, so the final
/// guard is open (the default `PanControl_Keyboard` is `Hold`, which the C#
/// also admits).
fn can_toggle_pan_control_mode(player: &crate::player::Player) -> bool {
    let (pan_factor, _) = pan_control_values(player);
    pan_factor > 0.0
}

/// `Main.GetPlayerControlledCameraPan` (`Main.cs:64460-64537`), the desktop
/// arms. The port has no gamepad input (`PlayerInput.UsingGamepad == false`),
/// so the gamepad block (thumbstick/smart-cursor, `maxPanSpeed = 48`) folds
/// away.
fn get_player_controlled_camera_pan(
    app: &mut App,
    state: &mut CameraState,
    target_pan: &mut Vec2,
    max_pan_speed: &mut f32,
) -> bool {
    let Some(player) = app.player.as_ref() else {
        return false;
    };
    // `Player.scope` (`Player.cs:6263`; armed by the scope-accessory pass,
    // `:14989-14999`, cleared at `:18716`) rides the ported `Player.scope`.
    // `Utils.JustBecameTrue(Main.mouseRight, ref _panControlKeyAvailable)`
    // (`Utils.cs:1245-1261`, `Main.cs:64464`): the holder is the "released"
    // latch — `state && holder` fires only after a button-up sample, and the
    // holder becomes `!state` on every sample (default false).
    let just_became_true = app.place_down && state.pan_control_key_available;
    state.pan_control_key_available = !app.place_down;
    if player.dead {
        return false;
    }
    // `(noThrow > 0 || lastMouseInterface) && CurrentPan == Zero`.
    if (app.no_throw > 0 || app.last_mouse_interface) && state.current_pan == Vec2::ZERO {
        return false;
    }
    let mode = app
        .ingame_options
        .controls
        .registry
        .current()
        .pan_control_keyboard;
    if mode != crate::input_profiles::ButtonControlMode::Click {
        state.has_click_pan_on = false;
    }
    if player.mount.is_active() && crate::mount::dont_hold_items(player.mount.kind()) {
        return false;
    }
    let (pan_factor, mut needs_mouse_right) = pan_control_values(player);
    if pan_factor <= 0.0 {
        return false;
    }
    if mode == crate::input_profiles::ButtonControlMode::OffAlways && needs_mouse_right {
        return false;
    }
    if mode == crate::input_profiles::ButtonControlMode::Hold
        && !app.place_down
        && needs_mouse_right
    {
        return false;
    }
    let (sw, sh) = screen_size(app);
    let screen = Vec2::new(sw, sh);
    // c23806: `RenderZoom` is the LAST draw's `GameViewMatrix.Zoom`
    // (`Main.cs:63704`), not this tick's `GameZoomTarget` after
    // `UpdateViewZoomKeys` (`:18656`).
    let raw_zoom = app.render_zoom_last_draw(screen);
    let render_zoom = quantized_zoom(raw_zoom);
    // `PlayerInput.SetZoom_MouseInWorld` (`PlayerInput.cs:2563-2576`), called
    // from `Main.DoUpdate_HandleInput` (`Main.cs:18653-18662`) before
    // `UpdateCameraPan` (`:18094`): the world-zoom mouse is
    // `half + (raw - half) / RenderZoom` with
    // `RenderZoom = (ZoomMatrix.M11, ZoomMatrix.M22)` (the 1/128-quantized
    // zoom, `SpriteViewMatrix.cs:98`/`:149-153`), `(int)`-truncated into
    // `Main.mouseX/mouseY` (`:2574-2575`).
    let half = screen * 0.5;
    let pointer = half + (app.mouse_pos - half) / render_zoom;
    let mouse_x = pointer.x as i32 as f32;
    let mouse_y = pointer.y as i32 as f32;
    // `new Vector2(Clamp(mouseX, 0, screenWidth), Clamp(mouseY, 0,
    // screenHeight)) / Camera.UnscaledSize * 2 - Vector2.One`
    // (`Main.cs:64498-64500`).
    let vector = Vec2::new(mouse_x.clamp(0.0, sw), mouse_y.clamp(0.0, sh))
        / Vec2::new(sw.max(1.0), sh.max(1.0))
        * 2.0
        - Vec2::ONE;
    if mode == crate::input_profiles::ButtonControlMode::OnAlways {
        needs_mouse_right = false;
    }
    let mut mouse_right = app.place_down;
    if mode == crate::input_profiles::ButtonControlMode::Click {
        mouse_right = false;
    }
    // `:64510-64514`: the Click-mode toggle (`CanTogglePanControlModeWithInteract`
    // && the just-pressed edge), with `SoundEngine.PlaySound(12)` (`:64512`).
    if let Some(new_state) = crate::main_sounds_batch3::click_pan_toggle(
        mode == crate::input_profiles::ButtonControlMode::Click,
        can_toggle_pan_control_mode(player),
        just_became_true,
        state.has_click_pan_on,
    ) {
        app.audio.play_menu("Menu_Tick"); // `SoundEngine.PlaySound(12)` (`Main.cs:64512`)
        state.has_click_pan_on = new_state;
    }
    if state.has_click_pan_on {
        needs_mouse_right = false;
    }
    // `:64531`: `localPlayer.selectedItem == 58` — the inventory *slot index*,
    // not the held item's type (`Player.selectedItem`, `Player.cs:3851`).
    if (needs_mouse_right && !mouse_right) || app.selected == 58 {
        return false;
    }
    // `targetPan = vector * Camera.ScaledSize / 2 * panFactor` (`Main.cs:64535`).
    // `ScaledSize = V − GameViewMatrix.Translation*2` (`Graphics/Camera.cs:14`),
    // built from the 1/128-quantized render zoom
    // (`SpriteViewMatrix.cs:149-153`) — the bare `GameZoomTarget` dropped the
    // `ForcedMinimumZoom` floor.
    let (_, scaled) = view_frame(screen, raw_zoom);
    *target_pan = vector * scaled * 0.5 * pan_factor;
    *max_pan_speed = 36.0;
    true
}

/// `Main.GetObjectTrackingCameraPan` (`Main.cs:64434-64458`): the spectating
/// and drone-camera arms are unported (`Player.spectating` is parked, the
/// `DroneCameraTracker` is skipped), leaving the dead gate and the golf-ball
/// arm (`LocalGolfState.TryGetCameraTrackingPosition`, `GolfState.cs:52-67`).
/// Returns `(trackedPosition, panRate, doubleRateDist)`.
fn get_object_tracking_camera_pan(app: &App) -> Option<(Vec2, f32, f32)> {
    // `:64445-64448`: `if (LocalPlayer.dead) return false;`.
    let player = app.player.as_ref()?;
    if player.dead {
        return None;
    }
    // `:64453-64456`: the live-ball snapshot `GolfState.GetLastHitBall`
    // re-validates (`update_golf_state`'s convention).
    let live_ball = app.golf_state.last_hit_golf_ball().and_then(|stored| {
        app.projectiles.slots().get(stored.who_am_i).map(|q| {
            let (cx, cy) = q.center();
            tr_core::golf_state::GolfBall {
                who_am_i: stored.who_am_i,
                kind: q.kind as i32,
                owner: q.owner as i32,
                active: q.active,
                position: q.pos,
                center: Vec2::new(cx, cy),
                ai1: q.ai[1],
                local_ai1: q.local_ai[1],
            }
        })
    });
    // `Main.gameTimeCache.TotalGameTime.TotalSeconds` folds to `anim_time`.
    let tracked = app.golf_state.try_get_camera_tracking_position(
        live_ball.as_ref(),
        app.local_id as i32,
        app.anim_time as f64,
    )?;
    Some((tracked, 0.13, f32::MAX))
}

/// `Main.cs:64428` — `netCameraTarget.HasValue != lastSyncedNetCameraTarget.HasValue
/// || (HasValue && Distance(lastSynced, netCameraTarget) > 160f)`.
fn camera_target_needs_sync(now: Option<Vec2>, last: Option<Vec2>) -> bool {
    if now.is_some() != last.is_some() {
        return true;
    }
    match (now, last) {
        (Some(a), Some(b)) => a.distance(b) > 160.0,
        _ => false,
    }
}

/// `Main.UpdateCameraPan` (`Main.cs:64391-64432`, the update tail `:18094`):
/// the NaN guards, then the pan walks toward its target — the object-tracking
/// arm (`GetObjectTrackingCameraPan`: the golf-ball source) first, else
/// `GetPlayerControlledCameraPan` (hold RMB / Click-mode pan), with
/// `maxPanSpeed` 36 desktop / 48 gamepad. The `BlackFadeDist` snap arm
/// (`:64419-64423`) uses the same distance the teleport transition reads.
/// The tracked point rides `netCameraTarget` and re-sends `13` on a presence
/// change or > 160 px drift (`:64428-64431`, A05-0121).
pub(crate) fn update_camera_pan(app: &mut App, state: &mut CameraState) {
    // `:64393` — `LocalPlayer.netCameraTarget = null;`.
    state.net_camera_target = None;
    if state.current_pan.x.is_nan() {
        state.current_pan.x = 0.0;
    }
    if state.current_pan.y.is_nan() {
        state.current_pan.y = 0.0;
    }
    let mut target_pan = Vec2::ZERO;
    let mut max_pan_speed = 36.0;
    // `:64405-64418`: `GetObjectTrackingCameraPan` first, else
    // `GetPlayerControlledCameraPan`. `disableDontStarveDarknessDamage` has
    // no ported state.
    if let Some((tracked_position, mut pan_rate, double_rate_dist)) =
        get_object_tracking_camera_pan(app)
    {
        // `:64407` — `LocalPlayer.netCameraTarget = trackedPosition;`.
        state.net_camera_target = Some(tracked_position);
        if let Some(player) = app.player.as_ref() {
            let (px, py) = player.center();
            target_pan = tracked_position - Vec2::new(px, py);
            let num = state.current_pan.distance(target_pan);
            pan_rate *= 1.0 + (num / double_rate_dist).clamp(0.0, 1.0);
            max_pan_speed = num * pan_rate;
            state.current_pan -= Vec2::new(player.vx, player.vy);
        }
    } else if get_player_controlled_camera_pan(app, state, &mut target_pan, &mut max_pan_speed) {
    }
    // `:64419-64427`: the fade-distance snap, else `MoveTowards`.
    let black_fade_dist = black_fade_dist(app);
    if state.current_pan.distance(target_pan) >= black_fade_dist {
        state.current_pan = target_pan;
        // `:64421-64422` — `CurrentPan = targetPan; BlackFadeCameraTeleport();`.
        black_fade_camera_teleport(app);
    } else {
        let dist = state.current_pan.distance(target_pan);
        if dist <= max_pan_speed {
            state.current_pan = target_pan;
        } else {
            state.current_pan += (target_pan - state.current_pan).normalize() * max_pan_speed;
        }
    }
    // `:64428-64431` — `NetMessage.SendData(13, -1, -1, null, myPlayer)` when
    // `netCameraTarget` presence changed or drifted > 160 px from the last
    // synced value. `SendData` is netMode != 0 only (`NetMessage.cs:85-88`),
    // and its writer runs `OnControlsSynced` (`Player.cs:55160`), which
    // latches `lastSyncedNetCameraTarget = netCameraTarget`.
    if camera_target_needs_sync(state.net_camera_target, state.last_synced_net_camera_target)
        && !matches!(app.net, crate::app::NetRole::Off)
    {
        state.last_synced_net_camera_target = state.net_camera_target;
        // `camera_scene_tail` takes `camera_state` out of `App`; the `13`
        // body builder reads the slot on `App`, so mirror the live value.
        app.camera_state.net_camera_target = state.net_camera_target;
        app.camera_state.last_synced_net_camera_target = state.last_synced_net_camera_target;
        app.send_player_state_13_now();
    }
}

/// `Main.UpdateSceneMetrics` (`Main.cs:64227-64256`) scan inputs: the centre
/// is `GetObjectTrackingCameraPan`'s tracked point when it returns true
/// (`:64234-64242`), else `LocalPlayer.Center` (`:64245`, the live
/// `width`/`height` fields — `Entity.cs:50-55`, A05-0122); the tile rect is
/// `GetAreaToLight()` (`:65645-65659`, unscaled view in the legacy light
/// modes) built from the last draw's `GameViewMatrix.Zoom` (A05-0123) and
/// inflated by 28 (`:64248`).
fn scene_metrics_scan_inputs(app: &App, screen: Vec2) -> ([f32; 2], (i32, i32, i32, i32)) {
    let center = if let Some((tracked, _, _)) = get_object_tracking_camera_pan(app) {
        [tracked.x, tracked.y]
    } else {
        app.player
            .as_ref()
            .map(|p| {
                let (cx, cy) = p.center();
                [cx, cy]
            })
            .unwrap_or([app.camera.x, app.camera.y])
    };
    let (l, t, r, b) = crate::world_sim::scene_scan::get_area_to_light(
        app.light_mode,
        app.camera,
        screen,
        app.last_draw_zoom,
    );
    (center, (l - 28, t - 28, r + 28, b + 28))
}

/// `Main.BlackFadeCameraTeleport` (`Main.cs:64258-64276`): the scene reset both
/// `BlackFadeDist` snap arms run — the pan snap (`:64422`) and the long
/// teleport (`:64297`). `renderNow`/`BlackFadeIn` are armed here and consumed
/// by the next world draw (`app/frame/draw.rs`). `NPC.offSetDelayTime = 180`
/// (`NPC.cs:91531`) has no port field.
pub(crate) fn black_fade_camera_teleport(app: &mut App) {
    // `:64260` — `renderNow = true`.
    app.render_now = true;
    // `:64261-64262` — `NPC.ResetNetOffsets()` / `Player.ResetNetOffsets()`:
    // the NPC pool zeroes its net offset (`offSetDelayTime = 180`,
    // `NPC.cs:91529-91536`); the local player carries none, the remote peers
    // carry theirs as `off_x/off_y` (`net::PlayerNet`).
    app.npc_offset_delay_time = 180;
    for npc in app.npcs.iter_mut() {
        npc.net_offset = Vec2::ZERO;
    }
    for p in app.remote_players.values_mut() {
        p.off_x = 0.0;
        p.off_y = 0.0;
    }
    // `:64263` — `BlackFadeIn = 255`.
    app.black_fade_in = 255;
    // `:64264-64267` — `if (mapTime < 5) mapTime = 5;`.
    if let Some(m) = app.map.as_mut() {
        m.raise_map_time(5);
    }
    // `:64268` — `maxQ = true`.
    app.gfx_quality.arm_max_q();
    // `:64269` — `Lighting.Clear()`: the active light map, the legacy engine
    // and the per-frame `AddLight` pair.
    app.light.clear();
    if let Some(engine) = app.legacy_light.as_mut() {
        engine.clear();
    }
    app.entity_lights.clear();
    // `:64270` — `instantBGTransitionCounter = 10`.
    app.bg_instant = 10;
    // `:64271` — `UpdateSceneMetrics()` (`:64227-64256`), skipped while
    // capturing (`:64229-64232`): the scan centre is the object-tracking
    // point when `GetObjectTrackingCameraPan` is live, else the local
    // player's live `Center` (`:64245`); the area is `GetAreaToLight()`
    // inflated by 28 (`:64247-64248`).
    if !app.capture.is_capturing() {
        let shimmering = app.player.as_ref().is_some_and(|p| p.shimmering);
        let (sw, sh) = screen_size(app);
        let (center, visual_area) = scene_metrics_scan_inputs(app, Vec2::new(sw, sh));
        app.scene_metrics = crate::world_sim::scene_scan::scan_scene_full(
            &app.world,
            center,
            app.rain.is_raining(),
            app.sandstorm.happening,
            shimmering,
            Some(visual_area),
            &app.npcs,
        );
    }
    // `:64272` — `SceneState.skipTransitions = true`.
    app.scene_state.skip_transitions = true;
    // `:64273` — `bgDelay = 0`.
    app.bg_delay = 0;
    // `:64274` — `bgStyle = GetPreferredBGStyleForPlayer()`.
    app.bg_style = app.preferred_bg_style();
    // `:64275` — `Cloud.lastCameraCenter = null`.
    app.cloud_field.reset_camera_center();
}

/// `Main.UpdateCameraLerp` (`Main.cs:18143-18156`, the update tail
/// `:17815`): the teleport transition's timer speeds the lerp up past its
/// delay and caps it at 1.
pub(crate) fn update_camera_lerp(app: &mut App, state: &mut CameraState) {
    let _ = app;
    if state.camera_lerp > 0.0 {
        state.camera_lerp_timer += 1;
        if state.camera_lerp_timer >= state.camera_lerp_time_toggle {
            state.camera_lerp +=
                ((state.camera_lerp_timer - state.camera_lerp_time_toggle) / 3 + 1) as f32 * 0.001;
        }
        if state.camera_lerp > 1.0 {
            state.camera_lerp = 1.0;
        }
    }
}

/// `Main.PlayerFocusedScreenPosition` (`Main.cs:62567-62570`) in the port's
/// centre form: `PlayerFocusedScreenPosition` is the view's TOP-LEFT
/// (`- UnscaledSize * 0.5`), and `app.camera` is the centre — the offset
/// cancels. `gfxOffY` rides the same line (`:62568`).
fn player_focused_center(app: &App, state: &CameraState) -> Vec2 {
    let Some(p) = app.player.as_ref() else {
        return app.camera;
    };
    let bottom = Vec2::new(p.x + p.width * 0.5, p.y + p.height);
    bottom + Vec2::new(0.0, p.gfx_off_y - 21.0)
        + Vec2::new(state.camera_x, state.camera_y)
        + state.current_pan
}

/// `Main.cs:62646-62647`'s `(int)` truncation on `Main.screenPosition` — the
/// view's TOP-LEFT (`PlayerFocusedScreenPosition` = focused −
/// `UnscaledSize*0.5`, `:62567`). The pure half so the odd-view case is
/// testable: truncate the top-left and add the half back.
fn truncate_top_left(center: Vec2, screen: Vec2) -> Vec2 {
    let half = screen * 0.5;
    (center - half).trunc() + half
}

/// `Main.DoDraw_UpdateCameraPosition` (`Main.cs:64301-64360`): the vestigial
/// `cameraX`/`cameraY` decay arms, the snap to the player-focused centre, the
/// teleport transition's lerp arm, `CameraModifiers.ApplyTo` (`:64356`), the
/// `(int)` truncation (`:64357-64358`) and the world clamp
/// (`ClampScreenPositionToWorld`, `:65661-65672` — `WorldUtils.GetWorldPlayArea`'s
/// 640 px margins, `WorldUtils.cs:16-22`, in the centre form).
pub(crate) fn update_camera_at_draw(app: &mut App, state: &mut CameraState) {
    // `gameMenu`'s gate (`:64303-64306`); `netMode == 2` is out (no server
    // head draws). The port's front-end screens are the gameMenu analogue,
    // except the in-world chest-rename / sign-edit keyboards (`IngameFancyUI`,
    // `Main.editChest`/`editSign` keep `gameMenu == false`) — the same
    // exception `liquids::draw_scan_allowed` carries.
    if app.menu.is_some() || (app.front.is_some() && !app.chest_editing() && !app.sign_editing()) {
        return;
    }
    // The free-fly debug pan keeps the rig's own camera (the `follow_player`
    // toggle is the port's stand-in for `DebugOptions.noLimits`'s freedom),
    // and `TR_CAM`'s pinned centre owns it for the screenshot rig.
    if !app.follow_player || crate::env::camera_pin().is_some() {
        return;
    }
    // `Player.ChangeDir` (`Player.cs:42504-42507`): a pulley-2 flip queued
    // the local player's `Main.cameraX += position.X - num`; fold it in
    // before the decay below (the C# mutates `Main.cameraX` at the ChangeDir
    // call; nothing reads it before this draw step).
    if let Some(p) = app.player.as_mut() {
        state.camera_x += p.take_camera_x_shift();
    }
    // `:62596-62623` — the `cameraX`/`cameraY` decay pair.
    let Some(p) = app.player.as_ref() else {
        return;
    };
    if !p.pulley {
        state.camera_x = 0.0;
    } else if state.camera_x > 0.0 {
        state.camera_x -= 1.0;
        if state.camera_x < 0.0 {
            state.camera_x = 0.0;
        }
    } else if state.camera_x < 0.0 {
        state.camera_x += 1.0;
        if state.camera_x > 0.0 {
            state.camera_x = 0.0;
        }
    }
    if state.camera_y > 0.0 {
        state.camera_y -= 2.0;
        if state.camera_y < 0.0 {
            state.camera_y = 0.0;
        }
    } else if state.camera_y < 0.0 {
        state.camera_y += 2.0;
        if state.camera_y > 0.0 {
            state.camera_y = 0.0;
        }
    }
    // `:62626-62646` — the snap, then the transition lerp.
    let value = app.camera;
    let focused = player_focused_center(app, state);
    let mut screen = focused;
    if state.camera_lerp > 0.0 {
        if value.distance(focused) - Vec2::new(p.vx, p.vy).length() < 0.25 {
            state.camera_lerp = 0.0;
        } else {
            screen = value.lerp(focused, state.camera_lerp);
        }
    }
    // `Main.cs:64356` — `instance.CameraModifiers.ApplyTo(ref screenPosition)`
    // runs BEFORE the `(int)` truncation and the world clamp: the punch /
    // fixed-move offsets land on the centre this draw.
    let (sw, sh) = screen_size(app);
    let screen_vec = Vec2::new(sw, sh);
    app.camera_modifiers.apply_to(&mut screen, screen_vec);
    // `:62647-62648` — the `(int)` truncation applies to `Main.screenPosition`,
    // the view's TOP-LEFT (`PlayerFocusedScreenPosition` = focused −
    // `UnscaledSize*0.5`, `:62567`), not the centre. Truncate the top-left and
    // add the half back, so an odd width / zoom > 1 does not drift a pixel.
    let half_unscaled = screen_vec * 0.5;
    screen = truncate_top_left(screen, screen_vec);
    // `ClampScreenPositionToWorld` (`:63941-63950`): the play area's
    // 640 px margins. `GameViewMatrix.Zoom = ForcedMinimumZoom * Clamp(
    // GameZoomTarget, 1, 2)` (`:61999`), so the half-view and the translation
    // use the full render-zoom product — the old bare `app.zoom` let the camera
    // be pushed `(ForcedMinimumZoom−1)·screen/2` px outside the play area.
    let zoom = App::forced_minimum_zoom((sw, sh)) * app.last_draw_zoom;
    let right_world = app.world.width as f32 * TILE_PX;
    let bottom_world = app.world.height as f32 * TILE_PX;
    // `SpriteViewMatrix.Rebuild` (`:149-154`): `translation = round(V/2 −
    // V/(2q))` (banker's) with the 1/128-quantized render zoom `q`;
    // `Camera.ScaledSize = V − translation*2` (`Graphics/Camera.cs:14`). The
    // C# clamps the top-left between `round(playArea.TL − translation)` and
    // `round(playArea.BR − ScaledSize − translation)`, then the centre is
    // `top-left + V/2`.
    let (translation, scaled) = view_frame(Vec2::new(sw, sh), zoom);
    let min_tl = Vec2::new(640.0, 640.0) - translation;
    let max_tl = Vec2::new(right_world - 640.0, bottom_world - 640.0) - scaled - translation;
    let min_center = Vec2::new(min_tl.x.round_ties_even(), min_tl.y.round_ties_even())
        + half_unscaled;
    let max_center = Vec2::new(max_tl.x.round_ties_even(), max_tl.y.round_ties_even())
        + half_unscaled;
    // `Vector2.Clamp` (XNA `MathHelper.Clamp`) applies the upper bound first
    // and the lower bound second, so when the view is wider than the play area
    // (`min_center > max_center`) the result is the lower bound, not an
    // in-between value, unlike a bound-swapped `f32::clamp`.
    screen.x = screen.x.min(max_center.x).max(min_center.x);
    screen.y = screen.y.min(max_center.y).max(min_center.y);
    app.camera = screen;
}

/// `Main.StartCameraTransitionForPlayerTeleport` (`Main.cs:64283-64299`,
/// the C# call site `Player.cs:37463` — `Player.Teleport`, the potion-recall
/// `lerpSpeedupDelay = 10`): while the object-tracking camera is active
/// (`IsCameraTrackingObject` = `GetObjectTrackingCameraPan`, the golf ball)
/// the pan is shifted by `oldPosition - LocalPlayer.position` and the
/// transition returns early (`:64285-64289`, A05-0124); otherwise the live pan
/// is folded into the old position and cleared. Under `BlackFadeDist` the
/// lerp is armed; beyond it the vanilla runs `BlackFadeCameraTeleport`
/// (`:64297`) and snaps to `PlayerFocusedScreenPosition` (`:64298`).
pub(crate) fn start_camera_transition_for_player_teleport(
    app: &mut App,
    state: &mut CameraState,
    camera: &mut Vec2,
    old_position: Vec2,
    player_position: Vec2,
    player_bottom: Vec2,
    gfx_off_y: f32,
    black_fade_dist: f32,
    lerp: f32,
    lerp_speedup_delay: i32,
) {
    // `:64285-64289` — `if (IsCameraTrackingObject) { CurrentPan +=
    // oldPosition - LocalPlayer.position; return; }`: the camera keeps
    // tracking the object (no pan fold/clear, no lerp, no black-fade snap).
    if get_object_tracking_camera_pan(app).is_some() {
        state.current_pan += old_position - player_position;
        return;
    }
    // `:64290-64291`: `oldPosition += CurrentPan; CurrentPan = Zero`.
    let old_position = old_position + state.current_pan;
    state.current_pan = Vec2::ZERO;
    if old_position.distance(player_position) < black_fade_dist {
        state.set_camera_lerp(lerp, lerp_speedup_delay);
        return;
    }
    // `:64297` — `BlackFadeCameraTeleport()`.
    black_fade_camera_teleport(app);
    // `:64298` — `screenPosition = PlayerFocusedScreenPosition()` — snap the
    // centre to the player-focused position (the same expression
    // `update_camera_at_draw` uses, with `CurrentPan` just cleared).
    *camera = player_bottom
        + Vec2::new(0.0, gfx_off_y - 21.0)
        + Vec2::new(state.camera_x, state.camera_y);
}

/// `Terraria.Graphics.CameraModifiers.CameraModifierStack`
/// (`CameraModifierStack.cs:6-56`): the draw-time camera modifier list
/// (`Main.instance.CameraModifiers`), applied to `screenPosition` before the
/// `(int)` truncation and the world clamp (`Main.cs:64356-64359`).
#[derive(Default)]
pub(crate) struct CameraModifierStack {
    modifiers: Vec<CameraModifier>,
}

pub(crate) enum CameraModifier {
    Punch(PunchCameraModifier),
    FixedMove(FixedMovePerFrameCameraModifier),
}

impl CameraModifier {
    fn unique_identity(&self) -> Option<&str> {
        match self {
            CameraModifier::Punch(m) => m.unique_identity.as_deref(),
            CameraModifier::FixedMove(m) => m.unique_identity.as_deref(),
        }
    }

    fn is_a_screen_shake(&self) -> bool {
        match self {
            CameraModifier::Punch(m) => m.is_a_screen_shake,
            CameraModifier::FixedMove(m) => m.is_a_screen_shake,
        }
    }

    fn finished(&self) -> bool {
        match self {
            CameraModifier::Punch(m) => m.finished,
            CameraModifier::FixedMove(m) => m.finished,
        }
    }

    fn update(&mut self, camera: &mut CameraInfo) {
        match self {
            CameraModifier::Punch(m) => m.update(camera),
            CameraModifier::FixedMove(m) => m.update(camera),
        }
    }
}

/// `CameraInfo` (`CameraInfo.cs:5-19`) in the port's centre form: the C#
/// carries `Main.screenPosition`'s top-left; `app.camera` is the centre, so
/// the constructor converts through `screen / 2` (`Main.ScreenSize`).
struct CameraInfo {
    camera_position: Vec2,
    original_camera_center: Vec2,
    #[allow(dead_code)]
    original_camera_position: Vec2,
}

impl CameraInfo {
    fn new(center: Vec2, screen: Vec2) -> Self {
        let half = screen * 0.5;
        let position = center - half;
        Self {
            camera_position: position,
            original_camera_center: position + half,
            original_camera_position: position,
        }
    }
}

impl CameraModifierStack {
    /// `CameraModifierStack.Add` (`CameraModifierStack.cs:10-17`): drop the
    /// same-identity modifiers, then append unless it is a screen shake and
    /// `Main.UseScreenShake` is off.
    pub(crate) fn add_punch(&mut self, modifier: PunchCameraModifier, use_screen_shake: bool) {
        self.add(CameraModifier::Punch(modifier), use_screen_shake);
    }

    /// [`Self::add_punch`] for the fixed per-frame move modifier.
    pub(crate) fn add_fixed_move(
        &mut self,
        modifier: FixedMovePerFrameCameraModifier,
        use_screen_shake: bool,
    ) {
        self.add(CameraModifier::FixedMove(modifier), use_screen_shake);
    }

    fn add(&mut self, modifier: CameraModifier, use_screen_shake: bool) {
        self.remove_identical(&modifier);
        if use_screen_shake || !modifier.is_a_screen_shake() {
            self.modifiers.push(modifier);
        }
    }

    /// `CameraModifierStack.RemoveIdenticalModifiers` (`:19-33`).
    fn remove_identical(&mut self, modifier: &CameraModifier) {
        if let Some(identity) = modifier.unique_identity() {
            self.modifiers.retain(|m| m.unique_identity() != Some(identity));
        }
    }

    /// `CameraModifierStack.ApplyTo` (`:35-44`): drop the finished modifiers,
    /// then tick every remaining one on the camera position.
    pub(crate) fn apply_to(&mut self, center: &mut Vec2, screen: Vec2) {
        let mut info = CameraInfo::new(*center, screen);
        self.modifiers.retain(|m| !m.finished());
        for m in self.modifiers.iter_mut() {
            m.update(&mut info);
        }
        *center = info.camera_position + screen * 0.5;
    }
}

/// `PunchCameraModifier` (`PunchCameraModifier.cs:6-56`).
#[derive(Clone, Debug)]
pub(crate) struct PunchCameraModifier {
    frames_to_last: i32,
    start_position: Vec2,
    direction: Vec2,
    distance_falloff: f32,
    strength: f32,
    vibration_cycles_per_second: f32,
    frames_lasted: i32,
    unique_identity: Option<String>,
    finished: bool,
    is_a_screen_shake: bool,
}

impl PunchCameraModifier {
    /// `new PunchCameraModifier(...)` (`PunchCameraModifier.cs:28-38`).
    pub(crate) fn new(
        start_position: Vec2,
        direction: Vec2,
        strength: f32,
        vibration_cycles_per_second: f32,
        frames: i32,
        distance_falloff: f32,
        unique_identity: Option<&str>,
    ) -> Self {
        Self {
            frames_to_last: frames,
            start_position,
            direction,
            distance_falloff,
            strength,
            vibration_cycles_per_second,
            frames_lasted: 0,
            unique_identity: unique_identity.map(str::to_owned),
            finished: false,
            is_a_screen_shake: true,
        }
    }

    /// `IsAScreenShake` setter (`PunchCameraModifier.cs:26`).
    pub(crate) fn set_screen_shake(&mut self, value: bool) {
        self.is_a_screen_shake = value;
    }

    /// `PunchCameraModifier.Update` (`PunchCameraModifier.cs:40-55`).
    fn update(&mut self, camera_info: &mut CameraInfo) {
        let num = ((self.frames_lasted as f32) / 60.0
            * self.vibration_cycles_per_second
            * (std::f32::consts::PI * 2.0))
            .cos();
        let num2 = remap(self.frames_lasted as f32, 0.0, self.frames_to_last as f32, 1.0, 0.0);
        let num3 = if self.distance_falloff == -1.0 {
            1.0
        } else {
            remap(
                self.start_position.distance(camera_info.original_camera_center),
                0.0,
                self.distance_falloff,
                1.0,
                0.0,
            )
        };
        camera_info.camera_position += self.direction * num * self.strength * num2 * num3;
        self.frames_lasted += 1;
        if self.frames_lasted >= self.frames_to_last {
            self.finished = true;
        }
    }
}

/// `FixedMovePerFrameCameraModifier` (`FixedMovePerFrameCameraModifier.cs:6-56`).
#[derive(Clone, Debug)]
pub(crate) struct FixedMovePerFrameCameraModifier {
    offset: Vec2,
    move_per_frame_x: f32,
    move_per_frame_y: f32,
    unique_identity: Option<String>,
    finished: bool,
    is_a_screen_shake: bool,
}

impl FixedMovePerFrameCameraModifier {
    /// `new FixedMovePerFrameCameraModifier(...)` (`:22-30`); `_startPosition`
    /// is unused by `Update` (`:32-55`), so it is not stored.
    pub(crate) fn new(
        offset: Vec2,
        move_per_frame_x: f32,
        move_per_frame_y: f32,
        unique_identity: Option<&str>,
    ) -> Self {
        Self {
            offset,
            move_per_frame_x,
            move_per_frame_y,
            unique_identity: unique_identity.map(str::to_owned),
            finished: false,
            is_a_screen_shake: true,
        }
    }

    /// `FixedMovePerFrameCameraModifier.Update` (`:32-55`).
    fn update(&mut self, camera_info: &mut CameraInfo) {
        camera_info.camera_position += self.offset;
        if self.offset.x > 0.0 {
            self.offset.x = 0.0f32.max(self.offset.x - self.move_per_frame_x);
        }
        if self.offset.x < 0.0 {
            self.offset.x = 0.0f32.min(self.offset.x + self.move_per_frame_x);
        }
        if self.offset.y > 0.0 {
            self.offset.y = 0.0f32.max(self.offset.y - self.move_per_frame_y);
        }
        if self.offset.y < 0.0 {
            self.offset.y = 0.0f32.min(self.offset.y + self.move_per_frame_y);
        }
        if self.offset == Vec2::ZERO {
            self.finished = true;
        }
    }
}

/// `Utils.GetLerpValue(..., clamped: true)` (`Utils.cs:315-342`).
fn get_lerp_value_clamped(from: f32, to: f32, t: f32) -> f32 {
    if from < to {
        if t < from {
            return 0.0;
        }
        if t > to {
            return 1.0;
        }
    } else {
        if t < to {
            return 1.0;
        }
        if t > from {
            return 0.0;
        }
    }
    (t - from) / (to - from)
}

/// `Utils.Remap` (`Utils.cs:345-348`): `Lerp(toMin, toMax, GetLerpValue(..., clamped))`.
fn remap(from_value: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    to_min + (to_max - to_min) * get_lerp_value_clamped(from_min, from_max, from_value)
}

#[cfg(test)]
mod tests {
    use super::*;
        /// S1-B-4 — `DoDraw_UpdateCameraPosition`'s snap: the camera centres on
    /// `PlayerFocusedScreenPosition` (`Main.cs:62567-62570`, the centre form)
    /// — `player.Bottom + (0, gfxOffY - 21) + (cameraX, cameraY) + CurrentPan`
    /// — truncated per the C#'s `(int)` (`:62647-62648`) and clamped into the
    /// play area (`ClampScreenPositionToWorld`, `:63941-63950`, the 640 px
    /// margins of `WorldUtils.cs:16-22`).
    #[test]
    fn s1_b_4_the_draw_time_camera_snaps_to_the_player_focused_center() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = crate::test_world_helpers::ground();
        let mut player = crate::player::Player::spawn(&app.world);
        app.player = Some(player);
        app.follow_player = true;
        let p = app.player.as_mut().unwrap();
        // Inside the play area (the 200x200 ground world's margins leave the
        // centre band 1280..1920 x 1000..2200 — the unclamped assertions need
        // the focused centre in it).
        p.x = 1600.0;
        p.y = 1600.0;
        let expected = Vec2::new(
            (p.x + crate::player::WIDTH as f32 * 0.5).trunc(),
            (p.y + crate::player::HEIGHT as f32 + p.gfx_off_y - 21.0).trunc(),
        );
        let mut state = CameraState::default();
        update_camera_at_draw(&mut app, &mut state);
        assert_eq!(app.camera, expected, "the focused centre, truncated");
        // `CurrentPan` shifts the centre (`:62569`'s `+ Main.CurrentPan`).
        state.current_pan = Vec2::new(96.0, -64.0);
        let mut state2 = state;
        update_camera_at_draw(&mut app, &mut state2);
        assert_eq!(app.camera, expected + Vec2::new(96.0, -64.0));
    }

    /// S1-B-4 — the world clamp: a pan that pushes the view past the play
    /// area's 640 px margins snaps back inside (`:63941-63950`), and the
    /// centre bound scales with the zoom (`ScaledSize = screen/zoom`,
    /// `Camera.cs:14` + `SpriteViewMatrix.cs:149-154`).
    #[test]
    fn s1_b_4_the_camera_clamps_to_the_play_area() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = crate::test_world_helpers::ground();
        let mut player = crate::player::Player::spawn(&app.world);
        app.player = Some(player);
        app.follow_player = true;
        let mut state = CameraState::default();
        if let Some(p) = app.player.as_mut() {
            p.x = 700.0;
            p.y = 700.0;
        }
        state.current_pan = Vec2::new(-5000.0, -5000.0);
        update_camera_at_draw(&mut app, &mut state);
        let (sw, sh) = screen_size(&app);
        // Zoom 1 (the flow_app default): the centre bound is `640 + screen/2`.
        let tl = Vec2::new(640.0 + sw * 0.5, 640.0 + sh * 0.5);
        assert!(
            app.camera.x >= tl.x - 0.001 && app.camera.y >= tl.y - 0.001,
            "the camera clamps into the play area ({:?} vs {:?})",
            app.camera,
            tl
        );
        // Zoom 2: `ScaledSize = screen/2`, so the bound tightens to `640 + screen/4`.
        app.zoom = 2.0;
        app.last_draw_zoom = 2.0;
        let mut state = CameraState::default();
        state.current_pan = Vec2::new(-5000.0, -5000.0);
        update_camera_at_draw(&mut app, &mut state);
        let tl = Vec2::new(640.0 + sw * 0.25, 640.0 + sh * 0.25);
        assert!(
            app.camera.x >= tl.x - 0.001 && app.camera.y >= tl.y - 0.001,
            "zoom 2 clamps at the scaled play area ({:?} vs {:?})",
            app.camera,
            tl
        );
    }

    /// F-08 — the `(int)` truncation is applied to `Main.screenPosition` (the
    /// view's top-left, `:62646-62647`), not the centre. With an odd-width
    /// view the half is fractional, so the two forms differ by one pixel.
    #[test]
    fn f08_the_camera_truncation_is_on_the_top_left() {
        let got = truncate_top_left(Vec2::new(1610.7, 1000.7), Vec2::new(1281.0, 721.0));
        assert_eq!(got, Vec2::new(1610.5, 1000.5));
        // The old centre form would have produced (1610, 1000).
        assert_ne!(got, Vec2::new(1610.0, 1000.0));
        // An even view is a no-op relative to the old form.
        let even = truncate_top_left(Vec2::new(1610.7, 1000.7), Vec2::new(1280.0, 720.0));
        assert_eq!(even, Vec2::new(1610.0, 1000.0));
    }

    /// F-07 — the clamp bounds use the full render zoom
    /// (`ForcedMinimumZoom * GameZoomTarget`, `:61999`) and the C# clamp
    /// order (`ClampScreenPositionToWorld`, `Main.cs:65661-65671`): at zoom
    /// 1.5 on the 200x200 ground world the translated view is 854x480 with
    /// translation (213, 120), so the play area clamps the centre into
    /// [1067..2133] x [880..2320].
    #[test]
    fn f07_the_camera_clamp_uses_the_render_zoom_and_rounds_the_bounds() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = crate::test_world_helpers::ground();
        let player = crate::player::Player::spawn(&app.world);
        app.player = Some(player);
        app.follow_player = true;
        app.zoom = 1.5;
        app.last_draw_zoom = 1.5;
        if let Some(p) = app.player.as_mut() {
            p.x = 700.0;
            p.y = 700.0;
        }
        // A large negative pan pins the centre at the play area's top-left
        // bound (`round(640 - translation) + screen/2`).
        let mut state = CameraState::default();
        state.current_pan = Vec2::new(-5000.0, -5000.0);
        update_camera_at_draw(&mut app, &mut state);
        assert_eq!(app.camera, Vec2::new(1067.0, 880.0), "zoom 1.5 lower clamp");
        // A large positive pan pins it at the bottom-right bound
        // (`round(world - 640 - ScaledSize - translation) + screen/2`).
        let mut state = CameraState::default();
        state.current_pan = Vec2::new(5000.0, 5000.0);
        update_camera_at_draw(&mut app, &mut state);
        assert_eq!(app.camera, Vec2::new(2133.0, 2320.0), "zoom 1.5 upper clamp");
    }

    /// c23813 — the in-world chest-rename keyboard is `IngameFancyUI`
    /// (`Main.editChest` keeps `gameMenu == false`), so the draw-time camera
    /// still snaps/updates while it is open (`Main.cs:64303-64306`).
    #[test]
    fn the_chest_rename_keyboard_keeps_the_camera_update_live() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = crate::test_world_helpers::ground();
        let player = crate::player::Player::spawn(&app.world);
        app.player = Some(player);
        app.follow_player = true;
        app.open_keyboard_with_tail(
            crate::ui::keyboard::Request {
                label: crate::ui::keyboard::enter_new_name(),
                initial: String::new(),
                allow_empty: false,
                max_length: 20,
                context: crate::ui::keyboard::Context::Chest,
            },
            None,
            crate::app::flow::KeyboardTail::ChestRename,
        );
        assert!(app.chest_editing(), "the chest rename keyboard is up");
        let p = app.player.as_mut().unwrap();
        p.x = 1600.0;
        p.y = 1600.0;
        let expected = Vec2::new(
            (p.x + crate::player::WIDTH as f32 * 0.5).trunc(),
            (p.y + crate::player::HEIGHT as f32 + p.gfx_off_y - 21.0).trunc(),
        );
        let mut state = CameraState::default();
        update_camera_at_draw(&mut app, &mut state);
        assert_eq!(app.camera, expected, "the camera still follows the player");
    }

    /// c23816 — XNA `Vector2.Clamp` applies the max bound then the min bound:
    /// when the view is wider than the play area (`min > max`) the result is
    /// the min bound, not an in-between value (`Main.cs:65670`). A 100x100
    /// (1600 px) world at zoom 1 has play area 640..960 x 640..960 — the
    /// 1280x720 view is wider, so min_center (1280, 1000) beats max_center
    /// (320, 600) and the camera lands on the min bound.
    #[test]
    fn the_play_area_clamp_follows_the_xna_bound_order() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = tr_core::World::new("small".into(), 100, 100);
        let player = crate::player::Player::spawn(&app.world);
        app.player = Some(player);
        app.follow_player = true;
        if let Some(p) = app.player.as_mut() {
            p.x = 800.0;
            p.y = 800.0;
        }
        let mut state = CameraState::default();
        update_camera_at_draw(&mut app, &mut state);
        assert_eq!(
            app.camera,
            Vec2::new(1280.0, 1000.0),
            "min bound wins when the view is wider than the play area"
        );
    }

    /// c23812 / c23817 — the far-teleport arm runs `BlackFadeCameraTeleport`:
    /// the instant-BG counter, background delay/style, `skipTransitions`, the
    /// scene-metrics rescan and the `maxQ` arm (`Main.cs:64258-64276`).
    #[test]
    fn the_far_teleport_arm_runs_the_black_fade_reset() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = crate::test_world_helpers::ground();
        let player = crate::player::Player::spawn(&app.world);
        app.player = Some(player);
        app.bg_instant = 0;
        app.bg_delay = 7;
        app.scene_state.skip_transitions = false;
        let mut state = CameraState::default();
        let mut camera = app.camera;
        let bfd = black_fade_dist(&app);
        start_camera_transition_for_player_teleport(
            &mut app,
            &mut state,
            &mut camera,
            Vec2::ZERO,
            Vec2::new(bfd + 1000.0, bfd + 1000.0),
            Vec2::new(bfd + 1010.0, bfd + 1000.0 + crate::player::HEIGHT as f32),
            0.0,
            bfd,
            0.1,
            0,
        );
        assert_eq!(app.bg_instant, 10, "instantBGTransitionCounter = 10");
        assert_eq!(app.bg_delay, 0, "bgDelay = 0");
        assert_eq!(app.bg_style, app.preferred_bg_style(), "bgStyle re-picks");
        assert!(app.scene_state.skip_transitions, "SceneState.skipTransitions = true");
        assert_eq!(state.camera_lerp, 0.0, "the far arm snaps instead of lerping");
    }

    /// c23812 / c23817 — the far-pan snap arm (`CurrentPan = targetPan`) runs
    /// the same `BlackFadeCameraTeleport` (`Main.cs:64419-64423`).
    #[test]
    fn the_far_pan_snap_runs_the_black_fade_reset() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = crate::test_world_helpers::ground();
        let player = crate::player::Player::spawn(&app.world);
        app.player = Some(player);
        app.follow_player = true;
        app.bg_instant = 2;
        app.bg_delay = 7;
        app.scene_state.skip_transitions = false;
        let mut state = CameraState::default();
        state.current_pan = Vec2::new(1.0e6, 0.0);
        update_camera_pan(&mut app, &mut state);
        assert_eq!(state.current_pan, Vec2::ZERO, "the pan snapped to targetPan");
        assert_eq!(app.bg_instant, 10, "BlackFadeCameraTeleport ran on the pan snap");
        assert_eq!(app.bg_delay, 0);
        assert!(app.scene_state.skip_transitions);
    }

    /// c23814 / c23815 — `CameraModifierStack` port: a punch added to the
    /// stack shifts `ApplyTo`'s camera centre by `direction * strength` on
    /// its first frame (cos 0 = 1, remap 1, falloff 1) before the `(int)`
    /// truncation, honours the `use_screen_shake` add gate, and expires at
    /// its frame count (`PunchCameraModifier.cs:40-55`).
    #[test]
    fn camera_modifiers_apply_before_truncation_and_expire() {
        let screen = Vec2::new(1280.0, 720.0);
        let mut stack = CameraModifierStack::default();
        let make_punch = || {
            PunchCameraModifier::new(
                Vec2::new(1600.0, 1600.0),
                Vec2::new(1.0, 0.0),
                5.0,
                6.0,
                15,
                -1.0,
                Some("NoMoreTargets"),
            )
        };
        stack.add_punch(make_punch(), false);
        assert!(stack.modifiers.is_empty(), "screen shake is dropped when UseScreenShake is off");
        let mut quiet = make_punch();
        quiet.set_screen_shake(false);
        stack.add_punch(quiet, false);
        assert_eq!(stack.modifiers.len(), 1, "non-shake modifiers are kept with the setting off");
        stack.add_punch(make_punch(), true);
        assert_eq!(stack.modifiers.len(), 1, "the identical identity is replaced");
        let mut center = Vec2::new(1600.0, 1600.0);
        stack.apply_to(&mut center, screen);
        assert_eq!(center, Vec2::new(1605.0, 1600.0), "frame 0 offset is direction * strength");
        for _ in 1..15 {
            let mut c = center;
            stack.apply_to(&mut c, screen);
        }
        let mut after = Vec2::new(1600.0, 1600.0);
        stack.apply_to(&mut after, screen);
        assert_eq!(after, Vec2::new(1600.0, 1600.0), "the finished modifier is dropped");
    }

    /// c23814 / c23815 — `update_camera_at_draw` applies the modifier stack
    /// between the lerp and the `(int)` truncation (`Main.cs:64356-64358`):
    /// a `FixedMovePerFrameCameraModifier` y-offset lands on the centre.
    #[test]
    fn update_camera_at_draw_applies_the_camera_modifier_before_truncation() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = crate::test_world_helpers::ground();
        let player = crate::player::Player::spawn(&app.world);
        app.player = Some(player);
        app.follow_player = true;
        if let Some(p) = app.player.as_mut() {
            p.x = 1600.0;
            p.y = 1600.0;
        }
        let p = app.player.as_ref().unwrap();
        let base = Vec2::new(
            p.x + crate::player::WIDTH as f32 * 0.5,
            p.y + crate::player::HEIGHT as f32 + p.gfx_off_y - 21.0,
        );
        app.camera_modifiers.add_fixed_move(
            FixedMovePerFrameCameraModifier::new(Vec2::new(0.0, 20.0), 0.0, 2.0, Some("StoolJump")),
            true,
        );
        let mut state = CameraState::default();
        update_camera_at_draw(&mut app, &mut state);
        assert_eq!(app.camera, base + Vec2::new(0.0, 20.0), "the fix-move offset hit the centre");
    }

    /// S1-B-4 — the teleport transition: `SetCameraLerp` (`:3140-3144`) arms
    /// the draw arm's lerp (`:62638-62646`), `UpdateCameraLerp`
    /// (`:18143-18156`) speeds it up past the delay and caps it at 1, and
    /// once the camera catches the player the arm clears the lerp
    /// (`:62640-62642`'s `< 0.25f` gate).
    #[test]
    fn s1_b_4_the_teleport_transition_lerps_then_clears() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = crate::test_world_helpers::ground();
        let mut player = crate::player::Player::spawn(&app.world);
        app.player = Some(player);
        app.follow_player = true;
        let mut state = CameraState::default();
        let mut camera = app.camera;
        let bfd = black_fade_dist(&app);
        start_camera_transition_for_player_teleport(
            &mut app,
            &mut state,
            &mut camera,
            Vec2::ZERO,
            Vec2::ZERO,
            Vec2::ZERO,
            0.0,
            bfd,
            0.1,
            0,
        );
        app.camera = camera;
        assert_eq!(state.camera_lerp, 0.1);
        // The draw arm lerps toward the player while the lerp lives (the
        // player sits inside the play area — the clamp holds the camera on
        // the focused centre there).
        if let Some(p) = app.player.as_mut() {
            p.x = 1600.0;
            p.y = 1600.0;
        }
        app.camera = Vec2::new(100.0, 100.0);
        update_camera_at_draw(&mut app, &mut state);
        assert!(
            (app.camera.x - 100.0).abs() > 1.0,
            "the lerp moved the camera off the old position ({})",
            app.camera.x
        );
        // The update walk's timer runs past the delay and caps the lerp.
        for _ in 0..3200 {
            update_camera_lerp(&mut app, &mut state);
        }
        assert_eq!(state.camera_lerp, 1.0, "the lerp caps at 1 (`:18152`)");
        // Drive the lerp draws until the camera catches the player: the
        // gate (`:62639-62642`) compares the frame's old camera against the
        // focused centre minus the velocity's length.
        for _ in 0..2000 {
            update_camera_at_draw(&mut app, &mut state);
            if state.camera_lerp == 0.0 {
                break;
            }
        }
        assert_eq!(
            state.camera_lerp, 0.0,
            "the < 0.25 catch clears the transition once the camera lands"
        );
    }

    /// E6-9 — the player-controlled pan: with binoculars held (`panFactor`
    /// 2/3, `needsMouseRight`) and RMB down, the pointer at the view's right
    /// edge walks `CurrentPan` toward `vector * ScaledSize/2 * panFactor`
    /// (`Main.cs:62748-62823`).
    #[test]
    fn e6_9_the_hold_rmb_pan_moves_the_current_pan() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = crate::test_world_helpers::ground();
        let mut player = crate::player::Player::spawn(&app.world);
        player.held_item_kind = 1254; // Sniper Rifle (scoped)
        app.player = Some(player);
        app.place_down = true;
        let (sw, sh) = screen_size(&app);
        app.mouse_pos = Vec2::new(sw, sh * 0.5);
        let mut state = CameraState::default();
        update_camera_pan(&mut app, &mut state);
        assert!(
            state.current_pan.x > 0.0,
            "RMB + binoculars pans toward the right edge ({})",
            state.current_pan.x
        );
        assert_eq!(state.current_pan.y, 0.0, "the pointer's y is centred");
        // Without the held pan item the C# refuses (`panFactor <= 0`).
        app.player.as_mut().unwrap().held_item_kind = 0;
        let mut state = CameraState::default();
        update_camera_pan(&mut app, &mut state);
        assert_eq!(state.current_pan, Vec2::ZERO, "no scope item, no pan");
    }

    /// a13-cam-01-3 — `GetPanControlValues`'s arm order (`Player.cs:6259-6280`):
    /// the plain 0.5 scope floor, the Sniper Rifle's 2/3, Sniper + scope 0.8
    /// and the Binoculars' 2/3/no-RMB arm, read from the ported `Player.scope`
    /// (set at `:14989-14999`, cleared at `:18716`); each later arm overrides
    /// the previous one, exactly as in the C#.
    #[test]
    fn a13_cam_01_3_pan_factors_follow_the_scope_arm_order() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = crate::test_world_helpers::ground();
        let mut player = crate::player::Player::spawn(&app.world);
        player.held_item_kind = 0;
        // Neither the scope nor a pan item: refused (`panFactor = -1`).
        player.scope = false;
        assert_eq!(pan_control_values(&player), (-1.0, true));
        // `if (scope) panFactor = 0.5f;` (`:6263-6266`).
        player.scope = true;
        assert_eq!(pan_control_values(&player), (0.5, true));
        // Sniper Rifle: 2/3 unscoped (`:6267-6270`), 0.8 with the scope
        // (`:6271-6274`).
        player.held_item_kind = 1254;
        player.scope = false;
        assert_eq!(pan_control_values(&player), (2.0 / 3.0, true));
        player.scope = true;
        assert_eq!(pan_control_values(&player), (0.8, true));
        // Binoculars: 2/3 without RMB (`:6275-6279`), scope or not.
        player.held_item_kind = 1299;
        player.scope = false;
        assert_eq!(pan_control_values(&player), (2.0 / 3.0, false));
        player.scope = true;
        assert_eq!(pan_control_values(&player), (2.0 / 3.0, false));
    }

    /// a14-a176 — the pan vector reads `Main.mouseX/Y` after
    /// `PlayerInput.SetZoom_MouseInWorld` (`PlayerInput.cs:2563-2576`):
    /// `half + (raw - half) / RenderZoom`, `(int)`-truncated, then
    /// `Utils.Clamp(mouseX, 0, screenWidth)` (`Main.cs:64498-64500`). At zoom
    /// 2 a pointer at the right screen edge lands at 3/4 of the screen
    /// (`vector.x == 0.5`), not at 1.0.
    #[test]
    fn a14_a176_the_pan_vector_uses_the_zoom_inverted_mouse() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = crate::test_world_helpers::ground();
        let mut player = crate::player::Player::spawn(&app.world);
        player.held_item_kind = 1254; // Sniper Rifle: panFactor 2/3
        app.player = Some(player);
        app.place_down = true;
        app.zoom = 2.0;
        app.last_draw_zoom = 2.0;
        let (sw, sh) = screen_size(&app);
        let screen = Vec2::new(sw, sh);
        let raw = Vec2::new(sw, sh * 0.5);
        app.mouse_pos = raw;
        let mut state = CameraState::default();
        let mut target_pan = Vec2::ZERO;
        let mut max_pan_speed = 0.0f32;
        assert!(get_player_controlled_camera_pan(
            &mut app,
            &mut state,
            &mut target_pan,
            &mut max_pan_speed
        ));
        let render_zoom = quantized_zoom(app.render_zoom(screen));
        assert_eq!(render_zoom, 2.0, "1280x720 has ForcedMinimumZoom 1");
        let half = screen * 0.5;
        let moved = half + (raw - half) / render_zoom;
        let mouse = Vec2::new(moved.x as i32 as f32, moved.y as i32 as f32);
        let vector = Vec2::new(mouse.x.clamp(0.0, sw), mouse.y.clamp(0.0, sh))
            / screen
            * 2.0
            - Vec2::ONE;
        assert_eq!(vector, Vec2::new(0.5, 0.0), "zoom 2 halves the edge offset");
        let (_, scaled) = view_frame(screen, app.render_zoom(screen));
        assert_eq!(target_pan, vector * scaled * 0.5 * (2.0 / 3.0));
        // The old raw-mouse form put the edge at vector.x == 1.0 (the
        // negative control).
        let raw_vector = Vec2::new(raw.x.clamp(0.0, sw), raw.y.clamp(0.0, sh)) / screen * 2.0
            - Vec2::ONE;
        assert_eq!(raw_vector.x, 1.0);
        assert_ne!(target_pan.x, raw_vector.x * scaled.x * 0.5 * (2.0 / 3.0));
        // `(int)` truncation: a (raw - half) of (+1, -1) at zoom 2 lands on
        // half + (0.5, -0.5) -> (int) -> (half.x, half.y - 1) (trunc toward
        // zero, `PlayerInput.cs:2574-2575`).
        app.mouse_pos = Vec2::new(half.x + 1.0, half.y - 1.0);
        let mut state = CameraState::default();
        let mut target_pan2 = Vec2::ZERO;
        let mut max_pan_speed2 = 0.0f32;
        assert!(get_player_controlled_camera_pan(
            &mut app,
            &mut state,
            &mut target_pan2,
            &mut max_pan_speed2
        ));
        let moved2 = half + (app.mouse_pos - half) / render_zoom;
        assert_eq!(
            (moved2.x, moved2.y),
            (half.x + 0.5, half.y - 0.5),
            "zoom 2 halves the sub-pixel offset"
        );
        let mouse2 = Vec2::new(moved2.x as i32 as f32, moved2.y as i32 as f32);
        assert_eq!(
            mouse2,
            Vec2::new(half.x, half.y - 1.0),
            "the (int) cast truncates before the clamp"
        );
        let vector2 = Vec2::new(mouse2.x.clamp(0.0, sw), mouse2.y.clamp(0.0, sh)) / screen * 2.0
            - Vec2::ONE;
        let (_, scaled2) = view_frame(screen, app.render_zoom(screen));
        assert_eq!(target_pan2, vector2 * scaled2 * 0.5 * (2.0 / 3.0));
    }

    /// Spawns a live golf ball (721) into `app.projectiles` and records its
    /// swing so `get_object_tracking_camera_pan` reports its centre.
    fn record_golf_tracking(app: &mut crate::app::App) -> Vec2 {
        let slot = app
            .projectiles
            .spawn_with_data(721, 1584.0, 1584.0, 0.0, 0.0, 0, 0.0)
            .expect("golf ball projectile data");
        let q = &app.projectiles.slots()[slot];
        let (cx, cy) = q.center();
        let center = Vec2::new(cx, cy);
        let ball = tr_core::golf_state::GolfBall {
            who_am_i: slot,
            kind: q.kind as i32,
            owner: q.owner as i32,
            active: true,
            position: q.pos,
            center,
            ai1: q.ai[1],
            local_ai1: 1.0,
        };
        app.golf_state.record_swing(&ball);
        center
    }

    /// A05-0121 — `UpdateCameraPan` publishes the tracked point on
    /// `netCameraTarget` (`Main.cs:64393/64407`), clears it at the next entry
    /// outside tracking, and the `13` resend predicate matches `:64428`
    /// (presence change or > 160 px drift).
    #[test]
    fn a05_0121_update_camera_pan_publishes_and_clears_net_camera_target() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = crate::test_world_helpers::ground();
        let player = crate::player::Player::spawn(&app.world);
        app.player = Some(player);
        let center = record_golf_tracking(&mut app);
        let mut state = CameraState::default();
        update_camera_pan(&mut app, &mut state);
        assert_eq!(
            state.net_camera_target,
            Some(center),
            "the tracked golf ball is stored on netCameraTarget"
        );
        // Leaving the tracked object clears `netCameraTarget` at entry.
        app.golf_state.cancel_ball_tracking();
        update_camera_pan(&mut app, &mut state);
        assert_eq!(state.net_camera_target, None, "cleared at :64393");
        // `Main.cs:64428` resend predicate.
        assert!(camera_target_needs_sync(Some(Vec2::ZERO), None));
        assert!(camera_target_needs_sync(None, Some(Vec2::ZERO)));
        assert!(!camera_target_needs_sync(None, None));
        assert!(!camera_target_needs_sync(
            Some(Vec2::new(160.0, 0.0)),
            Some(Vec2::ZERO)
        ));
        assert!(camera_target_needs_sync(
            Some(Vec2::new(160.5, 0.0)),
            Some(Vec2::ZERO)
        ));
    }

    /// A05-0122 — `BlackFadeCameraTeleport`'s inline `UpdateSceneMetrics`
    /// centres the scan on the live `LocalPlayer.Center` (the live
    /// `width`/`height` fields, `Entity.cs:50-55`), not the WIDTH/HEIGHT
    /// constants.
    #[test]
    fn a05_0122_black_fade_scan_center_uses_live_player_size() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = crate::test_world_helpers::ground();
        let mut player = crate::player::Player::spawn(&app.world);
        player.x = 1600.0;
        player.y = 1500.0;
        player.width = crate::player::WIDTH + 4.0;
        player.height = crate::player::HEIGHT + 8.0;
        app.player = Some(player);
        black_fade_camera_teleport(&mut app);
        let p = app.player.as_ref().unwrap();
        assert_eq!(
            app.scene_metrics.center,
            [p.x + p.width * 0.5, p.y + p.height * 0.5]
        );
        assert_ne!(
            app.scene_metrics.center,
            [
                p.x + crate::player::WIDTH * 0.5,
                p.y + crate::player::HEIGHT * 0.5
            ]
        );
    }

    /// A05-0123 — `BlackFadeCameraTeleport`'s inline `UpdateSceneMetrics`
    /// scans at the tracked object while `GetObjectTrackingCameraPan` is
    /// live (`Main.cs:64234-64242`), and `GetAreaToLight` scans the unscaled
    /// rect in the legacy light modes and uses the last draw's zoom.
    #[test]
    fn a05_0123_black_fade_scan_tracks_object_and_honors_light_mode_and_last_draw_zoom() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = crate::test_world_helpers::ground();
        let mut player = crate::player::Player::spawn(&app.world);
        player.x = 1500.0;
        player.y = 1500.0;
        app.player = Some(player);
        app.camera = Vec2::new(4800.0, 800.0);
        let screen = Vec2::new(1280.0, 720.0);
        app.zoom = 2.0;
        app.last_draw_zoom = 1.0;
        app.light_mode = tr_core::lighting::LightMode::Color;
        // Last-draw zoom 1.0 (not this tick's target; 2.0): 1280x720 has
        // ForcedMinimumZoom 1, so the scaled rect is the full screen:
        // (4160, 440)..(5440, 1160) -> tiles (259, 26, 342, 74) + 28.
        let (center, area) = scene_metrics_scan_inputs(&app, screen);
        let p = app.player.as_ref().unwrap();
        assert_eq!(center, [p.x + p.width * 0.5, p.y + p.height * 0.5]);
        assert_eq!(area, (231, -2, 370, 102), "last-draw zoom 1 scaled rect");
        // Legacy light modes scan the unscaled rect regardless of zoom.
        app.last_draw_zoom = 2.0;
        app.light_mode = tr_core::lighting::LightMode::White;
        let (_, area) = scene_metrics_scan_inputs(&app, screen);
        assert_eq!(area, (231, -2, 370, 102), "legacy light unscaled rect");
        // New lighting at last-draw zoom 2: ScaledPosition (4480, 620),
        // ScaledSize (640, 360) -> tiles (279, 37, 322, 63) + 28.
        app.light_mode = tr_core::lighting::LightMode::Color;
        let (_, area) = scene_metrics_scan_inputs(&app, screen);
        assert_eq!(area, (251, 9, 350, 91), "color light scaled rect at zoom 2");
        // With the golf ball tracked the centre is the ball, not the player.
        let ball_center = record_golf_tracking(&mut app);
        black_fade_camera_teleport(&mut app);
        assert_eq!(app.scene_metrics.center, [ball_center.x, ball_center.y]);
        app.golf_state.cancel_ball_tracking();
        black_fade_camera_teleport(&mut app);
        let p = app.player.as_ref().unwrap();
        assert_eq!(
            app.scene_metrics.center,
            [p.x + p.width * 0.5, p.y + p.height * 0.5]
        );
    }

    /// A05-0124 — `StartCameraTransitionForPlayerTeleport`'s
    /// `IsCameraTrackingObject` arm (`Main.cs:64285-64289`): while the object
    /// tracking camera (golf ball) is active, the pan is shifted by
    /// `oldPosition - LocalPlayer.position` and the transition returns before
    /// folding/clearing the pan or arming the lerp / black fade.
    #[test]
    fn a05_0124_teleport_transition_keeps_pan_while_tracking_object() {
        let mut app = crate::app::flow::front_flow_tests::flow_app(None, vec![], vec![]);
        app.world = crate::test_world_helpers::ground();
        let mut player = crate::player::Player::spawn(&app.world);
        player.x = 1600.0;
        player.y = 1500.0;
        app.player = Some(player);
        let _ = record_golf_tracking(&mut app);
        let mut state = CameraState::default();
        state.current_pan = Vec2::new(10.0, 20.0);
        let mut camera = Vec2::new(123.0, 456.0);
        let old_position = Vec2::new(1600.0, 1500.0);
        let player_position = Vec2::new(9000.0, 9000.0);
        let bfd = black_fade_dist(&app);
        app.bg_instant = 0;
        start_camera_transition_for_player_teleport(
            &mut app,
            &mut state,
            &mut camera,
            old_position,
            player_position,
            player_position,
            0.0,
            bfd,
            0.1,
            0,
        );
        assert_eq!(
            state.current_pan,
            Vec2::new(10.0, 20.0) + old_position - player_position,
            "CurrentPan += oldPosition - LocalPlayer.position"
        );
        assert_eq!(state.camera_lerp, 0.0, "no lerp armed while tracking");
        assert_eq!(camera, Vec2::new(123.0, 456.0), "camera untouched");
        assert_eq!(app.bg_instant, 0, "no BlackFadeCameraTeleport while tracking");
        // Without tracking the pan is folded into the old position and the far
        // jump runs the black-fade reset.
        app.golf_state.cancel_ball_tracking();
        start_camera_transition_for_player_teleport(
            &mut app,
            &mut state,
            &mut camera,
            old_position,
            player_position,
            player_position,
            0.0,
            bfd,
            0.1,
            0,
        );
        assert_eq!(state.current_pan, Vec2::ZERO);
        assert_eq!(app.bg_instant, 10, "the far arm ran BlackFadeCameraTeleport");
    }
}
