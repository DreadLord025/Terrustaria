//! S1-G-13 consumers — `Main.DrawCapture`'s chunk render
//! (`Main.cs:56673-57081`): the capture camera's [`CaptureRenderer`] GPU
//! half. One 128-tile chunk renders through the render-target family into
//! the 2048² framebuffer (`CaptureCamera._frameBuffer`,
//! `CaptureCamera.cs:97`), then downscales when `UseScaling`
//! (`CaptureCamera.cs:194-204`) and reads the pixels back.
//!
//! The C# saves/restores a dozen `Main.*` statics around the chunk render
//! (`:56675-56700`, `:57060-57080`); the port passes the chunk's camera /
//! liquid-alpha / biome overrides into the passes directly instead of
//! mutating the App, so the live frame state is untouched.
//!
//! Rides `TR_LAYER_TARGETS` like the frame-path consumers; with the gate
//! off the [`crate::app::capture_driver`] keeps its no-op stub (the capture
//! drains its queue without pixels — the S1-E-17 behaviour).
//!
//! Free functions (not methods): the executor borrows the family mutably
//! while the layer callbacks borrow the renderer + world state, so the
//! fields are passed as disjoint arguments.

use glam::Vec2;
use tr_core::lighting::{LightMap, LightParams, LightStyle};
use tr_render::{LayerCamera, RenderTargetFamily, SceneLayer, SpriteRenderer, TargetCompositor};

use crate::capture::{CaptureChunk, CaptureRect, CaptureRenderer, CaptureSettings};
use crate::render::tiles::{draw_tiles, DrawScratch, TileDrawStats, TileFilter};

/// `CaptureCamera.FRAMEBUFFER_PIXEL_SIZE` (`CaptureCamera.cs:36`).
const FB: u32 = 2048;

/// `settings.Area.Center.Y * 16` (`Main.cs:56721`): `Rectangle.Center.Y` is
/// `Y + Height/2`, and the non-`CameraSpaceEffects` capture arm feeds the
/// FULL area centre — one value for every chunk, so a multi-chunk sky band
/// has no seams. The `CameraSpaceEffects` arm instead reads the live camera
/// top + the CHUNK's half height (`Main.cs:58299-58326`).
pub(crate) fn capture_area_center_y(area: &CaptureRect) -> f32 {
    ((area.y + area.height / 2) * 16) as f32
}

