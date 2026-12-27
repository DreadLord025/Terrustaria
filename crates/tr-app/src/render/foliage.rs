//! `TileDrawing.DrawTrees` (`TileDrawing.cs:8211-8485`): canopy and branch
//! sprites anchored to the transparent marker tiles of a tree, their
//! `GetWindCycle` sway (`TileDrawing.cs:7827-7853`), and the ambient leaf
//! gores of `TileDrawing.EmitTreeLeaves` (`TileDrawing.cs:7932-8045`).
//!
//! W4-g68: the leaf PHYSICS moved to the `GorePool` — every spawn goes
//! through `Gore.NewGore*` and `Gore_UpdateLeaf` (`Gore.cs:1158-1283`,
//! `tr_core::gore::GorePool::update_leaf`) ticks it in the `gores` phase
//! like every other gore. The old private `LeafGore`/`tick_leaves` pair
//! (a 400-cap Vec with its own fall/rest approximation) is retired.
//! RNG: the C# `TileDrawing` owns ONE `UnifiedRandom _rand` (`TileDrawing.cs:104`,
//! `:191`) that both the leaf/mushroom-light gates (`:7983`, `:8283`) and the
//! liquid-drip gate (`:7756`) step. The port unifies them on the App's
//! persistent `UnifiedRandom` stand-in (`tile_draw_rand`): `draw_tree_foliage`
//! (leaf + mushroom-light gates) and `emit_liquid_drops_area` (drip gate) both
//! take that one stream (c20045-c20057). The per-frame `FastRandom leaf_rng`
//! stays only for the other tile-draw rolls in `render/tiles.rs`. Separately,
//! the `Main.rand` draws (`EmitTreeLeaves`' hallowed `Next(0, 28)` at
//! `TileDrawing.cs:8038` and
//! every `NewGore` internal roll) ride the injected `UnifiedRandom main_rand` —
//! two streams, kept separate (the W4-d60 census precedent).
use crate::assets;
use glam::Vec2;
use tr_core::gore::GorePool;
use tr_core::lighting::{LightMap, LightStyle};
use tr_core::tiledata as td;
use tr_core::wind;
use tr_core::{tree, UnifiedRandom, World, TILE_PX};
use tr_render::SpriteRenderer;

/// `WorldGen.SolidTile(Tile)` (`WorldGen.cs:70717-70734`): the STRICT test —
/// a null tile counts solid; otherwise active, not framed off, solid, not a
/// solid-top, not a half brick, not sloped. `Main.tileSolid[192]` is `true` at
/// runtime (`Main.cs:10544`); the `tileSolid[192] = false` in the SmoothWorld
/// pass (`WorldGen.cs:16708`) is a worldgen-time temporary the later Piles
/// pass restores (`WorldGen.cs:19609`), so the living-leaf block is solid here
/// (the generated `TILE_SOLID` already has bit 192 set).
fn solid_tile(world: &World, tx: i32, ty: i32) -> bool {
    let Some(t) = world.tile(tx, ty) else {
        // `WorldGen.SolidTile(int i, int j)` (`WorldGen.cs:70872-70893`):
        // an in-bounds null `Main.tile[i, j]` returns true (`:70876-70878`);
        // an out-of-bounds index throws inside the `try`, the bare `catch`
        // swallows it and it falls through to `return false`. The dense port
        // grid has no in-bounds nulls, so `None` is out-of-bounds -> false.
        return world.in_bounds(tx, ty);
    };
    t.active()
        && !t.inactive()
        && td::TILE_SOLID.has(t.kind)
        && !td::TILE_SOLID_TOP.has(t.kind)
        && !t.half_brick()
        && t.slope() == 0
}

/// `TileDrawing.EmitLiquidDrops` (`TileDrawing.cs:7741-7825`): the drip
/// gores under vine tips / stalactites / shimmer candles — called from the
/// `TileDrawing.Draw` switch (`:693-699`, kinds 373/374/375/461/709, then
/// `continue`), NOT from `DrawTiles_EmitParticles` (the W4-d60 deferral
/// note; the g30 special-points driver records the cells, this is the
/// emission body). W4-g68 ports the unclaimed arm.
///
/// RNG census (the two-stream rule): the gate `Next(num * 2)` rides
/// `TileDrawing._rand` (`rand`); the `Gore.NewGore` internals ride
/// `Main.rand` (`main_rand`) — the C# call runs outside every SwapRandom
/// block (the update scopes are `Main.cs:18012-18086`; the draw path
/// `:65046-65081` runs outside them). The gate short-circuits: a wet tile
/// (`liquid != 0`) draws NOTHING.
///
/// `zone_corrupt`/`zone_crimson`/`zone_hallow` are the C#
/// `Main.SceneMetrics.Zone*` reads of the 461 shimmer-candle arm — the
/// caller passes the live scene metrics (three bools, not the whole
/// struct, so the witness fixtures stay small).
///
/// **WIRED (W4-g68 wiring wave)** at [`emit_liquid_drops_area`] — the
/// per-frame world pass in `frame/draw.rs` (the tile-cracks precedent),
/// NOT the G6-cached `draw_tiles` range. The C# call site is the
/// `TileDrawing.Draw` switch (`:698`); the g30 special-points driver's
/// `liquid_drop_cells` is the tile-pass-attach CONTRACT for the same
/// cells (UNION-CONTRACT-tilepass §5 d60 row, `task/W4-g31` tip
/// `c3027a38`): g30 records `(x, y, kind)` during the classify walk, this
/// body consumes them. Until the g-family lands on main the driver is
/// absent, so the live seam rescans the draw area itself — the same cells
/// the g30 registry would hold (kinds 373/374/375/461/709 are
/// non-solid, `Draw`'s `solidLayer: false` pass). When g30 lands, the
/// wiring wave swaps the rescan for the recorded cells; the emission
/// body and its RNG order are unchanged either way.
#[allow(clippy::too_many_arguments)]
pub(crate) fn emit_liquid_drops(
    world: &World,
    j: i32,
    i: i32,
    kind: u16,
    water_style: i32,
    zone_corrupt: bool,
    zone_crimson: bool,
    zone_hallow: bool,
    rand: &mut UnifiedRandom,
    main_rand: &mut UnifiedRandom,
    gore: &mut GorePool,
) {
    // `:7743-7755`: the frequency per emitter kind.
    let num: i32 = match kind {
        374 => 120,
        375 | 461 => 180,
        _ => 60,
    };
    // `:7756-7759`: the wet-tile refusal precedes the roll (no draw), then
    // the 1/(2*num) gate on `_rand` (`Next(num * 2)` — one stream step).
    let wet = world.tile(i, j).is_some_and(|t| t.liquid != 0);
    if wet || rand.next_max(num * 2) != 0 {
        return;
    }
    // `:7760-7776`: the anti-cluster box — the tile rect widened ±34 px in
    // X, −100/+300 in Y (Height = 400 from the −100 top); any live drip
    // gore intersecting it refuses the spawn (the strict XNA `Intersects`).
    let rect = (i * 16 - 34, j * 16 - 100, 16 + 68, 400);
    for k in 0..tr_core::gore::GORE_SLOTS {
        let g = gore.slot(k);
        if g.active
            && g.gore_type >= 0
            && (g.gore_type as usize) < tr_core::gore_id::GORE_COUNT
            && tr_core::gore_id::is_drip(g.gore_type as usize)
        {
            let b = (g.position.x as i32, g.position.y as i32, 16, 16);
            if rect.0 < b.0 + b.2 && rect.0 + rect.2 > b.0 && rect.1 < b.1 + b.3 && rect.1 + rect.3 > b.1 {
                return;
            }
        }
    }
    // `:7777-7822`: the drip type by water style, then the emitter overrides.
    let position = Vec2::new((i * 16) as f32, (j * 16) as f32);
    let mut drip_type = if water_style == 14 || water_style == 13 {
        706
    } else if water_style == 12 {
        1147
    } else if water_style > 1 {
        706 + water_style - 1
    } else {
        706
    };
    match kind {
        374 => drip_type = 716, // lava stalactite
        375 => drip_type = 717, // honey stalactite
        461 => {
            // The shimmer candle: biome-tinted (`:7803-7818`), the LAST
            // matching zone wins in C# order (corrupt → crimson → hallow).
            drip_type = 943;
            if zone_corrupt {
                drip_type = 1160;
            }
            if zone_crimson {
                drip_type = 1161;
            }
            if zone_hallow {
                drip_type = 1162;
            }
        }
        709 => drip_type = 1383, // the water candle
        _ => {}
    }
    // `:7823-7824`: `NewGore(position, default, type)` then the velocity
    // zeroing — the spawn's internal kick draws still fire.
    let n = gore.new_gore(main_rand, world, position, Vec2::ZERO, drip_type, 1.0);
    gore.slot_mut(n).velocity *= 0.0;
}

