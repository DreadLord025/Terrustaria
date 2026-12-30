//! The capture-mode frame driver — the App-side glue that pumps the
//! [`crate::capture::CaptureManager`] state machine once per frame at the
//! C# call sites: `CaptureManager.Instance.DrawTick()` at the `DoDraw` head
//! (`Main.cs:63414`) and `CaptureManager.Instance.Update(context)` in the
//! interface pass (`DrawInterface_10_CheckCaptureManager`, `Main.cs:47420`;
//! the fullscreen-map arm, `Main.cs:63871`).
//!
//! S1-E-17: the manager + interface + camera plumbing are ported whole
//! (`crate::capture`); the GPU render half (`Main.DrawCapture`,
//! `Main.cs:58278-58693`, the chunk renders into the 2048² framebuffer) is
//! `crate::app::capture_render::GpuCaptureRenderer` (headless runs without
//! the gpu/renderer/family triple keep the [`PendingCaptureRenderer`]
//! fallback). The selection UI is rasterized by
//! [`crate::capture::CaptureInterface::draw`] from both `DoDraw` arms
//! (`Main.cs:47421-47424` world, `:63872-63875` map); the countdown and the
//! `IsCapturing` scene-metrics gate (`Main.cs:64229`) are live.

use glam::Vec2;

use crate::app::App;
use crate::capture::{
    CaptureInput, CaptureRenderer, CaptureSettings, CaptureWorldInfo, SelectionContext,
    ToolbarAction,
};

/// The S1-G-13 placeholder renderer: `render_chunk` returns `None` (the
/// chunk render through the targets is not wired yet), so
/// `CaptureCamera.DrawTick` advances the tile counter and drains the queue
/// but blits nothing. The render-target FAMILY it needs now exists
/// (`tr_render::RenderTargetFamily`, `App.targets` — `Main.InitTargets`,
/// `Main.cs:59787`); the remaining half is `Main.DrawCapture`
/// (`Main.cs:58278-58693`) rendering the world through those layers into
/// the 2048² framebuffer, which replaces this stub.
struct PendingCaptureRenderer;

impl CaptureRenderer for PendingCaptureRenderer {
    fn render_chunk(
        &mut self,
        _chunk: &crate::capture::CaptureChunk,
        _settings: &CaptureSettings,
        _scaled_framebuffer_size: i32,
    ) -> Option<Vec<u8>> {
        None
    }
}

/// The finished-image file name (`CaptureCamera.cs:378`): `FinishCapture`
/// reads `_activeSettings.OutputName` at finish time, after the countdown's
/// frame-4 `Capture(settings)` (`CaptureCamera.cs:212-215`). A single-chunk
/// capture starts and drains in the same `draw_tick`, so the pre-tick active
/// name is `None`; the name then comes from the settings `draw_tick` started
/// (c0010).
fn finished_output_name(pending: Option<String>, start: Option<&CaptureSettings>) -> String {
    pending
        .or_else(|| start.map(|s| s.output_name.clone()))
        .unwrap_or_default()
}

/// The chunk `CaptureCamera::draw_tick` pops next (`CaptureCamera.cs:163-217`):
/// the grid is deterministic (126-tile stride, 128-tile cap from the capture
/// area's top-left, `capture.rs` `CaptureCamera::capture`) and `draw_tick`
/// pops one chunk per call, advancing `tiles_processed` by the chunk's tile
/// count. Replaying the same f32 accumulation locates the chunk from
/// `get_progress()` without reaching into the camera's private queue.
fn capture_chunk_at_progress(
    area: crate::capture::CaptureRect,
    progress: f32,
) -> crate::capture::CaptureRect {
    use crate::capture::{CaptureRect, CHUNK_SIZE, INNER_CHUNK_SIZE};
    let total = (area.width * area.height) as f32;
    let mut processed = 0.0f32;
    let mut last = CaptureRect::new(
        area.x,
        area.y,
        CHUNK_SIZE.min(area.width),
        CHUNK_SIZE.min(area.height),
    );
    let mut i = area.x;
    while i < area.x + area.width {
        let mut j = area.y;
        while j < area.y + area.height {
            let w = CHUNK_SIZE.min(area.x + area.width - i);
            let h = CHUNK_SIZE.min(area.y + area.height - j);
            let chunk = CaptureRect::new(i, j, w, h);
            if processed / total == progress {
                return chunk;
            }
            last = chunk;
            processed += (w * h) as f32;
            j += INNER_CHUNK_SIZE;
        }
        i += INNER_CHUNK_SIZE;
    }
    last
}

/// `Main.cs:58340-58349` containment gate: the live snow-flake cull runs
/// unless the WHOLE capture area lies strictly inside the saved live view
/// (the view saved before `DrawCapture` overrides `screenPosition` /
/// `screenWidth`/`screenHeight` with the chunk rect, `:58299-58307`).
fn capture_snow_cull_armed(
    area: crate::capture::CaptureRect,
    view_pos: Vec2,
    view_size: Vec2,
) -> bool {
    let left = (area.x * 16) as f32;
    let top = (area.y * 16) as f32;
    let right = ((area.x + area.width) * 16) as f32;
    let bottom = ((area.y + area.height) * 16) as f32;
    !(left > view_pos.x - 16.0
        && top > view_pos.y - 16.0
        && right < view_pos.x + view_size.x + 16.0
        && bottom < view_pos.y + view_size.y + 16.0)
}

/// The capture's `SpawnCtx` for one chunk: `Main.DrawCapture` overrides
/// `screenWidth = area.Width << 4`, `screenHeight = area.Height << 4`,
/// `screenPosition = new Vector2(area.X * 16, area.Y * 16)` (`Main.cs:58303-
/// 58305`), so `Dust.NewDust`'s rectangle cull (`Dust.cs:103`) uses the chunk
/// rect — not the live viewport. The paused/menu/generating/max-dust flags
/// stay the ones `App::spawn_ctx` reads.
fn capture_chunk_spawn_ctx(app: &App, area: crate::capture::CaptureRect) -> tr_core::particles::SpawnCtx {
    tr_core::particles::SpawnCtx {
        game_menu: app.menu.is_some() || app.front.is_some(),
        game_paused: app.game_paused,
        generating: false,
        screen_position: Vec2::new((area.x * 16) as f32, (area.y * 16) as f32),
        screen_size: Vec2::new((area.width * 16) as f32, (area.height * 16) as f32),
        max_dust_to_draw: app.gfx_quality.max_dust_to_draw,
    }
}