/// The world-state inputs the capture passes read (the App fields the draw
/// region destructures), borrowed for the chunk render.
pub(crate) struct CaptureWorld<'a> {
    pub world: &'a tr_core::World,
    pub lookups: &'a mut crate::assets::Lookups,
    pub atlas: Option<&'a tr_render::Atlas>,
    pub sky: &'a crate::render::sky::SkyAssets,
    pub light: &'a mut LightMap,
    pub scratch: &'a mut DrawScratch,
    pub params: &'a LightParams,
    /// `Main.essScale` (the world-drop `ItemSlot.GetItemLight` pulse arms,
    /// G1-5).
    pub ess_scale: f32,
    pub style: &'a LightStyle,
    pub entity_lights: &'a crate::entity_lights::EntityLights,
    pub anim_time: f32,
    /// `Main.GameZoomTarget` — the LIVE game zoom clamp. The chunk itself
    /// renders at zoom 1, but `DrawCapture`'s
    /// `DrawUnderworldBackground(Main.GameZoomTarget)` (`Main.cs:56840`) feeds
    /// it to the hell stack's `(zoom - 1)*0.5*200` push-up, so the stack must
    /// still lift at 1.5/2.0.
    pub game_zoom: f32,
    pub waterfall: &'a mut tr_core::waterfall::WaterfallManager,
    pub wind: &'a tr_core::wind::Wind,
    pub grass_wind_counter: f32,
    pub tree_wind_counter: f32,
    pub sunflower_wind_counter: f32,
    pub vine_wind_counter: f32,
    pub wiring: &'a tr_core::wiring::Wiring,
    pub party_is_up: bool,
    pub tile_anim: &'a tr_core::drawdata_anim::TileAnimator,
    pub player_assets: &'a crate::render::entities::PlayerAssets,
    pub npc_assets: &'a crate::render::entities::NpcAssets,
    /// W4-g68: the `EmitTreeLeaves` spawns go straight into the gore pool
    /// (`Main.gore`) — the retired 400-cap `LeafSpawn` Vec channel is gone.
    /// `main_rand` is the bare `Main.rand` stand-in the `NewGore*` internals
    /// roll on; the tile-draw emission runs outside every SwapRandom block.
    pub gore: &'a mut tr_core::gore::GorePool,
    pub main_rand: &'a mut tr_core::UnifiedRandom,
    /// `TileDrawing._isActiveAndNotPaused` (`TileDrawing.cs:469`).
    pub emit_effects: bool,
    /// `LiquidRenderer._animationFrame` / `_waterfallAnimationFrame`
    /// (`LiquidRenderer.cs:844-845`): the capture threads the live clock's
    /// current pair (the C# DrawCapture reads the live statics).
    pub liquid_frames: (i32, i32),
    /// `Main.player[Main.myPlayer].lavaOpacity` (`LiquidRenderer.cs:651-653`):
    /// the capture threads the live player's submersion fade.
    pub lava_opacity: f32,
    /// `Main.cloudAlpha` (`rain.visual_alpha()`) — the case-83 herb gate.
    pub rain_cloud_alpha: f32,
    /// `Main.SmoothedMushroomLightInfluence` — the `SetBackColor` /
    /// `modify_horizon_light` term the capture used to feed as 0.
    pub mushroom_influence: f32,
    /// `WorldGen.BackgroundsCache.GetFlashPower(0..12)` — the live style-change
    /// flashes (`DrawSurfaceBG_DrawChangeOverlay`), not zeroed by `DrawCapture`.
    pub flash_power: [f32; 13],
    /// `Main.BackgroundEnabled` — `DrawCapture` calls `DrawBackground`, which
    /// respects the settings' "Backgrounds" toggle (`Main.cs:52806`).
    pub background_enabled: bool,
    /// `Main.shimmerAlpha` — `DrawCapture` does not reset it; the cave
    /// backdrop's flat arms dim by `1 - alpha` (`Main.cs:53322-25`).
    pub shimmer_alpha: f32,
    /// `Main.critterCage` (`Main.cs:1445`) — the tile pass clears/sets it.
    pub critter_cage: &'a mut bool,
    /// `Main.chest[]` (`Main.cs:66994`).
    pub chests: &'a [crate::chest::WorldChest],
    /// `Main.*CageFrame` animator (`Main.cs:66902-66972`).
    pub cage_anim: &'a mut tr_core::drawdata_cages::CritterCageAnimator,
    /// `LiquidRenderer._random` (`LiquidRenderer.cs:132`).
    pub liquid_rand: &'a mut tr_core::UnifiedRandom,
    /// `Main.dust` — the orb-family emit pool.
    pub dust: &'a mut tr_core::particles::DustPool,
    /// `Dust.NewDust`'s cull inputs.
    pub spawn_ctx: &'a tr_core::particles::SpawnCtx,
    /// `Main.martianLight` (`Main.cs:1231`).
    pub martian_light: f32,
    /// `world.frame_rng` snapshot (the orb-family `NewDust` stream).
    pub orb_main_rand: &'a mut tr_core::UnifiedRandom,
    /// The orb-family's `NewDust` cull inputs.
    pub orb_ctx: &'a tr_core::particles::SpawnCtx,
    /// `Main.gamePaused` (`Main.cs:38427`).
    pub game_paused: bool,
    /// `MoonLordScreenShaderData.LatestFilterStrength`.
    pub latest_filter_strength: f32,
    /// The capture's biome background-index override inputs
    /// (`Main.cs:56675-56680`): the surface chains' texture-id tables read
    /// the world's per-biome styles; the cloud field is the live frame's
    /// (`Main.cloud[200]`; the C# scales its positions for the capture
    /// camera, `:56822-56828` — the port draws them at the chunk camera
    /// unscaled, a documented approximation).
    pub cloud_field: &'a crate::cloud::CloudField,
    /// The live `PartySky` balloon field (`EventSkies`); the capture threads
    /// the frame's state like the other `Main.*` statics (`Main.cs:56675`).
    pub event_skies: &'a crate::event_skies::EventSkies,
    /// The live `Main.treeMntBGSet1..4` hill ids (`DrawSurfaceBG`'s forest
    /// change overlays read them, `Main.cs:59527-59718`).
    pub forest_hills: &'a [[i32; 2]; 4],
    /// The live `LanternSky` field, drawn at the capture's depth boundaries.
    pub lantern_sky: &'a crate::render::lantern_sky::LanternSky,
    /// `Main.GameUpdateCount` — the animated background sheets' counter.
    pub counter: u32,
    /// `Main.mouseTextColor` — the Mushroom glow's pulse.
    pub mouse_text_color: u8,
    /// `Main.SceneMetrics` — the g72e 14-arg `draw_background`'s style-pick
    /// input (W4-g72 closeout delta 64d §2; the capture reads the live
    /// frame's scan like the C# `DrawCapture` reads the statics).
    pub metrics: &'a tr_core::scene::SceneMetrics,
    /// `Main.GraveyardVisualIntensity` — the capture's `SetBackColor`
    /// `GraveyardInfluence` (`Main.cs:56716`) and the fog power.
    pub graveyard_visual_intensity: f32,
    /// `Main.eclipseLight` — the capture's `SetBackColor` eclipse tint (the
    /// C# `DrawCapture` does not reset it).
    pub eclipse_light: f32,
    /// `Main.lightning` (`rain.flash()`) — the capture's `SetBackColor`
    /// lightning flash.
    pub rain_flash: f32,
    /// The LIVE camera top edge (`Main.screenPosition.Y`, the `vector` saved at
    /// `Main.cs:58299`) in UNSCALED world px. The `CameraSpaceEffects` chunk
    /// atmo reads `live_screen_position_y + screenHeight/2` with
    /// `screenHeight = area.Height << 4` (`:58304`/`:58326`), i.e. the live top
    /// plus the CHUNK's half height.
    pub live_screen_position_y: f32,
    /// `FocusHelper.AllowSkyMovement` — advances the storm `cloudBGX` during
    /// the capture too, like the live statics.
    pub allow_sky_movement: bool,
    /// The live `Main.bgStyle` (`Main.cs:57398-57453`) — the tile pass's
    /// `CalculateWaterStyle` selector (the capture does not reset it; the
    /// water layer uses the captured biome's style instead).
    pub bg_style: i32,
    /// `Main.undergroundBackground` latch — the capture threads the App's
    /// live state (the C# `DrawCapture` re-runs `DrawBackground` with the
    /// live statics, delta 64d §2 — no fresh-local approximation needed).
    pub ug_back: &'a mut crate::render::bg_styles::UgBackState,
}

/// The GPU capture renderer — `Main.DrawCapture` through the family. Owns
/// the 2048² framebuffer + the scaled framebuffer (`CaptureCamera.cs:97`,
/// `:155`); the App's family supplies the seven world layers. The C# swaps
/// `Main.waterTarget` for the camera's own 2048² one (`:56723`/`:57067`);
/// the port renders the capture water into the family's water layer at the
/// chunk camera (the live frame re-renders it next frame — the offscreen
/// check fires), a documented simplification.
pub(crate) struct GpuCaptureRenderer<'a> {
    pub gpu: &'a tr_render::Gpu,
    pub renderer: &'a mut SpriteRenderer,
    pub family: &'a mut RenderTargetFamily,
    pub compositor: &'a mut TargetCompositor,
    pub cw: CaptureWorld<'a>,
    /// The `captureEntities` arms' inputs (`Main.cs:56876-57017`); `None`
    /// when the driver has no live entity state (headless tests).
    pub entities: Option<crate::app::capture_entities::CaptureEntities<'a>>,
    /// `CaptureCamera._frameBuffer` (`:97`) — App-owned, so the 2048² texture
    /// survives every chunk of a capture.
    pub frame_buffer: &'a mut Option<(wgpu::Texture, wgpu::TextureView)>,
    /// `CaptureCamera._scaledFrameBuffer` (`:155`), sized per capture.
    pub scaled_buffer: &'a mut Option<(wgpu::Texture, wgpu::TextureView, u32)>,
}

