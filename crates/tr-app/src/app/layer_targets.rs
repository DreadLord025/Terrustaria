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
//!   `RenderBackground`, `Main.cs:58938-58957`, `:58959-58978`,
//!   `:58980-58995`, `:56683-56698`, `:59683-59694`, `:56700-56718`)
//!   driven through [`tr_render::render_to_targets`];
//! - the skyTarget bind + clear gate (`Main.cs:63726-63732`);
//! - the layer composites (`Main.cs:63901`/`:63918-63919`/`:65051`/`:65085`/
//!   `:65165`; the water composite `:64013` runs after the entity passes).
//!
//! The executor ([`tr_render::render_to_targets`]) owns the layer update
//! ORDER (frozen: the phase arms then tile→tile2→backWater→background→wall→
//! water). This module supplies the callbacks + the composite sequence.
//! Free functions (not `App` methods): the draw region destructures the App
//! fields, so the callbacks receive exactly the borrows they read.

use glam::Vec2;
use tr_core::lighting::{LightMap, LightParams, LightStyle};
use tr_core::World;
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
    /// `Main.essScale` / `Main.essDir` (the world-drop `ItemSlot.GetItemLight`
    /// pulse arms, G1-5), borrowed live so the split `Screen` entity tail
    /// steps the drift at the `Main.cs:63969-63982` seam (A07-0172): the
    /// tile/NPC callbacks read the previous frame's value, `DrawItems` the
    /// stepped one.
    pub ess_scale: &'a mut f32,
    pub ess_dir: &'a mut i32,
    pub style: &'a LightStyle,
    pub entity_lights: &'a crate::entity_lights::EntityLights,
    pub anim_time: f32,
    pub waterfall: &'a mut tr_core::waterfall::WaterfallManager,
    pub liquid_alpha: &'a [f32; 15],
    pub sparkle_seed: u64,
    pub wind: &'a tr_core::wind::Wind,
    pub grass_wind_counter: f64,
    pub tree_wind_counter: f64,
    pub sunflower_wind_counter: f64,
    pub vine_wind_counter: f64,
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
    /// `Animation._temporaryAnimations` (`App.temporary_animations`): the live
    /// registry the 349/441/468/593/594 cases probe via `GetTemporaryFrame`.
    pub temporary_animations: &'a crate::drawdata_cases_b::TemporaryAnimations,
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
    /// The orb-family's `Dust.NewDust` cull inputs (same `spawn_ctx`).
    pub orb_ctx: &'a tr_core::particles::SpawnCtx,
    /// `Main.gamePaused` (`Main.cs:38427`).
    pub game_paused: bool,
    /// `TileDrawing._rand` (`TileDrawing.cs:104/:191`): the App's persistent
    /// `UnifiedRandom` stand-in, shared by the foliage leaf/light gates and
    /// the drip gate (c20045-c20057).
    pub tile_draw_rand: &'a mut tr_core::UnifiedRandom,
    /// `Filters.Scene["Noir"].Opacity` (`Filter.Opacity`, `TileDrawing.cs:1297`):
    /// the 725 monolith overlay gate (c20814).
    pub noir_opacity: f32,
    /// `Main.netMode` (0 SP / 1 client / 2 host) — the 209 glow portal
    /// colour's `PortalHelper.GetPortalColor` fork (`PortalHelper.cs:383`).
    pub net_mode: u8,
    /// `Main.myPlayer` — the local player slot for the 209 MP hue.
    pub my_player: i32,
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
    /// `Main.LocalPlayer.Center.X` (the UNFILTERED local player, `None` only
    /// when absent): `TileDrawing.cs:5194` (case 579) reads it even while the
    /// entity player is dead (`player` above is filtered `!dead`, c5263).
    pub local_player_center_x: Option<f32>,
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
    /// is the live `Main.ShouldShowInvisibleBlocksAndWalls()` predicate shared
    /// by the tile, wall and background passes (`Main.cs:56664-56666`).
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

/// `LightingEngine.ProcessArea`'s published `Main.renderCount` step
/// (`LightingEngine.cs:82-115`, `:244`): `Rebuild` resets `_state` to
/// `EngineState.MinimapUpdate` (publish 3), then ExportMetrics(0) → Scan(1) →
/// Blur(2) → MinimapUpdate(3), so the initial 99 resumes at 3.
///
/// A07-0177 / `LegacyLighting.cs:327-367`, `:847`: the White/Retro/Trippy
/// legacy engine (`Lighting.cs:45-56`) instead does `renderCount++` and
/// `PreRenderPhase` resets it to 0 once it exceeds `RenderPhases` (4),
/// publishing 1, 2, 3, 4, 0.
fn advance_layer_render_count(count: i32, mode: tr_core::lighting::LightMode) -> i32 {
    if mode == tr_core::lighting::LightMode::Color {
        match count {
            3 => 0,
            0 => 1,
            1 => 2,
            _ => 3,
        }
    } else {
        match count {
            0 => 1,
            1 => 2,
            2 => 3,
            3 => 4,
            _ => 0,
        }
    }
}

/// A05-C0196 — Blur/Present inference for the layer path from the
/// `LightingEngine.ProcessArea` state cycle (`LightingEngine.cs:82-115`):
/// each `Lighting.LightTiles` call advances `LightMap::engine_state` once
/// (`light_tiles_step`), and the call that EXECUTES state 3 (Blur) is the one
/// that recomputes/presents the map (`:103-107`, `:131-142`). `prev` is the
/// state left after the previous frame's calls, `after` the state after this
/// frame's calls, so `steps = (after - prev) mod 4` recovers how many states
/// ran: 0 means a full multiple of 4 (all four states ran, Blur included).
fn layer_light_present_after(prev: Option<u8>, after: u8, render_now: bool) -> bool {
    let after = after & 3;
    let Some(prev) = prev else {
        // Cold latch (first layer frame): a renderNow frame runs 2 extra +
        // the regular LightTiles calls; state 0 after them means state 3 ran.
        return render_now || after == 0;
    };
    let start = prev & 3;
    let steps = (after + 4 - start) % 4;
    steps == 0 || (3 + 4 - start) % 4 < steps
}

/// [`layer_light_present_after`] with the cross-frame `engine_state` latch.
/// The layer path runs once per world frame after `draw.rs`'s
/// `light_tiles_step` calls, so the stored final state is the next frame's
/// starting state. Legacy modes never take the modern compute.
fn take_layer_light_present(engine_state: u8, render_now: bool, modern: bool) -> bool {
    use std::sync::atomic::{AtomicU8, Ordering};
    static LAST_ENGINE_STATE: AtomicU8 = AtomicU8::new(u8::MAX);
    let prev = LAST_ENGINE_STATE.swap(engine_state & 3, Ordering::Relaxed);
    if !modern {
        return false;
    }
    layer_light_present_after((prev != u8::MAX).then_some(prev), engine_state, render_now)
}

/// The layer path's ONE modern light compute for a Blur/Present frame:
/// `Main.cs:63850` runs `Lighting.LightTiles(GetAreaToLight())` in WORLD
/// camera/zoom space, and `RenderTiles`/`RenderTiles2`/`RenderWallsAndBlacks`
/// (`Main.cs:58938-58978`, `:59683-59694`) only read the active map. Mirrors
/// `draw_tiles`'s pre-compute block (`render/tiles.rs:2183-2226`); the layer
/// callbacks render in layer space (zoom 1, padded target), so the compute
/// must stay here in the frame camera rect, not in a callback.
fn compute_layer_light(frame: &mut LayerFrame<'_>, stats: &mut TileDrawStats) {
    let t = std::time::Instant::now();
    let (x0, y0, x1, y1) = crate::render::tiles::light_area_rect(
        frame.camera,
        frame.zoom,
        frame.screen,
        frame.world.width,
        frame.world.height,
    );
    frame.scratch.all_lights.clear();
    frame.scratch.all_lights.extend_from_slice(&frame.scratch.waterfall_lights);
    frame.scratch.all_lights.extend_from_slice(frame.entity_lights.visible());
    frame.scratch.all_lights.extend_from_slice(&frame.scratch.tree_lights);
    let lights_key = frame.waterfall.lights_key()
        ^ frame.entity_lights.key().rotate_left(17)
        ^ crate::entity_lights::lights_key(&frame.scratch.tree_lights).rotate_left(31);
    frame.light.compute_into_with_lights(
        frame.world,
        x0,
        y0,
        x1,
        y1,
        frame.params,
        &frame.scratch.all_lights,
        lights_key,
    );
    stats.light_ms += t.elapsed().as_secs_f32() * 1000.0;
}

/// The layer-target projection size (`WorldSceneLayerTarget.cs:49-57`): the
/// PADDED render-target size, not the logical `Main.screenWidth/Height`
/// (target minus `2 * offScreenRange`). C# draws the layer content 1:1 into
/// the padded target via `drawOffSet = offScreenRange` (`TileDrawing.cs:6676`),
/// so the world maps to `world - position` = `world - screenPosition + osr`.
fn layer_projection_size(layer_size: (u32, u32)) -> [f32; 2] {
    [layer_size.0 as f32, layer_size.1 as f32]
}

/// a13-090/a13-091/a13-093 (`Main.cs:64989-65019`): the `DoDraw` composite /
/// direct-screen sequence, driven once per `render_layer_targets` frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LayerPass {
    BackWater,
    Background,
    MoonMoon,
    Wall,
    WofBackGore,
    BehindNonSolid,
    Tile2,
    Extras,
    Tile,
    WorldOverlay,
    /// A07-0040 — `DrawProjectiles()` (`Main.cs:63956`), between the over-tile
    /// world passes and the entity tail (`:63961`-`:63983`).
    Projectiles,
    EntityTail,
    ParkWires,
}

/// Drive the layer composite/direct-screen sequence in the C#
/// `DoDraw_WallsTilesNPCs` order (`Main.cs:64989-65019`: MoonMoon, Wall,
/// WoF+BackGore, behind-non-solid NPCs, Tile2, extras, Tile, entity tail;
/// `:63901`/`:63918` put the background halves under the world). The witness
/// test drives this same function with a sink, so the order it asserts is
/// the order `render_layer_targets` executes.
fn drive_layer_passes(mut f: impl FnMut(LayerPass)) {
    for pass in [
        LayerPass::BackWater,
        LayerPass::Background,
        LayerPass::MoonMoon,
        LayerPass::Wall,
        LayerPass::WofBackGore,
        LayerPass::BehindNonSolid,
        LayerPass::Tile2,
        LayerPass::Extras,
        LayerPass::Tile,
        LayerPass::WorldOverlay,
        LayerPass::Projectiles,
        LayerPass::EntityTail,
        LayerPass::ParkWires,
    ] {
        f(pass);
    }
}

