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
use crate::render::bg::{push_screen_corners, push_screen_rot};
use crate::render::sky::{celestial_effect_power, horizon_visibilities, moon_phase_row_uv};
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

/// `Main.DrawCapture`'s `liquidAlpha` override (`Main.cs:58286`,
/// `:58306-58312`, `:58687`): start from the live array, then write slots
/// 0..=10 (skipping 1 lava) to 1 for the capture biome's water style and 0
/// for the rest. Slots 11..=14 keep their live values; only 12/13 can be
/// non-zero live (water-style cross-fade / shimmer fade). C0169.
fn capture_liquid_array(live: &[f32; 15], water_style: usize) -> [f32; 15] {
    let mut liquid_alpha = *live;
    for i in 0..=10 {
        if i != 1 {
            liquid_alpha[i] = if i == water_style { 1.0 } else { 0.0 };
        }
    }
    liquid_alpha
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
    /// `Lighting.Mode`'s `LightStyle` snapshot. `&mut` so the `Background`
    /// layer can write the post-`DrawBackground` `Lighting.GlobalBrightness`
    /// ramp (`Main.cs:54305`/`:54312`) that the later wall/tile/entity/water
    /// passes read (`DrawCapture`: `:58537` then `:58540+`); the live frame's
    /// counterpart is `frame/draw.rs`'s `style.brightness` override.
    pub style: &'a mut LightStyle,
    pub entity_lights: &'a crate::entity_lights::EntityLights,
    pub anim_time: f32,
    /// `Main.timeForVisualEffects` (`Main.cs:1280`, `:17437-17440`): the
    /// per-accepted-Update tick counter (`App::time_for_visuals`).
    pub time_for_visuals: f64,
    /// `Main.GameZoomTarget` — the LIVE game zoom clamp. The chunk itself
    /// renders at zoom 1, but `DrawCapture`'s
    /// `DrawUnderworldBackground(Main.GameZoomTarget)` (`Main.cs:56840`) feeds
    /// it to the hell stack's `(zoom - 1)*0.5*200` push-up, so the stack must
    /// still lift at 1.5/2.0.
    pub game_zoom: f32,
    pub waterfall: &'a mut tr_core::waterfall::WaterfallManager,
    pub wind: &'a tr_core::wind::Wind,
    pub grass_wind_counter: f64,
    pub tree_wind_counter: f64,
    pub sunflower_wind_counter: f64,
    pub vine_wind_counter: f64,
    pub wiring: &'a tr_core::wiring::Wiring,
    pub party_is_up: bool,
    pub tile_anim: &'a tr_core::drawdata_anim::TileAnimator,
    /// `Animation._temporaryAnimations` (`App.temporary_animations`): the live
    /// registry the 349/441/468/593/594 cases probe via `GetTemporaryFrame`.
    pub temporary_animations: &'a crate::drawdata_cases_b::TemporaryAnimations,
    pub player_assets: &'a crate::render::entities::PlayerAssets,
    pub npc_assets: &'a crate::render::entities::NpcAssets,
    /// `Main.SceneMetrics.PerspectivePlayer` (`Main.LocalPlayer`, `Main.cs:64233`
    /// / `:64254`): the live player whose Spelunker / Danger Sense / Biome
    /// Sight / ice-skates / fire-walk / luck flags the capture's tile visuals
    /// read (`TileDrawing.cs:475`, `:905-979`). The entity `player` arg stays
    /// `None` (`Main.DrawCapture`'s `DrawTiles` draws no entities).
    pub perspective_player: Option<&'a crate::player::Player>,
    /// W4-g68: the `EmitTreeLeaves` spawns go straight into the gore pool
    /// (`Main.gore`) — the retired 400-cap `LeafSpawn` Vec channel is gone.
    /// `main_rand` is the bare `Main.rand` stand-in the `NewGore*` internals
    /// roll on; the tile-draw emission runs outside every SwapRandom block.
    pub gore: &'a mut tr_core::gore::GorePool,
    pub main_rand: &'a mut tr_core::UnifiedRandom,
    /// `TileDrawing._isActiveAndNotPaused` (`TileDrawing.cs:469`).
    pub emit_effects: bool,
    /// `FocusHelper.AllowMiscDustEffects` = `!WorldUpdateStepper.DrawnThisUpdate`
    /// (`FocusHelper.cs:39`), not `!Main.gamePaused`.
    pub allow_misc_dust: bool,
    /// `Main.DrawWires`' live state (`Main.cs:59851-59870`): HideWires +
    /// the Mechanical Lens `builderAccStatus` channel selectors, resolved
    /// from the live player at the chunk render (`wire_view`).
    pub wire_view: crate::render::wires::WireView,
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
    /// The live `SceneState`: the tile pass reads its `shimmer_alpha` for the
    /// `DrawBlack` skip (`Main.cs:59569`) and the shimmer light blend.
    pub scene_state: &'a tr_core::scene::SceneState,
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
    /// The orb-family's `NewDust` cull inputs.
    pub orb_ctx: &'a tr_core::particles::SpawnCtx,
    /// `Main.gamePaused` (`Main.cs:38427`).
    pub game_paused: bool,
    /// `TileDrawing._rand` (`TileDrawing.cs:104/:191`): the App's persistent
    /// `UnifiedRandom` stand-in, shared by the foliage leaf/light gates and
    /// the drip gate (c20045-c20057).
    pub tile_draw_rand: &'a mut tr_core::UnifiedRandom,
    /// `MoonLordScreenShaderData.LatestFilterStrength`.
    pub latest_filter_strength: f32,
    /// `Main.netMode` (0 SP / 1 client / 2 host) — the 209 glow portal
    /// colour's `PortalHelper.GetPortalColor` fork (`PortalHelper.cs:383`).
    pub net_mode: u8,
    /// `Main.myPlayer` — the local player slot for the 209 MP hue.
    pub my_player: i32,
    /// The capture's biome background-index override inputs
    /// (`Main.cs:56675-56680`): the surface chains' texture-id tables read
    /// the world's per-biome styles; the cloud field is the live frame's
    /// (`Main.cloud[200]`; the C# scales its positions for the capture
    /// camera, `:56822-56828` — the port draws them at the chunk camera
    /// unscaled, a documented approximation).
    pub cloud_field: &'a crate::cloud::CloudField,
    /// `Main.cloudBGAlpha` (`rain.cloud_bg()`) — `DrawSurfaceBG`'s storm
    /// cloud-bank alpha (`Main.cs:61027-61115`); `DrawCapture` never resets it.
    pub cloud_bg: f32,
    /// `SkyManager`'s live `SlimeSky`: `is_active()` gates its depth strata.
    pub slime_sky: &'a crate::slime_sky::SlimeSky,
    /// `SkyManager`'s live `SandstormSky` + `Main.sandstorm.severity`.
    pub sandstorm_sky: &'a crate::render::sandstorm_sky::SandstormSky,
    pub sandstorm_severity: f32,
    /// The live `AmbientSky` entities (`ambience.entities`) drawn at the
    /// `DrawSurfaceBG` depth boundaries (`Main.cs:61076`/`:61110`).
    pub ambience: &'a [crate::ambience::SkyEntity],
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
    /// `Main.maxDustToDraw` (`Main.cs:17341-17348`) — the live adaptive dust cap
    /// (`1000..=6000` by gfx quality), read live by `DrawDust`/`DrawRain` and
    /// not reset by `DrawCapture`.
    pub max_dust_to_draw: i32,
    /// `Main.SceneMetrics` — the g72e 14-arg `draw_background`'s style-pick
    /// input (W4-g72 closeout delta 64d §2; the capture reads the live
    /// frame's scan like the C# `DrawCapture` reads the statics).
    pub metrics: &'a tr_core::scene::SceneMetrics,
    /// `Main.GraveyardVisualIntensity` — the capture's `SetBackColor`
    /// `GraveyardInfluence` (`Main.cs:56716`) and the fog power.
    pub graveyard_visual_intensity: f32,
    /// `Main.eclipseLight` — the capture's `SetBackColor` eclipse tint (the
    /// C# `DrawCapture` does not reset it). Threaded `&mut` because
    /// `SetBackColor` mutates the static per chunk (`Main.cs:65563-65579`).
    pub eclipse_light: &'a mut f32,
    /// `Main.atmo` — the C# static read by `SetBackColor`'s rain dim
    /// (`Main.cs:65266`) and its `ModifyHorizonLight` tail BEFORE
    /// `UpdateAtmosphereTransparencyToSkyColor` (`Main.cs:58326`) rewrites it:
    /// each chunk sees the previous draw's value (last live frame / previous
    /// chunk), then stores its freshly computed capture atmo.
    pub atmo: &'a mut f32,
    /// `Main.lightning` (`rain.flash()`) — the capture's `SetBackColor`
    /// lightning flash.
    pub rain_flash: f32,
    /// The LIVE camera top edge (`Main.screenPosition.Y`, the `vector` saved at
    /// `Main.cs:58299`) in UNSCALED world px. The `CameraSpaceEffects` chunk
    /// atmo reads `live_screen_position_y + screenHeight/2` with
    /// `screenHeight = area.Height << 4` (`:58304`/`:58326`), i.e. the live top
    /// plus the CHUNK's half height.
    pub live_screen_position_y: f32,
    /// The LIVE camera left edge (`Main.screenPosition.X`, the `vector` saved at
    /// `Main.cs:58299`): the `CameraSpaceEffects` capture head builds
    /// `vector3 = vector + Round(half * (1 - 1/RenderZoom))` (`:58367`).
    pub live_screen_position_x: f32,
    /// The live `StarField` pool (`Main.Star[]`): `DrawCapture`'s
    /// `DrawStarsInBackground` (`Main.cs:58439-58442`, `:58514-58533`).
    /// `&mut` because `DrawStar` clears `fadeIn` on a drawn falling frame
    /// (`Main.cs:64858`), like the C# live statics.
    pub stars: &'a mut [crate::star_field::Star],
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
    /// `Main.caveParallax` (`Main.cs:1212`, 0.88 default) — the live
    /// `cave_parallax(settings.parallax_scroll)` the live frame threads
    /// (`frame/draw.rs:3319`); `DrawCapture` calls `DrawBackground` with the
    /// live static (it never resets it).
    pub cave_parallax: f32,
    /// `Main.hellBlackBoxBottom` (`Main.cs:2661`) — the App's persistent
    /// floor line (`App::hell_black_box_bottom`): the capture reads it and
    /// writes it back like the C# static (`DrawCapture` never resets it).
    pub hell_black_box_bottom: &'a mut f32,
    /// `Main.mapEnabled` (`Main.cs:896`, restored at `:58338` before the body):
    /// the `DrawCapture` unrevealed-tile black overlay gate (`:58648-58662`).
    pub map_enabled: bool,
    /// `Map._tiles` — the reveal state `Map.IsRevealed` reads
    /// (`_tiles[x, y].Light > 0`, `WorldMap.cs:44-47`). `None` = no map yet.
    pub map_tiles: Option<&'a [tr_core::map::MapTile]>,
    /// `Main.ForegroundSunlightEffects` (the live user setting): the C#
    /// `HorizonHelper.SunVisibilityEnabled` cache the capture lens flare reads
    /// (`HorizonHelper.cs:42`) is refreshed only by the live `DoDraw`, never by
    /// `DrawCapture`'s temporary `:58290` override.
    pub foreground_sunlight: bool,
    /// `Main.mapFullscreen` (`settings.map_enabled && map.open`): the live
    /// term in `Main.ShouldDrawSurfaceBackground` (`Main.cs:61313-61316`).
    pub map_fullscreen: bool,
    /// The live `FilterDriver` — the active `Filters.Scene` chain (the
    /// `Filters.Scene["Noir"].Opacity` gate in the capture tile pass).
    pub filter_driver: Option<&'a crate::app::filters::FilterDriver>,
}

