//! S1-G-13 layer-target CONSUMERS — the gated draw path that renders the
//! world through the `RenderTargetFamily` instead of the single G6-cached
//! world range. Rides `TR_LAYER_TARGETS` (default OFF: the fused frame path
//! is frozen until the draw-pass-order A/B lands — ANALYSIS "The
//! render-target family (S1-G-13)").
//!
//! Ports the consumer half of `Main.RenderToTargets` + `Main.DoDraw`'s
//! composite sites:
//! - the per-layer render callbacks (`RenderTiles`/`RenderTiles2`/
//!   `RenderWater`/`RenderBackgroundWater`/`RenderWallsAndBlacks`/
//!   `RenderBackground`, `Main.cs:57329-57386`, `:55183-55218`,
//!   `:58056-58091`) driven through [`tr_render::render_to_targets`];
//! - the skyTarget bind + clear gate (`Main.cs:62021-62027`);
//! - the layer composites (`Main.cs:62196`/`:62213`/`:63333`/`:63367`/
//!   `:63447`; the water composite `:62308` runs after the entity passes).
//!
//! The executor ([`tr_render::render_to_targets`]) owns the layer update
//! ORDER (frozen: the phase arms then tile→tile2→backWater→background→wall→
//! water). This module supplies the callbacks + the composite sequence.
//! Free functions (not `App` methods): the draw region destructures the App
//! fields, so the callbacks receive exactly the borrows they read.

use glam::Vec2;
use tr_core::lighting::{LightMap, LightParams, LightStyle};
use tr_core::{World, TILE_PX};
use tr_render::{LayerCamera, RenderTargetFamily, SceneLayer, SpriteRenderer};

use crate::assets;
use crate::render::entities::{ArmorKinds, NpcAssets, PlayerAssets};
use crate::render::sky::SkyAssets;
use crate::render::tiles::{draw_tiles, DrawScratch, TileDrawStats, TileFilter};