/// The W4-g68 wiring seam: the `TileDrawing.Draw` switch's drip arm
/// (`TileDrawing.cs:693-699`) as a per-frame world pass — the tile-cracks
/// precedent (`frame/draw.rs`, right after the cached tile range), so the
/// emission cadence is per-DRAW like the C#, never per-G6-rebuild, and the
/// `WorldFrameKey` stays untouched.
///
/// The C# walks `GetScreenDrawArea`'s padded `Draw` rect per call
/// (`TileDrawing.cs:509-511`: rows `firstTileY..lastTileY+4` exclusive,
/// cols `firstTileX-2..lastTileX+2` exclusive, area clamps 4 / max−4 at
/// `:6672-6709`). The port builds that same rect with the tile pass's own
/// [`crate::render::tile_pass::get_screen_draw_area`] +
/// [`crate::render::tile_pass::draw_loop_bounds`].
/// Row-major (y outer, x inner) like the C# loop, so the shared `_rand`
/// gate draws fire in the C#'s order.
///
/// The layer filter: the five drip kinds are non-solid (no
/// `Main.tileSolid` write, no `DrawTileInSolidLayer` row — `TileID.cs:219-231`
/// lists only 11/470/475/78/579), so they ride the `solidLayer: false`
/// `Draw` pass; the port's fused tile pass has no layer split, this scan
/// IS that pass's drip arm. `tile.active()` is the `:522` gate (the
/// actuated/inactive bit does NOT gate the C# emission — only `active()`).
///
/// RNG: `rand` is the App's PERSISTENT `UnifiedRandom` stand-in for
/// `TileDrawing._rand` (`TileDrawing.cs:104/:191`). C# steps that one stream
/// for the leaf/light gates and these drip gates alike; the foliage pass
/// (`draw_tree_foliage`) now takes the same object (c20045-c20057).
/// `main_rand` is the bare global `Main.rand` — the emission runs outside
/// every `SwapRandom` block (`Main.cs:18012-18086`; draw path `:65046-65081`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn emit_liquid_drops_area(
    world: &World,
    // A07-0075 / `TileDrawing.cs:501`: `GetScreenDrawArea(!Main.drawToScreen, ...)`.
    // `Main.drawToScreen = Lighting.UpdateEveryFrame` (`Main.cs:63436-63443`,
    // `Lighting.cs:77-87`) — true in Retro/Trippy at zoom<=1, where the 192 px
    // offscreen pad is OFF; Color/White keep the pad.
    draw_to_screen: bool,
    camera: Vec2,
    zoom: f32,
    screen: Vec2,
    // `Main.offScreenRange` (`TileDrawing.cs:6676`): 192 for the live frame,
    // 0 for `DrawCapture` (`Main.cs:58291-58292`, A07-0143).
    off_screen_range: i32,
    water_style: i32,
    zone_corrupt: bool,
    zone_crimson: bool,
    zone_hallow: bool,
    rand: &mut UnifiedRandom,
    main_rand: &mut UnifiedRandom,
    gore: &mut GorePool,
) {
    // J7-11/B2: the `Draw` loop's padded rect (`TileDrawing.cs:509-511`) on the
    // `GetScreenDrawArea` area (`:6672-6709`): X `first-2..last+2`, Y
    // `first..last+4`, exclusive — the same `draw_loop_bounds` the tile pass
    // walks (`render/tiles.rs:717`).
    let area = crate::render::tile_pass::get_screen_draw_area(
        !draw_to_screen,
        // B01: the view top-left (`Main.Camera.ScaledPosition`), not the centre.
        crate::render::tile_pass::screen_draw_origin(
            [camera.x, camera.y],
            zoom,
            [screen.x, screen.y],
        ),
        [screen.x / zoom, screen.y / zoom],
        off_screen_range,
        world.width,
        world.height,
        false,
        false,
    );
    let (x0, x1, y0, y1) = crate::render::tile_pass::draw_loop_bounds(&area);
    for ty in y0..y1 {
        for tx in x0..x1 {
            let Some(t) = world.tile(tx, ty) else {
                continue;
            };
            // `:522`: active tiles only; the switch arm (`:693-699`) is
            // the five drip kinds, then `continue` (no sprite here — the
            // tile itself draws in the cached range).
            if !t.active() || !matches!(t.kind, 373 | 374 | 375 | 461 | 709) {
                continue;
            }
            emit_liquid_drops(
                world,
                ty,
                tx,
                t.kind,
                water_style,
                zone_corrupt,
                zone_crimson,
                zone_hallow,
                rand,
                main_rand,
                gore,
            );
        }
    }
}

/// J7-1: the glowing-mushroom tree (`treeStyle == 14`, ground kind 70) light
/// arm. C# `TileDrawing.cs:8281-8297` (top), `:8333-8349` (branch L) and
/// `:8388-8404` (branch R) are identical:
/// `n = _rand.Next(28,42) * 0.005 + (270 - Main.mouseTextColor) / 1000`;
/// `AddLight(x, y, 0.1, 0.2 + n/2, 0.7 + n)` when `tile.color() == 0`, else
/// `WorldGen.paintColor(tile.color()) / 255` per channel.
///
/// The `_rand.Next(28,42)` fires on every DrawTrees pass (the arm is NOT inside
/// `EmitTreeLeaves`' `_isActiveAndNotPaused` gate); only the `AddLight` call
/// itself is gated on `!Main.gamePaused` (`Lighting.cs:163`).
#[allow(clippy::too_many_arguments)]
fn tree_marker_light(
    rng: &mut UnifiedRandom,
    x: i32,
    y: i32,
    paint: u8,
    style: usize,
    mouse_text_color: u8,
    emit_effects: bool,
    tree_lights: &mut Vec<tr_core::lighting::DynamicLight>,
) {
    if style != 14 {
        return;
    }
    let n = rng.next_range(28, 42) as f32 * 0.005
        + (270i32 - mouse_text_color as i32) as f32 / 1000.0;
    if !emit_effects {
        return;
    }
    let rgb = if paint == 0 {
        [0.1, 0.2 + n / 2.0, 0.7 + n]
    } else {
        tr_core::tile_light::paint_color(paint)
    };
    tree_lights.push(tr_core::lighting::DynamicLight { x, y, rgb });
}

/// The per-cell `tileLight` bytes the `CacheSpecialDraws_Part1` gate sees:
/// `Lighting.GetColor(x, y)` (`Lighting.cs:222-250`) then
/// `DrawTiles_GetLightOverride` (`TileDrawing.cs:6747-6812`). Of the override
/// arms only `fullbrightBlock()` (`:6749-6752`) can fire for the tree/palm
/// marker kinds; the type rewrites are keyed on 541/631/19/83/84/61/703/481-483.
fn marker_light_bytes(t: &tr_core::tile::Tile, raw: [f32; 3], brightness: f32) -> [u8; 4] {
    if t.fullbright_block() {
        return [255, 255, 255, 255];
    }
    let b = tr_render::quality_light::tile_light_bytes(raw, brightness);
    [b[0], b[1], b[2], 255]
}

/// `CacheSpecialDraws_Part1`'s `skipDraw` gate (`TileDrawing.cs:979-1001`,
/// `:4288-4291`) for a tree/palm marker cell: `skipDraw = !flag` returns
/// before the Tree switch, so a marker failing the `flag` / `IsVisible` test
/// is never added to `_specialPositions[Tree]` and `DrawTrees` neither draws
/// it nor runs `EmitTreeLeaves` / the `treeStyle == 14` light roll.
#[allow(clippy::too_many_arguments)]
fn marker_draw_gate(
    kind: u16,
    frame_y: i16,
    wall: u16,
    light: [u8; 4],
    glow_mask_id: i16,
    fullbright_wall: bool,
    invisible_block: bool,
    show_invisible_blocks: bool,
) -> bool {
    tr_render::animated_tiles::tile_draw_gate(
        kind,
        frame_y,
        wall,
        light,
        // `GetTileDrawData`'s `glowTexture` record (`TileDrawing.cs:6181-6185`):
        // the ash tree 634 is the only tree/palm marker kind that sets one.
        kind == 634,
        glow_mask_id,
        fullbright_wall,
        invisible_block,
        show_invisible_blocks,
        true,
    )
    .draw
}

