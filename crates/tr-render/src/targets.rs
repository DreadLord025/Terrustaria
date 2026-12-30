//! The render-target FAMILY (S1-G-13): `Main.InitTargets`' two families —
//! the seven world-space `WorldSceneLayerTarget` caches (water, backWater,
//! tile, tile2, wall, background, backgroundSwap) and the three full-screen
//! `RenderTarget2D`s (skyTarget, screenTarget, screenTargetSwap) — plus the
//! layer-cache scheduling (`RenderToTargets`), the background double-buffer
//! swap and the skyTarget capture gate.
//!
//! Ports: `Main.cs:59787-59843` (`InitTargets`), `Main.cs:59720-59777`
//! (`ReleaseTargets`), `Main.cs:59779-59785` (`EnsureRenderTargetContent`),
//! `Main.cs:58886-58936` (`RenderToTargets`), `Main.cs:59674-59681`
//! (`ApplyPendingBackgroundTargetSwap`), `Main.cs:63726-63732` (the skyTarget
//! gate), `Main.cs:63436-63451` (the `drawToScreen`/`targetSet` transition),
//! `Graphics/WorldSceneLayerTarget.cs:7-70`.
//!
//! This module is the seam the capture mode (S1-E-17) waits on. The target
//! plumbing + layout math + scheduling are ported and tested here, AND the
//! consumer half now lives here too: [`render_to_targets`] EXECUTES the
//! `RenderToTargets` plan against a live family (driving
//! [`WorldSceneLayerTarget::update_content`] per layer with the App's
//! per-layer render callbacks), [`ScreenTarget::clear_transparent`] is the
//! skyTarget bind's clear (`Main.cs:63730-63731`), and
//! [`layer_composite_position`] is the six composite sites' destination math
//! (`Main.cs:63901`/`:63918`/`:64013`/`:65051`/`:65085`/`:65165`). The App
//! wires the callbacks + the skyTarget gate + `Main.DrawCapture`'s chunk
//! render (S1-G-13 consumers); the default frame path is unchanged — the
//! consumers ride an env gate until the draw-pass-order A/B lands (ANALYSIS
//! "The render-target family (S1-G-13)").

use crate::gpu::offscreen_target_on;

/// `Main.MaxWorldViewSize` (`Main.cs:758-762`): 1920×1200.
pub const MAX_WORLD_VIEW_SIZE: (i32, i32) = (1920, 1200);
/// `Main._renderTargetMaxSize` per graphics profile
/// (`SetGraphicsProfileInternal`, `Main.cs:3915-3931`): HiDef 4096, Reach 2048.
pub const RENDER_TARGET_MAX_HIDEF: i32 = 4096;
pub const RENDER_TARGET_MAX_REACH: i32 = 2048;

/// The computed target geometry of one `InitTargets` run: the world-layer
/// size (backbuffer clamped to the view cap, padded by `offScreenRange` on
/// every side) and the full-screen size (the raw backbuffer).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TargetLayout {
    /// `num`/`num2` after the padding (`Main.cs:59807-59808`) — every
    /// `WorldSceneLayerTarget` is this size.
    pub layer_size: (u32, u32),
    /// `Main.offScreenRange` (`Main.cs:59802-59806`): 192, shrunk so the
    /// padded width fits `_renderTargetMaxSize`.
    pub offscreen_range: i32,
    /// The backbuffer size — skyTarget/screenTarget/screenTargetSwap
    /// (`Main.cs:59821-59823`).
    pub screen_size: (u32, u32),
}

/// `Main.InitTargets`' size math (`Main.cs:59794-59808`), pure. `val` is
/// `MaxWorldViewSize.X` — the C# clamps BOTH axes with the X cap (`:59794-
/// 59801`) — raised to 4096 only for `SupportWideScreen && HiDef` (`:59796-
/// 59799`). `offScreenRange` starts at 192 and shrinks to
/// `(max - num) / 2` (C# int division) when the padded width would exceed
/// `_renderTargetMaxSize`.
pub fn init_target_layout(
    backbuffer: (u32, u32),
    hidef: bool,
    support_wide_screen: bool,
    render_target_max_size: i32,
) -> TargetLayout {
    // Main.cs:59794-59801
    let mut val = MAX_WORLD_VIEW_SIZE.0;
    if support_wide_screen && hidef {
        val = 4096;
    }
    let mut num = (backbuffer.0 as i32).min(val);
    let mut num2 = (backbuffer.1 as i32).min(val);
    // Main.cs:59802-59808
    let mut offscreen_range = 192;
    if num + offscreen_range * 2 > render_target_max_size {
        offscreen_range = (render_target_max_size - num) / 2;
    }
    num += offscreen_range * 2;
    num2 += offscreen_range * 2;
    TargetLayout {
        layer_size: (num.max(1) as u32, num2.max(1) as u32),
        offscreen_range,
        screen_size: (backbuffer.0.max(1), backbuffer.1.max(1)),
    }
}

/// A07-0137 / `Main.cs:59809-59842`: whether the `InitTargets` geometry fits
/// the device's `max_texture_dimension_2d` (every world layer and every
/// screen target). C# catches the `RenderTarget2D` constructor's exception;
/// wgpu's `create_texture` has no Result — an oversized descriptor panics
/// through the default error handler — so the port checks up front and lets
/// the caller take the catch arm (Retro lighting + map off + SaveSettings).
pub fn target_layout_fits(layout: &TargetLayout, max_texture_dimension_2d: u32) -> bool {
    let m = max_texture_dimension_2d;
    layout.layer_size.0 <= m
        && layout.layer_size.1 <= m
        && layout.screen_size.0 <= m
        && layout.screen_size.1 <= m
}

/// `WorldSceneLayerTarget.IsPartiallyOffscreen`
/// (`WorldSceneLayerTarget.cs:17-34`), pure. A zero position (never
/// rendered) counts as offscreen; otherwise the target's centre must sit
/// within `(targetSize - cameraScaledSize) / 2` of the camera centre on
/// BOTH axes (strict `>` on either axis = partially offscreen).
pub fn is_partially_offscreen(
    position: [f32; 2],
    target_size: [f32; 2],
    camera_center: [f32; 2],
    camera_scaled_size: [f32; 2],
) -> bool {
    if position == [0.0, 0.0] {
        return true;
    }
    let d = [
        position[0] + target_size[0] / 2.0 - camera_center[0],
        position[1] + target_size[1] / 2.0 - camera_center[1],
    ];
    let margin = [
        (target_size[0] - camera_scaled_size[0]) / 2.0,
        (target_size[1] - camera_scaled_size[1]) / 2.0,
    ];
    d[0].abs() > margin[0] || d[1].abs() > margin[1]
}

/// The temporary camera state `WorldSceneLayerTarget.UpdateContent` installs
/// while a layer renders (`WorldSceneLayerTarget.cs:49-52`): the screen size
/// shrinks to the target minus the padding, the screen position snaps to
/// `Utils.Round(center - ScreenSize/2)` (banker's rounding, `Utils.cs:112-
/// 115`) and the zoom resets to 1. The caller's own state is untouched —
/// the C# saves/restores the globals around the render callback (`:45-63`);
/// the port hands the override to the callback instead of mutating globals.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayerCamera {
    pub screen_position: [f32; 2],
    pub screen_size: [f32; 2],
    pub zoom: f32,
}

/// The `UpdateContent` camera override math
/// (`WorldSceneLayerTarget.cs:49-52,57`), pure: the screen size shrinks to
/// the target minus the padding, `screenPosition` snaps to
/// `Utils.Round(center - ScreenSize/2)` (banker's rounding, `Utils.cs:112-
/// 115`), the zoom resets to 1 and `_position = screenPosition - (osr, osr)`.
/// Returns `(LayerCamera, position)`; [`WorldSceneLayerTarget::update_content`]
/// installs exactly this.
pub fn layer_camera_override(
    camera_center: [f32; 2],
    target_size: (u32, u32),
    offscreen_range: i32,
) -> (LayerCamera, [f32; 2]) {
    let osr = offscreen_range as f32;
    let screen_size = [
        target_size.0 as f32 - osr * 2.0,
        target_size.1 as f32 - osr * 2.0,
    ];
    let screen_position = [
        (camera_center[0] - screen_size[0] / 2.0).round_ties_even(),
        (camera_center[1] - screen_size[1] / 2.0).round_ties_even(),
    ];
    (
        LayerCamera {
            screen_position,
            screen_size,
            zoom: 1.0,
        },
        [screen_position[0] - osr, screen_position[1] - osr],
    )
}

/// One world-space layer cache (`Graphics/WorldSceneLayerTarget.cs:7-70`):
/// a transparent-cleared render target plus the world position of its top-
/// left corner (`_position`, `:57`).
pub struct WorldSceneLayerTarget {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    position: [f32; 2],
}