/// The per-frame inputs the layer callbacks + composites read, snapshotted
/// from the draw region before the executor runs.
pub(crate) struct LayerFrame<'a> {
    pub world: &'a World,
    pub lookups: &'a mut assets::Lookups,
    pub atlas: Option<&'a tr_render::Atlas>,
    pub sky: &'a SkyAssets,
    pub light: &'a mut LightMap,
    pub scratch: &'a mut DrawScratch,
    pub params: &'a LightParams,
    /// `Main.essScale` (the world-drop `ItemSlot.GetItemLight` pulse arms,
    /// G1-5).
    pub ess_scale: f32,
    pub style: &'a LightStyle,
    pub entity_lights: &'a crate::entity_lights::EntityLights,
    pub anim_time: f32,
    pub waterfall: &'a mut tr_core::waterfall::WaterfallManager,
    pub liquid_alpha: &'a [f32; 15],
    pub sparkle_seed: u64,
    pub wind: &'a tr_core::wind::Wind,
    pub grass_wind_counter: f32,
    pub tree_wind_counter: f32,
    pub sunflower_wind_counter: f32,
    pub vine_wind_counter: f32,
    pub wiring: &'a tr_core::wiring::Wiring,
    pub party_is_up: bool,
    pub show_invisible_blocks: bool,
    /// `Lighting.NotRetro` — the rock/magma 9-/4-slice gate (J5-11).
    pub not_retro: bool,
    /// `Main.BackgroundEnabled` — the "Backgrounds" settings gate.
    pub background_enabled: bool,
    /// `Lighting.GlobalBrightness` (`Lighting.cs:109-116`): 1.2, or 1.0 while
    /// the local player is blinded — the underground backdrop's ramp base
    /// (`Main.cs:54282`).
    pub global_brightness: f32,
    pub tile_anim: &'a tr_core::drawdata_anim::TileAnimator,
    /// `LiquidRenderer._animationFrame` / `_waterfallAnimationFrame`
    /// (`LiquidRenderer.cs:844-845`) — the frame's liquid texture clock.
    pub liquid_frames: (i32, i32),
    /// `Main.cloudAlpha` (`rain.visual_alpha()`) — the case-83 herb sheet
    /// swap's waterleaf gate.
    pub rain_cloud_alpha: f32,
    /// `Main.critterCage` (`Main.cs:1445`) — the tile pass clears/sets it.
    pub critter_cage: &'a mut bool,
    /// `Main.chest[]` (`Main.cs:66994`) — the chest lid-frame input.
    pub chests: &'a [crate::chest::WorldChest],
    /// `Main.*CageFrame` animator (`Main.cs:66902-66972`).
    pub cage_anim: &'a mut tr_core::drawdata_cages::CritterCageAnimator,
    /// `LiquidRenderer._random` (`LiquidRenderer.cs:132`) — the lava-bubble
    /// drain's private stream (NOT a swap key).
    pub liquid_rand: &'a mut tr_core::UnifiedRandom,
    /// `Main.dust` — the orb-family emit slice's pool.
    pub dust: &'a mut tr_core::particles::DustPool,
    /// `Dust.NewDust`'s cull inputs (`App::spawn_ctx`).
    pub spawn_ctx: &'a tr_core::particles::SpawnCtx,
    /// `Main.martianLight` (`Main.cs:1231`) — the `_martianGlow` feed.
    pub martian_light: f32,
    /// `MoonLordScreenShaderData.LatestFilterStrength`.
    pub latest_filter_strength: f32,
    /// `world.frame_rng` snapshot the orb-family's `NewDust` rolls ride
    /// (the fused path clones/restores it around the pass).
    pub orb_main_rand: &'a mut tr_core::UnifiedRandom,
    /// The orb-family's `Dust.NewDust` cull inputs (same `spawn_ctx`).
    pub orb_ctx: &'a tr_core::particles::SpawnCtx,
    /// `Main.gamePaused` (`Main.cs:38427`).
    pub game_paused: bool,
    /// The frame's world camera (the view centre) + zoom + backbuffer size.
    pub camera: Vec2,
    pub zoom: f32,
    pub screen: Vec2,
    /// `Main.BackgroundViewMatrix`'s zoom (`ForcedMinimumZoom`) — the sky
    /// range renders at this, not the world zoom (`Main.cs:61998`).
    pub sky_zoom: f32,
    /// `Main.caveParallax` — the background composite's X shift.
    pub cave_parallax: f32,
    /// The entity inputs the direct-screen blocks draw (`DoDraw_WallsTilesNPCs`'
    /// entity arms, `Main.cs:63265-63305`); the tile-target callbacks never
    /// draw them (the `TileFilter` halves gate them out).
    pub player: Option<&'a crate::player::Player>,
    pub player_assets: &'a PlayerAssets,
    pub held: Option<(u16, f32, u16)>,
    pub armor: ArmorKinds,
    pub npcs: &'a [crate::npc::Npc],
    pub npc_assets: &'a NpcAssets,
    pub items: &'a [crate::item::ItemDrop],
    pub remote: &'a [crate::net::PlayerNet],
    pub edit_target: Option<(i32, i32)>,
    /// W4-g68: the `EmitTreeLeaves` spawns go straight into the gore pool
    /// (`Main.gore`) — the retired 400-cap `LeafSpawn` Vec channel is gone.
    /// `main_rand` is the bare `Main.rand` stand-in the `NewGore*` internals
    /// roll on; the tile-draw emission runs outside every SwapRandom block.
    pub gore: &'a mut tr_core::gore::GorePool,
    pub main_rand: &'a mut tr_core::UnifiedRandom,
    /// `TileDrawing._isActiveAndNotPaused` (`TileDrawing.cs:469`).
    pub emit_effects: bool,
    /// `FocusHelper.AllowMiscDustEffects` = `!WorldUpdateStepper.DrawnThisUpdate`
    /// (`FocusHelper.cs:39`, `Main.cs:22741`/`:23253`) — the bone-arm tip
    /// puff gate (a18-mb1-1). Distinct from [`Self::emit_effects`].
    pub allow_misc_dust: bool,
    /// `Main.SceneMetrics` — the g72e 14-arg `draw_background`'s style-pick
    /// input (W4-g72 closeout delta 64d §2). `show_invisible_blocks` above
    /// is the TILE-pass flag; the bg call reads `env::show_invisible()`
    /// directly, the same pin.
    pub metrics: &'a tr_core::scene::SceneMetrics,
    /// The live `Main.bgStyle` (`Main.cs:57398-57453`) — the water sheet's
    /// primary selector (`CalculateWaterStyle`).
    pub bg_style: i32,
    /// `Main.undergroundBackground` latch (`Main.cs:52823-52841`), carried
    /// across frames on the App like `hellBlackBoxBottom` — the layer
    /// callback threads it (delta 64d §2).
    pub ug_back: &'a mut crate::render::bg_styles::UgBackState,
    /// `draw_3204`: the `MoonlordDeathDrama` state the fused `All` walk draws
    /// at its behind-gore seam (`Main.cs:63276-63277`). The layer callbacks
    /// run split filters only, so their passes never read it.
    pub scene_state: &'a tr_core::scene::SceneState,
}

