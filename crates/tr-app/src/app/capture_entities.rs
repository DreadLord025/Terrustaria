//! S1-G-13 consumers — `Main.DrawCapture`'s `captureEntities` arms
//! (`Main.cs:56876-57017`): the entity draws the chunk render interleaves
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
/// arm except the unconditional behind-tiles NPC pass (`Main.cs:56951`).
pub(crate) struct CaptureEntities<'a> {
    pub player: Option<&'a crate::player::Player>,
    /// `DrawPlayer_27_HeldItem`'s input (kind, use fraction, prefix).
    pub held: Option<(u16, f32, u16)>,
    pub armor: crate::render::entities::ArmorKinds,
    pub npcs: &'a [crate::npc::Npc],
    pub items: &'a [crate::item::ItemDrop],
    pub projectiles: &'a crate::projectile::ProjectilePool,
    pub rain: &'a crate::rain::Rain,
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
/// (`Main.cs:58541-58570`): `DrawWoF` (`:58544`, the port's WoF draws
/// through `draw_npcs`), `DrawGoreBehind` (`:58550`, unported — the gore
/// pool's behind pass is a documented gap), `MoonlordDeathDrama.DrawPieces`/
/// `DrawExplosions` (`:58557-58558`), then the UNCONDITIONAL
/// `DrawCachedNPCs(BehindNonSolidTiles, behindTiles: true)` (`:58564`: the
/// call runs even without `captureEntities`, but its cache holds only the
/// active 548 Eternia Crystals `CacheNPCDraws` fills inside
/// `if (captureEntities)` (`:58487-58494`/`:39174-39177`), so the port feeds
/// an empty slice with the flag off — a13-cap-01-4).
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
    cw: &CaptureWorld<'_>,
    ents: &CaptureEntities<'_>,
    camera: Vec2,
    screen: Vec2,
    fb: &wgpu::TextureView,
    capture_entities: bool,
) {
    if capture_entities {
        // `MoonlordDeathDrama.DrawPieces` + `DrawExplosions`
        // (`Main.cs:58557-58558`).
        world_batch(gpu, renderer, camera, fb, cw.anim_time, |r| {
            crate::render::screen_fx::draw_moonlord_pieces(
                r, cw.lookups, cw.light, camera, 1.0, screen, ents.scene_state,
            );
            crate::render::screen_fx::draw_moonlord_explosions(
                r, cw.lookups, camera, 1.0, screen, ents.scene_state,
            );
        });
    }
    // `DrawCachedNPCs(this.DrawCacheNPCsBehindNonSolidTiles, behindTiles:
    // true)` (`Main.cs:58564`, body `:39219-39237`): the CALL is
    // unconditional, but the list it iterates is filled only by
    // `CacheNPCDraws()` inside `if (captureEntities)` (`:58487-58494`) and
    // cleared at its head (`:39114`), so with the flag off the C# draws
    // nothing while this pass would scan `ents.npcs` (a13-cap-01-4).
    // a13-002: the cache holds only the 548 Eternia Crystal
    // (`CacheNPCDraws`, `:39174-39177`), NOT every behind-tiles NPC.
    let crystal_npcs: &[crate::npc::Npc] = if capture_entities { ents.npcs } else { &[] };
    world_batch(gpu, renderer, camera, fb, cw.anim_time, |r| {
        crate::render::entities::draw_npcs(
            r, cw.npc_assets, crystal_npcs, cw.light, cw.style, cw.anim_time,
            camera, 1.0, screen,
            crate::render::entities::NpcDrawPass::BehindNonSolid,
            // No empress/party/glow context exists for the chunk render.
            None,
            None,
            0.0,
            Some(&*cw.lookups),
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
            // No empress/party/glow context exists for the chunk render.
            None,
            None,
            0.0,
            Some(&*cw.lookups),
        );
    }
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
/// [`draw_capture_mid_entities`] are spliced behind the waterfall quads,
/// so the one batch paints `waterfallManager.Draw()` (`:58581-58582`) then
/// `DrawNPCs(behindTiles: true)` (`:58586-58591`), before the Tile
/// composite (`:58595`).
pub(crate) fn draw_capture_waterfalls(
    gpu: &tr_render::Gpu,
    renderer: &mut SpriteRenderer,
    cw: &mut CaptureWorld<'_>,
    camera: Vec2,
    screen: Vec2,
    fb: &wgpu::TextureView,
    liquid_alpha: &[f32; 15],
) {
    // `FindWaterfalls` takes no rect (`WaterfallManager.cs:119-126`): it reads
    // the raw `Main.screenPosition` / `screenWidth` / `screenHeight`, the same
    // values the draw arm feeds `ScreenInfo` — so the `-1`/`+2` margins and the
    // world clamps apply exactly once, like the draw-time call
    // (`world_sim::liquids::find_waterfalls_at_draw`). The old `±1` pre-clamp
    // here added those margins twice and narrowed the scan (a03-W1-3).
    let screen_info = tr_core::waterfall::ScreenInfo {
        position: [camera.x - screen.x * 0.5, camera.y - screen.y * 0.5],
        width: screen.x,
        height: screen.y,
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
    let (lights, _ambient_scan, _ambient_scan2) = cw.waterfall.draw(
        cw.world, cw.light, cw.style, cw.anim_time, liquid_alpha,
        // `Main.mouseTextColor` — the sparkle tint pulse; the capture keeps
        // the steady 255 (the port's frame path feeds the live value).
        255,
        // The capture's sparkle seed is 0 (the chunk render pins no frame
        // count); the stream stays deterministic per chunk.
        0,
        screen_info,
        false,
    );
    let quads = cw.waterfall.take_quads();
    // a13-002: `draw_capture_mid_entities` staged the behind-tiles NPC pass
    // (`DrawNPCs(behindTiles: true)`, `Main.cs:58586-58592`) into the world
    // range. Splice those quads BEHIND this batch's waterfall quads so the
    // single `render_world_only` paints waterfalls, then behind-tiles NPCs.
    let staged_npcs = renderer.take_world();
    renderer.begin_world_batch();
    for d in &quads {
        let Some(uv) = cw.lookups.waterfall_uv(d.texture as usize, d.source) else {
            continue;
        };
        renderer.push_sprite(
            d.pos,
            [d.source[2] as f32, d.source[3] as f32],
            crate::render::entities::flip_uv(uv, d.flip),
            d.color,
        );
    }
    renderer.world.extend(staged_npcs);
    renderer.render_world_only(gpu, fb, camera.to_array(), 1.0, cw.anim_time, None);
    // The one-frame-late swap (`LightingEngine.ApplyPerFrameLights`,
    // `LightingEngine.cs:226-234`): the capture's lights land in the slot
    // the next frame's compute reads.
    cw.scratch.waterfall_lights = lights;
}

/// The `captureEntities` tail (`Main.cs:56989-57017`): the players, the
/// NPCs over tiles, the projectiles, the items, the rain, the gore and the
/// dust — between the solid tile composite and the water composite. The
/// port draws them in its frozen entity-tail order (player → npcs → items,
/// the `TileFilter::Screen` shape; the C#'s players-behind-NPCs split is
/// the documented z-order approximation the frame path carries).
pub(crate) fn draw_capture_entity_tail(
    gpu: &tr_render::Gpu,
    renderer: &mut SpriteRenderer,
    cw: &mut CaptureWorld<'_>,
    ents: &mut CaptureEntities<'_>,
    camera: Vec2,
    screen: Vec2,
    fb: &wgpu::TextureView,
) {
    // `DrawPlayers_BehindNPCs`/`DrawPlayers_AfterProjectiles`
    // (`:56991`/`:57002`) + `DrawNPCs()` (`:56994`) + `DrawItems`
    // (`:57008`) — the world-range half.
    world_batch(gpu, renderer, camera, fb, cw.anim_time, |r| {
        if let Some(p) = ents.player {
            crate::render::entities::draw_player(
                r, cw.player_assets, cw.lookups, p, ents.held, ents.armor,
                cw.light, cw.style, cw.anim_time, camera, 1.0, screen,
            );
        }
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
            // No empress/party/glow context exists for the chunk render.
            None,
            None,
            0.0,
            Some(&*cw.lookups),
        );
        for it in ents.items {
            it.draw(
                r, cw.lookups, cw.light, cw.style, cw.anim_time, cw.mouse_text_color,
                cw.ess_scale, cw.params.disco,
            );
        }
    });
    // The screen-space half: `DrawProjectiles` (`:57001`, the port's
    // projectile slots push `push_ui_*`), `DrawRain` (`:57011`), `DrawGore`
    // (`:57014`), `DrawDust` (`:57016`, the flying sand + the wheel
    // sparks). The back range stays parked — the framebuffer already holds
    // the composited background. The world range is cleared first (the
    // player/npcs/items batch already rendered); the yoyo strings push
    // fresh world quads below.
    let parked_back = renderer.take_back();
    renderer.begin_world_batch();
    renderer.fx.clear();
    renderer.ui.clear();
    // a13-cap-01-5: the fx/ui ranges draw through the identity camera at
    // `FB_SIZE * 0.5` (`render_screen_ranges`), so every screen-space
    // conversion below must use the 2048² framebuffer size, not the chunk's
    // `area * 16` screen (which differs for a partial final chunk and
    // shifted every fx/ui sprite by `(2048 - area*16)/2` px).
    let fx_screen = Vec2::splat(FB_SIZE);
    // F7-5 — the projectile hand anchor is `Player.MountedCenter`
    // (`Main.cs:27936`/`:29204`), not the box centre + gfxOffY. The yoyo
    // string's `gfxOffY` half rides the separate argument.
    let (hand, hand_gfx) = match ents.player {
        Some(pl) => (Some(pl.mounted_center()), pl.gfx_off_y),
        None => (None, 0.0),
    };
    let string_color = ents
        .player
        .map(|pl| crate::projectile::Projectile::player_string_color(&pl.equipped))
        .unwrap_or(0);
    for p in ents.projectiles.slots().iter().filter(|p| p.active) {
        p.draw_with_hand(
            renderer, cw.lookups, cw.light, camera, 1.0, fx_screen, hand, hand_gfx,
            cw.anim_time % 3600.0,
            0.0,
            (cw.anim_time as f64 * 60.0) % 216000.0,
            string_color,
            [0.0; 3],
        );
    }
    // The capture keeps the shimmer ramp at 0 (no aether pass in a chunk).
    ents.rain.draw(
        renderer,
        cw.lookups,
        cw.light,
        cw.style.brightness,
        camera,
        1.0,
        fx_screen,
        0.0,
    );
    crate::render::gore::draw(
        &*cw.gore, renderer, cw.lookups, cw.light, cw.style, cw.anim_time,
        camera, 1.0, fx_screen,
    );
    crate::sand::draw(
        &mut *cw.dust, renderer, cw.lookups, cw.light, cw.style.brightness, camera, 1.0, fx_screen,
        // `Main.maxDustToDraw` at gfx-quality 1.0 (`Main.cs:66794`,
        // `:17341-17348`); the chunk render pins no adaptive quality.
        6000,
    );
    // g67: the rain collision splashes — `Main.DrawDust`'s `dustWater()`
    // family slots (`Rain.cs:122`), the same world-effect range as the rain.
    crate::rain::draw_splashes(
        &mut *cw.dust, renderer, cw.lookups, cw.light, cw.style.brightness,
        camera, 1.0, fx_screen,
        // `Main.maxDustToDraw` at gfx-quality 1.0 (`Main.cs:66794`,
        // `:17066-17073`); the chunk render pins no adaptive quality.
        6000,
    );
    crate::minecart::draw(
        &mut *cw.dust, renderer, cw.lookups, cw.light, camera, 1.0, fx_screen,
    );
    // W4-d130: the type-76 snowflakes (`Main.cs:38968-39018`).
    crate::snow::draw(
        &mut *cw.dust, renderer, cw.lookups, cw.light, cw.style.brightness, camera, 1.0, fx_screen,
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
        camera, 1.0, fx_screen, &dust_globals, &mut *cw.main_rand, 6000,
    );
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
    // The fx range (rain/gore/dust) alone under the UI camera with Load —
    // `render_fx_only` parks back+world and draws only fx (`draw_ranges`
    // world_half=true, ui_half=false, clear=None). The camera/zoom args
    // feed globals_world (unused — world is parked); fx rides globals_ui's
    // identity camera.
    renderer.render_fx_only(gpu, fb, [FB_SIZE * 0.5, FB_SIZE * 0.5], 1.0, anim_time);
    // The ui range (the projectile sprites) under the UI camera —
    // `render_map_ui` draws map+ui (world_half=false skips back/world/fx).
    renderer.render_map_ui(gpu, fb, [FB_SIZE * 0.5, FB_SIZE * 0.5], 1.0, anim_time);
}

/// `CaptureCamera.FRAMEBUFFER_PIXEL_SIZE` (`CaptureCamera.cs:36`) — the
/// identity camera's centre for the screen-space ranges.
const FB_SIZE: f32 = 2048.0;

#[cfg(test)]
mod tests {
    /// S1-G-13 consumers: the `captureEntities` arms ride their C#
    /// composite sites — the mid entities between the wall and tile2
    /// composites, the waterfalls between tile2 and tile, the entity tail
    /// between tile and water (`Main.cs:56928-57027`).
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
        let quads_at = wf.find("for d in &quads").unwrap();
        let extend = wf.find("renderer.world.extend(staged_npcs);").unwrap();
        assert!(
            take < quads_at && quads_at < extend,
            "waterfall quads precede the staged behind-tiles NPCs (Main.cs:58581 -> 58586)"
        );
        assert!(
            wf[extend..].contains("render_world_only("),
            "one batch paints waterfalls then behind-tiles NPCs before the Tile composite"
        );
        let tail = &ce[ce.find("pub(crate) fn draw_capture_entity_tail").unwrap()..];
        assert!(tail.contains(".filter(|n| !n.hide && !n.behind_tiles)"));
    }

    /// The waterfall arm forces the find (`FindWaterfalls(forced: true)`,
    /// `Main.cs:56968`), feeds it the same `screenPosition`/`screenWidth`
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
    }
}