impl WorldSceneLayerTarget {
    /// `WorldSceneLayerTarget.cs:38-41`: a `RenderTarget2D` with no mips and
    /// no depth — the port's offscreen format/usage family (`gpu.rs`).
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        width: u32,
        height: u32,
        label: &str,
    ) -> Self {
        let texture = offscreen_target_on(device, format, width, height, label);
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self {
            texture,
            view,
            position: [0.0, 0.0],
        }
    }

    /// `Position` (`WorldSceneLayerTarget.cs:15`).
    pub fn position(&self) -> [f32; 2] {
        self.position
    }

    pub fn texture(&self) -> &wgpu::Texture {
        &self.texture
    }

    pub fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    pub fn size(&self) -> (u32, u32) {
        let s = self.texture.size();
        (s.width, s.height)
    }

    /// `IsPartiallyOffscreen` (`WorldSceneLayerTarget.cs:17-34`) against this
    /// target's size/position. `camera_scaled_size` is `Camera.ScaledSize`
    /// (`Camera.cs:14`: `UnscaledSize - GameViewMatrix.Translation * 2`).
    pub fn is_partially_offscreen(
        &self,
        camera_center: [f32; 2],
        camera_scaled_size: [f32; 2],
    ) -> bool {
        let (w, h) = self.size();
        is_partially_offscreen(
            self.position,
            [w as f32, h as f32],
            camera_center,
            camera_scaled_size,
        )
    }

    /// `UpdateContent` (`WorldSceneLayerTarget.cs:43-64`): compute the layer
    /// camera override, bind + clear the target transparent, record
    /// `_position = screenPosition - (offScreenRange, offScreenRange)` and
    /// run the render callback against the layer view. The C# restores the
    /// previous screen state afterwards (`:60-63`); the port never mutates
    /// the caller's state, so there is nothing to restore.
    pub fn update_content(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        camera_center: [f32; 2],
        offscreen_range: i32,
        render: impl FnOnce(&wgpu::TextureView, LayerCamera),
    ) {
        // WorldSceneLayerTarget.cs:55-56 — SetRenderTarget + Clear(Transparent).
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("layer-clear"),
        });
        {
            let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("layer-clear-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
        }
        queue.submit(Some(encoder.finish()));
        self.update_content_cleared(camera_center, offscreen_range, render);
    }

    /// C0675 (AUDIT-5) — `UpdateContent` (`WorldSceneLayerTarget.cs:49-58`)
    /// when the transparent clear was already recorded in the frame's shared
    /// clear encoder (`clear_targets_batched`): same camera override, position
    /// record and render callback, with NO per-layer encoder/submit.
    fn update_content_cleared(
        &mut self,
        camera_center: [f32; 2],
        offscreen_range: i32,
        render: impl FnOnce(&wgpu::TextureView, LayerCamera),
    ) {
        // WorldSceneLayerTarget.cs:49-52 — the size override comes FIRST,
        // the position rounds against the overridden size.
        let (camera, position) =
            layer_camera_override(camera_center, self.size(), offscreen_range);
        // WorldSceneLayerTarget.cs:57-58
        self.position = position;
        render(&self.view, camera);
    }
}

/// A full-screen `RenderTarget2D` (skyTarget / screenTarget /
/// screenTargetSwap, `Main.cs:59821-59823`): backbuffer-sized, no padding,
/// no position.
pub struct ScreenTarget {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

impl ScreenTarget {
    pub fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        width: u32,
        height: u32,
        label: &str,
    ) -> Self {
        let texture = offscreen_target_on(device, format, width, height, label);
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self { texture, view }
    }

    pub fn texture(&self) -> &wgpu::Texture {
        &self.texture
    }

    pub fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    /// The skyTarget bind's clear half — `GraphicsDevice.SetRenderTarget(skyTarget)`
    /// + `Clear(Color.Transparent)` (`Main.cs:63730-63731`, and the capture
    /// `BeginDrawCapture` bind, `CaptureCamera.cs:223-224`). wgpu has no global
    /// "current render target": binding is per-pass, so the port's bind is the
    /// caller passing [`view`](Self::view) to its sky pass; this records the
    /// transparent clear the C# does immediately after the bind.
    pub fn clear_transparent(&self, device: &wgpu::Device, queue: &wgpu::Queue) {
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("sky-target-clear"),
        });
        {
            let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("sky-target-clear-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
        }
        queue.submit(Some(encoder.finish()));
    }
}

/// The seven world-space layers, in `Main.cs:848-860` declaration order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneLayer {
    Water,
    BackWater,
    Tile,
    Tile2,
    Wall,
    Background,
    BackgroundSwap,
}

/// One step of a `RenderToTargets` plan: re-render a layer, or apply the
/// pending background swap (`Main.cs:58922`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerUpdate {
    Render(SceneLayer),
    ApplyBackgroundSwap,
}

/// `Main.RenderToTargets` (`Main.cs:58886-58936`), pure scheduling. The
/// `renderCount` phase arms (`LightingEngine.cs:79-111` drives the count:
/// Scan→1, Blur→2, MinimapUpdate→3) refresh one layer group per lighting
/// phase; `renderNow` forces the first arm (the C#'s `else if (renderNow ||
/// ...)` at `:58896`/`:58902` is unreachable when `renderNow` is true — the
/// first arm already ran — ported as the same if/else chain). Afterwards
/// every partially-offscreen layer re-renders in the fixed order tile,
/// tile2, backWater, background (apply the pending swap first, then RE-
/// CHECK, `:58920-58927`), wall, water.
///
/// `offscreen(layer)` answers `IsPartiallyOffscreen` for the CURRENT target
/// (for `Background` the caller must re-answer after a swap — the closure
/// is called again after the plan emits `ApplyBackgroundSwap`; the pure
/// form here models that with `offscreen_after_swap`). `swap_pending` is
/// `backgroundTargetSwapPending` on entry (`Main.cs:58900`): when the phase-3
/// wall arm runs with a pending swap, `RenderWallsAndBlacks` applies it
/// (`:59685`) BEFORE the `backgroundTarget.IsPartiallyOffscreen` test
/// (`:58920`), so that test is answered by `offscreen_after_swap`.
pub fn render_to_targets_plan(
    render: bool,
    render_now: bool,
    render_count: i32,
    swap_pending: bool,
    mut offscreen: impl FnMut(SceneLayer) -> bool,
    offscreen_after_swap: impl FnOnce() -> bool,
) -> Vec<LayerUpdate> {
    // Main.cs:58888-58891
    if !render {
        return Vec::new();
    }
    let mut plan = Vec::new();
    let mut after_swap = Some(offscreen_after_swap);
    // Set when the phase-3 wall render applied a pending swap: the
    // background target is then the swapped-in one for the :58920 test.
    let mut swap_applied = false;
    // Main.cs:58892-58907 — the else-if chain, verbatim.
    if render_now || render_count == 1 {
        plan.push(LayerUpdate::Render(SceneLayer::Water));
    } else if render_now || render_count == 2 {
        plan.push(LayerUpdate::Render(SceneLayer::BackWater));
        plan.push(LayerUpdate::Render(SceneLayer::BackgroundSwap));
        // Main.cs:58900 — backgroundTargetSwapPending = true; the swap is
        // applied by RenderWallsAndBlacks (:59685) or the background
        // offscreen arm below (:58922).
    } else if render_now || render_count == 3 {
        // Main.cs:59685 — RenderWallsAndBlacks applies the pending swap
        // first (a no-op when unset), before the :58920 background test.
        plan.push(LayerUpdate::ApplyBackgroundSwap);
        swap_applied = swap_pending;
        plan.push(LayerUpdate::Render(SceneLayer::Wall));
        plan.push(LayerUpdate::Render(SceneLayer::Tile));
        plan.push(LayerUpdate::Render(SceneLayer::Tile2));
    }
    // Main.cs:58908-58935 — the partial-offscreen re-render order.
    if offscreen(SceneLayer::Tile) {
        plan.push(LayerUpdate::Render(SceneLayer::Tile));
    }
    if offscreen(SceneLayer::Tile2) {
        plan.push(LayerUpdate::Render(SceneLayer::Tile2));
    }
    if offscreen(SceneLayer::BackWater) {
        plan.push(LayerUpdate::Render(SceneLayer::BackWater));
    }
    let background_offscreen = if swap_applied {
        (after_swap.take().expect("offscreen_after_swap is queried once"))()
    } else {
        offscreen(SceneLayer::Background)
    };
    if background_offscreen {
        plan.push(LayerUpdate::ApplyBackgroundSwap);
        let still_offscreen = if swap_applied {
            true
        } else {
            (after_swap.take().expect("offscreen_after_swap is queried once"))()
        };
        if still_offscreen {
            plan.push(LayerUpdate::Render(SceneLayer::Background));
        }
    }
    if offscreen(SceneLayer::Wall) {
        // Main.cs:59685 again — every wall render applies the pending swap.
        plan.push(LayerUpdate::ApplyBackgroundSwap);
        plan.push(LayerUpdate::Render(SceneLayer::Wall));
    }
    if offscreen(SceneLayer::Water) {
        plan.push(LayerUpdate::Render(SceneLayer::Water));
    }
    plan
}