impl App {
    /// The per-frame capture update — `CaptureManager.Instance.Update`
    /// (`CaptureManager.cs:70-73`) at the interface-pass call site
    /// (`Main.cs:47420` world / `:63871` map). It rides the interface pass, so
    /// it is gated on the menu/front pair only: the front end never draws the
    /// capture UI, but the update-side focus pause does NOT stop it
    /// (`DrawInterface_10_CheckCaptureManager` runs inside `DoDraw`, a13-cap-
    /// 01-9; `frame.rs` calls this after the `DrawTick` head). The input
    /// snapshot mirrors `Main.mouseX/Y`, `mouseLeft/Right`,
    /// `mouseLeftRelease`, `MouseWorld`, the `ToggleCameraMode` trigger and
    /// the player gates (`CaptureInterface.cs:998`).
    ///
    /// The `ToggleCameraMode` trigger is the port's capture-toggle key,
    /// resolved from the rebindable input profile (`ToggleCameraMode`, default
    /// F4, `PlayerInput.cs:2126`) like the other trigger reads. The key is
    /// read as a held flag; the interface's own `KeyToggleActiveHeld` latch
    /// (`CaptureInterface.cs:909`, `:998-1002`) turns it into a press edge.
    pub(crate) fn update_capture(&mut self, screen: Vec2) {
        let (sw, sh) = (screen.x, screen.y);
        // `Main.MouseWorld` — the screen→world transform the right-click
        // cluster uses (`clicks.rs:6721-6722`) and `SetZoom_World` uses
        // (`PlayerInput.cs:2563-2577`): `App::mouse_world_with_zoom` =
        // RenderZoom (ForcedMinimumZoom * zoom) + the `(int)` truncation of
        // `screen/2 + (mouse - screen/2)/RenderZoom` before the camera add.
        // The capture interface updates in the draw pass after the draw's
        // `GameViewMatrix.Zoom` rebuild (`Main.cs:63704`) and calls
        // `PlayerInput.SetZoom_World()` (`CaptureInterface.cs:956`), so it
        // reads THIS draw's zoom (A09-0057), unlike the update pass.
        let mw = self.mouse_world_with_zoom(screen, self.render_zoom(screen));
        let (mouse_world_x, mouse_world_y) = (mw.x, mw.y);
        // `Main.screenPosition` = `Camera.UnscaledPosition`
        // (`PlayerFocusedScreenPosition`, `Main.cs:64280`: the centre -
        // `Camera.UnscaledSize * 0.5`), i.e. the UNSCALED world-px top-left.
        // DragBounds roots its screen box in it (`CaptureInterface.cs:394`,
        // `:430`), so it must not carry the zoom; the scaled top-left
        // (`Camera.ScaledPosition`) is only wanted by `FullScreenArea`
        // (`:1163-1164`) and is rebuilt at that call site.
        let screen_position_x = self.camera.x - sw * 0.5;
        let screen_position_y = self.camera.y - sh * 0.5;
        let map_fullscreen = self.map.as_ref().is_some_and(|m| m.open);
        // `Main.mapFullscreenPos/Scale` (`WorldMap::pos/scale`, tiles and
        // px per tile) — the `GetMapCoords` inputs (`CaptureInterface.cs:1351-1377`).
        let (map_pos, map_scale) = self
            .map
            .as_ref()
            .map_or(([0.0, 0.0], 1.0), |m| (m.pos, m.scale));
        // `PlayerInput.SetZoom_UI` (`PlayerInput.cs:2537-2540` ->
        // `SetZoom_Scaled(1f / Main.UIScale)`, `:2579-2586`): the toolbar and
        // settings-panel hit tests run on `(int)(raw / Main.UIScale)`
        // (`CaptureInterface.cs:996`, `:1012`, `:821-822`).
        let ui_mouse = self.hud_pointer();
        // `PlayerInput.SetZoom_World` (`:2547-2551` -> `SetZoom_MouseInWorld`,
        // `:2563-2577`): DragBounds' screen pointer is
        // `(int)(screen/2 + (raw - screen/2) / RenderZoom)`, RenderZoom being
        // `ForcedMinimumZoom * zoom` — the same truncation `App::mouse_world`
        // applies before the camera add.
        let half = screen * 0.5;
        let zoom_scaled = half + (self.mouse_pos - half) / self.render_zoom(screen);
        let zoom_mouse = Vec2::new(zoom_scaled.x as i32 as f32, zoom_scaled.y as i32 as f32);
        // `PlayerInput.Triggers.Current.ToggleCameraMode` (default F4,
        // `PlayerInput.cs:2126`) resolved through the rebindable profile row
        // like `ViewZoomIn` (`app/mod.rs:3309-3324`). The borrowed key-name
        // slice is iterated in place (C0677 — no per-frame `.to_vec()` clone).
        let toggle_camera_mode = self
            .ingame_options
            .controls
            .registry
            .current()
            .keys(crate::input_profiles::InputMode::Keyboard, "ToggleCameraMode")
            .iter()
            .any(|name| {
                crate::input_map::parse_key(name).is_some_and(|k| self.keys.contains(&k))
            });
        let input = CaptureInput {
            mouse_x: ui_mouse.x,
            mouse_y: ui_mouse.y,
            mouse_zoom_x: zoom_mouse.x,
            mouse_zoom_y: zoom_mouse.y,
            // `PlayerInput.SetZoom_Unscaled` (`PlayerInput.cs:2553-2561`): the
            // raw backbuffer pointer the fullscreen-map arms read (`:117`,
            // `:398`, `:466`).
            mouse_raw_x: self.mouse_pos.x,
            mouse_raw_y: self.mouse_pos.y,
            // `Main.mouseLeft` is the raw left trigger (`PlayerInput.cs:906`),
            // not the controlUseItem-folded `mine_down`
            // (`world_sim/player.rs:1345`).
            mouse_left: self.mouse_down,
            mouse_right: self.place_down,
            // `Main.mouseLeftRelease` (`CaptureInterface.cs:984`): the C# sets
            // it to `!Main.mouseLeft` at the draw tail (`Main.cs:51905-51912`,
            // `:62172-62179`), so it is LAST frame's button-up — feed the frame
            // head's snapshot. Not `mine_released` (`Player.releaseUseItem`,
            // forced true on held auto-reuse frames, `editing.rs:2753-2754`)
            // and not `ui_left_press` (the click cluster consumes it before
            // this pass, `clicks.rs`).
            mouse_left_release: self.capture_left_release,
            mouse_world_x,
            mouse_world_y,
            toggle_camera_mode,
            // `Main.CaptureModeDisabled` (`CaptureInterface.cs:998`) — the
            // interface gates only the toggle edge on it.
            capture_mode_disabled: self.capture.capture_mode_disabled,
            map_fullscreen,
            mouse_item_empty: self.mouse_item.kind == 0,
            player_dead: self.player.as_ref().is_some_and(|p| p.dead),
            // `Main.player[Main.myPlayer].ghost` (`CaptureInterface.cs:998`).
            player_ghost: self.player.as_ref().is_some_and(|p| p.ghost),
            // A09-0340 — `Main.player[Main.myPlayer].gravDir == -1f`
            // (`CaptureInterface.cs:192, 200, 426`): the same live read the
            // draw sites pass to `CaptureInterface::draw`.
            gravity_reversed: self.player.as_ref().is_some_and(|p| p.grav_dir == -1.0),
            // `Main.graphics.IsFullScreen` (`CaptureInterface.cs:1079`) —
            // the live exclusive-fullscreen readback, not a literal false.
            is_fullscreen: self.exclusive_fullscreen(),
            map_enabled: self.settings.map_enabled,
            // `WiresUI.Settings.DrawWires` (`WiresUI.cs:27-45`) via the common
            // `wire_view` resolver (`render/wires.rs:72`).
            draw_wires: self.wires_visible(),
        };
        let info = CaptureWorldInfo {
            max_tiles_x: self.world.width,
            max_tiles_y: self.world.height,
            screen_width: sw as i32,
            screen_height: sh as i32,
            screen_position_x,
            screen_position_y,
            map_pos,
            map_scale,
        };
        let context = if map_fullscreen {
            SelectionContext::Map
        } else {
            SelectionContext::World
        };
        let effects = self.capture.update(context, &input, &info);
        // `CaptureInterface.Update` (`CaptureInterface.cs:992-1007`): the
        // `CameraLock` early return (`:992-995`) and the `!Active` early return
        // (`:1003-1006`) skip the write; every other Active update sets
        // `Main.blockMouse = true` (`:1007`), which `TriggersSet.CopyInto`
        // reads as `!Main.blockMouse` to withhold `controlUseItem`/`controlUseTile`
        // (`TriggersSet.cs:839`, `:865`). The release clears it (`TriggersSet.cs:844-847`,
        // the port's `loop.rs` / `player.rs` twin).
        if self.capture.interface.active && !self.capture.interface.camera_lock {
            self.block_mouse = true;
        }
        for cue in effects.cues {
            // W4-d79 — the capture-interface cues are the menu cases 10/12
            // (`CaptureInterface.cs:735`/:870), the single-voice pool.
            self.audio.play_menu(cue);
        }
        if let Some(action) = effects.toolbar {
            self.run_capture_toolbar(action, &info);
        }
    }

    /// `WiresUI.Settings.DrawWires` (`WiresUI.cs:27-45`): a held mech tool
    /// shows the wires, else the Mechanical Lens / Wire Kite
    /// (`InfoAccMechShowWires`) shows them while `builderAccStatus[8] == 0`;
    /// a no-traps world hides them until Skeletron falls. Resolved through
    /// the rendered overlay's `wire_view` (`frame/draw.rs:4091-4100`).
    fn wire_view(&self) -> Option<crate::render::wires::WireView> {
        let held = self
            .inventory
            .get(self.selected)
            .copied()
            .unwrap_or(crate::item::EMPTY_SLOT);
        let held_mech = crate::registry::get(held.kind).is_some_and(|d| d.mech);
        let Some(player) = self.player.as_ref() else {
            return None;
        };
        crate::render::wires::wire_view(
            held.kind,
            held.count,
            held_mech,
            player.info_acc_mech_show_wires,
            &player.builder_acc_status,
            self.world.seeds.contains(tr_core::seeds::SeedFlags::NO_TRAPS),
            self.world.downed_skeletron,
        )
    }

    /// `Main.graphics.IsFullScreen` (`CaptureInterface.cs:1079`): the live
    /// exclusive-fullscreen readback (`ui/ingame_options.rs:932`). Headless
    /// (no winit window) mirrors the persisted flag, as `sync_display` does
    /// (`ui/ingame_options.rs:982-984`).
    fn exclusive_fullscreen(&self) -> bool {
        let winit_fullscreen = self
            .window
            .as_ref()
            .map_or(self.settings.fullscreen, |w| w.fullscreen().is_some());
        crate::ui::ingame_options::live_exclusive_fullscreen(
            winit_fullscreen,
            self.settings.fullscreen,
        )
    }

    fn wires_visible(&self) -> bool {
        self.wire_view().is_some()
    }

    /// The state `Main.DrawWires` reads at DRAW time (`Main.cs:59851-59870`):
    /// `WiresUI.Settings.HideWires` (Actuation Rod 3620 in hand) and the
    /// Mechanical Lens `builderAccStatus` channel selectors — no visibility
    /// gate (that is `CaptureMech`, captured at `StartCamera`).
    fn live_wire_view(&self) -> crate::render::wires::WireView {
        let held = self
            .inventory
            .get(self.selected)
            .copied()
            .unwrap_or(crate::item::EMPTY_SLOT);
        let Some(player) = self.player.as_ref() else {
            return crate::render::wires::WireView {
                hide_wires: false,
                channels: [1; 5],
            };
        };
        crate::render::wires::live_wire_view(
            held.kind,
            held.count,
            player.info_acc_mech_show_wires,
            &player.builder_acc_status,
        )
    }