/// `Main.RenderToTargets` (`Main.cs:57277-57327`) EXECUTED with the App's
/// per-layer callbacks, then the `DoDraw` composites through the tile layer
/// with the direct-screen blocks interleaved at their C# sites:
/// backWater (`:62196`) → background (`:62213`) → wall (`:63447`) → tile2
/// (`:63367`) → the extras block (`DoDraw_Waterfalls` `:63306` + the
/// behind-tiles NPCs `:63293` + `PostDrawTiles`' foliage/vines) → tile
/// (`:63333`) → the entity tail (`:63301`, `:62256`, `:62278`). The water
/// composite (`:62308`) runs LATER — [`composite_water`] — after the
/// caller's rain/gore/projectile passes, like the C#.
///
/// `render_count` is `Main.renderCount`'s port (the lighting phase index,
/// `LightingEngine.cs:90-103`); it advances one step per call
/// (`IncrementState`, `:110-113`). Returns the accumulated tile stats.
pub(crate) fn render_layer_targets(
    gpu: &tr_render::Gpu,
    renderer: &mut SpriteRenderer,
    family: &mut RenderTargetFamily,
    frame: &mut LayerFrame<'_>,
    compositor: &mut tr_render::TargetCompositor,
    render_count: &mut i32,
    dst: &wgpu::TextureView,
    now_secs: f32,
) -> TileDrawStats {
    let mut stats = TileDrawStats::default();
    // GATE RNG fix (`TileDrawing._rand`, `TileDrawing.cs:104,191`): ONE
    // stream per frame across the halves + the direct-screen blocks. The
    // fused walk rolls the kind-192 leaf cells (all SOLID —
    // `TILE_SOLID.has(192)`, no forced override) row-major, then the
    // foliage `EmitTreeLeaves` rolls; the gated path reproduces that
    // consumption order exactly: Solid cells → NonSolid cells (no rolls —
    // 192 is solid) → extras foliage. Pre-seed with the fused pin.
    frame.scratch.leaf_rng_shared = true;
    frame.scratch.leaf_rng = Some(tr_core::tile_light::FastRandom::new(
        frame.sparkle_seed ^ 0x9E37_79B9_7F4A_7C15,
    ));
    // `Main.Camera.Center` / `Camera.ScaledSize` (`Camera.cs:14,50`): the
    // port's camera is the view centre, the backbuffer the unscaled size
    // (the zoom-1 layer path — the GameViewMatrix translation is 0 at the
    // port's forced-minimum-zoom floor).
    let camera_center = [frame.camera.x, frame.camera.y];
    let camera_scaled_size = [frame.screen.x, frame.screen.y];
    // Park the frame's world range while the layer callbacks render their
    // own batches into the same slot (the C# keeps one spriteBatch per
    // callback, `Main.cs:57374-57384`).
    let parked_world = renderer.take_world();
    let count = *render_count;
    tr_render::render_to_targets(
        family,
        &gpu.device,
        &gpu.queue,
        true,
        false,
        count,
        camera_center,
        camera_scaled_size,
        |layer, view, cam| {
            render_one_layer(gpu, renderer, frame, layer, view, cam, &mut stats);
        },
    );
    // `LightingEngine.IncrementState` (`LightingEngine.cs:110-113`): the
    // phase index cycles Scan(1)→Blur(2)→MinimapUpdate(3)→ExportMetrics(0).
    *render_count = match count {
        1 => 2,
        2 => 3,
        3 => 0,
        _ => 1,
    };
    // The composites + the interleaved direct-screen blocks. The parked
    // world range stays parked until after the tile composite (the
    // direct-screen blocks render their own batches into the slot).
    let screen_position = [
        frame.camera.x - frame.screen.x * 0.5 / frame.zoom,
        frame.camera.y - frame.screen.y * 0.5 / frame.zoom,
    ];
    // `Main.cs:62196` / `:62213` — the background halves under the world.
    composite_one(gpu, renderer, family, compositor, SceneLayer::BackWater, frame, screen_position, camera_center, dst, now_secs);
    composite_one(gpu, renderer, family, compositor, SceneLayer::Background, frame, screen_position, camera_center, dst, now_secs);
    // `DoDraw_WallsAndBlacks` (`Main.cs:63447`).
    composite_one(gpu, renderer, family, compositor, SceneLayer::Wall, frame, screen_position, camera_center, dst, now_secs);
    // a13-layer-01-2 - `DrawCachedNPCs(DrawCacheNPCsBehindNonSolidTiles,
    // behindTiles: true)` (`Main.cs:64997`), which the C# paints BEFORE the
    // non-solid tile composite (`DoDraw_Tiles_NonSolid`, `:64998`) so those
    // NPCs sit UNDER the non-solid tiles. It moved out of the `ScreenExtras`
    // block below (which used to run it after this composite).
    draw_direct_screen(
        gpu,
        renderer,
        frame,
        TileFilter::ScreenBehindNonSolid,
        dst,
        now_secs,
        &mut stats,
    );
    // `DoDraw_Tiles_NonSolid` (`Main.cs:63367`).
    composite_one(gpu, renderer, family, compositor, SceneLayer::Tile2, frame, screen_position, camera_center, dst, now_secs);
    // The extras block between the tile2 and tile composites:
    // `DoDraw_Waterfalls` (`:63306`) + `DoDraw_DrawNPCsBehindTiles`
    // (`:63293`) + `PostDrawTiles(false)`'s foliage/vines
    // (`TileDrawing.cs:414-432`).
    draw_direct_screen(gpu, renderer, frame, TileFilter::ScreenExtras, dst, now_secs, &mut stats);
    // `DoDraw_Tiles_Solid` (`Main.cs:63333`).
    composite_one(gpu, renderer, family, compositor, SceneLayer::Tile, frame, screen_position, camera_center, dst, now_secs);
    // The frame's parked world range — the over-tile world passes the draw
    // region pushed (the tile-crack overlay `Main.DrawTileCracks`, the wire
    // overlay `Main.DrawWires`, `Main.cs:63343`/`:62309`) — renders over the
    // tile composite, under the entity tail.
    renderer.restore_world(parked_world);
    renderer.render_world_only(
        gpu, dst, frame.camera.to_array(), frame.zoom, now_secs, None,
    );
    // The entity tail: NPCs over tiles (`:63301`), players (`:62256`),
    // items (`:62278`), the edit cursor.
    draw_direct_screen(gpu, renderer, frame, TileFilter::Screen, dst, now_secs, &mut stats);
    // GATE RNG fix: the frame's stream is consumed; drop the shared mode so
    // a later fused call (gate toggled off) re-seeds from its own pin.
    frame.scratch.leaf_rng_shared = false;
    frame.scratch.leaf_rng = None;
    stats
}

