//! S1-G-13 consumers — `Main.DrawCapture`'s `captureEntities` arms
//! (`Main.cs:58278-58687`; arms `58541-58630`): the entity draws the chunk render interleaves
//! with the tile/wall/liquid composites. The C# splits them across a dozen
//! `DrawCachedNPCs`/`DrawCachedProjs` buckets; the port has no draw-cache
//! split, so the buckets collapse into the single `draw_npcs(behind_tiles)`
//! / projectile-slot passes at the C# arm positions (the full census lives
//! in ANALYSIS "The DrawCapture entity arms").
//!
//! The tail rides the chunk camera at zoom 1 into the 2048² framebuffer.
//! The world-range passes (NPCs/player/items) render through
//! `render_world_only`; the screen-space passes (projectiles/rain/gore/
//! dust — the port's `push_ui_*`/`push_fx_*` ranges) render through a
//! world+fx+ui composite with the back range parked (the C# draws them all
//! through the one `Main.spriteBatch` under `Main.Transform`).

use glam::Vec2;
use tr_render::SpriteRenderer;

use crate::app::capture_render::CaptureWorld;

/// The entity inputs the capture tail draws — the App fields the capture
/// driver snapshots for the chunk render. `capture_entities` gates every
/// arm except the unconditional BehindNonSolid crystal pass (`Main.cs:58564`).
pub(crate) struct CaptureEntities<'a> {
    pub player: Option<&'a crate::player::Player>,
    /// The remote-player snapshots (`Main.player[i]` peers): the capture
    /// `DrawWoF` tongue loop reads them like the live passes
    /// (`Main.cs:39417-39423`).
    pub remote: &'a [crate::net::PlayerNet],
    /// `DrawPlayer_27_HeldItem`'s input (kind, use fraction, prefix).
    pub held: Option<(u16, f32, u16)>,
    pub armor: crate::render::entities::ArmorKinds,
    pub npcs: &'a [crate::npc::Npc],
    pub items: &'a [crate::item::ItemDrop],
    pub projectiles: &'a crate::projectile::ProjectilePool,
    pub rain: &'a mut crate::rain::Rain,
    // The gore pool lives on `CaptureWorld` (the W4-g68 `&mut` tile-pass
    // channel); this view reads it through `cw.gore`.
    // The dust pool lives on `CaptureWorld` (the tile pass's `&mut` orb
    // channel); this view reads it through `cw.dust`.
    pub scene_state: &'a tr_core::scene::SceneState,
}

/// One direct-to-framebuffer batch: clear the world range, run `f`, render
/// the world range alone over the composites (`Main.spriteBatch.Begin()`
/// … `End()` around a world-space arm).
fn world_batch(
    gpu: &tr_render::Gpu,
    renderer: &mut SpriteRenderer,
    camera: Vec2,
    fb: &wgpu::TextureView,
    anim_time: f32,
    f: impl FnOnce(&mut SpriteRenderer),
) {
    renderer.begin_world_batch();
    f(renderer);
    renderer.render_world_only(gpu, fb, camera.to_array(), 1.0, anim_time, None);
}

/// The `captureEntities` arms between the wall and tile2 composites
/// (`Main.cs:58541-58570`): `DrawWoF` (`:58544`), `DrawGoreBehind`
/// (`:58550`, gated on `Main.drawBackGore & captureEntities`, `:58547`),
/// `MoonlordDeathDrama.DrawPieces`/`DrawExplosions` (`:58557-58558`), then
/// the UNCONDITIONAL `DrawCachedNPCs(BehindNonSolidTiles, behindTiles: true)`
/// (`:58564`: the call runs even without `captureEntities` and iterates the
/// live `CacheNPCDraws()` fill of `DoDraw_WallsTilesNPCs` (`Main.cs:64987`,
/// clear `:39109-39114`, refill `:39174-39177`), which holds only the active
/// 548 Eternia Crystals; the port's pass always scans `ents.npcs`, filtered
/// to 548 by `npc_in_pass`, matching that stale live cache).
///
/// The `DrawNPCs(behindTiles: true)` pass (`:58586-58592`) belongs AFTER
/// the waterfalls and BEFORE the solid tile composite (`:58581`/`:58595`);
/// this seam runs too early for it, so its quads are staged into the world
/// range and painted by [`draw_capture_waterfalls`] behind the waterfall
/// quads (a13-002). Both `DrawNPCs` arms honour the `!npc.hide` filter
/// (`Main.cs:22752`, a13-001).
pub(crate) fn draw_capture_mid_entities(
    gpu: &tr_render::Gpu,
    renderer: &mut SpriteRenderer,
    cw: &mut CaptureWorld<'_>,
    ents: &CaptureEntities<'_>,
    camera: Vec2,
    screen: Vec2,
    fb: &wgpu::TextureView,
    capture_entities: bool,
) {
    if capture_entities {
        // c0030/c0033: the C# order is `DrawWoF` (`Main.cs:58544`) ->
        // `DrawGoreBehind` (`:58550`) -> `MoonlordDeathDrama.DrawPieces` /
        // `DrawExplosions` (`:58557-58558`), all inside `if (captureEntities)`.
        // One world batch preserves that paint order (the C# wraps each call
        // in its own `spriteBatch.Begin/End`, no composite in between).
        world_batch(gpu, renderer, camera, fb, cw.anim_time, |r| {
            // `Main.DrawWoF` (`Main.cs:39411-39436`): the tongue chains, the
            // Hungry ropes and the body sweep. `DrawWOFBody` also ticks the
            // shared mouth clock (`:39464-39468`: `num7` from the pre-tick
            // index, then advance unless paused, wrap at 18) once per
            // rendered capture chunk; the port ticks on `body_drawn` like the
            // live paths (tiles.rs / layer_targets.rs).
            let sheets = crate::render::wof::WofSheets {
                body: cw.npc_assets.wof_body,
                chain12: cw.npc_assets.wof_chain12,
                chain4: cw.npc_assets.wof_chain4,
            };
            let wof_ctx = crate::render::wof::WofDrawCtx {
                world: cw.world,
                npcs: ents.npcs,
                player: ents.player,
                remote: ents.remote,
                frame_index: cw.scratch.wof_draw_frame_index,
            };
            let (_, body_drawn) = crate::render::wof::draw_wof(
                r, &sheets, &wof_ctx, cw.light, cw.style, cw.anim_time,
                camera, 1.0, screen,
            );
            if body_drawn {
                crate::render::wof::tick_wof_frame_index(
                    &mut cw.scratch.wof_draw_frame_index,
                    cw.game_paused,
                );
            }
            // `Main.DrawGoreBehind` (`Main.cs:22261-22290`), the
            // `:58550` site: the behind-drip rows outside the fall frames.
            // The C# gate is `drawBackGore & captureEntities` (`:58547`);
            // `draw_behind` tests the one-frame-late latch itself (`:65135`),
            // and `:58552` re-latches `drawBackGore = true` after the call so
            // the same frame's live `DrawBackGore` (`:64993`/`:65133`) still
            // draws the drip rows.
            let gore_latched = crate::render::gore::back_gore_latch();
            crate::render::gore::draw_behind(
                &*cw.gore, r, cw.lookups, cw.light, cw.style, cw.anim_time,
            );
            if gore_latched {
                crate::render::gore::set_draw_back_gore(true);
            }
            // `MoonlordDeathDrama.DrawPieces` + `DrawExplosions`
            // (`Main.cs:58557-58558`).
            crate::render::screen_fx::draw_moonlord_pieces(
                r, cw.lookups, cw.light, cw.style, cw.anim_time, camera, 1.0, screen,
                ents.scene_state,
            );
            crate::render::screen_fx::draw_moonlord_explosions(
                r, cw.lookups, camera, 1.0, screen, ents.scene_state,
            );
        });
    }
    // `DrawCachedNPCs(this.DrawCacheNPCsBehindNonSolidTiles, behindTiles:
    // true)` (`Main.cs:58564`, body `:39219-39237`): the CALL is
    // unconditional and the cache is filled every live frame by
    // `CacheNPCDraws()` in `DoDraw_WallsTilesNPCs` (`Main.cs:64987`,
    // clear `:39109-39114`, refill `:39174-39177`) even when
    // `captureEntities` is off, so C# still draws the previous live frame's
    // active 548 crystals. The port has no draw cache and always scans
    // `ents.npcs`; `npc_in_pass` restricts BehindNonSolid to the 548
    // Eternia Crystal (`:39174-39177`), NOT every behind-tiles NPC.
    let crystal_npcs: &[crate::npc::Npc] = ents.npcs;
    let (empress_ctx, party, filter) = capture_npc_ctx(
        cw.world, &*cw.lookups, cw.party_is_up, cw.latest_filter_strength, ents.player,
    );
    world_batch(gpu, renderer, camera, fb, cw.anim_time, |r| {
        crate::render::entities::draw_npcs(
            r, cw.npc_assets, crystal_npcs, cw.light, cw.style, cw.anim_time,
            camera, 1.0, screen,
            crate::render::entities::NpcDrawPass::BehindNonSolid,
            empress_ctx,
            party,
            filter,
            Some(&*cw.lookups),
            &mut *cw.main_rand,
        );
    });
    if capture_entities {
        // `DrawNPCs(behindTiles: true)` (`Main.cs:58586-58592`): every
        // active, non-hidden behind-tiles NPC (Wall of Flesh included)
        // draws after the waterfalls (`:58581-58582`) and before the solid
        // tile composite (`:58595`). This seam runs ahead of the Tile2
        // composite, so the quads are staged into the world range without
        // rendering; `draw_capture_waterfalls` splices them behind its
        // waterfall quads and paints both in the C# order. The `!npc.hide`
        // term is `Main.cs:22748-22755` (a13-001).
        let behind_npcs: Vec<crate::npc::Npc> = ents
            .npcs
            .iter()
            .filter(|n| !n.hide && n.behind_tiles)
            .cloned()
            .collect();
        let (empress_ctx, party, filter) = capture_npc_ctx(
            cw.world, &*cw.lookups, cw.party_is_up, cw.latest_filter_strength, ents.player,
        );
        renderer.begin_world_batch();
        crate::render::entities::draw_npcs(
            renderer,
            cw.npc_assets,
            &behind_npcs,
            cw.light,
            cw.style,
            cw.anim_time,
            camera,
            1.0,
            screen,
            crate::render::entities::NpcDrawPass::BehindTiles,
            empress_ctx,
            party,
            filter,
            Some(&*cw.lookups),
            &mut *cw.main_rand,
        );
    }
}