/// The GPU capture renderer — `Main.DrawCapture` through the family. Owns
/// the 2048² framebuffer + the scaled framebuffer (`CaptureCamera.cs:97`,
/// `:155`); `render_chunk` builds a capture-sized 2048² family for the seven
/// world layers (`RenderTargetFamily::init` with the 2048 layout backbuffer —
/// see `render_chunk`), because the App's live family is backbuffer-sized.
/// The C# swaps `Main.waterTarget` for the camera's own 2048² one
/// (`:56723`/`:57067`); the port renders the capture water into the capture
/// family's water layer at the chunk camera (the live frame re-renders it
/// next frame — the offscreen check fires), a documented simplification.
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
    /// survives every chunk and every capture (`FinishCapture` `:395-399`
    /// clears only the scaled buffer; `_frameBuffer.Dispose` is `:415-418`).
    pub frame_buffer: &'a mut Option<(wgpu::Texture, wgpu::TextureView)>,
    /// `CaptureCamera._scaledFrameBuffer` (`:155`), sized per capture.
    pub scaled_buffer: &'a mut Option<(wgpu::Texture, wgpu::TextureView, u32)>,
    /// The 2048² capture layer family (seven world layers + sky/screen),
    /// held across the chunks beside the framebuffers: allocated once per
    /// capture, not once per 128-tile chunk (`CaptureCamera.cs:97-100`).
    pub capture_family: &'a mut Option<RenderTargetFamily>,
    /// `Filters.Scene`'s capture chain (`CaptureCamera.cs:225`/`:234`,
    /// `FilterManager.cs:134-206`): the App's post pipeline runs the active
    /// scene filters on the chunk framebuffer when `Lighting.NotRetro`.
    pub post: Option<&'a mut tr_render::PostPipeline>,
    /// `Images/Misc/noise` — the storm filter image the chain binds.
    pub noise_tex: Option<&'a wgpu::Texture>,
    /// `Images/NoirNoise` — the `Noir` row's image (`ScreenEffectInitializer.cs:29`).
    pub noir_noise_tex: Option<&'a wgpu::Texture>,
    /// `Images/DSTNoise` — the `Sepia` row's image (`ScreenEffectInitializer.cs:28`,
    /// A07-0269).
    pub dst_noise_tex: Option<&'a wgpu::Texture>,
    /// The live `FilterDriver` — the active `Filters.Scene` chain.
    pub filter_driver: Option<&'a crate::app::filters::FilterDriver>,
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
        // `screenPosition = area.TopLeft() * 16` (`Main.cs:58303-58305`). The
        // chunk renders into the 2048² `_frameBuffer` (`CaptureCamera.cs:97`,
        // `:192-193`) under an identity zoom-1 transform, so the chunk's
        // top-left pixel lands at the framebuffer origin.
        let chunk_screen = Vec2::new((area.width * 16) as f32, (area.height * 16) as f32);
        let screen_position = Vec2::new((area.x * 16) as f32, (area.y * 16) as f32);
        // The port's shader maps `[0, globals.screen]` onto the full target
        // viewport, so the framebuffer view is the whole 2048² framebuffer
        // anchored at the chunk top-left (`camera` is that view's centre):
        // a full 128-tile chunk has `camera == chunk centre`, and a partial
        // edge chunk is drawn 1:1 from the framebuffer origin like the C#.
        let screen = Vec2::new(FB as f32, FB as f32);
        let camera = screen_position + screen * 0.5;
        // C0169 — `Main.DrawCapture` (`Main.cs:58286`, `:58306-58312`,
        // `:58687`) saves the live `liquidAlpha` and only overrides slots
        // 0..=10 (skipping lava 1); 11..=14 keep their live values. The only
        // live non-zero slots are 12/13 (water-style cross-fade/shimmer);
        // `cw.params.shimmer_alpha` carries the live `[13]` (the frame feeds
        // `liquid_alpha[13]` into `LightParams`). The live `[12]` array is not
        // carried by `CaptureWorld` yet (CROSS_FILE follow-up: pass
        // `App.liquid_alpha` through `CaptureWorld` in `capture_driver.rs`).
        let ws = settings.biome.water_style.clamp(0, 14) as usize;
        let mut live_liquid_alpha = [0.0f32; 15];
        live_liquid_alpha[13] = self.cw.params.shimmer_alpha;
        let liquid_alpha = capture_liquid_array(&live_liquid_alpha, ws);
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
        // `Main.DrawCapture`'s `SetBackColor` + atmo chain (`Main.cs:58313-58327`),
        // shared by the direct `captureBackground` head below and the lens
        // flare tail (`Main.atmo`). Runs BEFORE `Lighting.LightTiles`
        // (`:58332-58337`): `ApplyColorOfTheSkiesToTiles` (`:58325`,
        // `:64891-64899`) seeds `Main.tileColor`, which `TileLightScanner`
        // reads as the surface light — the CAPTURE biome's sky, not the live
        // frame's parked `cw.params.sky`.
        let sky_back = capture_sky_back(&mut self.cw, settings, area.height);
        // A06-0090 / `Main.cs:58332`: `Lighting.Initialize()` before the four
        // `LightTiles(area)` calls = `LightingEngine.Rebuild`
        // (`LightingEngine.cs:240-247`): the chunk's single scan+blur runs on
        // a freshly rebuilt engine (state 0, default water-decay slots, fresh
        // blur RNG).
        self.cw.light.rebuild();
        let mut light_params = *self.cw.params;
        light_params.sky = sky_back.tile_sky;
        self.cw.light.compute_into(self.cw.world, x0, y0, x1, y1, &light_params);
        // `Main.cs:58340-58349`: unless the capture area lies strictly inside
        // the saved live view with a 16-px margin, every live type-76 snow
        // flake is culled before the chunk renders.
        crate::main_dust::capture_snow_cull(
            (settings.area.x, settings.area.y, settings.area.width, settings.area.height),
            self.cw.spawn_ctx.screen_position,
            self.cw.spawn_ctx.screen_size,
            self.cw.dust,
        );
        // `Main.player[Main.myPlayer].head` — the effective head-armour slot
        // (`Main.cs:64648`, the Sunglasses 237 -> 12 sun swap); the capture
        // reads the live player's slot through the entity snapshot.
        let player_head_slot = self
            .entities
            .as_ref()
            .map(|e| {
                // `Player.head` (`Player.cs:36103`; `Main.cs:17649-17657`):
                // the vanity/social head slot (10, `GetEffectiveArmor(10)`)
                // wins when its headSlot >= 0, else the functional slot 0.
                let head_slot = |kind: u16| {
                    if kind != 0 {
                        crate::registry::get(kind).map_or(-1, |d| d.head_slot)
                    } else {
                        -1
                    }
                };
                let vanity = e.player.map_or(-1, |p| head_slot(p.equipped[10]));
                if vanity >= 0 {
                    vanity
                } else {
                    head_slot(e.armor[0])
                }
            })
            .unwrap_or(-1);
        // The biome background-index override (`Main.cs:56675-56680`):
        // fresh zeroed arrays + `UpdateBGVisibility_*(bgIndex, 1f)` —
        // front[bgIndex] = 1, the far layer(s) per the style switch. The
        // live frame's arrays are untouched (the port passes them as
        // arguments — the C# save/restore equivalent). Built before the
        // `captureBackground` head: `DrawSurfaceBG` (`:58447`) runs there,
        // directly into the framebuffer.
        let mut bg_front = [0.0f32; 16];
        let mut bg_far = [0.0f32; 16];
        crate::biome::advance_bg_alphas(
            &mut bg_front,
            &mut bg_far,
            settings.biome.background_index,
            self.cw.world.jungle_bg_style as i32,
            self.cw.world.hallow_bg_style as i32,
            &self.cw.world.desert_bg_set(),
            1.0,
        );
        // `Main.cs:56682-56683` + `:58287-58288`: the capture forces
        // `SceneMetrics.HolyTileCount = (BackgroundIndex == 6) ?
        // HallowTileMax : 0`, so the hallow capture shows the
        // `Background_18/19` pair (and no other biome does). One value for
        // the whole capture — the surface chains (`:58447`) and the
        // underground backdrop (`:58537`) both read it.
        // C0682 — `Main.cs:58287-58288` saves/overrides one int; clone the
        // live `SceneMetrics` at most once per chunk and only when the
        // `captureBackground` head / `Background` layer actually draw with it.
        let capture_metrics = settings.capture_background.then(|| {
            let mut metrics = self.cw.metrics.clone();
            metrics.holy_tile_count = if settings.biome.background_index == 6 {
                tr_core::scene::thresholds::HALLOW_TILE_MAX
            } else {
                0
            };
            metrics
        });

        let out_fb = self.frame_buffer();
        // `GraphicsDevice.Clear(Transparent)` (`:56756`).
        // `camera.BeginDrawCapture()` (`CaptureCamera.cs:219-226`):
        // `if (Lighting.NotRetro) { SetRenderTarget(skyTarget); Clear(Transparent);
        // Filters.Scene.BeginCapture(_filterFrameBuffer1); }` — with NotRetro
        // the whole chunk renders into the filter target (`_filterFrameBuffer1`)
        // and `camera.EndDrawCapture` (`:230-236` = `FilterManager.EndCapture`,
        // `Main.cs:58679`) runs the active scene-filter chain into
        // `_frameBuffer` after the lens flare.
        let not_retro = !matches!(
            self.cw.style.mode,
            tr_core::lighting::LightMode::Retro | tr_core::lighting::LightMode::Trippy
        );
        let filtered_fb = if not_retro && self.post.is_some() {
            let gpu = self.gpu;
            let post = self.post.as_deref_mut();
            post.map(|p| p.scene_view_sized(gpu, FB, FB).clone())
        } else {
            None
        };
        let fb = filtered_fb.clone().unwrap_or_else(|| out_fb.clone());
        clear_view(self.gpu, &fb);
        // The chunk renders at zoom 1 into the 2048² framebuffer; the
        // screen-size override makes the sprite globals match it.
        self.renderer.set_screen_override(Some([FB as f32, FB as f32]));
        // `camera.BeginDrawCapture()` (`:56724`): the skyTarget bind + clear
        // (`CaptureCamera.cs:223-224`).
        self.family.sky.clear_transparent(&self.gpu.device, &self.gpu.queue);
        // `Main.DrawCapture`'s `captureBackground` head (`Main.cs:58371-58486`):
        // `DrawSimpleSurfaceBackground` (the opaque sky gradient / black
        // backdrop), `DrawSunAndMoon`, `DrawSurfaceBG` (`:58447`) and
        // `DrawUnderworldBackground` (`:58450` / `:58472`) all draw straight
        // into the 2048² framebuffer, BEFORE the cached MoonMoon entities
        // (`:58487-58494`), the background liquid (`DrawLiquid(bg: true)`,
        // `:58506`) and the underground backdrop (`DrawBackground`,
        // `:58537`). A direct back-range batch keeps that C# z-order:
        // `DrawSurfaceBG` was previously emitted inside the `Background`
        // layer target and composited AFTER MoonMoon and `BackWater` (c0035
        // order inversion). Only the underground backdrop stays in the
        // `Background` layer composite.
        // `Main.cs:58439-58442` / `:58514-58533`: the captureBackground
        // head's `sceneArea` (after clamp) + `spriteBatchBeginner` transform,
        // kept for the artificial star pass after `DrawLiquid(bg: true)`.
        let mut capture_head_scene: Option<(f32, f32, f32, Vec2, f32)> = None;
        if settings.capture_background {
            let parked = self.renderer.take_back();
            self.renderer.begin_back_batch();
            draw_simple_surface_background(
                &mut self.renderer,
                camera,
                1.0,
                screen,
                &self.cw.world,
                self.cw.sky,
                screen_position,
                chunk_screen,
                sky_back.tint,
            );
            // `Main.cs:58384-58421`: the captureBackground head re-frames
            // `screenPosition`/`screenWidth`/`screenHeight` BEFORE the sun/moon
            // gate (`:58443`) and `DrawSurfaceBG` (`:58447`): the chunk's raw
            // `area.Y*16` is replaced by the full-area num12 fit +
            // `verticalParallaxOverride` + capture `scAdj` (non-CSE) or the
            // live background-view `vector3`/`RenderZoom` (CSE), then the
            // min-screen inflate + world-border clamp (`:58415-58421`).
            // `capture_bg_frame` carries the logical screenPosition.Y /
            // worldRect size and the framebuffer map `origin + scale * local`.
            let (
                capture_bg_head_y,
                capture_scene_width,
                capture_scene_height,
                capture_bg_frame,
            ) = {
                let world = self.cw.world;
                // `Utils.Remap` (`Utils.cs:350-353`): clamped Lerp over double.
                let remap = |from_value: f64,
                             from_min: f64,
                             from_max: f64,
                             to_min: f64,
                             to_max: f64|
                 -> f64 {
                    let t = ((from_value - from_min) / (from_max - from_min)).clamp(0.0, 1.0);
                    to_min + (to_max - to_min) * t
                };
                // `Main.ComputeScAdj` (`Main.cs:65674-65695`).
                let compute_sc_adj = |screen_y: f32, screen_h: f32| -> f32 {
                    let num = ((world.world_surface * 16.0) as f32) / (screen_y + screen_h);
                    let mut num2 = world.height as f32 * 0.15f32 * 16.0 - screen_y;
                    if num2 < 0.0 {
                        num2 = 0.0;
                    }
                    num2 *= 0.00025;
                    let num3 = num2 * num2;
                    let num = num * (0.45 - num3);
                    if world.height <= 1200 {
                        num * -500.0
                    } else if world.height <= 1800 {
                        num * -300.0
                    } else {
                        num * -150.0
                    }
                };
                let clamp_i = |v: i32, min: i32, max: i32| -> i32 {
                    if v > max {
                        max
                    } else if v < min {
                        min
                    } else {
                        v
                    }
                };
                let play_right = world.width * 16 - 640;
                let play_bottom = world.height * 16 - 640;
                if settings.camera_space_effects {
                    // `:58364-58391`: live background space.
                    let live = Vec2::new(
                        self.gpu.config.width as f32,
                        self.gpu.config.height as f32,
                    );
                    let bg_zoom = capture_background_zoom(live);
                    let num6 = (live.x * (1.0 / bg_zoom)) as i32;
                    let num7 = (live.y * (1.0 / bg_zoom)) as i32;
                    // `:58367`: vector3 = vector + Round(half * (1 - 1/RenderZoom)).
                    let live_pos = Vec2::new(
                        self.cw.live_screen_position_x,
                        self.cw.live_screen_position_y,
                    );
                    let vector3 = Vec2::new(
                        live_pos.x
                            + ((live.x * 0.5) * (1.0 - 1.0 / bg_zoom)).round_ties_even(),
                        live_pos.y
                            + ((live.y * 0.5) * (1.0 - 1.0 / bg_zoom)).round_ties_even(),
                    );
                    // `:58293` + `:58389-58391`: vector5 = BackgroundViewMatrix.RenderZoom
                    // / gameViewMatrix.RenderZoom — the SAVED live game view matrix
                    // (`ForcedMinimumZoom * Clamp(GameZoomTarget, 1, 2)`, `:63704`),
                    // NOT the fresh zoom-1 GameViewMatrix installed at `:58294`.
                    // vector6 = screenPosition + screen/2*(1 - vector5) - vector4.
                    // A07-0002 / Main.cs:58389.
                    let game_view_zoom = capture_game_view_zoom(live, self.cw.game_zoom);
                    let vector5 = Vec2::splat(bg_zoom / game_view_zoom);
                    let vector6 = vector3
                        + Vec2::new(num6 as f32, num7 as f32) * 0.5
                            * Vec2::new(1.0 - vector5.x, 1.0 - vector5.y)
                        - screen_position;
                    let mut wx = vector3.x as i32;
                    let mut wy = vector3.y as i32;
                    let mut ww = num6;
                    let mut wh = num7;
                    let ix = (800 - ww).max(0) / 2;
                    let iy = (600 - wh).max(0) / 2;
                    wx -= ix;
                    wy -= iy;
                    ww += ix * 2;
                    wh += iy * 2;
                    wx = clamp_i(wx, 640, play_right - ww);
                    wy = clamp_i(wy, 640, play_bottom - wh);
                    let tl = Vec2::new(wx as f32, wy as f32);
                    // `:58391` + `:58418`: `fb = vector5 * local + vector6 +
                    // (TL - vector3)` — the translations sit OUTSIDE the scale
                    // (matrix order: Scale(v5) * Translate(v6) first, then
                    // Translate(worldRect.TopLeft - screenPosition)).
                    let origin = vector6 + (tl - vector3);
                    (
                        tl.y,
                        ww as f32,
                        wh as f32,
                        crate::render::sky::CaptureBgOverride {
                            view_top: tl.y,
                            screen_logical: Vec2::new(ww as f32, wh as f32),
                            // `:58389`/`:58391`: the transform scales by
                            // `vector5` = bg RenderZoom / live game RenderZoom.
                            scale: vector5.x,
                            origin,
                            screen_tl: tl,
                            vertical_parallax_override: None,
                            sc_adj: None,
                        },
                    )
                } else {
                    // `:58395-58399`: Intersect((0, 0, maxTilesX, (int)worldSurface), Area),
                    // num12 fit 1..3, ceil screen size.
                    let ax = settings.area.x;
                    let ay = settings.area.y;
                    let x1 = ax.max(0);
                    let y1 = ay.max(0);
                    let x2 = (ax + settings.area.width).min(world.width);
                    let y2 = (ay + settings.area.height).min(world.world_surface as i32);
                    let (rw, rh) = if x2 > x1 && y2 > y1 {
                        (x2 - x1, y2 - y1)
                    } else {
                        (0, 0)
                    };
                    let num12 = ((rh * 16) as f32 / 2048.0).clamp(1.0, 3.0);
                    let sw = ((rw * 16) as f32 / num12).ceil() as i32;
                    let sh = ((rh * 16) as f32 / num12).ceil() as i32;
                    // `:58400-58403`: screenPosition = Area top-left;
                    // verticalParallaxOverride = Remap(Y, worldSurface*16, num13*16, -1, -0.5).
                    let pre = Vec2::new((ax * 16) as f32, (ay * 16) as f32);
                    let num13 = world.height as f32 * 0.15;
                    let vpo = remap(
                        pre.y as f64,
                        world.world_surface * 16.0,
                        num13 as f64 * 16.0,
                        -1.0,
                        -0.5,
                    ) as f32;
                    // `:58404-58411`: capture scAdj.
                    let val5 = (sh as f32 - (1200.0 * (2.0 + vpo) + -120.0)).max(0.0);
                    let num15 = (num13 * 16.0 * 0.75 - pre.y).min((rh * 16) as f32);
                    let val6 = (remap(pre.y as f64, num13 as f64 * 16.0, 0.0, 0.0, 1.0) as f32)
                        .powi(2)
                        * num15
                        / num12;
                    let to_max = val5.max(val6);
                    let to_min = compute_sc_adj(pre.y, chunk_screen.y);
                    let sc_adj = remap(
                        (settings.area.height * 16) as f64,
                        1200.0,
                        2048.0,
                        to_min as f64,
                        to_max as f64,
                    ) as f32;
                    // `:58413`: screenPosition.Y += (rect.Height*16 - screenHeight) / 2.
                    let pre_shift = Vec2::new(pre.x, pre.y + ((rh * 16 - sh) / 2) as f32);
                    // `:58415-58421`: worldRect inflate to 800x600 + world-border clamp.
                    let mut wx = pre_shift.x as i32;
                    let mut wy = pre_shift.y as i32;
                    let mut ww = sw;
                    let mut wh = sh;
                    let ix = (800 - ww).max(0) / 2;
                    let iy = (600 - wh).max(0) / 2;
                    wx -= ix;
                    wy -= iy;
                    ww += ix * 2;
                    wh += iy * 2;
                    wx = clamp_i(wx, 640, play_right - ww);
                    wy = clamp_i(wy, 640, play_bottom - wh);
                    let tl = Vec2::new(wx as f32, wy as f32);
                    // `:58412` + `:58418`: `fb = num12 * local + (pre - vector4)
                    // + (TL - pre_shift)` — the translations sit OUTSIDE the
                    // num12 scale; `pre - vector4` is the full-capture-area
                    // top-left minus the chunk top-left.
                    let origin = (pre - screen_position) + (tl - pre_shift);
                    (
                        tl.y,
                        ww as f32,
                        wh as f32,
                        crate::render::sky::CaptureBgOverride {
                            view_top: tl.y,
                            screen_logical: Vec2::new(ww as f32, wh as f32),
                            scale: num12,
                            origin,
                            screen_tl: tl,
                            vertical_parallax_override: Some(vpo),
                            sc_adj: Some(sc_adj),
                        },
                    )
                }
            };
            // `Main.cs:58426-58431`: `sceneArea = { bgTopY, totalWidth =
            // screenWidth, totalHeight = screenHeight }` after the worldRect
            // inflate + black-border clamp.
            let head_scene_top =
                tr_core::sky::sky_bg_top_y(capture_bg_head_y, self.cw.world.world_surface);
            capture_head_scene = Some((
                capture_scene_width,
                capture_scene_height,
                head_scene_top as f32,
                capture_bg_frame.origin,
                capture_bg_frame.scale,
            ));
            // `Main.cs:58425`: `HorizonRenderer.DrawHorizon()` right after
            // `spriteBatchBeginner.Begin` (`:58424`), before `sceneArea` /
            // `DrawStarsInBackground` (`:58441`) / `DrawSunAndMoon` (`:58445`) /
            // `DrawSurfaceBG` (`:58447`). `NextHorizonRenderer.cs:74-99` returns
            // early unless `Main.ShouldDrawSurfaceBackground()` (`mapFullscreen`
            // was forced false for the head at `:58381`, and the capture is never
            // `gameMenu`). `DrawSimpleSurfaceBackground` (`:58374`) already ran in
            // the `tileBatch` pass: flush the back batch so the dither drawers +
            // sunrise/sunset sheets paint over it. The head transform maps
            // logical `q -> fb = origin + scale * q` (`:58412-58418`), so push
            // through `push_screen` with the inverse pre-camera (`zoom = 1`,
            // logical screen) and render with `camera = 0`, `zoom = scale`.
            // A07-0225: capture never runs during world generation, so the
            // generation-only `remixWorldGen`/`drunkWorldGen` statics are false.
            if crate::render::sky::should_draw_surface_background(
                self.cw.world.seeds.contains(tr_core::seeds::SeedFlags::REMIX),
                false,
                false,
                false,
                false,
            ) {
                self.renderer.render_back(
                    self.gpu,
                    &fb,
                    camera.to_array(),
                    1.0,
                    self.cw.anim_time,
                    None,
                );
                self.renderer.begin_back_batch();
                let head_logical = capture_bg_frame.screen_logical;
                let horizon_cam = (capture_bg_frame.origin
                    - Vec2::splat(FB as f32 * 0.5))
                    / capture_bg_frame.scale
                    + head_logical * 0.5;
                crate::render::sky::draw_horizon(
                    &mut self.renderer,
                    horizon_cam,
                    1.0,
                    head_logical,
                    self.cw.world,
                    self.cw.sky,
                    capture_bg_head_y,
                    sky_back.tint,
                    self.cw.background_enabled,
                    &bg_front,
                    self.cw.world.time,
                    self.cw.world.day_time,
                    sky_back.atmo,
                    self.cw.rain_cloud_alpha,
                    self.cw.mushroom_influence,
                    self.cw.world.eclipse,
                    false,
                    // A07-0106: `WorldGen.drunkWorldGen` is generation-only
                    // (and `gameMenu` is false here anyway): never the
                    // persisted world seed.
                    false,
                );
                self.renderer.render_back(
                    self.gpu,
                    &fb,
                    [0.0, 0.0],
                    capture_bg_frame.scale,
                    self.cw.anim_time,
                    None,
                );
                self.renderer.begin_back_batch();
            }
            // `Main.cs:58433-58438`: the cloud field is scaled by
            // `vector7 = (screenWidth, screenHeight) / (num6, num7)` for the
            // head and restored after; the port's cloud field is drawn
            // unscaled from the live pool (documented approximation).
            // `Main.cs:58439-58442`: `DrawStarsInBackground(sceneArea,
            // artificial: false)` — the natural star field, gated on
            // `screenPosition.Y < worldSurface * 16 + 16 && shimmerAlpha != 1f`
            // (`DrawStarsInBackground` itself also returns on `netMode == 2`),
            // drawn under the head `sceneArea` + `spriteBatchBeginner` transform.
            if self.cw.net_mode != 2
                && self.cw.shimmer_alpha != 1.0
                && (capture_bg_head_y as f64) < self.cw.world.world_surface * 16.0 + 16.0
            {
                crate::render::sky::draw_stars_in_background(
                    &mut self.renderer,
                    camera,
                    screen,
                    1.0,
                    capture_bg_frame.scale,
                    capture_bg_frame.origin,
                    self.cw.world,
                    &mut *self.cw.stars,
                    &self.cw.sky.stars,
                    sky_back.tint,
                    self.cw.shimmer_alpha,
                    self.cw.graveyard_visual_intensity,
                    self.cw.rain_cloud_alpha,
                    sky_back.atmo,
                    false,
                    Vec2::new(capture_scene_width, capture_scene_height),
                    head_scene_top as f32,
                    false,
                    None,
                );
            }
            // `Main.cs:58443-58446`: `if ((double)(screenPosition.Y / 16f) <
            // worldSurface + 2.0) DrawSunAndMoon(...)`.
            if ((capture_bg_head_y / 16.0_f32) as f64) < self.cw.world.world_surface + 2.0 {
                draw_sun_and_moon_capture(
                    &mut self.renderer,
                    camera,
                    1.0,
                    screen,
                    &self.cw.world,
                    self.cw.sky,
                    self.cw.world.time,
                    self.cw.world.day_time,
                    head_scene_top,
                    capture_scene_width,
                    sky_back.atmo,
                    self.cw.rain_cloud_alpha,
                    sky_back.mushroom_biome,
                    self.cw.mushroom_influence,
                    self.cw.world.eclipse,
                    sky_back.sun,
                    sky_back.moon,
                    player_head_slot,
                    // `Main.cs:58423-58424`: the sun/moon draw inside the
                    // `spriteBatchBeginner` transform (`fb = origin + scale * local`).
                    capture_bg_frame.origin,
                    capture_bg_frame.scale,
                );
            }
            // `Main.cs:58447` — `DrawSurfaceBG(spriteBatchBeginner,
            // verticalParallaxOverride)` at the chunk camera with the
            // capture-only bg-alpha arrays and the live storm/sky inputs
            // (`Main.cloudBGAlpha` + the active `SkyManager` skies, which
            // `DrawCapture` never resets); `DrawSimpleSurfaceBackground`/
            // `DrawSunAndMoon` already landed earlier in this same batch.
            // `Main.cs:58432-58438`: `vector7 = (screenWidth, screenHeight) /
            // (num6, num7)` — `num6/num7` are the LIVE screen over the
            // background `RenderZoom` (`:58364-58366`, independent of the CSE
            // branch) and `screenWidth/Height` the head's post-worldRect size
            // (`CaptureBgOverride.screen_logical`); the cloud field is scaled
            // for the head and restored after (`:58475-58478`).
            let live_screen = Vec2::new(
                self.gpu.config.width as f32,
                self.gpu.config.height as f32,
            );
            let bg_render_zoom = capture_background_zoom(live_screen);
            let cloud_num6 = (live_screen.x * (1.0 / bg_render_zoom)) as i32;
            let cloud_num7 = (live_screen.y * (1.0 / bg_render_zoom)) as i32;
            let cloud_scale = Vec2::new(
                capture_bg_frame.screen_logical.x / cloud_num6 as f32,
                capture_bg_frame.screen_logical.y / cloud_num7 as f32,
            );
            let atmo = sky_back.atmo;
            let tint = sky_back.tint;
            // The ambience draws inside `draw_surface_bg`'s logical batch:
            // `camera` is the logical view centre (`screen_tl + logical/2`) and
            // `zoom` 1 (the capture transform is applied by `render_back`), so
            // the SkyManager positions stay in the logical worldRect px.
            let amb_view_cam =
                capture_bg_frame.screen_tl + capture_bg_frame.screen_logical * 0.5;
            let amb_ctx = crate::ambience::SkyDrawCtx {
                camera: amb_view_cam,
                zoom: 1.0,
                screen: capture_bg_frame.screen_logical,
                color_of_the_skies: tint,
                atmo,
                bg_alpha_front: &bg_front,
                // `Main.BackgroundEnabled` (`Main.cs:61025`, the live
                // static `DrawSurfaceBG` reads) — the hellbat ambience
                // gate; `DrawCapture` never resets it.
                background_enabled: self.cw.background_enabled,
                world_surface: self.cw.world.world_surface,
                ocean_line: std::cell::Cell::new((0.0, 0.0)),
            };
            let mut amb_last = f32::INFINITY;
            // `Main.worldSurface * 16` — the same surface pixel line the
            // live frame hands `draw_sky` (`TILE_PX` in sky.rs).
            let surface_px = self.cw.world.world_surface as f32 * 16.0;
            let mut hell_bottom = 0.0;
            // `Main.cs:58423`/`:58447`: `DrawSurfaceBG` runs under the head's
            // `spriteBatchBeginner` transform (`fb = origin + scale * local`).
            // The stars/sun above were pushed in framebuffer px under the chunk
            // camera; flush them first, then push `DrawSurfaceBG` in the
            // logical space (`screen_tl`, zoom 1) and render it with the
            // compensating capture camera (`screen_tl - (origin - FB/2)/scale`,
            // zoom `scale`), which maps every pushed logical `p` to
            // `origin + scale * p`.
            self.renderer.render_back(
                self.gpu,
                &fb,
                camera.to_array(),
                1.0,
                self.cw.anim_time,
                None,
            );
            self.renderer.begin_back_batch();
            crate::render::sky::draw_surface_bg(
                &mut self.renderer,
                camera,
                1.0,
                screen,
                self.cw.world,
                self.cw.sky,
                self.cw.cloud_field,
                surface_px,
                tint,
                atmo,
                false,
                // `SkyManager`'s active skies: the `SlimeSky`/`SandstormSky`
                // strata and the sandstorm severity (`Main.cs:61076-61113`).
                self.cw.slime_sky.is_active().then_some(self.cw.slime_sky),
                self.cw.event_skies,
                self.cw.forest_hills,
                self.cw.flash_power,
                self.cw
                    .sandstorm_sky
                    .is_active()
                    .then_some(self.cw.sandstorm_sky),
                self.cw.sandstorm_severity,
                &*self.cw.light,
                0.0,
                &mut hell_bottom,
                capture_metrics
                    .as_ref()
                    .expect("capture_background head carries the override metrics"),
                &mut *self.cw.ug_back,
                0.0,
                self.cw.lantern_sky,
                self.cw.anim_time % 3600.0,
                &bg_front,
                &bg_far,
                tint,
                // `Main.cloudBGAlpha` (`rain.cloud_bg()`): the storm-cloud
                // banks `DrawSurfaceBG` draws when `cloudBGAlpha > 0`
                // (`Main.cs:61043-61115`); `DrawCapture` never resets it.
                self.cw.cloud_bg,
                // `Main.cs:61025`: `DrawSurfaceBG` reads the LIVE
                // `Main.BackgroundEnabled` (`if (BackgroundEnabled)` at
                // `:61025`, `:61119`, `:61185`, `:61200`); `DrawCapture`
                // never resets it, so the capture honours the Backgrounds
                // toggle like the live frame (`frame/draw.rs`).
                self.cw.background_enabled,
                self.cw.anim_time,
                self.cw.counter,
                self.cw.mouse_text_color,
                // The live `AmbientSky` entities at the depth boundaries.
                self.cw.ambience,
                &*self.cw.lookups,
                &amb_ctx,
                &mut amb_last,
                // J5-13/J5 capture: the C# `DrawCapture` reads the LIVE
                // `Main.GameZoomTarget`/`Main.time`/`Main.dayTime`/
                // `Main.cloudAlpha`/`SmoothedMushroomLightInfluence`/
                // `Main.eclipse` — it does not zero them.
                self.cw.game_zoom,
                self.cw.world.time,
                self.cw.world.day_time,
                self.cw.rain_cloud_alpha,
                self.cw.mushroom_influence,
                self.cw.world.eclipse,
                self.cw.graveyard_visual_intensity,
                self.cw.wind.speed_current,
                self.cw.world.day_rate(),
                self.cw.allow_sky_movement,
                // The capture renders a world, never the menu backdrop.
                false,
                // `Main.cs:58384-58447`: the captureBackground head re-frame
                // (`verticalParallaxOverride` `:58403`, capture `scAdj`
                // `:58411`, num12/RenderZoom transform, worldRect clamp).
                Some(capture_bg_frame),
                // `Main.cs:58432-58438`: cloud positions * vector7.
                cloud_scale,
                // A07-0225: capture never generates (`remixWorldGen`/`drunkWorldGen` false).
                false,
                false,
            );
            // `Main.cs:58423`/`:58447`: render the `DrawSurfaceBG` logical batch
            // through the capture transform `fb = origin + scale * local`
            // (`render_back` zoom = scale, camera compensating for `origin`).
            let bg_render_cam = capture_bg_frame.screen_tl
                - (capture_bg_frame.origin - Vec2::splat(FB as f32 * 0.5))
                    / capture_bg_frame.scale;
            self.renderer.render_back(
                self.gpu,
                &fb,
                bg_render_cam.to_array(),
                capture_bg_frame.scale,
                self.cw.anim_time,
                None,
            );
            self.renderer.begin_back_batch();
            // `Main.cs:58448-58473` (`DrawUnderworldBackground`): the hell
            // parallax stack right after `DrawSurfaceBG`, still inside the
            // captureBackground head (before MoonMoon / background liquid).
            // A07-0011 / Main.cs:58448-58451: the CSE arm calls
            // `DrawUnderworldBackground(GameZoomTarget)` inside the SAME
            // `spriteBatchBeginner` opened at `:58424` (no re-Begin), so the
            // stack draws in the live bg LOGICAL frame (`Main.screenPosition =
            // worldRect.TopLeft()`, `Main.screenWidth/Height = worldRect.Width/
            // Height`) mapped by the head transform — not in a fresh 2048²
            // chunk-camera batch. Logical triple (`screen_tl`, zoom 1,
            // `screen_logical`) rendered through `bg_render_cam` +
            // `capture_bg_frame.scale`, like `draw_surface_bg` right above.
            // The else arm re-frames onto the underworld band with
            // `zoomForPushUp = 1` (pushUp 0, `:58452-58473`).
            if settings.camera_space_effects {
                crate::render::sky::draw_underworld_background(
                    &mut self.renderer,
                    // Logical view centre = `worldRect.TopLeft() + size/2`.
                    amb_view_cam,
                    1.0,
                    // `DrawCapture` hands the LIVE `GameZoomTarget` to the
                    // hell stack's push-up (`Main.cs:58450`).
                    self.cw.game_zoom,
                    capture_bg_frame.screen_logical,
                    self.cw.world,
                    self.cw.sky,
                    self.cw.anim_time % 3600.0,
                    self.cw.flash_power[12],
                    true,
                    // A07-0224: the `SkyManager` bands + the `mapFullscreen`
                    // flush gate (`DrawCapture` forced `mapFullscreen = false`
                    // for the head, `:58381`).
                    false,
                    tint,
                    surface_px,
                    false,
                    self.cw.ambience,
                    &*self.cw.lookups,
                    &amb_ctx,
                    self.cw.event_skies,
                    self.cw.slime_sky.is_active().then_some(self.cw.slime_sky),
                    self.cw
                        .sandstorm_sky
                        .is_active()
                        .then_some(self.cw.sandstorm_sky),
                    self.cw.sandstorm_severity,
                    self.cw.lantern_sky,
                );
                self.renderer.render_back(
                    self.gpu,
                    &fb,
                    bg_render_cam.to_array(),
                    capture_bg_frame.scale,
                    self.cw.anim_time,
                    None,
                );
            } else {
                // `Main.cs:58454-58473`: the band intersection re-frame
                // (`underworld_capture_camera_override`); `vector4` is the
                // CHUNK's saved `screenPosition` = `(area.X*16, area.Y*16)`
                // (`:58305`/`:58379`), not the captureBackground head worldRect
                // top-left (A07-0012).
                let world = self.cw.world;
                let ow = crate::render::bg_target::underworld_capture_camera_override(
                    [
                        settings.area.x,
                        settings.area.y,
                        settings.area.width,
                        settings.area.height,
                    ],
                    world.width,
                    world.height,
                    world.height - 200,
                    1200,
                    [screen_position.x, screen_position.y],
                );
                let ow_sp = Vec2::new(ow.screen_position[0], ow.screen_position[1]);
                let ow_screen = Vec2::new(ow.screen_size[0], ow.screen_size[1]);
                let ow_camera = ow_sp + ow_screen * 0.5;
                // C# maps `plan -> plan * scale - t` (`:58464-58469`); the
                // render_back camera below realises that transform
                // (`screen = (world - cam) * zoom + FB/2`, zoom = scale).
                let ow_t = Vec2::new(
                    ow.translation_sub[0],
                    ow.translation_sub[1] + ow.translation_sub_y_extra,
                );
                let ow_render_cam =
                    ow_sp + (Vec2::splat(FB as f32 * 0.5) + ow_t) / ow.scale;
                crate::render::sky::draw_underworld_background(
                    &mut self.renderer,
                    ow_camera,
                    1.0,
                    // `DrawUnderworldBackground()` default `zoomForPushUp = 1`
                    // (`Main.cs:54123`, `:58472`): pushUp 0.
                    1.0,
                    ow_screen,
                    world,
                    self.cw.sky,
                    self.cw.anim_time % 3600.0,
                    self.cw.flash_power[12],
                    true,
                    // A07-0224: the `SkyManager` bands + the `mapFullscreen`
                    // flush gate (`DrawCapture` forced `mapFullscreen = false`
                    // for the head, `:58381`).
                    false,
                    tint,
                    surface_px,
                    false,
                    self.cw.ambience,
                    &*self.cw.lookups,
                    &amb_ctx,
                    self.cw.event_skies,
                    self.cw.slime_sky.is_active().then_some(self.cw.slime_sky),
                    self.cw
                        .sandstorm_sky
                        .is_active()
                        .then_some(self.cw.sandstorm_sky),
                    self.cw.sandstorm_severity,
                    self.cw.lantern_sky,
                );
                self.renderer.render_back(
                    self.gpu,
                    &fb,
                    ow_render_cam.to_array(),
                    ow.scale,
                    self.cw.anim_time,
                    None,
                );
            }
            self.renderer.restore_back(parked);
        }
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
        // a07-0008: `DrawCapture`'s `DrawTiles` calls share the App's one
        // persistent `TileDrawing._rand` stream (`cw.tile_draw_rand`,
        // `TileDrawing.cs:104,191`); the chunk halves advance it in order.
        // The chunk renders through a CAPTURE-SIZED family, not the App's live
        // family: the live layer targets are backbuffer-sized
        // (`init_target_layout`'s `min(backbuffer, 1920) + 2*osr`), while the
        // chunk is a 2048² framebuffer (`Main.cs:58303-58305`,
        // `CaptureCamera.cs:97`). Passing the 2048² chunk size as the layout
        // backbuffer with the 2048 render-target cap shrinks `offScreenRange`
        // to 0 (`Main.cs:58175-58181`: `(2048 - 2048) / 2`), so every layer is
        // `2048 × 2048` and `UpdateContent`'s screen override is the full
        // 2048² chunk — pixel-for-pixel what `Main.DrawCapture` draws straight
        // into `_frameBuffer` at zoom 1. The family is App-owned beside
        // `frame_buffer`/`scaled_buffer`: allocated once per capture and
        // reused across every chunk (`CaptureCamera.cs:97-100`), cleared at
        // capture finish.
        let format = gpu.config.format;
        let capture_family = self.capture_family.get_or_insert_with(|| {
            RenderTargetFamily::init(
                &gpu.device,
                format,
                (FB, FB),
                true,
                true,
                tr_render::RENDER_TARGET_MAX_REACH,
            )
        });
        // C0681 — `Main.cs:58361`: `LiquidRenderer.Instance.PrepareDraw(drawArea)`
        // runs ONCE per chunk before both `DrawLiquid` composites
        // (`:58506` bg, `:58635` fg); build the liquid draw list once here and
        // reuse it for the BackWater and Water layer callbacks.
        let liquid_cam = screen_position + chunk_screen * 0.5;
        let (lx0, ly0, lx1, ly1) = capture_liquid_rect(cw.world, liquid_cam, chunk_screen);
        let liquid_draws = tr_core::liquid_draw::build(cw.world, lx0, ly0, lx1, ly1);
        // `Main.cs:58574`/`:58599`: the capture's `DrawTiles(solidLayer: false)`
        // runs BEFORE `DrawTiles(solidLayer: true)` on the one
        // `TileDrawing._rand` stream, so the capture family renders/consumes
        // Tile2 (non-solid) before Tile (solid) (c0393).
        tr_render::render_to_targets_tile2_first(
            &mut *capture_family,
            &gpu.device,
            &gpu.queue,
            true,
            false,
            99,
            [camera.x, camera.y],
            [screen.x, screen.y],
            |layer, view, cam| {
                render_capture_layer(
                    gpu, renderer, cw, layer, view, cam, &liquid_alpha, &liquid_draws, ws,
                    capture_background, capture_metrics.as_ref(), chunk_screen, screen_position,
                );
            },
        );
        // `render_capture_layer` restores `None` at the end of each layer
        // callback; the direct-to-fb passes below draw against the 2048²
        // framebuffer and need the matching screen-size override.
        renderer.set_screen_override(Some([FB as f32, FB as f32]));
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
                let (empress_ctx, party, filter) =
                    crate::app::capture_entities::capture_npc_ctx(
                        self.cw.world,
                        &*self.cw.lookups,
                        self.cw.party_is_up,
                        self.cw.latest_filter_strength,
                        ents.player,
                    );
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
                    empress_ctx,
                    party,
                    filter,
                    Some(&*self.cw.lookups),
                    // A07-0055 — the capture's shared `Main.rand` stream.
                    &mut *self.cw.main_rand,
                );
                renderer.render_world_only(gpu, &fb, camera.to_array(), 1.0, self.cw.anim_time, None);
            }
        }
        // `Main.cs:58495-58500` — between the MoonMoon batch (`:58492`) and
        // `DrawBlack`/`DrawLiquid(bg: true)` (`:58501-58506`): a full-screen
        // black `MagicPixel` quad at alpha `Main.shimmerAlpha` when
        // `shimmerAlpha > 0 && captureBackground` (`offScreenRange` is 0 for
        // the 2048 capture, `Main.cs:58175-58181`).
        if capture_background && self.cw.shimmer_alpha > 0.0 {
            let uv = renderer.white_uv();
            renderer.begin_world_batch();
            renderer.push_sprite(
                [camera.x - screen.x * 0.5, camera.y - screen.y * 0.5],
                [screen.x, screen.y],
                uv,
                [0.0, 0.0, 0.0, self.cw.shimmer_alpha],
            );
            renderer.render_world_only(gpu, &fb, camera.to_array(), 1.0, anim_time, None);
        }
        // `DrawLiquid(bg: true, ...)` (`:56895-56901`): the background liquid
        // pass (the `BackWater` target) draws before `DrawBackground`/`DrawWalls`.
        composite_capture(gpu, renderer, &*capture_family, self.compositor, camera, screen, &fb, anim_time, SceneLayer::BackWater);
        // `Main.cs:58514-58533`: the artificial star pass after
        // `DrawLiquid(bg: true)` (`:58506`) and before `DrawBackground`
        // (`:58537`) — `(shimmerAlpha > 0f) & captureBackground`. The
        // `CameraSpaceEffects` arm reuses the head `sceneArea` +
        // `spriteBatchBeginner` transform (`sceneArea2 = sceneArea`,
        // `spriteBatchBeginner2 = spriteBatchBeginner`); the else arm fits the
        // WHOLE capture area: `num19 = clamp(max(Area.Width, Area.Height)*16 /
        // 2048, 1, 3)`, `sceneArea2 = { totalWidth = ceil(Area.Width*16/num19),
        // totalHeight = ceil(Area.Height*16/num19), bgTopY = 0 }` under
        // `Scale(num19) * Translate(Area.TopLeft*16 - screenPosition)`.
        if capture_background
            && self.cw.shimmer_alpha > 0.0
            && self.cw.net_mode != 2
        {
            let (art_w, art_h, art_top, art_origin, art_scale) =
                if settings.camera_space_effects {
                    capture_head_scene.unwrap_or((0.0, 0.0, 0.0, Vec2::ZERO, 1.0))
                } else {
                    let num19 = (((settings.area.width.max(settings.area.height) * 16) as f32)
                        / 2048.0)
                        .clamp(1.0, 3.0);
                    let total_w = (((settings.area.width * 16) as f32) / num19).ceil();
                    let total_h = (((settings.area.height * 16) as f32) / num19).ceil();
                    let area_tl = Vec2::new(
                        (settings.area.x * 16) as f32,
                        (settings.area.y * 16) as f32,
                    );
                    (
                        total_w,
                        total_h,
                        0.0,
                        // A07-0013 / Main.cs:58527: `Scale(num19) *
                        // Translate(Area.TopLeft*16 - screenPosition)` — XNA
                        // row-vector `p * S * T` scales the point only; the
                        // translation is NOT multiplied by `num19`.
                        area_tl - screen_position,
                        num19,
                    )
                };
            let parked = renderer.take_back();
            renderer.begin_back_batch();
            crate::render::sky::draw_stars_in_background(
                renderer,
                camera,
                screen,
                1.0,
                art_scale,
                art_origin,
                self.cw.world,
                &mut *self.cw.stars,
                &self.cw.sky.stars,
                sky_back.tint,
                self.cw.shimmer_alpha,
                self.cw.graveyard_visual_intensity,
                self.cw.rain_cloud_alpha,
                sky_back.atmo,
                false,
                Vec2::new(art_w, art_h),
                art_top,
                true,
                None,
            );
            renderer.render_back(gpu, &fb, camera.to_array(), 1.0, anim_time, None);
            renderer.restore_back(parked);
        }
        composite_capture(gpu, renderer, &*capture_family, self.compositor, camera, screen, &fb, anim_time, SceneLayer::Background);
        composite_capture(gpu, renderer, &*capture_family, self.compositor, camera, screen, &fb, anim_time, SceneLayer::Wall);
        if let Some(ents) = self.entities.as_ref() {
            crate::app::capture_entities::draw_capture_mid_entities(
                gpu, renderer, &mut self.cw, ents, camera, screen, &fb, capture_entities,
            );
        }
        composite_capture(gpu, renderer, &*capture_family, self.compositor, camera, screen, &fb, anim_time, SceneLayer::Tile2);
        // `Main.cs:58576` — `DrawTileEntities(solidLayer: false)` right after
        // `DrawTiles(solidLayer: false)` (`:58574`) and before the waterfalls
        // (`:58582`): `PostDrawTiles(false)` (`TileDrawing.cs:414-434`) draws
        // the multi-tile vines, trees/foliage and hanging vines. The
        // ScreenExtras tail replays the roots the Tile2
        // callback parked in the scratch.
        let tile_cam = screen_position + chunk_screen * 0.5;
        let tile_screen = chunk_screen;
        // C0011: `draw_capture_mid_entities` staged the behind-tiles NPC pass
        // (`DrawNPCs(behindTiles: true)`, `Main.cs:58586-58592`) into the world
        // range. `begin_world_batch` below clears `world`, so park those quads
        // BEFORE the ScreenExtras batch and hand them to the waterfall seam
        // (taking them after the batch collected the ScreenExtras quads
        // instead, drawing them twice and dropping the behind-tiles NPCs).
        let staged_npcs = renderer.take_world();
        renderer.begin_world_batch();
        let _ = draw_capture_tiles(
            renderer, &mut self.cw, TileFilter::ScreenExtras, tile_cam, tile_screen, &liquid_alpha, ws,
        );
        // C0168: `DrawTileEntities(false)` -> `PostDrawTiles(false)` also draws
        // the void lenses, teleportation pylons and Master trophies
        // (`TileDrawing.cs:428-430`, bodies `:8781`/`:8825`/`:8895`). The
        // helper pushes screen-space fx quads (`push_fx_sprite_rot`), so park
        // the live fx range, push into a clean range, render the world batch
        // (ScreenExtras) and then the fx quads, and restore the parked range.
        // The draw's pylon/void-lens `AddLight` goes to a scratch list: the
        // capture light pass already ran (`Lighting.LightTiles`), and the C#
        // capture's draw-time `AddLight` likewise reaches only the NEXT light
        // pass. `CaptureWorld` carries no smart-interact highlight, so the
        // selection glow is off in captures (the sprites themselves draw).
        let parked_fx = std::mem::take(&mut renderer.fx);
        {
            let special_env = crate::render::pylons::SpecialEnv {
                global_time: anim_time % 3600.0,
                pylon_counter: self.cw.tile_anim.tile_frame_counter[597].max(0) as u32,
                lens_counter: self.cw.tile_anim.tile_frame_counter[491].max(0) as u32,
                show_invisible: capture_show_invisible(&self.cw),
            };
            let no_highlight = crate::render::tile_outlines::HighlightArea {
                coords: &[],
                selected: &[],
                hide_ui: false,
                lx: 0,
                ly: 0,
                hx: 0,
                hy: 0,
            };
            let mut scratch_lights = crate::entity_lights::EntityLights::default();
            let _ = crate::render::pylons::draw_pylons_trophies_void(
                renderer,
                self.cw.world,
                self.cw.light,
                self.cw.style,
                tile_cam,
                1.0,
                tile_screen,
                anim_time,
                &special_env,
                self.cw.game_paused,
                self.cw.allow_misc_dust,
                &mut scratch_lights,
                &mut *self.cw.tile_draw_rand,
                &mut *self.cw.main_rand,
                &mut *self.cw.dust,
                self.cw.spawn_ctx,
                &no_highlight,
            );
        }
        renderer.render_world_only(gpu, &fb, camera.to_array(), 1.0, anim_time, None);
        renderer.render_fx_only(
            gpu,
            &fb,
            [FB as f32 * 0.5, FB as f32 * 0.5],
            1.0,
            anim_time,
        );
        renderer.fx = parked_fx;
        if capture_entities {
            if let Some(ents) = self.entities.as_mut() {
                crate::app::capture_entities::draw_capture_waterfalls(
                    gpu, renderer, &mut self.cw, ents, camera, screen, chunk_screen,
                    &fb, &liquid_alpha, staged_npcs,
                );
            }
        }
        composite_capture(gpu, renderer, &*capture_family, self.compositor, camera, screen, &fb, anim_time, SceneLayer::Tile);
        // `Main.cs:58601` — `DrawTileEntities(solidLayer: true)` right after
        // `DrawTiles(solidLayer: true)` (`:58599`) and before the entity tail
        // (`:58602`): `PostDrawTiles(true)` (`TileDrawing.cs:440-446` —
        // `DrawEntities_HatRacks` + `DrawEntities_DisplayDolls`) plus the
        // tile-entity furniture (`te_furniture::draw`: item frames, food
        // platters, weapon racks, hat racks and display dolls). The furniture
        // pushes screen-space quads into the fx range, so park the live fx
        // range, shift the new quads into the chunk world range and render
        // them into the framebuffer.
        {
            let parked_fx = std::mem::take(&mut renderer.fx);
            crate::render::te_furniture::draw(
                renderer,
                &crate::render::te_furniture::TeDrawCtx {
                    world: self.cw.world,
                    lookups: &*self.cw.lookups,
                    player_assets: self.cw.player_assets,
                    light: &*self.cw.light,
                    style: self.cw.style,
                    anim_time: self.cw.anim_time,
                    // The capture clock is pinned to the 1/60 s fixed step
                    // (`frame.rs` frame_head), so anim_time*60 is the tick.
                    item_anim_ticks: (self.cw.anim_time * 60.0) as u32,
                    camera,
                    zoom: 1.0,
                    screen,
                    ess_scale: self.cw.ess_scale,
                    disco: self.cw.params.disco,
                    local_misc_counter: self
                        .entities
                        .as_ref()
                        .and_then(|e| e.player)
                        .map_or(0, |p| p.misc_counter),
                    mouse_text_color: self.cw.mouse_text_color,
                    player_colors: crate::ui::PlayerColors::from_player(
                        self.entities.as_ref().and_then(|e| e.player),
                    ),
                },
            );
            let mut furniture = std::mem::take(&mut renderer.fx);
            let origin = camera - screen * 0.5;
            for s in &mut furniture {
                s.pos[0] += origin.x;
                s.pos[1] += origin.y;
            }
            renderer.begin_world_batch();
            renderer.world.extend(furniture);
            renderer.render_world_only(gpu, &fb, camera.to_array(), 1.0, anim_time, None);
            renderer.fx = parked_fx;
        }
        if capture_entities {
            if let Some(ents) = self.entities.as_mut() {
                crate::app::capture_entities::draw_capture_entity_tail(
                    gpu, renderer, &mut self.cw, ents, camera, screen, &fb, &liquid_alpha,
                );
            }
        }
        composite_capture(gpu, renderer, &*capture_family, self.compositor, camera, screen, &fb, anim_time, SceneLayer::Water);
        // `Main.cs:58641-58644` — the `if (captureMech) { ... DrawWires(); }`
        // tail: the wire/actuator overlay draws AFTER the foreground liquid and
        // before the readback. `capture_mech` is the `WiresUI.Settings.DrawWires`
        // gate captured at `StartCamera`; `DrawWires` itself reads the LIVE
        // HideWires + lens channel selectors (`Main.cs:59851-59870`), threaded
        // through `CaptureWorld::wire_view`.
        if settings.capture_mech {
            let view = &self.cw.wire_view;
            renderer.begin_world_batch();
            crate::render::wires::draw_wires(
                renderer,
                self.cw.world,
                &*self.cw.light,
                self.cw.style,
                camera,
                1.0,
                screen,
                view,
            );
            renderer.render_world_only(gpu, &fb, camera.to_array(), 1.0, self.cw.anim_time, None);
        }
        // `Main.cs:58647` — `DrawCachedProjs(DrawCacheProjsOverWiresUI)`: the
        // layer-5 projectiles (the 651 kite) draw after the foreground liquid
        // composite (`:58635-58640`) and the `DrawWires` overlay
        // (`:58641-58644`), before the map overlay / lens flare. The bucket is
        // `CaptureProjDraws`' layer 5 (`CacheProjDraws` `:39208-39210`).
        if capture_entities {
            if let Some(ents) = self.entities.as_mut() {
                crate::app::capture_entities::draw_capture_proj_layer(
                    gpu, renderer, &mut self.cw, ents, camera, &fb, 5,
                );
            }
        }
        // `Main.cs:58648-58662` — the `mapEnabled` unrevealed-tile black
        // overlay: after `DrawWires` (`:58643`) + the over-wires projectiles
        // (`:58647`) and before the lens flare (`:58663`), every cell of the
        // capture area whose `Map.IsRevealed` (`_tiles[x, y].Light > 0`,
        // `WorldMap.cs:44-47`) is false is filled with an opaque 16×16
        // `BlackTile` quad (`world * 16 - screenPosition`, chunk-relative).
        if self.cw.map_enabled {
            if let Some(map_tiles) = self.cw.map_tiles {
                let width = self.cw.world.width as usize;
                let white = renderer.white_uv();
                renderer.begin_world_batch();
                for n in area.x..area.x + area.width {
                    for m in area.y..area.y + area.height {
                        if n < 0 || m < 0 || n >= self.cw.world.width || m >= self.cw.world.height {
                            continue;
                        }
                        let idx = m as usize * width + n as usize;
                        if map_tiles
                            .get(idx)
                            .is_some_and(|t| !tr_core::map::is_revealed(*t))
                        {
                            renderer.push_sprite(
                                [(n * 16) as f32, (m * 16) as f32],
                                [16.0, 16.0],
                                white,
                                [0.0, 0.0, 0.0, 1.0],
                            );
                        }
                    }
                }
                renderer.render_world_only(
                    gpu,
                    &fb,
                    camera.to_array(),
                    1.0,
                    self.cw.anim_time,
                    None,
                );
            }
        }
        // `Main.cs:58663-58672` — the `captureBackground &&
        // settings.CameraSpaceEffects` lens-flare tail: after `DrawWires`
        // (`:58643`) and before `camera.EndDrawCapture` (`:58679`) the C#
        // restores the live `LastCelestialBodyPosition` / `screenPosition`
        // and runs `HorizonRenderer.DrawLensFlare()`. The port's flare rides
        // the screen-space `fx` range through the same `draw_lens_flare`
        // call the live frame makes (`frame/draw.rs`), with the live screen
        // size, the snapped background zoom (`BackgroundViewMatrix.
        // RenderZoom`, `:58665-58666`) and the live view top
        // (`CaptureWorld::live_screen_position_y`, the C# `vector.Y` at
        // `:58669`), then renders the fx range straight into the 2048²
        // framebuffer at the origin (the C# live background transform).
        if settings.capture_background && settings.camera_space_effects {
            let live_screen = Vec2::new(
                self.gpu.config.width as f32,
                self.gpu.config.height as f32,
            );
            let bg_zoom = capture_background_zoom(live_screen);
            // `Main.screenPosition.Y` at the flare is the live `vector`
            // (`:58299`/`:58669`); `draw_lens_flare` derives both the
            // background view top (`camera.y - screen.y * 0.5 / bg_zoom`)
            // and the unscaled `screenPosition.Y` from `camera.y`.
            let lens_camera = Vec2::new(
                live_screen.x * 0.5,
                self.cw.live_screen_position_y + live_screen.y * 0.5,
            );
            let remix = self
                .cw
                .world
                .seeds
                .contains(tr_core::seeds::SeedFlags::REMIX);
            let drunk = self
                .cw
                .world
                .seeds
                .contains(tr_core::seeds::SeedFlags::DRUNK);
            // `Main.ShouldDrawSurfaceBackground` (`Main.cs:61306-61320`):
            // the live `mapFullscreen` term (`:61313-61316`), restored by
            // `DrawCapture` at `:58482` before the flare (`frame/draw.rs:4338-4340`).
            let should_draw_surface_bg =
                !remix && !(remix && drunk) && !self.cw.map_fullscreen;
            let not_retro = !matches!(
                self.cw.style.mode,
                tr_core::lighting::LightMode::Retro | tr_core::lighting::LightMode::Trippy
            );
            let player = self.entities.as_ref().and_then(|e| e.player);
            // The capture runs at the `DoDraw` head before the live frame's
            // `begin_frame`: park the live `fx` sprites so only the flare
            // renders into this chunk.
            let parked_fx = std::mem::take(&mut self.renderer.fx);
            crate::render::screen_fx::draw_lens_flare(
                &mut *self.renderer,
                &*self.cw.lookups,
                &self.cw.world,
                player,
                lens_camera,
                bg_zoom,
                live_screen,
                sky_back.atmo,
                self.cw.rain_cloud_alpha,
                self.cw.mushroom_influence,
                should_draw_surface_bg,
                // `HorizonHelper.SunVisibilityEnabled` (`HorizonHelper.cs:42`)
                // latches `_targetUpToDate` from the live `DoDraw`'s
                // `UpdateSunVisibility` over the live user setting
                // `Main.ForegroundSunlightEffects`; `DrawCapture`'s temporary
                // override (`Main.cs:58290`) never refreshes it, so the flare
                // gates on the live `foreground_sunlight` like the live call
                // (`frame/draw.rs:4359`), not `settings.CameraSpaceEffects`.
                self.cw.foreground_sunlight && not_retro,
                // `DrawCapture` runs in the world (`Main.gameMenu` false).
                false,
                // A06-0040: the restored live `LastCelestialBodyPosition`
                // (`Main.cs:58663-58672`) was computed with `sceneArea.bgTopY`
                // pinned to 0 under `netMode == 2` (`Main.cs:63746-63749`).
                self.cw.net_mode == 2,
            );
            self.renderer.render_fx_only(
                gpu,
                &fb,
                camera.to_array(),
                1.0,
                anim_time,
            );
            self.renderer.fx = parked_fx;
        }
        // `CaptureCamera.EndDrawCapture` (`CaptureCamera.cs:230-236`,
        // `Main.cs:58676-58682`): `Filters.Scene.EndCapture(_frameBuffer,
        // _filterFrameBuffer1, _filterFrameBuffer2, screenSize, sceneSize,
        // sceneOffset)` runs the active `Filters.Scene` chain into the capture
        // framebuffer (`FilterManager.cs:134-206`). `screenTarget1` (the chunk
        // body) already holds the `skyTarget` composite (the C# skyTarget is
        // cleared transparent in `BeginDrawCapture` and stays empty in the
        // capture); no active filter is the `Color.White` passthrough draw
        // (`:198`), an active chain tints every stage by `Main.ColorOfTheSkies`
        // (`:172`/`:194` — the atmo-dimmed capture sky, `sky_back.tint`).
        // The C# chunk-relative `screenSize`/`sceneSize`/`sceneOffset` and the
        // `WaterDistortion.DrawRipples` (`settings.CameraSpaceEffects`) /
        // `ScreenShaderData.MultiChunkCapture` (`area != settings.Area`) flags
        // have no uniform in the port's `FilterParams`; the capture binds the
        // 1×1 zero water-mask fallback, so a WaterDistortion pass is the
        // identity lookup.
        let read_fb = if filtered_fb.is_some() {
            if let (Some(post), Some(driver)) =
                (self.post.as_deref_mut(), self.filter_driver)
            {
                let mut chain = driver.chain(driver.water_wanted());
                if chain.is_empty() {
                    chain.push(tr_render::FilterPass {
                        params: tr_render::FilterParams::NEUTRAL,
                        pass: tr_render::PassId::PASSTHROUGH,
                    });
                } else {
                    let tint4 = [
                        sky_back.tint[0],
                        sky_back.tint[1],
                        sky_back.tint[2],
                        1.0,
                    ];
                    for pass in chain.iter_mut() {
                        pass.params.tint = tint4;
                    }
                }
                post.apply_filters(
                    self.gpu,
                    &out_fb,
                    &chain,
                    tr_render::FilterImages {
                        noise: self.noise_tex,
                        noir_noise: self.noir_noise_tex,
                        dst_noise: self.dst_noise_tex,
                        water_mask: None,
                    },
                );
            }
            &out_fb
        } else {
            &fb
        };
        self.renderer.set_screen_override(None);
        // `UseScaling`: downscale the framebuffer into the scaled buffer
        // (`CaptureCamera.cs:196-200`) and read it back (`:202`). The C#
        // draws `_frameBuffer` (2048²) into
        // `Rectangle(0, 0, _scaledFrameBuffer.Width, _scaledFrameBuffer.Height)`
        // (`:199`, identity matrix = the full texture onto the size² target);
        // the compositor takes that source-to-destination scale as `zoom`
        // (`cam = screen / (2*zoom)` puts the quad `[0, FB]` on `[0, size]`).
        let out = if settings.use_scaling && scaled_framebuffer_size > 0 {
            let size = scaled_framebuffer_size as u32;
            let scaled = self.scaled_buffer(size);
            clear_view(self.gpu, &scaled);
            self.renderer.draw_target_scaled_with(
                self.compositor,
                self.gpu,
                &scaled,
                read_fb,
                (FB, FB),
                [0.0, 0.0],
                [FB as f32 * 0.5, FB as f32 * 0.5],
                capture_downscale_zoom(size),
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
        };
        // A06-0090 / `Main.cs:58692`: `Lighting.Initialize()` at the end of
        // `DrawCapture` rebuilds the engine (state 0, fresh maps) for the
        // live frame that resumes after the chunk.
        self.cw.light.rebuild();
        out
    }

    fn save_chunk(&mut self, chunk: &CaptureChunk, settings: &CaptureSettings, rgba: &[u8]) {
        if !save_capture_chunk_png(rgba, FB as i32, chunk, &settings.output_name) {
            eprintln!("{}", crate::lang::text("Error.CaptureError"));
        }
    }
}

