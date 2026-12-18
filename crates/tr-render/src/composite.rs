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

/// The composite camera for the vertex stage's
/// `screen = (world - cam) * zoom + screen * 0.5`: XNA's
/// `GameViewMatrix.TransformationMatrix` translation
/// (`SpriteViewMatrix.cs:149-156`) is `cam = screen / (2 * zoom)`; a
/// degenerate zero zoom falls back to the caller's camera.
fn composite_cam(screen: [f32; 2], zoom: f32, camera: [f32; 2]) -> [f32; 2] {
    if zoom > 0.0 {
        [screen[0] * 0.5 / zoom, screen[1] * 0.5 / zoom]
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
    /// the half-screen origin at `zoom`, not with the world view centre;
    /// `camera` is the degenerate-zoom fallback, `screen` the backbuffer.
    /// The target's own size drives the quad; the uv range is XNA's 0..1 with
    /// no half-texel inset (`composite_globals`).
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

    /// [`Self::draw_target_with`] through the LINEAR clamp sampler:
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
        let sampler = self.linear_sampler.clone();
        self.draw_target_bound(
            compositor,
            gpu,
            &sampler,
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
    /// linear clamp ([`Self::draw_target_scaled_with`]).
    #[allow(clippy::too_many_arguments)]
    fn draw_target_bound(
        &mut self,
        compositor: &mut TargetCompositor,
        gpu: &Gpu,
        sampler: &wgpu::Sampler,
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
        // The C# batch maps a drawn coordinate `q` through
        // `GameViewMatrix.TransformationMatrix` = `(q - translation) * zoom`
        // with `translation = screen/2 - screen/(2*zoom)`
        // (`SpriteViewMatrix.cs:149-156`), i.e. a composite drawn at
        // `q = Position - screenPosition` lands at
        // `(q - screen/(2*zoom)) * zoom + screen/2` — exactly the vertex
        // stage's `(world - cam) * zoom + screen*0.5` with
        // `cam = screen/(2*zoom)`. `position` is already that screen-relative
        // `q`, so the world view centre here would subtract the camera a
        // second time and push the layer off-screen (`Main.cs:63901`).
        let cam = composite_cam(screen, zoom, camera);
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
        // SpriteViewMatrix.cs:149-156: translation = screen/2 - screen/(2*zoom)
        // → cam = screen/(2*zoom); at zoom 1.5 the screen centre maps to it.
        assert_eq!(
            composite_cam([1920.0, 1080.0], 1.5, [0.0, 0.0]),
            [640.0, 360.0]
        );
        assert_eq!(
            composite_cam([1920.0, 1080.0], 0.0, [7.0, 9.0]),
            [7.0, 9.0]
        );
    }
}