/// `Main.RenderToTargets` (`Main.cs:58886-58936`), EXECUTED against a live
/// family — the consumer half of [`render_to_targets_plan`]. The C# drives
/// each arm with `layerTarget.UpdateContent(this.RenderX)`; the port hands
/// the same per-layer callbacks to [`WorldSceneLayerTarget::update_content`]
/// in the same order. `render_layer(layer, view, camera)` is the App's
/// `RenderTiles`/`RenderTiles2`/`RenderWater`/`RenderBackgroundWater`/
/// `RenderWallsAndBlacks`/`RenderBackground` dispatch (`Main.cs:58938-58957`,
/// `:58959-58978`, `:58980-58995`, `:56683-56698`, `:59683-59694`,
/// `:56700-56718`).
///
/// Two C# side effects live inside the callbacks and are reproduced here so
/// the executor stays the single ordering authority:
/// - the phase-2 arm marks the freshly rendered background swap pending
///   AFTER `backgroundTargetSwap.UpdateContent` returns (`Main.cs:58900`);
/// - `RenderWallsAndBlacks` applies the pending background swap FIRST
///   (`Main.cs:59685`) — every wall render (phase arm or offscreen re-render)
///   runs the apply. The C# applies it INSIDE the callback (after the wall
///   target's clear + position record); the port applies it just before
///   `update_content` — provably equivalent: the swap only exchanges the two
///   background targets, which the wall's clear/position/callback never read.
///
/// `camera_center` is `Main.Camera.Center` and `camera_scaled_size` is
/// `Camera.ScaledSize` (`Camera.cs:14`); the offscreen checks re-answer
/// `IsPartiallyOffscreen` against the CURRENT target each time (the
/// background re-check after the swap, `:58923`, included).
pub fn render_to_targets(
    family: &mut RenderTargetFamily,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    render: bool,
    render_now: bool,
    render_count: i32,
    camera_center: [f32; 2],
    camera_scaled_size: [f32; 2],
    render_layer: impl FnMut(SceneLayer, &wgpu::TextureView, LayerCamera),
) {
    render_to_targets_ordered(
        family,
        device,
        queue,
        render,
        render_now,
        render_count,
        camera_center,
        camera_scaled_size,
        false,
        render_layer,
    );
}

/// `Main.DrawCapture` (`Main.cs:58574`/`:58599`) runs the tile halves
/// non-solid (`Tile2`) before solid (`Tile`) on the single `TileDrawing._rand`
/// stream; the live `RenderToTargets` offscreen order (`:58908-58935`) is
/// tile then tile2. Used only by the capture family so the shared leaf RNG
/// keeps C#'s consumption order.
pub fn render_to_targets_tile2_first(
    family: &mut RenderTargetFamily,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    render: bool,
    render_now: bool,
    render_count: i32,
    camera_center: [f32; 2],
    camera_scaled_size: [f32; 2],
    render_layer: impl FnMut(SceneLayer, &wgpu::TextureView, LayerCamera),
) {
    render_to_targets_ordered(
        family,
        device,
        queue,
        render,
        render_now,
        render_count,
        camera_center,
        camera_scaled_size,
        true,
        render_layer,
    );
}

/// All seven world layers in `SceneLayer` declaration order (index = `as usize`).
const ALL_LAYERS: [SceneLayer; 7] = [
    SceneLayer::Water,
    SceneLayer::BackWater,
    SceneLayer::Tile,
    SceneLayer::Tile2,
    SceneLayer::Wall,
    SceneLayer::Background,
    SceneLayer::BackgroundSwap,
];

/// One execution step of `render_to_targets_ordered`. The plan is computed
/// once with simulated layer positions (C# `IsPartiallyOffscreen` reads the
/// live `_position` that each `UpdateContent` writes) and then replayed, so
/// every layer's transparent clear can be submitted in one batch up front
/// (C0675) without changing the callback order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TargetStep {
    Render(SceneLayer),
    ApplyBackgroundSwap,
    MarkBackgroundSwapPending,
}

/// The physical target slot backing `layer` at a point where the background
/// pair has been swapped `swapped` times relative to the frame start.
fn physical_layer(layer: SceneLayer, swapped: bool) -> usize {
    match layer {
        SceneLayer::Background if swapped => SceneLayer::BackgroundSwap as usize,
        SceneLayer::BackgroundSwap if swapped => SceneLayer::Background as usize,
        other => other as usize,
    }
}

/// C0675 (AUDIT-5) — pure simulation of `RenderToTargets`
/// (`Main.cs:58886-58936`): returns the exact `update`/swap/mark steps the
/// executor runs, updating simulated positions the way `UpdateContent` does
/// (`WorldSceneLayerTarget.cs:57`) so every `IsPartiallyOffscreen` test sees
/// the same target it would see live. The real family is not touched.
#[allow(clippy::too_many_arguments)]
fn plan_target_steps(
    family: &RenderTargetFamily,
    render: bool,
    render_now: bool,
    render_count: i32,
    camera_center: [f32; 2],
    camera_scaled_size: [f32; 2],
    tile2_first: bool,
) -> Vec<TargetStep> {
    // Main.cs:58888-58891
    if !render {
        return Vec::new();
    }
    let osr = family.layout.offscreen_range;
    let mut pos: [[f32; 2]; 7] =
        std::array::from_fn(|i| family.layer(ALL_LAYERS[i]).position());
    let size: [[f32; 2]; 7] = std::array::from_fn(|i| {
        let (w, h) = family.layer(ALL_LAYERS[i]).size();
        [w as f32, h as f32]
    });
    let mut pending = family.background_swap_pending();
    let mut steps: Vec<TargetStep> = Vec::new();
    let render_pos = |layer: SceneLayer| -> [f32; 2] {
        layer_camera_override(camera_center, family.layer(layer).size(), osr).1
    };
    let offscreen = |pos: &[[f32; 2]; 7], layer: SceneLayer| -> bool {
        let i = layer as usize;
        is_partially_offscreen(pos[i], size[i], camera_center, camera_scaled_size)
    };
    let update = |pos: &mut [[f32; 2]; 7],
                  steps: &mut Vec<TargetStep>,
                  layer: SceneLayer| {
        pos[layer as usize] = render_pos(layer);
        steps.push(TargetStep::Render(layer));
    };
    let apply_swap = |pos: &mut [[f32; 2]; 7],
                      pending: &mut bool,
                      steps: &mut Vec<TargetStep>| {
        if *pending {
            pos.swap(
                SceneLayer::Background as usize,
                SceneLayer::BackgroundSwap as usize,
            );
            *pending = false;
        }
        steps.push(TargetStep::ApplyBackgroundSwap);
    };
    let mark_pending = |pending: &mut bool, steps: &mut Vec<TargetStep>| {
        *pending = true;
        steps.push(TargetStep::MarkBackgroundSwapPending);
    };
    // Main.cs:58892-58907 — the else-if chain, verbatim (the `renderNow`
    // re-tests are unreachable when the first arm ran; kept like the C#).
    if render_now || render_count == 1 {
        update(&mut pos, &mut steps, SceneLayer::Water);
    } else if render_now || render_count == 2 {
        update(&mut pos, &mut steps, SceneLayer::BackWater);
        update(&mut pos, &mut steps, SceneLayer::BackgroundSwap);
        // Main.cs:58900 — backgroundTargetSwapPending = true.
        mark_pending(&mut pending, &mut steps);
    } else if render_now || render_count == 3 {
        // Main.cs:59685 — RenderWallsAndBlacks applies the pending swap first.
        apply_swap(&mut pos, &mut pending, &mut steps);
        update(&mut pos, &mut steps, SceneLayer::Wall);
        if tile2_first {
            update(&mut pos, &mut steps, SceneLayer::Tile2);
            update(&mut pos, &mut steps, SceneLayer::Tile);
        } else {
            update(&mut pos, &mut steps, SceneLayer::Tile);
            update(&mut pos, &mut steps, SceneLayer::Tile2);
        }
    }
    // Main.cs:58908-58935 — the partial-offscreen re-render order.
    if tile2_first {
        if offscreen(&pos, SceneLayer::Tile2) {
            update(&mut pos, &mut steps, SceneLayer::Tile2);
        }
        if offscreen(&pos, SceneLayer::Tile) {
            update(&mut pos, &mut steps, SceneLayer::Tile);
        }
    } else {
        if offscreen(&pos, SceneLayer::Tile) {
            update(&mut pos, &mut steps, SceneLayer::Tile);
        }
        if offscreen(&pos, SceneLayer::Tile2) {
            update(&mut pos, &mut steps, SceneLayer::Tile2);
        }
    }
    if offscreen(&pos, SceneLayer::BackWater) {
        update(&mut pos, &mut steps, SceneLayer::BackWater);
    }
    if offscreen(&pos, SceneLayer::Background) {
        // Main.cs:58922-58926 — ApplyPendingBackgroundTargetSwap, then RE-CHECK.
        apply_swap(&mut pos, &mut pending, &mut steps);
        if offscreen(&pos, SceneLayer::Background) {
            update(&mut pos, &mut steps, SceneLayer::Background);
        }
    }
    if offscreen(&pos, SceneLayer::Wall) {
        // Main.cs:59685 again — the callback's own apply-before-render.
        apply_swap(&mut pos, &mut pending, &mut steps);
        update(&mut pos, &mut steps, SceneLayer::Wall);
    }
    if offscreen(&pos, SceneLayer::Water) {
        update(&mut pos, &mut steps, SceneLayer::Water);
    }
    steps
}