/// `Main.cs:62308` — the waterTarget composite, after the entity passes
/// (the caller runs it once the rain/gore/projectile ranges are drawn).
pub(crate) fn composite_water(
    gpu: &tr_render::Gpu,
    renderer: &mut SpriteRenderer,
    family: &RenderTargetFamily,
    frame: &LayerFrame<'_>,
    compositor: &mut tr_render::TargetCompositor,
    dst: &wgpu::TextureView,
    now_secs: f32,
) {
    let target = &family.water;
    let screen_position = [
        frame.camera.x - frame.screen.x * 0.5 / frame.zoom,
        frame.camera.y - frame.screen.y * 0.5 / frame.zoom,
    ];
    let position = tr_render::layer_composite_position(
        SceneLayer::Water,
        target.position(),
        target.size(),
        screen_position,
        [frame.camera.x, frame.camera.y],
        frame.cave_parallax,
    );
    renderer.draw_target_with(
        compositor,
        gpu,
        dst,
        target.view(),
        target.size(),
        position,
        frame.camera.to_array(),
        frame.zoom,
        frame.screen.to_array(),
        now_secs,
        wgpu::LoadOp::Load,
    );
}

/// One `DoDraw` layer composite — `spriteBatch.Draw(target.Texture, Position
/// - screenPosition [+ parallax], Color.White)` through the shared
/// [`tr_render::TargetCompositor`]. A free function (not a closure) so the
/// `&mut renderer` borrow ends at each call, letting the direct-screen
/// blocks interleave.
#[allow(clippy::too_many_arguments)]
fn composite_one(
    gpu: &tr_render::Gpu,
    renderer: &mut SpriteRenderer,
    family: &RenderTargetFamily,
    compositor: &mut tr_render::TargetCompositor,
    layer: SceneLayer,
    frame: &LayerFrame<'_>,
    screen_position: [f32; 2],
    camera_center: [f32; 2],
    dst: &wgpu::TextureView,
    now_secs: f32,
) {
    let target = family.layer(layer);
    let position = tr_render::layer_composite_position(
        layer,
        target.position(),
        target.size(),
        screen_position,
        camera_center,
        frame.cave_parallax,
    );
    // Every layer composite runs inside the one batch opened at
    // `Main.cs:63851` (`spriteBatch.Begin(..., Transform)`), where
    // `Transform => GameViewMatrix.TransformationMatrix` (`Main.cs:2942`)
    // and `GameViewMatrix.Zoom = ForcedMinimumZoom * Clamp(GameZoomTarget,
    // 1, 2)` (`Main.cs:63704`) — i.e. the WORLD zoom, not
    // `BackgroundViewMatrix.Zoom` (`ForcedMinimumZoom`, `:63703`). The
    // background halves are plain `spriteBatch.Draw(backgroundTarget...)`
    // (`Main.cs:63901`/`:63919`), so they scale by `frame.zoom` like the
    // rest. Only the sky backdrop (and the layer-target CONTENT, zoom 1,
    // `WorldSceneLayerTarget.cs:52`) uses `sky_zoom`.
    renderer.draw_target_with(
        compositor,
        gpu,
        dst,
        target.view(),
        target.size(),
        position,
        frame.camera.to_array(),
        frame.zoom,
        frame.screen.to_array(),
        now_secs,
        wgpu::LoadOp::Load,
    );
}