    /// The toolbar actions `UpdateButtons` reports
    /// (`CaptureInterface.cs:1075-1134`). The capture-start actions build
    /// the `CaptureSettings` and call `StartCamera`; the mode picks
    /// re-toggle the camera; the rest are the focus/map/folder/close arms.
    fn run_capture_toolbar(&mut self, action: ToolbarAction, info: &CaptureWorldInfo) {
        match action {
            ToolbarAction::QuickScreenshot => {
                // `QuickScreenshot` (`:1176-1184`) → `FullScreenArea`
                // (`:1155-1167`): `Camera.ScaledPosition/ScaledSize`
                // (`Graphics/Camera.cs:12-14`) — the truncated unscaled
                // top-left plus the banker-rounded zoom-frame translation of
                // the 1/128-snapped `RenderZoom` (`scene_scan.rs:402-415`).
                let (scaled_position, scaled_size) =
                    crate::world_sim::scene_scan::camera_scaled_rect(
                        self.camera,
                        Vec2::new(info.screen_width as f32, info.screen_height as f32),
                        self.zoom,
                    );
                let area = crate::capture::CaptureInterface::full_screen_area(
                    (scaled_position.x, scaled_position.y),
                    (scaled_size.x, scaled_size.y),
                );
                // `QuickScreenshot` has no shimmer reset (unlike `:1104-1107`).
                self.start_capture_with_area(area, false);
            }
            ToolbarAction::CaptureArea => {
                // The area capture (`:1079-1095`): the pinned selection; a
                // non-Ocean biome clears the live shimmer fade (`:1104-1107`).
                let area = self.capture.interface.get_area();
                self.start_capture_with_area(area, true);
            }
            ToolbarAction::SelectMode(mode) => {
                // `SoundEngine.PlaySound(12)` + the mode pick + ToggleCamera
                // (`:1096-1123`).
                self.audio.play_menu("Menu_Tick");
                self.capture.interface.selected_mode = mode;
                if let Some(cue) = self.capture.interface.toggle_camera(true) {
                    // W4-d79 — ToggleCamera's 10/11 edge (`:517`), the pool.
                    self.audio.play_menu(cue);
                }
            }
            ToolbarAction::ResetFocus => {
                self.audio.play_menu("Menu_Tick");
                self.capture.interface.reset_focus();
            }
            ToolbarAction::ToggleMapFullscreen => {
                // `SoundEngine.PlaySound(12)` + `Main.mapFullscreen =
                // !Main.mapFullscreen` (`:1113-1117`): a bare toggle — the
                // recentre/scale/pylon resets belong to the inventory-icon
                // open (`:41101-41104`), not this button.
                self.audio.play_menu("Menu_Tick");
                if let Some(m) = self.map.as_mut() {
                    m.open = !m.open;
                }
            }
            ToolbarAction::OpenFolder => {
                // `SoundEngine.PlaySound(12)` + `Utils.OpenFolder(SavePath/
                // Captures)` (`CaptureInterface.cs:1139-1143`). `Utils.OpenFolder`
                // creates the directory first and skips the shell open when that
                // fails (`Utils.cs:1169-1185`); `ui::resource_packs::open_folder`
                // is the shared `Process.Start` seam (`Utils.cs:1187-1206`).
                self.audio.play_menu("Menu_Tick");
                if let Some(captures) = tr_core::save::default_world_dir()
                    .and_then(|d| d.parent().map(|p| p.join(crate::capture::CAPTURE_DIRECTORY)))
                {
                    if std::fs::create_dir_all(&captures).is_ok() {
                        let _ = crate::ui::resource_packs::open_folder(&captures);
                    }
                }
            }
            ToolbarAction::Close => {
                // `ToggleCamera(false)` + `Main.blockMouse = true` +
                // `Main.mouseLeftRelease = false` (`:1129-1134`): the closing
                // frame consumes the press so it cannot click through.
                if let Some(cue) = self.capture.interface.toggle_camera(false) {
                    // W4-d79 — ToggleCamera's 10/11 edge (`:517`), the pool.
                    self.audio.play_menu(cue);
                }
                self.block_mouse = true;
                self.capture_left_release = false;
            }
        }
    }

    /// `StartCamera` (`CaptureInterface.cs:1589-1596`) over the resolved
    /// area: the settings pick the biome (`CaptureBiome.GetCaptureBiome`),
    /// the entity/background/mech flags read the interface settings, and
    /// the camera locks. The shutter cue (sound 40) plays. `reset_shimmer`
    /// carries the area-capture-only `Main.liquidAlpha[13] = 0f`
    /// (`:1104-1107`, absent from `QuickScreenshot` `:1176-1184`).
    fn start_capture_with_area(
        &mut self,
        area: crate::capture::CaptureRect,
        reset_shimmer: bool,
    ) {
        let settings = &self.capture.interface.settings;
        let bg_style = self.preferred_bg_style();
        let water_style = crate::biome::calculate_water_style(
            &self.world,
            &self.scene_metrics,
            self.bg_style,
        ) as i32;
        let player_center_x = self
            .player
            .as_ref()
            .map_or(self.camera.x, |p| p.x + crate::player::WIDTH * 0.5);
        // `Main.treeX` is World-owned since W4-g70 (the `.wld` reader loads
        // it); generated worlds keep the `WorldGen.Reset` maxTilesX values.
        let biome = crate::capture::CaptureBiome::get_capture_biome(
            settings.biome_choice_index,
            bg_style,
            water_style,
            player_center_x,
            self.world.tree_x,
        );
        let capture_settings = CaptureSettings {
            area,
            use_scaling: settings.pack_image,
            capture_entities: settings.include_entities,
            capture_background: !settings.transparent_background,
            // `WiresUI.Settings.DrawWires` (`:1103`/`:1185`).
            capture_mech: self.wires_visible(),
            biome,
            ..CaptureSettings::now()
        };
        // `CaptureInterface.cs:1104-1107` — a non-Ocean area capture resets
        // the live shimmer fade before the camera starts (the chunk render
        // uses its own local array); `QuickScreenshot` does not.
        if reset_shimmer && capture_settings.biome.water_style != 13 {
            self.liquid_alpha[13] = 0.0;
        }
        let (sw, sh) = self.screen_size();
        let (scaled_position, scaled_size) =
            crate::world_sim::scene_scan::camera_scaled_rect(
                self.camera,
                Vec2::new(sw, sh),
                self.zoom,
            );
        let full_screen = crate::capture::CaptureInterface::full_screen_area(
            (scaled_position.x, scaled_position.y),
            (scaled_size.x, scaled_size.y),
        );
        let cue = self.capture.interface.start_camera(capture_settings, full_screen);
        // W4-d79 — the shutter (`CaptureInterface.cs:1592`, `SoundID.Camera`
        // = 40, case 40 `LegacySoundPlayer.cs:1359-1368`): the single-voice
        // Stop/re-create pool, draw-free.
        self.audio.play_single_voice(cue, -1.0, -1.0);
    }

    /// `CaptureCamera.Capture`'s `catch (OutOfMemoryException)` tail
    /// (`CaptureCamera.cs:126-133`): the camera already cleared its queue and
    /// output (`CaptureCamera::fail_capture_out_of_memory`); the C#
    /// `FinishCapture()` also calls `CaptureInterface.EndCamera()` (`:394`)
    /// and disposes the scaled framebuffer (`:395-399`) — the persistent
    /// `_frameBuffer` stays alive (`Dispose` `:415-418` only) — and the
    /// localized `Error.CaptureOutOfMemory` line goes out at (255, 0, 0) (`:132`).
    fn finish_capture_out_of_memory(&mut self) {
        if self.capture.camera.take_out_of_memory() {
            self.capture.interface.end_camera();
            self.capture_scaled_buffer = None;
            self.capture_family = None;
            self.chat.new_text(
                crate::lang::text("Error.CaptureOutOfMemory"),
                [255, 0, 0],
            );
        }
    }

