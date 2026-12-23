//! The layer-target COMPOSITE half (S1-G-13 consumers): drawing a cached
//! render target through the sprite pipeline — the six `Main.DoDraw`
//! composite sites' `spriteBatch.Draw(target.Texture, Position -
//! screenPosition [+ parallax], Color.White)` (`Main.cs:63901` backWater /
//! `:63919` background / `:64013` water / `:65051` tile / `:65085` tile2 /
//! `:65165` wall) and `FilterManager.EndCapture`'s skyTarget/screenTarget
//! merge (`FilterManager.cs:148-151`).
//!
//! The C# draws a `RenderTarget2D` like any other texture through the same
//! `SpriteBatch`: the full target at uv 0..1 under `DefaultSamplerState`
//! (`PointClamp`, `Main.cs:2988-2990`), with no half-texel inset. The port's
//! sprite pipeline samples ONE atlas, so a target composite rides the
//! map-texture precedent (`ensure_map_texture`): a bind group over the
//! target's view + the compositor's own globals buffer (texel zero, so the
//! vertex stage keeps XNA's uv 0..1), drawn through the same pipelines with
//! one full-size instance. The compositor keeps one globals buffer and caches
//! the bind groups per `(view, sampler)` pair, so the per-frame composites
//! reuse them instead of rebuilding per draw.
//!
//! The consumers ride `TR_LAYER_TARGETS` in the App (ANALYSIS "The
//! render-target family (S1-G-13)"); this module is pure mechanism — no
//! frame path changes by its existence.

use crate::gpu::Gpu;
use crate::sprite::{Globals, SpriteInstance, SpriteRenderer};

/// The target-composite state: the one-instance scratch buffer (uv 0..1,
/// white, no rot/paint/dye, atlas layer, no clip, alpha blend baked in; only
/// the destination pos/size move per draw), the reusable globals uniform
/// buffer, and the bind groups built over it, cached per bound resource.
pub struct TargetCompositor {
    instance_buf: wgpu::Buffer,
    globals_buf: wgpu::Buffer,
    /// Bind groups keyed by the `mk_bind` inputs (target view + sampler +
    /// the renderer's layout/dye/font). The six layer composites cycle
    /// through their target views every frame, so every target keeps a slot;
    /// a resize creates new views and the cap evicts the stale set.
    binds: Vec<CachedBind>,
}

/// One cached target bind group plus the resource identities it was built
/// from (wgpu handles compare by their internal resource id, so a recreated
/// view never aliases an old cache slot).
struct CachedBind {
    view: wgpu::TextureView,
    sampler: wgpu::Sampler,
    bgl: wgpu::BindGroupLayout,
    dye: wgpu::Buffer,
    font: wgpu::TextureView,
    bind: wgpu::BindGroup,
}

/// Upper bound on cached target bind groups: the frame compositor needs the
/// six layer targets (+ `skyTarget` when a filter pass is active), the
/// capture compositor adds its framebuffer draw. Past this the targets were
/// recreated by a resize — drop the cache so the old views are released.
const MAX_CACHED_BINDS: usize = 8;

/// The one baked composite instance: a full quad over uv 0..1 (XNA's
/// full-target `spriteBatch.Draw`), white, no rot/paint/dye, atlas layer 0,
/// no clip, alpha blend. Only the `pos`/`size` head is rewritten per draw.
fn composite_instance() -> SpriteInstance {
    SpriteInstance {
        pos: [0.0, 0.0],
        size: [0.0, 0.0],
        uv0: [0.0, 0.0],
        uv1: [1.0, 1.0],
        color: [1.0, 1.0, 1.0, 1.0],
        rot: 0.0,
        paint: 0.0,
        dye: 0,
        layer: 0,
        clip: crate::clip::NO_CLIP,
        blend: 0,
        corners: [[1.0; 4]; 4],
        sort: [0, 0],
    }
}