/// The skyTarget bind + clear gate (`Main.cs:62021-62027`) and the sky
/// capture: when [`tr_render::sky_target_active`] holds, the sky range
/// renders into the skyTarget (cleared transparent first, `:62025-62026`)
/// and the target composites onto `dst` at the screen origin
/// (`FilterManager.EndCapture`'s sky draw, `FilterManager.cs:150`);
/// otherwise the sky range renders straight to `dst` (the port's
/// no-filter equivalent of the `drawToScreen` sky path).
pub(crate) fn render_sky_target(
    gpu: &tr_render::Gpu,
    renderer: &mut SpriteRenderer,
    family: &RenderTargetFamily,
    frame: &LayerFrame<'_>,
    compositor: &mut tr_render::TargetCompositor,
    dst: &wgpu::TextureView,
    sky_active: bool,
    now_secs: f32,
) {
    if sky_active {
        // `SetRenderTarget(skyTarget)` + `Clear(Transparent)` (`:62025-62026`).
        family.sky.clear_transparent(&gpu.device, &gpu.queue);
        renderer.render_back(
            gpu,
            family.sky.view(),
            frame.camera.to_array(),
            frame.sky_zoom,
            now_secs,
            None,
        );
        // The sky merge (`FilterManager.cs:150`): a screen-space draw at
        // the origin — the identity camera (cam = screen/2, zoom 1) maps
        // world [0,0] to screen [0,0].
        let size = family.sky.texture().size();
        renderer.draw_target_with(
            compositor,
            gpu,
            dst,
            family.sky.view(),
            (size.width, size.height),
            [0.0, 0.0],
            [frame.screen.x * 0.5, frame.screen.y * 0.5],
            1.0,
            frame.screen.to_array(),
            now_secs,
            wgpu::LoadOp::Load,
        );
    } else {
        renderer.render_back(
            gpu,
            dst,
            frame.camera.to_array(),
            frame.sky_zoom,
            now_secs,
            None,
        );
    }
}