/// C0675 (AUDIT-5) — submit the transparent clears of several layer targets
/// in ONE `CommandEncoder` + ONE `queue.submit` (the C# `GraphicsDevice.Clear`
/// calls sit inside the frame's single batch, `WorldSceneLayerTarget.cs:55-56`).
/// `keys` are PHYSICAL target slots at frame start (see [`physical_layer`]).
fn clear_targets_batched(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    family: &RenderTargetFamily,
    keys: &[usize],
) {
    if keys.is_empty() {
        return;
    }
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("layer-clears"),
    });
    for &key in keys {
        let view = match key {
            k if k == SceneLayer::Background as usize => family.background.view(),
            k if k == SceneLayer::BackgroundSwap as usize => family.background_swap.view(),
            k => family.layer(ALL_LAYERS[k]).view(),
        };
        let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("layer-clear-pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
    }
    queue.submit(Some(encoder.finish()));
}

#[allow(clippy::too_many_arguments)]
fn render_to_targets_ordered(
    family: &mut RenderTargetFamily,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    render: bool,
    render_now: bool,
    render_count: i32,
    camera_center: [f32; 2],
    camera_scaled_size: [f32; 2],
    tile2_first: bool,
    mut render_layer: impl FnMut(SceneLayer, &wgpu::TextureView, LayerCamera),
) {
    let steps = plan_target_steps(
        family,
        render,
        render_now,
        render_count,
        camera_center,
        camera_scaled_size,
        tile2_first,
    );
    if steps.is_empty() {
        return;
    }
    // C0675 (AUDIT-5): count renders per PHYSICAL target slot (background /
    // backgroundSwap can exchange targets via ApplyBackgroundSwap). A target
    // rendered exactly once gets its transparent clear batched into one
    // encoder+submit up front; a repeated target keeps the per-update clear.
    let mut counts = [0u8; 7];
    let mut step_keys: Vec<Option<usize>> = Vec::with_capacity(steps.len());
    let mut swapped = false;
    let mut pending = family.background_swap_pending();
    for step in &steps {
        match *step {
            TargetStep::Render(layer) => {
                let key = physical_layer(layer, swapped);
                counts[key] = counts[key].saturating_add(1);
                step_keys.push(Some(key));
            }
            TargetStep::ApplyBackgroundSwap => {
                if pending {
                    swapped = !swapped;
                    pending = false;
                }
                step_keys.push(None);
            }
            TargetStep::MarkBackgroundSwapPending => {
                pending = true;
                step_keys.push(None);
            }
        }
    }
    let mut batch_keys: Vec<usize> = Vec::new();
    for key in step_keys.iter().flatten() {
        if counts[*key] == 1 && !batch_keys.contains(key) {
            batch_keys.push(*key);
        }
    }
    clear_targets_batched(device, queue, family, &batch_keys);
    let osr = family.layout.offscreen_range;
    for (step, key) in steps.iter().copied().zip(step_keys) {
        match step {
            TargetStep::Render(layer) => {
                let batched = key.is_some_and(|k| counts[k] == 1);
                let target = family.layer_mut(layer);
                if batched {
                    // Cleared in `clear_targets_batched`: record position and
                    // run the callback without another encoder/submit.
                    target.update_content_cleared(camera_center, osr, |view, cam| {
                        render_layer(layer, view, cam);
                    });
                } else {
                    target.update_content(device, queue, camera_center, osr, |view, cam| {
                        render_layer(layer, view, cam);
                    });
                }
            }
            TargetStep::ApplyBackgroundSwap => family.apply_pending_background_target_swap(),
            TargetStep::MarkBackgroundSwapPending => family.mark_background_swap_pending(),
        }
    }
}

/// The layer composite destination math — the six `Main.DoDraw` sites that
/// draw a cached layer onto the screen: `backWaterTarget` (`Main.cs:63901`),
/// `backgroundTarget` (`:63918-63919`, the cave-parallax X shift), `waterTarget`
/// (`:64013`), `tileTarget` (`:65051`), `tile2Target` (`:65085`) and
/// `wallTarget` (`:65165`). Every site is
/// `spriteBatch.Draw(target.Texture, target.Position - Main.screenPosition
/// [+ parallax], Color.White)`; the background alone adds
/// `(Position + Texture.Size()/2 - Camera.Center) * (caveParallax - 1, 0)`
/// (`:63918`). Returns the world-px top-left the full-size layer texture is
/// drawn at (the caller subtracts nothing — `screen_position` is already
/// `Main.screenPosition`).
pub fn layer_composite_position(
    layer: SceneLayer,
    position: [f32; 2],
    layer_size: (u32, u32),
    screen_position: [f32; 2],
    camera_center: [f32; 2],
    cave_parallax: f32,
) -> [f32; 2] {
    let mut p = [
        position[0] - screen_position[0],
        position[1] - screen_position[1],
    ];
    if layer == SceneLayer::Background {
        // Main.cs:63918 — the X-only parallax shift about the target centre.
        p[0] +=
            (position[0] + layer_size.0 as f32 / 2.0 - camera_center[0]) * (cave_parallax - 1.0);
    }
    p
}

/// The skyTarget capture gate (`Main.cs:63726-63732`): vanilla binds and
/// clears `skyTarget` only when a scene filter can capture (or the
/// foreground sunlight effects need it) AND the frame uses the target
/// family (`!drawToScreen`), is not the fullscreen map / fancy-UI-only, and
/// the lighting mode is not Retro. `flag2`/`flag3` at `:63726-63727`
/// (the C# `&` is non-short-circuiting; same truth value).
pub fn sky_target_active(
    can_capture: bool,
    foreground_sunlight_effects: bool,
    draw_to_screen: bool,
    map_fullscreen: bool,
    only_draw_fancy_ui: bool,
    lighting_not_retro: bool,
) -> bool {
    let flag2 = can_capture || foreground_sunlight_effects;
    (!draw_to_screen && !map_fullscreen && !only_draw_fancy_ui && lighting_not_retro) && flag2
}

/// What `DoDraw` does with the family this frame (`Main.cs:63436-63451`):
/// `Lighting.UpdateEveryFrame` forces `drawToScreen`; leaving the target
/// path releases the family, entering it initialises.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetTransition {
    /// `drawToScreen && targetSet` → `ReleaseTargets` (`Main.cs:63444-63447`).
    Release,
    /// `!drawToScreen && !targetSet` → `InitTargets` (`Main.cs:63448-63451`).
    Init,
    Keep,
}

pub fn target_transition(draw_to_screen: bool, target_set: bool) -> TargetTransition {
    if draw_to_screen && target_set {
        TargetTransition::Release
    } else if !draw_to_screen && !target_set {
        TargetTransition::Init
    } else {
        TargetTransition::Keep
    }
}

/// The whole family: seven world layers + three full-screen targets +
/// the pending background swap flag (`Main.cs:848-868`).
pub struct RenderTargetFamily {
    pub layout: TargetLayout,
    pub water: WorldSceneLayerTarget,
    pub back_water: WorldSceneLayerTarget,
    pub tile: WorldSceneLayerTarget,
    pub tile2: WorldSceneLayerTarget,
    pub wall: WorldSceneLayerTarget,
    pub background: WorldSceneLayerTarget,
    pub background_swap: WorldSceneLayerTarget,
    pub sky: ScreenTarget,
    pub screen: ScreenTarget,
    pub screen_swap: ScreenTarget,
    /// `Main.backgroundTargetSwapPending` (`Main.cs:862`).
    background_swap_pending: bool,
}

impl RenderTargetFamily {
    /// `Main.InitTargets` (`Main.cs:59787-59843`): compute the layout, then
    /// allocate all ten targets in the C#'s creation order (`:59814-59823`).
    /// Infallible form for callers that know the layout fits the device;
    /// [`try_init`](Self::try_init) is the checked variant.
    /// `ReleaseTargets` (`:59720-59777`) is Rust `Drop` — dropping the family
    /// disposes every target.
    pub fn init(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        backbuffer: (u32, u32),
        hidef: bool,
        support_wide_screen: bool,
        render_target_max_size: i32,
    ) -> Self {
        Self::try_init(
            device,
            format,
            backbuffer,
            hidef,
            support_wide_screen,
            render_target_max_size,
        )
        .expect("render target layout exceeds device max_texture_dimension_2d")
    }

    /// [`init`](Self::init) with the `Main.cs:59809-59842` try/catch arm made
    /// explicit (A07-0137): `None` when the `InitTargets` geometry does not
    /// fit `device.limits().max_texture_dimension_2d`, so no texture is
    /// created and the process is not aborted by wgpu validation. The OOM arm
    /// of the C# catch stays the documented deviation (ANALYSIS "The
    /// render-target family"): wgpu allocation failure is not catchable here.
    pub fn try_init(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        backbuffer: (u32, u32),
        hidef: bool,
        support_wide_screen: bool,
        render_target_max_size: i32,
    ) -> Option<Self> {
        let layout = init_target_layout(
            backbuffer,
            hidef,
            support_wide_screen,
            render_target_max_size,
        );
        let max_dim = device.limits().max_texture_dimension_2d;
        if !target_layout_fits(&layout, max_dim) {
            log::warn!(
                "InitTargets layout layer {}x{} screen {}x{} exceeds max_texture_dimension_2d \
                 {max_dim}; target family disabled (A07-0137)",
                layout.layer_size.0,
                layout.layer_size.1,
                layout.screen_size.0,
                layout.screen_size.1
            );
            return None;
        }
        let (lw, lh) = layout.layer_size;
        let (sw, sh) = layout.screen_size;
        let layer = |label: &str| WorldSceneLayerTarget::new(device, format, lw, lh, label);
        Some(Self {
            layout,
            water: layer("waterTarget"),
            back_water: layer("backWaterTarget"),
            tile: layer("tileTarget"),
            tile2: layer("tile2Target"),
            wall: layer("wallTarget"),
            background: layer("backgroundTarget"),
            background_swap: layer("backgroundTargetSwap"),
            sky: ScreenTarget::new(device, format, sw, sh, "skyTarget"),
            screen: ScreenTarget::new(device, format, sw, sh, "screenTarget"),
            screen_swap: ScreenTarget::new(device, format, sw, sh, "screenTargetSwap"),
            background_swap_pending: false,
        })
    }