/// `Main.RenderToTargets` (`Main.cs:58886-58936`) EXECUTED with the App's
/// per-layer callbacks, then the `DoDraw` composites through the tile layer
/// with the direct-screen blocks interleaved at their C# sites
/// (`DoDraw_WallsTilesNPCs`, `Main.cs:64983-65026`): backWater (`:63901`) →
/// background (`:63918-63919`) → the Moon Moon cache (`:64989`, a13-090) → wall
/// (`:64990`) → `DrawWoF`/`DrawBackGore` (`:64992-64993`, a13-091) → the
/// behind-non-solid NPCs (`:64997`) → tile2 (`:64998`) → the extras block
/// (`DoDraw_Waterfalls` `:64999` + the behind-tiles NPCs `:65011` +
/// `PostDrawTiles`' foliage/vines) → tile (`:65013`) → the entity tail
/// (`:65019`). The wire overlay (`DrawWires`, `:64016`) is deferred past
/// the water composite (`:64013`) — [`composite_water`]. The water
/// composite (`:64013`) itself runs LATER — [`composite_water`] — after the
/// caller's rain/gore/projectile passes, like the C#.
///
/// `render_count` is `Main.renderCount`'s port (the lighting phase index,
/// `LightingEngine.cs:82-115`); it advances one step per call
/// (`IncrementState`, `:110-115`), resuming from `MinimapUpdate` (`:244`).
/// `render_now` is the pre-clear `Main.renderNow` flag of this frame: a
/// `renderNow` frame pins `renderCount = 99` and forces the
/// `renderNow || renderCount == 1` Water arm (`Main.cs:63546-63556`,
/// `:58892-58894`, A07-0178).
/// Returns the accumulated tile stats.
pub(crate) fn render_layer_targets(
    gpu: &tr_render::Gpu,
    renderer: &mut SpriteRenderer,
    family: &mut RenderTargetFamily,
    frame: &mut LayerFrame<'_>,
    compositor: &mut tr_render::TargetCompositor,
    render_count: &mut i32,
    render_now: bool,
    // A07-0040: the length of the `fx`-range prefix that holds
    // `DrawProjectiles` (`Main.cs:63956`) — the passes re-tagged into `fx`
    // before rain/gore/dust — so the projectile pass renders under the
    // entity tail (`:63961`-`:63983`).
    projectile_fx_len: usize,
    dst: &wgpu::TextureView,
    now_secs: f32,
) -> TileDrawStats {
    let mut stats = TileDrawStats::default();
    // `Main.DoDraw` ticks `magmaBGFrameCounter` once per in-world rendered
    // frame (`Main.cs:63923-63931`, past the gameMenu/fullscreen-map returns,
    // A07-0139), independent of how often the Background layer callback
    // re-renders (`render_count == 2`, once per 4 frames). The tick is in the
    // world draw path (`frame/draw.rs`, before `draw_sky`), once per frame for
    // the fused and the layer path alike.
    // `TileDrawing._rand` (`TileDrawing.cs:104,191`, a07-0008): ONE
    // persistent `UnifiedRandom` — `frame.tile_draw_rand` — across every
    // `Draw`/`PostDrawTiles` call, the halves, the direct-screen blocks and
    // frames. No per-frame stream is seeded or parked here; the solid half's
    // cell rolls advance the same stream the extras foliage reads.
    // `Main.Camera.Center` / `Camera.ScaledSize` (`Camera.cs:12-14`): the
    // port's camera is the view centre; `ScaledSize = UnscaledSize -
    // GameViewMatrix.Translation * 2`, with the rounded world-zoom
    // `Translation` (`SpriteViewMatrix.cs:149-151`; `frame.zoom` is the
    // already-snapped `world_zoom`).
    let camera_center = [frame.camera.x, frame.camera.y];
    let camera_scaled_size = scaled_view_size(frame.screen, frame.zoom);
    // Park the frame's world range while the layer callbacks render their
    // own batches into the same slot (the C# keeps one spriteBatch per
    // callback, `Main.cs:58938-58995`).
    let parked_world = renderer.take_world();
    // A07-0178 / `Main.cs:63546-63556`, `:58892-58894`: a `renderNow` frame
    // pins `Main.renderCount = 99` before `RenderToTargets`; the executor's
    // `renderNow || ...` arms then take the Water arm regardless of the stale
    // phase index.
    let count = if render_now { 99 } else { *render_count };
    // A05-C0196: the modern light map is recomputed ONCE per Blur/Present
    // frame in world camera/zoom space (`LightingEngine.cs:99-107`,
    // `Main.cs:63850`), never per layer callback; the callbacks below all
    // read the active map (`compute_light = false` in `draw_tile_pass`).
    if take_layer_light_present(
        frame.light.engine_state,
        render_now,
        frame.style.mode == tr_core::lighting::LightMode::Color,
    ) {
        compute_layer_light(frame, &mut stats);
    }
    // The padded layer-target size (`Main.InitTargets`, `Main.cs:59794-
    // 59808`): every `WorldSceneLayerTarget` is `screen + 2*offScreenRange`.
    // C# shrinks `Main.screenWidth/Height` to the logical size but draws the
    // layer content 1:1 into the padded target via `drawOffSet`
    // (`TileDrawing.cs:6676`); the shader projection therefore spans the
    // full padded texture.
    let layer_size = layer_projection_size(family.layout.layer_size);
    tr_render::render_to_targets(
        family,
        &gpu.device,
        &gpu.queue,
        true,
        render_now,
        count,
        camera_center,
        camera_scaled_size,
        |layer, view, cam| {
            render_one_layer(gpu, renderer, frame, layer, view, cam, layer_size, &mut stats);
        },
    );
    // `LightingEngine.ProcessArea` + `IncrementState` (`LightingEngine.cs:82-
    // 115`): `Rebuild` resets `_state` to `EngineState.MinimapUpdate` (`:244`),
    // so the first published `Main.renderCount` is 3, then ExportMetrics(0) →
    // Scan(1) → Blur(2) → MinimapUpdate(3): the initial 99 resumes at 3.
    *render_count = advance_layer_render_count(count, frame.style.mode);
    // A07-0178 / `Main.cs:63548-63556`: on a `renderNow` frame the phase
    // index stays pinned at 99 (no per-frame advance into the next group).
    if render_now {
        *render_count = 99;
    }
    // The composites + the interleaved direct-screen blocks. The parked
    // world range stays parked until after the tile composite (the
    // direct-screen blocks render their own batches into the slot).
    // a07-0005: the composites draw at `target.Position - Main.screenPosition`
    // (`Main.cs:65051`), i.e. the UNSCALED top-left (`Camera.cs:8`), not
    // `Camera.ScaledPosition` (the batch `GameViewMatrix` already translates
    // by `T`).
    let screen_position = unscaled_screen_position(frame.camera, frame.screen, frame.zoom);
    // `Main.cs:63901` / `:63918-63919` — the background halves under the
    // world; a13-090 — MoonMoon (`Main.cs:64989`) before `DoDraw_WallsAndBlacks`
    // (`:64990`) and `DoDraw_Tiles_NonSolid` (`:64998`); a13-091 — WoF/BackGore
    // (`:64992-64993`) between the walls and the behind-non-solid NPC snapshot
    // (`:64997`); the extras block (`:64999`/`:65011`) between tile2 and tile;
    // the entity tail (`:65019`); a13-093 — the parked world range split into
    // the over-tile passes and the wire overlay deferred to `composite_water`
    // (`:64013` -> `:64016`).
    let mut parked_world = Some(parked_world);
    let mut parked_wires = None;
    drive_layer_passes(|pass| match pass {
        // `Main.cs:63901` / `:63918-63919` — the background halves under the world.
        LayerPass::BackWater => composite_one(gpu, renderer, family, compositor, SceneLayer::BackWater, frame, screen_position, camera_center, dst, now_secs),
        LayerPass::Background => composite_one(gpu, renderer, family, compositor, SceneLayer::Background, frame, screen_position, camera_center, dst, now_secs),
        // a13-090 — `DrawCachedNPCs(DrawCacheNPCsMoonMoon, behindTiles: true)`
        // (`Main.cs:64989`) before `DoDraw_WallsAndBlacks` (`:64990`).
        LayerPass::MoonMoon => draw_direct_moon_moon(gpu, renderer, frame, dst, now_secs, &mut stats),
        // `DoDraw_WallsAndBlacks` (`Main.cs:64990`).
        LayerPass::Wall => composite_one(gpu, renderer, family, compositor, SceneLayer::Wall, frame, screen_position, camera_center, dst, now_secs),
        // a13-091 — `DrawWoF()` (`Main.cs:64992`) then `DrawBackGore()`
        // (`:64993`), before the behind-non-solid NPC snapshot (`:64997`).
        LayerPass::WofBackGore => draw_direct_wof_back_gore(gpu, renderer, frame, dst, now_secs, &mut stats),
        // a13-layer-01-2 — `DrawCachedNPCs(DrawCacheNPCsBehindNonSolidTiles,
        // behindTiles: true)` (`Main.cs:64997`) before `Tile2` (`:64998`).
        LayerPass::BehindNonSolid => draw_direct_screen(
            gpu,
            renderer,
            frame,
            TileFilter::ScreenBehindNonSolid,
            dst,
            now_secs,
            &mut stats,
        ),
        // `DoDraw_Tiles_NonSolid` (`Main.cs:64998`).
        LayerPass::Tile2 => composite_one(gpu, renderer, family, compositor, SceneLayer::Tile2, frame, screen_position, camera_center, dst, now_secs),
        // The extras block (`Main.cs:65092` -> `:64999` -> `:65011`):
        // `PostDrawTiles(false)`'s foliage/vines, `DoDraw_Waterfalls`,
        // `DoDraw_DrawNPCsBehindTiles`.
        LayerPass::Extras => draw_direct_screen(gpu, renderer, frame, TileFilter::ScreenExtras, dst, now_secs, &mut stats),
        // `DoDraw_Tiles_Solid` (`Main.cs:65013`).
        LayerPass::Tile => composite_one(gpu, renderer, family, compositor, SceneLayer::Tile, frame, screen_position, camera_center, dst, now_secs),
        // a13-093 — over-tile world passes, then split out the wire overlay
        // (`Main.DrawWires`, `Main.cs:64016`) deferred to `composite_water`.
        // C0195/C0693/C0694: the split runs IN PLACE on the parked range
        // (only the wire subset is moved out) instead of re-partitioning the
        // whole world into two fresh Vecs every frame.
        LayerPass::WorldOverlay => {
            if let Some(mut world) = parked_world.take() {
                let wires = split_wire_overlay(&mut world, renderer, frame.atlas);
                renderer.restore_world(world);
                renderer.render_world_only(
                    gpu, dst, frame.camera.to_array(), frame.zoom, now_secs, None,
                );
                parked_wires = Some(wires);
            }
        }
        // A07-0040 / `Main.cs:63956-63983`: `DrawProjectiles()` runs BEFORE
        // `DrawPlayers_AfterProjectiles` (`:63961`), the cached over-player
        // NPCs (`:63968`) and `DrawItems` (`:63983`). The projectiles are the
        // `fx`-range prefix `frame/draw.rs` re-tags right after the projectile
        // loop; render just that prefix over the over-tile world passes and
        // under the entity tail, leaving the rest of `fx` (rain/gore/dust/...)
        // for the caller's post-tail `render_fx_only`.
        LayerPass::Projectiles => {
            if projectile_fx_len > 0 && projectile_fx_len <= renderer.fx.len() {
                // C0195: copy only the projectile prefix out of the fx range
                // and keep the remaining passes in the original allocation;
                // the old `split_off` re-copied the whole tail every frame.
                let mut rest = std::mem::take(&mut renderer.fx);
                let prefix: Vec<tr_render::SpriteInstance> =
                    rest.drain(..projectile_fx_len).collect();
                renderer.fx = prefix;
                renderer.render_fx_only(
                    gpu, dst, frame.camera.to_array(), frame.zoom, now_secs,
                );
                // Drop the rendered projectile prefix so the caller's trailing
                // `render_fx_only` draws only the remaining fx passes (rain,
                // gore, dust, wire kite, screen-fx).
                renderer.fx = rest;
            }
        }
        // The entity tail (`:65019` NPCs over tiles, `:62256` players,
        // `:62278` items, edit cursor).
        LayerPass::EntityTail => draw_direct_screen(gpu, renderer, frame, TileFilter::Screen, dst, now_secs, &mut stats),
        // Park the deferred wire overlay for `composite_water`.
        LayerPass::ParkWires => {
            if let Some(wires) = parked_wires.take() {
                renderer.restore_world(wires);
            }
        }
    });
    stats
}