/// The composite pass globals. `texel` is ZERO on purpose: `sprite.wgsl`'s
/// vertex stage insets every non-font instance by `globals.texel * 0.5`
/// (`sprite.wgsl:134-136`), while XNA draws the target at uv 0..1 with no
/// inset (`spriteBatch.Draw(target.Texture, ..., Color.White)` under
/// `DefaultSamplerState = PointClamp`, `Main.cs:2988-2990`, `:65050-65051`).
/// Aberration is zero too, so the fragment stage's only other `texel` use
/// (`sprite.wgsl:334`) is inert.
fn composite_globals(screen: [f32; 2], cam: [f32; 2], zoom: f32, time: f32) -> Globals {
    Globals {
        screen,
        cam,
        zoom,
        time,
        aberration: 0.0,
        _pad: 0.0,
        texel: [0.0, 0.0],
    }
}

/// C# `SpriteViewMatrix.Rebuild`'s zoom snap: `Round(zoom * 128) / 128`
/// (`SpriteViewMatrix.cs:149`, banker's rounding like `Utils.Round`).
fn composite_zoom(zoom: f32) -> f32 {
    (zoom * 128.0).round_ties_even() / 128.0
}

/// The layer-composite camera for the vertex stage's
/// `screen = (world - cam) * zoom + screen * 0.5`, matching XNA's
/// `GameViewMatrix.TransformationMatrix` (`SpriteViewMatrix.cs:149-156`):
/// `zoomq = Round(zoom * 128) / 128` and `translation = Round(screen/2 -
/// screen/(2*zoomq))`, so the matrix maps `q` to `(q - translation) * zoomq`
/// (zoom about the screen centre). Equating `(q - cam) * zoomq + screen/2`
/// gives `cam = translation + screen/(2*zoomq)` (about `screen/2`); the XNA
/// 1/256 px offset is omitted like the world range. A degenerate zero zoom
/// falls back to the caller's camera.
fn composite_cam(screen: [f32; 2], zoom: f32, camera: [f32; 2]) -> [f32; 2] {
    let z = composite_zoom(zoom);
    if z > 0.0 {
        let half = [screen[0] * 0.5, screen[1] * 0.5];
        let t = [
            (half[0] - half[0] / z).round_ties_even(),
            (half[1] - half[1] / z).round_ties_even(),
        ];
        [t[0] + half[0] / z, t[1] + half[1] / z]
    } else {
        camera
    }
}

impl TargetCompositor {
    pub fn new(device: &wgpu::Device) -> Self {
        use wgpu::util::DeviceExt;
        let instance_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("target-composite-instance"),
            contents: bytemuck::bytes_of(&composite_instance()),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        });
        let globals_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("target-composite-globals"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            instance_buf,
            globals_buf,
            binds: Vec::new(),
        }
    }
}