impl<'a> GpuCaptureRenderer<'a> {
    fn frame_buffer(&mut self) -> wgpu::TextureView {
        let format = self.gpu.config.format;
        let device = &self.gpu.device;
        self.frame_buffer
            .get_or_insert_with(|| {
                let tex = tr_render::offscreen_target_on(device, format, FB, FB, "capture-frame");
                let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
                (tex, view)
            })
            .1
            .clone()
    }

    fn scaled_buffer(&mut self, size: u32) -> wgpu::TextureView {
        let format = self.gpu.config.format;
        let device = &self.gpu.device;
        let need = self.scaled_buffer.as_ref().is_none_or(|(_, _, s)| *s != size);
        if need {
            let tex = tr_render::offscreen_target_on(device, format, size, size, "capture-scaled");
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            *self.scaled_buffer = Some((tex, view, size));
        }
        self.scaled_buffer.as_ref().unwrap().1.clone()
    }
}

impl CaptureRenderer for GpuCaptureRenderer<'_> {
    /// `CaptureCamera.DrawTick`'s render half (`CaptureCamera.cs:186-209`):
    /// `Main.DrawCapture(chunk.Area, settings, this)` into the framebuffer,
    /// then the `UseScaling` downscale + `GetData` readback. Returns the
    /// chunk's RGBA bytes (scaled size when `use_scaling`, else the raw
    /// 2048² framebuffer the caller crops).
    fn render_chunk(
        &mut self,
        chunk: &CaptureChunk,
        settings: &CaptureSettings,
        scaled_framebuffer_size: i32,
    ) -> Option<Vec<u8>> {
        let area = chunk.area;
        // `Main.screenWidth/Height = area.Width/Height << 4`,
        // `screenPosition = area.TopLeft() * 16` (`Main.cs:56698-56700`).
        let screen = Vec2::new((area.width * 16) as f32, (area.height * 16) as f32);
        let screen_position = Vec2::new((area.x * 16) as f32, (area.y * 16) as f32);
        let camera = screen_position + screen * 0.5;
        // `Main.liquidAlpha[i] = (i == biome.WaterStyle) ? 1 : 0` (`:56701-
        // 56707`): the C# loop runs `i <= 10` and skips index 1 (the lava slot
        // keeps its value). The capture draws ONE style via
        // `DrawLiquid(..., biome.WaterStyle)`; the port reuses `draw_waters`,
        // whose first loop draws every OTHER style with `liquidAlpha[j] > 0`,
        // so every non-biome slot (0..=14) must read 0 to keep that pre-pass
        // inert — index 1 included (a fresh 0 matches the C# untouched lava
        // slot). E1-N1: this is DRAW-only; the chunk's tile LIGHT reads
        // `cw.params.shimmer_alpha` (the live `liquid_alpha[13]` the frame
        // feeds), never this local array.
        let mut liquid_alpha = [0.0f32; 15];
        let ws = settings.biome.water_style.clamp(0, 14) as usize;
        for (i, a) in liquid_alpha.iter_mut().enumerate() {
            if i != 1 {
                *a = if i == ws { 1.0 } else { 0.0 };
            }
        }
        // `Lighting.Initialize()` + four `LightTiles(area)` (`Main.cs:58332-58337`):
        // the four calls walk the modern engine's four-state cycle exactly
        // once — Rebuild sets MinimapUpdate(0), then MinimapUpdate (map
        // off → no-op) → ExportMetrics → Scan → Blur+Present
        // (`LightingEngine.cs:76-113,237-244`). The visible light is ONE
        // scan+blur of the area inflated 28 — the port's single
        // `compute_into` (AREA_PADDING = 28) is truly equivalent
        // (ANALYSIS "The four LightTiles calls"). The legacy modes keep
        // the frame's presented light — documented deviation.
        let x0 = area.x.max(0);
        let y0 = area.y.max(0);
        // `process()` takes INCLUSIVE tile bounds (`visible_w = x1 - x0 + 1`),
        // matching the C# `Rectangle(area.X, area.Y, area.Width, area.Height)`
        // the engine's `area` export names — the last drawn tile is
        // `area.x + area.width - 1`.
        let x1 = (area.x + area.width - 1).min(self.cw.world.width - 1);
        let y1 = (area.y + area.height - 1).min(self.cw.world.height - 1);
        self.cw.light.compute_into(self.cw.world, x0, y0, x1, y1, self.cw.params);

        let fb = self.frame_buffer();
        // `GraphicsDevice.Clear(Transparent)` (`:56756`).
        clear_view(self.gpu, &fb);
        // The chunk renders at zoom 1 into the 2048² framebuffer; the
        // screen-size override makes the sprite globals match it.
        self.renderer.set_screen_override(Some([FB as f32, FB as f32]));
        // `camera.BeginDrawCapture()` (`:56724`): the skyTarget bind + clear
        // (`CaptureCamera.cs:223-224`).
        self.family.sky.clear_transparent(&self.gpu.device, &self.gpu.queue);
        // Drive the seven layers through the executor with renderCount 99
        // (`:56728`) — no phase arm; the fresh/shifted targets are partially
        // offscreen so the fixed offscreen order renders them. Disjoint
        // field borrows: the executor owns the family, the callback owns the
        // renderer + world state.
        let gpu = self.gpu;
        let renderer = &mut *self.renderer;
        let cw = &mut self.cw;
        let capture_background = settings.capture_background;
        let anim_time = cw.anim_time;
        // The biome background-index override (`Main.cs:56675-56680`):
        // fresh zeroed arrays + `UpdateBGVisibility_*(bgIndex, 1f)` —
        // front[bgIndex] = 1, the far layer(s) per the style switch. The
        // live frame's arrays are untouched (the port passes them as
        // arguments — the C# save/restore equivalent).
        let mut bg_front = [0.0f32; 16];
        let mut bg_far = [0.0f32; 16];
        crate::biome::advance_bg_alphas(
            &mut bg_front,
            &mut bg_far,
            settings.biome.background_index,
            cw.world.jungle_bg_style as i32,
            cw.world.hallow_bg_style as i32,
            &cw.world.desert_bg_set(),
            1.0,
        );
        // GATE RNG fix: one leaf-roll stream per chunk render — the C#
        // `DrawCapture`'s `DrawTiles` calls share the live `TileDrawing._rand`
        // (`TileDrawing.cs:104`); the port pins the chunk's stream to the
        // capture's sparkle seed (0) so the halves consume it in order.
        cw.scratch.leaf_rng_shared = true;
        cw.scratch.leaf_rng =
            Some(tr_core::tile_light::FastRandom::new(0x9E37_79B9_7F4A_7C15));
        tr_render::render_to_targets(
            self.family,
            &gpu.device,
            &gpu.queue,
            true,
            false,
            99,
            [camera.x, camera.y],
            [screen.x, screen.y],
            |layer, view, cam| {
                render_capture_layer(
                    gpu, renderer, cw, layer, view, cam, &liquid_alpha, ws,
                    capture_background, settings, area.height, &bg_front, &bg_far,
                );
            },
        );
        // Composite the layers onto the framebuffer in `DrawCapture` order
        // with the `captureEntities` arms interleaved at their C# sites:
        // background-liquid (`:56895-56901`) → background (`:56921-56926`) →
        // wall (`:56927`) → the mid entities (`:56928-56953`) → tile2
        // (`:56957-56963`) → the waterfalls (`:56964-56972`) → tile
        // (`:56980-56988`) → the entity tail (`:56989-57017`) → water
        // (`:57018-57027`).
        let capture_entities = settings.capture_entities;
        // `Main.cs:58487-58494` — the pre-background `captureEntities` block:
        // `CacheNPCDraws()`/`CacheProjDraws()` then
        // `DrawCachedNPCs(this.DrawCacheNPCsMoonMoon, behindTiles: true)`
        // runs BEFORE `DrawLiquid(bg: true)` (`:58506`), `DrawBackground`
        // (`:58537`) and `DrawWalls` (`:58540`). The port has no draw cache,
        // so the MoonMoon bucket (the Moon Lord core/hands/head, membership +
        // order rebuilt by `NpcDrawPass::MoonMoon`) draws straight from
        // `ents.npcs`; every other cached NPC keeps riding the post-wall
        // `CaptureBehind` batch below (`:56951`).
        if capture_entities {
            if let Some(ents) = self.entities.as_ref() {
                renderer.begin_world_batch();
                crate::render::entities::draw_npcs(
                    renderer,
                    self.cw.npc_assets,
                    ents.npcs,
                    &*self.cw.light,
                    self.cw.style,
                    self.cw.anim_time,
                    camera,
                    1.0,
                    screen,
                    crate::render::entities::NpcDrawPass::MoonMoon,
                    None,
                    None,
                    0.0,
                    Some(&*self.cw.lookups),
                );
                renderer.render_world_only(gpu, &fb, camera.to_array(), 1.0, self.cw.anim_time, None);
            }
        }
        // `DrawLiquid(bg: true, ...)` (`:56895-56901`): the background liquid
        // pass (the `BackWater` target) draws before `DrawBackground`/`DrawWalls`.
        composite_capture(gpu, renderer, self.family, self.compositor, camera, screen, &fb, anim_time, SceneLayer::BackWater);
        composite_capture(gpu, renderer, self.family, self.compositor, camera, screen, &fb, anim_time, SceneLayer::Background);
        composite_capture(gpu, renderer, self.family, self.compositor, camera, screen, &fb, anim_time, SceneLayer::Wall);
        if let Some(ents) = self.entities.as_ref() {
            crate::app::capture_entities::draw_capture_mid_entities(
                gpu, renderer, &self.cw, ents, camera, screen, &fb, capture_entities,
            );
        }
        composite_capture(gpu, renderer, self.family, self.compositor, camera, screen, &fb, anim_time, SceneLayer::Tile2);
        if capture_entities && self.entities.is_some() {
            crate::app::capture_entities::draw_capture_waterfalls(
                gpu, renderer, &mut self.cw, camera, screen, &fb, &liquid_alpha,
            );
        }
        composite_capture(gpu, renderer, self.family, self.compositor, camera, screen, &fb, anim_time, SceneLayer::Tile);
        if capture_entities {
            if let Some(ents) = self.entities.as_mut() {
                crate::app::capture_entities::draw_capture_entity_tail(
                    gpu, renderer, &mut self.cw, ents, camera, screen, &fb,
                );
            }
        }
        composite_capture(gpu, renderer, self.family, self.compositor, camera, screen, &fb, anim_time, SceneLayer::Water);
        // `Main.cs:58641-58644` — the `if (captureMech) { ... DrawWires(); }`
        // tail: the wire/actuator overlay draws AFTER the foreground liquid and
        // before the readback. `WiresUI.Settings.DrawWires` is unported, so
        // `capture_mech: true` (`capture_driver.rs`) resolves the overlay with
        // the all-normal channels (`builderAccStatus` all 1) and no `HideWires`
        // — the same "wires always draw" stand-in the live frame's
        // `frame/draw.rs` twiddles.
        if settings.capture_mech {
            let view = crate::render::wires::WireView {
                hide_wires: false,
                channels: [1; 5],
            };
            renderer.begin_world_batch();
            crate::render::wires::draw_wires(
                renderer,
                self.cw.world,
                &*self.cw.light,
                self.cw.style,
                camera,
                1.0,
                screen,
                &view,
            );
            renderer.render_world_only(gpu, &fb, camera.to_array(), 1.0, self.cw.anim_time, None);
        }
        // GATE RNG fix: the chunk's stream is consumed; restore the fused
        // per-call re-seed semantics for whatever draws next.
        self.cw.scratch.leaf_rng_shared = false;
        self.cw.scratch.leaf_rng = None;
        self.renderer.set_screen_override(None);
        // `UseScaling`: downscale the framebuffer into the scaled buffer
        // (`CaptureCamera.cs:196-200`) and read it back (`:202`).
        if settings.use_scaling && scaled_framebuffer_size > 0 {
            let size = scaled_framebuffer_size as u32;
            let scaled = self.scaled_buffer(size);
            clear_view(self.gpu, &scaled);
            self.renderer.draw_target_scaled_with(
                self.compositor,
                self.gpu,
                &scaled,
                &fb,
                (FB, FB),
                [0.0, 0.0],
                [size as f32 * 0.5, size as f32 * 0.5],
                1.0,
                [size as f32, size as f32],
                self.cw.anim_time,
                wgpu::LoadOp::Load,
            );
            let tex = &self.scaled_buffer.as_ref().unwrap().0;
            Some(tr_render::read_texture_rgba(
                &self.gpu.device,
                &self.gpu.queue,
                tex,
                self.gpu.config.format,
            ))
        } else {
            // The no-scaling arm reads the raw framebuffer; the caller's
            // save path crops the chunk (`CaptureCamera.cs:205-209`).
            let tex = &self.frame_buffer.as_ref().unwrap().0;
            Some(tr_render::read_texture_rgba(
                &self.gpu.device,
                &self.gpu.queue,
                tex,
                self.gpu.config.format,
            ))
        }
    }

    fn save_chunk(&mut self, chunk: &CaptureChunk, settings: &CaptureSettings, rgba: &[u8]) {
        save_capture_chunk_png(rgba, FB as i32, chunk, &settings.output_name);
    }
}