/// One `layerTarget.UpdateContent(this.RenderX)` callback — the App's
/// `RenderTiles`/`RenderTiles2`/`RenderWater`/`RenderBackgroundWater`/
/// `RenderWallsAndBlacks`/`RenderBackground` dispatch. The camera override
/// (`WorldSceneLayerTarget.cs:49-52`) is applied for the duration of the
/// render; the callback's batch renders alone into the layer view (the
/// transparent clear already ran in `update_content`).
fn render_one_layer(
    gpu: &tr_render::Gpu,
    renderer: &mut SpriteRenderer,
    frame: &mut LayerFrame<'_>,
    layer: SceneLayer,
    view: &wgpu::TextureView,
    cam: LayerCamera,
    stats: &mut TileDrawStats,
) {
    // The layer framebuffer size override (`WorldSceneLayerTarget.cs:49-50`).
    renderer.set_screen_override(Some(cam.screen_size));
    // The layer camera: `cam.screen_position` is the world-px top-left, so
    // the view centre is position + size/2; the zoom resets to 1 (`:52`).
    let layer_cam = Vec2::new(
        cam.screen_position[0] + cam.screen_size[0] * 0.5,
        cam.screen_position[1] + cam.screen_size[1] * 0.5,
    );
    let layer_screen = Vec2::new(cam.screen_size[0], cam.screen_size[1]);
    match layer {
        SceneLayer::Tile | SceneLayer::Tile2 => {
            // `RenderTiles`/`RenderTiles2` (`Main.cs:57329-57369`):
            // `DrawTiles(solidLayer, intoRenderTargets: true)`.
            let filter = if layer == SceneLayer::Tile {
                TileFilter::Solid
            } else {
                TileFilter::NonSolid
            };
            renderer.begin_world_batch();
            let s = draw_tile_pass(renderer, frame, filter, layer_cam, cam.zoom, layer_screen);
            accumulate(stats, &s);
            renderer.render_world_only(
                gpu, view, layer_cam.to_array(), cam.zoom, frame.anim_time, None,
            );
        }
        SceneLayer::Wall => {
            // `RenderWallsAndBlacks` (`Main.cs:58056-58067`): `RenderBlacks`
            // (the dark-cell merge) THEN `RenderWalls`, one batch.
            renderer.begin_world_batch();
            let blacks =
                draw_tile_pass(renderer, frame, TileFilter::Wall, layer_cam, cam.zoom, layer_screen);
            accumulate(stats, &blacks);
            let (x0, y0, x1, y1) = view_rect(frame.world, layer_cam, layer_screen);
            crate::render::tiles::draw_wall_layer(
                renderer, frame.world, frame.lookups, frame.atlas, frame.light,
                frame.style, frame.anim_time, x0, y0, x1, y1,
                frame.show_invisible_blocks, frame.params.disco, stats,
            );
            renderer.render_world_only(
                gpu, view, layer_cam.to_array(), cam.zoom, frame.anim_time, None,
            );
        }
        SceneLayer::Water | SceneLayer::BackWater => {
            // `RenderWater` / `RenderBackgroundWater` (`Main.cs:57371-57386`,
            // `:55183-55198`): `DrawWaters()` / `DrawWaters(isBackground: true)`.
            renderer.begin_world_batch();
            let pass = if layer == SceneLayer::Water {
                crate::render::liquids::LiquidPass::Foreground
            } else {
                crate::render::liquids::LiquidPass::Background
            };
            let (x0, y0, x1, y1) = view_rect(frame.world, layer_cam, layer_screen);
            let draws = tr_core::liquid_draw::build(frame.world, x0, y0, x1, y1);
            let mut water_style = crate::biome::calculate_water_style_with_fountain(
                frame.world,
                frame.metrics,
                frame.bg_style,
                frame.metrics.active_fountain_color,
            );
            if let Some(n) = crate::env::water_style() {
                water_style = n.min(14);
            }
            stats.liquids += crate::render::liquids::draw_waters(
                renderer, frame.world, frame.lookups, frame.atlas, frame.light,
                frame.style, frame.anim_time, frame.liquid_frames, &draws, pass,
                water_style, frame.liquid_alpha,
                frame.player.map(|p| p.frame_state.lava_opacity).unwrap_or(1.0),
            );
            renderer.render_world_only(
                gpu, view, layer_cam.to_array(), cam.zoom, frame.anim_time, None,
            );
        }
        SceneLayer::Background | SceneLayer::BackgroundSwap => {
            // `RenderBackground` (`Main.cs:55200-55218`): `DrawBackground`
            // — the underground backdrop, pushed into the back range. The
            // C# renders it under `BackgroundViewMatrix` (zoom =
            // `ForcedMinimumZoom`); the layer override resets the zoom to 1
            // (`WorldSceneLayerTarget.cs:52`) and `draw_background` lays out
            // in unzoomed screen space, so the backdrop renders at zoom 1.
            let parked_back = renderer.take_back();
            renderer.begin_back_batch();
            // `Main.hellBlackBoxBottom` is carried across frames on the
            // App; the layer callback's own black-box line starts fresh
            // (the box consumes the previous magma pass of THIS target).
            let mut hell_bottom = 0.0;
            // W4-g72 closeout delta 64d §2: the 10→14-arg append — the
            // `TR_SHOW_INVISIBLE` env pin (NOT `show_invisible_blocks`,
            // which is the tile-pass flag but rides the same pin), the
            // frame's scene metrics, the App's live cavern-style latch,
            // and the unwired shimmer ramp at 0.0 (draw.rs feeds 0.0 too).
            crate::render::bg::draw_background(
                renderer, layer_cam, 1.0, layer_screen, frame.world,
                frame.sky, frame.light, frame.not_retro, frame.cave_parallax, frame.anim_time,
                &mut hell_bottom,
                crate::env::show_invisible(), frame.metrics, frame.ug_back, 0.0,
                frame.background_enabled,
                frame.global_brightness,
            );
            renderer.render_back(gpu, view, layer_cam.to_array(), 1.0, frame.anim_time, None);
            renderer.restore_back(parked_back);
        }
    }
    renderer.set_screen_override(None);
}