/// The live `Main` draw context the C# `DrawNPCs`/`DrawNPCExtras` read while
/// `DrawCapture` renders a chunk — party hats (`Main.cs:27601`), the Empress
/// enrage gate (`:27230`) and the Moon Lord tint (`:26921`). Built from the
/// snapshot `CaptureWorld` carries + the capture player, like the live pass
/// (`render/tiles.rs:1852`/`:5234`), instead of the old `None`/`0.0` pins.
/// Returns `(empress_ctx, party, latest_filter_strength)`.
pub(crate) fn capture_npc_ctx<'a>(
    world: &tr_core::World,
    lookups: &'a crate::assets::Lookups,
    party_is_up: bool,
    latest_filter_strength: f32,
    player: Option<&crate::player::Player>,
) -> (
    Option<crate::render::entities::EmpressDrawCtx>,
    Option<(bool, i32, bool, &'a crate::assets::Lookups)>,
    f32,
) {
    let empress_ctx = Some(crate::render::entities::EmpressDrawCtx {
        day_time: world.day_time,
        remix_world: world.seeds.contains(tr_core::seeds::SeedFlags::REMIX),
        good_world: world
            .seeds
            .contains(tr_core::seeds::SeedFlags::FOR_THE_WORTHY),
        empress_rage_mode: world.empress_rage_mode,
        world_surface: world.world_surface,
        expert: player.is_some_and(|p| p.buffs.expert_mode),
        // `NPC.CanApplyHunterPotionEffects` = `PerspectivePlayer.detectCreature`
        // (`NPC.cs:92277-92280`): the live pass's mirror.
        hunter_active: player.is_some_and(|p| p.detect_creature),
    });
    (
        empress_ctx,
        Some((party_is_up, world.moon_phase, world.day_time, lookups)),
        latest_filter_strength,
    )
}

/// The `captureEntities` waterfall arm (`Main.cs:58577-58585`):
/// `waterfallManager.FindWaterfalls(forced: true)` + `Draw()` between the
/// non-solid and solid tile composites. The port's manager walks the chunk
/// view, draws the per-style passes and hands back the quads + lights; the
/// quads push into the world range (the C#'s `Main.tileBatch`), the lights
/// feed the NEXT frame's compute (the one-frame-late `AddLight` rule — the
/// capture's own light already ran, `Main.cs:56727-56732`).
///
/// a13-002: the `DrawNPCs(behindTiles: true)` quads staged by
/// [`draw_capture_mid_entities`] paint right after the waterfall quads, in
/// the C# order `waterfallManager.Draw()` (`:58581-58582`) →
/// `DrawCachedProjs(DrawCacheProjsBehindNPCsAndTiles)` (`:58588`, layer 1,
/// a07-0010) → `DrawNPCs(behindTiles: true)` (`:58586-58591`), before the
/// Tile composite (`:58595`).
pub(crate) fn draw_capture_waterfalls(
    gpu: &tr_render::Gpu,
    renderer: &mut SpriteRenderer,
    cw: &mut CaptureWorld<'_>,
    ents: &mut CaptureEntities<'_>,
    camera: Vec2,
    screen: Vec2,
    chunk_screen: Vec2,
    fb: &wgpu::TextureView,
    liquid_alpha: &[f32; 15],
) {
    // `FindWaterfalls` takes no rect (`WaterfallManager.cs:119-126`): it reads
    // the raw `Main.screenPosition` / `screenWidth` / `screenHeight`, the same
    // values the draw arm feeds `ScreenInfo` — so the `-1`/`+2` margins and the
    // world clamps apply exactly once, like the draw-time call
    // (`world_sim::liquids::find_waterfalls_at_draw`). The old `±1` pre-clamp
    // here added those margins twice and narrowed the scan (a03-W1-3).
    // c0290/c0291: `Main.cs:58303-58305` sets `screenWidth/Height = area << 4`
    // during the find/draw arms (the 2048 framebuffer size is only assigned at
    // `:58673`), so the extent is the CHUNK's pixel size (`chunk_screen`,
    // `area.Width*16`); the top-left stays `camera - screen*0.5`, the 2048²
    // framebuffer view's origin == `screenPosition` (`area.TopLeft()*16`).
    let screen_info = tr_core::waterfall::ScreenInfo {
        position: [camera.x - screen.x * 0.5, camera.y - screen.y * 0.5],
        width: chunk_screen.x,
        height: chunk_screen.y,
    };
    cw.waterfall.find_waterfalls(
        cw.world,
        tr_core::waterfall::WaterfallManager::scan_view(
            screen_info.position,
            screen_info.width,
            screen_info.height,
        ),
        true,
    );
    // c0316: `WaterfallManager.Draw` reads the live `Main.DiscoR/G/B`
    // (`WaterfallManager.cs:1012-1014,1093-1095`); the live frame latches
    // them via `set_disco_rgb` (`frame/draw.rs:2316`), which the capture never
    // did (it kept the previous live frame's values).
    // c29425: `WaterfallManager.Draw` also latches
    // `_shouldShowInvisibleBlocksAndWalls` from `Main.ShouldShowInvisibleBlocksAndWalls()`
    // (`WaterfallManager.cs:1167`), which `GetAlpha` reads (`:1039`); the capture
    // must feed the same value as the live frame path (`frame/draw.rs`).
    cw.waterfall.set_show_invisible(
        crate::app::capture_render::capture_show_invisible(cw),
    );
    let waterfall_disco = cw.params.disco;
    cw.waterfall.set_disco_rgb(waterfall_disco);
    let (lights, _ambient_scan, _ambient_scan2) = cw.waterfall.draw_with_rng(
        cw.world, cw.light, cw.style, cw.anim_time, liquid_alpha,
        // c0292: `Main.mouseTextColor` — the sparkle tint pulse
        // (`WaterfallManager.cs:1076`/`:1085`/`:1157-1158`); the live value
        // `CaptureWorld` carries, not the steady 255.
        cw.mouse_text_color,
        // `TrySparkling` draws on the global `Main.rand`
        // (`WaterfallManager.cs:1048`/`:1061-1064`): the capture passes the
        // same `main_rand` stream the frame path uses.
        &mut *cw.main_rand,
        screen_info,
        false,
        Some((&mut *cw.dust, cw.spawn_ctx)),
    );
    let quads = cw.waterfall.take_quads();
    // c0293: `TrySparkling` (`WaterfallManager.cs:681`/`:1048-1064`) queues the
    // type-43 sparkle spawns during `Draw()`; C# adds them to the global dust
    // pool and the same `DrawCapture`'s `DrawDust` (`:58629`) paints them.
    // Drain them into the rain lane's sparkle list (the port's Dust-43
    // stand-in, `frame/draw.rs:2767`); the tail's `DrawDust` position paints
    // them (`ents.rain.draw_sparkles`, after `DrawGore`, not `DrawRain`).
    ents.rain.spawn_sparkles(cw.waterfall.take_sparkles());
    // a13-002: `draw_capture_mid_entities` staged the behind-tiles NPC pass
    // (`DrawNPCs(behindTiles: true)`, `Main.cs:58586-58592`) into the world
    // range. Paint the waterfall quads first, then the layer-1 projectiles,
    // then those staged behind-tiles NPCs (a07-0010).
    let staged_npcs = renderer.take_world();
    renderer.begin_world_batch();
    // c0294/c0295: the C# wraps the manager in ONE `tileBatch`
    // (`Main.cs:58579-58584`) sorted by `(LayerStack, Texture)` — every
    // `Layer_Rain` quad under every waterfall quad — and `DrawWaterfall`'s
    // type-25 arm draws the self-luminous base + sparkle pair
    // (`WaterfallManager.cs:972-980`). The live emitter owns both, so share it.
    let mut stats = crate::render::tiles::TileDrawStats::default();
    crate::render::tiles::emit_waterfall_quads(
        renderer, &*cw.lookups, cw.time_for_visuals, &mut stats, quads,
    );
    renderer.render_world_only(gpu, fb, camera.to_array(), 1.0, cw.anim_time, None);
    // a07-0010 / `Main.cs:58588`: `DrawCachedProjs(DrawCacheProjsBehindNPCsAndTiles)`
    // (layer 1) draws after the waterfalls (`:58581-58582`) and BEFORE
    // `DrawNPCs(behindTiles: true)` (`:58590`) / the solid tile composite
    // (`:58595`).
    draw_capture_proj_layer(gpu, renderer, cw, ents, camera, fb, 1);
    // `DrawNPCs(behindTiles: true)` (`Main.cs:58586-58592`): the parked quads
    // of the behind-tiles NPC pass draw over the layer-1 projectiles and
    // before the Tile composite.
    if !staged_npcs.is_empty() {
        renderer.begin_world_batch();
        renderer.world.extend(staged_npcs);
        renderer.render_world_only(gpu, fb, camera.to_array(), 1.0, cw.anim_time, None);
    }
    // The one-frame-late swap (`LightingEngine.ApplyPerFrameLights`,
    // `LightingEngine.cs:226-234`): the capture's lights land in the slot
    // the next frame's compute reads.
    cw.scratch.waterfall_lights = lights;
}

/// The `captureEntities` tail (`Main.cs:58602-58630`): the players, the
/// NPCs over tiles, the projectiles, the items, the rain, the gore and the
/// dust — between the solid tile composite and the water composite. The
/// passes follow the C# call order: tile-locked player
/// (`DrawPlayers_BehindNPCs`, `:58604`); layer-2 projectiles
/// (`DrawCachedProjs(DrawCacheProjsBehindNPCs)`, `:58605`, a07-0010);
/// `DrawNPCs()` (`:58607`) + the NPC-projectile cache (`:58610`); the
/// `:58612-58614` projectile layers (6 FirstFractals, 3 BehindProjectiles,
/// 0 DrawProjectiles); the after-projectiles player (`:58615`); layer-4
/// projectiles (`DrawCachedProjs(DrawCacheProjsOverPlayers)`, `:58616`,
/// a07-0010); the over-player NPC cache (`:58618`) + `DrawItems` (`:58621`);
/// then rain/gore/dust (`:58624-58629`) in the fx range.
pub(crate) fn draw_capture_entity_tail(
    gpu: &tr_render::Gpu,
    renderer: &mut SpriteRenderer,
    cw: &mut CaptureWorld<'_>,
    ents: &mut CaptureEntities<'_>,
    camera: Vec2,
    screen: Vec2,
    fb: &wgpu::TextureView,
    // A07-0214 — `Main.liquidAlpha` for `Colors.CurrentLiquidColor`
    // (`Mount.cs:5853`), the capture's own `i <= 10` ramp (`capture_render.rs`).
    liquid_alpha: &[f32; 15],
) {
    let liquid_color = crate::render::player_layers::current_liquid_color(liquid_alpha);
    // `RefreshPlayerDrawOrder` (`Main.cs:22692-22710`): a player locked to a
    // tile (`isLockedToATile`) draws in `DrawPlayers_BehindNPCs` (`:58604`),
    // everyone else in `DrawPlayers_AfterProjectiles` (`:58615`). The port's
    // stand-in is sitting/sleeping (the tiles.rs a13-frame-02-4 precedent).
    let player_locked = ents.player.is_some_and(|p| p.sitting || p.sleeping);
    // A07-0055 — the dodge / shadow afterimage `Main.rand` rolls (and the
    // NPC draw's Pumpking jitter) consume the capture's shared `main_rand`
    // stream (`cw.main_rand`), so captures stay byte-equal and follow C#.
    // c0287/c0288/c0289: the live `Main` NPC draw context (party hats, Empress
    // enrage, Moon Lord tint) the C# `DrawNPCs`/`DrawNPCExtras`/`DrawNPCDirect`
    // read during `DrawCapture`, built from the snapshot `CaptureWorld` carries.
    // a07-0010: `DrawPlayers_BehindNPCs` (`:58604`), then
    // `DrawCachedProjs(DrawCacheProjsBehindNPCs)` (`:58605`, layer 2), then
    // `DrawNPCs()` (`:58607`) + `DrawCachedNPCs(DrawCacheNPCProjectiles)`
    // (`:58610`). Layer 2 draws over the tile-locked player and UNDER the
    // front NPCs, so it sits between the two world batches.
    if player_locked {
        world_batch(gpu, renderer, camera, fb, cw.anim_time, |r| {
            if let Some(p) = ents.player {
                // `LegacyPlayerRenderer.DrawPlayerFull` (`:433-475`): the
                // dodge/shadow afterimages draw BEFORE the body; the live
                // frame rides `draw_local_player` (`tiles.rs:693-721`).
                crate::render::entities::draw_dodge_afterimages(
                    r, cw.player_assets, cw.lookups, p, ents.held, ents.armor,
                    cw.light, cw.style, cw.anim_time, camera, 1.0, screen,
                    &mut *cw.main_rand, cw.world, cw.mouse_text_color, liquid_color, 0,
                );
                crate::render::entities::draw_player(
                    r, cw.player_assets, cw.lookups, p, ents.held, ents.armor,
                    cw.light, cw.style, cw.anim_time, camera, 1.0, screen,
                    p.misc_counter, cw.mouse_text_color, cw.world, liquid_color, 0,
                );
            }
        });
    }
    // a07-0010 / `Main.cs:58605`: `DrawCachedProjs(DrawCacheProjsBehindNPCs)`
    // (layer 2) draws after `DrawPlayers_BehindNPCs` (`:58604`) and BEFORE
    // `DrawNPCs()` (`:58607`).
    draw_capture_proj_layer(gpu, renderer, cw, ents, camera, fb, 2);
    let (empress_ctx, party, filter) = capture_npc_ctx(
        cw.world, &*cw.lookups, cw.party_is_up, cw.latest_filter_strength, ents.player,
    );
    world_batch(gpu, renderer, camera, fb, cw.anim_time, |r| {
        // `DrawNPCs()` (`Main.cs:58607`) — the `behindTiles: false` pass with
        // the `!npc.hide` term (`Main.cs:22748-22755`, a13-001): the port's
        // `CaptureFront` filter omits `hide`, so filter the slice here.
        let front_npcs: Vec<crate::npc::Npc> = ents
            .npcs
            .iter()
            .filter(|n| !n.hide && !n.behind_tiles)
            .cloned()
            .collect();
        crate::render::entities::draw_npcs(
            r, cw.npc_assets, &front_npcs, cw.light, cw.style, cw.anim_time,
            camera, 1.0, screen,
            crate::render::entities::NpcDrawPass::CaptureFront,
            empress_ctx,
            party,
            filter,
            Some(&*cw.lookups),
            &mut *cw.main_rand,
        );
        // `DrawCachedNPCs(DrawCacheNPCProjectiles, behindTiles: false)`
        // (`Main.cs:58610`, `CacheNPCDraws` `:39170-39173`): the Solar
        // Pillar's flare (516) and goop (519) in the `Begin/End` right after
        // `DrawNPCs()`; `npc_in_pass` owns the kind filter.
        crate::render::entities::draw_npcs(
            r, cw.npc_assets, ents.npcs, cw.light, cw.style, cw.anim_time,
            camera, 1.0, screen,
            crate::render::entities::NpcDrawPass::NPCProjectiles,
            empress_ctx,
            party,
            filter,
            Some(&*cw.lookups),
            &mut *cw.main_rand,
        );
    });
    // `DrawProjectiles` (`:58614`, body `Main.cs:22609-22640`): the
    // screen-space half. The back range stays parked — the framebuffer already
    // holds the composited background. The world range is cleared; the yoyo
    // strings push fresh world quads below.
    let parked_back = renderer.take_back();
    renderer.begin_world_batch();
    renderer.fx.clear();
    renderer.ui.clear();
    // c1710: the style-2 overlay ranges are per-frame too.
    renderer.overlay_map.clear();
    renderer.overlay_ui.clear();
    // a13-cap-01-5: the fx/ui ranges draw through the identity camera at
    // `FB_SIZE * 0.5` (`render_screen_ranges`), so every screen-space
    // conversion below must use the 2048² framebuffer size, not the chunk's
    // `area * 16` screen (which differs for a partial final chunk and
    // shifted every fx/ui sprite by `(2048 - area*16)/2` px).
    let fx_screen = Vec2::splat(FB_SIZE);
    // F7-5 — the projectile hand anchor is `Player.MountedCenter`
    // (`Main.cs:27936`/`:29204`), not the box centre + gfxOffY. The yoyo
    // string's `gfxOffY` half rides the separate argument.
    let owner_player = ents.player;
    let (hand, hand_gfx) = match owner_player {
        Some(pl) => (
            Some(crate::projectile::Projectile::yoyo_hand_anchor(pl)),
            pl.gfx_off_y,
        ),
        None => (None, 0.0),
    };
    // p00514 c14994 — `Main.cs:28769`: DrawKite anchors the string on
    // `player.GetArmPosition()` (+ netOffset, zero locally), not on the yoyo
    // hand stand-in.
    let hand_for = |kind: u16| -> Option<(f32, f32)> {
        match owner_player {
            Some(pl) if crate::projectile_ai_kites::KITE_KINDS.contains(&kind) => {
                let arm = crate::projectile_ai_kites::get_arm_position(
                    pl,
                    pl.item_animation_active as i32,
                );
                Some((arm.x, arm.y))
            }
            _ => hand,
        }
    };
    let string_color = ents
        .player
        .map(|pl| crate::projectile::Projectile::player_string_color(pl))
        .unwrap_or(0);
    // `Main.CacheProjDraws` (`Main.cs:39181-39216`) + the capture slots:
    // layer 1 `:58588` (`draw_capture_waterfalls`), layer 2 `:58605` and
    // layer 4 `:58616` (`draw_capture_proj_layer` at their C# seams,
    // a07-0010). This pass keeps the middle buckets 6 (FirstFractals)
    // `:58612`, 3 `:58613`, and the layer-0 `DrawProjectiles` body
    // (`:58614`/`:22609-22640`, which skips `type <= 0`, `hide` and
    // `drawLayer != 0`, `:22618`), in C# order with the ascending slot walk
    // (`CacheProjDraws` fills the caches 0..1000). Layer 5 (`:58647`) draws
    // after the wire overlay (`draw_capture_proj_layer`, capture_render.rs).
    // Layers 7/8 are drawn by neither C# path, so they are skipped everywhere.
    // c0312/c0313: C# `DrawProjDirect` reads the live `Main.WindForVisuals`
    // (`Main.cs:3033`, `DrawKite(..., WindForVisuals)` `:28769`) and
    // `Main.DiscoR/G/B` (`:1042-1046`, e.g. `case 27: stringColor =
    // new Color(DiscoR, DiscoG, DiscoB)` `:36463`); the capture feeds the
    // same live values the frame path feeds (`frame/draw.rs:4013-4017,4035`).
    let wind_speed = cw.wind.speed_current;
    let disco = cw.params.disco.map(|c| c as f32 / 255.0);
    // The projectile quads push into the ui range (`push_ui_sprite_rot`),
    // which the capture must not draw through the HUD `UIScale` (c0319/
    // c0322) nor through the stale minimap ranges (c0320/c0321). Re-tag them
    // into the fx range like the live frame (`frame/draw.rs:4044-4048`),
    // which rides the unscaled `bind_ui` globals.
    let projectile_ui_start = renderer.ui.len();
    for layer in [6u8, 3, 0] {
        for p in ents.projectiles.slots().iter().filter(|p| {
            p.active && p.kind > 0 && !p.hide && p.draw_layer == layer
        }) {
            p.draw_with_hand(
                renderer, cw.lookups, cw.light, camera, 1.0, fx_screen, hand_for(p.kind), hand_gfx,
                cw.anim_time % 3600.0,
                wind_speed,
                cw.time_for_visuals,
                string_color,
                disco,
                cw.style,
                cw.anim_time,
                cw.mouse_text_color,
                &mut *cw.main_rand,
                ents.player.is_some_and(|pl| pl.slow_magic_use),
                None,
                ents.player.map_or(0, |pl| pl.misc_counter),
                0,
            );
        }
    }
    if renderer.ui.len() > projectile_ui_start {
        let moved: Vec<_> = renderer.ui.drain(projectile_ui_start..).collect();
        renderer.fx.extend(moved);
    }
    render_screen_ranges(gpu, renderer, camera, fb, cw.anim_time);
    // `DrawPlayers_AfterProjectiles` (`Main.cs:58615`): the non-locked player
    // world batch AFTER the projectile pass (c0032). Then a07-0010:
    // `DrawCachedProjs(DrawCacheProjsOverPlayers)` (`:58616`, layer 4) draws
    // over the player and BEFORE `DrawCachedNPCs(DrawCacheNPCsOverPlayers)`
    // (`:58618`) / `DrawItems` (`:58621`), which keep their world batch.
    if !player_locked {
        world_batch(gpu, renderer, camera, fb, cw.anim_time, |r| {
            if let Some(p) = ents.player {
                // The dodge/shadow afterimages precede the body here too
                // (`LegacyPlayerRenderer.cs:433-475`).
                crate::render::entities::draw_dodge_afterimages(
                    r, cw.player_assets, cw.lookups, p, ents.held, ents.armor,
                    cw.light, cw.style, cw.anim_time, camera, 1.0, screen,
                    &mut *cw.main_rand, cw.world, cw.mouse_text_color, liquid_color, 0,
                );
                crate::render::entities::draw_player(
                    r, cw.player_assets, cw.lookups, p, ents.held, ents.armor,
                    cw.light, cw.style, cw.anim_time, camera, 1.0, screen,
                    p.misc_counter, cw.mouse_text_color, cw.world, liquid_color, 0,
                );
            }
        });
    }
    // a07-0010 / `Main.cs:58616`: `DrawCachedProjs(DrawCacheProjsOverPlayers)`
    // (layer 4) draws after `DrawPlayers_AfterProjectiles` (`:58615`) and
    // before `DrawCachedNPCs(DrawCacheNPCsOverPlayers)` (`:58618`).
    draw_capture_proj_layer(gpu, renderer, cw, ents, camera, fb, 4);
    let (empress_ctx, party, filter) = capture_npc_ctx(
        cw.world, &*cw.lookups, cw.party_is_up, cw.latest_filter_strength, ents.player,
    );
    world_batch(gpu, renderer, camera, fb, cw.anim_time, |r| {
        // `DrawCachedNPCs(DrawCacheNPCsOverPlayers, behindTiles: false)`
        // (`Main.cs:58618`, `CacheNPCDraws` `:39166-39169`): the attached
        // Nebula Brain Suckler (421, `ai[0] == 5`, `hide` set by its AI) draws
        // after the players and before `DrawItems` (`:58621`).
        crate::render::entities::draw_npcs(
            r, cw.npc_assets, ents.npcs, cw.light, cw.style, cw.anim_time,
            camera, 1.0, screen,
            crate::render::entities::NpcDrawPass::OverPlayers,
            empress_ctx,
            party,
            filter,
            Some(&*cw.lookups),
            &mut *cw.main_rand,
        );
        for it in ents.items {
            it.draw(
                r, cw.lookups, cw.light, cw.style, cw.anim_time, cw.mouse_text_color,
                cw.ess_scale, cw.params.disco,
                ents.player.map_or(0, |p| p.misc_counter),
                crate::ui::PlayerColors::from_player(ents.player),
            );
        }
    });
    // `DrawRain` (`:58624`), `DrawGore` (`:58627`) and `DrawDust` (`:58629`,
    // the flying sand + the wheel sparks): the fx range. Clear it first (the
    // projectile sprites already rendered) before pushing the world effects.
    renderer.begin_world_batch();
    renderer.fx.clear();
    renderer.ui.clear();
    // c1710: the style-2 overlay ranges are per-frame too.
    renderer.overlay_map.clear();
    renderer.overlay_ui.clear();
    // c0314/c0315/c0317: C# `DrawRain` fades each drop by the live
    // `Main.shimmerAlpha` (`Main.cs:39863-39866`), which `DrawCapture` does
    // not reset; the capture carries the live value as `cw.shimmer_alpha`.
    ents.rain.draw(
        renderer,
        cw.lookups,
        cw.light,
        cw.style.brightness,
        camera,
        1.0,
        fx_screen,
        cw.shimmer_alpha,
    );
    crate::render::gore::draw(
        &*cw.gore, renderer, cw.lookups, cw.light, cw.style, cw.anim_time,
        camera, 1.0, fx_screen,
    );
    // A07-0134: the six dust family passes below are `Main.DrawDust`
    // (`Main.cs:39877-40095`) — its batches pin `SamplerState.PointClamp`
    // (`:39884`), tagged here for the fx-range run split.
    let fx_dust_from = renderer.fx_len();
    crate::sand::draw(
        &mut *cw.dust, renderer, cw.lookups, cw.light, cw.style.brightness, camera, 1.0, fx_screen,
        // c0316: `Main.maxDustToDraw` — the live adaptive cap
        // (`Main.cs:17341-17348`), not reset by `DrawCapture`.
        cw.max_dust_to_draw,
    );
    // g67: the rain collision splashes — `Main.DrawDust`'s `dustWater()`
    // family slots (`Rain.cs:122`), the same world-effect range as the rain.
    crate::rain::draw_splashes(
        &mut *cw.dust, renderer, cw.lookups, cw.light, cw.style.brightness,
        camera, 1.0, fx_screen,
        // c0316: `Main.maxDustToDraw` — the live adaptive cap
        // (`Main.cs:17341-17348`), not reset by `DrawCapture`.
        cw.max_dust_to_draw,
    );
    // c19486/c19488: the `WaterfallManager.TrySparkling` type-43 sparkles —
    // `Main.DrawDust`'s generic path (`Main.cs:39877-40095`) at the DrawDust
    // position after `DrawGore`, culled and bounded by `maxDustToDraw` like
    // the sibling passes.
    ents.rain.draw_sparkles(
        renderer, cw.lookups, cw.light, cw.style.brightness,
        camera, 1.0, fx_screen,
        cw.max_dust_to_draw,
    );
    // F012/c0769 follow-up: `Main.DrawDust`'s light scaling reads the frame's
    // `GlobalBrightness` (`LightStyle::brightness`), not the hard-coded 1.2
    // default (`minecart::draw` wrapper).
    crate::minecart::draw_with_brightness(
        &mut *cw.dust, renderer, cw.lookups, cw.light, cw.style.brightness,
        camera, 1.0, fx_screen,
    );
    // W4-d130: the type-76 snowflakes (drawn by `Main.DrawDust`,
    // `Main.cs:39877-40095`).
    // c21310/c21311: the `Main.DrawDust` loop bound is `Main.maxDustToDraw`
    // (`Main.cs:39885`), the same live adaptive cap the sibling passes above
    // read (`cw.max_dust_to_draw`), not the hardcoded 6000 sentinel.
    crate::snow::draw_capped(
        &mut *cw.dust, renderer, cw.lookups, cw.light, cw.style.brightness, camera, 1.0, fx_screen,
        (camera - fx_screen * 0.5).trunc(),
        cw.max_dust_to_draw,
    );
    // J8-3: `Main.DrawDust`'s generic pass over every type the four
    // specialised passes above do not own (`dust_draw::handled_elsewhere`).
    let dust_globals = tr_core::dust_table::DustDrawGlobals {
        mouse_text_color: cw.mouse_text_color,
        day_time: cw.world.day_time,
        disco_rgb: cw.params.disco.map(i32::from),
    };
    crate::dust_draw::draw(
        &mut *cw.dust, renderer, cw.lookups, cw.light, cw.style.brightness,
        camera, 1.0, fx_screen, &dust_globals, &mut *cw.main_rand, cw.max_dust_to_draw,
    );
    renderer.pin_fx_point_clamp(fx_dust_from);
    render_screen_ranges(gpu, renderer, camera, fb, cw.anim_time);
    renderer.restore_back(parked_back);
}

/// Render the world+fx+ui ranges over the framebuffer with the back range
/// parked (the screen-space entity passes — the C# draws them through the
/// one `Main.spriteBatch` under `Main.Transform`; the port's fx/ui ranges
/// ride the identity camera, the world range the chunk camera). The
/// caller's screen override (the 2048² framebuffer) stays in force.
fn render_screen_ranges(
    gpu: &tr_render::Gpu,
    renderer: &mut SpriteRenderer,
    camera: Vec2,
    fb: &wgpu::TextureView,
    anim_time: f32,
) {
    // The world-range half (the yoyo strings push `push_sprite_origin_rot`)
    // under the chunk camera — `render_world_only` parks back AND fx, so
    // the fx range survives for the second half.
    renderer.render_world_only(gpu, fb, camera.to_array(), 1.0, anim_time, None);
    // The fx range (projectile sprites re-tagged from ui, rain/gore/dust)
    // alone under the UI camera with Load — `render_fx_only` parks back+world
    // and draws only fx (`draw_ranges` world_half=true, ui_half=false,
    // clear=None); fx rides `bind_ui`'s identity camera (no HUD `UIScale`).
    // c0320/c0321: `render_map_ui` is NOT called — it would paint the previous
    // live frame's minimap (`map_back`/`map`) into the chunk and scale the ui
    // range by the live `UIScale` (`Main.cs:58614`,`:22609-22618` draws only
    // projectiles).
    renderer.render_fx_only(gpu, fb, [FB_SIZE * 0.5, FB_SIZE * 0.5], 1.0, anim_time);
}

/// `DrawCachedProjs(DrawCacheProjsOverWiresUI)` (`Main.cs:58647`): the layer-5
/// projectiles (`CacheProjDraws` `:39208-39210`, the 651 kite) draw after the
/// foreground liquid composite (`:58635-58640`) and the `DrawWires` overlay
/// (`:58641-58644`) and before the map overlay / lens flare. Same screen-space
/// composite as the tail's projectile pass (the world range for the yoyo
/// strings, the sprites re-tagged into the unscaled fx range). Shared with the
/// capture seams for layers 1 (`:58588`), 2 (`:58605`) and 4 (`:58616`)
/// (a07-0010).
pub(crate) fn draw_capture_proj_layer(
    gpu: &tr_render::Gpu,
    renderer: &mut SpriteRenderer,
    cw: &mut CaptureWorld<'_>,
    ents: &mut CaptureEntities<'_>,
    camera: Vec2,
    fb: &wgpu::TextureView,
    layer: u8,
) {
    let parked_back = renderer.take_back();
    renderer.begin_world_batch();
    renderer.fx.clear();
    renderer.ui.clear();
    // c1710: the style-2 overlay ranges are per-frame too.
    renderer.overlay_map.clear();
    renderer.overlay_ui.clear();
    let fx_screen = Vec2::splat(FB_SIZE);
    let owner_player = ents.player;
    let (hand, hand_gfx) = match owner_player {
        Some(pl) => (
            Some(crate::projectile::Projectile::yoyo_hand_anchor(pl)),
            pl.gfx_off_y,
        ),
        None => (None, 0.0),
    };
    // p00514 c14994 — `Main.cs:28769`: DrawKite anchors the string on
    // `player.GetArmPosition()` (+ netOffset, zero locally), not on the yoyo
    // hand stand-in.
    let hand_for = |kind: u16| -> Option<(f32, f32)> {
        match owner_player {
            Some(pl) if crate::projectile_ai_kites::KITE_KINDS.contains(&kind) => {
                let arm = crate::projectile_ai_kites::get_arm_position(
                    pl,
                    pl.item_animation_active as i32,
                );
                Some((arm.x, arm.y))
            }
            _ => hand,
        }
    };
    let string_color = ents
        .player
        .map(|pl| crate::projectile::Projectile::player_string_color(pl))
        .unwrap_or(0);
    let wind_speed = cw.wind.speed_current;
    let disco = cw.params.disco.map(|c| c as f32 / 255.0);
    let projectile_ui_start = renderer.ui.len();
    for p in ents
        .projectiles
        .slots()
        .iter()
        .filter(|p| p.active && p.kind > 0 && !p.hide && p.draw_layer == layer)
    {
        p.draw_with_hand(
            renderer, cw.lookups, cw.light, camera, 1.0, fx_screen, hand_for(p.kind), hand_gfx,
            cw.anim_time % 3600.0,
            wind_speed,
            cw.time_for_visuals,
            string_color,
            disco,
            cw.style,
            cw.anim_time,
            cw.mouse_text_color,
            &mut *cw.main_rand,
            ents.player.is_some_and(|pl| pl.slow_magic_use),
            None,
            ents.player.map_or(0, |pl| pl.misc_counter),
            0,
        );
    }
    if renderer.ui.len() > projectile_ui_start {
        let moved: Vec<_> = renderer.ui.drain(projectile_ui_start..).collect();
        renderer.fx.extend(moved);
    }
    render_screen_ranges(gpu, renderer, camera, fb, cw.anim_time);
    renderer.restore_back(parked_back);
}

/// `CaptureCamera.FRAMEBUFFER_PIXEL_SIZE` (`CaptureCamera.cs:36`) — the
/// identity camera's centre for the screen-space ranges.
const FB_SIZE: f32 = 2048.0;

#[cfg(test)]
mod tests {
    /// S1-G-13 consumers: the `captureEntities` arms ride their C#
    /// composite sites — the mid entities between the wall and tile2
    /// composites, the waterfalls between tile2 and tile, the entity tail
    /// between tile and water (`Main.cs:58278-58687`; arms `58541-58630`).
    #[test]
    fn the_capture_arms_interleave_at_the_csharp_composite_sites() {
        let cr = include_str!("capture_render.rs");
        let order = [
            "SceneLayer::Background);",
            "SceneLayer::Wall);",
            "draw_capture_mid_entities(",
            "SceneLayer::Tile2);",
            "draw_capture_waterfalls(",
            "SceneLayer::Tile);",
            "draw_capture_entity_tail(",
            "SceneLayer::Water);",
        ];
        let mut at = 0;
        for marker in order {
            let found = cr[at..].find(marker).unwrap_or_else(|| panic!("missing {marker}"));
            at += found + marker.len();
        }
        // The mid entities' behind-non-solid NPC pass is unconditional (the
        // C# `:58564` runs without `captureEntities`); the moonlord half
        // is gated.
        let ce = include_str!("capture_entities.rs");
        let mid = &ce[ce.find("pub(crate) fn draw_capture_mid_entities").unwrap()
            ..ce.find("pub(crate) fn draw_capture_waterfalls").unwrap()];
        let gated = mid.find("if capture_entities {").unwrap();
        let unconditional = mid.find("draw_npcs(").unwrap();
        assert!(gated < unconditional, "the moonlord arm is gated, the NPC pass is not");
        assert!(mid[gated..].contains("draw_moonlord_pieces"));
        // c0030/c0033: the gated mid block follows the C# order `:58544`
        // DrawWoF -> `:58550` DrawGoreBehind -> `:58557-58558` Moonlord
        // pieces/explosions, before the unconditional `:58564` crystal pass.
        let wof = mid.find("crate::render::wof::draw_wof(").unwrap();
        let gore = mid.find("crate::render::gore::draw_behind(").unwrap();
        let moon = mid.find("draw_moonlord_pieces(").unwrap();
        assert!(
            gated < wof && wof < gore && gore < moon && moon < unconditional,
            "mid seam order: WoF (58544) -> gore behind (58550) -> Moonlord (58557) -> crystal (58564)"
        );
        // a13-002: the mid seam is the 548-only BehindNonSolid cache
        // (`CacheNPCDraws`, `Main.cs:39174-39177`); the normal behind-tiles
        // pass is staged for the waterfall seam.
        assert!(mid.contains("NpcDrawPass::BehindNonSolid"));
        assert!(mid.contains("NpcDrawPass::BehindTiles"));
        // a13-001: both DrawNPCs arms carry the `!npc.hide` term
        // (`Main.cs:22752`); the port's capture filters omit it, so the
        // slices are filtered here.
        assert!(mid.contains(".filter(|n| !n.hide && n.behind_tiles)"));
        let wf = &ce[ce.find("pub(crate) fn draw_capture_waterfalls").unwrap()
            ..ce.find("pub(crate) fn draw_capture_entity_tail").unwrap()];
        let take = wf.find("let staged_npcs = renderer.take_world();").unwrap();
        // c0294/c0295: the capture shares the live emitter (rain-before-falls
        // partition + the type-25 shimmer pair) instead of the old raw loop.
        let quads_at = wf.find("emit_waterfall_quads(").unwrap();
        let extend = wf.find("renderer.world.extend(staged_npcs);").unwrap();
        assert!(
            take < quads_at && quads_at < extend,
            "waterfall quads precede the staged behind-tiles NPCs (Main.cs:58581 -> 58586)"
        );
        assert!(
            wf[extend..].contains("render_world_only("),
            "one batch paints waterfalls then behind-tiles NPCs before the Tile composite"
        );
        let tail = &ce[ce.find("pub(crate) fn draw_capture_entity_tail").unwrap()
            ..ce.find("fn render_screen_ranges").unwrap()];
        assert!(tail.contains(".filter(|n| !n.hide && !n.behind_tiles)"));
    }

    /// c0032: the capture tail draws the projectiles (`DrawProjectiles`,
    /// `Main.cs:58614`) BEFORE `DrawPlayers_AfterProjectiles` (`:58615`) and
    /// `DrawItems` (`:58621`), and splits the player between
    /// `DrawPlayers_BehindNPCs` (`:58604`, the tile-locked player; split
    /// `:22692-22710`) and the after-projectiles pass (`:58615`).
    #[test]
    fn capture_tail_draws_items_after_projectiles_and_splits_the_player() {
        let ce = include_str!("capture_entities.rs");
        let tail = &ce[ce.find("pub(crate) fn draw_capture_entity_tail").unwrap()
            ..ce.find("fn render_screen_ranges").unwrap()];
        let locked = tail
            .find("let player_locked = ents.player.is_some_and(|p| p.sitting || p.sleeping);")
            .expect("tile-locked split");
        let pre = tail.find("if player_locked {").expect("DrawPlayers_BehindNPCs");
        let front = tail.find("NpcDrawPass::CaptureFront").expect("DrawNPCs (:58607)");
        let proj = tail
            .find("for p in ents.projectiles.slots()")
            .expect("DrawProjectiles (:58614)");
        let rendered = tail[proj..].find("render_screen_ranges(").unwrap() + proj;
        let post = tail
            .find("if !player_locked {")
            .expect("DrawPlayers_AfterProjectiles (:58615)");
        let items = tail.find("for it in ents.items").expect("DrawItems (:58621)");
        assert!(
            locked < pre && pre < front && front < proj && proj < rendered && rendered < post && post < items,
            "tail order: locked player (58604) -> NPCs (58607) -> projectiles (58614) -> \
             after-projectiles player (58615) -> items (58621)"
        );
        let fx = tail[items..].find("renderer.begin_world_batch();").unwrap() + items;
        let rain = tail.find("ents.rain.draw(").expect("DrawRain (:58624)");
        assert!(items < fx && fx < rain, "rain/gore/dust follow the items (:58624-58629)");
        // F012/c0769 follow-up: the cart sparks read the frame brightness.
        assert!(tail.contains("crate::minecart::draw_with_brightness("));
    }

    /// The waterfall arm forces the find (`FindWaterfalls(forced: true)`,
    /// `Main.cs:58581`), feeds it the same `screenPosition`/`screenWidth`
    /// `ScreenInfo` the draw gets (`WaterfallManager.cs:119-126`) and swaps
    /// the lights one frame late.
    #[test]
    fn the_capture_waterfall_arm_forces_the_find_and_swaps_the_lights() {
        let ce = include_str!("capture_entities.rs");
        let wf = &ce[ce.find("pub(crate) fn draw_capture_waterfalls").unwrap()
            ..ce.find("pub(crate) fn draw_capture_entity_tail").unwrap()];
        assert!(wf.contains("WaterfallManager::scan_view("));
        assert!(wf.contains("find_waterfalls("));
        assert!(wf.contains("screen_info,"));
        assert!(wf.contains("cw.scratch.waterfall_lights = lights;"));
        // c0290/c0291: the ScreenInfo extent is the chunk pixel size
        // (`area << 4`, `Main.cs:58303-58305`), not the 2048 framebuffer.
        assert!(wf.contains("width: chunk_screen.x,"));
        // c0292/c0293: live `Main.mouseTextColor` + the TrySparkling drain.
        assert!(wf.contains("cw.mouse_text_color,"));
        assert!(wf.contains("ents.rain.spawn_sparkles(cw.waterfall.take_sparkles());"));
        // c0287/c0288/c0289: the live NPC context (party/empress/filter), no
        // `None`/`0.0` pins left in the capture arms.
        let mid = &ce[ce.find("pub(crate) fn draw_capture_mid_entities").unwrap()
            ..ce.find("pub(crate) fn capture_npc_ctx").unwrap()];
        assert!(mid.contains("capture_npc_ctx("));
        let tail = &ce[ce.find("pub(crate) fn draw_capture_entity_tail").unwrap()
            ..ce.find("fn render_screen_ranges").unwrap()];
        assert!(tail.contains("capture_npc_ctx("));
        // c0287/c0288/c0289 replaced the old `None`/`0.0` pins (and their
        // "No empress/party/glow context" comment) in the production arms;
        // scan only the production half so the test's own literal string is
        // not counted as an occurrence.
        let prod = &ce[..ce.find("#[cfg(test)]").unwrap()];
        assert_eq!(
            prod.matches("// No empress/party/glow context exists for the chunk render.").count(),
            0
        );
    }

    /// c0299/c0300/c0301/c0304/c0305/c0307/c0308: the capture tail fills the
    /// NPC cache passes (`DrawCacheNPCProjectiles` `Main.cs:58610`,
    /// `DrawCacheNPCsOverPlayers` `:58618`), the dodge afterimages
    /// (`LegacyPlayerRenderer.cs:433-475`) and the `CacheProjDraws`
    /// (`Main.cs:39181-39216`) layer buckets with the `DrawProjectiles`
    /// `:22618` filter.
    #[test]
    fn capture_tail_fills_the_npc_caches_and_projectile_draw_layers() {
        let ce = include_str!("capture_entities.rs");
        let tail = &ce[ce.find("pub(crate) fn draw_capture_entity_tail").unwrap()
            ..ce.find("pub(crate) fn draw_capture_proj_layer").unwrap()];
        let front = tail.find("NpcDrawPass::CaptureFront").unwrap();
        let npc_proj = tail.find("NpcDrawPass::NPCProjectiles").unwrap();
        let proj = tail.find("for p in ents.projectiles.slots()").unwrap();
        let over = tail.find("NpcDrawPass::OverPlayers").unwrap();
        let items = tail.find("for it in ents.items").unwrap();
        assert!(
            front < npc_proj && npc_proj < proj && proj < over && over < items,
            "NPC caches at their C# slots (:58610 after DrawNPCs, :58618 before DrawItems)"
        );
        assert_eq!(
            tail.matches("draw_dodge_afterimages(").count(),
            2,
            "both player draw sites emit the dodge/shadow afterimages"
        );
        assert!(tail.contains("p.active && p.kind > 0 && !p.hide && p.draw_layer == layer"));
        // a07-0010: layers 1/2/4 moved to their C# seams; this pass keeps 6/3/0.
        assert!(tail.contains("for layer in [6u8, 3, 0]"));
    }

    /// A07-0010 / `Main.cs:58588`, `:58605`, `:58616`: the capture draws the
    /// projectile layers at their C# seams instead of one collapsed tail pass —
    /// layer 1 (BehindNPCsAndTiles) after the waterfalls and before
    /// `DrawNPCs(behindTiles: true)` (`:58590`) / the solid Tile composite
    /// (`:58595`); layer 2 (BehindNPCs) after `DrawPlayers_BehindNPCs`
    /// (`:58604`) and before `DrawNPCs()` (`:58607`); layer 4 (OverPlayers)
    /// after `DrawPlayers_AfterProjectiles` (`:58615`) and before
    /// `DrawCachedNPCs(DrawCacheNPCsOverPlayers)` (`:58618`) / `DrawItems`
    /// (`:58621`). The tail pass keeps 6/3/0 in C# order (`:58612-58614`).
    #[test]
    fn a07_0010_capture_proj_layers_sit_at_their_csharp_seams() {
        let ce = include_str!("capture_entities.rs");
        let wf = &ce[ce.find("pub(crate) fn draw_capture_waterfalls").unwrap()
            ..ce.find("pub(crate) fn draw_capture_entity_tail").unwrap()];
        let take = wf.find("let staged_npcs = renderer.take_world();").unwrap();
        let quads = wf.find("emit_waterfall_quads(").unwrap();
        let falls_render = wf[quads..].find("render_world_only(").unwrap() + quads;
        let layer1 = wf
            .find("draw_capture_proj_layer(gpu, renderer, cw, ents, camera, fb, 1);")
            .expect("layer 1 (:58588) in the waterfall seam");
        let extend = wf.find("renderer.world.extend(staged_npcs);").unwrap();
        let npcs_render = wf[extend..].find("render_world_only(").unwrap() + extend;
        assert!(
            take < quads
                && quads < falls_render
                && falls_render < layer1
                && layer1 < extend
                && extend < npcs_render,
            "waterfalls (:58581) -> layer 1 (:58588) -> behind-tiles NPCs (:58590), before Tile (:58595)"
        );
        // The Tile composite only follows the waterfall seam in the renderer.
        let cr = include_str!("capture_render.rs");
        let wf_call = cr.find("draw_capture_waterfalls(").unwrap();
        let tile = cr[wf_call..].find("SceneLayer::Tile);").unwrap() + wf_call;
        assert!(wf_call < tile, "layer 1 stays before the solid Tile composite");

        let tail = &ce[ce.find("pub(crate) fn draw_capture_entity_tail").unwrap()
            ..ce.find("fn render_screen_ranges").unwrap()];
        let pre_player = tail.find("if player_locked {").unwrap();
        let layer2 = tail
            .find("draw_capture_proj_layer(gpu, renderer, cw, ents, camera, fb, 2);")
            .expect("layer 2 (:58605) in the tail");
        let front = tail.find("NpcDrawPass::CaptureFront").unwrap();
        let npc_proj = tail.find("NpcDrawPass::NPCProjectiles").unwrap();
        let mid = tail.find("for layer in [6u8, 3, 0] {").unwrap();
        let rendered = tail[mid..].find("render_screen_ranges(").unwrap() + mid;
        let post_player = tail.find("if !player_locked {").unwrap();
        let layer4 = tail
            .find("draw_capture_proj_layer(gpu, renderer, cw, ents, camera, fb, 4);")
            .expect("layer 4 (:58616) in the tail");
        let over = tail.find("NpcDrawPass::OverPlayers").unwrap();
        let items = tail.find("for it in ents.items").unwrap();
        assert!(
            pre_player < layer2
                && layer2 < front
                && front < npc_proj
                && npc_proj < mid
                && mid < rendered
                && rendered < post_player
                && post_player < layer4
                && layer4 < over
                && over < items,
            "locked player (58604) -> layer 2 (58605) -> NPCs (58607/58610) -> 6/3/0 (58612-58614) -> \
             after-projectiles player (58615) -> layer 4 (58616) -> over-player NPCs (58618) -> items (58621)"
        );
        assert!(
            !tail.contains("[1u8, 2, 6, 3, 0, 4]") && !tail.contains("draw_layer == 0 && p.draw_layer"),
            "layers 1/2/4 are no longer collapsed into the tail pass"
        );
    }
}