/// One capture layer callback — the chunk-camera variant of the frame
/// path's [`crate::app::layer_targets`] callbacks. The biome's water style
/// overrides the liquid passes (`Main.cs:56899`/`:57026`); the background
/// pass renders the surface chains with the capture-only bg-alpha arrays
/// (the `UpdateBGVisibility_*` override, `:56675-56680`) then the
/// underground backdrop (`DrawBackground`, `:56924`).
#[allow(clippy::too_many_arguments)]
fn render_capture_layer(
    gpu: &tr_render::Gpu,
    renderer: &mut SpriteRenderer,
    cw: &mut CaptureWorld<'_>,
    layer: SceneLayer,
    view: &wgpu::TextureView,
    cam: LayerCamera,
    liquid_alpha: &[f32; 15],
    ws: usize,
    capture_background: bool,
    settings: &CaptureSettings,
    // The CHUNK's tile height — `screenHeight = area.Height << 4` of the
    // `CameraSpaceEffects` atmo (`Main.cs:58304`/`:58326`).
    chunk_height: i32,
    bg_front: &[f32; 16],
    bg_far: &[f32; 16],
) {
    let biome = settings.biome;
    renderer.set_screen_override(Some(cam.screen_size));
    let layer_cam = Vec2::new(
        cam.screen_position[0] + cam.screen_size[0] * 0.5,
        cam.screen_position[1] + cam.screen_size[1] * 0.5,
    );
    let layer_screen = Vec2::new(cam.screen_size[0], cam.screen_size[1]);
    match layer {
        SceneLayer::Tile | SceneLayer::Tile2 => {
            let filter = if layer == SceneLayer::Tile {
                TileFilter::Solid
            } else {
                TileFilter::NonSolid
            };
            renderer.begin_world_batch();
            let _ = draw_capture_tiles(renderer, cw, filter, layer_cam, layer_screen, liquid_alpha);
            renderer.render_world_only(gpu, view, layer_cam.to_array(), cam.zoom, cw.anim_time, None);
        }
        SceneLayer::Wall => {
            renderer.begin_world_batch();
            let _ = draw_capture_tiles(renderer, cw, TileFilter::Wall, layer_cam, layer_screen, liquid_alpha);
            let (x0, y0, x1, y1) = capture_view_rect(cw.world, layer_cam, layer_screen);
            let mut stats = TileDrawStats::default();
            crate::render::tiles::draw_wall_layer(
                renderer, cw.world, cw.lookups, cw.atlas, cw.light,
                cw.style, cw.anim_time, x0, y0, x1, y1,
                crate::env::show_invisible(), cw.params.disco, &mut stats,
            );
            renderer.render_world_only(gpu, view, layer_cam.to_array(), cam.zoom, cw.anim_time, None);
        }
        SceneLayer::Water | SceneLayer::BackWater => {
            renderer.begin_world_batch();
            let pass = if layer == SceneLayer::Water {
                crate::render::liquids::LiquidPass::Foreground
            } else {
                crate::render::liquids::LiquidPass::Background
            };
            let (x0, y0, x1, y1) = capture_view_rect(cw.world, layer_cam, layer_screen);
            let draws = tr_core::liquid_draw::build(cw.world, x0, y0, x1, y1);
            // `Main.cs:56899` (background) vs `:57026` (foreground): the
            // capture's background liquid uses `Main.bloodMoon ? 9 :
            // biome.WaterStyle`, while the foreground keeps the plain biome
            // style. The C# `DrawLiquid` draws ONE style at alpha 1 (the
            // `liquidAlpha` build at `:56701-56707` keys only the biome slot),
            // so under the blood-moon override the fused `draw_waters` loop
            // must see no other positive slot — an all-zero alpha array leaves
            // `fading` false and the current style still draws at alpha 1.
            let zero_alpha = [0.0f32; 15];
            let (liquid_style, alpha) = if pass == crate::render::liquids::LiquidPass::Background
                && cw.world.blood_moon
            {
                (9usize, &zero_alpha)
            } else {
                (ws, liquid_alpha)
            };
            crate::render::liquids::draw_waters(
                renderer, cw.world, cw.lookups, cw.atlas, cw.light, cw.style,
                cw.anim_time, cw.liquid_frames, &draws, pass, liquid_style, alpha,
                cw.lava_opacity,
            );
            renderer.render_world_only(gpu, view, layer_cam.to_array(), cam.zoom, cw.anim_time, None);
        }
        SceneLayer::Background | SceneLayer::BackgroundSwap => {
            if capture_background {
                let parked = renderer.take_back();
                renderer.begin_back_batch();
                // `DrawSimpleSurfaceBackground` + `DrawSurfaceBG`
                // (`Main.cs:56767`, `:56837`): the surface chains at the
                // chunk camera with the capture-only bg-alpha arrays; no
                // ambience in the capture (the C# draws none).
                //
                // `Main.cs:56682-56683`: the capture forces
                // `SceneMetrics.HolyTileCount = (BackgroundIndex == 6) ?
                // HallowTileMax : 0`, so the hallow capture shows the
                // `Background_18/19` pair (and no other biome does).
                let mut capture_metrics = cw.metrics.clone();
                capture_metrics.holy_tile_count = if biome.background_index == 6 {
                    tr_core::scene::thresholds::HALLOW_TILE_MAX
                } else {
                    0
                };
                // `Main.cs:56721`: atmo from the live screen centre when
                // `CameraSpaceEffects` is set, else `settings.Area.Center.Y *
                // 16` — the FULL capture area's centre, the SAME value for
                // every chunk. Using the per-chunk camera here made each chunk
                // of a multi-chunk capture read a different sky colour (seams
                // in the sky band). `Rectangle.Center.Y` is `Y + Height/2`.
                let atmo = if settings.camera_space_effects {
                    // `Main.cs:58299-58326`: the live camera top (`vector.Y`)
                    // plus `screenHeight / 2`, where `screenHeight = area.Height
                    // << 4` is the CHUNK's pixel height (`:58304`). The live
                    // backbuffer-centre atmo only coincides when
                    // `area.Height*16 == the live screenHeight`.
                    tr_core::sky::atmosphere_transparency(
                        cw.live_screen_position_y + (chunk_height * 16 / 2) as f32,
                        cw.world.world_surface,
                        cw.world.width,
                    )
                } else {
                    tr_core::sky::atmosphere_transparency(
                        capture_area_center_y(&settings.area),
                        cw.world.world_surface,
                        cw.world.width,
                    )
                };
                // `Main.cs:56709-56722`: the full `SetBackColor` chain with the
                // CAPTURE biome's tile-colour influences, the live graveyard /
                // eclipse light / cloud alpha / lightning, then
                // `ApplyColorOfTheSkiesToTiles` + `UpdateAtmosphereTransparency
                // ToSkyColor` (the same `atmo` computed above).
                use crate::capture::TileColorStyle;
                let (corruption, crimson, jungle, mushroom) = match biome.tile_color {
                    TileColorStyle::Corrupt => (1.0, 0.0, 0.0, 0.0),
                    TileColorStyle::Crimson => (0.0, 1.0, 0.0, 0.0),
                    TileColorStyle::Jungle => (0.0, 0.0, 1.0, 0.0),
                    TileColorStyle::Mushroom => (0.0, 0.0, 0.0, 1.0),
                    TileColorStyle::Normal => (0.0, 0.0, 0.0, 0.0),
                };
                let back_inputs = tr_core::sky_color::BackColorInputs {
                    time: cw.world.time,
                    day: cw.world.day_time,
                    moon_phase: cw.world.moon_phase,
                    blood_moon: biome.water_style == 9,
                    eclipse: cw.world.eclipse,
                    eclipse_light: cw.eclipse_light,
                    cloud_alpha: cw.rain_cloud_alpha,
                    atmo,
                    graveyard: cw.graveyard_visual_intensity,
                    corruption,
                    crimson,
                    jungle,
                    mushroom,
                    lightning: cw.rain_flash,
                    remix: cw
                        .world
                        .seeds
                        .contains(tr_core::seeds::SeedFlags::REMIX),
                    dont_starve: cw
                        .world
                        .seeds
                        .contains(tr_core::seeds::SeedFlags::DONT_STARVE),
                    not_retro: true,
                    in_game_menu_or_server: false,
                };
                let mut sky_bytes = tr_core::sky_color::set_back_color(&back_inputs).bg;
                if !cw
                    .world
                    .seeds
                    .contains(tr_core::seeds::SeedFlags::REMIX)
                {
                    crate::render::sky::modify_horizon_light(
                        &mut sky_bytes,
                        cw.world.moon_phase,
                        cw.world.day_time,
                        cw.world.time,
                        atmo,
                        cw.rain_cloud_alpha,
                        cw.mushroom_influence,
                        cw.world.eclipse,
                    );
                }
                let tint =
                    tr_core::sky_color::atmo_dim_sky(sky_bytes, atmo).map(|c| c as f32 / 255.0);
                let amb_ctx = crate::ambience::SkyDrawCtx {
                    camera: layer_cam,
                    zoom: 1.0,
                    screen: layer_screen,
                    color_of_the_skies: tint,
                    atmo,
                    bg_alpha_front: bg_front,
                    // `Main.BackgroundEnabled` (`Main.cs:61025`, the live
                    // static `DrawSurfaceBG` reads) — the hellbat ambience
                    // gate; `DrawCapture` never resets it.
                    background_enabled: cw.background_enabled,
                    world_surface: cw.world.world_surface,
                };
                let mut amb_last = f32::INFINITY;
                // `Main.worldSurface * 16` — the same surface pixel line the
                // live frame hands `draw_sky` (`TILE_PX` in sky.rs).
                let surface_px = cw.world.world_surface as f32 * 16.0;
                // `Main.hellBlackBoxBottom`: the capture threads the same
                // live-ish floor line into the surface chains and the
                // underground backdrop below.
                let mut hell_bottom = 0.0;
                crate::render::sky::draw_surface_bg(
                    renderer,
                    layer_cam,
                    1.0,
                    layer_screen,
                    cw.world,
                    cw.sky,
                    cw.cloud_field,
                    surface_px,
                    tint,
                    atmo,
                    false,
                    None,
                    cw.event_skies,
                    cw.forest_hills,
                    cw.flash_power,
                    None,
                    0.0,
                    &*cw.light,
                    0.0,
                    &mut hell_bottom,
                    &capture_metrics,
                    &mut *cw.ug_back,
                    0.0,
                    cw.lantern_sky,
                    cw.anim_time % 3600.0,
                    bg_front,
                    bg_far,
                    tint,
                    0.0,
                    // `Main.cs:61025`: `DrawSurfaceBG` reads the LIVE
                    // `Main.BackgroundEnabled` (`if (BackgroundEnabled)` at
                    // `:61025`, `:61119`, `:61185`, `:61200`); `DrawCapture`
                    // never resets it, so the capture honours the Backgrounds
                    // toggle like the live frame (`frame/draw.rs`).
                    cw.background_enabled,
                    cw.anim_time,
                    cw.counter,
                    cw.mouse_text_color,
                    &[],
                    &*cw.lookups,
                    &amb_ctx,
                    &mut amb_last,
                    // J5-13/J5 capture: the C# `DrawCapture` reads the LIVE
                    // `Main.GameZoomTarget`/`Main.time`/`Main.dayTime`/
                    // `Main.cloudAlpha`/`SmoothedMushroomLightInfluence`/
                    // `Main.eclipse` — it does not zero them.
                    cw.game_zoom,
                    cw.world.time,
                    cw.world.day_time,
                    cw.rain_cloud_alpha,
                    cw.mushroom_influence,
                    cw.world.eclipse,
                    cw.graveyard_visual_intensity,
                    cw.wind.speed_current,
                    cw.world.day_rate(),
                    cw.allow_sky_movement,
                    // The capture renders a world, never the menu backdrop.
                    false,
                );
                // `Main.cs:56840`: `DrawCapture` runs the hell parallax stack
                // right after `DrawSurfaceBG` (the `settings.CameraSpaceEffects`
                // arm), BEFORE the `captureBackground` pass' `DrawBackground`
                // (`:56924`). After J5-1 `draw_surface_bg` no longer submits it,
                // so the capture must call it explicitly.
                crate::render::sky::draw_underworld_background(
                    renderer,
                    layer_cam,
                    // The background pass renders at zoom 1 ...
                    1.0,
                    // ... but `DrawCapture` hands the LIVE `GameZoomTarget` to
                    // the hell stack's push-up (`Main.cs:56840`).
                    cw.game_zoom,
                    layer_screen,
                    cw.world,
                    cw.sky,
                    cw.anim_time % 3600.0,
                    cw.flash_power[12],
                    true,
                );
                // `DrawBackground()` (`Main.cs:56924`): the underground
                // backdrop under the surface chains.
                // W4-g72 closeout delta 64d §2: the 10→14-arg append —
                // the `TR_SHOW_INVISIBLE` env pin (the bg wall gate reads
                // the same pin as the tile flag), the frame's scene
                // metrics, the App's live cavern-style latch, and the
                // unwired shimmer ramp at 0.0 (draw.rs feeds 0.0 too).
                crate::render::bg::draw_background(
                    renderer, layer_cam, 1.0, layer_screen, cw.world,
                    cw.sky, cw.light, true, 0.0, cw.anim_time, &mut hell_bottom,
                    crate::env::show_invisible(), &capture_metrics, cw.ug_back,
                    cw.shimmer_alpha, cw.background_enabled,
                    // `DrawCapture` runs player-less, so `player.blind` is
                    // false: the un-blinded 1.2 field (`Lighting.cs:109-116`).
                    1.2,
                );
                renderer.render_back(gpu, view, layer_cam.to_array(), 1.0, cw.anim_time, None);
                renderer.restore_back(parked);
            }
        }
    }
    renderer.set_screen_override(None);
}