    /// `CaptureManager.Instance.DrawTick()` (`CaptureManager.cs:99-103`) at
    /// the `DoDraw` head (`Main.cs:63414`): the countdown advances and a
    /// started capture drains one chunk. The chunk renders through the family
    /// (`Main.DrawCapture`, `Main.cs:58278-58693`) and the finished image
    /// writes to `SavePath/Captures`; the S1-E-17 no-op stub remains only for
    /// the headless path where the gpu/renderer/family triple is absent. The
    /// `GlobalTimerPaused` pause/unpause (`CaptureCamera.cs:112`/`:390`)
    /// rides the existing `is_capturing` update gate (`frame.rs`).
    pub(crate) fn capture_draw_tick(&mut self) {
        // `CaptureCamera.DrawTick` returns immediately when `_activeSettings ==
        // null` (`CaptureCamera.cs:181-184`); the only other tick that can do
        // real capture work is the countdown's frame-4 `Capture()`
        // (`CaptureManager.cs:100-104`). Skip building the capture world /
        // entities / GPU context (and cloning every remote peer) while nothing
        // is capturing or starting (C0161/C0164).
        let camera_capturing = self.capture.camera.is_capturing();
        let capture_starting_now = !camera_capturing
            && self.capture.interface.camera_lock
            && self.capture.interface.camera_frame == 4.0;
        if !camera_capturing && !capture_starting_now {
            // Still advance the countdown (`CaptureManager.DrawTick` ->
            // `UpdateCameraCountdown`) through the stub drain.
            let mut renderer = PendingCaptureRenderer;
            let (_start, finished) = self.capture.draw_tick(&mut renderer);
            if finished {
                let _ = self.capture.camera.take_output_image();
            }
            self.finish_capture_out_of_memory();
            return;
        }
        // The GPU renderer needs the gpu/renderer/family triple; without it
        // (headless tests, the front end) the stub drains the queue.
        let ready = self.gpu.is_some() && self.renderer.is_some() && self.targets.is_some();
        if !ready {
            let mut renderer = PendingCaptureRenderer;
            let (_start, finished) = self.capture.draw_tick(&mut renderer);
            if finished {
                let _ = self.capture.camera.take_output_image();
            }
            self.finish_capture_out_of_memory();
            return;
        }
        // The capture's `NewDust` cull inputs are read from `&self` BEFORE
        // the disjoint field borrows below. A07-0004 / `Main.cs:1391`: the
        // orb-family `NewDust` rolls ride the same `main_rand` stream
        // (`self.rngs.global()`, the bare `Main.rand` stand-in), never a
        // `world.frame_rng` snapshot.
        // `Main.cs:58299-58307`: `DrawCapture` saves the live view rect (used
        // by the snow cull at `:58340-58349`) and then overrides
        // `screenPosition`/`screenWidth`/`screenHeight` with the CHUNK's rect
        // before drawing, so `Dust.NewDust`'s cull (`Dust.cs:103`) reads the
        // chunk, not the live camera (C0162). `CaptureCamera::draw_tick` pops
        // one chunk per call; locate it from the deterministic grid + progress
        // so `spawn_ctx`/`orb_ctx` below carry the chunk rect. The live preview
        // rect stays in `live_view_pos`/`live_view_size` for the snow cull.
        let (live_w, live_h) = self.screen_size();
        let live_screen_position_y = self.camera.y - live_h * 0.5;
        let live_screen_position_x = self.camera.x - live_w * 0.5;
        let live_view_pos = Vec2::new(live_screen_position_x, live_screen_position_y);
        let live_view_size = Vec2::new(live_w, live_h);
        let capture_area = self
            .capture
            .interface
            .camera_settings
            .as_ref()
            .map(|s| s.area);
        let rendered_chunk = match capture_area {
            Some(area) if camera_capturing || capture_starting_now => {
                let progress = if capture_starting_now {
                    0.0
                } else {
                    self.capture.camera.get_progress()
                };
                Some(capture_chunk_at_progress(area, progress))
            }
            _ => None,
        };
        // `Main.cs:58340-58349`: the C# snow cull reads the SAVED live view,
        // but `capture_render`'s call passes `cw.spawn_ctx` (now the chunk
        // rect). Run the real live-view cull here before the chunk renders;
        // when C# would NOT cull (capture area strictly inside the live view
        // +16 px) remember the active type-76 slots so the renderer's
        // chunk-rect call (which always culls for multi-chunk captures) does
        // not permanently kill them. Single-chunk captures equal the capture
        // area, so that call's gate skips and nothing needs restoring.
        let mut restore_snow: Vec<usize> = Vec::new();
        if let (Some(area), Some(chunk)) = (capture_area, rendered_chunk) {
            if capture_snow_cull_armed(area, live_view_pos, live_view_size) {
                crate::main_dust::capture_snow_cull(
                    (area.x, area.y, area.width, area.height),
                    live_view_pos,
                    live_view_size,
                    &mut self.dust,
                );
            } else if chunk != area {
                restore_snow.extend(
                    self.dust
                        .slots()
                        .iter()
                        .enumerate()
                        .filter(|(_, d)| d.active && d.dust_type == 76)
                        .map(|(i, _)| i),
                );
            }
        }
        let capture_spawn_ctx = match rendered_chunk {
            Some(area) => capture_chunk_spawn_ctx(self, area),
            None => self.spawn_ctx(),
        };
        // `Main.DrawWires`' live state (`Main.cs:59851-59870`): HideWires +
        // the lens channel selectors, resolved from the live player before the
        // disjoint field borrows below.
        let live_wire_view = self.live_wire_view();
        // Disjoint field borrows: the renderer owns gpu/renderer/family +
        // the world state; the capture manager pumps the queue separately.
        let gpu = self.gpu.as_ref().unwrap();
        let renderer = self.renderer.as_mut().unwrap();
        let family = self.targets.as_mut().unwrap();
        // `CaptureCamera.cs:225`/`:234` — the `Filters.Scene` capture chain
        // reads the App's post pipeline, noise image and live `FilterDriver`.
        let post = self.post.as_mut();
        let noise_tex = self.noise_tex.as_ref();
        let noir_noise_tex = self.noir_noise_tex.as_ref();
        let dst_noise_tex = self.dst_noise_tex.as_ref();
        let filter_driver = &self.filter_driver;
        let compositor = self
            .target_compositor
            .get_or_insert_with(|| tr_render::TargetCompositor::new(&gpu.device));
        let params = self
            .capture_light_params
            .unwrap_or_default();
        let mut style = tr_core::lighting::LightStyle::for_mode(self.light_mode);
        // `Lighting.UpdateGlobalBrightness` (`Lighting.cs:109-116`): the live
        // local player's Darkness `blind` flag drops GlobalBrightness 1.2 ->
        // 1.0, like the live frame (`frame/draw.rs:2389-2397`). The capture
        // keeps `for_mode`'s White mean collapse, so only `brightness` moves.
        if self.player.as_ref().is_some_and(|p| p.blind) {
            style.brightness = 1.0;
        }
        // `DrawCapture` does not reset the surface style-change flashes
        // (`WorldGen.BackgroundsCache.GetFlashPower`): the chunk draws read the
        // live powers, exactly like the frame path's `draw_sky` call.
        let flash_power: [f32; 13] =
            std::array::from_fn(|n| self.bg_flash.get_flash_power(n));
        // `Main.caveParallax` (`Main.cs:1212`, the Parallax slider): the live
        // value `DrawBackground` reads inside `DrawCapture` (never reset).
        let capture_cave_parallax = crate::render::bg::cave_parallax(self.settings.parallax_scroll);
        let cw = crate::app::capture_render::CaptureWorld {
            world: &self.world,
            lookups: &mut self.lookups,
            atlas: self.atlas.as_ref(),
            sky: &self.sky,
            light: &mut self.light,
            scratch: &mut self.scratch,
            params: &params,
            ess_scale: self.ess_scale,
            style: &mut style,
            entity_lights: &self.entity_lights,
            anim_time: self.anim_time,
            time_for_visuals: self.time_for_visuals,
            // `Main.GameZoomTarget` — the live zoom clamp (`mod.rs:3019-3026`),
            // NOT the capture camera's zoom 1.
            game_zoom: self.zoom.clamp(1.0, 2.0),
            waterfall: &mut self.waterfall,
            wind: &self.wind,
            grass_wind_counter: self.grass_wind_counter,
            tree_wind_counter: self.tree_wind_counter,
            sunflower_wind_counter: self.sunflower_wind_counter,
            vine_wind_counter: self.vine_wind_counter,
            wiring: &self.wiring,
            party_is_up: crate::world_events::party_is_up(&self.world_events),
            tile_anim: &self.tile_anim,
            temporary_animations: &self.temporary_animations,
            player_assets: &self.player_assets,
            npc_assets: &self.npc_assets,
            // `Main.SceneMetrics.PerspectivePlayer` (`Main.LocalPlayer`): the
            // live player's tile-visual flags (`TileDrawing.cs:475`).
            perspective_player: self.player.as_ref(),
            // W4-g68: the leaf spawns land in the live gore pool, exactly
            // like the fused frame path.
            gore: &mut self.gore,
            main_rand: self.rngs.global(),
            // `TileDrawing._isActiveAndNotPaused = !WorldUpdateStepper.
            // DrawnThisUpdate` (`TileDrawing.cs:474`, `FocusHelper.cs:27`),
            // NOT `!gamePaused` (the fused frame path's expression,
            // `frame/draw.rs:7445`).
            emit_effects: !self.stepper.drawn_this_update && !crate::env::no_wind(),
            // `FocusHelper.AllowMiscDustEffects = !DrawnThisUpdate`
            // (`FocusHelper.cs:39`).
            allow_misc_dust: !self.stepper.drawn_this_update,
            // `Main.DrawWires`' live HideWires / channel selectors.
            wire_view: live_wire_view,
            // The C# DrawCapture reads the live `LiquidRenderer` frame
            // statics; the port's clock stores the two mod-16 states.
            liquid_frames: (
                self.liquid_clock.frame_state as i32,
                self.liquid_clock.waterfall_frame_state as i32,
            ),
            // The live player's `lavaOpacity` (`LiquidRenderer.cs:651-653`).
            lava_opacity: self
                .player
                .as_ref()
                .map(|p| p.frame_state.lava_opacity)
                .unwrap_or(1.0),
            rain_cloud_alpha: self.rain.visual_alpha(),
            mushroom_influence: self.mushroom_light_influence,
            flash_power,
            background_enabled: self.settings.background,
            shimmer_alpha: self.scene_state.shimmer_alpha,
            // The live `SceneState` (the tile pass's `DrawBlack` shimmer skip).
            scene_state: &self.scene_state,
            critter_cage: &mut self.critter_cage,
            chests: &self.world_chests,
            cage_anim: &mut self.cages,
            liquid_rand: &mut self.liquid_rand,
            dust: &mut self.dust,
            spawn_ctx: &capture_spawn_ctx,
            martian_light: self.martian_light,
            orb_ctx: &capture_spawn_ctx,
            game_paused: self.game_paused,
            latest_filter_strength: self.filter_driver.latest_filter_strength,
            filter_driver: Some(filter_driver),
            tile_draw_rand: &mut self.tile_draw_rand,
            // `Main.netMode` / `Main.myPlayer` — the 209 glow portal colour
            // (`PortalHelper.cs:383-391`).
            net_mode: crate::bug_net::role_net_mode(&self.net),
            my_player: self.local_id as i32,
            cloud_field: &self.cloud_field,
            // `Main.cloudBGAlpha` + the active `SkyManager` skies
            // (`DrawSurfaceBG` storm banks / slime / sandstorm / ambience):
            // `DrawCapture` never resets them.
            cloud_bg: self.rain.cloud_bg(),
            slime_sky: &self.slime_sky,
            sandstorm_sky: &self.sandstorm_sky,
            sandstorm_severity: self.sandstorm.severity,
            // `SkyManager`'s active skies: `_activeSkies` only (`SkyManager.cs:62-
            // 68`), so an AmbientSky deactivated by a MoonLord/Monolith sky
            // conflict (or an emptied entity list) draws nothing here — the
            // same `draw_entities()` the live frame feeds (`draw.rs:4529`).
            ambience: self.ambience.draw_entities(),
            event_skies: &self.event_skies,
            forest_hills: &self.forest_hills,
            lantern_sky: &self.lantern_sky,
            counter: self.game_update_count,
            mouse_text_color: self.mouse_text_color,
            max_dust_to_draw: self.gfx_quality.max_dust_to_draw,
            // W4-g72 closeout delta 64d §2: the live scene metrics + the
            // App's cavern-style latch (the C# DrawCapture reads the live
            // statics).
            metrics: &self.scene_metrics,
            graveyard_visual_intensity: self.scene_state.graveyard_visual_intensity,
            eclipse_light: &mut self.eclipse_light,
            atmo: &mut self.atmo,
            rain_flash: self.rain.flash(),
            // `Main.screenPosition.Y` at `Main.cs:58299` (computed above,
            // before the disjoint field borrows).
            live_screen_position_y,
            live_screen_position_x,
            stars: &mut self.stars.stars,
            allow_sky_movement: self.window_focused && !self.game_paused,
            bg_style: self.bg_style,
            ug_back: &mut self.ug_back,
            cave_parallax: capture_cave_parallax,
            hell_black_box_bottom: &mut self.hell_black_box_bottom,
            // `Main.mapEnabled` (`Main.cs:896`, restored at `:58338`):
            // the capture's unrevealed-tile black overlay (`:58648-58662`).
            map_enabled: self.settings.map_enabled,
            // `Map._tiles` (`Map.IsRevealed` = `_tiles[x, y].Light > 0`).
            map_tiles: self.map.as_ref().map(|m| m.tiles.as_slice()),
            // Live `Main.ForegroundSunlightEffects`: the latent
            // `HorizonHelper.SunVisibilityEnabled` cache the capture's lens
            // flare reads (never refreshed inside `DrawCapture`).
            foreground_sunlight: self.settings.foreground_sunlight,
            // Live `Main.mapFullscreen` (`ShouldDrawSurfaceBackground`).
            map_fullscreen: self.settings.map_enabled
                && self.map.as_ref().is_some_and(|m| m.open),
        };
        // The `captureEntities` arms' inputs (`Main.cs:56876-57017`): the
        // live entity state at the chunk render. The held item mirrors the
        // frame path's gate (`PlayerDrawLayers.cs:3084-3086`).
        let held = match self.player.as_ref() {
            Some(_)
                if self.swing > 0.0
                    || self.inventory.get(self.selected).is_some_and(|s| {
                        s.kind != 0 && crate::item::hold_style(s.kind) != 0
                    }) =>
            {
                self.inventory
                    .get(self.selected)
                    .filter(|slot| slot.kind != 0)
                    .map(|slot| {
                        (
                            slot.kind,
                            self.swing / self.swing_max.max(f32::EPSILON),
                            slot.prefix,
                        )
                    })
            }
            _ => None,
        };
        let armor = [
            self.equip.armor.first().map_or(0, |s| if s.count > 0 { s.kind } else { 0 }),
            self.equip.armor.get(1).map_or(0, |s| if s.count > 0 { s.kind } else { 0 }),
            self.equip.armor.get(2).map_or(0, |s| if s.count > 0 { s.kind } else { 0 }),
        ];
        // The WoF tongue chains cover every tongued player slot
        // (`Main.cs:39417-39423`), so the capture's `DrawWoF` reads the
        // remote-player snapshots too.
        let remote_peers: Vec<crate::net::PlayerNet> =
            self.remote_players.values().cloned().collect();
        let entities = crate::app::capture_entities::CaptureEntities {
            player: self.player.as_ref(),
            remote: &remote_peers,
            held,
            armor,
            npcs: &self.npcs,
            items: &self.items,
            projectiles: &self.projectiles,
            rain: &mut self.rain,
            scene_state: &self.scene_state,
        };
        let mut gpu_renderer = crate::app::capture_render::GpuCaptureRenderer {
            gpu,
            renderer,
            family,
            compositor,
            cw,
            entities: Some(entities),
            // `CaptureCamera.cs:97`/`:155`/`:395-399`/`:415-418`: the 2048²
            // `_frameBuffer` lives for the CaptureCamera lifetime (App-owned,
            // kept alive across captures); the scaled buffer is per capture
            // and cleared on `finish`.
            frame_buffer: &mut self.capture_frame_buffer,
            scaled_buffer: &mut self.capture_scaled_buffer,
            capture_family: &mut self.capture_family,
            post,
            noise_tex,
            noir_noise_tex,
            dst_noise_tex,
            filter_driver: Some(filter_driver),
        };
        // The finished-image save (`FinishCapture`, `CaptureCamera.cs:370-
        // 398`): C# runs FinishCapture inside the last chunk's DrawTick; the
        // camera parks the completed output for `take_output_image` here and
        // drops `_activeSettings`, so the save + teardown land on this tick.
        let pending_name = self.capture.camera.active_settings_name();
        let (start, finished) = self.capture.draw_tick(&mut gpu_renderer);
        drop(gpu_renderer);
        if !restore_snow.is_empty() {
            for i in restore_snow {
                if let Some(d) = self.dust.slots_mut().get_mut(i) {
                    d.active = true;
                }
            }
        }
        if finished {
            // c0010: `FinishCapture` reads `_activeSettings.OutputName` when
            // the last chunk drains (`CaptureCamera.cs:378`). A single-chunk
            // capture starts at countdown frame 4 and finishes in this same
            // tick, so `pending_name` was `None` — fall back to the settings
            // `draw_tick` just started.
            let pending_name = finished_output_name(pending_name, start.as_ref());
            // `CaptureCamera.FinishCapture` (`:395-399`): only the per-capture
            // `_scaledFrameBuffer` dies with the capture; the 2048²
            // `_frameBuffer` (`:97`) lives for the CaptureCamera lifetime and is
            // disposed only in `CaptureCamera.Dispose` (`:415-418`), so the next
            // capture reuses it.
            self.capture_scaled_buffer = None;
            self.capture_family = None;
            if let Some((data, w, h)) = self.capture.camera.take_output_image() {
                if !data.is_empty() && w > 0 && h > 0 {
                    // `FinishCapture`'s save + retry loop (`CaptureCamera.cs:377-389`):
                    // up to 6 retries 5 ms apart, logging `Error.CaptureError`
                    // each time and `Error.UnableToCapture` on final failure.
                    let mut attempts = 0;
                    while !crate::app::capture_render::save_capture_png(
                        &data,
                        w,
                        h,
                        &pending_name,
                    ) {
                        std::thread::sleep(std::time::Duration::from_millis(5));
                        attempts += 1;
                        eprintln!("{}", crate::lang::text("Error.CaptureError"));
                        if attempts > 5 {
                            eprintln!("{}", crate::lang::text("Error.UnableToCapture"));
                            break;
                        }
                    }
                }
            }
        }
        self.finish_capture_out_of_memory();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use crate::app::flow::FrontScreen;

    /// c4554/c4555 — `ModeChangeSettings.DrawWaterChoices`
    /// (`CaptureInterface.cs:734-783`): the 2x7 water-style grid (cells 20x20
    /// at `start = rect.TopLeft() + (rect.Width / 2 - 84, 90)`,
    /// `x = start.X + 24*j + 12*i`, `y = start.Y + 24*i`, skip `i == 1 && j == 6`,
    /// index `j + i*7`) sets `Settings.BiomeChoiceIndex` on left click
    /// (`:752-756`).
    #[test]
    fn c4554_clicking_a_water_choice_cell_sets_the_biome_choice() {
        let mut app = flow_app(None, vec![], vec![]);
        app.front = None;
        app.menu = None;
        let screen = Vec2::new(1280.0, 720.0);
        app.capture.interface.active = true;
        app.capture.interface.selected_mode = 2;
        // Panel rect (115, 80, 224, 170): start = (115 + 112 - 84, 80 + 90)
        // = (143, 170). Cell i = 0, j = 2 (index 2 = Corruption):
        // (143 + 48, 170, 20, 20).
        app.mouse_pos = Vec2::new(191.0 + 10.0, 170.0 + 10.0);
        app.mouse_down = true;
        app.capture_left_release = true;
        app.update_capture(screen);
        assert_eq!(app.capture.interface.settings.biome_choice_index, 2);
        assert_eq!(
            crate::capture::CaptureBiome::get_capture_biome(2, 0, 0, 0.0, [0; 3]),
            crate::capture::CaptureBiome::CORRUPTION
        );
        // Row i = 1, j = 6 is skipped (index 13): (143 + 144 + 12, 170 + 24)
        // = (299, 194).
        app.capture.interface.settings.biome_choice_index = -1;
        app.mouse_pos = Vec2::new(299.0 + 10.0, 194.0 + 10.0);
        app.update_capture(screen);
        assert_eq!(
            app.capture.interface.settings.biome_choice_index, -1,
            "the i == 1 && j == 6 cell is skipped"
        );
        // A plain hover (no press edge) does not change the choice.
        app.mouse_down = false;
        app.capture_left_release = false;
        app.mouse_pos = Vec2::new(191.0 + 10.0, 170.0 + 10.0);
        app.update_capture(screen);
        assert_eq!(app.capture.interface.settings.biome_choice_index, -1);
    }

    /// c4561/c4562 — the `_outputData` allocations are fallible
    /// (`CaptureCamera.cs:126-133`, `catch (OutOfMemoryException)`): an
    /// impossible size returns `None` instead of aborting, and the OOM latch
    /// starts clear.
    #[test]
    fn c4561_capture_output_allocation_is_fallible_and_latched() {
        assert!(crate::capture::alloc_zeroed(usize::MAX).is_none());
        let mut camera = crate::capture::CaptureCamera::default();
        assert!(!camera.take_out_of_memory());
    }

    /// The capture toggle key (`ToggleCameraMode`, default F4) activates the
    /// interface through the per-frame update; a second held frame does not
    /// re-toggle (the `KeyToggleActiveHeld` latch, `CaptureInterface.cs:998-1002`).
    #[test]
    fn s1_e_17_the_capture_toggle_key_activates_the_interface() {
        let mut app = flow_app(None, vec![], vec![]);
        app.front = None;
        app.menu = None;
        let screen = Vec2::new(1280.0, 720.0);
        // No key: inactive.
        app.update_capture(screen);
        assert!(!app.capture.interface.active);
        // Default `ToggleCameraMode` (F4) held: the press edge activates.
        app.keys.insert(winit::keyboard::KeyCode::F4);
        app.update_capture(screen);
        assert!(app.capture.interface.active);
        assert!(app.capture.interface.just_activated);
        // Still held: no re-toggle.
        app.update_capture(screen);
        assert!(app.capture.interface.active);
        // Release + re-press: deactivates.
        app.keys.remove(&winit::keyboard::KeyCode::F4);
        app.update_capture(screen);
        app.keys.insert(winit::keyboard::KeyCode::F4);
        app.update_capture(screen);
        assert!(!app.capture.interface.active);
        // c0254: the trigger is the profile's `ToggleCameraMode` row — rebind
        // it and the old key goes dead while the new key fires.
        app.ingame_options
            .controls
            .registry
            .current_mut()
            .input_modes[0]
            .insert("ToggleCameraMode".into(), vec!["PageUp".into()]);
        app.keys.clear();
        app.update_capture(screen);
        app.keys.insert(winit::keyboard::KeyCode::F4);
        app.update_capture(screen);
        assert!(!app.capture.interface.active, "F4 is free after the rebind");
        app.keys.clear();
        app.keys.insert(winit::keyboard::KeyCode::PageUp);
        app.update_capture(screen);
        assert!(app.capture.interface.active, "profile ToggleCameraMode moved");
    }

    /// a13-023 — `CaptureInterface.Update` sets `Main.blockMouse = true`
    /// (`CaptureInterface.cs:1007`) once the overlay is Active; the `CameraLock`
    /// (`:992-995`) and `!Active` (`:1003-1006`) early returns skip it.
    #[test]
    fn a13_023_the_capture_overlay_blocks_the_mouse_while_active() {
        let mut app = flow_app(None, vec![], vec![]);
        app.front = None;
        app.menu = None;
        let screen = Vec2::new(1280.0, 720.0);
        // Inactive: Update returns before `Main.blockMouse = true`.
        app.update_capture(screen);
        assert!(!app.capture.interface.active);
        assert!(!app.block_mouse);
        // `ToggleCameraMode` default F4 activates the overlay; the same Update reaches `:1007`.
        app.keys.insert(winit::keyboard::KeyCode::F4);
        app.update_capture(screen);
        assert!(app.capture.interface.active);
        assert!(app.block_mouse, "CaptureInterface.cs:1007");
        app.keys.remove(&winit::keyboard::KeyCode::F4);
        // The CameraLock early return (`:992-995`) skips the blockMouse write.
        app.block_mouse = false;
        app.capture.interface.camera_lock = true;
        app.update_capture(screen);
        assert!(!app.block_mouse, "CameraLock returns before :1007");
        // Unlocked while still Active: the next update re-arms the block.
        app.capture.interface.camera_lock = false;
        app.update_capture(screen);
        assert!(app.block_mouse, "active overlay re-arms the block");
    }

    /// The `IsCapturing` draw-side scene-metrics gate (`Main.cs:62518-62521`):
    /// a started capture parks the metrics scan (the update-side freeze is the
    /// DoUpdate gate, `Main.cs:16886-16890`, in frame.rs). The camera's active
    /// flag is the gate's input; this test pins the draw-tick drain + clear.
    #[test]
    fn s1_e_17_a_started_capture_gates_the_scene_metrics() {
        let mut app = flow_app(None, vec![], vec![]);
        assert!(!app.capture.is_capturing());
        // Start a capture directly through the camera (the queue machine).
        let settings = CaptureSettings {
            area: crate::capture::CaptureRect::new(0, 0, 10, 10),
            ..CaptureSettings::default()
        };
        app.capture.capture(settings).unwrap();
        assert!(app.capture.is_capturing());
        // The draw-tick drains the queue (the stub renders nothing) and
        // finishes; the gate clears.
        app.capture_draw_tick();
        assert!(!app.capture.is_capturing());
    }

    /// C0162 — `Main.cs:58299-58307`: during `DrawCapture` the dust cull rect is
    /// the CHUNK (`area.X*16, area.Y*16, area.Width<<4, area.Height<<4`), not the
    /// live viewport. `capture_chunk_at_progress` replays the camera's 126/128
    /// chunk grid from `get_progress()` so the driver can build that per-chunk
    /// SpawnCtx before `draw_tick` pops the chunk.
    #[test]
    fn a5_c0162_capture_chunk_matches_camera_queue_and_spawn_ctx() {
        struct Rec {
            last: Option<crate::capture::CaptureRect>,
        }
        impl crate::capture::CaptureRenderer for Rec {
            fn render_chunk(
                &mut self,
                chunk: &crate::capture::CaptureChunk,
                _settings: &CaptureSettings,
                _scaled_framebuffer_size: i32,
            ) -> Option<Vec<u8>> {
                self.last = Some(chunk.area);
                None
            }
        }
        let area = crate::capture::CaptureRect::new(3, 5, 300, 260);
        let mut cam = crate::capture::CaptureCamera::default();
        let settings = CaptureSettings {
            area,
            use_scaling: false,
            ..CaptureSettings::default()
        };
        cam.capture(settings).unwrap();
        let mut seen = 0;
        while cam.is_capturing() {
            let progress = cam.get_progress();
            let planned = capture_chunk_at_progress(area, progress);
            let mut rec = Rec { last: None };
            let finished = cam.draw_tick(&mut rec);
            assert_eq!(rec.last, Some(planned), "chunk at progress {progress}");
            seen += 1;
            if finished {
                break;
            }
        }
        assert_eq!(seen, 9, "300x260 at 126 stride / 128 cap = 3x3 chunks");

        // The ctx carries the CHUNK rect in world px, not the live viewport.
        let app = flow_app(None, vec![], vec![]);
        let chunk = crate::capture::CaptureRect::new(10, 20, 128, 126);
        let ctx = capture_chunk_spawn_ctx(&app, chunk);
        assert_eq!(ctx.screen_position, Vec2::new(160.0, 320.0));
        assert_eq!(ctx.screen_size, Vec2::new(128.0 * 16.0, 126.0 * 16.0));
        assert_eq!(ctx.max_dust_to_draw, app.gfx_quality.max_dust_to_draw);
        assert!(!ctx.generating);

        // The snow-cull gate keeps the SAVED live view rect (`:58340-58349`):
        // armed when the capture area is not strictly inside live view + 16 px.
        let live_pos = Vec2::new(0.0, 0.0);
        let live_size = Vec2::new(1280.0, 720.0);
        let inside = crate::capture::CaptureRect::new(1, 1, 10, 10);
        assert!(!capture_snow_cull_armed(inside, live_pos, live_size));
        let outside = crate::capture::CaptureRect::new(100, 100, 10, 10);
        assert!(capture_snow_cull_armed(outside, live_pos, live_size));

        // Structural: the GPU capture world feeds the per-chunk ctx into both
        // spawn_ctx/orb_ctx and keeps the live view for the snow cull.
        let src = include_str!("capture_driver.rs").replace("\r\n", "\n");
        let code = &src[..src.find("#[cfg(test)]").unwrap()];
        assert!(code.contains("capture_chunk_spawn_ctx(self, area)"));
        assert!(code.contains("spawn_ctx: &capture_spawn_ctx,"));
        assert!(code.contains("orb_ctx: &capture_spawn_ctx,"));
        assert!(code.contains("capture_snow_cull_armed(area, live_view_pos, live_view_size)"));
        assert!(code.contains("crate::main_dust::capture_snow_cull("));
    }

    /// C0163 — `SkyManager.cs:62-68` draws only `_activeSkies`; the capture
    /// threads `Ambience::draw_entities()` (empty while inactive) like the live
    /// frame (`draw.rs:4529`), not the raw `entities` list.
    #[test]
    fn a5_c0163_capture_ambience_respects_sky_active() {
        let app = flow_app(None, vec![], vec![]);
        assert!(
            app.ambience.draw_entities().is_empty(),
            "inactive AmbientSky contributes no entities"
        );
        let src = include_str!("capture_driver.rs").replace("\r\n", "\n");
        let code = &src[..src.find("#[cfg(test)]").unwrap()];
        assert!(code.contains("ambience: self.ambience.draw_entities(),"));
        assert!(!code.contains("ambience: &self.ambience.entities,"));
    }

    /// The toolbar's area-capture action builds the settings and locks the
    /// camera (`StartCamera`, `CaptureInterface.cs:1589-1596`).
    #[test]
    fn s1_e_17_the_area_capture_locks_the_camera() {
        let mut app = flow_app(None, vec![], vec![]);
        app.capture.interface.active = true;
        app.capture.interface.edge_a_pinned = true;
        app.capture.interface.edge_b_pinned = true;
        app.capture.interface.edge_a = (100, 200);
        app.capture.interface.edge_b = (150, 250);
        let info = CaptureWorldInfo {
            max_tiles_x: app.world.width,
            max_tiles_y: app.world.height,
            screen_width: 1280,
            screen_height: 720,
            screen_position_x: 0.0,
            screen_position_y: 0.0,
            ..CaptureWorldInfo::default()
        };
        app.run_capture_toolbar(ToolbarAction::CaptureArea, &info);
        assert!(app.capture.interface.camera_lock);
        let parked = app.capture.interface.camera_settings.as_ref().unwrap();
        assert_eq!(parked.area, crate::capture::CaptureRect::new(100, 200, 51, 51));
    }

    /// a13-cap-01-6 (in-file half) — `QuickScreenshot` calls `FullScreenArea`
    /// (`CaptureInterface.cs:1176-1184` → `:1155-1167`), which reads
    /// `Camera.ScaledPosition/ScaledSize`. The `CaptureWorldInfo` box is the
    /// UNSCALED `Main.screenPosition`, so the toolbar must rebuild the scaled
    /// top-left (`camera - screen/(2*zoom)`, `Camera.cs:12-14`). At zoom 2 the
    /// pinned area is the half-size box, not the unscaled one.
    #[test]
    fn s1_e_17_the_quick_screenshot_rebuilds_the_scaled_area() {
        let mut app = flow_app(None, vec![], vec![]);
        app.capture.interface.active = true;
        app.zoom = 2.0;
        app.camera = Vec2::new(1600.0, 900.0);
        let info = CaptureWorldInfo {
            max_tiles_x: app.world.width,
            max_tiles_y: app.world.height,
            screen_width: 1280,
            screen_height: 720,
            // The UNSCALED `Main.screenPosition` (`capture_driver.rs:78-79`).
            screen_position_x: 1600.0 - 1280.0 * 0.5,
            screen_position_y: 900.0 - 720.0 * 0.5,
            ..CaptureWorldInfo::default()
        };
        app.run_capture_toolbar(ToolbarAction::QuickScreenshot, &info);
        let parked = app.capture.interface.camera_settings.as_ref().unwrap();
        let scaled = crate::capture::CaptureInterface::full_screen_area(
            (1600.0 - 1280.0 * 0.5 / 2.0, 900.0 - 720.0 * 0.5 / 2.0),
            (1280.0 / 2.0, 720.0 / 2.0),
        );
        assert_eq!(
            parked.area, scaled,
            "ScaledPosition/ScaledSize rebuilt at zoom 2"
        );
        let unscaled = crate::capture::CaptureInterface::full_screen_area(
            (info.screen_position_x, info.screen_position_y),
            (1280.0, 720.0),
        );
        assert_ne!(parked.area, unscaled, "the unscaled box must not leak in");
    }

    /// c0261-c0263 — `FullScreenArea` (`CaptureInterface.cs:1155-1174`) reads
    /// `Camera.ScaledPosition/ScaledSize` from the full
    /// `ForcedMinimumZoom * Clamp(GameZoomTarget,1,2)` render zoom, snapped
    /// to 1/128, and the banker-rounded zoom-frame translation
    /// (`SpriteViewMatrix.cs:149-154`, `Main.cs:63704`). A 2560x1440
    /// backbuffer has ForcedMinimumZoom 1.3333 (1920x1200 design view), so the
    /// bare-zoom box (160x90 tiles) is wrong: the C# rect is (101, 57, 118, 66).
    #[test]
    fn c0261_quick_screenshot_uses_the_render_zoom_and_translation() {
        let mut app = flow_app(None, vec![], vec![]);
        app.capture.interface.active = true;
        app.zoom = 1.0;
        app.camera = Vec2::new(2560.0, 1440.0);
        let info = CaptureWorldInfo {
            max_tiles_x: app.world.width,
            max_tiles_y: app.world.height,
            screen_width: 2560,
            screen_height: 1440,
            screen_position_x: 1280.0,
            screen_position_y: 720.0,
            ..CaptureWorldInfo::default()
        };
        app.run_capture_toolbar(ToolbarAction::QuickScreenshot, &info);
        let parked = app.capture.interface.camera_settings.as_ref().unwrap();
        assert_eq!(
            parked.area,
            crate::capture::CaptureRect::new(101, 57, 118, 66),
            "ScaledPosition = (1602, 901), ScaledSize = (1916, 1078)"
        );
        assert_ne!(
            parked.area,
            crate::capture::CaptureRect::new(80, 45, 160, 90),
            "the bare-zoom box must not leak in"
        );
    }

    /// c0256-c0259 — `CaptureInput.is_fullscreen` carries
    /// `Main.graphics.IsFullScreen` (`CaptureInterface.cs:1079`), the live
    /// exclusive-fullscreen readback, not a hardcoded false.
    #[test]
    fn c0256_capture_fullscreen_follows_the_exclusive_state() {
        let mut app = flow_app(None, vec![], vec![]);
        assert!(!app.exclusive_fullscreen());
        app.settings.fullscreen = true;
        assert!(
            app.exclusive_fullscreen(),
            "headless mirrors the persisted Fullscreen flag (sync_display)"
        );
        app.settings.fullscreen = false;
        assert!(!app.exclusive_fullscreen());
    }

    /// a13-027 - the `ToggleCameraMode` toggle (default F4) is gated on
    /// `!Main.player[Main.myPlayer].ghost` (`CaptureInterface.cs:998`);
    /// `Player.ghost` is ported (`Player.cs:1350`).
    #[test]
    fn a13_027_a_ghost_player_cannot_toggle_the_capture_overlay() {
        let mut app = flow_app(None, vec![], vec![]);
        app.front = None;
        app.menu = None;
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.player.as_mut().unwrap().ghost = true;
        let screen = Vec2::new(1280.0, 720.0);
        app.keys.insert(winit::keyboard::KeyCode::F4);
        app.update_capture(screen);
        assert!(
            !app.capture.interface.active,
            "CaptureInterface.cs:998 ignores the toggle while ghost"
        );
        // Ghost cleared + release/re-press edge: the toggle works again.
        app.player.as_mut().unwrap().ghost = false;
        app.keys.remove(&winit::keyboard::KeyCode::F4);
        app.update_capture(screen);
        app.keys.insert(winit::keyboard::KeyCode::F4);
        app.update_capture(screen);
        assert!(app.capture.interface.active);
    }

    /// a13-026 / a13-028 — the Close button's `Main.blockMouse = true` and
    /// `Main.mouseLeftRelease = false` (`CaptureInterface.cs:1132-1133`):
    /// the closing frame consumes the press. The map button is the bare
    /// `Main.mapFullscreen = !Main.mapFullscreen` (`:1116`), NOT the
    /// inventory-icon open's `set_open` (scale `2.5`, pylon clear,
    /// recentre — `Main.cs:41101-41104`).
    #[test]
    fn a13_026_close_consumes_the_press_and_a13_028_map_toggle_keeps_map_state() {
        let mut app = flow_app(None, vec![], vec![]);
        app.front = None;
        app.menu = None;
        let screen = Vec2::new(1280.0, 720.0);
        // Button 8 (`24 + 46*8, 24`, `CaptureInterface.cs:1079`): press.
        app.mouse_pos = Vec2::new(24.0 + 46.0 * 8.0 + 10.0, 30.0);
        app.mouse_down = true;
        app.capture_left_release = true;
        app.capture.interface.active = true;
        app.update_capture(screen);
        assert!(!app.capture.interface.active, "Close toggles the camera off");
        assert!(app.block_mouse, "CaptureInterface.cs:1132 Main.blockMouse = true");
        assert!(
            !app.capture_left_release,
            "CaptureInterface.cs:1133 Main.mouseLeftRelease = false"
        );

        // Button 5: toggle the fullscreen map without resetting its state.
        let mut map = crate::map::WorldMap::new(&app.world);
        map.open = false;
        map.scale = 4.0;
        map.pos = [12.0, 34.0];
        map.pylon_tile = (5, 6);
        app.map = Some(map);
        let info = CaptureWorldInfo {
            max_tiles_x: app.world.width,
            max_tiles_y: app.world.height,
            screen_width: 1280,
            screen_height: 720,
            screen_position_x: 0.0,
            screen_position_y: 0.0,
            ..CaptureWorldInfo::default()
        };
        app.run_capture_toolbar(ToolbarAction::ToggleMapFullscreen, &info);
        let m = app.map.as_ref().unwrap();
        assert!(m.open, "CaptureInterface.cs:1116 toggles mapFullscreen on");
        assert_eq!(m.scale, 4.0, "no mapFullscreenScale reset (:1116)");
        assert_eq!(m.pos, [12.0, 34.0]);
        assert_eq!(m.pylon_tile, (5, 6), "no MapPylonTile clear (:1116)");
        app.run_capture_toolbar(ToolbarAction::ToggleMapFullscreen, &info);
        let m = app.map.as_ref().unwrap();
        assert!(!m.open, "second press toggles mapFullscreen off");
        assert_eq!(m.scale, 4.0);
    }

    /// a13-024 — `CaptureMech = WiresUI.Settings.DrawWires`
    /// (`CaptureInterface.cs:1103`/`:1185`) and the `draw_wires` input:
    /// a held mech tool, else `InfoAccMechShowWires && builderAccStatus[8] == 0`
    /// (`WiresUI.cs:27-45`), and the no-traps seed until Skeletron falls.
    #[test]
    fn a13_024_capture_mech_and_wire_visibility_follow_wires_ui_settings() {
        let mut app = flow_app(None, vec![], vec![]);
        app.capture.interface.active = true;
        app.player = Some(crate::player::Player::spawn(&app.world));
        app.capture.interface.edge_a_pinned = true;
        app.capture.interface.edge_b_pinned = true;
        app.capture.interface.edge_a = (100, 200);
        app.capture.interface.edge_b = (150, 250);
        let info = CaptureWorldInfo {
            max_tiles_x: app.world.width,
            max_tiles_y: app.world.height,
            screen_width: 1280,
            screen_height: 720,
            screen_position_x: 0.0,
            screen_position_y: 0.0,
            ..CaptureWorldInfo::default()
        };
        // Empty hand, no lens: DrawWires is false (WiresUI.cs:35-43).
        assert!(!app.wires_visible());
        app.run_capture_toolbar(ToolbarAction::CaptureArea, &info);
        assert!(
            !app.capture.interface.camera_settings.as_ref().unwrap().capture_mech,
            "empty hand: CaptureMech = false"
        );
        // A held mech tool (Wrench 509) draws the wires (WiresUI.cs:35-41).
        let sel = app.selected;
        app.inventory[sel] = crate::item::ItemSlot {
            kind: 509,
            name: "Wrench",
            count: 1,
            prefix: 0,
        };
        assert!(app.wires_visible());
        app.run_capture_toolbar(ToolbarAction::CaptureArea, &info);
        assert!(
            app.capture.interface.camera_settings.as_ref().unwrap().capture_mech,
            "held mech tool: CaptureMech = true"
        );
        // No-traps world hides the wires until Skeletron falls.
        app.world.seeds.insert(tr_core::seeds::SeedFlags::NO_TRAPS);
        app.world.downed_skeletron = false;
        assert!(!app.wires_visible(), "WiresUI.cs:31-34 no-traps gate");
        app.world.downed_skeletron = true;
        assert!(app.wires_visible());
        app.world.seeds = tr_core::seeds::SeedFlags::none();
        // Mechanical Lens toggle: builderAccStatus[8] == 0 shows the wires.
        app.inventory[sel] = crate::item::EMPTY_SLOT;
        let p = app.player.as_mut().unwrap();
        p.info_acc_mech_show_wires = true;
        p.builder_acc_status[8] = 0;
        assert!(app.wires_visible());
        app.player.as_mut().unwrap().builder_acc_status[8] = 1;
        assert!(!app.wires_visible(), "builderAccStatus[8] off hides them");
    }

    /// a13-025 — the live shimmer fade reset `Main.liquidAlpha[13] = 0f` is
    /// in the area-capture arm only and skipped for the Ocean biome
    /// (`CaptureInterface.cs:1104-1107`); `QuickScreenshot`
    /// (`:1176-1184`) never resets it.
    #[test]
    fn a13_025_only_the_non_ocean_area_capture_resets_the_live_shimmer() {
        let mut app = flow_app(None, vec![], vec![]);
        app.capture.interface.active = true;
        app.capture.interface.settings.biome_choice_index = 2; // Corruption (water 2)
        app.capture.interface.edge_a_pinned = true;
        app.capture.interface.edge_b_pinned = true;
        app.capture.interface.edge_a = (100, 200);
        app.capture.interface.edge_b = (150, 250);
        let info = CaptureWorldInfo {
            max_tiles_x: app.world.width,
            max_tiles_y: app.world.height,
            screen_width: 1280,
            screen_height: 720,
            screen_position_x: 0.0,
            screen_position_y: 0.0,
            ..CaptureWorldInfo::default()
        };
        app.liquid_alpha[13] = 0.75;
        app.run_capture_toolbar(ToolbarAction::QuickScreenshot, &info);
        assert_eq!(
            app.liquid_alpha[13], 0.75,
            "QuickScreenshot has no shimmer reset (CaptureInterface.cs:1176-1184)"
        );
        app.run_capture_toolbar(ToolbarAction::CaptureArea, &info);
        assert_eq!(
            app.liquid_alpha[13], 0.0,
            "non-Ocean area capture resets shimmer (CaptureInterface.cs:1104-1107)"
        );
        // Ocean (water style 13) skips the reset.
        app.liquid_alpha[13] = 0.6;
        app.capture.interface.settings.biome_choice_index = 11; // Ocean
        app.run_capture_toolbar(ToolbarAction::CaptureArea, &info);
        assert_eq!(app.liquid_alpha[13], 0.6, "WaterStyle 13 keeps the fade");
    }

    /// c0246-c0251 — the toolbar and settings-panel hit tests run in
    /// `PlayerInput.SetZoom_UI` space (`(int)(raw / Main.UIScale)`,
    /// `CaptureInterface.cs:996`, `:1012`, `:821-822`), not raw backbuffer px.
    #[test]
    fn c0246_c0251_capture_ui_hit_tests_use_set_zoom_ui_pointer() {
        let mut app = flow_app(None, vec![], vec![]);
        app.front = None;
        app.menu = None;
        app.settings.ui_scale = 1.2;
        app.capture.interface.active = true;
        let screen = Vec2::new(1280.0, 720.0);
        // Button 8 at logical x 24 + 46*8 + 10 = 402; raw (482, 36) / 1.2
        // = (401, 30). Raw 482 alone would miss the nine buttons.
        app.mouse_pos = Vec2::new(482.0, 36.0);
        app.update_capture(screen);
        assert_eq!(app.capture.interface.hovered_mode, 8, "toolbar is UI-scaled");
        // Settings panel row 0 at logical (115+30, 80+25) = (145, 105);
        // raw (174, 126) is row 1 without the 1.2 scale.
        app.capture.interface.selected_mode = 2;
        app.mouse_pos = Vec2::new(174.0, 126.0);
        app.update_capture(screen);
        assert_eq!(
            app.capture.interface.change_settings.hovered_button, 0,
            "settings panel is UI-scaled"
        );
    }

    /// c0247-c0251 — `ModeDragBounds` runs after `SetZoom_Context` ->
    /// `SetZoom_World`, so its screen hit tests/pin use
    /// `(int)(screen/2 + (raw - screen/2) / RenderZoom)` (`PlayerInput.cs:2563-2577`),
    /// RenderZoom = ForcedMinimumZoom * zoom.
    #[test]
    fn c0249_drag_bounds_pins_with_the_set_zoom_world_pointer() {
        let mut app = flow_app(None, vec![], vec![]);
        app.front = None;
        app.menu = None;
        app.capture.interface.active = true;
        app.capture.interface.selected_mode = 1;
        app.world.width = 4200;
        app.world.height = 1200;
        app.camera = Vec2::new(16000.0, 4000.0);
        app.zoom = 1.5;
        app.mouse_pos = Vec2::new(800.0, 400.0);
        app.mouse_down = true;
        let screen = Vec2::new(1280.0, 720.0);
        app.update_capture(screen);
        // half (640, 360) + ((800, 400) - half) / 1.5 = (746.67, 386.67) ->
        // (int) (746, 386); screenPosition (15360, 3640) + that -> tile
        // (16106 >> 4, 4026 >> 4) = (1006, 251). Raw 800 gives (1010, 252).
        assert_eq!(app.capture.interface.edge_a, (1006, 251));
        assert_eq!(app.capture.interface.edge_b, (1006, 251));
    }

    /// c0010 — `FinishCapture` reads `_activeSettings.OutputName` at finish
    /// time (`CaptureCamera.cs:378`), after the countdown's frame-4
    /// `Capture(settings)` (`CaptureCamera.cs:212-215`). A single-chunk
    /// capture (<= 126x126 tiles, e.g. 1080p QuickScreenshot 120x67) starts
    /// and drains in the same `CaptureManager::draw_tick`, so the pre-tick
    /// active name is `None`; the save must use the started settings' name
    /// instead of falling back to `Captures/.png`.
    #[test]
    fn a5_c0010_single_chunk_capture_saves_under_started_output_name() {
        struct NullRenderer;
        impl crate::capture::CaptureRenderer for NullRenderer {
            fn render_chunk(
                &mut self,
                _chunk: &crate::capture::CaptureChunk,
                _settings: &CaptureSettings,
                _scaled_framebuffer_size: i32,
            ) -> Option<Vec<u8>> {
                None
            }
        }
        let name = "Capture 2026-12-28 12_00_00";
        let mut manager = crate::capture::CaptureManager::default();
        manager.interface.camera_lock = true;
        manager.interface.camera_frame = 4.0;
        manager.interface.camera_settings = Some(CaptureSettings {
            area: crate::capture::CaptureRect::new(0, 0, 120, 67),
            output_name: name.to_string(),
            ..CaptureSettings::default()
        });
        let mut renderer = NullRenderer;
        let pending = manager.camera.active_settings_name();
        assert!(pending.is_none(), "camera is idle before the countdown tick");
        let (start, finished) = manager.draw_tick(&mut renderer);
        assert!(start.is_some(), "countdown frame 4 starts the capture");
        assert!(finished, "single chunk starts and finishes in the same tick");
        assert!(!manager.is_capturing());
        assert_eq!(
            finished_output_name(pending, start.as_ref()),
            name,
            "c0010: single-chunk capture must not save as Captures/.png"
        );

        // Multi-chunk (200x126 = two columns): tick 1 only starts, tick 2
        // finishes with the active settings already present before draw_tick.
        let mut manager = crate::capture::CaptureManager::default();
        manager.interface.camera_lock = true;
        manager.interface.camera_frame = 4.0;
        manager.interface.camera_settings = Some(CaptureSettings {
            area: crate::capture::CaptureRect::new(0, 0, 200, 126),
            output_name: name.to_string(),
            ..CaptureSettings::default()
        });
        let (start1, finished1) = manager.draw_tick(&mut renderer);
        assert!(start1.is_some());
        assert!(!finished1, "two-chunk capture does not finish on tick 1");
        let pending2 = manager.camera.active_settings_name();
        assert!(pending2.is_some());
        let (start2, finished2) = manager.draw_tick(&mut renderer);
        assert!(start2.is_none());
        assert!(finished2);
        assert_eq!(finished_output_name(pending2, start2.as_ref()), name);
    }

    /// C0161 — `CaptureCamera.DrawTick` returns immediately on
    /// `_activeSettings == null` (`CaptureCamera.cs:181-184`): while no capture
    /// is active (and frame 4 isn't starting one) `capture_draw_tick` must
    /// skip the capture world/entities build and the per-peer `PlayerNet`
    /// clone, while still advancing the countdown.
    #[test]
    fn a5_c0161_capture_draw_tick_early_returns_before_capture_world() {
        let src = include_str!("capture_driver.rs").replace("\r\n", "\n");
        let code = &src[..src.find("#[cfg(test)]").unwrap()];
        let guard = code
            .find("if !camera_capturing && !capture_starting_now {")
            .expect("inactive-capture early return");
        for needle in [
            "let cw = crate::app::capture_render::CaptureWorld {",
            "let remote_peers: Vec<crate::net::PlayerNet> =",
            "let entities = crate::app::capture_entities::CaptureEntities {",
            "let mut gpu_renderer = crate::app::capture_render::GpuCaptureRenderer {",
        ] {
            let pos = code.find(needle).unwrap_or_else(|| panic!("{needle}"));
            assert!(guard < pos, "early return must precede {needle}");
        }
        // The early path still advances the countdown (frame 2 -> 3 locked).
        let mut app = flow_app(None, vec![], vec![]);
        app.capture.interface.camera_lock = true;
        app.capture.interface.camera_frame = 2.0;
        assert!(!app.capture.is_capturing());
        app.capture_draw_tick();
        assert_eq!(app.capture.interface.camera_frame, 3.0, "countdown advances");
    }

    /// C0164 — the countdown's frame-4 start must still run the full drain
    /// path (the early return only skips inactive ticks), and `pending_name`
    /// is read only after the guard.
    #[test]
    fn a5_c0164_frame4_capture_start_still_drains_via_capture_draw_tick() {
        let mut app = flow_app(None, vec![], vec![]);
        app.capture.interface.camera_lock = true;
        app.capture.interface.camera_frame = 4.0;
        app.capture.interface.camera_settings = Some(CaptureSettings {
            area: crate::capture::CaptureRect::new(0, 0, 10, 10),
            ..CaptureSettings::default()
        });
        assert!(!app.capture.is_capturing());
        app.capture_draw_tick();
        assert!(!app.capture.is_capturing(), "single-chunk started and finished");
        assert!(!app.capture.interface.camera_lock, "EndCamera ran on finish");

        let src = include_str!("capture_driver.rs").replace("\r\n", "\n");
        let code = &src[..src.find("#[cfg(test)]").unwrap()];
        let guard = code
            .find("if !camera_capturing && !capture_starting_now {")
            .expect("inactive-capture early return");
        let pending = code
            .find("let pending_name = self.capture.camera.active_settings_name();")
            .expect("pending_name read");
        assert!(guard < pending, "pending_name is only read on the active path");
    }

    /// C0677 — `update_capture` iterates the profile's borrowed
    /// `ToggleCameraMode` key-name slice instead of cloning it into a
    /// `Vec<String>` every drawn frame.
    #[test]
    fn a5_c0677_toggle_camera_mode_reads_borrowed_bindings() {
        let src = include_str!("capture_driver.rs").replace("\r\n", "\n");
        let code = &src[..src.find("#[cfg(test)]").unwrap()];
        let pos = code
            .find(".keys(crate::input_profiles::InputMode::Keyboard, \"ToggleCameraMode\")")
            .expect("ToggleCameraMode binding lookup");
        let tail = &code[pos..(pos + 400).min(code.len())];
        assert!(
            !tail.contains(".to_vec()"),
            "no per-frame Vec<String> clone of the binding list"
        );
        assert!(tail.contains(".iter()"), "iterates the borrowed key slice");
        // Behavioral: the default binding still toggles the overlay.
        let mut app = flow_app(None, vec![], vec![]);
        app.front = None;
        app.menu = None;
        let screen = Vec2::new(1280.0, 720.0);
        app.keys.insert(winit::keyboard::KeyCode::F4);
        app.update_capture(screen);
        assert!(app.capture.interface.active);
    }
}