    /// `Main.EnsureRenderTargetContent` (`Main.cs:59779-59785`) for an
    /// `Option`-held family: re-init when absent or stale. A07-0275: wgpu has
    /// no `IsContentLost`, so staleness compares the WHOLE layout with the
    /// freshly computed one — a backbuffer resize or a
    /// `hidef`/`support_wide_screen`/`render_target_max_size` profile change
    /// all force `InitTargets` (device loss remains the documented ANALYSIS
    /// deviation: the port has no device-loss recovery path).
    ///
    /// Returns `true` when the family is allocated. `false` (A07-0137) means
    /// the layout exceeds the device's `max_texture_dimension_2d`: any old
    /// family is dropped (`ReleaseTargets` in the C# catch) and the caller
    /// must take the catch-arm fallback (`Lighting.Mode = Retro`,
    /// `mapEnabled = false`, `SaveSettings`).
    pub fn ensure(
        slot: &mut Option<Self>,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        backbuffer: (u32, u32),
        hidef: bool,
        support_wide_screen: bool,
        render_target_max_size: i32,
    ) -> bool {
        let layout = init_target_layout(
            backbuffer,
            hidef,
            support_wide_screen,
            render_target_max_size,
        );
        let stale = match slot {
            Some(f) => f.layout != layout,
            None => true,
        };
        if stale {
            *slot = Self::try_init(
                device,
                format,
                backbuffer,
                hidef,
                support_wide_screen,
                render_target_max_size,
            );
        }
        slot.is_some()
    }

    /// `Main.ApplyPendingBackgroundTargetSwap` (`Main.cs:59674-59681`):
    /// `Utils.Swap(ref backgroundTarget, ref backgroundTargetSwap)` and
    /// clear the flag.
    pub fn apply_pending_background_target_swap(&mut self) {
        if self.background_swap_pending {
            std::mem::swap(&mut self.background, &mut self.background_swap);
            self.background_swap_pending = false;
        }
    }

    /// `Main.cs:58900` — the phase-2 arm marks the freshly rendered
    /// background swap target pending.
    pub fn mark_background_swap_pending(&mut self) {
        self.background_swap_pending = true;
    }

    pub fn background_swap_pending(&self) -> bool {
        self.background_swap_pending
    }

    pub fn layer(&self, layer: SceneLayer) -> &WorldSceneLayerTarget {
        match layer {
            SceneLayer::Water => &self.water,
            SceneLayer::BackWater => &self.back_water,
            SceneLayer::Tile => &self.tile,
            SceneLayer::Tile2 => &self.tile2,
            SceneLayer::Wall => &self.wall,
            SceneLayer::Background => &self.background,
            SceneLayer::BackgroundSwap => &self.background_swap,
        }
    }