/// `TileDrawing.DrawTrees` (`TileDrawing.cs:8211-8485`): canopy and branch sprites
/// anchored to the transparent marker tiles of a tree. `DrawTrees` walks only
/// `_specialPositions[Tree]`, which `CacheSpecialDraws_Part1` fills for the
/// cells the `Draw` loop visits (`TileDrawing.cs:509-511`, `:4292-4316`), after
/// the `flag` / `IsVisible` gate (`:979-1001`) — a marker failing it returns
/// at `:4288-4291` and never registers — so the scan rect is exactly the
/// draw-loop rect passed in — an 80x80 canopy's overhang is the renderer's
/// business, not an extra scan band. The sway is
/// `GetWindCycle(x, y, _treeWindCounter)` (`TileDrawing.cs:7827-7853`), skipped
/// when the marker tile sits in front of a wall (`flag`, line 8232), and every
/// top/branch rolls for an ambient leaf (`EmitTreeLeaves`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_tree_foliage(
    r: &mut SpriteRenderer,
    world: &World,
    lookups: &assets::Lookups,
    light: &LightMap,
    style: &LightStyle,
    anim_time: f32,
    wind: &tr_core::wind::Wind,
    tree_counter: f64,
    rng: &mut UnifiedRandom,
    main_rand: &mut UnifiedRandom,
    gore: &mut GorePool,
    // `TileDrawing._isActiveAndNotPaused` (`TileDrawing.cs:7934-7937`).
    emit_effects: bool,
    // `Main.mouseTextColor` (`TileDrawing.cs:8283`): the treeStyle-14 glow
    // pulse. J7-1.
    mouse_text_color: u8,
    // J7-1: the `DrawTrees` `Lighting.AddLight` sources, consumed by the next
    // frame's light compute (the engine's swap, `LightingEngine.cs:233`).
    tree_lights: &mut Vec<tr_core::lighting::DynamicLight>,
    // A07-0076: `TileDrawing._shouldShowInvisibleBlocks` = the live
    // `Main.ShouldShowInvisibleBlocksAndWalls()` (`TileDrawing.cs:384`), read
    // by `IsVisible` (`:1447-1451`) for echo-coated tree/palm markers.
    show_invisible_blocks: bool,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
) -> u32 {
    // `Lighting.AddLight` is skipped while paused (`Lighting.cs:163`) and the
    // engine keeps its last list, so only rebuild on a live frame.
    if emit_effects {
        tree_lights.clear();
    }
    // `x0..=x1` / `y0..=y1` is the `Draw` loop's padded rect (already
    // `GetScreenDrawArea` + draw-loop padding); the C# marker set is registered
    // over exactly that domain, so no further widening (B3/F3).
    let fx0 = x0.max(0);
    let fx1 = x1.min(world.width - 1);
    let fy0 = y0.max(0);
    let fy1 = y1.min(world.height - 1);
    // `CacheSpecialDraws_Part1`'s `skipDraw = !flag` gate (`TileDrawing.cs:
    // 979-1001`, `:4288-4291`) per marker cell: the visible light test runs
    // on `Lighting.GetColor` bytes (`Lighting.cs:222-250`) after
    // `DrawTiles_GetLightOverride` (`TileDrawing.cs:6747-6812`). The echo
    // sight flag is `_shouldShowInvisibleBlocks` (`TileDrawing.cs:384`,
    // `IsVisible` `:1447-1451`) — the live per-frame value threaded from
    // `frame/draw.rs` through `draw_tiles::show_invisible_blocks` (A07-0076).
    let marker_draws = |t: &tr_core::tile::Tile, tx: i32, ty: i32| {
        marker_draw_gate(
            t.kind,
            t.frame_y,
            t.wall,
            marker_light_bytes(t, light.get(tx, ty), style.brightness),
            tr_core::glowmask::tile_glow_mask(t.kind),
            world.fullbright_wall(tx, ty),
            world.invisible_block(tx, ty),
            show_invisible_blocks,
        )
    };
    let mut quads = 0;
    for ty in fy0..=fy1 {
        for tx in fx0..=fx1 {
            let Some(t) = world.tile(tx, ty) else {
                continue;
            };
            if !t.active() {
                continue;
            }
            // Palm canopy (`TileDrawing.cs:8434-8479`): kind 323 frameX 88..=132
            // draws only the top canopy — no generic arms, no branch sprite.
            if t.kind == 323 && (88..=132).contains(&t.frame_x) {
                // `CacheSpecialDraws_Part1` returns before the Tree switch
                // when `skipDraw` is set (`TileDrawing.cs:4288-4291`).
                if !marker_draws(t, tx, ty) {
                    continue;
                }
                let biome = tr_core::drawdata::palm_tree_biome(world, tx, ty);
                let Some(palm) = palm_canopy_data(biome, t.frame_x) else {
                    continue;
                };
                let Some(uv) =
                    lookups.foliage_uv(palm.style, true, palm.src_x, palm.src_y, palm.w, palm.h)
                else {
                    continue;
                };
                // J7-6: `TileDrawing.cs:8474-8477` fullbright palm canopy.
                let color = if t.fullbright_block() {
                    [1.0, 1.0, 1.0, 1.0]
                } else {
                    let c = style.shade(light.get(tx, ty), tx, ty, anim_time);
                    [c[0], c[1], c[2], 1.0]
                };
                // `bool flag = tile.wall > 0` (`TileDrawing.cs:8232`).
                let cycle = if t.wall > 0 {
                    0.0
                } else {
                    wind.cycle(tx, ty, tree_counter)
                };
                let (pos, rot, origin) = palm_placement(
                    tx as f32 * TILE_PX,
                    ty as f32 * TILE_PX,
                    t.frame_y as i32,
                    palm.w as f32,
                    palm.h as f32,
                    palm.x_off as f32,
                    palm.y_off as f32,
                    cycle,
                );
                // J7-4: `GetTreeTopTexture(..., paint)` — the paint column.
                r.push_sprite_origin_rot_paint(
                    pos,
                    [palm.w as f32, palm.h as f32],
                    uv,
                    color,
                    rot,
                    origin,
                    t.paint(),
                );
                quads += 1;
                continue;
            }
            if !tree::is_tree(t.kind) {
                continue;
            }
            let Some(part) = tree::TreePart::marker(t.frame_x, t.frame_y) else {
                continue;
            };
            // Same `skipDraw` gate for the tree markers: an unlit marker is
            // not in `_specialPositions[Tree]` (`TileDrawing.cs:979-1001`).
            if !marker_draws(t, tx, ty) {
                continue;
            }
            let Some(f) = tree::foliage_at(world, tx, ty, part, t.frame_y, t.kind) else {
                continue;
            };
            // J7-6: `TileDrawing.cs:8309-8312` (and the branch twins):
            // `fullbrightBlock()` repaints the canopy/palm white.
            let color = if t.fullbright_block() {
                [1.0, 1.0, 1.0, 1.0]
            } else {
                let c = style.shade(light.get(tx, ty), tx, ty, anim_time);
                [c[0], c[1], c[2], 1.0]
            };
            let px = tx as f32 * TILE_PX;
            let py = ty as f32 * TILE_PX;
            // `bool flag = tile.wall > 0` (`TileDrawing.cs:8232`): a tree in
            // front of a wall does not sway.
            let cycle = if t.wall > 0 {
                0.0
            } else {
                wind.cycle(tx, ty, tree_counter)
            };
            match part {
                tree::TreePart::Top => {
                    // J7-1/J7-2/J7-10: the leaf roll and the treeStyle-14
                    // light run BEFORE the texture fetch (`TileDrawing.cs:
                    // 8280/8283` vs `:8299`).
                    emit_tree_leaves(
                        world, wind, tx, ty, tx, rng, main_rand, gore, emit_effects,
                    );
                    tree_marker_light(
                        rng, tx, ty, t.paint(), f.style, mouse_text_color, emit_effects,
                        tree_lights,
                    );
                    let sx = f.frame as i32 * (f.top_w as i32 + 2);
                    if let Some(uv) =
                        lookups.foliage_uv(f.style, true, sx, 0, f.top_w as u32, f.top_h as u32)
                    {
                        // `TileDrawing.cs:8300-8320`: the top leans right with
                        // the sway, sinks by its magnitude, and rotates about
                        // the trunk anchor by `cycle * 0.08`.
                        let (pos, rot) = top_placement(px, py, cycle, f.top_w, f.top_h);
                        let origin = [f.top_w * 0.5, f.top_h];
                        r.push_sprite_origin_rot_paint(
                            pos,
                            [f.top_w, f.top_h],
                            uv,
                            color,
                            rot,
                            origin,
                            t.paint(),
                        );
                        quads += 1;
                        // J7-3: ash trees draw `GlowMask[316]` over the top
                        // (`TileDrawing.cs:8314-8319`).
                        if t.kind == 634 {
                            if let Some(g) = lookups.glow_uv(
                                "Glow_316",
                                sx,
                                0,
                                f.top_w as u32,
                                f.top_h as u32,
                            ) {
                                r.push_sprite_origin_rot(
                                    pos,
                                    [f.top_w, f.top_h],
                                    g,
                                    [1.0, 1.0, 1.0, 1.0],
                                    rot,
                                    origin,
                                );
                                quads += 1;
                            }
                        }
                    }
                }
                tree::TreePart::BranchLeft => {
                    // J7-1/2/10: roll + light before the texture fetch
                    // (`TileDrawing.cs:8332/8335` vs `:8351`).
                    emit_tree_leaves(
                        world, wind, tx, ty, tx + 1, rng, main_rand, gore, emit_effects,
                    );
                    tree_marker_light(
                        rng, tx, ty, t.paint(), f.style, mouse_text_color, emit_effects,
                        tree_lights,
                    );
                    let sy = f.frame as i32 * 42;
                    if let Some(uv) = lookups.foliage_uv(f.style, false, 0, sy, 40, 40) {
                        // `TileDrawing.cs:8352-8368` (frameX == 44): the branch
                        // leans away from the trunk for positive sway and
                        // rotates about its trunk-side anchor by
                        // `cycle * 0.06`.
                        let (pos, rot) = branch_placement(part, px, py, cycle);
                        let origin = [40.0, 24.0];
                        r.push_sprite_origin_rot_paint(
                            pos,
                            [40.0, 40.0],
                            uv,
                            color,
                            rot,
                            origin,
                            t.paint(),
                        );
                        quads += 1;
                        // J7-3: `GlowMask[317]` over the branch
                        // (`TileDrawing.cs:8369-8374`).
                        if t.kind == 634 {
                            if let Some(g) = lookups.glow_uv("Glow_317", 0, sy, 40, 40) {
                                r.push_sprite_origin_rot(
                                    pos,
                                    [40.0, 40.0],
                                    g,
                                    [1.0, 1.0, 1.0, 1.0],
                                    rot,
                                    origin,
                                );
                                quads += 1;
                            }
                        }
                    }
                }
                tree::TreePart::BranchRight => {
                    // J7-1/2/10: roll + light before the texture fetch
                    // (`TileDrawing.cs:8387/8390` vs `:8406`).
                    emit_tree_leaves(
                        world, wind, tx, ty, tx - 1, rng, main_rand, gore, emit_effects,
                    );
                    tree_marker_light(
                        rng, tx, ty, t.paint(), f.style, mouse_text_color, emit_effects,
                        tree_lights,
                    );
                    let sy = f.frame as i32 * 42;
                    if let Some(uv) = lookups.foliage_uv(f.style, false, 42, sy, 40, 40) {
                        // `TileDrawing.cs:8407-8423` (frameX == 66): mirrored —
                        // the branch leans left for negative sway, origin on
                        // its left edge.
                        let (pos, rot) = branch_placement(part, px, py, cycle);
                        let origin = [0.0, 30.0];
                        r.push_sprite_origin_rot_paint(
                            pos,
                            [40.0, 40.0],
                            uv,
                            color,
                            rot,
                            origin,
                            t.paint(),
                        );
                        quads += 1;
                        // J7-3: `GlowMask[317]` over the branch
                        // (`TileDrawing.cs:8424-8429`).
                        if t.kind == 634 {
                            if let Some(g) = lookups.glow_uv("Glow_317", 42, sy, 40, 40) {
                                r.push_sprite_origin_rot(
                                    pos,
                                    [40.0, 40.0],
                                    g,
                                    [1.0, 1.0, 1.0, 1.0],
                                    rot,
                                    origin,
                                );
                                quads += 1;
                            }
                        }
                    }
                }
            }
        }
    }
    quads
}