/// One `DrawTiles(solidLayer, intoRenderTargets: false)` capture pass — the
/// chunk camera, the biome's liquid alpha. The entity args stay empty: the
/// `captureEntities` arms draw through [`crate::app::capture_entities`] at
/// their C# composite sites (`Main.cs:56876-57017`), not through the tile
/// pass (the C# `DrawCapture` calls `DrawTiles` without entities too).
#[allow(clippy::too_many_arguments)]
fn draw_capture_tiles(
    renderer: &mut SpriteRenderer,
    cw: &mut CaptureWorld<'_>,
    filter: TileFilter,
    camera: Vec2,
    screen: Vec2,
    liquid_alpha: &[f32; 15],
) -> TileDrawStats {
    draw_tiles(
        renderer,
        cw.world,
        cw.lookups,
        cw.atlas,
        camera,
        1.0,
        screen,
        cw.params,
        cw.ess_scale,
        cw.light,
        cw.scratch,
        cw.style,
        cw.entity_lights,
        cw.anim_time,
        cw.liquid_frames,
        cw.waterfall,
        None,
        cw.player_assets,
        None,
        [0, 0, 0],
        &[],
        cw.npc_assets,
        &[],
        &[],
        None,
        liquid_alpha,
        cw.metrics,
        cw.bg_style,
        0,
        cw.wind,
        cw.grass_wind_counter,
        cw.tree_wind_counter,
        cw.sunflower_wind_counter,
        cw.gore,
        cw.main_rand,
        cw.emit_effects,
        // `FocusHelper.AllowMiscDustEffects` (`FocusHelper.cs:39`): the
        // capture path runs no fixed-step, so its frame is never a
        // `DrawnThisUpdate` frame (a18-mb1-1).
        !cw.game_paused,
        cw.vine_wind_counter,
        cw.wiring,
        cw.party_is_up,
        false,
        cw.rain_cloud_alpha,
        cw.tile_anim,
        cw.critter_cage,
        cw.chests,
        filter,
        cw.cage_anim,
        cw.liquid_rand,
        cw.dust,
        cw.spawn_ctx,
        cw.martian_light,
        cw.orb_main_rand,
        cw.orb_ctx,
        cw.game_paused,
        cw.latest_filter_strength,
        // `draw_3204`: the capture path runs split filters only and draws the
        // drama at its own `capture_entities` seam (`Main.cs:56944-56945`).
        None,
    )
}