/// One `draw_tiles` pass under a filter — the tile-target halves
/// (`Solid`/`NonSolid`/`Wall`, into the layer view) or the direct-screen
/// blocks (`ScreenExtras`/`Screen`, into the frame). The entity args ride
/// along; the filter gates which passes actually draw.
fn draw_tile_pass(
    renderer: &mut SpriteRenderer,
    frame: &mut LayerFrame<'_>,
    filter: TileFilter,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
) -> TileDrawStats {
    draw_tiles(
        renderer,
        frame.world,
        frame.lookups,
        frame.atlas,
        camera,
        zoom,
        screen,
        frame.params,
        frame.ess_scale,
        frame.light,
        frame.scratch,
        frame.style,
        frame.entity_lights,
        frame.anim_time,
        frame.liquid_frames,
        frame.waterfall,
        frame.player,
        frame.player_assets,
        frame.held,
        frame.armor,
        frame.npcs,
        frame.npc_assets,
        frame.items,
        frame.remote,
        frame.edit_target,
        frame.liquid_alpha,
        frame.metrics,
        frame.bg_style,
        frame.sparkle_seed,
        frame.wind,
        frame.grass_wind_counter,
        frame.tree_wind_counter,
        frame.sunflower_wind_counter,
        frame.gore,
        frame.main_rand,
        frame.emit_effects,
        frame.allow_misc_dust,
        frame.vine_wind_counter,
        frame.wiring,
        frame.party_is_up,
        frame.show_invisible_blocks,
        frame.rain_cloud_alpha,
        frame.tile_anim,
        frame.critter_cage,
        frame.chests,
        filter,
        frame.cage_anim,
        frame.liquid_rand,
        frame.dust,
        frame.spawn_ctx,
        frame.martian_light,
        frame.orb_main_rand,
        frame.orb_ctx,
        frame.game_paused,
        frame.latest_filter_strength,
        // `draw_3204`: split filters never reach the drama seam, but the
        // parameter rides the shared `draw_tiles` bind.
        Some(frame.scene_state),
    )
}