/// `TileDrawing.EmitTreeLeaves` (`TileDrawing.cs:7932-8045`): the per-part roll
/// for one ambient leaf. `(tile_x, tile_y)` is the tree-part marker,
/// `grass_x` the trunk column (`x`, `x+1` for a frameX-44 branch and `x-1` for
/// a frameX-66 branch); the grass row is the ground tile the marker kind's
/// `Get*TreeFoliageData` walk found (`WorldGen.cs:63391-63651`). W4-g68: the
/// spawn goes straight into the gore pool via `NewGoreDirect` — the
/// `RandomVector2` velocity argument is discarded by the SpecialAI-3 leaf init
/// (`Gore.cs:1465-1476`) but its two `Main.rand` draws still fire (argument
/// evaluation order).
#[allow(clippy::too_many_arguments)]
fn emit_tree_leaves(
    world: &World,
    wind: &tr_core::wind::Wind,
    tile_x: i32,
    tile_y: i32,
    grass_x: i32,
    rng: &mut UnifiedRandom,
    main_rand: &mut UnifiedRandom,
    gore: &mut GorePool,
    emit_effects: bool,
) {
    if !emit_effects {
        // `TileDrawing.cs:7934-7937`: `_isActiveAndNotPaused`.
        return;
    }
    let Some(marker) = world.tile(tile_x, tile_y) else {
        return;
    };
    if marker.liquid > 0 {
        // `TileDrawing.cs:7940-7943`.
        return;
    }
    // `WorldGen.GetTreeLeaf` (`WorldGen.cs:29685-29900`) over the ground tile
    // of the marker kind's 100-tile `Get*TreeFoliageData` walk (c2130: the
    // gem/vanity trees accept stone/moss and raw grass, not just the common
    // set).
    let Some(ground) = ground_tile(world, grass_x, tile_y, marker.kind) else {
        return;
    };
    // J7-5: `GetTreeLeaf(tilePosX, ...)` → `WorldGen.cs:29775 x % 3` uses the
    // MARKER column, not the trunk column the leaf spawn shifts by.
    let (_, pass_style) =
        tree_leaf_pass_style(world, marker.kind, marker.frame_x, marker.frame_y, ground, tile_x);
    // `TileDrawing.cs:7945-7967`: mushroom/boreal/ash trees and unknown styles
    // never shed ambient leaves; hallowed trees (917-925, 1113-1121) shed half
    // as often.
    let hallowed = matches!(pass_style, 917..=925 | 1113..=1121);
    if pass_style == -1 || matches!(pass_style, 912 | 913 | 1278) {
        return;
    }
    // `TileDrawing.cs:7968-7986`: the frequency chain.
    let branch = tile_x != grass_x;
    let mut frequency = wind::leaf_frequency(wind.speed_current);
    if hallowed {
        frequency /= 2;
    }
    if !wind.blows_at_height(tile_y) {
        frequency = 10000;
    }
    if branch {
        frequency *= 3;
    }
    if rng.next_range(0, frequency) != 0 {
        return;
    }
    // The spawn point (`TileDrawing.cs:7987-8040`).
    let mut pos = Vec2::new(tile_x as f32 * 16.0 + 8.0, tile_y as f32 * 16.0 + 8.0);
    if branch {
        pos.x += (tile_x - grass_x) as f32 * 12.0;
        let variant = match marker.frame_y {
            220 => 1,
            242 => 2,
            _ => 0,
        };
        if marker.frame_x == 66 {
            pos += match variant {
                1 => Vec2::new(0.0, -6.0),
                2 => Vec2::new(0.0, 8.0),
                _ => Vec2::new(0.0, -6.0),
            };
        } else {
            pos += match variant {
                1 => Vec2::new(2.0, -6.0),
                2 => Vec2::new(6.0, -6.0),
                _ => Vec2::new(0.0, 4.0),
            };
        }
    } else {
        pos += Vec2::new(-16.0, -16.0);
        if hallowed {
            // `Main.rand.Next(0, 28) * 4` (`TileDrawing.cs:8038`) — Main.rand,
            // NOT `_rand` (the two-stream census).
            pos.y -= main_rand.next_range(0, 28) as f32 * 4.0;
        }
    }
    // `if (!WorldGen.SolidTile(vector.ToTileCoordinates()))` — the strict
    // test (`WorldGen.cs:70872-70893`), `(int)x >> 4` tile coordinates
    // (`Utils.cs:1891-1895`).
    let tx = (pos.x as i32) >> 4;
    let ty = (pos.y as i32) >> 4;
    if !solid_tile(world, tx, ty) {
        // `Gore.NewGoreDirect(vector, Utils.RandomVector2(Main.rand, -2, 2),
        // passStyle, 0.7f + Main.rand.NextFloat() * 0.6f)` (`:8043`): the
        // argument draws fire in order — velocity X, velocity Y, then the
        // scale roll — before `NewGore`'s own internals.
        let num3 = 2.0_f32;
        let vel = Vec2::new(
            (num3 - -num3) * main_rand.next_float() + -num3,
            (num3 - -num3) * main_rand.next_float() + -num3,
        );
        let scale = 0.7 + main_rand.next_float() * 0.6;
        let n = gore.new_gore_direct(main_rand, world, pos, vel, pass_style, scale);
        gore.slot_mut(n).frame.current_column = marker.paint();
    }
}

/// The `WorldGen.Get*TreeFoliageData` downward walk: the first cell the marker
/// kind's own ground test accepts, 100 cells down the grass column. The forest
/// tree uses the common-ground switch (`GetCommonTreeFoliageData`,
/// `WorldGen.cs:63496-63651`); the variants their probes — `GemTreeGroundTest`
/// (`:63465`: `Conversion.Stone` / `Conversion.Moss`), raw `Conversion.Grass`
/// (`:63430`, no 23/199 grow-test exclusion and no `active()` gate — the F550
/// foliage-probe shape) and `tile.type == 633` (`:63406`). Every other cell
/// (trunk, herb, torch, foreign block) keeps the walk going; a null cell
/// returns `None` (`return false`).
fn ground_tile(world: &World, x: i32, y: i32, top_kind: u16) -> Option<u16> {
    let variant = tree::TreeVariant::of(top_kind);
    for dy in 0..100 {
        let t = world.tile(x, y + dy)?;
        let hit = match variant {
            Some(tree::TreeVariant::Gem) => tree::TreeVariant::Gem.ground_valid(t.kind as i32),
            Some(tree::TreeVariant::Vanity) => td::SET_GRASS.has(t.kind),
            Some(tree::TreeVariant::Ash) => t.kind == 633,
            _ => tree::is_common_ground(t.kind),
        };
        if hit {
            return Some(t.kind);
        }
    }
    None
}

/// `TileDrawing.cs:8434-8479`: the Palm canopy frame — the top sheet style, its
/// source rect (column from `frameX`, row from the biome) and size.
struct PalmCanopy {
    style: usize,
    src_x: i32,
    src_y: i32,
    w: u32,
    h: u32,
    x_off: i32,
    y_off: i32,
}

/// `TileDrawing.cs:8436-8461`: frameX 110 => column 1, 132 => 2, else 0; normal
/// palms (biome 0..=3) use style 15 / 80x80 / row `biome * 82` / offset 32,0;
/// Oasis palms (biome 4..=7) style 21 / 114x98 / row `(biome - 4) * 98` / 48,2.
/// Source X is `column * (width + 2)`. `None` outside the eight biomes.
fn palm_canopy_data(biome: i32, frame_x: i16) -> Option<PalmCanopy> {
    if !(0..=7).contains(&biome) {
        return None;
    }
    let column = match frame_x {
        110 => 1,
        132 => 2,
        _ => 0,
    };
    let (style, w, h, src_y, x_off, y_off) = if biome >= 4 {
        (21, 114, 98, (biome - 4) * 98, 48, 2)
    } else {
        (15, 80, 80, biome * 82, 32, 0)
    };
    Some(PalmCanopy {
        style,
        src_x: column * (w + 2),
        src_y,
        w: w as u32,
        h: h as u32,
        x_off,
        y_off,
    })
}

/// `TileDrawing.cs:8465-8478`: the canopy is drawn with `position` =
/// `(x*16 - xOff + frameY + w/2, y*16 + 16 + yOff)` and origin `(w/2, h)`, so
/// the unrotated top-left is `(x*16 - xOff + frameY, y*16 + 16 + yOff - h)`.
/// The sway adds `cycle*2` to X and `|cycle|*2` to Y and rotates
/// `cycle * 0.08`. Returns `(top_left, rotation, origin)`.
#[allow(clippy::too_many_arguments)]
fn palm_placement(
    px: f32,
    py: f32,
    frame_y: i32,
    w: f32,
    h: f32,
    x_off: f32,
    y_off: f32,
    cycle: f32,
) -> ([f32; 2], f32, [f32; 2]) {
    let pos = [
        px - x_off + frame_y as f32 + cycle * 2.0,
        py + 16.0 + y_off - h + cycle.abs() * 2.0,
    ];
    (pos, cycle * 0.08, [w * 0.5, h])
}

/// `TileDrawing.cs:8300-8320` (the `frameX == 22` top arm): the canopy centre
/// sits at `px + 8 - top_w/2 + cycle*2`, sinks by `py + 16 - top_h +
/// abs(cycle)*2`, and rotates `cycle * 0.08`. Returns `(position, rotation)`.
fn top_placement(px: f32, py: f32, cycle: f32, top_w: f32, top_h: f32) -> ([f32; 2], f32) {
    let pos = [
        px + 8.0 - top_w * 0.5 + cycle * 2.0,
        py + 16.0 - top_h + cycle.abs() * 2.0,
    ];
    let rot = cycle * 0.08;
    (pos, rot)
}

/// `TileDrawing.cs:8352-8368` (frameX == 44) and `:8407-8423` (frameX == 66):
/// the branch position starts at `(x*16 + 16, y*16 + 12)` (left) or
/// `(x*16, y*16 + 18)` (right, drawn at 40x40 from origin `(0, 30)`, which the
/// port folds into the same `py - 12` anchor); `X += num12` only when it leans
/// toward the trunk (`:8358-8361` left-positive, `:8413-8416` right-negative),
/// then `X ±= |num12| * 2` (`:8362` / `:8417`), rotating `num12 * num4`
/// (`cycle * 0.06`). Returns `(position, rotation)`.
fn branch_placement(part: tree::TreePart, px: f32, py: f32, cycle: f32) -> ([f32; 2], f32) {
    let mut pos = match part {
        tree::TreePart::BranchLeft => [px - 24.0, py - 12.0],
        tree::TreePart::BranchRight => [px, py - 12.0],
        _ => panic!("Invalid tree part for branch_placement: {part:?}"),
    };
    match part {
        tree::TreePart::BranchLeft => {
            if cycle > 0.0 {
                pos[0] += cycle;
            }
            pos[0] += cycle.abs() * 2.0;
        }
        tree::TreePart::BranchRight => {
            if cycle < 0.0 {
                pos[0] += cycle;
            }
            pos[0] -= cycle.abs() * 2.0;
        }
        _ => unreachable!(),
    }
    let rot = cycle * 0.06;
    (pos, rot)
}