/// Composite ONE capture layer onto the framebuffer — the `DrawCapture`
/// composite sites (`Main.cs:56921-57027`): background → wall → tile2 →
/// tile → water, with the `captureEntities` arms interleaved between them
/// (the caller drives the order).
#[allow(clippy::too_many_arguments)]
fn composite_capture(
    gpu: &tr_render::Gpu,
    renderer: &mut SpriteRenderer,
    family: &RenderTargetFamily,
    compositor: &mut TargetCompositor,
    camera: Vec2,
    screen: Vec2,
    fb: &wgpu::TextureView,
    anim_time: f32,
    layer: SceneLayer,
) {
    let screen_position = [camera.x - screen.x * 0.5, camera.y - screen.y * 0.5];
    let target = family.layer(layer);
    let position = tr_render::layer_composite_position(
        layer,
        target.position(),
        target.size(),
        screen_position,
        [camera.x, camera.y],
        0.0,
    );
    renderer.draw_target_with(
        compositor,
        gpu,
        fb,
        target.view(),
        target.size(),
        position,
        camera.to_array(),
        1.0,
        [FB as f32, FB as f32],
        anim_time,
        wgpu::LoadOp::Load,
    );
}

/// Clear a view transparent (`GraphicsDevice.Clear(Color.Transparent)`).
fn clear_view(gpu: &tr_render::Gpu, view: &wgpu::TextureView) {
    let mut enc = gpu
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("capture-clear"),
        });
    {
        let _pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("capture-clear-pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
    }
    gpu.queue.submit(Some(enc.finish()));
}