/// One direct-screen block: clear the world range, run the filtered pass
/// at the FRAME camera/zoom, render it onto `dst` over the composites.
fn draw_direct_screen(
    gpu: &tr_render::Gpu,
    renderer: &mut SpriteRenderer,
    frame: &mut LayerFrame<'_>,
    filter: TileFilter,
    dst: &wgpu::TextureView,
    now_secs: f32,
    stats: &mut TileDrawStats,
) {
    renderer.begin_world_batch();
    let s = draw_tile_pass(renderer, frame, filter, frame.camera, frame.zoom, frame.screen);
    accumulate(stats, &s);
    renderer.render_world_only(
        gpu, dst, frame.camera.to_array(), frame.zoom, now_secs, None,
    );
}

/// The visible tile rect for a layer camera — `draw_tiles`'s own view-rect
/// math, reused for the wall/liquid callbacks that walk the cells directly.
fn view_rect(world: &World, camera: Vec2, screen: Vec2) -> (i32, i32, i32, i32) {
    let half = screen * 0.5;
    let min = camera - half;
    let max = camera + half;
    let x0 = ((min.x / TILE_PX).floor() as i32 - 1).clamp(0, world.width - 1);
    let x1 = ((max.x / TILE_PX).ceil() as i32 + 1).clamp(0, world.width - 1);
    let y0 = ((min.y / TILE_PX).floor() as i32 - 1).clamp(0, world.height - 1);
    let y1 = ((max.y / TILE_PX).ceil() as i32 + 1).clamp(0, world.height - 1);
    (x0, y0, x1, y1)
}

/// Fold one callback's [`TileDrawStats`] into the frame accumulator.
fn accumulate(dst: &mut TileDrawStats, src: &TileDrawStats) {
    dst.visible += src.visible;
    dst.walls += src.walls;
    dst.walls_culled += src.walls_culled;
    dst.dark_cells += src.dark_cells;
    dst.dark_rects += src.dark_rects;
    dst.chunks_skipped += src.chunks_skipped;
    dst.quads += src.quads;
    dst.foliage += src.foliage;
    dst.liquids += src.liquids;
    dst.waterfalls += src.waterfalls;
    dst.items += src.items;
    dst.instances += src.instances;
}