/// `Main.cs:64013` — the waterTarget composite, after the entity passes
/// (the caller runs it once the rain/gore/projectile ranges are drawn).
///
/// a13-093: `Main.cs:64013-64017` draws the waterTarget and then
/// `DrawWires()`. `render_layer_targets` parked the wire-overlay sprites in
/// the world range; they render here, OVER the water/lava composite.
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
    // a07-0005: `Main.cs:64013` — `target.Position - Main.screenPosition`
    // (unscaled), same as the `render_layer_targets` composites.
    let screen_position = unscaled_screen_position(frame.camera, frame.screen, frame.zoom);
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
    // `Main.cs:64014-64017`: `DrawWires()` after the water composite. The
    // deferred wire sprites are the only occupants of the world range here
    // (`render_layer_targets` parked them after the entity tail; the
    // caller's `render_fx_only` parks and restores that range untouched).
    if !renderer.world.is_empty() {
        renderer.render_world_only(
            gpu, dst, frame.camera.to_array(), frame.zoom, now_secs, None,
        );
        renderer.begin_world_batch();
    }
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

/// The skyTarget bind + clear gate (`Main.cs:63726-63732`) and the sky
/// capture: when [`tr_render::sky_target_active`] holds, the sky range
/// renders into the skyTarget (cleared transparent first, `:63730-63731`)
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
        // `SetRenderTarget(skyTarget)` + `Clear(Transparent)` (`Main.cs:63730-63731`).
        // C0194: the transparent clear is the load op of the back-range
        // render pass itself (`draw_ranges` runs the pass whenever
        // `clear == Some`, even with zero back sprites), so it no longer
        // costs its own CommandEncoder + queue.submit.
        renderer.render_back(
            gpu,
            family.sky.view(),
            frame.camera.to_array(),
            frame.sky_zoom,
            now_secs,
            Some(wgpu::Color::TRANSPARENT),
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
    layer_size: [f32; 2],
    stats: &mut TileDrawStats,
) {
    // The layer framebuffer size override (`WorldSceneLayerTarget.cs:49-50`):
    // the shader projection must span the PADDED layer texture (1664x1104 for
    // 1280x720), not the logical `Main.screenWidth/Height` (target - 2*osr).
    // With `layer_cam = screen_position + cam.screen_size/2` (= target
    // position + layer_size/2), a world point maps to `world - position` =
    // `world - screen_position + osr` 1:1, matching C# (`drawOffSet =
    // offScreenRange`, `TileDrawing.cs:6676`).
    renderer.set_screen_override(Some(layer_size));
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
            // `WallDrawing.DrawWalls` (`WallDrawing.cs:62,74,80-82`): the
            // `GetScreenDrawArea(!drawToScreen)` rect (first..last, exclusive),
            // padded by the 192 px offScreenRange, and the live
            // `Main.gfxQuality` (`:62`) — not the wrapper's hardcoded 1.0.
            let area = layer_draw_area(frame.world, layer_cam, cam.zoom, layer_screen);
            crate::render::tiles::draw_wall_layer_with_sight(
                renderer, frame.world, frame.lookups, frame.atlas, frame.light,
                frame.style, frame.anim_time, frame.params.time_for_visuals,
                frame.scratch.gfx_quality,
                area.first_tile_x, area.first_tile_y,
                area.last_tile_x, area.last_tile_y,
                frame.show_invisible_blocks, frame.params.disco, stats,
                // A07-0042 / `Main.cs:59569`, `DrawBlackHelper.cs:32`:
                // `Main.shimmerAlpha == 1f` skips the wall black strips.
                frame.scene_state.shimmer_alpha == 1.0,
                frame.scratch.wall_anim_ticks,
                // A07-0259 / `DebugOptions.ShowUnbreakableWall`: default false.
                false,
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
            // `Main.DrawWaters` (`Main.cs:59102-59104`): `PrepareDraw`'s
            // `drawArea` is the `GetScreenDrawArea(!drawToScreen)` rect
            // (`firstTileX..lastTileX-1`, `firstTileY..lastTileY-1`, inclusive).
            let area = layer_draw_area(frame.world, layer_cam, cam.zoom, layer_screen);
            let draws = tr_core::liquid_draw::build(
                frame.world,
                area.first_tile_x,
                area.first_tile_y,
                area.last_tile_x - 1,
                area.last_tile_y - 1,
            );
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
                frame.params.time_for_visuals, &*frame.waterfall, Some(&area),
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
            // `Main.hellBlackBoxBottom` (`Main.cs:2661`) persists across
            // `RenderBackground` calls: the black box consumes the value the
            // previous call's magma pass wrote (`:54308` read, `:54309` /
            // `:54525` write). The layer path keeps the C#-equivalent carried
            // seat in a module static (same seat as `bg.rs`'s magma counter).
            static HELL_BLACK_BOX_BOTTOM: std::sync::atomic::AtomicU32 =
                std::sync::atomic::AtomicU32::new(0);
            let mut hell_bottom = f32::from_bits(
                HELL_BLACK_BOX_BOTTOM.load(std::sync::atomic::Ordering::Relaxed),
            );
            // W4-g72 closeout delta 64d §2: the 10→14-arg append.
            // A07-0043 / `Main.cs:56664-56666`: `WallLightAt` reads the live
            // `ShouldShowInvisibleBlocksAndWalls()` predicate, i.e. the frame's
            // combined `show_invisible_blocks` (env pin || echo monolith ||
            // Spectre Goggles), not the raw env pin.
            // A07-0042 / `Main.cs:54260-54265`: thread the live `Main.shimmerAlpha`
            // (1.0 skips the background pass, >0 kills the cross-fade).
            crate::render::bg::draw_background(
                renderer, layer_cam, 1.0, layer_screen, frame.world,
                frame.sky, frame.light, frame.not_retro, frame.cave_parallax, frame.anim_time,
                &mut hell_bottom,
                frame.show_invisible_blocks, frame.metrics, frame.ug_back,
                frame.scene_state.shimmer_alpha,
                frame.background_enabled,
                frame.global_brightness,
                // `!drawToScreen` under the layer family: `InitTargets`' 192 clamp
                // (`Main.cs:59802-59806`) from the live backbuffer size.
                crate::render::bg::live_offscreen_range(frame.screen, false),
                // A07-0051: the layer family stands down under `drawToScreen`
                // (A07-0037), so the background capture is always `!drawToScreen`.
                false,
            );
            HELL_BLACK_BOX_BOTTOM.store(
                hell_bottom.to_bits(),
                std::sync::atomic::Ordering::Relaxed,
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
    // A07-0172: borrow the live `Main.essScale`/`essDir` pair — the split
    // `Screen` entity tail steps the drift inside `draw_tiles` between the
    // players/NPCs and `DrawItems` (`Main.cs:63969-63982`); every other
    // filter only reads it (pre-drift, as in C#).
    draw_tiles(
        renderer,
        frame.world,
        frame.lookups,
        frame.atlas,
        camera,
        zoom,
        screen,
        // A05-C0196: the light map was already recomputed once for this
        // Blur/Present frame in `render_layer_targets` (world camera/zoom);
        // `RenderTiles`/`RenderTiles2`/`RenderWallsAndBlacks` never call
        // `Lighting.LightTiles` themselves (`Main.cs:58938-58978`).
        false,
        frame.params,
        &mut *frame.ess_scale,
        &mut *frame.ess_dir,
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
        frame.orb_ctx,
        frame.game_paused,
        frame.latest_filter_strength,
        // `draw_3204`: split filters never reach the drama seam, but the
        // parameter rides the shared `draw_tiles` bind.
        Some(frame.scene_state),
        // `Main.DrawTiles` default args: no `waterStyleOverride` (-1), the
        // player's own `lavaOpacity`, the live `offScreenRange = 192`.
        None,
        None,
        192,
        frame.temporary_animations,
        // The live path's perspective player is `frame.player`.
        None,
        frame.tile_draw_rand,
        frame.noir_opacity,
        frame.net_mode,
        frame.my_player,
        frame.local_player_center_x,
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

/// `Graphics/Camera.cs:14` — `Camera.ScaledSize`:
/// `UnscaledSize - GameViewMatrix.Translation * 2`, where
/// `SpriteViewMatrix.Translation = Utils.Round(V/2 - V/(2*zoom))`
/// (`SpriteViewMatrix.cs:149-151`, banker's rounding). `zoom` is the frame's
/// already-snapped `world_zoom` (`app/frame/draw.rs:1394`).
fn scaled_view_size(screen: Vec2, zoom: f32) -> [f32; 2] {
    let half = screen * 0.5;
    let translation = Vec2::new(
        (half.x - half.x / zoom).round_ties_even(),
        (half.y - half.y / zoom).round_ties_even(),
    );
    let scaled = screen - translation * 2.0;
    [scaled.x, scaled.y]
}

/// A07-0005 — `Main.screenPosition` = `Camera.UnscaledPosition`
/// (`Graphics/Camera.cs:8`) recovered from the frame's world view centre:
/// `frame.camera` is `draw_cam` = `Main.screenPosition +
/// GameViewMatrix.Translation + screen/(2*world_zoom)` (`draw.rs:779-787`,
/// `SpriteViewMatrix.cs:149-151`; `Main.cs:64357-64358` truncates the
/// unscaled top-left). The layer composites subtract `Main.screenPosition`
/// (`Main.cs:63901`/`:63919`/`:64013`/`:65051`/`:65085`/`:65165`), NOT
/// `Camera.ScaledPosition` (= `screenPosition + Translation`): the
/// composite's own `GameViewMatrix` already adds the zoom translation `T`,
/// so subtracting the scaled position double-applies `T`.
fn unscaled_screen_position(camera: Vec2, screen: Vec2, zoom: f32) -> [f32; 2] {
    let half = screen * 0.5;
    let translation = Vec2::new(
        (half.x - half.x / zoom).round_ties_even(),
        (half.y - half.y / zoom).round_ties_even(),
    );
    let p = camera - translation - half / zoom;
    [p.x, p.y]
}

/// `TileDrawing.GetScreenDrawArea(!Main.drawToScreen, ...)`
/// (`TileDrawing.cs:6672-6696`) for the Wall/Water callbacks. The layer
/// override resets the zoom to 1 and shrinks the screen to the target minus
/// `offScreenRange` (`WorldSceneLayerTarget.cs:49-52`), so
/// `Camera.ScaledPosition` is the layer top-left and `useOffscreenRange` is
/// true (192 px pad, +2/+5 far-edge pads, 4..max-4 world-edge clamps) —
/// the same call `draw_tiles` makes (`tiles.rs:933-948`).
fn layer_draw_area(
    world: &World,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
) -> crate::render::tile_pass::ScreenDrawArea {
    crate::render::tile_pass::get_screen_draw_area(
        true,
        crate::render::tile_pass::screen_draw_origin(
            [camera.x, camera.y],
            zoom,
            [screen.x, screen.y],
        ),
        [screen.x / zoom, screen.y / zoom],
        192,
        world.width as i32,
        world.height as i32,
        false,
        false,
    )
}

/// Fold one callback's [`TileDrawStats`] into the frame accumulator.
fn accumulate(dst: &mut TileDrawStats, src: &TileDrawStats) {
    dst.visible += src.visible;
    dst.walls += src.walls;
    dst.walls_culled += src.walls_culled;
    dst.dark_cells += src.dark_cells;
    dst.dark_rects += src.dark_rects;
    dst.chunks_skipped += src.chunks_skipped;
    dst.lit_tiles += src.lit_tiles;
    dst.quads += src.quads;
    dst.foliage += src.foliage;
    dst.liquids += src.liquids;
    dst.waterfalls += src.waterfalls;
    dst.items += src.items;
    dst.light_ms += src.light_ms;
    dst.draw_ms += src.draw_ms;
    dst.instances += src.instances;
    dst.world_reused |= src.world_reused;
}

/// a13-090 — `DrawCachedNPCs(this.DrawCacheNPCsMoonMoon, behindTiles: true)`
/// (`Main.cs:64989`): the Moon Lord core + hands + head draw BEFORE
/// `DoDraw_WallsAndBlacks` (`:64990`) and `DoDraw_Tiles_NonSolid` (`:64998`),
/// so walls and tiles occlude them. `render/tiles.rs` keeps the pass for the
/// fused `TileFilter::All` walk only (`ScreenExtras` no longer emits it), so
/// the layer-target path owns this direct-screen batch.
fn draw_direct_moon_moon(
    gpu: &tr_render::Gpu,
    renderer: &mut SpriteRenderer,
    frame: &mut LayerFrame<'_>,
    dst: &wgpu::TextureView,
    now_secs: f32,
    stats: &mut TileDrawStats,
) {
    renderer.begin_world_batch();
    stats.quads += crate::render::entities::draw_npcs(
        renderer,
        frame.npc_assets,
        frame.npcs,
        &*frame.light,
        frame.style,
        frame.anim_time,
        frame.camera,
        frame.zoom,
        frame.screen,
        crate::render::entities::NpcDrawPass::MoonMoon,
        // No empress/party/glow context on the layer-target pass.
        None,
        None,
        frame.latest_filter_strength,
        Some(&*frame.lookups),
        // A07-0055 — the shared `Main.rand` stream (`LayerFrame.main_rand`).
        frame.main_rand,
    );
    renderer.render_world_only(
        gpu, dst, frame.camera.to_array(), frame.zoom, now_secs, None,
    );
}

/// a13-091 — `DrawWoF()` (`Main.cs:64992`) then `DrawBackGore()`
/// (`:64993`): once per frame between `DoDraw_WallsAndBlacks` (`:64990`) and
/// the behind-non-solid NPC snapshot (`:64997`). The split `draw_tiles`
/// callbacks no longer emit either pass (their `TileFilter::All` gate lives
/// in `render/tiles.rs`), so the layer-target path owns this direct-screen
/// batch.
fn draw_direct_wof_back_gore(
    gpu: &tr_render::Gpu,
    renderer: &mut SpriteRenderer,
    frame: &mut LayerFrame<'_>,
    dst: &wgpu::TextureView,
    now_secs: f32,
    stats: &mut TileDrawStats,
) {
    renderer.begin_world_batch();
    // `Main.DrawWoF` (`Main.cs:39411-39436`): the wall's body sweep + the
    // Hungry rope leashes + the tongue chains.
    let sheets = crate::render::wof::WofSheets {
        body: frame.npc_assets.wof_body,
        chain12: frame.npc_assets.wof_chain12,
        chain4: frame.npc_assets.wof_chain4,
    };
    let wof_ctx = crate::render::wof::WofDrawCtx {
        world: frame.world,
        npcs: frame.npcs,
        player: frame.player,
        remote: frame.remote,
        frame_index: frame.scratch.wof_draw_frame_index,
    };
    let (drew, body_drew) = crate::render::wof::draw_wof(
        renderer,
        &sheets,
        &wof_ctx,
        &*frame.light,
        frame.style,
        frame.anim_time,
        frame.camera,
        frame.zoom,
        frame.screen,
    );
    stats.quads += drew;
    // R-32: `Main.cs:39465` ticks the mouth clock inside `DrawWOFBody` after
    // its `num4 > 12` early-out, so the tick rides the body's flag.
    if body_drew {
        crate::render::wof::tick_wof_frame_index(
            &mut frame.scratch.wof_draw_frame_index,
            frame.game_paused,
        );
    }
    // `Main.DrawGoreBehind` (`Main.cs:21842-21871`): the `Main.drawBackGore`
    // latch (`:65133-65139`/`:63417-63421`) gates the drip rows.
    stats.quads += crate::render::gore::draw_behind(
        &*frame.gore,
        renderer,
        &*frame.lookups,
        &*frame.light,
        frame.style,
        frame.anim_time,
    );
    renderer.render_world_only(
        gpu, dst, frame.camera.to_array(), frame.zoom, now_secs, None,
    );
}

/// a13-093 / C0693 / C0694 — the virtual-atlas uv rects of the two wire
/// sheets (`WiresNew`, `Actuator`), resolved ONCE per frame from
/// `SpriteRenderer.sheets` instead of hashing the two sheet names on every
/// world sprite.
struct WireSheetRects {
    wires_new: Option<[f32; 4]>,
    actuator: Option<[f32; 4]>,
}

impl WireSheetRects {
    fn from_sheets(sheets: &std::collections::HashMap<String, [f32; 4]>) -> Self {
        Self {
            wires_new: sheets.get("WiresNew").copied(),
            actuator: sheets.get("Actuator").copied(),
        }
    }
}

/// a13-093 / C0195 / C0693 / C0694 — split the frame's parked world range
/// into the over-tile passes that stay under the entity tail (tile cracks,
/// hit wobble, ...) and the wire overlay (`Main.DrawWires`,
/// `Main.cs:59845-59866`) that the C# paints AFTER the waterTarget composite
/// (`Main.cs:64013` then `:64016`).
///
/// `render/wires.rs` pushes every wire sprite into the world range:
/// - the wire/strip/actuator quads sample the `WiresNew` / `Actuator` sheets
///   (`r.uv("WiresNew", ...)` / `r.uv("Actuator", ...)`);
/// - the 423 sensor range boxes (`Main.cs:58666-58673`, `Utils.DrawRectangle`)
///   sample the renderer's solid-white block.
/// `SpriteInstance` stores the page-decoded uv (`decode_page_uv`), so the
/// virtual atlas rect is reconstructed from `(layer, local_uv)` with the
/// atlas page grid (`uv = (col + local) / cols`).
///
/// The partition is IN PLACE: `world.retain` keeps the over-tile sprites (in
/// order) in the parked range's original allocation and only the wire subset
/// is moved into the returned Vec; the two sheet rects are looked up once.
fn split_wire_overlay(
    world: &mut Vec<tr_render::SpriteInstance>,
    renderer: &SpriteRenderer,
    atlas: Option<&tr_render::Atlas>,
) -> Vec<tr_render::SpriteInstance> {
    let Some(atlas) = atlas else {
        // No atlas grid to decode the page-local uv against: keep the old
        // order (every sprite stays under the entity tail).
        return Vec::new();
    };
    let grid = (atlas.page_cols.max(1), atlas.page_rows.max(1));
    let white = renderer.white_uv();
    let rects = WireSheetRects::from_sheets(&renderer.sheets);
    partition_wire_overlay(world, &rects, grid, white)
}

/// The in-place partition half of [`split_wire_overlay`]: stable, no
/// allocation for `world` (only the wire subset's Vec grows).
fn partition_wire_overlay(
    world: &mut Vec<tr_render::SpriteInstance>,
    rects: &WireSheetRects,
    grid: (u32, u32),
    white: [f32; 4],
) -> Vec<tr_render::SpriteInstance> {
    let mut wires = Vec::new();
    world.retain(|inst| {
        if is_wire_world_sprite_rects(inst.layer, inst.uv0, inst.uv1, rects, grid, white) {
            wires.push(*inst);
            false
        } else {
            true
        }
    });
    wires
}

/// The wire-overlay classifier behind [`split_wire_overlay`] (cached sheet
/// rects — no HashMap lookup per sprite). Pure so the page-grid
/// reconstruction is pinned by a headless test.
fn is_wire_world_sprite_rects(
    layer: u32,
    uv0: [f32; 2],
    uv1: [f32; 2],
    rects: &WireSheetRects,
    grid: (u32, u32),
    white: [f32; 4],
) -> bool {
    let (cols, rows) = (grid.0.max(1), grid.1.max(1));
    // A font-atlas layer (`FONT_LAYER | n`) never rides the world range.
    if layer / cols >= rows {
        return false;
    }
    let cf = cols as f32;
    let rf = rows as f32;
    let col = (layer % cols) as f32;
    let row = (layer / cols) as f32;
    // `decode_page_uv` (`tr-render/src/sprite.rs`) maps the virtual uv `u`
    // to `(u * cols - col, ...)`; invert it: `u = (col + local) / cols`.
    let v0 = [(col + uv0[0]) / cf, (row + uv0[1]) / rf];
    let v1 = [(col + uv1[0]) / cf, (row + uv1[1]) / rf];
    let eps = 1e-4f32;
    let in_rect = |r: [f32; 4]| {
        v0[0] >= r[0] - eps
            && v0[1] >= r[1] - eps
            && v1[0] <= r[2] + eps
            && v1[1] <= r[3] + eps
    };
    for r in [rects.wires_new, rects.actuator].into_iter().flatten() {
        if in_rect(r) {
            return true;
        }
    }
    // The 423 sensor boxes / `Utils.DrawLine` ride the solid-white block:
    // compare the reconstructed virtual rect to `renderer.white_uv()`.
    (v0[0] - white[0]).abs() <= eps
        && (v0[1] - white[1]).abs() <= eps
        && (v1[0] - white[2]).abs() <= eps
        && (v1[1] - white[3]).abs() <= eps
}

/// The pre-cached-rects form kept for the headless classifier test.
#[cfg(test)]
fn is_wire_world_sprite(
    layer: u32,
    uv0: [f32; 2],
    uv1: [f32; 2],
    sheets: &std::collections::HashMap<String, [f32; 4]>,
    grid: (u32, u32),
    white: [f32; 4],
) -> bool {
    is_wire_world_sprite_rects(
        layer,
        uv0,
        uv1,
        &WireSheetRects::from_sheets(sheets),
        grid,
        white,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// a13-090/a13-091/a13-093 witness: the direct-screen blocks sit at
    /// their C# sites inside `DoDraw_WallsTilesNPCs` (`Main.cs:64989-65019`):
    /// MoonMoon before the Wall composite, WoF/BackGore after it and before
    /// the behind-non-solid NPCs, the wire overlay deferred into
    /// `composite_water` after the water target (`:64013` -> `:64016`).
    #[test]
    fn the_layer_blocks_interleave_at_the_csharp_sites() {
        // c2022: drive the real pass sequencer with a sink instead of
        // grepping this source text for call sites. `render_layer_targets`
        // executes `drive_layer_passes`, so this is the actual DoDraw order
        // (`Main.cs:64989-65019`).
        let mut seen = Vec::new();
        drive_layer_passes(|pass| seen.push(pass));
        assert_eq!(
            seen,
            vec![
                LayerPass::BackWater,
                LayerPass::Background,
                LayerPass::MoonMoon,
                LayerPass::Wall,
                LayerPass::WofBackGore,
                LayerPass::BehindNonSolid,
                LayerPass::Tile2,
                LayerPass::Extras,
                LayerPass::Tile,
                LayerPass::WorldOverlay,
                // A07-0040: `DrawProjectiles` (`Main.cs:63956`) between the
                // over-tile world passes and the entity tail.
                LayerPass::Projectiles,
                LayerPass::EntityTail,
                LayerPass::ParkWires,
            ],
            "layer blocks must interleave at the C# DoDraw sites"
        );
        let src = include_str!("layer_targets.rs");
        let water = &src[src.find("pub(crate) fn composite_water").unwrap()
            ..src.find("fn composite_one").unwrap()];
        let draw = water.find("draw_target_with(").unwrap();
        let wires = water
            .find("renderer.render_world_only(")
            .expect("composite_water flushes the deferred wire overlay");
        assert!(draw < wires, "DrawWires runs after the waterTarget composite");
        // c0182: the ScreenBehindNonSolid direct-screen block carries the
        // Moonlord drama state (`render/tiles.rs` emits DrawPieces/
        // DrawExplosions under that filter, `Main.cs:64994-64995`).
        let pass = &src[src.find("fn draw_tile_pass").unwrap()
            ..src.find("fn scaled_view_size").unwrap_or(src.len())];
        assert!(pass.contains("Some(frame.scene_state)"));
    }

    /// c2018: `accumulate` folds all 16 [`TileDrawStats`] fields (including
    /// `lit_tiles`, `light_ms`, `draw_ms`, `world_reused`), so the layer-target
    /// path reports the same debug stats as the fused `draw_tiles` walk.
    #[test]
    fn accumulate_folds_every_tile_draw_stats_field() {
        let src = TileDrawStats {
            visible: 1,
            walls: 2,
            walls_culled: 3,
            dark_cells: 4,
            dark_rects: 5,
            chunks_skipped: 6,
            lit_tiles: 7,
            quads: 8,
            foliage: 9,
            liquids: 10,
            waterfalls: 11,
            items: 12,
            light_ms: 13.5,
            draw_ms: 14.5,
            instances: 15,
            world_reused: true,
        };
        let mut dst = TileDrawStats::default();
        accumulate(&mut dst, &src);
        accumulate(&mut dst, &src);
        assert_eq!(dst.visible, 2);
        assert_eq!(dst.walls, 4);
        assert_eq!(dst.walls_culled, 6);
        assert_eq!(dst.dark_cells, 8);
        assert_eq!(dst.dark_rects, 10);
        assert_eq!(dst.chunks_skipped, 12);
        assert_eq!(dst.lit_tiles, 14);
        assert_eq!(dst.quads, 16);
        assert_eq!(dst.foliage, 18);
        assert_eq!(dst.liquids, 20);
        assert_eq!(dst.waterfalls, 22);
        assert_eq!(dst.items, 24);
        assert_eq!(dst.light_ms, 27.0);
        assert_eq!(dst.draw_ms, 29.0);
        assert_eq!(dst.instances, 30);
        assert!(dst.world_reused);
    }

    /// c0178 — `Camera.ScaledSize` (`Camera.cs:14`) subtracts twice the
    /// rounded world-zoom `Translation` (`SpriteViewMatrix.cs:149-151`), not
    /// the raw unscaled screen: zoom 1 leaves the screen, zoom 2 halves it.
    #[test]
    fn the_camera_scaled_size_uses_the_world_zoom_translation() {
        assert_eq!(
            scaled_view_size(Vec2::new(1280.0, 720.0), 1.0),
            [1280.0, 720.0]
        );
        assert_eq!(
            scaled_view_size(Vec2::new(1280.0, 720.0), 2.0),
            [640.0, 360.0]
        );
        // zoom 1.5: round(640 - 640/1.5) = 213, round(360 - 360/1.5) = 120
        // → (1280 - 426, 720 - 240).
        assert_eq!(
            scaled_view_size(Vec2::new(1280.0, 720.0), 1.5),
            [854.0, 480.0]
        );
    }

    /// a13-093: the page-grid inverse maps a page-local uv back to the
    /// virtual atlas rect, so the wire sheets and the solid-white sensor
    /// lines classify as wire while same-page crack sprites do not.
    #[test]
    fn the_wire_split_classifies_wire_sheets_and_sensor_lines() {
        let sheets = std::collections::HashMap::from([
            ("WiresNew".to_string(), [0.5, 0.0, 0.75, 0.25]),
            ("Actuator".to_string(), [0.75, 0.0, 1.0, 0.1]),
            ("TileCracks".to_string(), [0.0, 0.0, 0.2, 0.2]),
        ]);
        let white = [0.0, 0.0, 0.01, 0.01];
        let grid = (2, 1);
        // Layer 1 local (0.1..0.2) -> virtual (0.55..0.6) inside WiresNew.
        assert!(is_wire_world_sprite(
            1,
            [0.1, 0.1],
            [0.2, 0.2],
            &sheets,
            grid,
            white
        ));
        // The same local rect on layer 0 sits in TileCracks -> kept.
        assert!(!is_wire_world_sprite(
            0,
            [0.1, 0.1],
            [0.2, 0.2],
            &sheets,
            grid,
            white
        ));
        // Layer 1 local (0.55..0.7) -> virtual (0.775..0.85) in Actuator.
        assert!(is_wire_world_sprite(
            1,
            [0.55, 0.02],
            [0.7, 0.08],
            &sheets,
            grid,
            white
        ));
        // The 423 sensor box lines sample the solid-white block exactly. The
        // sprite stores the page-local uv from `decode_page_uv`; on the 2x1
        // page grid layer 0 is column 0, so local (0..0.02, 0..0.01)
        // reconstructs to the virtual `white_uv` rect (0..0.01, 0..0.01).
        assert!(is_wire_world_sprite(
            0,
            [0.0, 0.0],
            [0.02, 0.01],
            &sheets,
            grid,
            white
        ));
        assert!(!is_wire_world_sprite(
            0,
            [0.0, 0.0],
            [0.04, 0.02],
            &sheets,
            grid,
            white
        ));
        // A font-atlas layer (high bit) is never a wire sprite.
        assert!(!is_wire_world_sprite(
            1 << 31,
            [0.0, 0.0],
            [0.01, 0.01],
            &sheets,
            grid,
            white
        ));
    }

    /// c1991/c1992: `LightingEngine` starts at `MinimapUpdate` after `Rebuild`
    /// (`LightingEngine.cs:244`), so `ProcessArea` publishes 3 then 0, 1, 2
    /// (`:82-115`); the initial 99 resumes at 3.
    #[test]
    fn layer_render_count_resumes_at_minimap_update() {
        let mut c = 99;
        let seq: Vec<i32> = (0..5)
            .map(|_| {
                c = advance_layer_render_count(c, tr_core::lighting::LightMode::Color);
                c
            })
            .collect();
        assert_eq!(seq, vec![3, 0, 1, 2, 3]);
    }

    /// c2002/c2003/c2004: the layer projection spans the PADDED target
    /// (`WorldSceneLayerTarget.cs:49-57`): `screen_position` maps to texel
    /// `osr` and `screen_position + screen_size` to `layer_size - osr`, i.e.
    /// `world - position` 1:1 like C# (`drawOffSet = offScreenRange`).
    #[test]
    fn the_layer_screen_override_is_the_padded_target_size() {
        let layer_size = layer_projection_size((1664, 1104));
        assert_eq!(layer_size, [1664.0, 1104.0]);
        let screen_size = [1280.0f32, 720.0];
        let osr = 192.0f32;
        let screen_position = [100.0f32, 50.0];
        let layer_cam = [
            screen_position[0] + screen_size[0] * 0.5,
            screen_position[1] + screen_size[1] * 0.5,
        ];
        let target_px = |world: f32, cam: f32, size: f32| (world - cam) + size * 0.5;
        assert_eq!(target_px(screen_position[0], layer_cam[0], layer_size[0]), osr);
        assert_eq!(
            target_px(screen_position[0] + screen_size[0], layer_cam[0], layer_size[0]),
            layer_size[0] - osr
        );
        assert_eq!(target_px(screen_position[1], layer_cam[1], layer_size[1]), osr);
        assert_eq!(
            target_px(screen_position[1] + screen_size[1], layer_cam[1], layer_size[1]),
            layer_size[1] - osr
        );
    }

    /// a07-0008: the gated layer path shares the App's one persistent
    /// `TileDrawing._rand` stream (`TileDrawing.cs:104,191`) through
    /// `frame.tile_draw_rand` — it no longer seeds or parks a per-frame
    /// `FastRandom`, and every callback hands the same stream to `draw_tiles`.
    #[test]
    fn the_gated_layer_path_threads_the_one_tile_draw_rand_stream() {
        let src = include_str!("layer_targets.rs");
        let body = &src[src.find("pub(crate) fn render_layer_targets").unwrap()
            ..src.find("pub(crate) fn composite_water").unwrap()];
        assert!(!body.contains("leaf_rng"));
        assert!(!body.contains("FastRandom"));
        let pass = &src[src.find("fn draw_tile_pass(").unwrap()..];
        assert!(pass.contains("frame.tile_draw_rand,"));
        assert!(src.contains("pub sparkle_seed: u64,"));
    }

    /// A07-0005: the layer composites subtract `Main.screenPosition` =
    /// `Camera.UnscaledPosition` (`Camera.cs:8`, `Main.cs:65051` etc.), not
    /// `Camera.ScaledPosition` (`screenPosition + GameViewMatrix.Translation`).
    /// `frame.camera` is `draw_cam` = `screenPosition + T + screen/(2*zoom)`
    /// (`draw.rs:779-787`), so the composite at `position - screenPosition`
    /// holding world point `p` at texel `p - position` maps to
    /// `(p - screenPosition - T) * zoom` — identical to the direct world pass
    /// `(p - draw_cam) * zoom + screen/2`. The old scaled-position input
    /// (`draw_cam - screen/(2*zoom) = screenPosition + T`) shifted every
    /// composite by `-T * zoom` whenever world zoom != 1.
    #[test]
    fn a07_0005_layer_composite_subtracts_unscaled_main_screen_position() {
        for (screen, zoom) in [
            (Vec2::new(1280.0, 720.0), 1.0f32),
            (Vec2::new(1280.0, 720.0), 1.5),
            (Vec2::new(2560.0, 1440.0), 2.0),
            (Vec2::new(1600.0, 900.0), 1.25),
        ] {
            let half = screen * 0.5;
            // Main.screenPosition: truncated unscaled top-left (`draw.rs:781`).
            let raw_center = Vec2::new(1400.6, 850.2);
            let main_sp = (raw_center - half).trunc();
            // GameViewMatrix.Translation (`SpriteViewMatrix.cs:149-151`).
            let t = Vec2::new(
                (half.x - half.x / zoom).round_ties_even(),
                (half.y - half.y / zoom).round_ties_even(),
            );
            // `draw_cam_for` (`draw.rs:779-787`): frame.camera = draw_cam.
            let draw_cam = main_sp + t + half / zoom;
            let got = unscaled_screen_position(draw_cam, screen, zoom);
            assert!(
                (got[0] - main_sp.x).abs() < 0.01 && (got[1] - main_sp.y).abs() < 0.01,
                "screen {screen:?} zoom {zoom}: got {got:?}, Main.screenPosition {main_sp:?}"
            );
            // The pre-fix input was `draw_cam - half/zoom = main_sp + T`
            // (Camera.ScaledPosition).
            let scaled = draw_cam - half / zoom;
            assert!(
                ((scaled.x - got[0]) - t.x).abs() < 0.01
                    && ((scaled.y - got[1]) - t.y).abs() < 0.01,
                "scaled position differs from Main.screenPosition by exactly T"
            );
            // Composite mapping: target position = round(center - screen/2) - osr
            // = main_sp - osr = main_sp - 192 (`WorldSceneLayerTarget.cs:51,57`).
            let position = [main_sp.x - 192.0, main_sp.y - 192.0];
            let p = [1400.6f32, 850.2];
            let composite_pos = tr_render::layer_composite_position(
                SceneLayer::Tile,
                position,
                (1664, 1104),
                got,
                draw_cam.to_array(),
                1.0,
            );
            let texel = [p[0] - position[0], p[1] - position[1]];
            let via_layer = [
                (composite_pos[0] + texel[0] - t.x) * zoom,
                (composite_pos[1] + texel[1] - t.y) * zoom,
            ];
            let direct = [
                (p[0] - draw_cam.x) * zoom + half.x,
                (p[1] - draw_cam.y) * zoom + half.y,
            ];
            assert!(
                (via_layer[0] - direct[0]).abs() < 0.01
                    && (via_layer[1] - direct[1]).abs() < 0.01,
                "screen {screen:?} zoom {zoom}: composite {via_layer:?} vs world {direct:?}"
            );
            // The old scaled input double-applied T: composite was off by -T*zoom.
            let old_pos = tr_render::layer_composite_position(
                SceneLayer::Tile,
                position,
                (1664, 1104),
                [scaled.x, scaled.y],
                draw_cam.to_array(),
                1.0,
            );
            let old_shift_x = (old_pos[0] + texel[0] - t.x) * zoom - direct[0];
            let old_shift_y = (old_pos[1] + texel[1] - t.y) * zoom - direct[1];
            assert!(
                (old_shift_x + t.x * zoom).abs() < 0.01 && (old_shift_y + t.y * zoom).abs() < 0.01,
                "old scaled input shifted the layer by -T*zoom"
            );
        }
    }

    /// A07-0172: `Main.essScale`'s drift (`Main.cs:63969-63982`) runs after
    /// the tile/NPC passes and before `DrawItems` (`:63983`). The layer path
    /// must not step it before the callbacks; `LayerFrame` borrows the live
    /// pair and the split `Screen` entity tail steps it between
    /// `draw_post_projectile_players_and_npcs` and the items loop.
    #[test]
    fn a07_0172_layer_ess_scale_drift_runs_before_items_not_before_callbacks() {
        let lt = include_str!("layer_targets.rs").replace("\r\n", "\n");
        let lt = &lt[..lt.find("\n#[cfg(test)]\nmod ").unwrap()];
        let frame = &lt[lt.find("pub(crate) struct LayerFrame").unwrap()..];
        let frame = &frame[..frame.find("pub style:").unwrap()];
        assert!(
            frame.contains("pub ess_scale: &'a mut f32,"),
            "LayerFrame must borrow the live Main.essScale"
        );
        assert!(
            frame.contains("pub ess_dir: &'a mut i32,"),
            "LayerFrame must borrow the live Main.essDir"
        );
        let pass = &lt[lt.find("fn draw_tile_pass(").unwrap()..];
        let call_at = pass.find("draw_tiles(").unwrap();
        assert!(
            !pass[..call_at].contains("let mut ess_scale = frame.ess_scale"),
            "draw_tile_pass must not drift a local copy"
        );
        let args = &pass[call_at..];
        let args = &args[..args.find("frame.light,").unwrap()];
        assert!(args.contains("&mut *frame.ess_scale,"));
        assert!(args.contains("&mut *frame.ess_dir,"));

        let draw = include_str!("frame/draw.rs").replace("\r\n", "\n");
        let draw = &draw[..draw.find("\n#[cfg(test)]\nmod ").unwrap()];
        let layer = &draw[draw.rfind("if layer_targets_on {").unwrap()..];
        let lf_at = layer
            .find("let mut lf = crate::app::layer_targets::LayerFrame")
            .unwrap();
        assert!(
            !layer[..lf_at].contains("update_ess_scale("),
            "layer path must not step essScale before the layer callbacks"
        );
        let lf = &layer[lf_at..];
        let lf = &lf[..lf.find("scene_state,").unwrap()];
        assert!(lf.contains("ess_scale: &mut self.ess_scale,"));
        assert!(lf.contains("ess_dir: &mut self.ess_dir,"));

        let tiles = include_str!("../render/tiles.rs").replace("\r\n", "\n");
        let tiles = &tiles[..tiles.find("\n#[cfg(test)]\nmod ").unwrap()];
        let tail = &tiles[tiles.find("if tile_filter != TileFilter::All {").unwrap()..];
        let tail = &tail[..tail.find("if let Some((tx, ty)) = edit_target").unwrap()];
        let players = tail
            .find("draw_post_projectile_players_and_npcs(")
            .unwrap();
        let drift = tail.find("update_ess_scale(").unwrap();
        let items = tail.find("for it in items {").unwrap();
        assert!(
            players < drift && drift < items,
            "essScale drift must sit between the player/NPC pass and DrawItems"
        );
        assert!(
            tail[drift.saturating_sub(64)..drift].contains("if !game_paused {"),
            "the drift must stay behind !Main.gamePaused"
        );

        // Behaviour: tile/NPC callbacks on frame N read the pre-drift value;
        // only the items (and frame N+1) see the 0.01 step.
        let mut ess_scale = 0.75f32;
        let mut ess_dir = -1i32;
        let tiles_seen = ess_scale;
        crate::item_lights::update_ess_scale(&mut ess_scale, &mut ess_dir);
        assert_eq!(tiles_seen, 0.75);
        assert!((ess_scale - 0.74).abs() < 1e-6);
    }

    /// A07-0178 — `Main.cs:63543-63556`, `:58892-58894`: a `renderNow` frame
    /// pins `Main.renderCount = 99`, so `RenderToTargets` takes the
    /// `renderNow || renderCount == 1` Water arm instead of the stale phase
    /// group; the phase index is not advanced for the frame. The layer path
    /// must hand the pre-clear `render_now_frame` flag (not a hardcoded
    /// `false`) and count 99 to the executor and keep `layer_render_count`
    /// pinned at 99.
    #[test]
    fn a07_0178_render_now_forces_water_arm_and_pins_render_count() {
        let lt = include_str!("layer_targets.rs").replace("\r\n", "\n");
        let lt = &lt[..lt.find("\n#[cfg(test)]\nmod ").unwrap()];
        let sig = lt.find("pub(crate) fn render_layer_targets(").unwrap();
        let sig_end = sig + lt[sig..].find(") -> TileDrawStats").unwrap();
        assert!(
            lt[sig..sig_end].contains("render_now: bool,"),
            "render_layer_targets must take the pre-clear renderNow flag"
        );
        let body = &lt[sig..lt.find("pub(crate) fn composite_water").unwrap()];
        let pin = "let count = if render_now { 99 } else { *render_count };";
        assert!(body.contains(pin), "renderNow pins renderCount = 99");
        let call = body.find("tr_render::render_to_targets(").unwrap();
        let call_rest = &body[call..];
        let args = &call_rest[..call_rest.find("|layer, view, cam|").unwrap()];
        assert!(
            args.contains("render_now,"),
            "the executor must receive render_now, not a hardcoded false"
        );
        assert!(!args.contains("false,"), "hardcoded render_now = false is gone");
        assert!(args.contains("count,"), "the executor receives the pinned count");
        let advance = body
            .find("*render_count = advance_layer_render_count(")
            .unwrap();
        let pin_at = body
            .find("if render_now {\n        *render_count = 99;\n    }")
            .expect("renderNow leaves layer_render_count pinned at 99");
        assert!(
            advance < pin_at,
            "the renderNow pin sits after the per-frame advance"
        );

        let draw = include_str!("frame/draw.rs").replace("\r\n", "\n");
        let draw = &draw[..draw.find("\n#[cfg(test)]\nmod ").unwrap()];
        let call = draw.find("render_layer_targets(").unwrap();
        let call_end = call + draw[call..].find(");").unwrap();
        let args = &draw[call..call_end];
        assert!(
            args.contains("render_now_frame"),
            "draw passes the pre-clear render_now_frame (reset happens later)"
        );
        assert!(
            !args.contains("*render_now"),
            "draw must not pass the already-cleared Main.renderNow"
        );

        // Behaviour: the executor's pure plan with renderNow=true takes the
        // Water arm even when the stale phase count is 2/3; an ordinary
        // frame keeps its stale phase arm.
        use tr_render::{render_to_targets_plan, LayerUpdate};
        for stale in [2, 3, 99] {
            let plan =
                render_to_targets_plan(true, true, stale, false, |_| false, || false);
            assert_eq!(
                plan,
                vec![LayerUpdate::Render(SceneLayer::Water)],
                "renderNow frame with stale count {stale} must take the Water arm"
            );
        }
        let ordinary = render_to_targets_plan(true, false, 2, false, |_| false, || false);
        assert_eq!(ordinary.first(), Some(&LayerUpdate::Render(SceneLayer::BackWater)));
    }

    /// A07-0040 / `Main.cs:63956-63983`: under the layer path
    /// `DrawProjectiles()` must render BEFORE `DrawPlayers_AfterProjectiles`
    /// (`:63961`), the over-player NPC cache (`:63968`) and `DrawItems`
    /// (`:63983`). The projectiles are the fx-range prefix `frame/draw.rs`
    /// re-tags; the pass sequencer draws that prefix in its own `Projectiles`
    /// pass between `WorldOverlay` and `EntityTail`.
    #[test]
    fn a07_0040_layer_path_draws_projectiles_before_entity_tail() {
        let mut seen = Vec::new();
        drive_layer_passes(|pass| seen.push(pass));
        let overlay = seen
            .iter()
            .position(|p| *p == LayerPass::WorldOverlay)
            .unwrap();
        let projectiles = seen
            .iter()
            .position(|p| *p == LayerPass::Projectiles)
            .unwrap();
        let tail = seen
            .iter()
            .position(|p| *p == LayerPass::EntityTail)
            .unwrap();
        assert!(
            overlay < projectiles && projectiles < tail,
            "DrawProjectiles (Main.cs:63956) must sit between the over-tile world \
             passes and the entity tail (Main.cs:63961-63983)"
        );

        let lt = include_str!("layer_targets.rs").replace("\r\n", "\n");
        let lt = &lt[..lt.find("\n#[cfg(test)]\nmod ").unwrap()];
        let arm = &lt[lt.find("LayerPass::Projectiles => {").unwrap()..];
        let arm = &arm[..arm.find("LayerPass::EntityTail =>").unwrap()];
        assert!(
            arm.contains("drain(..projectile_fx_len)") && !arm.contains("split_off("),
            "the projectile pass renders only the fx prefix without copying the tail"
        );
        assert!(
            arm.contains("renderer.render_fx_only("),
            "the projectile prefix goes through the fx-range draw"
        );
        assert!(
            arm.contains("renderer.fx = rest;") && !arm.contains("renderer.fx.extend(rest)"),
            "the rendered projectile prefix is dropped before the trailing fx draw"
        );

        let draw = include_str!("frame/draw.rs").replace("\r\n", "\n");
        let draw = &draw[..draw.find("\n#[cfg(test)]\nmod ").unwrap()];
        let retag = draw
            .find("projectile_fx_len = renderer.fx.len();")
            .expect("projectile_fx_len captured right after the projectile fx retag");
        let tail_gate = draw[retag..].find("if !layer_targets_on {").unwrap() + retag;
        assert!(
            retag < tail_gate,
            "projectile_fx_len is captured before the fused entity tail"
        );
        let call = draw
            .find("crate::app::layer_targets::render_layer_targets(")
            .unwrap();
        let call_end = call + draw[call..].find(");").unwrap();
        assert!(
            draw[call..call_end].contains("projectile_fx_len,"),
            "the layer path hands the projectile fx prefix length to the sequencer"
        );
    }

    /// A07-0041 / `Main.cs:63805`, `:64036`, `FilterManager.cs:146-199`:
    /// when `flag3` (`sky_active`) holds and the post pipeline exists, the
    /// layer path captures the world into `screenTarget` (cleared transparent),
    /// composites it for EndCapture and runs the active `Filters.Scene` chain
    /// (`filter_driver.chain` + `post.apply_filters`) onto the backbuffer
    /// before the map/interface.
    #[test]
    fn a07_0041_layer_path_captures_screen_target_and_applies_filters() {
        let draw = include_str!("frame/draw.rs").replace("\r\n", "\n");
        let draw = &draw[..draw.find("\n#[cfg(test)]\nmod ").unwrap()];
        let layer_at = draw
            .find("let capture = sky_active")
            .expect("layer-path capture gate");
        let layer = &draw[layer_at..];
        let screen_clear = layer
            .find("family.screen.clear_transparent(&gpu.device, &gpu.queue)")
            .expect("BeginCapture clears screenTarget");
        let world_dst = layer
            .find("let world_dst: &wgpu::TextureView =")
            .expect("layer passes render into the capture target");
        let sky_call = layer.find("render_sky_target(").expect("sky composite");
        let layer_call = layer
            .find("crate::app::layer_targets::render_layer_targets(")
            .expect("layer passes");
        assert!(
            screen_clear < world_dst && world_dst < sky_call && world_dst < layer_call,
            "BeginCapture must clear/screenTarget before the sky and layer draws"
        );
        let layer_args = &layer[layer_call..layer_call + layer[layer_call..].find(");").unwrap()];
        assert!(
            layer_args.contains("world_dst, now_secs,"),
            "world layers render into the capture target under flag3"
        );

        let composite = layer
            .find("let scene = post.scene_view(gpu).clone();")
            .expect("EndCapture filter source target");
        let clear_draw = layer
            .find("wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),")
            .expect("EndCapture clears the final target before drawing screenTarget");
        let chain = layer
            .find("let mut chain = filter_driver.chain(water_in_view);")
            .expect("Filters.Scene chain");
        let apply = layer
            .find("post.apply_filters(")
            .expect("Filters.Scene EndCapture output");
        assert!(
            composite < clear_draw && clear_draw < chain && chain < apply,
            "EndCapture order: composite screenTarget, build chain, apply filters"
        );
        assert!(
            layer[composite..chain].contains("family.screen.view(),")
                && layer[composite..apply].contains("family.screen.texture().size()"),
            "EndCapture draws the captured screenTarget at the screen origin"
        );
        let ui = layer.find("render_map_ui(").expect("map/UI");
        assert!(apply < ui, "map/UI batches draw onto the filtered backbuffer");
    }

    /// A07-0042 / `DrawBlackHelper.cs:32`, `Main.cs:59569`, `:54260-54265`:
    /// the split path's `SceneLayer::Wall` callback passes the live
    /// `Main.shimmerAlpha == 1` as `black_off`, and the Background callback
    /// threads the live shimmer alpha instead of a literal 0.0.
    #[test]
    fn a07_0042_layer_wall_black_off_and_bg_shimmer_use_live_scene_state() {
        let lt = include_str!("layer_targets.rs").replace("\r\n", "\n");
        let lt = &lt[..lt.find("\n#[cfg(test)]\nmod ").unwrap()];
        let wall = &lt[lt.find("SceneLayer::Wall => {").unwrap()..];
        let wall = &wall[..wall.find("SceneLayer::Water | SceneLayer::BackWater =>").unwrap()];
        assert!(
            wall.contains("frame.scene_state.shimmer_alpha == 1.0,"),
            "Wall callback must pass Main.shimmerAlpha == 1f as black_off"
        );
        assert!(
            !wall.contains("disco, stats, false,"),
            "the hardcoded black_off=false is gone"
        );
        let bg = &lt[lt.find("SceneLayer::Background | SceneLayer::BackgroundSwap => {").unwrap()..];
        let bg = &bg[..bg
            .find("renderer.render_back(gpu, view, layer_cam.to_array(), 1.0")
            .unwrap()];
        assert!(
            bg.contains("frame.scene_state.shimmer_alpha,"),
            "Background callback must thread the live Main.shimmerAlpha"
        );
        assert!(
            !bg.contains("frame.ug_back, 0.0,"),
            "the hardcoded shimmer 0.0 is gone"
        );
    }

    /// A07-0043 / `Main.cs:56664-56666`: `WallLightAt` reads the live
    /// `ShouldShowInvisibleBlocksAndWalls()` predicate; the layer path's
    /// Background callback must pass `frame.show_invisible_blocks` (env pin ||
    /// echo monolith || Spectre Goggles) to `draw_background`, not the raw
    /// `env::show_invisible()` pin.
    #[test]
    fn a07_0043_layer_background_sight_uses_live_show_invisible_predicate() {
        let lt = include_str!("layer_targets.rs").replace("\r\n", "\n");
        let lt = &lt[..lt.find("\n#[cfg(test)]\nmod ").unwrap()];
        let bg = &lt[lt.find("SceneLayer::Background | SceneLayer::BackgroundSwap => {").unwrap()..];
        let bg = &bg[..bg
            .find("renderer.render_back(gpu, view, layer_cam.to_array(), 1.0")
            .unwrap()];
        assert!(
            bg.contains("frame.show_invisible_blocks, frame.metrics, frame.ug_back,"),
            "draw_background reads the live ShouldShowInvisibleBlocksAndWalls predicate"
        );
        assert!(
            !bg.contains("crate::env::show_invisible()"),
            "the raw env pin must not feed the underground backdrop sight gate"
        );
        let wall = &lt[lt.find("SceneLayer::Wall => {").unwrap()..];
        let wall = &wall[..wall.find("SceneLayer::Water | SceneLayer::BackWater =>").unwrap()];
        assert!(
            wall.contains("frame.show_invisible_blocks,"),
            "the Wall callback already threads the same combined predicate"
        );
    }

    /// A07-0177 / `LegacyLighting.cs:327-367`, `:847`: White/Retro/Trippy use
    /// the legacy engine whose `renderCount++` / `PreRenderPhase` cycle is
    /// 1, 2, 3, 4, 0 (`RenderPhases = 4`), while `LightMode::Color` keeps the
    /// modern `LightingEngine` 3, 0, 1, 2 cycle.
    #[test]
    fn a07_0177_legacy_light_modes_cycle_render_count_1_2_3_4_0() {
        use tr_core::lighting::LightMode;
        let mut c = 0;
        let seq: Vec<i32> = (0..6)
            .map(|_| {
                c = advance_layer_render_count(c, LightMode::White);
                c
            })
            .collect();
        assert_eq!(seq, vec![1, 2, 3, 4, 0, 1]);
        for mode in [LightMode::Retro, LightMode::Trippy] {
            let mut c = 3;
            let seq: Vec<i32> = (0..3)
                .map(|_| {
                    c = advance_layer_render_count(c, mode);
                    c
                })
                .collect();
            assert_eq!(seq, vec![4, 0, 1], "{mode:?} rides the legacy cycle");
        }
        // A stale count above RenderPhases resets to 0 after the increment
        // (`LegacyLighting.cs:364-366`, `:847`).
        assert_eq!(advance_layer_render_count(99, LightMode::White), 0);
        // The modern Color engine keeps 3, 0, 1, 2.
        let mut c = 99;
        let seq: Vec<i32> = (0..5)
            .map(|_| {
                c = advance_layer_render_count(c, LightMode::Color);
                c
            })
            .collect();
        assert_eq!(seq, vec![3, 0, 1, 2, 3]);
        // Source pin: the call site reads the live style's mode.
        let lt = include_str!("layer_targets.rs").replace("\r\n", "\n");
        assert!(lt.contains(
            "*render_count = advance_layer_render_count(count, frame.style.mode);"
        ));
    }

    /// A05-C0196 — TR_LAYER_TARGETS=1 must not recompute the light map in
    /// every layer/direct-screen callback: the modern engine blurs/presents
    /// once per 4 `LightTiles` calls (state 3 -> `LightingEngine.cs:103-107`),
    /// and the layer path computes it once in world camera/zoom space.
    #[test]
    fn a5_c0196_layer_light_computes_once_per_blur_phase() {
        // Full 0→1→2→3→0 cycle: only the step FROM 3 (Blur) presents.
        let states = [0u8, 1, 2, 3, 0, 1, 2, 3, 0];
        let presents: Vec<bool> = states
            .windows(2)
            .map(|w| layer_light_present_after(Some(w[0]), w[1], false))
            .collect();
        assert_eq!(
            presents,
            vec![false, false, false, true, false, false, false, true],
            "the Blur step is the only present (1 of 4 LightTiles calls)"
        );
        // Multi-step frames (lightning / renderNow) still detect state 3.
        assert!(layer_light_present_after(Some(2), 0, false), "2→3→0 runs Blur");
        assert!(layer_light_present_after(Some(3), 1, false), "3→0→1 runs Blur");
        assert!(!layer_light_present_after(Some(0), 2, false), "0→1→2 has no Blur");
        assert!(layer_light_present_after(Some(1), 1, false), "4 calls run all states");
        // Cold latch: state 0 after the regular call means Blur ran last.
        assert!(layer_light_present_after(None, 0, false));
        assert!(!layer_light_present_after(None, 1, false));
        assert!(layer_light_present_after(None, 1, true), "renderNow forces a relight");
        // Source pin: no draw_tile_pass computes the light map any more; the
        // single world-space compute sits in render_layer_targets and passes
        // `false` as compute_light into draw_tiles.
        let src = include_str!("layer_targets.rs").replace("\r\n", "\n");
        let prod = &src[..src.find("\n#[cfg(test)]\nmod ").unwrap()];
        let pass = &prod[prod.find("fn draw_tile_pass(").unwrap()..];
        let call_at = pass.find("draw_tiles(").unwrap();
        let args = &pass[call_at..];
        let args = &args[..args.find("frame.params,").unwrap()];
        assert!(args.contains("false,"), "draw_tile_pass passes compute_light = false");
        assert!(!args.contains("true,"), "no unconditional compute_light = true");
        let body = &prod[prod.find("pub(crate) fn render_layer_targets(").unwrap()
            ..prod.find("pub(crate) fn composite_water").unwrap()];
        assert_eq!(body.matches("compute_layer_light(frame").count(), 1);
        assert!(body.contains("take_layer_light_present("));
        let compute = &prod[prod.find("fn compute_layer_light(").unwrap()..];
        assert!(compute.contains("light_area_rect("));
        assert!(compute.contains("frame.camera,"));
        assert!(compute.contains("frame.zoom,"));
        assert!(compute.contains("frame.light.compute_into_with_lights("));
    }

    /// C0194 (in-file part) — the skyTarget clear no longer costs a separate
    /// CommandEncoder + queue.submit: `render_sky_target` hands
    /// `LoadOp::Clear(TRANSPARENT)` to `renderer.render_back`'s single pass
    /// (`Main.cs:63730-63731`).
    #[test]
    fn a5_c0194_sky_clear_is_batched_into_the_back_pass() {
        let src = include_str!("layer_targets.rs").replace("\r\n", "\n");
        let prod = &src[..src.find("\n#[cfg(test)]\nmod ").unwrap()];
        let sky = &prod[prod.find("pub(crate) fn render_sky_target(").unwrap()
            ..prod.find("fn render_one_layer(").unwrap()];
        assert!(
            !sky.contains("family.sky.clear_transparent("),
            "the skyTarget clear must not be its own encoder/submit"
        );
        let active = &sky[sky.find("if sky_active {").unwrap()
            ..sky.find("} else {").unwrap()];
        assert!(
            active.contains("renderer.render_back(")
                && active.contains("Some(wgpu::Color::TRANSPARENT),"),
            "the clear rides the back-range render pass LoadOp"
        );
    }

    /// C0195 — the layer path no longer re-copies the whole parked world/fx
    /// ranges every frame: the wire split partitions the parked world range
    /// in place and the projectile pass drains only the small fx prefix out,
    /// keeping the remaining fx tail in its original allocation
    /// (`Main.cs:63956-64017` draws both in place).
    #[test]
    fn a5_c0195_layer_world_and_fx_splits_reuse_buffers() {
        let src = include_str!("layer_targets.rs").replace("\r\n", "\n");
        let prod = &src[..src.find("\n#[cfg(test)]\nmod ").unwrap()];
        let overlay = &prod[prod.find("LayerPass::WorldOverlay => {").unwrap()..];
        let overlay = &overlay[..overlay.find("LayerPass::Projectiles => {").unwrap()];
        assert!(
            overlay.contains("split_wire_overlay(&mut world, renderer, frame.atlas)"),
            "the world split borrows the parked range in place"
        );
        assert!(overlay.contains("renderer.restore_world(world);"));
        let split = &prod[prod.find("fn split_wire_overlay(").unwrap()
            ..prod.find("fn is_wire_world_sprite_rects(").unwrap()];
        assert!(split.contains("partition_wire_overlay(world, &rects, grid, white)"));
        assert!(!split.contains("Vec::with_capacity(world.len())"));
        let part = &prod[prod.find("fn partition_wire_overlay(").unwrap()
            ..prod.find("fn is_wire_world_sprite_rects(").unwrap()];
        assert!(part.contains("world.retain("), "stable in-place partition");
        let proj = &prod[prod.find("LayerPass::Projectiles => {").unwrap()..];
        let proj = &proj[..proj.find("LayerPass::EntityTail =>").unwrap()];
        assert!(!proj.contains("split_off("), "fx tail is no longer copied");
        assert!(proj.contains("rest.drain(..projectile_fx_len)"));
        assert!(proj.contains("renderer.fx = prefix;"));
        assert!(proj.contains("renderer.fx = rest;"));
    }

    fn wire_test_instance(
        layer: u32,
        uv0: [f32; 2],
        uv1: [f32; 2],
        tag: f32,
    ) -> tr_render::SpriteInstance {
        tr_render::SpriteInstance {
            pos: [tag, 0.0],
            size: [1.0, 1.0],
            uv0,
            uv1,
            color: [1.0, 1.0, 1.0, 1.0],
            rot: 0.0,
            paint: 0.0,
            dye: 0,
            layer,
            clip: [0.0, 0.0, 0.0, 0.0],
            blend: 0,
            corners: [[1.0; 4]; 4],
            sort: [0, 0],
        }
    }

    /// C0693/C0694 — `split_wire_overlay` resolves the WiresNew/Actuator rects
    /// once per frame (no HashMap hashing per world sprite) and partitions
    /// the parked world range in place: non-wire sprites stay in the original
    /// buffer in order, only the wire subset moves into the returned Vec.
    #[test]
    fn a5_c0693_c0694_wire_overlay_partition_is_in_place_and_cached() {
        let sheets = std::collections::HashMap::from([
            ("WiresNew".to_string(), [0.5, 0.0, 0.75, 0.25]),
            ("Actuator".to_string(), [0.75, 0.0, 1.0, 0.1]),
        ]);
        let rects = WireSheetRects::from_sheets(&sheets);
        let grid = (2, 1);
        let white = [0.0, 0.0, 0.01, 0.01];
        // Order: keep(tag 1), wire(tag 2, WiresNew), keep(tag 3),
        // wire(tag 4, sensor white box), wire(tag 5, Actuator).
        let mut world = vec![
            wire_test_instance(0, [0.1, 0.1], [0.2, 0.2], 1.0),
            wire_test_instance(1, [0.1, 0.1], [0.2, 0.2], 2.0),
            wire_test_instance(0, [0.3, 0.3], [0.4, 0.4], 3.0),
            wire_test_instance(0, [0.0, 0.0], [0.02, 0.01], 4.0),
            wire_test_instance(1, [0.55, 0.02], [0.7, 0.08], 5.0),
        ];
        let buffer_before = world.as_ptr();
        let wires = partition_wire_overlay(&mut world, &rects, grid, white);
        assert_eq!(
            world.as_ptr(),
            buffer_before,
            "the kept over-tile sprites stay in the parked range's allocation"
        );
        assert_eq!(
            world.iter().map(|i| i.pos[0]).collect::<Vec<_>>(),
            vec![1.0, 3.0],
            "over-tile sprites keep their push order"
        );
        assert_eq!(
            wires.iter().map(|i| i.pos[0]).collect::<Vec<_>>(),
            vec![2.0, 4.0, 5.0],
            "wire/actuator/sensor sprites keep their push order"
        );
        // Source pin: the two sheet names are looked up ONCE per frame in
        // `WireSheetRects::from_sheets`, not per sprite in the loop.
        let src = include_str!("layer_targets.rs").replace("\r\n", "\n");
        let prod = &src[..src.find("\n#[cfg(test)]\nmod ").unwrap()];
        let from = &prod[prod.find("impl WireSheetRects {").unwrap()
            ..prod.find("fn split_wire_overlay(").unwrap()];
        assert_eq!(from.matches("sheets.get(").count(), 2);
        let part = &prod[prod.find("fn partition_wire_overlay(").unwrap()
            ..prod.find("fn is_wire_world_sprite_rects(").unwrap()];
        assert!(
            !part.contains("sheets"),
            "no sheet HashMap in the per-sprite loop"
        );
        assert!(part.contains("is_wire_world_sprite_rects("));
        assert!(part.contains("world.retain("));
    }
}