/// The capture view rect (zoom 1).
fn capture_view_rect(world: &tr_core::World, camera: Vec2, screen: Vec2) -> (i32, i32, i32, i32) {
    let half = screen * 0.5;
    let min = camera - half;
    let max = camera + half;
    let x0 = ((min.x / 16.0).floor() as i32 - 1).clamp(0, world.width - 1);
    let x1 = ((max.x / 16.0).ceil() as i32 + 1).clamp(0, world.width - 1);
    let y0 = ((min.y / 16.0).floor() as i32 - 1).clamp(0, world.height - 1);
    let y1 = ((max.y / 16.0).ceil() as i32 + 1).clamp(0, world.height - 1);
    (x0, y0, x1, y1)
}

/// The capture save path — `CaptureCamera.SaveImage` (`CaptureCamera.cs:284-
/// 312`): `SavePath/Captures/<name>.png`. The port writes beside the world
/// saves (`tr_core::save::default_world_dir`'s parent).
pub(crate) fn save_capture_png(rgba: &[u8], width: i32, height: i32, name: &str) -> bool {
    let Some(dir) = tr_core::save::default_world_dir() else {
        return false;
    };
    let Some(root) = dir.parent() else {
        return false;
    };
    let captures = root.join(crate::capture::CAPTURE_DIRECTORY);
    if std::fs::create_dir_all(&captures).is_err() {
        return false;
    }
    let path = captures.join(format!("{name}.png"));
    image::save_buffer(&path, rgba, width as u32, height as u32, image::ColorType::Rgba8).is_ok()
}