/// One capture layer callback — the chunk-camera variant of the frame
/// path's [`crate::app::layer_targets`] callbacks. The biome's water style
/// overrides the liquid passes (`Main.cs:56899`/`:57026`); the `Background`
/// layer carries only the underground backdrop (`DrawBackground`,
/// `Main.cs:58537`), because the `captureBackground` head
/// (`DrawSimpleSurfaceBackground`, `DrawSunAndMoon`, `DrawSurfaceBG`,
/// `DrawUnderworldBackground`, `:58371-58486`) draws straight into the
/// framebuffer before this executor (see `render_chunk`).
#[allow(clippy::too_many_arguments)]
fn render_capture_layer(
    gpu: &tr_render::Gpu,
    renderer: &mut SpriteRenderer,
    cw: &mut CaptureWorld<'_>,
    layer: SceneLayer,
    view: &wgpu::TextureView,
    cam: LayerCamera,
    liquid_alpha: &[f32; 15],
    liquid_draws: &[tr_core::liquid_draw::LiquidDraw],
    ws: usize,
    capture_background: bool,
    capture_metrics: Option<&tr_core::scene::SceneMetrics>,
    chunk_screen: Vec2,
    screen_position: Vec2,
) {
    renderer.set_screen_override(Some(cam.screen_size));
    let layer_cam = Vec2::new(
        cam.screen_position[0] + cam.screen_size[0] * 0.5,
        cam.screen_position[1] + cam.screen_size[1] * 0.5,
    );
    let layer_screen = Vec2::new(cam.screen_size[0], cam.screen_size[1]);
    // `Main.cs:54305`/`:54312` through `DrawBackground` (`:58537`): the
    // capture's `DrawWalls`/`DrawTiles` (`:58540`/`:58574`/`:58599`) read the
    // post-background `Lighting.GlobalBrightness = 1.2 - 0.2*value` with the
    // chunk's `screenPosition`/`screenHeight` (`:58291-58292`). The layer
    // family renders Tile2/Tile BEFORE the `Background` layer (offscreen order,
    // `render_to_targets_ordered`), so latch the value the `Background`
    // callback will leave here instead of relying on callback order.
    if capture_background {
        let post_bg = crate::render::bg::pending_post_bg_global_brightness(
            screen_position.y,
            chunk_screen.y,
            cw.world.rock_layer,
            LightStyle::global_brightness(cw.params.blind),
            cw.shimmer_alpha,
            cw.sky.underground.is_some(),
        );
        cw.style.brightness = post_bg;
    }
    // `Main.cs:58291-58292`/`:58303-58305`: the capture zeroes `offScreenRange`
    // and sets `screenWidth/Height = area.Width/Height << 4` (the CHUNK's
    // pixel size) with `screenPosition = area.TopLeft() * 16`; the tile pass
    // (`DrawTiles`, solid & non-solid) draws against that chunk screen, not
    // the 2048² layer-target layout.
    let tile_screen = chunk_screen;
    let tile_cam = screen_position + chunk_screen * 0.5;
    match layer {
        SceneLayer::Tile | SceneLayer::Tile2 => {
            let filter = if layer == SceneLayer::Tile {
                TileFilter::Solid
            } else {
                TileFilter::NonSolid
            };
            renderer.begin_world_batch();
            let _ = draw_capture_tiles(renderer, cw, filter, tile_cam, tile_screen, liquid_alpha, ws);
            renderer.render_world_only(gpu, view, layer_cam.to_array(), cam.zoom, cw.anim_time, None);
        }
        SceneLayer::Wall => {
            renderer.begin_world_batch();
            // C0680 — `DrawWalls()` (`Main.cs:58540`) draws walls only: no
            // tile-cell `DrawTiles` walk. The `TileFilter::Wall` pass in
            // `draw_tiles` emits nothing (it `continue`s after per-cell light
            // work), so only `draw_wall_layer_with_sight` walks the chunk.
            let (x0, y0, x1, y1) = capture_view_rect(cw.world, tile_cam, tile_screen);
            let mut stats = TileDrawStats::default();
            // `Main.ShouldShowInvisibleBlocksAndWalls` (`Main.cs:58023-58030`):
            // the live predicate (env pin || echo monolith || perspective
            // player's `CanSeeInvisibleBlocks`), shared with the tile pass.
            let show_invisible = capture_show_invisible(cw);
            // A07-0142 / `WallDrawing.cs:62-73`: `DrawWalls` reads the live
            // `Main.gfxQuality` (the adaptive value the shared scratch carries
            // from the live frame, `frame/draw.rs`), not the wrapper's 1.0.
            crate::render::tiles::draw_wall_layer_with_sight(
                renderer, cw.world, cw.lookups, cw.atlas, cw.light,
                cw.style, cw.anim_time, cw.time_for_visuals,
                cw.scratch.gfx_quality,
                x0, y0, x1, y1,
                show_invisible, cw.params.disco, &mut stats,
                // `Main.shimmerAlpha == 1f` bails out of `DrawBlack`
                // (`Main.cs:59569`), so the wall black is skipped too.
                cw.shimmer_alpha == 1.0,
                cw.scratch.wall_anim_ticks,
                // A07-0259 / `DebugOptions.ShowUnbreakableWall`: default false.
                false,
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
            let area = crate::render::tile_pass::get_screen_draw_area(
                true,
                crate::render::tile_pass::screen_draw_origin(
                    [layer_cam.x, layer_cam.y],
                    cam.zoom,
                    [layer_screen.x, layer_screen.y],
                ),
                [layer_screen.x / cam.zoom, layer_screen.y / cam.zoom],
                192,
                cw.world.width as i32,
                cw.world.height as i32,
                false,
                false,
            );
            crate::render::liquids::draw_waters(
                renderer, cw.world, cw.lookups, cw.atlas, cw.light, cw.style,
                cw.anim_time, cw.liquid_frames, liquid_draws, pass, liquid_style, alpha,
                cw.lava_opacity, cw.time_for_visuals, &*cw.waterfall, Some(&area),
            );
            renderer.render_world_only(gpu, view, layer_cam.to_array(), cam.zoom, cw.anim_time, None);
        }
        SceneLayer::Background | SceneLayer::BackgroundSwap => {
            if capture_background {
                let parked = renderer.take_back();
                renderer.begin_back_batch();
                // `DrawBackground()` (`Main.cs:58537`): the underground
                // backdrop only, composited after the background liquid
                // (`DrawLiquid(bg: true)`, `:58506`) and before `DrawWalls`
                // (`:58540`). The `DrawSurfaceBG` + `DrawUnderworldBackground`
                // head (`:58447-58473`) runs directly into the framebuffer
                // before MoonMoon and the background liquid now (c0035).
                //
                // `Main.cs:56682-56683`: the capture forces
                // `SceneMetrics.HolyTileCount = (BackgroundIndex == 6) ?
                // HallowTileMax : 0`, so the hallow capture shows the
                // `Background_18/19` pair (and no other biome does).
                // C0682 — reuse the per-chunk override metrics; no second
                // `SceneMetrics` clone (the only difference is the one
                // `holy_tile_count` int, `Main.cs:58287-58288`).
                let capture_metrics = capture_metrics.unwrap_or(cw.metrics);
                // `Main.hellBlackBoxBottom` (`Main.cs:2661`): the persistent
                // floor line (`App::hell_black_box_bottom`) — the capture
                // reads the live static's value and `draw_background` writes
                // the new line back, like C# (`DrawCapture` never resets it).
                // `Lighting.NotRetro` (`Lighting.cs:63-73`): `DrawCapture` does
                // not reset `Lighting.Mode`; the live frame's predicate is
                // `!Retro && !Trippy` (`frame/draw.rs:1287`).
                let not_retro = !matches!(
                    cw.style.mode,
                    tr_core::lighting::LightMode::Retro | tr_core::lighting::LightMode::Trippy
                );
                // `Lighting.GlobalBrightness` (`Lighting.cs:109-116`): the live
                // `UpdateGlobalBrightness` — 1.0 while the live player is
                // blind, else 1.2 (`frame/draw.rs:3392`).
                let global_brightness = LightStyle::global_brightness(cw.params.blind);
                // `Main.caveParallax` (`Main.cs:1212`): the live slider value,
                // never reset by `DrawCapture` (`frame/draw.rs:3319`).
                let cave_parallax_live = cw.cave_parallax;
                // `Main.ShouldShowInvisibleBlocksAndWalls` (`Main.cs:58023-58030`):
                // the live predicate, same as the tile/wall passes.
                let show_invisible = capture_show_invisible(cw);
                // W4-g72 closeout delta 64d §2: the 14-arg append — the live
                // sight flag (bg wall gate), the frame's scene metrics, the
                // App's live cavern-style latch, and the unwired shimmer ramp
                // at 0.0 (draw.rs feeds 0.0 too).
                crate::render::bg::draw_background(
                    renderer, layer_cam, 1.0, layer_screen, cw.world,
                    cw.sky, cw.light, not_retro, cave_parallax_live, cw.anim_time,
                    cw.hell_black_box_bottom,
                    show_invisible, &capture_metrics, cw.ug_back,
                    cw.shimmer_alpha, cw.background_enabled,
                    global_brightness,
                    // `Main.cs:58291-58292`: DrawCapture saves and zeroes
                    // `offScreenRange` (the 2048 chunk family's pad is 0).
                    0.0,
                    // A07-0051: `DrawCapture` never resets `drawToScreen`
                    // (`Main.cs:63436-63443`); it holds under Retro/Trippy, the
                    // same predicate as `not_retro` above.
                    !not_retro,
                );
                // `Main.cs:54305`/`:54312` (through `DrawBackground`, `:58537`):
                // the pass leaves `Lighting.GlobalBrightness = 1.2 - 0.2*value`
                // for the wall/tile/entity/water passes after it (`:58540+`).
                cw.style.brightness = crate::render::bg::post_bg_global_brightness();
                renderer.render_back(gpu, view, layer_cam.to_array(), 1.0, cw.anim_time, None);
                renderer.restore_back(parked);
            }
        }
    }
    renderer.set_screen_override(None);
}

/// `Main.ShouldShowInvisibleBlocksAndWalls` read live (`Main.cs:58023-58030`,
/// `draw.rs:1663-1669`): the `TR_SHOW_INVISIBLE` pin OR the live echo
/// monolith / perspective player's `CanSeeInvisibleBlocks`. `DrawCapture`
/// never resets it, so the tile, wall and background passes share it.
pub(crate) fn capture_show_invisible(cw: &CaptureWorld<'_>) -> bool {
    crate::env::show_invisible()
        || tr_core::scene::should_show_invisible_blocks_and_walls(
            cw.metrics.echo_monolith,
            cw.perspective_player
                .is_some_and(|p| p.can_see_invisible_blocks),
        )
}

/// One `DrawTiles(solidLayer, intoRenderTargets: false)` capture pass — the
/// chunk camera, the biome's liquid alpha. The entity args stay empty: the
/// `captureEntities` arms draw through [`crate::app::capture_entities`] at
/// their C# composite sites (`Main.cs:56876-57017`), not through the tile
/// pass (the C# `DrawCapture` calls `DrawTiles` without entities too).
///
/// `Main.cs:58567`/`:58574`/`:58599`: the capture passes
/// `waterStyleOverride = (bloodMoon ? 9 : biome.WaterStyle)` to both
/// `DrawTiles` calls (`DrawTile_LiquidBehindTile` applies it before drawing,
/// `TileDrawing.cs:4048-4051`), the live player's `lavaOpacity`
/// (`TileDrawing.cs:4118-4120`) and `offScreenRange = 0` with the chunk
/// screen size (`Main.cs:58291-58292`, `:58303-58305`).
#[allow(clippy::too_many_arguments)]
fn draw_capture_tiles(
    renderer: &mut SpriteRenderer,
    cw: &mut CaptureWorld<'_>,
    filter: TileFilter,
    camera: Vec2,
    screen: Vec2,
    liquid_alpha: &[f32; 15],
    ws: usize,
) -> TileDrawStats {
    // `Main.essScale` is only read by the world-drop draw; the capture passes
    // no items (`&[]`), so a local copy is enough and the shared field stays
    // with the frame path.
    let mut cap_ess_scale = cw.ess_scale;
    let mut cap_ess_dir = 0;
    // `Main.cs:58567` — `int waterStyleOverride = (bloodMoon ? 9 : biome.WaterStyle);`
    let water_style_override = Some(if cw.world.blood_moon { 9 } else { ws });
    // `_shouldShowInvisibleBlocks = Main.ShouldShowInvisibleBlocksAndWalls()`
    // (`TileDrawing.cs:384`): tiles and walls read one live predicate.
    let show_invisible_blocks = capture_show_invisible(cw);
    // `Filters.Scene["Noir"].Opacity` (`TileDrawing.cs:1297`) — the capture
    // driver's filter board when present, else the filter is not active.
    let noir_opacity = cw
        .filter_driver
        .map_or(0.0, |d| d.board.state_opacity(tr_core::scene::FilterId::Noir));
    // A07-0143 / `TileDrawing.cs:693-699`: `TileDrawing.Draw`'s non-solid
    // pass emits the liquid-drip gores (`EmitLiquidDrops`) on the shared
    // `_rand` stream before any later `_rand` gates; the live frame path does
    // this in `frame/draw.rs` before `draw_tiles`, the capture does it before
    // the chunk's `TileFilter::NonSolid` walk. `DrawCapture` zeroes
    // `offScreenRange` (`Main.cs:58291-58292`), so the scan is pad 0 over the
    // chunk rect (`camera`/`screen` are the chunk's, zoom 1).
    if filter == TileFilter::NonSolid && !crate::env::no_wind() {
        // `Main.waterStyle = CalculateWaterStyle()` (`Main.cs:59084`) — the
        // live scene metrics, exactly like the frame path's drip feed.
        let mut water_style = crate::biome::calculate_water_style_with_fountain(
            cw.world,
            cw.metrics,
            cw.bg_style,
            cw.metrics.active_fountain_color,
        ) as i32;
        if let Some(n) = crate::env::water_style() {
            water_style = n.min(14) as i32;
        }
        crate::render::foliage::emit_liquid_drops_area(
            cw.world,
            // A07-0075: the capture is not the live direct-screen path; its
            // pad 0 is the `DrawCapture` `offScreenRange` zeroing (A07-0143).
            false,
            camera,
            1.0,
            screen,
            0,
            water_style,
            cw.metrics.zone_corrupt,
            cw.metrics.zone_crimson,
            cw.metrics.zone_hallow,
            cw.tile_draw_rand,
            cw.main_rand,
            cw.gore,
        );
    }
    draw_tiles(
        renderer,
        cw.world,
        cw.lookups,
        cw.atlas,
        camera,
        1.0,
        screen,
        // A07-0014 / Main.cs:58325-58337: the chunk light was already
        // computed in `render_chunk` from the capture biome's `tile_sky`
        // (`Lighting.LightTiles(area)` + `ApplyColorOfTheSkiesToTiles`);
        // `TileDrawing.Draw` never re-lights, and re-running
        // `compute_into_with_lights` here with the live `cw.params.sky` would
        // overwrite it.
        false,
        cw.params,
        &mut cap_ess_scale,
        &mut cap_ess_dir,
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
        // `FocusHelper.AllowMiscDustEffects` (`FocusHelper.cs:39`) =
        // `!WorldUpdateStepper.DrawnThisUpdate`; the driver feeds the live
        // stepper flag (true during capture, so this is false).
        cw.allow_misc_dust,
        cw.vine_wind_counter,
        cw.wiring,
        cw.party_is_up,
        show_invisible_blocks,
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
        cw.orb_ctx,
        cw.game_paused,
        cw.latest_filter_strength,
        // `draw_3204`: the capture path runs split filters only (`Solid` /
        // `NonSolid` / `Wall` / `ScreenExtras`, never `All` /
        // `ScreenBehindNonSolid`), so the MoonLord drama seam stays off and is
        // drawn at its own `capture_entities` seam (`Main.cs:56944-56945`).
        // The live `SceneState` still feeds the `DrawBlack` skip
        // (`Main.shimmerAlpha == 1f`, `Main.cs:59569`) and the shimmer light.
        Some(cw.scene_state),
        water_style_override,
        Some(cw.lava_opacity),
        0,
        cw.temporary_animations,
        // `_perspectivePlayer` (`TileDrawing.cs:475`): live tile flags only;
        // the entity `player` arg above stays `None`.
        cw.perspective_player,
        cw.tile_draw_rand,
        noir_opacity,
        cw.net_mode,
        cw.my_player,
        // c5263: `Main.LocalPlayer.Center.X` — the unfiltered local player
        // (`cw.perspective_player` = `self.player`, alive while dead).
        cw.perspective_player.map(|p| p.center().0),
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

/// The capture's `SetBackColor` + atmo chain (`Main.cs:58313-58327`): the
/// chunk atmo, the atmo-dimmed `Main.ColorOfTheSkies` tint, the `out sunColor`
/// / `out moonColor`, and the capture biome's `TileColor == Mushroom` flag
/// (`num4`). Shared by the direct `DrawSimpleSurfaceBackground`/
/// `DrawSunAndMoon`/`DrawSurfaceBG` head and the lens-flare tail.
struct CaptureSkyBack {
    /// The freshly computed capture atmo (`UpdateAtmosphereTransparencyToSkyColor`,
    /// `Main.cs:58326`): feeds `atmo_dim_sky` and the post-update draws
    /// (`DrawSunAndMoon`/`DrawSurfaceBG`/lens flare).
    atmo: f32,
    tint: [f32; 3],
    /// `Main.tileColor` = `ApplyColorOfTheSkiesToTiles` (`Main.cs:58325`) —
    /// the undimmed sky bytes after `ModifyHorizonLight`, before `atmo_dim_sky`.
    tile_sky: [f32; 3],
    sun: [u8; 3],
    moon: [u8; 3],
    mushroom_biome: f32,
}

/// C0170 — `UpdateAtmosphereTransparencyToSkyColor` (`Main.cs:64914-64917`):
/// `if (gameMenu || netMode == 2) { atmo = 1f; }` after the distance clamp.
/// The capture runs in-game (`gameMenu` false), so only the `net_mode == 2`
/// server branch applies.
fn capture_sky_atmo(net_mode: u8, computed: f32) -> f32 {
    if net_mode == 2 {
        1.0
    } else {
        computed
    }
}

fn capture_sky_back(
    cw: &mut CaptureWorld<'_>,
    settings: &CaptureSettings,
    chunk_height: i32,
) -> CaptureSkyBack {
    let biome = settings.biome;
    // `Main.cs:58314` vs `:58326`: `SetBackColor` runs BEFORE
    // `UpdateAtmosphereTransparencyToSkyColor`, so its rain cloud dim
    // (`Main.cs:65266`) and its `ModifyHorizonLight` tail (`:65640` ->
    // `NextHorizonRenderer.cs:205` `GetVisibilities`) read the PREVIOUS
    // `Main.atmo` (last live draw / previous capture chunk), not this
    // chunk's fresh value.
    let prev_atmo = *cw.atmo;
    // `Main.cs:56721` / `:58326`: atmo from the live screen centre when
    // `CameraSpaceEffects` is set, else `settings.Area.Center.Y * 16` — the
    // FULL capture area's centre, the SAME value for every chunk. Using the
    // per-chunk camera here made each chunk of a multi-chunk capture read a
    // different sky colour (seams in the sky band). `Rectangle.Center.Y` is
    // `Y + Height/2`.
    let atmo = if settings.camera_space_effects {
        // `Main.cs:58299-58326`: the live camera top (`vector.Y`) plus
        // `screenHeight / 2`, where `screenHeight = area.Height << 4` is the
        // CHUNK's pixel height (`:58304`). The live backbuffer-centre atmo
        // only coincides when `area.Height*16 == the live screenHeight`.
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
    // C0170 — `Main.cs:64914-64917`: `UpdateAtmosphereTransparencyToSkyColor`
    // forces `atmo = 1f` on `gameMenu || netMode == 2` (the capture runs
    // in-game, so only the server branch applies).
    let atmo = capture_sky_atmo(cw.net_mode, atmo);
    // `Main.cs:56709-56722` / `:58313-58324`: the full `SetBackColor` chain
    // with the CAPTURE biome's tile-colour influences, the live graveyard /
    // eclipse light / cloud alpha / lightning, then
    // `ApplyColorOfTheSkiesToTiles` + `UpdateAtmosphereTransparencyToSkyColor`
    // (the same `atmo` computed above).
    use crate::capture::TileColorStyle;
    let (corruption, crimson, jungle, mushroom) = match biome.tile_color {
        TileColorStyle::Corrupt => (1.0, 0.0, 0.0, 0.0),
        TileColorStyle::Crimson => (0.0, 1.0, 0.0, 0.0),
        TileColorStyle::Jungle => (0.0, 0.0, 1.0, 0.0),
        TileColorStyle::Mushroom => (0.0, 0.0, 0.0, 1.0),
        TileColorStyle::Normal => (0.0, 0.0, 0.0, 0.0),
    };
    // `InfoToSetBackColor.BloodMoonActive = (biome.WaterStyle == 9)`
    // (`Main.cs:58322`), while `DontStarveSeed.ModifyMinimumLightColorAtNight`
    // (`Main.cs:65534`) reads the bare `Main.bloodMoon` — carried separately
    // by `WorldBackColorInputs` (`sky_color.rs`). `Main.atmo` is `prev_atmo`.
    let back_inputs = tr_core::sky_color::WorldBackColorInputs {
        inputs: tr_core::sky_color::BackColorInputs {
            time: cw.world.time,
            day: cw.world.day_time,
            moon_phase: cw.world.moon_phase,
            blood_moon: biome.water_style == 9,
            eclipse: cw.world.eclipse,
            eclipse_light: *cw.eclipse_light,
            cloud_alpha: cw.rain_cloud_alpha,
            atmo: prev_atmo,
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
            // `Lighting.NotRetro` (`Lighting.cs:63-73`): `DrawCapture` never
            // resets `Lighting.Mode`; the live frame's predicate is
            // `!Retro && !Trippy` (`frame/draw.rs`).
            not_retro: !matches!(
                cw.style.mode,
                tr_core::lighting::LightMode::Retro | tr_core::lighting::LightMode::Trippy
            ),
            // C0170 / `Main.cs:58316`: `isInGameMenuOrIsServer = (gameMenu ||
            // netMode == 2)`. The capture runs in-game, so the flag is the
            // `net_mode == 2` branch (previously hard-coded `false`, which
            // mixed client SetBackColor/atmo with the netMode==2 star / lens
            // flips on a Host).
            in_game_menu_or_server: cw.net_mode == 2,
            game_menu: false,
        },
        main_blood_moon: cw.world.blood_moon,
    };
    let back = tr_core::sky_color::set_back_color(&back_inputs);
    // `Main.cs:65563-65579`: `SetBackColor` mutates the static
    // `Main.eclipseLight` (eclipse ramp / 0.01 decay) and `DrawCapture` never
    // restores it — carry the write-back to the App (next chunk + live,
    // as in `frame/draw.rs`).
    *cw.eclipse_light = back.eclipse_light;
    let mut sky_bytes = back.bg;
    // A07-0015 / Main.cs:58314-58326 + :61313-61316 + :65640: `SetBackColor`
    // (`ModifyHorizonLight`) runs BEFORE the captureBackground head forces
    // `mapFullscreen = false` (`:58381`), so its `ShouldDrawSurfaceBackground`
    // gate reads the LIVE `Main.mapFullscreen` (true while the capture is
    // started from the fullscreen map).
    let background_enabled =
        crate::render::sky::should_draw_surface_background(
            cw.world.seeds.contains(tr_core::seeds::SeedFlags::REMIX),
            false,
            cw.map_fullscreen,
            // A07-0225: capture never generates.
            false, // remixWorldGen
            false, // drunkWorldGen
        );
    if background_enabled {
        crate::render::sky::modify_horizon_light(
            &mut sky_bytes,
            cw.world.moon_phase,
            cw.world.day_time,
            cw.world.time,
            prev_atmo,
            cw.rain_cloud_alpha,
            cw.mushroom_influence,
            cw.world.eclipse,
            background_enabled,
            false,
            false,
        );
    }
    // `Main.cs:58325`: `ApplyColorOfTheSkiesToTiles` uses the undimmed sky.
    let tile_sky = tr_core::sky_color::process_tile_color(
        tr_core::sky_color::apply_sky_to_tiles(sky_bytes),
        &cw.event_skies.tile_color_skies(cw.metrics),
    )
    .map(|c| c as f32 / 255.0);
    let tint = tr_core::sky_color::atmo_dim_sky(sky_bytes, atmo).map(|c| c as f32 / 255.0);
    // `Main.cs:58326`: `UpdateAtmosphereTransparencyToSkyColor` stores the new
    // `Main.atmo` — the next capture chunk / live `SetBackColor` sees it.
    *cw.atmo = atmo;
    CaptureSkyBack {
        atmo,
        tint,
        tile_sky,
        sun: back.sun,
        moon: back.moon,
        // `Main.cs:58313`: `num4 = (biome.TileColor == Mushroom).ToInt()`.
        mushroom_biome: mushroom,
    }
}

/// The `UseScaling` downscale's `zoom` (`CaptureCamera.DrawTick`, `:199`):
/// `_spriteBatch.Draw(_frameBuffer, new Rectangle(0, 0, _scaledFrameBuffer.Width,
/// _scaledFrameBuffer.Height), Color.White)` under the identity matrix maps the
/// whole 2048² `_frameBuffer` onto the `size × size` scaled target. The port's
/// target compositor draws a `(FB, FB)` quad through
/// `(q - screen/(2*zoom)) * zoom + screen/2` with `screen = size`, so
/// `zoom = size / FB` maps `[0, FB]` onto `[0, size]`.
fn capture_downscale_zoom(size: u32) -> f32 {
    size as f32 / FB as f32
}

/// `BackgroundViewMatrix.RenderZoom.X` (`SpriteViewMatrix.cs:149-153`,
/// `Main.cs:61998`): `ForcedMinimumZoom` snapped to 1/128 with banker's
/// rounding. The capture lens-flare tail (`Main.cs:58665-58666`) sizes its
/// background space with this zoom (`num6/num7 = (int)(screenWidth/Height *
/// 1 / RenderZoom.X)`), and the live background transform scales the flare
/// sprites by it.
fn capture_background_zoom(screen: Vec2) -> f32 {
    let zoom = crate::app::App::forced_minimum_zoom((screen.x, screen.y));
    (zoom / (1.0 / 128.0)).round_ties_even() * (1.0 / 128.0)
}

/// `Main.GameViewMatrix.RenderZoom.X` (`Main.cs:63704`, `SpriteViewMatrix.cs:149-153`):
/// the live `ForcedMinimumZoom * Clamp(GameZoomTarget, 1, 2)` snapped to 1/128
/// with banker's rounding. `DrawCapture` saves that live matrix at `:58293` and
/// divides the background zoom by it (`vector5 = BackgroundViewMatrix.RenderZoom
/// / gameViewMatrix.RenderZoom`, `:58389`) — A07-0002.
fn capture_game_view_zoom(screen: Vec2, game_zoom: f32) -> f32 {
    let zoom = crate::app::App::forced_minimum_zoom((screen.x, screen.y))
        * game_zoom.clamp(1.0, 2.0);
    (zoom / (1.0 / 128.0)).round_ties_even() * (1.0 / 128.0)
}

/// `Main.DrawSimpleSurfaceBackground` (`Main.cs:58250-58276`): the capture's
/// opaque sky backing — the chunk's above-surface region is a vertical lerp
/// from `ColorOfTheSkies * (53, 43, 243)` to `ColorOfTheSkies * (132, 170, 248)`
/// (`y / ((worldSurface + 1) * 16)`), the rest of the chunk is solid black.
/// `area_position` is the chunk's world top-left (`area.X/Y * 16`),
/// `area_size` its pixel size (`area.Width/Height * 16`), `tint` the
/// `ColorOfTheSkies` RGB (`CaptureSkyBack::tint`).
#[allow(clippy::too_many_arguments)]
fn draw_simple_surface_background(
    r: &mut SpriteRenderer,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    world: &tr_core::World,
    sky: &crate::render::sky::SkyAssets,
    area_position: Vec2,
    area_size: Vec2,
    tint: [f32; 3],
) {
    // `Main.cs:58252-58255`
    let num = (world.world_surface + 1.0) as f32 * 16.0;
    let num2 = (area_position.y + area_size.y).min(num) - area_position.y;
    let num3 = area_position.y + num2;
    let (top, bottom) =
        simple_surface_background_colors(tint, area_position.y, num3, num);
    let uv = sky.black_tile.map_or_else(|| r.white_uv(), |t| t.uv);
    // Chunk top-left in the layer's screen space (the chunk origin is the
    // framebuffer origin, `origin == 0` for the chunk-anchored capture view).
    let view_top_left = camera - screen * 0.5 / zoom;
    let origin = area_position - view_top_left;
    // `tileBatch.Draw(BlackTile, new Vector4(0, 0, areaWidth, num2), colors)`
    // (`:58266`): the gradient quad; XNA draws nothing for non-positive height.
    if num2 > 0.0 {
        push_screen_corners(
            r,
            camera,
            zoom,
            screen,
            [origin.x, origin.y],
            [area_size.x, num2],
            uv,
            [top, top, bottom, bottom],
        );
    }
    let num4 = area_size.y - num2;
    // `if (num4 > 0f)` black quad at `(0, num2, areaWidth, num4)` (`:58267-58275`).
    if num4 > 0.0 {
        push_screen_corners(
            r,
            camera,
            zoom,
            screen,
            [origin.x, origin.y + num2],
            [area_size.x, num4],
            uv,
            [[0.0, 0.0, 0.0, 1.0]; 4],
        );
    }
}

/// `DrawSimpleSurfaceBackground`'s two vertex colours (`Main.cs:58256-58265`):
/// `value = (53, 43, 243) * ColorOfTheSkies`, `value2 = (132, 170, 248) *
/// ColorOfTheSkies` in `Vector4` space, `Vector4.Lerp` at `y / num` and
/// `y2 / num`, then `new Color(Vector4)` (clamp + `v * 255` truncation).
fn simple_surface_background_colors(
    tint: [f32; 3],
    y: f32,
    y2: f32,
    surface_px: f32,
) -> ([f32; 4], [f32; 4]) {
    let value = [
        53.0 / 255.0 * tint[0],
        43.0 / 255.0 * tint[1],
        243.0 / 255.0 * tint[2],
    ];
    let value2 = [
        132.0 / 255.0 * tint[0],
        170.0 / 255.0 * tint[1],
        248.0 / 255.0 * tint[2],
    ];
    let color = |t: f32| -> [f32; 4] {
        let v = [
            value[0] + (value2[0] - value[0]) * t,
            value[1] + (value2[1] - value[1]) * t,
            value[2] + (value2[2] - value[2]) * t,
        ];
        let b = |c: f32| (c.clamp(0.0, 1.0) * 255.0) as u8 as f32 / 255.0;
        [b(v[0]), b(v[1]), b(v[2]), 1.0]
    };
    (color(y / surface_px), color(y2 / surface_px))
}

/// `Main.DrawSunAndMoon` (`Main.cs:64562-64743`) at the capture chunk camera —
/// the same body as the port's `draw_sky` block (`render/sky.rs:1701-1905`)
/// minus the title-screen arms (the capture is never `gameMenu`;
/// `menu_visibility_kill` only fires on menu + drunk). The capture passes the
/// biome's `TileColor == Mushroom` 1/0 as `temp_mushroom_influence`
/// (`Main.cs:58313,58445`), the live `SmoothedMushroomLightInfluence` for the
/// flare visibility (`NextHorizonRenderer.cs:208`), the re-framed
/// `sceneArea.totalWidth` (`Main.cs:58429`, `:64572`/`:64576`) and the live
/// player's head slot for the Sunglasses sun swap (`:64648`).
#[allow(clippy::too_many_arguments)]
fn draw_sun_and_moon_capture(
    r: &mut SpriteRenderer,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    world: &tr_core::World,
    sky: &crate::render::sky::SkyAssets,
    clock_time: f64,
    is_day: bool,
    bg_top_y: i32,
    scene_total_width: f32,
    atmo: f32,
    cloud_alpha: f32,
    temp_mushroom_influence: f32,
    live_mushroom_influence: f32,
    eclipse: bool,
    sun_color: [u8; 3],
    moon_color: [u8; 3],
    player_head_slot: i16,
    // `Main.cs:58423-58424`: the sun/moon quads (and the `DrawSun` flares)
    // draw inside the `spriteBatchBeginner` transform: `fb = bg_origin +
    // bg_scale * local` (logical scene px -> framebuffer px).
    bg_origin: Vec2,
    bg_scale: f32,
) {
    let remix = world.seeds.contains(tr_core::seeds::SeedFlags::REMIX);
    let drunk = world.seeds.contains(tr_core::seeds::SeedFlags::DRUNK);
    if is_day && !remix {
        // `:64624-64627`: `if ((remixWorld && !gameMenu) || WorldGen.remixWorldGen) return;`
        if let Some(sun_tex) = sky.sun {
            let mut body = tr_core::sky::celestial_body(
                clock_time,
                tr_core::sky::DAY_LENGTH,
                bg_top_y,
                sun_tex.w,
                scene_total_width,
            );
            // `num5 *= 1.1f` in the day branch (`Main.cs:64628`).
            // `Main.cs:64659`: `num4 + sunModY`.
            body.y += world.sun_mod_y as f32;
            // `Main.cs:58423`/`:58412`/`:58418`: `fb = origin + scale * local`.
            body.x = bg_origin.x + body.x * bg_scale;
            body.y = bg_origin.y + body.y * bg_scale;
            body.scale *= 1.1;
            // `num12 = 1f - tempMushroomInfluence - cloudAlpha * 1.5f * atmo`
            // (`:64629-64630`).
            let num12 = (1.0 - temp_mushroom_influence - cloud_alpha * 1.5 * atmo).max(0.0);
            let byte = |v: f32| (v as i32) as u8;
            let mut color = [
                byte(255.0 * num12),
                byte(sun_color[1] as f32 * num12),
                byte(sun_color[2] as f32 * num12),
                byte(255.0 * num12),
            ];
            let mut color2 = [
                byte(sun_color[0] as f32 * num12),
                byte(sun_color[1] as f32 * num12),
                byte(sun_color[2] as f32 * num12),
                byte(sun_color[2] as f32 * num12),
            ];
            let mut tex = sun_tex;
            let mut flag = false;
            let mut sunglasses = false;
            if eclipse {
                if let Some(t) = sky.sun_eclipse {
                    tex = t;
                }
                flag = true;
            } else {
                color = [255, 255, 255, 255];
                if player_head_slot == 12 {
                    if let Some(t) = sky.sun_sunglasses {
                        tex = t;
                    }
                    sunglasses = true;
                    flag = true;
                }
            }
            if flag {
                color2[3] = byte((sun_color[2] as f32 - 60.0) * num12);
            }
            let size = [
                tex.w * body.scale * zoom * bg_scale,
                tex.h * body.scale * zoom * bg_scale,
            ];
            let to_f = |c: [u8; 4]| c.map(|v| v as f32 / 255.0);
            push_screen_rot(
                r, camera, zoom, screen,
                [body.x, body.y], size, tex.uv, to_f(color), body.rotation,
            );
            push_screen_rot(
                r, camera, zoom, screen,
                [body.x, body.y], size, tex.uv, to_f(color2), body.rotation,
            );
            // `HorizonRenderer.DrawSun` (`Main.cs:64662`,
            // `NextHorizonRenderer.cs:171-184`): five flare quads at the sun
            // position, additive (`alpha 0`) and scaled by the celestial power.
            // The flare visibility reads the LIVE
            // `Main.SmoothedMushroomLightInfluence` (`NextHorizonRenderer.cs:208`),
            // not the capture biome's `tempMushroomInfluence` (`:64629`).
            let (mut sunset, mut sunrise) = horizon_visibilities(
                clock_time, true, atmo, cloud_alpha, live_mushroom_influence, eclipse,
            );
            let celestial = celestial_effect_power(clock_time, true);
            sunset *= celestial;
            sunrise *= celestial;
            if let Some(f1) = sky.sunflare1 {
                for (scale, strength) in [(3.0f32, sunset * 0.75), (2.0, sunset * 0.35)] {
                    push_screen_rot(
                        r, camera, zoom, screen,
                        [body.x, body.y],
                        [f1.w * scale * zoom * bg_scale, f1.h * scale * zoom * bg_scale],
                        f1.uv,
                        [strength, strength, strength, 0.0],
                        0.0,
                    );
                }
            }
            if let Some(f2) = sky.sunflare2 {
                for (scale, strength) in [
                    (2.0f32, sunrise * 0.7 * 0.5),
                    (1.5, sunrise * 0.3 * 0.5),
                    (1.0, sunrise * 0.2 * 0.5),
                ] {
                    push_screen_rot(
                        r, camera, zoom, screen,
                        [body.x, body.y],
                        [f2.w * scale * zoom * bg_scale, f2.h * scale * zoom * bg_scale],
                        f2.uv,
                        [strength, strength, strength, 0.0],
                        0.0,
                    );
                }
            }
            // `:64663-64668`: the sunglasses overlay at alpha 100.
            if sunglasses {
                if let Some(ov) = sky.sunglasses_overlay {
                    push_screen_rot(
                        r, camera, zoom, screen,
                        [body.x, body.y], size, ov.uv,
                        [
                            color[0] as f32 / 255.0,
                            color[1] as f32 / 255.0,
                            color[2] as f32 / 255.0,
                            100.0 / 255.0,
                        ],
                        body.rotation,
                    );
                }
            }
        }
    }
    if !is_day {
        // `num13 = 1f - cloudAlpha * 1.5f * atmo` (`:64672-64676`);
        // `moonColor *= num13` is XNA's byte multiply (`:64677`), alpha included.
        let num13 = (1.0 - cloud_alpha * 1.5 * atmo).max(0.0);
        let mc = moon_color.map(|c| ((c as f32 * num13) as i32) as u8);
        let mc4 = [
            mc[0] as f32 / 255.0,
            mc[1] as f32 / 255.0,
            mc[2] as f32 / 255.0,
            ((255.0 * num13) as i32) as f32 / 255.0,
        ];
        // The body geometry always uses `Moon[moonType]`'s width (`num6`,
        // `:64576`) — the event sheets share the 50 px row.
        let moon_w = sky.moon[world.moon_type.min(8) as usize].map_or(50.0, |m| m.w);
        let mut body = tr_core::sky::celestial_body(
            clock_time,
            tr_core::sky::NIGHT_LENGTH,
            bg_top_y,
            moon_w,
            scene_total_width,
        );
        // `Main.cs:64678`: `num7 + moonModY`.
        body.y += world.moon_mod_y as f32;
        // `Main.cs:58423`/`:58412`/`:58418`: `fb = origin + scale * local`.
        body.x = bg_origin.x + body.x * bg_scale;
        body.y = bg_origin.y + body.y * bg_scale;
        // `new Rectangle(0, width * moonPhase, width, width)`: one phase row
        // (`:64685` PumpkinMoon, `:64689` SnowMoon, `:64693` Moon[num]); the
        // Smiley is one whole frame rotated `num9/2 + π` (`:64681`).
        let phase_row = |m: crate::render::BgTex| moon_phase_row_uv(&m, world.moon_phase);
        let size = [
            moon_w * body.scale * zoom * bg_scale,
            moon_w * body.scale * zoom * bg_scale,
        ];
        if drunk {
            if let Some(m) = sky.moon_smiley {
                push_screen_rot(
                    r, camera, zoom, screen,
                    [body.x, body.y],
                    [m.w * body.scale * zoom * bg_scale, m.h * body.scale * zoom * bg_scale],
                    m.uv,
                    mc4,
                    body.rotation / 2.0 + std::f32::consts::PI,
                );
            }
        } else if world.pumpkin_moon {
            if let Some(m) = sky.moon_pumpkin {
                push_screen_rot(
                    r, camera, zoom, screen,
                    [body.x, body.y], size, phase_row(m), mc4, body.rotation,
                );
            }
        } else if world.snow_moon {
            if let Some(m) = sky.moon_snow {
                push_screen_rot(
                    r, camera, zoom, screen,
                    [body.x, body.y], size, phase_row(m), mc4, body.rotation,
                );
            }
        } else if let Some(m) = sky.moon[world.moon_type.min(8) as usize] {
            push_screen_rot(
                r, camera, zoom, screen,
                [body.x, body.y], size, phase_row(m), mc4, body.rotation,
            );
        }
    }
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

/// The capture wall rect (zoom 1) — `WallDrawing.DrawWalls`
/// (`WallDrawing.cs:74,80-82`) takes it from `TileDrawing.GetScreenDrawArea`
/// (`TileDrawing.cs:6672-6696`): the capture zeroes `offScreenRange`
/// (`Main.cs:58291-58292`), so the offscreen pad is 0, and the world edges
/// clamp to `4 .. maxTiles-4` (+2 x / +5 y far pads). Returns the C#
/// half-open bounds `(firstTileX, firstTileY, lastTileX, lastTileY)`.
fn capture_view_rect(world: &tr_core::World, camera: Vec2, screen: Vec2) -> (i32, i32, i32, i32) {
    let origin = crate::render::tile_pass::screen_draw_origin(
        [camera.x, camera.y],
        1.0,
        [screen.x, screen.y],
    );
    let area = crate::render::tile_pass::get_screen_draw_area(
        false,
        origin,
        [screen.x, screen.y],
        0,
        world.width,
        world.height,
        false,
        false,
    );
    (area.first_tile_x, area.first_tile_y, area.last_tile_x, area.last_tile_y)
}

/// The capture liquid `PrepareDraw` rect — `Main.DrawCapture`
/// (`Main.cs:58350-58360`): `val = max((int)(pos.X/16 - 1), 5) - 2`,
/// `val2 = min((int)((pos.X + w)/16) + 2, maxTilesX - 5) + 2`,
/// `val3 = max((int)(pos.Y/16 - 1), 5)`,
/// `val4 = min((int)((pos.Y + h)/16) + 5, maxTilesY - 5) + 4`.
/// `LiquidRenderer.InternalPrepareDraw` walks `drawArea.X ..< X + Width`
/// (`LiquidRenderer.cs:630-632`), so the inclusive cell range is
/// `(val, val3, val2 - 1, val4 - 1)` — the form `liquid_draw::build` takes.
fn capture_liquid_rect(world: &tr_core::World, camera: Vec2, screen: Vec2) -> (i32, i32, i32, i32) {
    let origin = crate::render::tile_pass::screen_draw_origin(
        [camera.x, camera.y],
        1.0,
        [screen.x, screen.y],
    );
    let (px, py) = (origin[0], origin[1]);
    let val = ((px / 16.0 - 1.0) as i32).max(5) - 2;
    let val2 = (((px + screen.x) / 16.0) as i32 + 2).min(world.width - 5) + 2;
    let val3 = ((py / 16.0 - 1.0) as i32).max(5);
    let val4 = (((py + screen.y) / 16.0) as i32 + 5).min(world.height - 5) + 4;
    (val, val3, val2 - 1, val4 - 1)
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

    /// c0034 — the capture family's layout covers the 2048² chunk: the 2048²
    /// layout backbuffer with the 2048 render-target cap shrinks
    /// `offScreenRange` to 0 (`Main.cs:58175-58181`: `(2048 - 2048) / 2`), so
    /// every layer target is 2048 × 2048 and `UpdateContent`'s screen size
    /// (`layer_size - 2*osr`) is the full chunk (`Main.cs:58303-58305`,
    /// `CaptureCamera.cs:97`).
    #[test]
    fn c0034_capture_family_layout_covers_the_2048_chunk() {
        let l = tr_render::init_target_layout(
            (FB, FB),
            true,
            true,
            tr_render::RENDER_TARGET_MAX_REACH,
        );
        assert_eq!(l.layer_size, (FB, FB));
        assert_eq!(l.offscreen_range, 0);
        assert_eq!(l.screen_size, (FB, FB));
        // The layer's overridden camera view (`layer_size - 2*osr`) is the
        // whole chunk for a full 128-tile chunk at 16 px per tile.
        assert_eq!(
            (
                l.layer_size.0 as i32 - 2 * l.offscreen_range,
                l.layer_size.1 as i32 - 2 * l.offscreen_range,
            ),
            (128 * 16, 128 * 16)
        );
    }

    /// c0037 — the `UseScaling` downscale zoom (`CaptureCamera.cs:196-199`):
    /// `zoom = size / FB` maps the 2048² framebuffer quad `[0, 2048]` onto
    /// `[0, size]` under the compositor's
    /// `(q - screen/(2*zoom)) * zoom + screen/2` projection (with
    /// `screen = size`, so `cam = FB/2`).
    #[test]
    fn c0037_capture_downscale_zoom_maps_the_framebuffer_onto_the_scaled_target() {
        for size in [256u32, 512, 1024, 1536, 2048] {
            let zoom = capture_downscale_zoom(size);
            assert!((zoom - size as f32 / FB as f32).abs() < 1e-7);
            let screen = size as f32;
            let cam = screen * 0.5 / zoom;
            assert!(
                (cam - FB as f32 * 0.5).abs() < 1e-3,
                "size {size}: cam must sit at FB/2"
            );
            let start = (0.0 - cam) * zoom + screen * 0.5;
            let end = (FB as f32 - cam) * zoom + screen * 0.5;
            assert!(start.abs() < 1e-3, "size {size}: q=0 -> {start}");
            assert!((end - screen).abs() < 1e-3, "size {size}: q=FB -> {end}");
        }
        assert_eq!(capture_downscale_zoom(FB), 1.0);
    }

    /// c0038 (a13-082) — `DrawSimpleSurfaceBackground`'s colour pair
    /// (`Main.cs:58256-58265`): `ColorOfTheSkies*(53,43,243)` at the chunk top
    /// (`y / num = 0`) and `ColorOfTheSkies*(132,170,248)` at the surface line
    /// (`y2 / num = 1`), byte-truncated through `new Color(Vector4)`.
    #[test]
    fn c0038_simple_surface_background_colors_lerp_and_truncate() {
        let surface_px = (100.0 + 1.0) * 16.0; // `(worldSurface + 1) * 16`.
        let (top, bottom) =
            simple_surface_background_colors([1.0, 1.0, 1.0], 0.0, surface_px, surface_px);
        let near = |got: f32, byte: f32| (got - byte / 255.0).abs() <= 2.0 / 255.0;
        assert!(near(top[0], 53.0), "top R {top:?}");
        assert!(near(top[1], 43.0), "top G {top:?}");
        assert!(near(top[2], 243.0), "top B {top:?}");
        assert_eq!(top[3], 1.0);
        assert!(near(bottom[0], 132.0), "bottom R {bottom:?}");
        assert!(near(bottom[1], 170.0), "bottom G {bottom:?}");
        assert!(near(bottom[2], 248.0), "bottom B {bottom:?}");
        assert_eq!(bottom[3], 1.0);
        // Midpoint (`y / num = 0.5`): the lerp sits between the endpoints and
        // stays ordered R < G < B like both ends.
        let (mid, _) =
            simple_surface_background_colors([1.0, 1.0, 1.0], surface_px * 0.5, 0.0, surface_px);
        assert!(near(mid[0], 92.0), "mid R {mid:?}");
        assert!(near(mid[1], 106.0), "mid G {mid:?}");
        assert!(near(mid[2], 245.0), "mid B {mid:?}");
        // `ColorOfTheSkies = black`: both endpoints are black.
        let (dark_top, dark_bottom) =
            simple_surface_background_colors([0.0, 0.0, 0.0], 0.0, surface_px, surface_px);
        assert_eq!(dark_top, [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(dark_bottom, [0.0, 0.0, 0.0, 1.0]);
    }

    /// c0035 (a13-084) — `Main.DrawCapture` draws the `captureBackground`
    /// head (`DrawSimpleSurfaceBackground` `:58374`, `DrawSunAndMoon`
    /// `:58445`, `DrawSurfaceBG` `:58447`, `DrawUnderworldBackground`
    /// `:58448-58472`) straight into the framebuffer BEFORE the MoonMoon
    /// entities (`:58492`), `DrawLiquid(bg: true)` (`:58506`) and
    /// `DrawBackground` (`:58537`). Putting `DrawSurfaceBG` in the
    /// `Background` layer composite inverted that order (it painted over
    /// MoonMoon and the background liquid).
    #[test]
    fn c0035_surface_background_precedes_moonmoon_and_background_liquid() {
        let src = include_str!("capture_render.rs").replace("\r\n", "\n");
        let chunk = &src[src.find("fn render_chunk(").unwrap()..src.find("fn save_chunk(").unwrap()];
        let pos = |needle: &str| {
            chunk
                .find(needle)
                .unwrap_or_else(|| panic!("missing {needle}"))
        };
        let simple = pos("draw_simple_surface_background(");
        let sun = pos("draw_sun_and_moon_capture(");
        let surface = pos("draw_surface_bg(");
        let underworld = pos("draw_underworld_background(");
        let moonmoon = pos("NpcDrawPass::MoonMoon");
        let backwater = pos("SceneLayer::BackWater);");
        let background = pos("SceneLayer::Background);");
        assert!(simple < sun && sun < surface, "captureBackground head order");
        assert!(surface < underworld, "DrawUnderworldBackground follows DrawSurfaceBG");
        assert!(
            underworld < moonmoon,
            "surface bg + underworld background must precede MoonMoon (c0035)"
        );
        assert!(moonmoon < backwater, "MoonMoon precedes DrawLiquid(bg: true)");
        assert!(
            backwater < background,
            "BackWater composite precedes the Background composite"
        );
        // The Background layer carries only the underground backdrop.
        let layer = &src[src.find("fn render_capture_layer(").unwrap()
            ..src.find("fn draw_capture_tiles(").unwrap()];
        assert!(
            layer.contains(&concat!("crate::render::bg::draw_background", "(")),
            "Background layer still submits DrawBackground"
        );
        assert!(
            !layer.contains("draw_surface_bg"),
            "DrawSurfaceBG must not sit in the Background layer (c0035)"
        );
        assert!(
            !layer.contains("draw_underworld_background"),
            "DrawUnderworldBackground must not sit in the Background layer"
        );
    }

    /// c0345/c0346/c0348/c0361 — `Main.cs:58432-58438`: the captureBackground
    /// head multiplies every `cloud[i].position` by
    /// `vector7 = (screenWidth, screenHeight) / (num6, num7)` (restored at
    /// `:58475-58478`). `draw_surface_bg`/`draw_cloud_pass` take the factor and
    /// the capture call feeds `screen_logical / (int)(live / RenderZoom)`.
    #[test]
    fn c0345_cloud_positions_scale_by_capture_vector7() {
        let src = include_str!("capture_render.rs").replace("\r\n", "\n");
        let chunk = &src[src.find("fn render_chunk(").unwrap()..src.find("fn save_chunk(").unwrap()];
        assert!(
            chunk.contains("capture_bg_frame.screen_logical.x / cloud_num6 as f32"),
            "vector7 = screenWidth / num6"
        );
        assert!(
            chunk.contains("capture_bg_frame.screen_logical.y / cloud_num7 as f32"),
            "vector7 = screenHeight / num7"
        );
        assert!(chunk.contains("cloud_scale,"), "vector7 passed to draw_surface_bg");
        let sky_src = include_str!("../render/sky.rs").replace("\r\n", "\n");
        let pass = &sky_src[sky_src.find("fn draw_cloud_pass(").unwrap()..];
        assert!(pass.contains("let pos = c.position * cloud_scale;"));
        assert!(pass.contains("cy_of(pos.y)"));
    }

    /// c0373-c0380/c0382-c0383 — `Main.DrawCapture`'s shimmer black overlay
    /// (`Main.cs:58495-58500`), the MoonMoon `LatestFilterStrength`
    /// (`:26919`), and the `DrawTileEntities(false/true)` seams (`:58576`,
    /// `:58601`).
    #[test]
    fn capture_shimmer_overlay_and_tile_entities_sit_at_the_csharp_seams() {
        let src = include_str!("capture_render.rs").replace("\r\n", "\n");
        let chunk = &src[src.find("fn render_chunk(").unwrap()..src.find("fn save_chunk(").unwrap()];
        let pos = |needle: &str| chunk.find(needle).unwrap_or_else(|| panic!("missing {needle}"));
        let moonmoon = pos("NpcDrawPass::MoonMoon");
        let shimmer = pos("self.cw.shimmer_alpha > 0.0");
        let backwater = pos("SceneLayer::BackWater);");
        assert!(
            moonmoon < shimmer && shimmer < backwater,
            "shimmer overlay between MoonMoon and BackWater"
        );
        assert!(
            chunk.contains("self.cw.latest_filter_strength,"),
            "MoonMoon latest_filter_strength"
        );
        let tile2 = pos("SceneLayer::Tile2);");
        let extras = pos("TileFilter::ScreenExtras");
        let falls = pos("draw_capture_waterfalls(");
        let tile = pos("SceneLayer::Tile);");
        let furniture = pos("crate::render::te_furniture::draw(");
        assert!(
            tile2 < extras && extras < falls && falls < tile && tile < furniture,
            "DrawTileEntities(false) after Tile2, DrawTileEntities(true) after Tile"
        );
    }

    /// c0036 (a13-085) — `Main.DrawCapture` draws the lens flare at
    /// `:58663-58672` (`captureBackground && settings.CameraSpaceEffects`,
    /// after `DrawWires` `:58643`) before the `EndDrawCapture` readback. The
    /// capture must call `draw_lens_flare` after the wire overlay, render the
    /// fx range into the framebuffer, and only then downscale/read back.
    #[test]
    fn c0036_capture_draws_the_lens_flare_after_wires_before_downscale() {
        let src = include_str!("capture_render.rs").replace("\r\n", "\n");
        let chunk = &src[src.find("fn render_chunk(").unwrap()..src.find("fn save_chunk(").unwrap()];
        let pos = |needle: &str| chunk.find(needle).unwrap_or_else(|| panic!("missing {needle}"));
        let flare = pos("draw_lens_flare(");
        let wires = pos("draw_wires(");
        // C0168 added an earlier fx flush at the DrawTileEntities(false) seam;
        // the flare's own fx render is the first one after `draw_lens_flare(`.
        let fx_only = chunk[flare..].find("render_fx_only(").unwrap() + flare;
        let scaling = pos("if settings.use_scaling && scaled_framebuffer_size > 0");
        assert!(
            wires < flare,
            "the lens flare runs after DrawWires (Main.cs:58643/58670)"
        );
        assert!(flare < fx_only, "the flare fx range renders into the fb");
        assert!(
            fx_only < scaling,
            "the lens flare lands before the downscale/readback"
        );
        assert!(
            chunk.contains("if settings.capture_background && settings.camera_space_effects {"),
            "the lens flare is gated on captureBackground && CameraSpaceEffects"
        );
    }

    /// c0036 helper — `BackgroundViewMatrix.RenderZoom` snap
    /// (`SpriteViewMatrix.cs:149-153`): `ForcedMinimumZoom` rounded to 1/128
    /// with banker's rounding (`Main.cs:61998`). `Main.DrawCapture` sizes the
    /// lens-flare background space with this zoom (`Main.cs:58665-58666`).
    #[test]
    fn c0036_capture_background_zoom_snaps_to_128ths() {
        assert_eq!(capture_background_zoom(Vec2::new(1280.0, 720.0)), 1.0);
        assert_eq!(capture_background_zoom(Vec2::new(1920.0, 1200.0)), 1.0);
        // 2560/1920 = 1.33333... -> 170.667 -> 171/128 = 1.3359375.
        let wide = capture_background_zoom(Vec2::new(2560.0, 1440.0));
        assert!((wide - 171.0 / 128.0).abs() < 1e-6, "wide {wide}");
    }

    /// c0385/c0388/c0389/c0391/c0392/c0394/c0395 — capture wiring witnesses:
    /// the `mapEnabled` black overlay sits before the lens flare; the flare
    /// gates on the live `foreground_sunlight` + `map_fullscreen`; the tile
    /// passes consume Tile2 first, thread the `waterStyleOverride` + live
    /// `lavaOpacity`, pad 0 and the chunk screen size.
    #[test]
    fn c0385_c0388_c0389_c0391_c0392_c0393_c0394_c0395_capture_wiring() {
        let src = include_str!("capture_render.rs").replace("\r\n", "\n");
        let chunk = &src[src.find("fn render_chunk(").unwrap()..src.find("fn save_chunk(").unwrap()];
        let pos = |needle: &str| chunk.find(needle).unwrap_or_else(|| panic!("missing {needle}"));
        let map = pos("if self.cw.map_enabled {");
        let flare = pos("draw_lens_flare(");
        assert!(map < flare, "mapEnabled overlay sits before the flare (Main.cs:58648)");
        assert!(chunk.contains("tr_core::map::is_revealed"), "unrevealed test");
        assert!(
            chunk.contains("self.cw.foreground_sunlight && not_retro"),
            "flare gates on the live foreground_sunlight, not CameraSpaceEffects"
        );
        assert!(chunk.contains("!self.cw.map_fullscreen"), "mapFullscreen term");
        assert!(
            chunk.contains("tr_render::render_to_targets_tile2_first("),
            "capture consumes Tile2 (non-solid) before Tile (solid)"
        );
        assert!(
            chunk.contains("TileFilter::ScreenExtras, tile_cam, tile_screen, &liquid_alpha, ws,"),
            "capture passes the chunk screen to the tile pass"
        );
        let tiles_fn = &src[src.find("fn draw_capture_tiles(").unwrap()..src.find("fn composite_capture(").unwrap()];
        assert!(
            tiles_fn.contains("Some(if cw.world.blood_moon { 9 } else { ws })"),
            "waterStyleOverride = bloodMoon ? 9 : biome.WaterStyle (Main.cs:58567)"
        );
        assert!(tiles_fn.contains("Some(cw.lava_opacity),"), "live lavaOpacity");
        let layer = &src[src.find("fn render_capture_layer(").unwrap()..src.find("fn draw_capture_tiles(").unwrap()];
        assert!(layer.contains("let tile_cam = screen_position + chunk_screen * 0.5;"));
        assert!(layer.contains("let tile_screen = chunk_screen;"));
    }

    /// p01184 — the capture tile pass reads the live perspective player
    /// (Spelunker/Danger Sense/Biome Sight/ice-skates/fire-walk/luck), the
    /// shared `ShouldShowInvisibleBlocksAndWalls` predicate and the live
    /// `SceneState` (the `shimmerAlpha == 1` `DrawBlack` skip), while the
    /// entity player arg stays `None` (`DrawTiles` draws no entities).
    #[test]
    fn p01184_capture_tile_pass_reads_live_perspective_state() {
        let src = include_str!("capture_render.rs").replace("\r\n", "\n");
        let tiles_fn = &src[src.find("fn draw_capture_tiles(").unwrap()..src.find("fn composite_capture(").unwrap()];
        assert!(tiles_fn.contains("let show_invisible_blocks = capture_show_invisible(cw);"));
        assert!(tiles_fn.contains("Some(cw.scene_state),"), "live SceneState shimmer skip");
        assert!(tiles_fn.contains("cw.perspective_player,"), "live perspective player");
        assert!(
            tiles_fn.contains("        cw.waterfall,\n        None,\n        cw.player_assets,"),
            "entity player arg stays None"
        );
        let helper = &src[src.find("fn capture_show_invisible(").unwrap()..src.find("fn draw_capture_tiles(").unwrap()];
        assert!(helper.contains("should_show_invisible_blocks_and_walls("));
        assert!(helper.contains("can_see_invisible_blocks"));
        let driver = include_str!("capture_driver.rs");
        assert!(driver.contains("perspective_player: self.player.as_ref(),"));
        assert!(driver.contains("scene_state: &self.scene_state,"));
    }

    /// A07-0002 — `DrawCapture`'s CSE head (Main.cs:58389) builds
    /// `vector5 = BackgroundViewMatrix.RenderZoom / gameViewMatrix.RenderZoom`,
    /// where `gameViewMatrix` is the SAVED live matrix (`:58293`), i.e.
    /// `snapped(ForcedMinimumZoom * Clamp(GameZoomTarget, 1, 2))` (`:63704`),
    /// not the fresh zoom-1 `GameViewMatrix` installed at `:58294`. At
    /// 2560x1440/zoom 1 the ratio is 1 (FMZ cancels); at zoom 1.5 it is
    /// `(171/128)/2`.
    #[test]
    fn a07_0002_cse_capture_vector5_divides_bg_zoom_by_live_game_view_zoom() {
        // At or below 1920x1200 the background zoom is 1 and the ratio is
        // 1 / game zoom.
        let small = Vec2::new(1280.0, 720.0);
        assert_eq!(capture_background_zoom(small), 1.0);
        assert_eq!(capture_game_view_zoom(small, 1.0), 1.0);
        assert_eq!(capture_game_view_zoom(small, 1.5), 192.0 / 128.0);
        assert_eq!(capture_game_view_zoom(small, 2.0), 2.0);
        // 2.0 gates the clamp (Main.cs:63704): 3.0 -> 2.0, 0.5 -> 1.0.
        assert_eq!(capture_game_view_zoom(small, 3.0), 2.0);
        assert_eq!(capture_game_view_zoom(small, 0.5), 1.0);

        // 2560x1440: FMZ = 2560/1920 = 4/3 -> bg zoom 171/128.
        let wide = Vec2::new(2560.0, 1440.0);
        let bg = capture_background_zoom(wide);
        assert!((bg - 171.0 / 128.0).abs() < 1e-6, "bg {bg}");
        // Zoom 1: the live game view matrix is also 171/128, so the ratio is 1
        // (the old vector5 = bg_zoom gave 1.336 here).
        let gv1 = capture_game_view_zoom(wide, 1.0);
        assert!((gv1 - 171.0 / 128.0).abs() < 1e-6, "gv1 {gv1}");
        assert!((bg / gv1 - 1.0).abs() < 1e-6);
        // Zoom 1.5: 4/3 * 1.5 = 2.0 -> snapped 2.0; ratio 171/256.
        let gv15 = capture_game_view_zoom(wide, 1.5);
        assert_eq!(gv15, 2.0);
        assert!((bg / gv15 - 171.0 / 256.0).abs() < 1e-6, "{}", bg / gv15);

        // 4K (3840x2160): FMZ = 2.0 -> bg zoom 2.0; zoom 1.5 -> 3.0, ratio 2/3.
        let uhd = Vec2::new(3840.0, 2160.0);
        let bg4k = capture_background_zoom(uhd);
        assert_eq!(bg4k, 2.0);
        assert_eq!(capture_game_view_zoom(uhd, 1.0), 2.0);
        assert_eq!(capture_game_view_zoom(uhd, 1.5), 3.0);
        assert!((bg4k / capture_game_view_zoom(uhd, 1.5) - 2.0 / 3.0).abs() < 1e-6);

        // Source wiring: the CSE head feeds the ratio to vector5 (and so to
        // vector6 and CaptureBgOverride.scale), not the raw bg_zoom.
        let src = include_str!("capture_render.rs").replace("\r\n", "\n");
        let chunk = &src[src.find("fn render_chunk(").unwrap()..src.find("fn save_chunk(").unwrap()];
        assert!(chunk.contains("capture_game_view_zoom(live, self.cw.game_zoom)"));
        assert!(chunk.contains("let vector5 = Vec2::splat(bg_zoom / game_view_zoom);"));
        assert!(chunk.contains("scale: vector5.x,"));
        assert!(!chunk.contains("scale: bg_zoom,"), "CSE bg must not scale by bg_zoom alone");
    }

    /// A07-0011 — `Main.cs:58448-58451`: the CSE `DrawUnderworldBackground`
    /// runs inside the captureBackground head's `spriteBatchBeginner` (the
    /// live bg logical `worldRect` frame mapped by `fb = origin + scale * p`),
    /// not a fresh 2048² chunk-camera batch. The logical triple + `render_back`
    /// (`bg_render_cam`, `capture_bg_frame.scale`) must reproduce that map.
    #[test]
    fn a07_0011_cse_capture_underworld_uses_the_head_logical_frame() {
        let src = include_str!("capture_render.rs").replace("\r\n", "\n");
        let chunk =
            &src[src.find("fn render_chunk(").unwrap()..src.find("fn save_chunk(").unwrap()];
        let cse_start = chunk
            .find(
                "if settings.camera_space_effects {\n                crate::render::sky::draw_underworld_background(",
            )
            .expect("CSE underworld call");
        let cse = &chunk[cse_start..cse_start + chunk[cse_start..].find("} else {").unwrap()];
        assert!(cse.contains("amb_view_cam,"), "logical view centre (worldRect TL + size/2)");
        assert!(cse.contains("capture_bg_frame.screen_logical,"), "logical worldRect size");
        assert!(cse.contains("bg_render_cam.to_array(),"), "head transform compensation");
        assert!(cse.contains("capture_bg_frame.scale,"), "head scale");
        assert!(
            !cse.contains("camera.to_array(),"),
            "the CSE underworld stack must not render with the chunk camera"
        );
        assert!(
            !cse.contains("\n                    screen,\n"),
            "the CSE underworld stack must not use the 2048² chunk screen"
        );

        // Numeric map check: push_screen(cam = tl + logical/2, zoom 1,
        // screen = logical) gives world = tl + pos; render_back(cam =
        // tl - (origin - FB/2)/scale, zoom = scale) gives fb = origin +
        // scale * pos (`Main.cs:58391`/`:58418` head transform).
        let fb = FB as f32;
        let tl = Vec2::new(640.0, 800.0);
        let logical = Vec2::new(1920.0, 1080.0);
        let origin = Vec2::new(64.0, 484.0);
        let scale = 1.3359375f32;
        let pos = Vec2::new(317.0, 205.0);
        let push_cam = tl + logical * 0.5;
        let world = push_cam + (pos - logical * 0.5) / 1.0;
        let bg_render_cam = tl - (origin - Vec2::splat(fb * 0.5)) / scale;
        let mapped = (world - bg_render_cam) * scale + Vec2::splat(fb * 0.5);
        let want = origin + pos * scale;
        assert!((mapped - want).length() < 1e-3, "{mapped:?} vs {want:?}");
        // The old chunk-camera/2048² batch mapped pos 1:1 to the framebuffer.
        let chunk_sp = Vec2::new(2048.0, 4096.0);
        let old_world = (chunk_sp + Vec2::splat(fb * 0.5)) + (pos - Vec2::splat(fb * 0.5));
        let old_mapped = old_world - (chunk_sp + Vec2::splat(fb * 0.5)) + Vec2::splat(fb * 0.5);
        assert!((old_mapped - pos).length() < 1e-3);
        assert!((old_mapped - want).length() > 1.0, "chunk framing differs from head map");
    }

    /// A07-0012 — `Main.cs:58465`: the non-CSE underworld transform subtracts
    /// `vector4 - rectangle2.TopLeft*16`, where `vector4` is the CHUNK's saved
    /// `screenPosition` (`:58305`/`:58379`), not the captureBackground head's
    /// worldRect top-left.
    #[test]
    fn a07_0012_non_cse_underworld_uses_chunk_screen_position_as_vector4() {
        let src = include_str!("capture_render.rs").replace("\r\n", "\n");
        let chunk =
            &src[src.find("fn render_chunk(").unwrap()..src.find("fn save_chunk(").unwrap()];
        let call_start = chunk
            .find("underworld_capture_camera_override(")
            .expect("override call");
        let call = &chunk[call_start..call_start + chunk[call_start..].find(");").unwrap()];
        assert!(
            call.contains("[screen_position.x, screen_position.y],"),
            "vector4 = chunk screenPosition = (area.X*16, area.Y*16)"
        );
        assert!(!call.contains("capture_bg_left"), "head worldRect TL must not feed vector4");
        assert!(!call.contains("capture_bg_head_y"), "head worldRect TL must not feed vector4");

        // Second chunk of a 300-tile-wide area at tile y 900: chunk TL
        // (300*16, 900*16) = (4800, 14400); intersection with the underworld
        // band (0,1000,4200,200) is (300,1000,300,200) -> TL (4800, 16000).
        let c = crate::render::bg_target::underworld_capture_camera_override(
            [300, 900, 300, 400],
            4200,
            1200,
            1000,
            1200,
            [300.0 * 16.0, 900.0 * 16.0],
        );
        assert_eq!(c.translation_sub, [0.0, 14400.0 - 16000.0]);
    }

    /// A07-0013 — `Main.cs:58527`: the non-CSE artificial star pass builds
    /// `Scale(num19) * Translate(Area.TopLeft*16 - screenPosition)`. In XNA's
    /// row-vector order the translation is NOT multiplied by `num19`.
    #[test]
    fn a07_0013_artificial_star_origin_is_not_scaled_by_num19() {
        let src = include_str!("capture_render.rs").replace("\r\n", "\n");
        let chunk =
            &src[src.find("fn render_chunk(").unwrap()..src.find("fn save_chunk(").unwrap()];
        assert!(chunk.contains("area_tl - screen_position,"), "translation unscaled");
        assert!(
            !chunk.contains("(area_tl - screen_position) * num19"),
            "translation must not be multiplied by num19"
        );
        // Witness with a 256-tile capture (num19 = 2) whose second chunk sits
        // at x = 2048: translation = AreaTL - chunkScreenPosition = -2048,
        // and fb = 2 * logical + (-2048, 0).
        let num19 = 2.0f32;
        let area_tl = Vec2::new(0.0, 0.0);
        let screen_position = Vec2::new(2048.0, 0.0);
        let origin = area_tl - screen_position;
        assert_eq!(origin, Vec2::new(-2048.0, 0.0));
        let logical = Vec2::new(100.0, 50.0);
        let fb_pos = origin + logical * num19;
        assert_eq!(fb_pos, Vec2::new(-2048.0 + 200.0, 100.0));
        // The old `(area_tl - screen_position) * num19` would double-shift it.
        let old = (area_tl - screen_position) * num19;
        assert_ne!(old, origin);
    }

    /// A07-0014 — `Main.cs:58325-58337`: the capture computes the chunk light
    /// once from the capture biome's `tile_sky` (`ApplyColorOfTheSkiesToTiles`
    /// + `Lighting.LightTiles(area)`); `TileDrawing.Draw` never re-lights, so
    /// `draw_capture_tiles` must not call `draw_tiles` with `compute_light =
    /// true` and the live `cw.params.sky`.
    #[test]
    fn a07_0014_draw_capture_tiles_reuses_the_capture_biome_light() {
        let src = include_str!("capture_render.rs").replace("\r\n", "\n");
        let tiles_fn = &src
            [src.find("fn draw_capture_tiles(").unwrap()..src.find("fn composite_capture(").unwrap()];
        let head = &tiles_fn[tiles_fn.find("draw_tiles(").unwrap()..];
        let call = &head[..head.find("cw.params,").unwrap()];
        assert!(call.contains("\n        false,\n"), "compute_light = false");
        assert!(!call.contains("\n        true,\n"), "no live-sky recompute");
        let chunk =
            &src[src.find("fn render_chunk(").unwrap()..src.find("fn save_chunk(").unwrap()];
        assert!(
            chunk.contains("light_params.sky = sky_back.tile_sky;"),
            "render_chunk lights the chunk from the capture biome sky"
        );
        let sky_pos = chunk.find("light_params.sky = sky_back.tile_sky;").unwrap();
        let compute_pos = chunk
            .find("self.cw.light.compute_into(")
            .expect("chunk light compute");
        let tiles_pos = chunk.find("render_to_targets_tile2_first(").unwrap();
        assert!(
            sky_pos < compute_pos && compute_pos < tiles_pos,
            "chunk light computed before the tile passes"
        );
    }

    /// A07-0015 — `Main.cs:58314-58326`/`:65640`/`:61313-61316`: `SetBackColor`
    /// (`ModifyHorizonLight`) runs BEFORE the captureBackground head forces
    /// `mapFullscreen = false` (`:58381`), so its `ShouldDrawSurfaceBackground`
    /// gate reads the live `Main.mapFullscreen`.
    #[test]
    fn a07_0015_capture_set_back_color_uses_live_map_fullscreen() {
        let src = include_str!("capture_render.rs").replace("\r\n", "\n");
        let sky_back_fn = &src
            [src.find("fn capture_sky_back(").unwrap()..src.find("fn capture_downscale_zoom(").unwrap()];
        let gate = sky_back_fn
            .find("should_draw_surface_background(")
            .expect("horizon gate");
        let gate = &sky_back_fn[gate..gate + 260];
        assert!(gate.contains("cw.map_fullscreen,"), "live mapFullscreen term");
        assert!(
            !gate.contains("            false,\n            false,"),
            "must not hard-code mapFullscreen = false"
        );
        // Behaviour of the predicate the capture now feeds: with the
        // fullscreen map open the horizon blend is skipped; closed it runs.
        // (A07-0225: the trailing pair are `remixWorldGen`/`drunkWorldGen`.)
        assert!(!crate::render::sky::should_draw_surface_background(false, false, true, false, false));
        assert!(crate::render::sky::should_draw_surface_background(false, false, false, false, false));
        assert!(!crate::render::sky::should_draw_surface_background(true, false, false, false, false));
    }

    /// A07-0140 — `Main.cs:58362` `WorldGen.SectionTileFrameWithCheck` only
    /// frames sections that are loaded AND not yet framed
    /// (`WorldGen.cs:81720-81740`). The port's resident world arms every
    /// section loaded + framed at construction (`map_sections.rs`), so the
    /// WithCheck condition is never true for any capture chunk: no reframe.
    #[test]
    fn a07_0140_section_frame_with_check_is_a_noop_for_the_resident_world() {
        let s = crate::map_sections::MapSections::new(4200, 1200);
        assert!(!s.any_unfinished_sections());
        let (ax, ay, aw, ah) = (100, 40, 128, 128);
        for sy in (ay / 150)..=((ay + ah - 1) / 150) {
            for sx in (ax / 200)..=((ax + aw - 1) / 200) {
                assert!(s.section_loaded(sx, sy), "section ({sx}, {sy}) loaded");
                assert!(s.section_framed(sx, sy), "section ({sx}, {sy}) framed");
                assert!(
                    !(s.section_loaded(sx, sy) && !s.section_framed(sx, sy)),
                    "WithCheck would frame ({sx}, {sy})"
                );
            }
        }
    }

    /// A07-0141 — already fixed by a07-0008 (fix5 P079): the capture chunk
    /// passes the App's persistent `TileDrawing._rand` (`cw.tile_draw_rand`)
    /// into `draw_tiles` and seeds no per-chunk FastRandom stream.
    #[test]
    fn a07_0141_capture_tiles_share_the_persistent_tile_draw_rand() {
        let src = include_str!("capture_render.rs").replace("\r\n", "\n");
        let tiles_fn = &src[src.find("fn draw_capture_tiles(").unwrap()..src.find("fn composite_capture(").unwrap()];
        assert!(tiles_fn.contains("        cw.tile_draw_rand,"));
        let chunk = &src[src.find("fn render_chunk(").unwrap()..src.find("fn save_chunk(").unwrap()];
        for slice in [tiles_fn, chunk] {
            assert!(!slice.contains(concat!("leaf_rng", "_shared")));
            assert!(!slice.contains(concat!("scratch.", "leaf_rng")));
            assert!(!slice.contains(concat!("FastRandom::new(", "0x9E37")));
        }
    }

    /// A07-0142 — `WallDrawing.cs:62-73`: the capture wall pass must call
    /// `draw_wall_layer_with_sight` with the live `Main.gfxQuality`
    /// (`cw.scratch.gfx_quality`), not the hardcoded-1.0 `draw_wall_layer`
    /// wrapper.
    #[test]
    fn a07_0142_capture_wall_pass_reads_live_gfx_quality() {
        let src = include_str!("capture_render.rs").replace("\r\n", "\n");
        let layer = &src[src.find("fn render_capture_layer(").unwrap()..src.find("fn draw_capture_tiles(").unwrap()];
        assert!(layer.contains("draw_wall_layer_with_sight("));
        assert!(layer.contains("                cw.scratch.gfx_quality,\n"));
        assert!(!layer.contains("tiles::draw_wall_layer("), "no fixed-1.0 wrapper");
        let tiles = include_str!("../render/tiles.rs");
        assert!(tiles.contains("fn draw_wall_layer_with_sight("));
        assert!(tiles.contains("let num = (120.0 * (1.0 - gfx_quality) + 40.0 * gfx_quality) as i32;"));
    }

    /// A07-0143 — `TileDrawing.cs:693-699`: the capture's non-solid tile pass
    /// emits the liquid-drip gores on the shared `_rand` stream before
    /// `draw_tiles`; `DrawCapture` zeroes `offScreenRange` (`Main.cs:58291-
    /// 58292`) so the scan is pad 0 (the live frame keeps 192).
    #[test]
    fn a07_0143_capture_emits_liquid_drops_in_non_solid_pass_with_pad_zero() {
        let src = include_str!("capture_render.rs").replace("\r\n", "\n");
        let tiles_fn = &src[src.find("fn draw_capture_tiles(").unwrap()..src.find("fn composite_capture(").unwrap()];
        let drops = tiles_fn
            .find("crate::render::foliage::emit_liquid_drops_area(")
            .expect("capture drip emission");
        let draw = drops + tiles_fn[drops..].find("draw_tiles(").expect("capture draw_tiles");
        assert!(drops < draw, "drips roll before the tile pass's _rand gates");
        let gate = tiles_fn[..drops]
            .rfind("if filter == TileFilter::NonSolid")
            .expect("the non-solid pass gate");
        let call = &tiles_fn[gate..draw];
        assert!(call.contains("if filter == TileFilter::NonSolid"), "non-solid pass only");
        assert!(call.contains("            screen,\n            0,\n            water_style,"), "pad 0");
        assert!(call.contains("cw.tile_draw_rand,") && call.contains("cw.main_rand,") && call.contains("cw.gore,"));
        let foliage = include_str!("../render/foliage.rs").replace("\r\n", "\n");
        assert!(foliage.contains("        off_screen_range,\n        world.width,"));
        assert!(!foliage.contains("        192,\n        world.width,"), "pad is a parameter now");
        let live = include_str!("frame/draw.rs").replace("\r\n", "\n");
        assert!(live.contains("screen,\n                            192,\n                            water_style,"));
    }

    /// C0011 — `Main.cs:58576`, `:58586-58592`: the behind-tiles NPC pass
    /// staged before Tile2 must survive the ScreenExtras batch (its
    /// `begin_world_batch` clears `world`), and the ScreenExtras quads must
    /// not be taken as the staged NPCs and painted twice.
    #[test]
    fn a5_c0011_screen_extras_batch_keeps_staged_behind_tile_npcs() {
        let src = include_str!("capture_render.rs").replace("\r\n", "\n");
        let chunk = &src[src.find("fn render_chunk(").unwrap()..src.find("fn save_chunk(").unwrap()];
        let mid = chunk.find("draw_capture_mid_entities(").unwrap();
        let take = chunk.find("let staged_npcs = renderer.take_world();").unwrap();
        let extras = chunk.find("TileFilter::ScreenExtras").unwrap();
        let extras_render = chunk[extras..].find("render_world_only(").unwrap() + extras;
        let falls = chunk.find("draw_capture_waterfalls(").unwrap();
        assert!(
            mid < take && take < extras && extras < extras_render && extras_render < falls,
            "staged NPCs parked after the mid entities, before the ScreenExtras clear and the waterfall seam"
        );
        // `begin_world_batch` (the clear) follows the take.
        let batch = chunk[..extras].rfind("renderer.begin_world_batch();").unwrap();
        assert!(take < batch, "take_world before begin_world_batch clears the range");
        // The waterfall call forwards the parked quad list.
        let call = &chunk[falls..falls + chunk[falls..].find(");").unwrap()];
        assert!(call.contains("&liquid_alpha, staged_npcs,"), "staged NPCs forwarded");
        let ce = include_str!("capture_entities.rs").replace("\r\n", "\n");
        let wf = &ce[ce.find("pub(crate) fn draw_capture_waterfalls").unwrap()
            ..ce.find("pub(crate) fn draw_capture_entity_tail").unwrap()];
        assert!(
            wf.contains("staged_npcs: Vec<tr_render::SpriteInstance>,")
                && !wf.contains("take_world("),
            "the waterfall seam no longer takes the ScreenExtras leftovers"
        );
        assert!(wf.contains("renderer.world.extend(staged_npcs);"));
    }

    /// C0168 — `Main.cs:58576` -> `PostDrawTiles(false)` (`TileDrawing.cs:428-430`):
    /// capture's DrawTileEntities seam must draw Void Lenses, teleportation
    /// pylons and Master trophies alongside the ScreenExtras tile pass.
    #[test]
    fn a5_c0168_capture_draw_tile_entities_draws_pylons_trophies_void_lenses() {
        let src = include_str!("capture_render.rs").replace("\r\n", "\n");
        let chunk = &src[src.find("fn render_chunk(").unwrap()..src.find("fn save_chunk(").unwrap()];
        let extras = chunk.find("TileFilter::ScreenExtras").unwrap();
        let spawn = chunk.find("draw_pylons_trophies_void(").expect("pylon/trophy/void-lens seam");
        let render = chunk[spawn..].find("render_world_only(").unwrap() + spawn;
        let falls = chunk.find("draw_capture_waterfalls(").unwrap();
        assert!(
            extras < spawn && spawn < render && render < falls,
            "pylon/trophy/void-lens pass inside the DrawTileEntities(false) batch, before waterfalls"
        );
        let call_start = chunk
            .find("let special_env = crate::render::pylons::SpecialEnv {")
            .unwrap();
        let call = &chunk[call_start..render];
        assert!(call.contains(
            "pylon_counter: self.cw.tile_anim.tile_frame_counter[597].max(0) as u32,"
        ));
        assert!(call.contains(
            "lens_counter: self.cw.tile_anim.tile_frame_counter[491].max(0) as u32,"
        ));
        assert!(call.contains("show_invisible: capture_show_invisible(&self.cw),"));
        assert!(call.contains("&mut *self.cw.tile_draw_rand,"));
        assert!(call.contains("&mut *self.cw.main_rand,"));
        assert!(call.contains("&mut *self.cw.dust,"));
        assert!(call.contains("self.cw.spawn_ctx,"));
        assert!(call.contains("&no_highlight,"));
        let pylons = include_str!("../render/pylons.rs");
        assert!(pylons.contains("pub(crate) fn draw_pylons_trophies_void("));
        // The live path keeps its own call unchanged.
        let live = include_str!("frame/draw.rs");
        assert!(live.matches("draw_pylons_trophies_void(").count() >= 1);
    }

    /// C0170 — `Main.cs:58316`, `:64747`, `:64914-64917`: on `netMode == 2`
    /// the capture takes the full server branch: no stars,
    /// `isInGameMenuOrIsServer`, and `atmo = 1f`.
    #[test]
    fn a5_c0170_capture_netmode_2_uses_consistent_server_branches() {
        assert_eq!(capture_sky_atmo(2, 0.25), 1.0);
        assert_eq!(capture_sky_atmo(1, 0.25), 0.25);
        assert_eq!(capture_sky_atmo(0, 0.0), 0.0);
        let src = include_str!("capture_render.rs").replace("\r\n", "\n");
        let sky_back = &src[src.find("fn capture_sky_back(").unwrap()
            ..src.find("fn capture_downscale_zoom(").unwrap()];
        assert!(sky_back.contains("in_game_menu_or_server: cw.net_mode == 2,"));
        assert!(!sky_back.contains("in_game_menu_or_server: false,"));
        assert!(sky_back.contains("let atmo = capture_sky_atmo(cw.net_mode, atmo);"));
        // Stars (natural + artificial) and the lens-flare celestial pin all
        // test the same `net_mode == 2` server condition.
        let chunk = &src[src.find("fn render_chunk(").unwrap()..src.find("fn save_chunk(").unwrap()];
        assert!(chunk.contains("if self.cw.net_mode != 2"));
        assert!(chunk.contains("&& self.cw.net_mode != 2"));
        assert!(chunk.contains("self.cw.net_mode == 2,"));
    }

    /// C0169 — `Main.DrawCapture` (`Main.cs:58286`, `:58306-58312`,
    /// `:58687`): the capture's local `liquidAlpha` copy overrides only slots
    /// 0..=10 (skipping lava 1); 11..=14 keep the live values (the live
    /// water-style cross-fade/shimmer fades).
    #[test]
    fn a5_c0169_capture_liquid_alpha_preserves_live_high_slots() {
        let mut live = [0.0f32; 15];
        live[1] = 0.25; // lava slot: skipped by the C# loop, kept from live
        live[12] = 0.6; // cross-fade slot
        live[13] = 0.4; // shimmer/ocean fade slot
        let got = capture_liquid_array(&live, 3);
        assert_eq!(got[3], 1.0, "capture biome water style is forced to 1");
        assert_eq!(got[0], 0.0, "other water styles are zeroed");
        assert_eq!(got[10], 0.0, "slot 10 is in the 0..=10 override range");
        assert_eq!(got[1], 0.25, "slot 1 (lava) is skipped");
        assert_eq!(
            got[11..=14],
            [0.0f32, 0.6, 0.4, 0.0],
            "slots 11..=14 keep the live values"
        );
        assert_eq!(live[3], 0.0, "the live array is not mutated");
        let src = include_str!("capture_render.rs").replace("\r\n", "\n");
        let chunk = &src[src.find("fn render_chunk(").unwrap()..src.find("fn save_chunk(").unwrap()];
        assert!(chunk.contains("live_liquid_alpha[13] = self.cw.params.shimmer_alpha;"));
        assert!(chunk.contains("let liquid_alpha = capture_liquid_array(&live_liquid_alpha, ws);"));
        assert!(!chunk.contains("liquid_alpha[i] = if i == ws { 1.0 } else { 0.0 };"));
    }

    /// C0680 — `Main.cs:58540` `DrawWalls()` draws walls only: the capture's
    /// Wall layer no longer runs the no-op `draw_tiles(TileFilter::Wall)` walk
    /// before `draw_wall_layer_with_sight`.
    #[test]
    fn a5_c0680_capture_wall_layer_skips_noop_tile_walk() {
        let src = include_str!("capture_render.rs").replace("\r\n", "\n");
        let layer = &src[src.find("fn render_capture_layer(").unwrap()
            ..src.find("fn draw_capture_tiles(").unwrap()];
        let wall = layer.find("SceneLayer::Wall =>").expect("Wall arm");
        let water = layer.find("SceneLayer::Water | SceneLayer::BackWater =>").expect("Water arm");
        let arm = &layer[wall..water];
        assert!(arm.contains("renderer.begin_world_batch();"));
        assert!(arm.contains("draw_wall_layer_with_sight("));
        assert!(arm.contains("renderer.render_world_only("));
        assert!(
            !arm.contains("draw_capture_tiles("),
            "Wall layer must not run the no-op draw_tiles(TileFilter::Wall) walk"
        );
        assert!(!layer.contains("draw_capture_tiles(renderer, cw, TileFilter::Wall"));
    }

    /// C0681 — `Main.cs:58361`: `LiquidRenderer.Instance.PrepareDraw(drawArea)`
    /// runs once per chunk before the background/foreground `DrawLiquid`
    /// composites; the port builds the liquid draw list once and passes it to
    /// both the BackWater and Water layers.
    #[test]
    fn a5_c0681_capture_builds_liquid_draws_once_per_chunk() {
        let src = include_str!("capture_render.rs").replace("\r\n", "\n");
        let chunk = &src[src.find("fn render_chunk(").unwrap()..src.find("fn save_chunk(").unwrap()];
        assert_eq!(
            chunk.matches("liquid_draw::build(").count(),
            1,
            "one liquid draw-list build per chunk"
        );
        let build = chunk.find("liquid_draw::build(").unwrap();
        let tiles = chunk.find("render_to_targets_tile2_first(").unwrap();
        assert!(
            build < tiles,
            "PrepareDraw-equivalent build precedes the layer callbacks"
        );
        assert!(chunk.contains("let liquid_draws = tr_core::liquid_draw::build(cw.world, lx0, ly0, lx1, ly1);"));
        assert!(chunk.contains("&liquid_alpha, &liquid_draws, ws,"));
        let layer = &src[src.find("fn render_capture_layer(").unwrap()
            ..src.find("fn draw_capture_tiles(").unwrap()];
        assert!(
            !layer.contains("liquid_draw::build("),
            "layer callbacks reuse the per-chunk liquid draw list"
        );
        assert!(layer.contains("liquid_draws: &[tr_core::liquid_draw::LiquidDraw]"));
        assert!(layer.contains("liquid_draws, pass, liquid_style, alpha,"));
        let water = &layer[layer.find("SceneLayer::Water | SceneLayer::BackWater =>").unwrap()
            ..layer.find("SceneLayer::Background | SceneLayer::BackgroundSwap =>").unwrap()];
        // Both composites are driven per chunk from the same built list.
        assert!(
            chunk.matches("composite_capture(").count() >= 2,
            "BackWater and Water composites both run per chunk"
        );
        assert!(water.contains("LiquidPass::Foreground") && water.contains("LiquidPass::Background"));
    }

    /// C0682 — `Main.cs:58287-58288`: save/override one int, not a whole
    /// `SceneMetrics` copy per layer. One per-chunk clone (only when
    /// `captureBackground` draws with it) is shared with the Background layer.
    #[test]
    fn a5_c0682_capture_metrics_cloned_once_per_chunk() {
        let src = include_str!("capture_render.rs").replace("\r\n", "\n");
        let prod = &src[..src.find("#[cfg(test)]").expect("tests module")];
        assert_eq!(
            prod.matches("cw.metrics.clone()").count(),
            1,
            "exactly one SceneMetrics clone per captured chunk"
        );
        let chunk = &src[src.find("fn render_chunk(").unwrap()..src.find("fn save_chunk(").unwrap()];
        assert!(chunk.contains("settings.capture_background.then(|| {"));
        assert!(chunk.contains("metrics.holy_tile_count = if settings.biome.background_index == 6 {"));
        assert!(chunk.contains("capture_background, capture_metrics.as_ref(), chunk_screen, screen_position,"));
        let layer = &src[src.find("fn render_capture_layer(").unwrap()
            ..src.find("fn draw_capture_tiles(").unwrap()];
        assert!(
            !layer.contains("metrics.clone()"),
            "Background layer must not re-clone SceneMetrics"
        );
        assert!(layer.contains("capture_metrics: Option<&tr_core::scene::SceneMetrics>,"));
        assert!(layer.contains("let capture_metrics = capture_metrics.unwrap_or(cw.metrics);"));
        assert!(layer.contains("show_invisible, &capture_metrics, cw.ug_back,"));
    }
}