    pub fn layer_mut(&mut self, layer: SceneLayer) -> &mut WorldSceneLayerTarget {
        match layer {
            SceneLayer::Water => &mut self.water,
            SceneLayer::BackWater => &mut self.back_water,
            SceneLayer::Tile => &mut self.tile,
            SceneLayer::Tile2 => &mut self.tile2,
            SceneLayer::Wall => &mut self.wall,
            SceneLayer::Background => &mut self.background,
            SceneLayer::BackgroundSwap => &mut self.background_swap,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---- InitTargets layout math (Main.cs:59794-59808) ----

    #[test]
    fn layout_1080p_hidef_pads_by_192() {
        // num = min(1920,1920) = 1920; 1920+384 = 2304 <= 4096 → osr 192.
        let l = init_target_layout((1920, 1080), true, false, RENDER_TARGET_MAX_HIDEF);
        assert_eq!(l.layer_size, (2304, 1464));
        assert_eq!(l.offscreen_range, 192);
        assert_eq!(l.screen_size, (1920, 1080));
    }

    #[test]
    fn layout_reach_shrinks_the_offscreen_range() {
        // Main.cs:59803-59806: 1920+384 > 2048 → osr = (2048-1920)/2 = 64.
        let l = init_target_layout((1920, 1080), false, false, RENDER_TARGET_MAX_REACH);
        assert_eq!(l.offscreen_range, 64);
        assert_eq!(l.layer_size, (2048, 1208));
    }

    #[test]
    fn layout_small_window_keeps_192() {
        let l = init_target_layout((1280, 720), true, false, RENDER_TARGET_MAX_HIDEF);
        assert_eq!(l.layer_size, (1664, 1104));
        assert_eq!(l.offscreen_range, 192);
    }

    #[test]
    fn layout_clamps_both_axes_with_the_x_cap() {
        // Main.cs:59794-59801: val = MaxWorldViewSize.X clamps HEIGHT too —
        // a 2160-tall backbuffer clamps to 1920 without wide-screen.
        let l = init_target_layout((3840, 2160), true, false, RENDER_TARGET_MAX_HIDEF);
        assert_eq!(l.layer_size, (1920 + 384, 1920 + 384));
        assert_eq!(l.screen_size, (3840, 2160));
    }

    #[test]
    fn layout_wide_hidef_raises_the_cap_to_4096() {
        // Main.cs:59796-59799: SupportWideScreen && HiDef → val = 4096;
        // 3840+384 > 4096 → osr = (4096-3840)/2 = 128.
        let l = init_target_layout((3840, 2160), true, true, RENDER_TARGET_MAX_HIDEF);
        assert_eq!(l.offscreen_range, 128);
        assert_eq!(l.layer_size, (4096, 2416));
        // Wide-screen without HiDef keeps the 1920 cap (:59796).
        let r = init_target_layout((3840, 2160), false, true, RENDER_TARGET_MAX_REACH);
        assert_eq!(r.layer_size, (2048, 2048));
    }

    // ---- IsPartiallyOffscreen (WorldSceneLayerTarget.cs:17-34) ----

    #[test]
    fn zero_position_is_always_offscreen() {
        assert!(is_partially_offscreen(
            [0.0, 0.0],
            [2304.0, 1464.0],
            [1152.0, 732.0],
            [1920.0, 1080.0]
        ));
    }

    #[test]
    fn centred_target_is_onscreen_and_the_boundary_is_strict() {
        // position = centre - size/2 → d = 0; margin = (2304-1920)/2 = 192.
        let pos = [100.0, 100.0];
        let size = [2304.0, 1464.0];
        let centre = [pos[0] + size[0] / 2.0, pos[1] + size[1] / 2.0];
        let scaled = [1920.0, 1080.0];
        assert!(!is_partially_offscreen(pos, size, centre, scaled));
        // Exactly at the margin: `>` is strict (WorldSceneLayerTarget.cs:28-30).
        assert!(!is_partially_offscreen(
            pos,
            size,
            [centre[0] + 192.0, centre[1]],
            scaled
        ));
        // One texel past it: offscreen.
        assert!(is_partially_offscreen(
            pos,
            size,
            [centre[0] + 193.0, centre[1]],
            scaled
        ));
        // Y axis alone triggers too (:30).
        assert!(is_partially_offscreen(
            pos,
            size,
            [centre[0], centre[1] + 193.0],
            scaled
        ));
    }

    // ---- UpdateContent camera override (WorldSceneLayerTarget.cs:43-64) ----

    #[test]
    fn layer_camera_rounds_bankers_and_resets_zoom() {
        // Utils.Round is Math.Round — banker's rounding (Utils.cs:112-115).
        // WorldSceneLayerTarget.cs:49-57: screen = 2304x1464 minus osr 192 on
        // every side → 1920x1080; centre (1000.5, 2000.5) - (960, 540) =
        // (40.5, 1460.5) → round-ties-even (40, 1460); position =
        // (40-192, 1460-192). Drives the production helper that update_content
        // installs (the GPU test covers update_content wiring).
        let (camera, position) = layer_camera_override([1000.5, 2000.5], (2304, 1464), 192);
        assert_eq!(camera.screen_size, [1920.0, 1080.0]);
        assert_eq!(camera.screen_position, [40.0, 1460.0]);
        assert_eq!(camera.zoom, 1.0);
        assert_eq!(position, [-152.0, 1268.0]);
    }

    // ---- RenderToTargets scheduling (Main.cs:58886-58936) ----

    fn plan(count: i32, now: bool, off: &[SceneLayer]) -> Vec<LayerUpdate> {
        render_to_targets_plan(
            true,
            now,
            count,
            false,
            |l| off.contains(&l),
            || off.contains(&SceneLayer::Background),
        )
    }

    #[test]
    fn phase_arms_refresh_one_group_each() {
        use LayerUpdate::Render as R;
        assert_eq!(plan(1, false, &[]), vec![R(SceneLayer::Water)]);
        assert_eq!(
            plan(2, false, &[]),
            vec![R(SceneLayer::BackWater), R(SceneLayer::BackgroundSwap)]
        );
        assert_eq!(
            plan(3, false, &[]),
            vec![
                // Main.cs:59685 — RenderWallsAndBlacks applies the pending
                // swap first (no-op when unset).
                LayerUpdate::ApplyBackgroundSwap,
                R(SceneLayer::Wall),
                R(SceneLayer::Tile),
                R(SceneLayer::Tile2)
            ]
        );
        // renderCount 99 (Main.cs:63548/63551): no phase arm fires.
        assert_eq!(plan(99, false, &[]), vec![]);
        // renderNow takes the FIRST arm only — the else-if chain (:58892-58907).
        assert_eq!(plan(2, true, &[]), vec![R(SceneLayer::Water)]);
    }

    #[test]
    fn render_false_skips_everything() {
        // Main.cs:58888-58891.
        assert!(render_to_targets_plan(false, true, 1, false, |_| true, || true).is_empty());
    }

    #[test]
    fn partial_offscreen_rerenders_in_the_fixed_order() {
        use LayerUpdate::Render as R;
        // All layers offscreen, phase 3: the phase group first, then the
        // offscreen order tile, tile2, backWater, background(swap+recheck),
        // wall, water (Main.cs:58908-58935). Every wall render carries the
        // RenderWallsAndBlacks swap-first step (Main.cs:59685).
        let all = [
            SceneLayer::Water,
            SceneLayer::BackWater,
            SceneLayer::Tile,
            SceneLayer::Tile2,
            SceneLayer::Wall,
            SceneLayer::Background,
        ];
        assert_eq!(
            plan(3, false, &all),
            vec![
                LayerUpdate::ApplyBackgroundSwap,
                R(SceneLayer::Wall),
                R(SceneLayer::Tile),
                R(SceneLayer::Tile2),
                R(SceneLayer::Tile),
                R(SceneLayer::Tile2),
                R(SceneLayer::BackWater),
                LayerUpdate::ApplyBackgroundSwap,
                R(SceneLayer::Background),
                LayerUpdate::ApplyBackgroundSwap,
                R(SceneLayer::Wall),
                R(SceneLayer::Water),
            ]
        );
    }

    #[test]
    fn background_swap_can_cancel_the_rerender() {
        // Main.cs:58920-58927: the swap applies first; if the swapped-in
        // target is NOT offscreen the re-render is skipped.
        let p = render_to_targets_plan(
            true,
            false,
            99,
            false,
            |l| l == SceneLayer::Background,
            || false,
        );
        assert_eq!(p, vec![LayerUpdate::ApplyBackgroundSwap]);
    }

    #[test]
    fn phase3_pending_swap_precedes_the_background_test() {
        use LayerUpdate::Render as R;
        // RenderWallsAndBlacks applies the pending swap (Main.cs:59685)
        // BEFORE the backgroundTarget.IsPartiallyOffscreen test (:58920):
        // the test sees the swapped-in target, not the pre-swap one.
        // Pre-swap target offscreen, post-swap onscreen → no background render.
        assert_eq!(
            render_to_targets_plan(true, false, 3, true, |l| l == SceneLayer::Background, || false),
            vec![
                LayerUpdate::ApplyBackgroundSwap,
                R(SceneLayer::Wall),
                R(SceneLayer::Tile),
                R(SceneLayer::Tile2),
            ]
        );
        // Pre-swap onscreen, post-swap offscreen → the background rerenders.
        assert_eq!(
            render_to_targets_plan(true, false, 3, true, |_| false, || true),
            vec![
                LayerUpdate::ApplyBackgroundSwap,
                R(SceneLayer::Wall),
                R(SceneLayer::Tile),
                R(SceneLayer::Tile2),
                LayerUpdate::ApplyBackgroundSwap,
                R(SceneLayer::Background),
            ]
        );
    }

    // ---- The skyTarget gate (Main.cs:63726-63732) ----

    #[test]
    fn sky_gate_needs_capture_and_the_target_path() {
        // can_capture, fg_sunlight, drawToScreen, mapFullscreen, fancyUI, notRetro
        assert!(sky_target_active(true, false, false, false, false, true));
        assert!(sky_target_active(false, true, false, false, false, true));
        // No capturable filter and no sunlight effects → no skyTarget.
        assert!(!sky_target_active(false, false, false, false, false, true));
        // Each veto alone kills it (:63727).
        assert!(!sky_target_active(true, false, true, false, false, true));
        assert!(!sky_target_active(true, false, false, true, false, true));
        assert!(!sky_target_active(true, false, false, false, true, true));
        assert!(!sky_target_active(true, false, false, false, false, false));
    }

    // ---- The drawToScreen/targetSet transition (Main.cs:63436-63451) ----

    #[test]
    fn target_transition_matches_the_dodraw_arms() {
        assert_eq!(target_transition(true, true), TargetTransition::Release);
        assert_eq!(target_transition(false, false), TargetTransition::Init);
        assert_eq!(target_transition(true, false), TargetTransition::Keep);
        assert_eq!(target_transition(false, true), TargetTransition::Keep);
    }

    // ---- The layer composite math (Main.cs:63901/63918/64013/65051/65085/65165) ----

    #[test]
    fn composite_position_is_position_minus_screen_position() {
        // Main.cs:63901/64013/65051/65085/65165: every non-background layer
        // draws at `Position - screenPosition`, no parallax term.
        for layer in [
            SceneLayer::Water,
            SceneLayer::BackWater,
            SceneLayer::Tile,
            SceneLayer::Tile2,
            SceneLayer::Wall,
        ] {
            assert_eq!(
                layer_composite_position(
                    layer,
                    [100.0, 200.0],
                    (2304, 1464),
                    [40.0, 60.0],
                    [1000.0, 800.0],
                    0.5,
                ),
                [60.0, 140.0],
                "{layer:?}"
            );
        }
    }

    #[test]
    fn background_composite_adds_the_cave_parallax_x_shift() {
        // Main.cs:63918: vector2 = (Position + Size/2 - Camera.Center) *
        // (caveParallax - 1, 0). Position (100,200), size 2304x1464 → centre
        // (1252,932); camera centre (1000,800) → delta (252,132); parallax
        // 0.5 → shift (252 * -0.5, 0) = (-126, 0). Base (60,140) → (-66,140).
        assert_eq!(
            layer_composite_position(
                SceneLayer::Background,
                [100.0, 200.0],
                (2304, 1464),
                [40.0, 60.0],
                [1000.0, 800.0],
                0.5,
            ),
            [-66.0, 140.0]
        );
        // caveParallax == 1 → the shift vanishes (the surface case).
        assert_eq!(
            layer_composite_position(
                SceneLayer::Background,
                [100.0, 200.0],
                (2304, 1464),
                [40.0, 60.0],
                [1000.0, 800.0],
                1.0,
            ),
            [60.0, 140.0]
        );
    }

    // ---- GPU layout tests (headless; skip without an adapter) ----

    #[test]
    fn gpu_family_sizes_match_the_layout() {
        let Some((device, _queue)) = crate::test_gpu::headless() else {
            return;
        };
        let format = wgpu::TextureFormat::Bgra8UnormSrgb;
        let f = RenderTargetFamily::init(
            &device,
            format,
            (1280, 720),
            true,
            false,
            RENDER_TARGET_MAX_HIDEF,
        );
        // InitTargets: every world layer is the padded size (:59814-59820),
        // every screen target the raw backbuffer (:59821-59823).
        for layer in [
            SceneLayer::Water,
            SceneLayer::BackWater,
            SceneLayer::Tile,
            SceneLayer::Tile2,
            SceneLayer::Wall,
            SceneLayer::Background,
            SceneLayer::BackgroundSwap,
        ] {
            assert_eq!(f.layer(layer).size(), (1664, 1104), "{layer:?}");
            assert_eq!(f.layer(layer).position(), [0.0, 0.0]);
            // A never-rendered layer is partially offscreen (:21-24).
            assert!(f
                .layer(layer)
                .is_partially_offscreen([832.0, 552.0], [1280.0, 720.0]));
        }
        for t in [&f.sky, &f.screen, &f.screen_swap] {
            let s = t.texture().size();
            assert_eq!((s.width, s.height), (1280, 720));
        }
    }

    #[test]
    fn gpu_update_content_positions_and_clears() {
        let Some((device, queue)) = crate::test_gpu::headless() else {
            return;
        };
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let mut layer = WorldSceneLayerTarget::new(&device, format, 1664, 1104, "test-layer");
        let mut seen = None;
        layer.update_content(&device, &queue, [832.5, 552.5], 192, |_view, cam| {
            seen = Some(cam);
        });
        // Override size 1280x720; centre - size/2 = (192.5, 192.5) →
        // banker's round (192, 192); position = (192-192, 192-192) = (0, 0)
        // — the zero-position quirk (IsPartiallyOffscreen :21-24) applies.
        let cam = seen.expect("callback ran");
        assert_eq!(cam.screen_size, [1280.0, 720.0]);
        assert_eq!(cam.zoom, 1.0);
        assert_eq!(cam.screen_position, [192.0, 192.0]);
        assert_eq!(layer.position(), [0.0, 0.0]);
        // The clear ran: read the top-left texel back — transparent.
        let px = crate::test_gpu::read_texture(&device, &queue, layer.texture(), (1, 1), 4);
        assert_eq!(px, vec![0, 0, 0, 0]);
        // A second update at a shifted centre records the new position.
        layer.update_content(&device, &queue, [900.0, 600.0], 192, |_, _| {});
        assert_eq!(layer.position(), [260.0 - 192.0, 240.0 - 192.0]);
    }

    #[test]
    fn gpu_background_swap_exchanges_the_targets() {
        let Some((device, queue)) = crate::test_gpu::headless() else {
            return;
        };
        let format = wgpu::TextureFormat::Bgra8UnormSrgb;
        let mut f = RenderTargetFamily::init(
            &device,
            format,
            (1280, 720),
            true,
            false,
            RENDER_TARGET_MAX_HIDEF,
        );
        // Mark the two targets with distinct positions (the layer's own
        // identity marker — `_position`, WorldSceneLayerTarget.cs:57).
        f.background
            .update_content(&device, &queue, [900.0, 600.0], 192, |_, _| {});
        f.background_swap
            .update_content(&device, &queue, [1000.0, 700.0], 192, |_, _| {});
        let bg = f.background.position();
        let swap = f.background_swap.position();
        assert_ne!(bg, swap);
        // No pending flag → no swap (Main.cs:59676).
        f.apply_pending_background_target_swap();
        assert_eq!(f.background.position(), bg);
        // Phase-2 arm marks it pending (:58900), then the swap exchanges
        // and clears the flag (:59674-59681).
        f.mark_background_swap_pending();
        f.apply_pending_background_target_swap();
        assert_eq!(f.background.position(), swap);
        assert_eq!(f.background_swap.position(), bg);
        assert!(!f.background_swap_pending());
        // Idempotent once cleared.
        f.apply_pending_background_target_swap();
        assert_eq!(f.background.position(), swap);
    }

    #[test]
    fn gpu_ensure_reinits_only_on_size_change() {
        let Some((device, queue)) = crate::test_gpu::headless() else {
            return;
        };
        let format = wgpu::TextureFormat::Bgra8UnormSrgb;
        let mut slot: Option<RenderTargetFamily> = None;
        RenderTargetFamily::ensure(
            &mut slot,
            &device,
            format,
            (1280, 720),
            true,
            false,
            RENDER_TARGET_MAX_HIDEF,
        );
        // Mark the family with a layer position; a kept family preserves it.
        slot.as_mut().unwrap().water.update_content(
            &device,
            &queue,
            [900.0, 600.0],
            192,
            |_, _| {},
        );
        let marker = slot.as_ref().unwrap().water.position();
        // Same size → kept (EnsureRenderTargetContent's null/lost check).
        RenderTargetFamily::ensure(
            &mut slot,
            &device,
            format,
            (1280, 720),
            true,
            false,
            RENDER_TARGET_MAX_HIDEF,
        );
        assert_eq!(slot.as_ref().unwrap().water.position(), marker);
        // Resize → re-init (fresh targets, zero positions).
        RenderTargetFamily::ensure(
            &mut slot,
            &device,
            format,
            (1600, 900),
            true,
            false,
            RENDER_TARGET_MAX_HIDEF,
        );
        let f = slot.as_ref().unwrap();
        assert_eq!(f.water.position(), [0.0, 0.0]);
        assert_eq!(f.layout.screen_size, (1600, 900));
        assert_eq!(f.layout.layer_size, (1984, 1284));
    }

    // ---- The RenderToTargets executor (Main.cs:58886-58936), GPU ----

    /// A family whose every layer sits far from the camera (all partially
    /// offscreen), so the offscreen arms all fire.
    fn offscreen_family(device: &wgpu::Device, queue: &wgpu::Queue) -> RenderTargetFamily {
        let mut f = RenderTargetFamily::init(
            device,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            (1280, 720),
            true,
            false,
            RENDER_TARGET_MAX_HIDEF,
        );
        // Park every layer at a position far from the test camera centre so
        // IsPartiallyOffscreen is true for all seven. The two background
        // targets get DISTINCT parks so the swap tests can observe the
        // exchange (Main.cs:59678 Utils.Swap): backgroundSwap sits 120 px
        // off — still on-screen at the phase/wall camera [100000,100000]
        // (120 <= (1664-1280)/2 = 192 margin), still far offscreen at the
        // recheck camera [0,0].
        for layer in [
            SceneLayer::Water,
            SceneLayer::BackWater,
            SceneLayer::Tile,
            SceneLayer::Tile2,
            SceneLayer::Wall,
            SceneLayer::Background,
        ] {
            f.layer_mut(layer)
                .update_content(device, queue, [100000.0, 100000.0], 192, |_, _| {});
        }
        f.background_swap
            .update_content(device, queue, [100120.0, 100120.0], 192, |_, _| {});
        f
    }

    #[test]
    fn gpu_executor_phase_arms_render_the_right_layers() {
        let Some((device, queue)) = crate::test_gpu::headless() else {
            return;
        };
        // Phase 1 → water only; the camera sits ON the parked layers so no
        // offscreen arm fires (centre 100000,100000 matches their position).
        let mut f = offscreen_family(&device, &queue);
        let mut seen = Vec::new();
        render_to_targets(
            &mut f,
            &device,
            &queue,
            true,
            false,
            1,
            [100000.0, 100000.0],
            [1280.0, 720.0],
            |layer, _view, _cam| seen.push(layer),
        );
        assert_eq!(seen, vec![SceneLayer::Water]);
        // Phase 2 → backWater + backgroundSwap, and the pending flag arms.
        let mut f = offscreen_family(&device, &queue);
        let mut seen = Vec::new();
        render_to_targets(
            &mut f,
            &device,
            &queue,
            true,
            false,
            2,
            [100000.0, 100000.0],
            [1280.0, 720.0],
            |layer, _view, _cam| seen.push(layer),
        );
        assert_eq!(
            seen,
            vec![SceneLayer::BackWater, SceneLayer::BackgroundSwap]
        );
        assert!(f.background_swap_pending());
        // Phase 3 → wall + tile + tile2.
        let mut f = offscreen_family(&device, &queue);
        let mut seen = Vec::new();
        render_to_targets(
            &mut f,
            &device,
            &queue,
            true,
            false,
            3,
            [100000.0, 100000.0],
            [1280.0, 720.0],
            |layer, _view, _cam| seen.push(layer),
        );
        assert_eq!(
            seen,
            vec![SceneLayer::Wall, SceneLayer::Tile, SceneLayer::Tile2]
        );
    }

    #[test]
    fn gpu_executor_render_false_is_a_noop() {
        let Some((device, queue)) = crate::test_gpu::headless() else {
            return;
        };
        let mut f = offscreen_family(&device, &queue);
        let before = f.water.position();
        let mut seen = Vec::new();
        render_to_targets(
            &mut f,
            &device,
            &queue,
            false,
            true,
            1,
            [0.0, 0.0],
            [1280.0, 720.0],
            |layer, _view, _cam| seen.push(layer),
        );
        assert!(seen.is_empty());
        assert_eq!(f.water.position(), before);
    }

    #[test]
    fn gpu_executor_offscreen_order_and_background_swap_recheck() {
        let Some((device, queue)) = crate::test_gpu::headless() else {
            return;
        };
        // All layers offscreen, renderCount 99 (no phase arm). The order is
        // tile, tile2, backWater, background(swap+recheck), wall, water.
        let mut f = offscreen_family(&device, &queue);
        // Arm a pending swap so the background arm's apply exchanges targets.
        f.mark_background_swap_pending();
        let bg_before = f.background.position();
        let swap_before = f.background_swap.position();
        // Distinct parks: without a real exchange the assertions below
        // cannot hold (bg_before stays in background_swap).
        assert_ne!(bg_before, swap_before);
        let mut seen = Vec::new();
        render_to_targets(
            &mut f,
            &device,
            &queue,
            true,
            false,
            99,
            [0.0, 0.0],
            [1280.0, 720.0],
            |layer, _view, _cam| seen.push(layer),
        );
        assert_eq!(
            seen,
            vec![
                SceneLayer::Tile,
                SceneLayer::Tile2,
                SceneLayer::BackWater,
                SceneLayer::Background,
                SceneLayer::Wall,
                SceneLayer::Water,
            ]
        );
        // The pending swap applied, then Main.cs:58922-58926 re-checked and
        // re-rendered the swapped-in background (it was still offscreen), so
        // its position is the render position - the same one water gets from
        // the identical camera/osr (proving the re-render happened).
        assert_eq!(f.background.position(), f.water.position());
        assert_ne!(f.background.position(), swap_before);
        assert!(!f.background_swap_pending());
        // (bg_before is now in background_swap, which is not re-rendered.)
        assert_eq!(f.background_swap.position(), bg_before);
    }

    #[test]
    fn gpu_executor_wall_render_applies_the_pending_swap() {
        let Some((device, queue)) = crate::test_gpu::headless() else {
            return;
        };
        // RenderWallsAndBlacks applies the pending swap FIRST (Main.cs:59685).
        // Phase 3 with a pending swap: the wall render exchanges the targets.
        let mut f = offscreen_family(&device, &queue);
        f.mark_background_swap_pending();
        let bg_before = f.background.position();
        let swap_before = f.background_swap.position();
        // Distinct parks (both on-screen at [100000,100000]) → the swap is
        // observable, not an identity.
        assert_ne!(bg_before, swap_before);
        render_to_targets(
            &mut f,
            &device,
            &queue,
            true,
            false,
            3,
            [100000.0, 100000.0],
            [1280.0, 720.0],
            |_layer, _view, _cam| {},
        );
        assert_eq!(f.background.position(), swap_before);
        assert_eq!(f.background_swap.position(), bg_before);
        assert!(!f.background_swap_pending());
    }

    #[test]
    fn gpu_sky_target_clear_reads_back_transparent() {
        let Some((device, queue)) = crate::test_gpu::headless() else {
            return;
        };
        let sky = ScreenTarget::new(
            &device,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            64,
            64,
            "sky-test",
        );
        sky.clear_transparent(&device, &queue);
        let px = crate::test_gpu::read_texture(&device, &queue, sky.texture(), (1, 1), 4);
        assert_eq!(px, vec![0, 0, 0, 0]);
    }

    // ---- A07-0137 / A07-0275: InitTargets fallback + EnsureRenderTargetContent ----

    #[test]
    fn a07_0137_target_layout_fits_device_limit() {
        // 1080p HiDef (SupportWideScreen=false): 1920+384 x 1080+384.
        let hd = init_target_layout((1920, 1080), true, false, RENDER_TARGET_MAX_HIDEF);
        assert_eq!(hd.layer_size, (2304, 1464));
        assert!(target_layout_fits(&hd, 4096));
        assert!(target_layout_fits(&hd, 2304));
        // A 2048-limit adapter cannot hold the 2304-wide world layers.
        assert!(!target_layout_fits(&hd, 2048));
        // The capture family: 2048x2048 layers, offScreenRange shrunk to 0.
        let cap = init_target_layout((2048, 2048), true, true, RENDER_TARGET_MAX_REACH);
        assert_eq!(cap.layer_size, (2048, 2048));
        assert_eq!(cap.screen_size, (2048, 2048));
        assert!(target_layout_fits(&cap, 2048));
        assert!(!target_layout_fits(&cap, 2047));
    }

    #[test]
    fn a07_0137_ensure_degrades_instead_of_aborting_on_oversized_targets() {
        let Some((device, _queue)) = crate::test_gpu::headless() else {
            return;
        };
        let format = wgpu::TextureFormat::Bgra8UnormSrgb;
        let max_dim = device.limits().max_texture_dimension_2d;
        let over = max_dim.saturating_add(1);
        let mut slot: Option<RenderTargetFamily> = None;
        // Oversized backbuffer → the screen targets do not fit: ensure reports
        // the failure (the caller takes the Main.cs:59830-59842 catch arm)
        // and no family is allocated.
        assert!(!RenderTargetFamily::ensure(
            &mut slot,
            &device,
            format,
            (over, 720),
            true,
            false,
            RENDER_TARGET_MAX_HIDEF,
        ));
        assert!(slot.is_none());
        // A fitting layout still allocates.
        assert!(RenderTargetFamily::ensure(
            &mut slot,
            &device,
            format,
            (1280, 720),
            true,
            false,
            RENDER_TARGET_MAX_HIDEF,
        ));
        assert!(slot.is_some());
        // A later oversized resize drops the old family (ReleaseTargets in
        // the catch arm) and reports the failure.
        assert!(!RenderTargetFamily::ensure(
            &mut slot,
            &device,
            format,
            (over, 720),
            true,
            false,
            RENDER_TARGET_MAX_HIDEF,
        ));
        assert!(slot.is_none());
    }

    #[test]
    fn a07_0275_profile_change_at_same_backbuffer_changes_layout() {
        // Same backbuffer + same profile → identical layout (family kept).
        let base = init_target_layout((1700, 300), true, false, RENDER_TARGET_MAX_HIDEF);
        assert_eq!(
            base,
            init_target_layout((1700, 300), true, false, RENDER_TARGET_MAX_HIDEF)
        );
        // Reach cap 2048 vs HiDef 4096: offScreenRange shrinks 192 → 174.
        let reach = init_target_layout((1700, 300), true, false, RENDER_TARGET_MAX_REACH);
        assert_eq!(reach.layer_size, (2048, 648));
        assert_ne!(base, reach);
        // SupportWideScreen raises the view cap to 4096 on HiDef.
        let narrow = init_target_layout((2560, 1440), true, false, RENDER_TARGET_MAX_HIDEF);
        let wide = init_target_layout((2560, 1440), true, true, RENDER_TARGET_MAX_HIDEF);
        assert_eq!(narrow.layer_size, (2304, 1824));
        assert_eq!(wide.layer_size, (2944, 1824));
        assert_ne!(narrow, wide);
    }

    #[test]
    fn a07_0275_ensure_reinits_on_profile_change_same_backbuffer() {
        let Some((device, queue)) = crate::test_gpu::headless() else {
            return;
        };
        let format = wgpu::TextureFormat::Bgra8UnormSrgb;
        let mut slot: Option<RenderTargetFamily> = None;
        assert!(RenderTargetFamily::ensure(
            &mut slot,
            &device,
            format,
            (1700, 300),
            true,
            false,
            RENDER_TARGET_MAX_HIDEF,
        ));
        slot.as_mut().unwrap().water.update_content(
            &device,
            &queue,
            [900.0, 600.0],
            192,
            |_, _| {},
        );
        let marker = slot.as_ref().unwrap().water.position();
        assert_eq!(slot.as_ref().unwrap().layout.layer_size, (2084, 684));
        // Same backbuffer + same profile → kept (marker survives).
        assert!(RenderTargetFamily::ensure(
            &mut slot,
            &device,
            format,
            (1700, 300),
            true,
            false,
            RENDER_TARGET_MAX_HIDEF,
        ));
        assert_eq!(slot.as_ref().unwrap().water.position(), marker);
        // Same backbuffer, Reach cap instead of HiDef → stale via the layout
        // comparison → InitTargets again (fresh layers + shrunk layout).
        assert!(RenderTargetFamily::ensure(
            &mut slot,
            &device,
            format,
            (1700, 300),
            true,
            false,
            RENDER_TARGET_MAX_REACH,
        ));
        let f = slot.as_ref().unwrap();
        assert_eq!(f.water.position(), [0.0, 0.0]);
        assert_eq!(f.layout.layer_size, (2048, 648));
        assert_eq!(f.layout.offscreen_range, 174);
    }

    /// C0675 (AUDIT-5): on the TR_LAYER_TARGETS executor each layer's clear
    /// shares ONE CommandEncoder/queue.submit per frame (`clear_targets_batched`)
    /// instead of a separate `layer-clear` submit per `UpdateContent`; the
    /// per-layer render callback runs against the pre-cleared target via
    /// `update_content_cleared` (LoadOp::Load inside the renderer).
    #[test]
    fn a5_c0675_layer_clears_are_batched_into_one_submit() {
        let src = include_str!("targets.rs").replace("\r\n", "\n");
        let start = src
            .find("fn clear_targets_batched(")
            .expect("clear_targets_batched exists");
        let rest = &src[start..];
        let end = rest.find("\n}\n").expect("clear_targets_batched end");
        let body = &rest[..end];
        assert_eq!(
            body.matches("create_command_encoder(").count(),
            1,
            "all batched clears share one encoder"
        );
        assert_eq!(
            body.matches("queue.submit(").count(),
            1,
            "all batched clears share one submit"
        );
        let ordered_at = src
            .find("fn render_to_targets_ordered(")
            .expect("render_to_targets_ordered exists");
        let ordered_rest = &src[ordered_at..];
        let ordered_end = ordered_rest.find("\n}\n").expect("ordered end");
        let ordered = &ordered_rest[..ordered_end];
        assert!(ordered.contains("clear_targets_batched("));
        assert!(ordered.contains("update_content_cleared("));
        // GPU proof: a red-painted water target comes back transparent after
        // the executor's callback (which itself draws nothing) because the
        // batched clear ran.
        let Some((device, queue)) = crate::test_gpu::headless() else {
            return;
        };
        let mut f = RenderTargetFamily::init(
            &device,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            (1280, 720),
            true,
            false,
            RENDER_TARGET_MAX_HIDEF,
        );
        {
            let mut encoder =
                device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("fill-red"),
                });
            {
                let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("fill-red-pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: f.water.view(),
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::RED),
                            store: wgpu::StoreOp::Store,
                        },
                        depth_slice: None,
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
            }
            queue.submit(Some(encoder.finish()));
        }
        let painted = crate::test_gpu::read_texture(&device, &queue, f.water.texture(), (1, 1), 4);
        assert_ne!(painted[0], 0, "water target seeded red");
        let mut seen = Vec::new();
        render_to_targets(
            &mut f,
            &device,
            &queue,
            true,
            false,
            1,
            [100000.0, 100000.0],
            [1280.0, 720.0],
            |layer, _view, _cam| seen.push(layer),
        );
        assert!(seen.contains(&SceneLayer::Water));
        let px = crate::test_gpu::read_texture(&device, &queue, f.water.texture(), (1, 1), 4);
        assert_eq!(
            px,
            vec![0, 0, 0, 0],
            "the batched clear ran before the layer callback"
        );
    }
}