/// The no-scaling chunk save — `Captures/<folder>/<x>-<y>.png`
/// (`CaptureCamera.cs:314-368`): crop the raw framebuffer to the chunk's
/// scaled area and write it. The crop starts at the framebuffer origin
/// (`int num3 = 0;`, `CaptureCamera.cs:350`): only the DESTINATION is offset
/// by `ScaledArea.X/Y` — the chunk itself sits at the framebuffer top-left.
pub(crate) fn save_capture_chunk_png(
    rgba: &[u8],
    fb_width: i32,
    chunk: &CaptureChunk,
    folder: &str,
) -> bool {
    let area: CaptureRect = chunk.scaled_area;
    let w = area.width.max(0) as usize;
    let h = area.height.max(0) as usize;
    if w == 0 || h == 0 {
        return false;
    }
    let stride = fb_width as usize * 4;
    // `SaveImage(Texture2D, ...)`: the source index starts at the texture
    // origin and steps one framebuffer row per output row (`int num3 = 0;`
    // plus `num3 += texture.Width - width << 2`, `CaptureCamera.cs:350-364`).
    // `ScaledArea.X/Y` is the chunk's offset in the OUTPUT image
    // (`CaptureCamera.cs:173`), never a crop origin in the 2048² framebuffer.
    let mut cropped = vec![0u8; w * h * 4];
    for row in 0..h {
        let src = row * stride;
        let dst = row * w * 4;
        if src + w * 4 <= rgba.len() {
            cropped[dst..dst + w * 4].copy_from_slice(&rgba[src..src + w * 4]);
        }
    }
    let Some(dir) = tr_core::save::default_world_dir() else {
        return false;
    };
    let Some(root) = dir.parent() else {
        return false;
    };
    let captures = root.join(crate::capture::CAPTURE_DIRECTORY).join(folder);
    if std::fs::create_dir_all(&captures).is_err() {
        return false;
    }
    let path = captures.join(format!("{}-{}.png", chunk.area.x, chunk.area.y));
    image::save_buffer(&path, &cropped, w as u32, h as u32, image::ColorType::Rgba8).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// F-04 — the non-`CameraSpaceEffects` capture atmosphere reads the FULL
    /// area centre (`Main.cs:56721`), not the per-chunk camera. A 128-tile
    /// capture at y 40 is 40 + 64 = 104 tiles = 1664 px for every chunk.
    #[test]
    fn f04_the_capture_atmo_uses_the_full_area_centre() {
        let area = CaptureRect::new(10, 40, 128, 128);
        // `Rectangle.Center.Y = Y + Height/2` = 40 + 64 = 104 tiles.
        assert_eq!(capture_area_center_y(&area), (104 * 16) as f32);
        assert_eq!(capture_area_center_y(&area), 1664.0);
    }
}