impl SpriteRenderer {
    /// The layer composite (`spriteBatch.Draw(target.Texture, position,
    /// Color.White)` — `Main.cs:63901` etc.) with an explicit load op and a
    /// caller-owned compositor (the frame keeps one across the six sites; the
    /// capture downscale clears its target first — `CaptureCamera.cs:196-197`).
    ///
    /// `position` is the site's destination — already the C# screen-relative
    /// `target.Position - screenPosition` (the caller computes it with
    /// [`crate::targets::layer_composite_position`]), so it is projected with
    /// the zoom about the screen centre (C# `GameViewMatrix`, not the world
    /// view centre); `camera` is the degenerate-zoom fallback, `screen` the
    /// backbuffer. The target's own size drives the quad; the uv range is
    /// XNA's 0..1 with no half-texel inset (`composite_globals`).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_target_with(
        &mut self,
        compositor: &mut TargetCompositor,
        gpu: &Gpu,
        dst: &wgpu::TextureView,
        view: &wgpu::TextureView,
        target_size: (u32, u32),
        position: [f32; 2],
        camera: [f32; 2],
        zoom: f32,
        screen: [f32; 2],
        time: f32,
        load: wgpu::LoadOp<wgpu::Color>,
    ) {
        let sampler = self.sampler.clone();
        self.draw_target_bound(
            compositor,
            gpu,
            &sampler,
            true,
            dst,
            view,
            target_size,
            position,
            camera,
            zoom,
            screen,
            time,
            load,
        );
    }

    /// [`Self::draw_target_with`] through the ANISOTROPIC clamp sampler:
    /// `CaptureCamera._downscaleSampleState = SamplerState.AnisotropicClamp`
    /// (`CaptureCamera.cs:107`) is the sampler of the capture's only
    /// downscale draw (`_spriteBatch.Begin(..., _downscaleSampleState, ...)`
    /// / `Draw(_frameBuffer, ...)`, `:198-199`) — the atlas `PointClamp`
    /// would alias the minified chunk.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_target_scaled_with(
        &mut self,
        compositor: &mut TargetCompositor,
        gpu: &Gpu,
        dst: &wgpu::TextureView,
        view: &wgpu::TextureView,
        target_size: (u32, u32),
        position: [f32; 2],
        camera: [f32; 2],
        zoom: f32,
        screen: [f32; 2],
        time: f32,
        load: wgpu::LoadOp<wgpu::Color>,
    ) {
        let sampler = self.anisotropic_sampler.clone();
        self.draw_target_bound(
            compositor,
            gpu,
            &sampler,
            false,
            dst,
            view,
            target_size,
            position,
            camera,
            zoom,
            screen,
            time,
            load,
        );
    }

    /// The shared target-composite body; `sampler` selects the atlas
    /// `PointClamp` ([`Self::draw_target_with`]) or the capture downscale's
    /// anisotropic clamp ([`Self::draw_target_scaled_with`]), and `game_view`
    /// selects the C# `GameViewMatrix` zoom-about-centre camera (layer
    /// composites) or the identity top-left anchored one (capture downscale,
    /// `CaptureCamera.cs:198-199`).
    #[allow(clippy::too_many_arguments)]
    fn draw_target_bound(
        &mut self,
        compositor: &mut TargetCompositor,
        gpu: &Gpu,
        sampler: &wgpu::Sampler,
        game_view: bool,
        dst: &wgpu::TextureView,
        view: &wgpu::TextureView,
        target_size: (u32, u32),
        position: [f32; 2],
        camera: [f32; 2],
        zoom: f32,
        screen: [f32; 2],
        time: f32,
        load: wgpu::LoadOp<wgpu::Color>,
    ) {
        let device = &gpu.device;
        let (zoom, cam) = if game_view {
            // The C# batch maps a drawn coordinate `q` through
            // `GameViewMatrix.TransformationMatrix` = `(q - translation) * zoomq`
            // with `zoomq = Round(zoom*128)/128` (`SpriteViewMatrix.cs:149`) and
            // `translation = Round(screen/2 - screen/(2*zoomq))` (`:150-151`),
            // so the zoom is about the screen centre: `(q - translation)*zoomq
            // = q*zoomq - (screen/2)*(zoomq - 1)`. The vertex stage's
            // `(world - cam) * zoomq + screen*0.5` reproduces that with
            // `cam = translation + screen/(2*zoomq)` ≈ `screen/2`
            // (`composite_cam`). `position` is already that screen-relative
            // `q`, so the world view centre here would subtract the camera a
            // second time and push the layer off-screen (`Main.cs:63901`).
            (
                composite_zoom(zoom),
                composite_cam(screen, zoom, camera),
            )
        } else {
            // `CaptureCamera.cs:198-199` draws the downscale under the identity
            // matrix: `[0, FB]` maps onto `[0, size]` (`zoom = size/FB`), which
            // needs the top-left anchored `cam = screen/(2*zoom)`.
            let cam = if zoom > 0.0 {
                [screen[0] * 0.5 / zoom, screen[1] * 0.5 / zoom]
            } else {
                camera
            };
            (zoom, cam)
        };
        gpu.queue.write_buffer(
            &compositor.globals_buf,
            0,
            bytemuck::bytes_of(&composite_globals(screen, cam, zoom, time)),
        );
        // Only the instance's pos/size head moves; the baked tail (uv,
        // white, layer 0, no clip, alpha blend) stays.
        gpu.queue.write_buffer(
            &compositor.instance_buf,
            0,
            bytemuck::bytes_of(&[
                position[0],
                position[1],
                target_size.0 as f32,
                target_size.1 as f32,
            ]),
        );
        // Reuse the cached bind group while the same target view, sampler and
        // renderer resources repeat (the six layer composites switch between
        // their target views every frame, so they all keep a slot).
        let hit = compositor.binds.iter().position(|b| {
            b.view == *view
                && b.sampler == *sampler
                && b.bgl == self.bgl
                && b.dye == self.dye_table
                && b.font == self.font_view
        });
        let slot = match hit {
            Some(i) => i,
            None => {
                if compositor.binds.len() >= MAX_CACHED_BINDS {
                    compositor.binds.clear();
                }
                let bind = Self::mk_bind(
                    device,
                    &self.bgl,
                    sampler,
                    &compositor.globals_buf,
                    view,
                    &self.dye_table,
                    &self.font_view,
                    "bg-target",
                );
                compositor.binds.push(CachedBind {
                    view: view.clone(),
                    sampler: sampler.clone(),
                    bgl: self.bgl.clone(),
                    dye: self.dye_table.clone(),
                    font: self.font_view.clone(),
                    bind,
                });
                compositor.binds.len() - 1
            }
        };
        let bind = &compositor.binds[slot].bind;
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("target-composite"),
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("target-composite-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: dst,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipelines[0]);
            pass.set_bind_group(0, bind, &[]);
            pass.set_vertex_buffer(0, compositor.instance_buf.slice(..));
            pass.draw(0..6, 0..1);
        }
        gpu.queue.submit(Some(encoder.finish()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn composite_globals_disable_the_half_texel_inset() {
        // XNA draws the full target at uv 0..1 under PointClamp
        // (`Main.cs:2988-2990`, `:65050-65051`); `sprite.wgsl:134-136`
        // insets non-font instances by `globals.texel * 0.5`, so a zero
        // texel is the XNA sampling phase.
        let g = composite_globals([1920.0, 1080.0], [960.0, 540.0], 1.0, 2.5);
        assert_eq!(g.texel, [0.0, 0.0]);
        assert_eq!(g.aberration, 0.0);
        assert_eq!(g.screen, [1920.0, 1080.0]);
        assert_eq!(g.cam, [960.0, 540.0]);
        assert_eq!(g.zoom, 1.0);
        assert_eq!(g.time, 2.5);
    }

    #[test]
    fn composite_instance_covers_the_full_target_uv_range() {
        // `spriteBatch.Draw(target.Texture, ...)` samples the whole target
        // (`Main.cs:65051`): uv0 0, uv1 1, white, flat, layer 0, no clip.
        let i = composite_instance();
        assert_eq!(i.uv0, [0.0, 0.0]);
        assert_eq!(i.uv1, [1.0, 1.0]);
        assert_eq!(i.color, [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(i.rot, 0.0);
        assert_eq!(i.paint, 0.0);
        assert_eq!(i.dye, 0);
        assert_eq!(i.layer, 0);
        assert_eq!(i.clip, crate::clip::NO_CLIP);
        assert_eq!(i.blend, 0);
        assert_eq!(i.corners, [[1.0; 4]; 4]);
        assert_eq!(i.sort, [0, 0]);
    }

    #[test]
    fn composite_cam_matches_xna_game_view_translation() {
        // SpriteViewMatrix.cs:149-156: zoomq = Round(zoom*128)/128,
        // translation = Round(screen/2 - screen/(2*zoomq)), matrix
        // (q - translation) * zoomq → the screen centre stays at screen/2.
        // zoom 1.5: translation = [320, 180], cam = translation + screen/(2*1.5)
        // = [960, 540] (the old screen/(2*zoom) = [640, 360] shifted the
        // composite by (screen/2)*(zoom - 1) = 480 px, 270 px vertically).
        let cam = composite_cam([1920.0, 1080.0], 1.5, [0.0, 0.0]);
        assert_eq!(cam, [960.0, 540.0]);
        // The centre q = [960, 540] projects onto itself through the shader's
        // `(q - cam) * zoom + screen * 0.5`.
        let half = [960.0f32, 540.0];
        let mapped = [
            (half[0] - cam[0]) * 1.5 + half[0],
            (half[1] - cam[1]) * 1.5 + half[1],
        ];
        assert!((mapped[0] - half[0]).abs() < 1e-3, "centre x -> {}", mapped[0]);
        assert!((mapped[1] - half[1]).abs() < 1e-3, "centre y -> {}", mapped[1]);
        assert_eq!(
            composite_cam([1920.0, 1080.0], 1.0, [0.0, 0.0]),
            [960.0, 540.0]
        );
        assert_eq!(
            composite_cam([1920.0, 1080.0], 0.0, [7.0, 9.0]),
            [7.0, 9.0]
        );
    }
}