/// `WorldGen.GetTreeLeaf` (`WorldGen.cs:29685-29900`): the leaf-gore style of
/// the tree marker over its ground tile. Delegates to the canonical port
/// [`tr_core::tree::tree_leaf`] so BOTH hallow arms stay in one place — the
/// style-3/19 table (`917 + …`, `:29771-29813`) and the `GetHollowTreeFoliageStyle
/// == 20` table (`1113 + …, :29814-29896`). `x` is the MARKER column (the C#
/// `i % 3` / `i % 6`); `frame_x` feeds the marker gate there.
fn tree_leaf_pass_style(
    world: &World,
    top_kind: u16,
    frame_x: i16,
    frame_y: i16,
    ground: u16,
    x: i32,
) -> (i32, i32) {
    let (frame, pass_style, _height_add) =
        tree::tree_leaf(world, x, top_kind, frame_x, frame_y, ground);
    (frame, pass_style)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f32 = 1e-4;

    /// J7-1: the glowing-mushroom (`treeStyle == 14`) marker light
    /// (`TileDrawing.cs:8281-8297`): `n = _rand.Next(28,42)*0.005 +
    /// (270 - mouseTextColor)/1000`, `AddLight(x,y,0.1,0.2+n/2,0.7+n)` for an
    /// unpainted tile, `WorldGen.paintColor` bytes/255 otherwise. The `_rand`
    /// roll always fires; `AddLight` only while not paused.
    #[test]
    fn the_mushroom_tree_marker_emits_add_light() {
        // A non-mushroom style neither rolls nor lights.
        let mut rng = UnifiedRandom::new(7);
        let ref_rng = UnifiedRandom::new(7);
        let mut lights = Vec::new();
        tree_marker_light(&mut rng, 10, 20, 0, 13, 225, true, &mut lights);
        assert!(lights.is_empty());
        assert_eq!(rng, ref_rng, "style != 14 draws nothing from _rand");

        // Style 14, unpainted, live: the light lands on the marker cell.
        let mut rng = UnifiedRandom::new(7);
        let mut ref_rng = UnifiedRandom::new(7);
        let n = ref_rng.next_range(28, 42) as f32 * 0.005 + (270.0 - 225.0) / 1000.0;
        let mut lights = Vec::new();
        tree_marker_light(&mut rng, 10, 20, 0, 14, 225, true, &mut lights);
        assert_eq!(rng, ref_rng, "one `_rand.Next(28, 42)` draw");
        assert_eq!(lights.len(), 1);
        let l = lights[0];
        assert_eq!((l.x, l.y), (10, 20));
        assert!((l.rgb[0] - 0.1).abs() < EPS, "{:?}", l.rgb);
        assert!((l.rgb[1] - (0.2 + n / 2.0)).abs() < EPS, "{:?}", l.rgb);
        assert!((l.rgb[2] - (0.7 + n)).abs() < EPS, "{:?}", l.rgb);

        // Painted: `WorldGen.paintColor(1)` = red (255,0,0)/255.
        let mut rng = UnifiedRandom::new(7);
        let mut lights = Vec::new();
        tree_marker_light(&mut rng, 1, 2, 1, 14, 225, true, &mut lights);
        assert_eq!(lights.len(), 1);
        assert_eq!(lights[0].rgb, [1.0, 0.0, 0.0]);

        // Paused: `AddLight` is skipped (`Lighting.cs:163`) but the roll still
        // advances `_rand` (DrawTrees is not inside the emit gate).
        let mut rng = UnifiedRandom::new(7);
        let mut ref_rng = UnifiedRandom::new(7);
        let _ = ref_rng.next_range(28, 42);
        let mut lights = Vec::new();
        tree_marker_light(&mut rng, 1, 2, 0, 14, 225, false, &mut lights);
        assert!(lights.is_empty());
        assert_eq!(rng, ref_rng);
    }

    /// `WorldGen.GetGemTreeFoliageData` / `GetVanityTreeFoliageData` /
    /// `GetAshTreeFoliageData` (`WorldGen.cs:63391-63494`): the style, canopy
    /// size, and the ground each variant accepts.
    #[test]
    fn variant_foliage_styles_match_worldgen() {
        let matches = [
            (583, (22, 116.0, 96.0)),
            (584, (23, 116.0, 96.0)),
            (585, (24, 116.0, 96.0)),
            (586, (25, 116.0, 96.0)),
            (587, (26, 116.0, 96.0)),
            (588, (27, 116.0, 96.0)),
            (589, (28, 116.0, 96.0)),
            (596, (29, 118.0, 96.0)),
            (616, (30, 118.0, 96.0)),
            (634, (31, 116.0, 96.0)),
        ];
        for &(kind, (style, top_w, top_h)) in &matches {
            // `GemTreeGroundTest` accepts stone/moss, `VanityTreeGroundTest`
            // grass, `AshTreeGroundTest` only ash.
            let ground = match kind {
                583..=589 => 1,
                634 => 633,
                _ => 2,
            };
            let f = tree::Foliage::for_ground(kind, ground, 198).unwrap();
            assert_eq!(
                (f.style, f.top_w, f.top_h),
                (style, top_w, top_h),
                "kind {kind}"
            );
        }

        // Invalid variant -> None
        assert!(tree::Foliage::for_ground(596, 70, 198).is_none());
        assert!(tree::Foliage::for_ground(634, 70, 198).is_none());
        assert!(tree::Foliage::for_ground(583, 70, 198).is_none());

        // Common -> Some
        let common = tree::Foliage::for_ground(5, 2, 198).unwrap();
        assert_eq!(common.style, 0);
    }

    /// `TileDrawing.cs:8300-8320` (the `frameX == 22` top arm): the canopy
    /// centre sits at `px + 8 - top_w/2 + cycle*2`, sinks by
    /// `py + 16 - top_h + abs(cycle)*2`, and rotates `cycle * 0.08`.
    #[test]
    fn top_placement_leans_right_and_sinks_with_the_sway() {
        let (pos, rot) = super::top_placement(32.0, 64.0, 0.25, 114.0, 96.0);
        assert!((pos[0] - (32.0 + 8.0 - 57.0 + 0.5)).abs() < EPS);
        assert!((pos[1] - (64.0 + 16.0 - 96.0 + 0.5)).abs() < EPS);
        assert!((rot - 0.25 * 0.08).abs() < EPS);

        // A negative cycle shifts left and still *sinks* (abs on Y).
        let (pos, rot) = super::top_placement(32.0, 64.0, -0.5, 80.0, 140.0);
        assert!((pos[0] - (32.0 + 8.0 - 40.0 - 1.0)).abs() < EPS);
        assert!((pos[1] - (64.0 + 16.0 - 140.0 + 1.0)).abs() < EPS);
        assert!((rot - -0.5 * 0.08).abs() < EPS);

        // No wind, no offset; zero cycle is the vertical rest pose. The
        // top-left still carries the `position - origin` fold of
        // `x*16+8, y*16+16` with origin `(top_w/2, top_h)`.
        let (pos, rot) = super::top_placement(0.0, 0.0, 0.0, 80.0, 80.0);
        assert!((pos[0] - (0.0 + 8.0 - 40.0)).abs() < EPS);
        assert!((pos[1] - (0.0 + 16.0 - 80.0)).abs() < EPS);
        assert!(rot.abs() < EPS);
    }

    /// `TileDrawing.cs:8352-8368` (frameX == 44) and `:8407-8423` (frameX ==
    /// 66): both branch arms rotate about their trunk-side anchor by
    /// `cycle * 0.06`.
    #[test]
    fn branch_rotations_are_cycle_times_point_06() {
        for cycle in [-0.75, -0.1, 0.0, 0.2, 1.5] {
            let (_, rot_l) = super::branch_placement(tree::TreePart::BranchLeft, 48.0, 96.0, cycle);
            let (_, rot_r) =
                super::branch_placement(tree::TreePart::BranchRight, 48.0, 96.0, cycle);
            assert!((rot_l - cycle * 0.06).abs() < EPS);
            assert!((rot_r - cycle * 0.06).abs() < EPS);
        }
    }

    /// The branch placements shift X by the sway, mirrored per side
    /// (`TileDrawing.cs:8352-8368` / `:8407-8423`).
    #[test]
    fn branch_positions_sway_mirrored_per_side() {
        // Left branch anchored at `px - 24, py - 12`; positive sway shifts the
        // branch right (toward the trunk) by `cycle`, plus `abs(cycle)*2`
        // applied whatever the sign (`TileDrawing.cs:8358-8362`).
        let (pos, _) = super::branch_placement(tree::TreePart::BranchLeft, 48.0, 96.0, 0.5);
        assert!((pos[0] - (48.0 - 24.0 + 0.5 + 1.0)).abs() < EPS);
        assert!((pos[1] - 84.0).abs() < EPS);
        // Negative sway: no direction term, only the magnitude push.
        let (pos, _) = super::branch_placement(tree::TreePart::BranchLeft, 48.0, 96.0, -0.5);
        assert!((pos[0] - (48.0 - 24.0 + 1.0)).abs() < EPS);

        // Right branch anchored at `px, py - 12`, mirrored.
        let (pos, _) = super::branch_placement(tree::TreePart::BranchRight, 48.0, 96.0, 0.5);
        assert!((pos[0] - (48.0 - 1.0)).abs() < EPS);
        let (pos, _) = super::branch_placement(tree::TreePart::BranchRight, 48.0, 96.0, -0.5);
        assert!((pos[0] - (48.0 - 0.5 - 1.0)).abs() < EPS);
        assert!((pos[1] - 84.0).abs() < EPS);
    }

    /// `TileDrawing.cs:8434-8479`: Palm canopy parameters.
    /// Normal Palm (biome 0..3): style 15, 80x80, source row biome*82, offsets 32/0.
    /// Oasis Palm (biome 4..7): style 21, 114x98, source row (biome-4)*98, offsets 48/2.
    #[test]
    fn palm_canopy_data_maps_biome_to_style_size_row_offsets() {
        // Normal palms
        let d = super::palm_canopy_data(0, 88).unwrap();
        assert_eq!(
            (d.style, d.w, d.h, d.src_y, d.x_off, d.y_off),
            (15, 80, 80, 0, 32, 0)
        );
        let d = super::palm_canopy_data(3, 88).unwrap();
        assert_eq!(
            (d.style, d.w, d.h, d.src_y, d.x_off, d.y_off),
            (15, 80, 80, 3 * 82, 32, 0)
        );
        // Oasis palms
        let d = super::palm_canopy_data(4, 88).unwrap();
        assert_eq!(
            (d.style, d.w, d.h, d.src_y, d.x_off, d.y_off),
            (21, 114, 98, 0, 48, 2)
        );
        let d = super::palm_canopy_data(7, 88).unwrap();
        assert_eq!(
            (d.style, d.w, d.h, d.src_y, d.x_off, d.y_off),
            (21, 114, 98, 3 * 98, 48, 2)
        );
        // Invalid biome returns None
        assert!(super::palm_canopy_data(-1, 88).is_none());
        assert!(super::palm_canopy_data(8, 88).is_none());
    }

    /// FrameX 88 => column 0, 110 => 1, 132 => 2; others 0.
    #[test]
    fn palm_canopy_column_from_frame_x() {
        assert_eq!(super::palm_canopy_data(0, 88).unwrap().src_x, 0);
        assert_eq!(super::palm_canopy_data(0, 110).unwrap().src_x, 1 * (80 + 2));
        assert_eq!(super::palm_canopy_data(0, 132).unwrap().src_x, 2 * (80 + 2));
        assert_eq!(super::palm_canopy_data(0, 100).unwrap().src_x, 0);
        // Oasis uses 114 width
        assert_eq!(
            super::palm_canopy_data(4, 110).unwrap().src_x,
            1 * (114 + 2)
        );
    }

    /// Palm placement (`TileDrawing.cs:8465-8478`): the drawn position is
    /// `(x*16 - xOff + frameY + w/2, y*16 + 16 + yOff)` with origin `(w/2, h)`,
    /// so the unrotated top-left is `(x*16 - xOff + frameY, y*16 + 16 + yOff - h)`;
    /// the sway adds `cycle*2` to X, `|cycle|*2` to Y and rotates `cycle * 0.08`.
    #[test]
    fn palm_placement_matches_csharp_formula() {
        // Biome 0 (normal), frameY = 0, cycle = 0.
        let (pos, rot, origin) =
            super::palm_placement(10.0 * 16.0, 20.0 * 16.0, 0, 80.0, 80.0, 32.0, 0.0, 0.0);
        assert!((pos[0] - (160.0 - 32.0)).abs() < EPS);
        assert!((pos[1] - (320.0 + 16.0 - 80.0)).abs() < EPS);
        assert!(rot.abs() < EPS);
        assert_eq!(origin, [40.0, 80.0]);

        // cycle = 1.0: X += 2, Y += 2, rot = 0.08.
        let (pos, rot, _) =
            super::palm_placement(10.0 * 16.0, 20.0 * 16.0, 0, 80.0, 80.0, 32.0, 0.0, 1.0);
        assert!((pos[0] - (160.0 - 32.0 + 2.0)).abs() < EPS);
        assert!((pos[1] - (320.0 + 16.0 - 80.0 + 2.0)).abs() < EPS);
        assert!((rot - 0.08).abs() < EPS);

        // cycle = -1.0: X -= 2, Y += 2 (abs), rot = -0.08.
        let (pos, rot, _) =
            super::palm_placement(10.0 * 16.0, 20.0 * 16.0, 0, 80.0, 80.0, 32.0, 0.0, -1.0);
        assert!((pos[0] - (160.0 - 32.0 - 2.0)).abs() < EPS);
        assert!((pos[1] - (320.0 + 16.0 - 80.0 + 2.0)).abs() < EPS);
        assert!((rot - -0.08).abs() < EPS);

        // frameY shifts X by its own value (`position4.X` gets `frameY2`).
        let (pos, _, _) =
            super::palm_placement(10.0 * 16.0, 20.0 * 16.0, 22, 80.0, 80.0, 32.0, 0.0, 0.0);
        assert!((pos[0] - (160.0 - 32.0 + 22.0)).abs() < EPS);

        // Oasis (biome 4): 114x98, offsets 48/2.
        let (pos, rot, origin) =
            super::palm_placement(10.0 * 16.0, 20.0 * 16.0, 0, 114.0, 98.0, 48.0, 2.0, 0.0);
        assert!((pos[0] - (160.0 - 48.0)).abs() < EPS);
        assert!((pos[1] - (320.0 + 16.0 + 2.0 - 98.0)).abs() < EPS);
        assert!(rot.abs() < EPS);
        assert_eq!(origin, [57.0, 98.0]);
    }

    // ---- W4-g68: living-leaf helpers (the trio itself lives in
    // `crate::tile_draw_particles`; these helpers also serve the
    // EmitTreeLeaves/EmitLiquidDrops witnesses below) ----

    /// A 64x64 world with one active tile helper.
    fn leaf_world() -> World {
        World::new("leaf".into(), 64, 64)
    }

    fn place(w: &mut World, x: i32, y: i32, kind: u16) {
        let i = w.index(x, y);
        w.tiles[i].kind = kind;
        w.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
    }

    fn live_leaves(pool: &GorePool) -> Vec<usize> {
        (0..tr_core::gore::GORE_SLOTS)
            .filter(|&i| pool.slot(i).active)
            .collect()
    }

    /// `EmitTreeLeaves`' two-stream census (`TileDrawing.cs:8038`, `:8043`):
    /// the hallowed height pick rolls `Main.rand`, NOT `_rand`; the spawn's
    /// `RandomVector2` pair + scale roll + `NewGore` internals all ride
    /// `Main.rand`. A forced frequency-1 gate isolates one spawn.
    #[test]
    fn w4_g68_emit_tree_leaves_rolls_main_rand_not_rand() {
        // A forest tree top marker (kind 5, frameX 22, frameY 198) over
        // grass (2) — passStyle 910, non-hallowed, so no height pick.
        let mut w = leaf_world();
        place(&mut w, 10, 20, 5);
        let i = w.index(10, 20);
        w.tiles[i].frame_x = 22;
        w.tiles[i].frame_y = 198;
        place(&mut w, 10, 24, 2); // the ground the walk finds
        let mut wind = tr_core::wind::Wind::new(7);
        wind.speed_current = 0.0;
        wind.world_surface = f64::INFINITY;
        // The gate: leaf_frequency(0) = 14000; find a UnifiedRandom seed whose
        // first next_range(0, 14000) == 0 so the spawn fires deterministically.
        let gate_seed = (0..200_000i32)
            .find(|&seed| {
                UnifiedRandom::new(seed).next_range(0, wind::leaf_frequency(0.0)) == 0
            })
            .expect("a gate-hit seed");
        let mut rng = UnifiedRandom::new(gate_seed);
        let rng_before = rng.clone();
        let mut main_rand = UnifiedRandom::new(7);
        let main_before = main_rand.clone();
        let mut pool = GorePool::new();
        emit_tree_leaves(&w, &wind, 10, 20, 10, &mut rng, &mut main_rand, &mut pool, true);
        // The gate consumed exactly one `_rand` draw; nothing else.
        let mut twin = UnifiedRandom::new(gate_seed);
        twin.next_range(0, wind::leaf_frequency(0.0));
        assert_eq!(rng, twin, "_rand: only the gate draw");
        assert_ne!(rng, rng_before);
        // Main.rand advanced (the spawn's rolls), and a leaf gore exists.
        assert_ne!(main_rand, main_before, "Main.rand rolled the spawn");
        let live = live_leaves(&pool);
        assert_eq!(live.len(), 1);
        assert_eq!(pool.slot(live[0]).gore_type, 910);
        // The scale argument `0.7 + NextFloat()*0.6` is overwritten by the
        // SpecialAI-3 arm? No — the leaf arm does NOT touch scale, so the
        // spawn keeps the rolled scale in [0.7, 1.3).
        let s = pool.slot(live[0]).scale;
        assert!((0.7..1.3).contains(&s), "scale {s}");
    }

    /// c2130: `EmitTreeLeaves` uses the marker kind's own
    /// `Get*TreeFoliageData` ground walk, not the common-ground set:
    /// `GetGemTreeFoliageData` accepts `Conversion.Stone` / `Conversion.Moss`
    /// (`WorldGen.cs:63465`, `GemTreeGroundTest` `:30606-30617`),
    /// `GetVanityTreeFoliageData` raw `Conversion.Grass` including 23/199
    /// (`:63430`), and `GetAshTreeFoliageData` `tile.type == 633` (`:63406`).
    /// `GetTreeLeaf`'s top-kind overrides (`:29711-29735`) then yield
    /// passStyle 1249+/1248/1257/1278; ash 1278 is filtered (`TileDrawing.cs:
    /// 7945-7967`), gem and vanity roll and spawn a leaf gore.
    #[test]
    fn c2130_variant_trees_shed_leaves_over_their_own_ground() {
        let mut wind = tr_core::wind::Wind::new(7);
        wind.speed_current = 0.0;
        wind.world_surface = f64::INFINITY;
        let gate_seed = (0..200_000i32)
            .find(|&seed| {
                UnifiedRandom::new(seed).next_range(0, wind::leaf_frequency(0.0)) == 0
            })
            .expect("a leaf gate-hit seed");
        for (top, ground, want_style) in [
            (583u16, 1u16, 1249), // gem topaz over stone (Conversion.Stone)
            (589, 1, 1255),       // gem amber over stone
            (596, 23, 1248),      // sakura over corrupt grass (raw Conversion.Grass)
            (616, 199, 1257),     // willow over crimson grass
        ] {
            let mut w = leaf_world();
            place(&mut w, 10, 20, top);
            let i = w.index(10, 20);
            w.tiles[i].frame_x = 22;
            w.tiles[i].frame_y = 198;
            place(&mut w, 10, 24, ground);
            let mut rng = UnifiedRandom::new(gate_seed);
            let mut main_rand = UnifiedRandom::new(7);
            let mut pool = GorePool::new();
            emit_tree_leaves(&w, &wind, 10, 20, 10, &mut rng, &mut main_rand, &mut pool, true);
            let live = live_leaves(&pool);
            assert_eq!(live.len(), 1, "top {top} ground {ground}");
            assert_eq!(
                pool.slot(live[0]).gore_type,
                want_style,
                "top {top} ground {ground}"
            );
        }
        // The C# walks match the raw `tile.type` without an `active()` gate
        // (`WorldGen.cs:63391-63494`, the F550 probe shape): inactive stone
        // still grounds the gem tree.
        let mut w = leaf_world();
        place(&mut w, 10, 20, 583);
        let i = w.index(10, 20);
        w.tiles[i].frame_x = 22;
        w.tiles[i].frame_y = 198;
        place(&mut w, 10, 24, 1);
        let g = w.index(10, 24);
        w.tiles[g].flags &= !tr_core::tile::FLAG_ACTIVE;
        let mut rng = UnifiedRandom::new(gate_seed);
        let mut main_rand = UnifiedRandom::new(7);
        let mut pool = GorePool::new();
        emit_tree_leaves(&w, &wind, 10, 20, 10, &mut rng, &mut main_rand, &mut pool, true);
        assert_eq!(live_leaves(&pool).len(), 1, "inactive stone is still ground");
        // Ash 634 over 633 finds its ground, then `GetTreeLeaf` maps 634 to
        // 1278, filtered before the frequency roll: no spawn, no `_rand` draw.
        let mut w = leaf_world();
        place(&mut w, 10, 20, 634);
        let i = w.index(10, 20);
        w.tiles[i].frame_x = 22;
        w.tiles[i].frame_y = 198;
        place(&mut w, 10, 24, 633);
        let mut rng = UnifiedRandom::new(gate_seed);
        let rng_before = rng.clone();
        let mut main_rand = UnifiedRandom::new(7);
        let mut pool = GorePool::new();
        emit_tree_leaves(&w, &wind, 10, 20, 10, &mut rng, &mut main_rand, &mut pool, true);
        assert_eq!(rng, rng_before, "the 1278 gate precedes the roll");
        assert_eq!(live_leaves(&pool).len(), 0);
    }

    /// c2129: `CacheSpecialDraws_Part1(tileX, tileY, ..., !flag)`
    /// (`TileDrawing.cs:979-1001`) returns before the Tree switch when
    /// `skipDraw` is true (`:4288-4291`), so an unlit marker never enters
    /// `_specialPositions[Tree]` and `DrawTrees` neither draws it nor rolls
    /// its leaf / treeStyle-14 light. `flag` is glow/flame/glow-mask, any
    /// `tileLight` channel >= 1, IgnoreDrawLightConditions, or echo/fullbright
    /// wall (`:979-991`), vetoed by `IsVisible` (`:992-996`).
    #[test]
    fn c2129_marker_draw_gate_matches_cache_special_draws_skip_draw() {
        let dark = [0u8, 0, 0, 255];
        // A dark forest marker (kind 5, frameY 198) with no wall: skipDraw.
        assert!(!super::marker_draw_gate(5, 198, 0, dark, -1, false, false, false));
        // Any lit channel (`tileLight.R/G/B >= 1`) registers it.
        assert!(super::marker_draw_gate(5, 198, 0, [1, 0, 0, 255], -1, false, false, false));
        assert!(super::marker_draw_gate(5, 198, 0, [0, 1, 0, 255], -1, false, false, false));
        assert!(super::marker_draw_gate(5, 198, 0, [0, 0, 1, 255], -1, false, false, false));
        // Echo wall 318 / a fullbright wall lifts a dark cell (`:988-991`).
        assert!(super::marker_draw_gate(5, 198, 318, dark, -1, false, false, false));
        assert!(super::marker_draw_gate(5, 198, 1, dark, -1, true, false, false));
        // Gem / vanity / palm markers follow the same light gate.
        assert!(!super::marker_draw_gate(583, 198, 0, dark, -1, false, false, false));
        assert!(!super::marker_draw_gate(596, 198, 0, dark, -1, false, false, false));
        assert!(!super::marker_draw_gate(323, 0, 0, dark, -1, false, false, false));
        assert!(super::marker_draw_gate(583, 198, 0, [1, 0, 0, 255], -1, false, false, false));
        // Ash 634 carries `GetTileDrawData`'s `glowTexture`
        // (`TileDrawing.cs:6181-6185`), so its dark markers still register.
        assert!(super::marker_draw_gate(634, 198, 0, dark, -1, false, false, false));
        // `IsVisible`: an echo-coated marker hides unless sight is granted.
        let lit = [255u8, 255, 255, 255];
        assert!(!super::marker_draw_gate(5, 198, 0, lit, -1, false, true, false));
        assert!(super::marker_draw_gate(5, 198, 0, lit, -1, false, true, true));
        // `marker_light_bytes`: `Lighting.GetColor` (`Lighting.cs:222-250`)
        // scales by `GlobalBrightness`; `fullbrightBlock()` returns White
        // through `DrawTiles_GetLightOverride` (`TileDrawing.cs:6749-6752`).
        let mut t = tr_core::tile::Tile::default();
        assert_eq!(super::marker_light_bytes(&t, [0.0, 0.0, 0.0], 1.2), [0, 0, 0, 255]);
        assert_eq!(
            super::marker_light_bytes(&t, [0.01, 0.0, 0.0], 1.2),
            [3, 0, 0, 255],
            "0.01 * 1.2 * 255 = 3.06 -> 3"
        );
        t.flags |= tr_core::tile::FLAG_FULLBRIGHT;
        assert_eq!(
            super::marker_light_bytes(&t, [0.0, 0.0, 0.0], 1.2),
            [255, 255, 255, 255],
            "fullbrightBlock -> White"
        );
    }

    /// The `_isActiveAndNotPaused` gate (`:7934-7937`): no draws, no spawn.
    #[test]
    fn w4_g68_the_paused_gate_draws_nothing() {
        let mut w = leaf_world();
        place(&mut w, 10, 20, 5);
        let mut wind = tr_core::wind::Wind::new(7);
        wind.world_surface = f64::INFINITY;
        let mut rng = UnifiedRandom::new(3);
        let before = rng.clone();
        let mut main_rand = UnifiedRandom::new(7);
        let main_before = main_rand.clone();
        let mut pool = GorePool::new();
        emit_tree_leaves(&w, &wind, 10, 20, 10, &mut rng, &mut main_rand, &mut pool, false);
        assert_eq!(rng, before, "the gate precedes every draw");
        assert_eq!(main_rand, main_before);
        assert_eq!(live_leaves(&pool).len(), 0);
    }

    // ---- W4-g68 deferred-4: EmitLiquidDrops (WRITTEN NOT RUN) ----

    /// Find a `_rand` seed whose first `Next(max)` is 0 (the gate hit).
    /// The gate stream is the persistent `UnifiedRandom` (`TileDrawing.
    /// _rand`, `TileDrawing.cs:104/:191`), not the per-frame FastRandom pin.
    fn gate_hit_seed(max: i32) -> i32 {
        (0..200_000i32)
            .find(|&s| UnifiedRandom::new(s).next_max(max) == 0)
            .expect("a gate-hit seed within 200k")
    }

    /// The plain-vine drip (`TileDrawing.cs:7741-7825`): kind 373 rolls
    /// `Next(120)` on `_rand`, spawns `NewGore((i*16, j*16), default, 706)`
    /// on `Main.rand` (water style 0 → 706), then zeroes the velocity —
    /// the drip sheet is 15 rows and lives 3× (`Gore.cs:1429-1434`).
    #[test]
    fn w4_g68_the_vine_tip_drips_water_gore_706() {
        let mut w = leaf_world();
        place(&mut w, 10, 10, 373);
        let mut rand = UnifiedRandom::new(gate_hit_seed(120));
        let mut main_rand = UnifiedRandom::new(7);
        let mut pool = GorePool::new();
        emit_liquid_drops(&w, 10, 10, 373, 0, false, false, false, &mut rand, &mut main_rand, &mut pool);
        let live = live_leaves(&pool);
        assert_eq!(live.len(), 1);
        let g = pool.slot(live[0]);
        assert_eq!(g.gore_type, 706);
        assert_eq!(g.position, Vec2::new(160.0, 160.0));
        assert_eq!(g.velocity, Vec2::ZERO, "the post-spawn *= 0");
        assert_eq!(g.frame.row_count, 15, "the IsDrip sheet");
        assert_eq!(g.time_left, tr_core::gore::GORE_TIME_DEFAULT * 3);
        assert!(g.behind_tiles);
    }

    /// The emitter overrides (`:7795-7822`): 374 → 716 (lava, `Next(240)`),
    /// 375 → 717 (honey, `Next(360)`), 709 → 1383 (candle); the 461 shimmer
    /// candle is 943 plain, biome-tinted 1160/1161/1162 with the LAST zone
    /// in C# order winning (hallow over crimson over corrupt).
    #[test]
    fn w4_g68_the_drip_type_overrides_and_shimmer_zones() {
        let mut w = leaf_world();
        for (kind, gate, want) in [(374u16, 240, 716), (375, 360, 717), (709, 120, 1383)] {
            place(&mut w, 10, 10, kind);
            let mut rand = UnifiedRandom::new(gate_hit_seed(gate));
            let mut main_rand = UnifiedRandom::new(7);
            let mut pool = GorePool::new();
            emit_liquid_drops(&w, 10, 10, kind, 0, false, false, false, &mut rand, &mut main_rand, &mut pool);
            let live = live_leaves(&pool);
            assert_eq!(live.len(), 1, "kind {kind}");
            assert_eq!(pool.slot(live[0]).gore_type, want, "kind {kind}");
        }
        place(&mut w, 10, 10, 461);
        for (zones, want) in [
            ((false, false, false), 943),
            ((true, false, false), 1160),
            ((false, true, false), 1161),
            ((true, true, true), 1162), // hallow last
        ] {
            let mut rand = UnifiedRandom::new(gate_hit_seed(360));
            let mut main_rand = UnifiedRandom::new(7);
            let mut pool = GorePool::new();
            emit_liquid_drops(&w, 10, 10, 461, 0, zones.0, zones.1, zones.2, &mut rand, &mut main_rand, &mut pool);
            let live = live_leaves(&pool);
            assert_eq!(live.len(), 1);
            assert_eq!(pool.slot(live[0]).gore_type, want, "zones {zones:?}");
        }
        // Water styles (`:7779-7794`): 13/14 → 706, 12 → 1147, >1 → 705+style.
        place(&mut w, 10, 10, 373);
        for (style, want) in [(13, 706), (14, 706), (12, 1147), (5, 710)] {
            let mut rand = UnifiedRandom::new(gate_hit_seed(120));
            let mut main_rand = UnifiedRandom::new(7);
            let mut pool = GorePool::new();
            emit_liquid_drops(&w, 10, 10, 373, style, false, false, false, &mut rand, &mut main_rand, &mut pool);
            let live = live_leaves(&pool);
            assert_eq!(live.len(), 1);
            assert_eq!(pool.slot(live[0]).gore_type, want, "style {style}");
        }
    }

    /// The wet-tile refusal draws NOTHING (`:7756`'s `liquid != 0`
    /// short-circuit precedes the `Next`), and the anti-cluster box
    /// (`:7760-7776`) refuses a second drip near a live one: the box is
    /// x−34..x+50, y−100..y+300 around the tile.
    #[test]
    fn w4_g68_wet_tiles_and_nearby_drips_refuse() {
        let mut w = leaf_world();
        place(&mut w, 10, 10, 373);
        let i = w.index(10, 10);
        w.tiles[i].liquid = 100;
        let mut rand = UnifiedRandom::new(gate_hit_seed(120));
        let before = rand.clone();
        let mut main_rand = UnifiedRandom::new(7);
        let main_before = main_rand.clone();
        let mut pool = GorePool::new();
        emit_liquid_drops(&w, 10, 10, 373, 0, false, false, false, &mut rand, &mut main_rand, &mut pool);
        assert_eq!(rand, before, "the wet refusal precedes the roll");
        assert_eq!(main_rand, main_before);
        assert_eq!(live_leaves(&pool).len(), 0);
        // Dry again: the first drip lands, the second (one tile right,
        // inside the ±34 px box) refuses.
        w.tiles[i].liquid = 0;
        let mut rand = UnifiedRandom::new(gate_hit_seed(120));
        emit_liquid_drops(&w, 10, 10, 373, 0, false, false, false, &mut rand, &mut main_rand, &mut pool);
        assert_eq!(live_leaves(&pool).len(), 1);
        let mut rand = UnifiedRandom::new(gate_hit_seed(120));
        emit_liquid_drops(&w, 10, 11, 373, 0, false, false, false, &mut rand, &mut main_rand, &mut pool);
        assert_eq!(live_leaves(&pool).len(), 1, "the box refuses the neighbour");
        // Outside the box BELOW (the rect ends at y*16 + 300; row 30 starts
        // at 480 > 460): a second drip lands. The C# argument order is
        // (j=row, i=col).
        let mut rand = UnifiedRandom::new(gate_hit_seed(120));
        emit_liquid_drops(&w, 30, 10, 373, 0, false, false, false, &mut rand, &mut main_rand, &mut pool);
        assert_eq!(live_leaves(&pool).len(), 2);
    }

    // ---- W4-g68 wiring wave: the per-frame area driver (WRITTEN NOT RUN) ----

    /// The wiring seam (`TileDrawing.cs:693-699` via the `Draw` walk): the
    /// area scan finds ONLY active drip-kind tiles, feeds them in row-major
    /// order on the SHARED `_rand` stream, and the emission is per-call —
    /// two calls roll two gates (the per-draw cadence, not per-rebuild).
    #[test]
    fn w4_g68_the_area_driver_scans_drip_kinds_row_major() {
        let mut w = leaf_world();
        // Two drip emitters in different rows/cols + decoys: an inactive
        // 373, a non-drip kind, a wet 373 (its refusal still draws nothing).
        place(&mut w, 12, 10, 373);
        place(&mut w, 10, 12, 374);
        place(&mut w, 14, 10, 373);
        let i = w.index(14, 10);
        w.tiles[i].flags &= !tr_core::tile::FLAG_ACTIVE; // inactive: skipped
        place(&mut w, 11, 11, 1); // stone: not a drip kind
        place(&mut w, 13, 12, 375);
        let i = w.index(13, 12);
        w.tiles[i].liquid = 200; // wet: the refusal precedes the roll
        // The shared gate stream: seed so the FIRST Next(120) hits (the
        // row-10 col-12 vine). The 374's Next(240) and the wet 375 draw
        // whatever follows — the census pins the stream SHAPE, not luck.
        let mut rand = UnifiedRandom::new(gate_hit_seed(120));
        let mut main_rand = UnifiedRandom::new(7);
        let mut pool = GorePool::new();
        let cam = Vec2::new(11.0 * 16.0, 11.0 * 16.0);
        let screen = Vec2::new(640.0, 480.0);
        emit_liquid_drops_area(
            &w, false, cam, 1.0, screen, 192, 0, false, false, false,
            &mut rand, &mut main_rand, &mut pool,
        );
        let live = live_leaves(&pool);
        assert_eq!(live.len(), 1, "only the dry active vine hit its gate");
        assert_eq!(pool.slot(live[0]).gore_type, 706);
        assert_eq!(pool.slot(live[0]).position, Vec2::new(192.0, 160.0));
        // The stream advanced past the first gate: the 374 (row 12) and
        // the wet-375 refusal ordering rode the SAME stream — a twin that
        // draws Next(120) then Next(240) matches (the wet tile draws
        // NOTHING, so no third gate).
        let mut twin = UnifiedRandom::new(gate_hit_seed(120));
        twin.next_max(120);
        twin.next_max(240);
        assert_eq!(rand, twin, "row-major shared-stream order: 373 then 374, wet 375 draws nothing");
        // A second call = a second draw: fresh gates on the SAME streams.
        let before = rand.clone();
        emit_liquid_drops_area(
            &w, false, cam, 1.0, screen, 192, 0, false, false, false,
            &mut rand, &mut main_rand, &mut pool,
        );
        assert_ne!(rand, before, "the per-draw cadence re-rolls every call");
    }

    /// A07-0143 — `DrawCapture` zeroes `Main.offScreenRange` (`Main.cs:58291-
    /// 58292`), so its drip scan uses pad 0: a drip emitter outside the
    /// chunk's padded-0 rect is not rolled, while the live 192 px pad rolls it.
    #[test]
    fn a07_0143_off_screen_range_zero_scans_only_the_capture_rect() {
        let mut w = leaf_world();
        // No pad: screen 640x480 at top-left (0,0) scans x 2..<44; the 192 px
        // pad extends lastTileX to 54 -> x 2..<56.
        place(&mut w, 46, 10, 373);
        let cam = Vec2::new(320.0, 240.0);
        let screen = Vec2::new(640.0, 480.0);
        let seed = gate_hit_seed(120);
        let mut rand0 = UnifiedRandom::new(seed);
        let before0 = rand0.clone();
        let mut main_rand = UnifiedRandom::new(7);
        let mut pool0 = GorePool::new();
        emit_liquid_drops_area(
            &w, false, cam, 1.0, screen, 0, 0, false, false, false,
            &mut rand0, &mut main_rand, &mut pool0,
        );
        assert_eq!(rand0, before0, "pad 0 does not scan x=46");
        assert_eq!(live_leaves(&pool0).len(), 0);
        let mut rand192 = UnifiedRandom::new(seed);
        let mut pool192 = GorePool::new();
        emit_liquid_drops_area(
            &w, false, cam, 1.0, screen, 192, 0, false, false, false,
            &mut rand192, &mut main_rand, &mut pool192,
        );
        assert_ne!(rand192, UnifiedRandom::new(seed), "pad 192 rolls the drip gate");
        assert_eq!(live_leaves(&pool192).len(), 1);
    }

    /// A07-0075 — `TileDrawing.Draw` calls `GetScreenDrawArea(!Main.drawToScreen,
    /// ...)` (`TileDrawing.cs:501`); `Main.drawToScreen = Lighting.UpdateEveryFrame`
    /// (`Main.cs:63436-63443`, `Lighting.cs:77-87`) is true in Retro/Trippy at
    /// zoom<=1, so the drip scan drops the 192 px offscreen pad there while
    /// Color/White keep it.
    #[test]
    fn a07_0075_draw_to_screen_drops_the_offscreen_pad() {
        let mut w = leaf_world();
        // With the 192 px pad, screen 640x480 at top-left (0,0) scans x 2..<56:
        // x=46 is in the offscreen ring, invisible without the pad (x 2..<44).
        place(&mut w, 46, 10, 373);
        let cam = Vec2::new(320.0, 240.0);
        let screen = Vec2::new(640.0, 480.0);
        let seed = gate_hit_seed(120);
        let mut rand = UnifiedRandom::new(seed);
        let before = rand.clone();
        let mut main_rand = UnifiedRandom::new(7);
        let mut pool = GorePool::new();
        emit_liquid_drops_area(
            &w, true, cam, 1.0, screen, 192, 0, false, false, false,
            &mut rand, &mut main_rand, &mut pool,
        );
        assert_eq!(rand, before, "drawToScreen: no 192 px pad, x=46 is not scanned");
        assert_eq!(live_leaves(&pool).len(), 0);
        let mut rand = UnifiedRandom::new(seed);
        let mut pool = GorePool::new();
        emit_liquid_drops_area(
            &w, false, cam, 1.0, screen, 192, 0, false, false, false,
            &mut rand, &mut main_rand, &mut pool,
        );
        assert_ne!(rand, UnifiedRandom::new(seed), "!drawToScreen keeps the 192 px pad");
        assert_eq!(live_leaves(&pool).len(), 1);
        // Wiring: the live frame passes its `draw_to_screen` flag (the same
        // predicate as `renderer.set_draw_to_screen`), not a constant pad.
        let live = include_str!("../app/frame/draw.rs").replace("\r\n", "\n");
        let call = live
            .find("crate::render::foliage::emit_liquid_drops_area(")
            .expect("live drip call");
        let call = &live[call..call + live[call..].find("water_style,").unwrap()];
        assert!(call.contains("world,\n") && call.contains("draw_to_screen,\n"), "live passes draw_to_screen");
        assert!(call.contains("                    192,\n"), "Main.offScreenRange stays 192");
    }

    /// A07-0076 — `CacheSpecialDraws_Part1`'s `IsVisible` (`TileDrawing.cs:992-1001`,
    /// `:1431-1452`) returns `_shouldShowInvisibleBlocks`
    /// (`Main.ShouldShowInvisibleBlocksAndWalls()`, `TileDrawing.cs:384`), so the
    /// tree/palm marker gate takes the caller's live sight flag threaded from
    /// `draw_tiles::show_invisible_blocks`, never the `TR_SHOW_INVISIBLE` env pin.
    #[test]
    fn a07_0076_tree_marker_gate_takes_live_show_invisible_blocks() {
        let src = include_str!("foliage.rs").replace("\r\n", "\n");
        let body = &src[src.find("pub(crate) fn draw_tree_foliage(").unwrap()..];
        let body = &body[..body.find("#[cfg(test)]").unwrap()];
        assert!(
            body.contains("    show_invisible_blocks: bool,\n"),
            "draw_tree_foliage takes the live sight flag"
        );
        assert!(
            body.contains(
                "            world.invisible_block(tx, ty),\n            show_invisible_blocks,\n        )"
            ),
            "marker_draw_gate reads the threaded live sight value"
        );
        assert!(
            !body.contains("crate::env::show_invisible()"),
            "not the TR_SHOW_INVISIBLE env pin"
        );
        let tiles = include_str!("tiles.rs").replace("\r\n", "\n");
        let draw = &tiles[tiles.find("pub(crate) fn draw_tiles(").unwrap()..];
        let draw = &draw[..draw.find("#[cfg(test)]").unwrap()];
        let needle = "&mut scratch.tree_lights,\n";
        assert_eq!(draw.matches(needle).count(), 2, "fused + ScreenExtras call sites");
        let mut rest = draw;
        while let Some(at) = rest.find(needle) {
            let after = &rest[at + needle.len()..];
            assert!(
                after.starts_with("                show_invisible_blocks,\n")
                    || after.starts_with("            show_invisible_blocks,\n"),
                "both draw_tree_foliage call sites thread show_invisible_blocks"
            );
            rest = after;
        }
    }

    /// c20048: `WorldGen.SolidTile(int i, int j)` (`WorldGen.cs:70872-70893`):
    /// an out-of-bounds index throws and the bare catch returns false, so a
    /// leaf whose spawn point lands outside the world (e.g. a non-branch leaf
    /// at tile_x 0: pos.x = -8 -> tx = -1) still spawns in C#. Only in-bounds
    /// null cells are solid (the dense port grid has none).
    #[test]
    fn c20048_solid_tile_out_of_bounds_is_not_solid() {
        let mut w = leaf_world();
        place(&mut w, 10, 10, 1); // active stone: solid
        assert!(super::solid_tile(&w, 10, 10));
        assert!(!super::solid_tile(&w, 11, 10), "inactive cell is not solid");
        for (tx, ty) in [(-1, 10), (10, -1), (64, 10), (10, 64), (-8, -8)] {
            assert!(
                !super::solid_tile(&w, tx, ty),
                "out of bounds ({tx}, {ty}) is non-solid (C# catch -> false)"
            );
        }
    }
}
