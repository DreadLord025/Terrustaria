//! The TILE-draw `Lighting.AddLight` sources (W4-e8, the second tile batch;
//! W4-c20 owns the first mixed NPC/tile batch).
//!
//! C# `Lighting.AddLight` funnels most overloads into
//! `Lighting.AddLight(int i, int j, float r, float g, float b)`
//! (`Lighting.cs:161-167`; the `Vector2` forms at `:139-147`), which appends
//! to the active engine's per-frame list behind
//! `!Main.gamePaused && Main.netMode != 2` (`Lighting.cs:163`). The
//! `AddLight(int i, int j, int torchID, float lightAmount)` overload
//! (`Lighting.cs:149-153`) is the exception: it calls
//! `_activeEngine.AddLight` directly (`:152`) with no pause/netMode gate.
//! The engine appends (`Graphics/Light/LightingEngine.cs:51-57`) and
//! max-merges the previous frame's list onto the working light map
//! (`ApplyPerFrameLights`, `Graphics/Light/LightingEngine.cs:211-238`).
//! There is ONE list pair per engine — [`crate::entity_lights::EntityLights`]
//! — and this family feeds the same pair as the item/NPC/player/proj/dust
//! families; the tile-anchor vocabulary is shared from there too.
//!
//! **Scope (the census):** the draw-side `AddLight` sites that project light
//! from TILES and the tile-anchored draw passes — `Main.DrawProj`'s hook
//! chains (`Main.cs:29754-29766`, `:29927`), `TileDrawing.DrawTrees`'
//! mushroom-tree flicker (`TileDrawing.cs:8287/8295`, `:8339/8347`,
//! `:8394/8402`) and the `DelegateMethods.CastLight*` tile-cast delegates
//! (`DelegateMethods.cs:725/741/779/799/816`) the `Utils.PlotTileLine`
//! laser/hook lights ride. The NPC/projectile/dust/item/player update-side
//! families stay with their own modules (`npc_lights.rs`, `proj_lights.rs`,
//! `dust_lights.rs`, `entity_lights.rs`, `player_lights.rs`); the gore/mount/
//! leashed-critter/particle draw lights land in the sibling W4-e8 modules
//! (`gore_lights.rs`, `mount_lights.rs`, `critter_lights.rs`,
//! `particle_lights.rs`).
//!
//! **Wiring status (1.4.6.2 audit c2361; p02009 wiring pass):** live —
//! [`cast_light_open`] (the `PlotTileLine(..., CastLightOpen)` walks in
//! `app/frame/draw.rs`, `npc_lights_c.rs`, `projectile.rs`,
//! `projectile_ai_pets124.rs`), [`christmas_hook_chain_lights`] /
//! [`illuminant_hook_chain_lights`] (the `Main.DrawProj` 332/488 chain
//! lights, fed draw-side into `EntityLights` from `app/frame/draw.rs`),
//! [`flood_fill_light_open_stop`] / [`spread_light_open_stop`] (items 870
//! / 4776: `projectile.rs` FAIRY_GLOWSTICK, `player_lights.rs` 4776) and
//! [`cast_light_open_stop_scale`] (the golf-cart `EmitGolfCartlight`,
//! `player_lights.rs::golf_cart_lights`) and [`cast_light`] via
//! [`cast_light_line`] (the `Projectile.cs` aiStyle-84 `PlotTileLine(...,
//! CastLight)` rays 455/461/537/642/632 at `:32135`/`:32181`/`:32210`/
//! `:32158`/`:32266`, the 644 Rainbow Crystal shard at `:34820` and
//! `AI_136_BetsyBreath` at `:69872-69874`, queued AI-side on
//! `Projectile::wants_ai_lights` -> `pending_ai_lights` -> `EntityLights`).
//! Still without a runtime caller:
//! - [`cast_light_open_stop_for_solids`] — no `DelegateMethods` caller in
//!   1.4.6.2 (kept as a ported delegate);
//! - [`mushroom_tree_light`] — `render/foliage.rs::tree_marker_light`
//!   duplicates it on the leaf pass's `FastRandom` (see the RNG rule).
//!
//! **RNG rule:** the mushroom flicker draws `TileDrawing._rand.Next(28, 42)`
//! (`TileDrawing.cs:8283/8335/8390`) — a draw-pass stream, not `Main.rand`.
//! `TileDrawing._rand` is a `UnifiedRandom` (declared `TileDrawing.cs:104`,
//! constructed `:191`), so [`mushroom_tree_light`] takes a
//! `tr_core::UnifiedRandom`. Every other arm here is RNG-free.

#![allow(dead_code)] // `cast_light_open_stop_for_solids` has no C# caller in
                     // 1.4.6.2 (module header).

use glam::Vec2;
use tr_core::TILE_PX;
use tr_core::UnifiedRandom;

/// The `Lighting.AddLight(Vector2, ...)` overload's tile anchor
/// (`Lighting.cs:139-147`): `(int)(v / 16f)` per axis — truncate the
/// QUOTIENT (toward zero), not the coordinate first.
#[inline]
pub(crate) fn vector_tile(v: Vec2) -> (i32, i32) {
    ((v.x / TILE_PX) as i32, (v.y / TILE_PX) as i32)
}

/// `Utils.ToTileCoordinates` (`Utils.cs:1891-1894`; the neighbouring
/// `:1807-1815` is `ScaledBy`): `(int)v >> 4` per axis — truncate the
/// coordinate, then ARITHMETIC-shift (floor for negatives). NOT the same as
/// [`vector_tile`] below zero.
#[inline]
pub(crate) fn shift_tile(v: Vec2) -> (i32, i32) {
    ((v.x as i32) >> 4, (v.y as i32) >> 4)
}

/// `Main.DrawProj`'s Christmas Hook (332) chain lights
/// (`Main.cs:29750-29767`): the chain walk steps from the hook centre
/// toward `mountedCenter` in 16 px strides (`num114 = 16f / num114`,
/// `:29768`), and the LIGHT tile is sampled at the PRE-step `vector19`;
/// the first four links light their tile with a rotating colour
/// (`num111` wraps 0..3 at `:29778-29782`).
///
/// The walk itself is the grapple-chain draw's (unported — `grapple.rs`
/// documents the chain-rendering drop); this fn replays ONLY the light
/// half, verbatim: the `< 30f` / NaN exits (`:29740-29749`), the
/// `(int)vector19.X / 16` truncate-then-divide anchor (`:29750-29751`),
/// the four colour rows, and the 16 px step + mounted-centre re-aim
/// (`:29768-29774`). `center` starts at the hook's `proj.Center`
/// (`:29732`'s `vector19` init); the 332 arm has no `num117` offset
/// (only type 446 sets it, `:29829-29836`).
pub(crate) fn christmas_hook_chain_lights(
    center: Vec2,
    mounted_center: Vec2,
    out: &mut Vec<(i32, i32, [f32; 3])>,
) {
    let mut vector19 = center;
    let mut num113 = mounted_center.x - vector19.x;
    let mut num114 = mounted_center.y - vector19.y;
    let mut num112 = 0i32;
    // `:29736-29783` — `bool flag21 = true; while (flag21)`.
    loop {
        let mut num115 = (num113 * num113 + num114 * num114).sqrt();
        if num115 < 30.0 {
            break; // `:29740-29744`
        }
        if num115.is_nan() {
            break; // `:29745-29749`
        }
        // `:29750-29751` — `(int)vector19.X / 16`: truncate FIRST.
        let i2 = vector19.x as i32 / 16;
        let j2 = vector19.y as i32 / 16;
        // `:29752-29767` — the four colour rows, in source order.
        if num112 == 0 {
            out.push((i2, j2, [0.0, 0.2, 0.2])); // `:29754`
        }
        if num112 == 1 {
            out.push((i2, j2, [0.1, 0.2, 0.0])); // `:29758`
        }
        if num112 == 2 {
            out.push((i2, j2, [0.2, 0.1, 0.0])); // `:29762`
        }
        if num112 == 3 {
            out.push((i2, j2, [0.2, 0.0, 0.2])); // `:29766`
        }
        // `:29768-29774` — the 16 px step toward the mount, re-aim.
        num115 = 16.0 / num115;
        num113 *= num115;
        num114 *= num115;
        vector19.x += num113;
        vector19.y += num114;
        num113 = mounted_center.x - vector19.x;
        num114 = mounted_center.y - vector19.y;
        // `:29778-29782` — the colour index wraps after 3.
        num112 += 1;
        if num112 > 3 {
            num112 = 0;
        }
    }
}

/// `Main.DrawProj`'s Illuminant Hook (488) chain light
/// (`Main.cs:29925-29929`): inside the 372/383/396/.../652 chain walk
/// (`:29785`), every link of the 488 hook lights its tile with
/// `(0.2, 0, 0.175)` at the `Lighting.AddLight(Vector2, ...)` quotient
/// anchor. The walk steps `center2` by `vector22 * num115` (`:29914`)
/// where `num115 = value11.Height` (`:29827`) — the `Chains[488 - 486] =
/// Chains[2]` sheet height (`:29810-29813`); the 488 arm has no `num117`
/// offset (`:29829-29836` is 446-only) and no 383-style bend
/// (`:29894-29913` is 383-only), so `vector22` is the plain normalized aim
/// at `mountedCenter`.
///
/// `chain_height` is the sheet height the caller reads (the port's chain
/// rendering is unported — the light half takes it as an input, the
/// `grapple.rs` chain-drop precedent). The exit is
/// `vector21.Length() < num115 + 1f` (`:29887-29891`), checked BEFORE the
/// step; the NaN double-gates (`:29864-29871`) kill the walk up front.
pub(crate) fn illuminant_hook_chain_lights(
    center: Vec2,
    mounted_center: Vec2,
    chain_height: f32,
    out: &mut Vec<(i32, i32, [f32; 3])>,
) {
    let mut center2 = center;
    let mut vector21 = mounted_center - center2;
    // `:29864-29871` — both NaN pairs must hold to kill the walk.
    if (center2.x.is_nan() && center2.y.is_nan())
        || (vector21.x.is_nan() && vector21.y.is_nan())
    {
        return;
    }
    // `:29885-29939` — `while (flag22)`.
    loop {
        if vector21.length() < chain_height + 1.0 {
            break; // `:29887-29891`
        }
        // `:29892-29893` — normalize the aim (no 383 bend for 488).
        let mut vector22 = vector21;
        vector22 = vector22.normalize_or_zero();
        // `:29914-29915` — step, then re-aim.
        center2 += vector22 * chain_height;
        vector21 = mounted_center - center2;
        // `:29925-29929` — the 488 light at the stepped link (`:29927`).
        let (x, y) = vector_tile(center2);
        out.push((x, y, [0.2, 0.0, 0.175]));
    }
}

/// `TileDrawing.DrawTrees`' mushroom-tree flicker
/// (`TileDrawing.cs:8281-8297`, the top arm; `:8333-8349` the frameX-44
/// branch; `:8388-8404` the frameX-66 branch — all three identical):
/// `treeStyle == 14` (the glowing-mushroom ground, `WorldGen.cs:63549` —
/// `case 70: treeStyle = 14;`)
/// lights the marker tile `(x, y)` with
/// `num = (float)_rand.Next(28, 42) * 0.005f + (270 - mouseTextColor) / 1000f`
/// then `(0.1, 0.2 + num/2, 0.7 + num)` unpainted, or the paint colour's
/// `R/G/B / 255f` painted. The draw happens AFTER `EmitTreeLeaves` and
/// BEFORE the canopy sprite (`:8280-8298`), once per marker.
///
/// `rng` is `TileDrawing._rand` — a `UnifiedRandom` (`TileDrawing.cs:104`
/// declared, `:191` constructed), not `Main.rand`. Only when
/// `tree_style == 14` does it consume one `Next(28, 42)`.
pub(crate) fn mushroom_tree_light(
    tree_style: usize,
    paint: u8,
    mouse_text_color: u8,
    rng: &mut UnifiedRandom,
) -> Option<[f32; 3]> {
    if tree_style != 14 {
        return None;
    }
    // `:8283` — one Next(28, 42) draw, then the mouseTextColor offset.
    let num = rng.next_range(28, 42) as f32 * 0.005
        + (270.0 - mouse_text_color as f32) / 1000.0;
    if paint == 0 {
        // `:8287` — the unpainted flicker.
        Some([0.1, 0.2 + num / 2.0, 0.7 + num])
    } else {
        // `:8291-8294` — `WorldGen.paintColor(tile.color())` bytes / 255.
        Some(tr_core::tile_light::paint_color(paint))
    }
}

/// The `DelegateMethods` statics the tile-cast delegates read
/// (`DelegateMethods.cs:418-422` — `v3_1` the colour, `v2_1` the origin,
/// `f_1` the range). The laser/hook draw passes set them before
/// `Utils.PlotTileLine`; the port carries them as an explicit env so the
/// casts stay pure.
#[derive(Clone, Copy)]
pub(crate) struct CastLightEnv {
    /// `DelegateMethods.v3_1` — the light colour.
    pub rgb: [f32; 3],
    /// `DelegateMethods.v2_1` — the distance origin (tile coords).
    pub origin: Vec2,
    /// `DelegateMethods.f_1` — the range divisor / radius.
    pub range: f32,
}

/// `WorldGen.SolidTile`'s open-test the casts share: a tile is "open" when
/// it is absent, inactive, actuated, a solid-top, or not solid
/// (`DelegateMethods.cs:739`/`:774`/`:795`). `None` (out of array) is open.
#[inline]
fn tile_is_open(world: &tr_core::World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return true;
    };
    !t.active()
        || t.inactive()
        || tr_core::tiledata::TILE_SOLID_TOP.has(t.kind)
        || !tr_core::tiledata::TILE_SOLID.has(t.kind)
}

/// `DelegateMethods.CastLight` (`DelegateMethods.cs:715-727`): bounds +
/// null gate, then an unconditional `AddLight(x, y, v3_1)`. Returns the
/// C# `bool` (false only when out of bounds / null).
pub(crate) fn cast_light(
    world: &tr_core::World,
    x: i32,
    y: i32,
    env: &CastLightEnv,
    out: &mut Vec<(i32, i32, [f32; 3])>,
) -> bool {
    if x < 0 || x >= world.width || y < 0 || y >= world.height {
        return false; // `:717-720`
    }
    if world.tile(x, y).is_none() {
        return false; // `:721-724`
    }
    out.push((x, y, env.rgb)); // `:725`
    true
}

/// `Utils.PlotTileLine(start, end, width, DelegateMethods.CastLight)`: the
/// shared Bresenham centre line + width band (`storm_lightning::
/// plot_tile_line`, `Utils.cs:2445-2485`) driven with [`cast_light`] —
/// every in-bounds tile on the band gets `rgb` and an out-of-bounds cell
/// aborts the walk (the C# `false` return). `rgb` is the
/// `DelegateMethods.v3_1` colour the C# caller sets before the walk.
pub(crate) fn cast_light_line(
    world: &tr_core::World,
    start: Vec2,
    end: Vec2,
    width: f32,
    rgb: [f32; 3],
    out: &mut Vec<(i32, i32, [f32; 3])>,
) {
    let env = CastLightEnv {
        rgb,
        origin: Vec2::ZERO,
        range: 0.0,
    };
    crate::storm_lightning::plot_tile_line(
        (start.x as f64, start.y as f64),
        (end.x as f64, end.y as f64),
        width as f64,
        &mut |x, y| cast_light(world, x, y, &env, out),
    );
}

/// `DelegateMethods.CastLightOpen` (`DelegateMethods.cs:729-744`): bounds +
/// null gate, then lights only an OPEN tile; always returns true once in
/// bounds (the open-test gates the light, not the return).
pub(crate) fn cast_light_open(
    world: &tr_core::World,
    x: i32,
    y: i32,
    env: &CastLightEnv,
    out: &mut Vec<(i32, i32, [f32; 3])>,
) -> bool {
    if x < 0 || x >= world.width || y < 0 || y >= world.height {
        return false;
    }
    if world.tile(x, y).is_none() {
        return false;
    }
    if tile_is_open(world, x, y) {
        out.push((x, y, env.rgb)); // `:741`
    }
    true // `:743`
}

/// `DelegateMethods.CastLightOpen_StopForSolids`
/// (`DelegateMethods.cs:785-803`): like [`cast_light_open`] but returns
/// FALSE on a solid tile (the walk stops). The `new Vector2(x, y)` at
/// `:798` is a dead expression in the C# — dropped.
pub(crate) fn cast_light_open_stop_for_solids(
    world: &tr_core::World,
    x: i32,
    y: i32,
    env: &CastLightEnv,
    out: &mut Vec<(i32, i32, [f32; 3])>,
) -> bool {
    if x < 0 || x >= world.width || y < 0 || y >= world.height {
        return false;
    }
    if world.tile(x, y).is_none() {
        return false;
    }
    if tile_is_open(world, x, y) {
        out.push((x, y, env.rgb)); // `:799`
        return true;
    }
    false
}

/// `DelegateMethods.CastLightOpen_StopForSolids_ScaleWithDistance`
/// (`DelegateMethods.cs:764-783`): the open-stop cast whose colour scales
/// by `Lerp(0.65, 1, Distance((x,y), v2_1) / f_1)` (`:778`).
pub(crate) fn cast_light_open_stop_scale(
    world: &tr_core::World,
    x: i32,
    y: i32,
    env: &CastLightEnv,
    out: &mut Vec<(i32, i32, [f32; 3])>,
) -> bool {
    if x < 0 || x >= world.width || y < 0 || y >= world.height {
        return false;
    }
    if world.tile(x, y).is_none() {
        return false;
    }
    if tile_is_open(world, x, y) {
        let dist = Vec2::new(x as f32, y as f32).distance(env.origin);
        let t = dist / env.range;
        let scale = 0.65 + (1.0 - 0.65) * t; // MathHelper.Lerp(0.65, 1, t) `:778`
        let rgb = [env.rgb[0] * scale, env.rgb[1] * scale, env.rgb[2] * scale];
        out.push((x, y, rgb)); // `:779`
        return true;
    }
    false
}

/// `DelegateMethods.SpreadLightOpen_StopForSolids`
/// (`DelegateMethods.cs:805-820`): the radius-gated spread. The condition at
/// `:812` is `tile == null || tile.active() || tile.inActive() ||
/// tileSolidTop || !tileSolid`: it lights a SOLID/actuated/solid-top/non-solid
/// tile (the `active()` term is POSITIVE, unlike the `!active()` open-test the
/// other casts use). The C# has no bounds check — `Main.tile` is a raw
/// `Tile[,]` (`Main.cs:1714`), so an off-array coord throws
/// `IndexOutOfRangeException` rather than reading a null tile; the port
/// rejects it instead (the same stand-in as the other casts). Returns false
/// past the radius, out of bounds, or on an inactive plain-open tile.
pub(crate) fn spread_light_open_stop(
    world: &tr_core::World,
    x: i32,
    y: i32,
    env: &CastLightEnv,
    out: &mut Vec<(i32, i32, [f32; 3])>,
) -> bool {
    if Vec2::new(x as f32, y as f32).distance(env.origin) > env.range {
        return false; // `:807-810`
    }
    if x < 0 || x >= world.width || y < 0 || y >= world.height {
        // `:812` has no bounds check; `Main.tile[x, y]` (`Main.cs:1714`)
        // throws off the edge — the port refuses instead. (The port has no
        // in-bounds null tiles, so the C# `tile == null` term is vacuous.)
        return false;
    }
    let Some(t) = world.tile(x, y) else {
        return false; // unreachable in bounds
    };
    let lit = t.active()
        || t.inactive()
        || tr_core::tiledata::TILE_SOLID_TOP.has(t.kind)
        || !tr_core::tiledata::TILE_SOLID.has(t.kind);
    if lit {
        out.push((x, y, env.rgb)); // `:816`
        return true;
    }
    false
}

/// C0966/C0967 — reusable `FloodFillTile` scratch (`Utils.cs:2546-2549`:
/// the static `_floodFillQueue1` / `_floodFillQueue2` lists and the
/// `_floodFillBitset` are reused across calls). `seen` is a stamp grid over
/// the flood fill's bounded neighbourhood (no clear pass needed) and `queue`
/// is a head-indexed FIFO reused as-is.
#[derive(Default)]
struct FloodScratch {
    seen: Vec<u32>,
    stamp: u32,
    queue: Vec<(i32, i32)>,
}

std::thread_local! {
    static FLOOD_SCRATCH: std::cell::RefCell<FloodScratch> =
        std::cell::RefCell::new(FloodScratch::default());
}

/// `Utils.FloodFillTile` (`Utils.cs:2540-2584`) driven with
/// `DelegateMethods.SpreadLightOpen_StopForSolids` (`:805-820`): the 870 Fairy
/// Glowstick's radius-4.5 light spread (`Projectile.cs:16673-16681`). Starts
/// at the tile `(px, py)` (`Center.ToTileCoordinates()`), lights every tile
/// [`spread_light_open_stop`] accepts and expands the four neighbours in the
/// C# left/right/up/down order. RNG-free.
pub(crate) fn flood_fill_light_open_stop(
    world: &tr_core::World,
    px: i32,
    py: i32,
    env: &CastLightEnv,
    out: &mut Vec<(i32, i32, [f32; 3])>,
) {
    FLOOD_SCRATCH.with(|cell| {
        flood_fill_light_open_stop_into(
            &mut cell.borrow_mut(),
            world,
            px,
            py,
            env,
            out,
        );
    });
}

/// [`flood_fill_light_open_stop`] over an explicit scratch, so the walk is
/// testable and the steady-state reuse is observable.
fn flood_fill_light_open_stop_into(
    scratch: &mut FloodScratch,
    world: &tr_core::World,
    px: i32,
    py: i32,
    env: &CastLightEnv,
    out: &mut Vec<(i32, i32, [f32; 3])>,
) {
    // `:2542-2545` — `if (!WorldGen.InWorld(point)) return;`.
    if world.tile(px, py).is_none() {
        return;
    }
    // The walk only expands a cell [`spread_light_open_stop`] accepts, whose
    // Euclidean distance from `env.origin` is <= `env.range`; a neighbour of
    // such a cell is within `range + 1`. Union that box with the start cell
    // and clip to the world (out-of-bounds neighbours are never queued).
    let lo_x = ((env.origin.x - env.range).floor() as i32)
        .saturating_sub(1)
        .min(px)
        .max(0);
    let hi_x = ((env.origin.x + env.range).ceil() as i32)
        .saturating_add(1)
        .max(px)
        .min(world.width - 1);
    let lo_y = ((env.origin.y - env.range).floor() as i32)
        .saturating_sub(1)
        .min(py)
        .max(0);
    let hi_y = ((env.origin.y + env.range).ceil() as i32)
        .saturating_add(1)
        .max(py)
        .min(world.height - 1);
    let gw = (hi_x - lo_x + 1) as usize;
    let cells = gw * (hi_y - lo_y + 1) as usize;
    if scratch.seen.len() < cells {
        scratch.seen.resize(cells, 0);
    }
    scratch.stamp = scratch.stamp.wrapping_add(1);
    if scratch.stamp == 0 {
        scratch.seen.fill(0);
        scratch.stamp = 1;
    }
    let stamp = scratch.stamp;
    let idx = |x: i32, y: i32| (y - lo_y) as usize * gw + (x - lo_x) as usize;
    scratch.queue.clear();
    scratch.queue.push((px, py));
    scratch.seen[idx(px, py)] = stamp;
    let mut head = 0usize;
    while head < scratch.queue.len() {
        let (x, y) = scratch.queue[head];
        head += 1;
        if !spread_light_open_stop(world, x, y, env, out) {
            continue;
        }
        for (nx, ny) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
            if nx < lo_x || nx > hi_x || ny < lo_y || ny > hi_y {
                continue;
            }
            let i = idx(nx, ny);
            if world.tile(nx, ny).is_some() && scratch.seen[i] != stamp {
                scratch.seen[i] = stamp;
                scratch.queue.push((nx, ny));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn w4_e8_the_two_tile_anchors_differ_below_zero() {
        // `(int)(v/16f)` truncates the quotient; `(int)v >> 4` floors.
        let v = Vec2::new(-20.0, -20.0);
        assert_eq!(vector_tile(v), (-1, -1)); // -1.25 -> -1
        assert_eq!(shift_tile(v), (-2, -2)); // -20 >> 4 = -2
        let v = Vec2::new(20.0, 33.0);
        assert_eq!(vector_tile(v), (1, 2));
        assert_eq!(shift_tile(v), (1, 2));
    }

    #[test]
    fn w4_e8_the_christmas_hook_lights_four_rotating_colours() {
        // Hook centre (160, 160), mount (160, 320): the walk steps +16 y
        // per link; links at y=160/176/192/208 light tiles (10, 10..13)
        // with the 0/1/2/3 colours, then the index wraps.
        let mut out = Vec::new();
        christmas_hook_chain_lights(Vec2::new(160.0, 160.0), Vec2::new(160.0, 320.0), &mut out);
        // The walk exits when the remaining distance < 30: from 160 the
        // links are 160,176,192,208,224,240,256,272,288 (dist 32 at 288,
        // then 304 leaves 16 < 30). Nine links, colours wrap 0..3,0..3,0.
        assert_eq!(out.len(), 9);
        assert_eq!(out[0], (10, 10, [0.0, 0.2, 0.2]));
        assert_eq!(out[1], (10, 11, [0.1, 0.2, 0.0]));
        assert_eq!(out[2], (10, 12, [0.2, 0.1, 0.0]));
        assert_eq!(out[3], (10, 13, [0.2, 0.0, 0.2]));
        assert_eq!(out[4], (10, 14, [0.0, 0.2, 0.2]));
        assert_eq!(out[8], (10, 18, [0.0, 0.2, 0.2]));
    }

    #[test]
    fn w4_e8_the_christmas_hook_walk_is_rng_free_and_short_hooks_stay_dark() {
        // A hook closer than 30 px to the mount never lights (`:29740`).
        let mut out = Vec::new();
        christmas_hook_chain_lights(Vec2::new(160.0, 300.0), Vec2::new(160.0, 320.0), &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn w4_e8_the_illuminant_hook_lights_every_stepped_link() {
        // Chain height 24 (the Chains[2] sheet), centre (160,160), mount
        // (160,320): the gate runs BEFORE the step, the light AFTER it.
        let mut out = Vec::new();
        illuminant_hook_chain_lights(
            Vec2::new(160.0, 160.0),
            Vec2::new(160.0, 320.0),
            24.0,
            &mut out,
        );
        // Steps: 184,208,232,256,280,304 — at 304 the remaining dist is
        // 16 < 25, but the light at 304 was pushed on the PREVIOUS pass
        // (gate at 280: dist 40 >= 25 -> step to 304, light 304; next
        // gate dist 16 < 25 breaks). Six lights, all (0.2, 0, 0.175).
        assert_eq!(out.len(), 6);
        assert_eq!(out[0], (10, 11, [0.2, 0.0, 0.175])); // 184/16 = 11.5
        assert_eq!(out[5], (10, 19, [0.2, 0.0, 0.175])); // 304/16 = 19
        assert!(out.iter().all(|&(_, _, c)| c == [0.2, 0.0, 0.175]));
    }

    #[test]
    fn w4_e8_the_mushroom_flicker_draws_once_and_reads_the_mouse_colour() {
        // treeStyle 14, unpainted, mouseTextColor 255: num =
        // Next(28,42)*0.005 + (270-255)/1000. Pin the stream on a twin.
        let mut rng = UnifiedRandom::new(7);
        let mut twin = UnifiedRandom::new(7);
        let draw = twin.next_range(28, 42) as f32;
        let got = mushroom_tree_light(14, 0, 255, &mut rng).expect("style 14 lights");
        let num = draw * 0.005 + 15.0 / 1000.0;
        assert_eq!(got, [0.1, 0.2 + num / 2.0, 0.7 + num]);
        // The stream advanced exactly one draw.
        assert_eq!(rng.next_range(0, 1000), twin.next_range(0, 1000));
    }

    #[test]
    fn w4_e8_the_painted_mushroom_uses_the_paint_bytes_and_other_styles_skip() {
        let mut rng = UnifiedRandom::new(7);
        let mut twin = UnifiedRandom::new(7);
        let _ = twin.next_range(28, 42); // the one argument draw
        // Painted: the draw still happens (the C# computes num before the
        // paint branch), but the colour is the paint table's.
        let got = mushroom_tree_light(14, 1, 255, &mut rng).expect("painted lights");
        assert_eq!(got, tr_core::tile_light::paint_color(1));
        assert_eq!(rng.next_range(0, 1000), twin.next_range(0, 1000));
        // Non-mushroom styles draw NOTHING and return None.
        let mut rng2 = UnifiedRandom::new(7);
        let mut twin2 = UnifiedRandom::new(7);
        assert!(mushroom_tree_light(0, 0, 255, &mut rng2).is_none());
        assert_eq!(rng2.next_range(0, 1000), twin2.next_range(0, 1000));
    }

    // ---- The five DelegateMethods casts (DelegateMethods.cs:715-820). ----
    // Fixture kinds are pinned against the GENERATED tables so a table regen
    // that moved a membership fails loudly here instead of silently flipping
    // an open/solid verdict: 1 Stone (solid), 19 Platform (solid-top),
    // 4 Torch (active-able, NOT solid).

    fn cast_world() -> tr_core::World {
        use tr_core::tiledata::{TILE_SOLID, TILE_SOLID_TOP};
        assert!(TILE_SOLID.has(1) && !TILE_SOLID_TOP.has(1));
        assert!(TILE_SOLID_TOP.has(19));
        assert!(!TILE_SOLID.has(4));
        let mut w = tr_core::World::new("t".into(), 64, 64);
        // (10, 10): an active solid stone — the closed tile.
        let t = w.tile_mut(10, 10).unwrap();
        t.kind = 1;
        t.flags |= tr_core::tile::FLAG_ACTIVE;
        // (11, 10): an actuated stone — open via inActive().
        let t = w.tile_mut(11, 10).unwrap();
        t.kind = 1;
        t.flags |= tr_core::tile::FLAG_ACTIVE | tr_core::tile::FLAG_INACTIVE;
        // (12, 10): an active platform — open via tileSolidTop.
        let t = w.tile_mut(12, 10).unwrap();
        t.kind = 19;
        t.flags |= tr_core::tile::FLAG_ACTIVE;
        // (13, 10): an active torch — open via !tileSolid.
        let t = w.tile_mut(13, 10).unwrap();
        t.kind = 4;
        t.flags |= tr_core::tile::FLAG_ACTIVE;
        // (14, 10): plain absent dirt (default Tile, kind 0 solid, !active).
        w
    }

    fn env() -> CastLightEnv {
        CastLightEnv {
            rgb: [0.3, 0.6, 0.9],
            origin: Vec2::new(0.0, 0.0),
            range: 10.0,
        }
    }

    #[test]
    fn w4_e8_cast_light_lights_solids_too_and_bounds_gate_the_return() {
        // `:715-727` — no open-test: the solid stone lights, and only the
        // bounds/null gate returns false (the port's World has no null tiles
        // in bounds; `world.tile` is None exactly out of the array).
        let w = cast_world();
        let mut out = Vec::new();
        assert!(cast_light(&w, 10, 10, &env(), &mut out));
        assert_eq!(out, vec![(10, 10, [0.3, 0.6, 0.9])]);
        assert!(!cast_light(&w, -1, 10, &env(), &mut out));
        assert!(!cast_light(&w, 64, 10, &env(), &mut out));
        assert!(!cast_light(&w, 10, 64, &env(), &mut out));
        assert_eq!(out.len(), 1);
    }

    #[test]
    fn cast_light_line_walks_the_width_band_and_lights_solids() {
        // `Utils.cs:2445-2485` + `DelegateMethods.cs:715-727`: a 16-px ray at
        // y=160 (tile row 10) from x=160 to 176, width 8 -> band corners
        // (160,156)=(10,9) and (160,164)=(10,10) around start (10,10), end
        // (11,10). `PlotLine` (`Utils.cs:2369`) is END-EXCLUSIVE (`i != x1`),
        // so the outer walk plots x=10 only and its jump:false inner walk
        // (`(10,9)->(10,10)`, swapped to y-major) plots y=9 only -> (10,9).
        // CastLight lights solids too (the stone at (10,10) is never visited).
        let w = cast_world();
        let mut out = Vec::new();
        cast_light_line(
            &w,
            Vec2::new(160.0, 160.0),
            Vec2::new(176.0, 160.0),
            8.0,
            [0.3, 0.6, 0.9],
            &mut out,
        );
        let mut cells: Vec<(i32, i32)> = out.iter().map(|&(x, y, _)| (x, y)).collect();
        cells.sort();
        assert_eq!(cells, vec![(10, 9)]);
        assert!(out.iter().all(|&(_, _, c)| c == [0.3, 0.6, 0.9]));
        // Out of the 64-wide array: the ray's tiles are x 62..=67 at y=62;
        // (62,62) and (63,62) are in bounds and light, then `CastLight`
        // returns false at x=64 -> the walk aborts, nothing past it lights.
        let mut oob = Vec::new();
        cast_light_line(
            &w,
            Vec2::new(1000.0, 1000.0),
            Vec2::new(1100.0, 1000.0),
            8.0,
            [0.3, 0.6, 0.9],
            &mut oob,
        );
        assert_eq!(
            oob.iter().map(|&(x, y, _)| (x, y)).collect::<Vec<_>>(),
            vec![(62, 62), (63, 62)]
        );
    }

    #[test]
    fn w4_e8_cast_light_open_gates_the_light_not_the_return() {
        // `:729-744` — the four open arms (!active / inActive / solidTop /
        // !solid) each light; the closed stone does NOT light but the C#
        // still returns true (`:743`).
        let w = cast_world();
        let mut out = Vec::new();
        for x in [11, 12, 13, 14] {
            assert!(cast_light_open(&w, x, 10, &env(), &mut out));
        }
        assert_eq!(
            out.iter().map(|&(x, _, _)| x).collect::<Vec<_>>(),
            vec![11, 12, 13, 14]
        );
        assert!(cast_light_open(&w, 10, 10, &env(), &mut out)); // solid: true…
        assert_eq!(out.len(), 4); // …but no fifth light.
        assert!(!cast_light_open(&w, -1, 0, &env(), &mut out));
    }

    #[test]
    fn w4_e8_cast_light_stop_for_solids_returns_false_on_the_stone() {
        // `:785-803` — open lights + true, solid stops the walk (false).
        let w = cast_world();
        let mut out = Vec::new();
        assert!(cast_light_open_stop_for_solids(&w, 11, 10, &env(), &mut out));
        assert!(!cast_light_open_stop_for_solids(&w, 10, 10, &env(), &mut out));
        assert!(!cast_light_open_stop_for_solids(&w, 0, -1, &env(), &mut out));
        assert_eq!(out, vec![(11, 10, [0.3, 0.6, 0.9])]);
    }

    #[test]
    fn w4_e8_cast_light_scale_lerps_unclamped_from_the_origin() {
        // `:764-783` — Lerp(0.65, 1, Distance((x,y), v2_1) / f_1). At (3, 4)
        // the distance is 5, t = 0.5; MathHelper.Lerp does NOT clamp, so a
        // tile past f_1 scales ABOVE 1 (the mirror expression pins the exact
        // f32 op order: value1 + (value2 - value1) * amount).
        let mut w = cast_world();
        let t = w.tile_mut(3, 4).unwrap();
        t.kind = 4; // open (non-solid)
        t.flags |= tr_core::tile::FLAG_ACTIVE;
        let e = CastLightEnv {
            rgb: [1.0, 2.0, 4.0],
            origin: Vec2::new(0.0, 0.0),
            range: 10.0,
        };
        let mut out = Vec::new();
        assert!(cast_light_open_stop_scale(&w, 3, 4, &e, &mut out));
        let scale = 0.65f32 + (1.0f32 - 0.65f32) * (5.0f32 / 10.0f32);
        assert_eq!(out[0], (3, 4, [scale, 2.0 * scale, 4.0 * scale]));
        // Past the range: t = 1.5 -> scale 1.175 > 1, still lit (no clamp).
        let t = w.tile_mut(9, 12).unwrap(); // dist 15
        t.kind = 4;
        t.flags |= tr_core::tile::FLAG_ACTIVE;
        assert!(cast_light_open_stop_scale(&w, 9, 12, &e, &mut out));
        let scale = 0.65f32 + (1.0f32 - 0.65f32) * (15.0f32 / 10.0f32);
        assert!(scale > 1.0);
        assert_eq!(out[1], (9, 12, [scale, 2.0 * scale, 4.0 * scale]));
        // The solid stone stops the scaled walk too (`:774`/`:779`).
        assert!(!cast_light_open_stop_scale(&w, 10, 10, &e, &mut out));
        assert_eq!(out.len(), 2);
    }

    #[test]
    fn w4_e8_spread_light_keeps_the_c_quirks_no_bounds_positive_active() {
        // `:805-820` — the two kept IN-BOUNDS quirks: (2) the condition's
        // `tile.active()` term is POSITIVE — an active SOLID stone lights
        // (unlike every CastLightOpen* arm); (3) a plain absent SOLID-kind tile
        // (default dirt, !active, !inActive, solid, not solid-top) is the one
        // false case in bounds. The old "no bounds check lights an
        // out-of-array null tile" quirk is un-C#-possible: `Main.tile` is a raw
        // `Tile[,]` (`Main.cs:1714`), so an off-array coord throws
        // `IndexOutOfRangeException` rather than reading a null tile; the port
        // refuses OOB, matching the sibling casts (c1204).
        let mut w = cast_world();
        // Quirk 2 needs a solid inside the origin's 10-tile radius; the
        // cast_world stone at (10,10) is 14.1 away and correctly fails the
        // radius gate (`:807-810`), so plant one at (6,6).
        {
            let t = w.tile_mut(6, 6).unwrap();
            t.kind = 1;
            t.flags |= tr_core::tile::FLAG_ACTIVE;
        }
        let mut out = Vec::new();
        // Quirk 2: the active solid stone lights.
        assert!(spread_light_open_stop(&w, 6, 6, &env(), &mut out));
        // The OOB probe is refused (`Main.tile[-1, 0]` would throw in C#).
        assert!(!spread_light_open_stop(&w, -1, 0, &env(), &mut out));
        assert_eq!(out, vec![(6, 6, [0.3, 0.6, 0.9])]);
        // Quirk 3: the absent dirt tile at (0, 1) fails all four terms.
        assert!(!spread_light_open_stop(&w, 0, 1, &env(), &mut out));
        // The radius gate (`:807-810`): distance 15 > 10 -> false, no light.
        assert!(!spread_light_open_stop(&w, 9, 12, &env(), &mut out));
        assert_eq!(out.len(), 1);
    }

    #[test]
    fn flood_fill_light_open_stop_spreads_to_open_tiles_and_stops_at_solids() {
        // `Utils.cs:2540-2584` + `DelegateMethods.cs:805-820` — the 870
        // Glowstick's radius-4.5 spread: open (active non-solid torch) tiles
        // light and expand; an inactive solid stone tile stops the branch.
        let mut w = cast_world();
        for (x, y) in [(5, 5), (6, 5), (5, 6)] {
            let t = w.tile_mut(x, y).unwrap();
            t.kind = 4; // open (non-solid)
            t.flags |= tr_core::tile::FLAG_ACTIVE;
        }
        {
            let t = w.tile_mut(7, 5).unwrap();
            t.kind = 1; // inactive solid stone — the stop
            t.flags &= !tr_core::tile::FLAG_ACTIVE;
        }
        let e = CastLightEnv {
            rgb: [0.3, 0.6, 0.9],
            origin: Vec2::new(5.0, 5.0),
            range: 4.5,
        };
        let mut out = Vec::new();
        flood_fill_light_open_stop(&w, 5, 5, &e, &mut out);
        let mut cells: Vec<(i32, i32)> = out.iter().map(|&(x, y, _)| (x, y)).collect();
        cells.sort();
        assert_eq!(cells, vec![(5, 5), (5, 6), (6, 5)]);
        assert!(out.iter().all(|&(_, _, c)| c == [0.3, 0.6, 0.9]));
    }

    /// C0966 — the flood fill reuses its reusable stamp grid + FIFO queue
    /// (`Utils.cs:2546-2549` static queues/bitset) with no reallocation on a
    /// steady-state call, and matches the public walk.
    #[test]
    fn a5_c0966_flood_fill_scratch_is_reused_and_matches_walk() {
        let mut w = cast_world();
        for (x, y) in [(5, 5), (6, 5), (5, 6)] {
            let t = w.tile_mut(x, y).unwrap();
            t.kind = 4;
            t.flags |= tr_core::tile::FLAG_ACTIVE;
        }
        {
            let t = w.tile_mut(7, 5).unwrap();
            t.kind = 1;
            t.flags &= !tr_core::tile::FLAG_ACTIVE;
        }
        let e = CastLightEnv {
            rgb: [0.3, 0.6, 0.9],
            origin: Vec2::new(5.0, 5.0),
            range: 4.5,
        };
        let mut scratch = FloodScratch::default();
        let mut first = Vec::new();
        flood_fill_light_open_stop_into(&mut scratch, &w, 5, 5, &e, &mut first);
        let mut second = Vec::new();
        flood_fill_light_open_stop(&w, 5, 5, &e, &mut second);
        assert_eq!(first, second);
        let mut cells: Vec<(i32, i32)> = first.iter().map(|&(x, y, _)| (x, y)).collect();
        cells.sort();
        assert_eq!(cells, vec![(5, 5), (5, 6), (6, 5)]);
        let (sptr, scap) = (scratch.seen.as_ptr(), scratch.seen.capacity());
        let (qptr, qcap) = (scratch.queue.as_ptr(), scratch.queue.capacity());
        let mut third = Vec::new();
        flood_fill_light_open_stop_into(&mut scratch, &w, 5, 5, &e, &mut third);
        assert_eq!(third, first);
        assert_eq!(scratch.seen.as_ptr(), sptr, "stamp-grid buffer reused");
        assert_eq!(scratch.seen.capacity(), scap);
        assert_eq!(scratch.queue.as_ptr(), qptr, "queue buffer reused");
        assert_eq!(scratch.queue.capacity(), qcap);
    }

    /// C0967 — a second origin on the same scratch sees a fresh visited set
    /// (the stamp advances) and matches a brand-new scratch's walk order.
    #[test]
    fn a5_c0967_flood_fill_second_origin_resets_visited() {
        let mut w = tr_core::World::new("flood".into(), 64, 64);
        for x in 2..=13 {
            for y in 2..=13 {
                let t = w.tile_mut(x, y).unwrap();
                t.kind = 4; // active non-solid: open and expanding
                t.flags |= tr_core::tile::FLAG_ACTIVE;
            }
        }
        let rgb = [0.3, 0.6, 0.9];
        let mut scratch = FloodScratch::default();
        let mut a = Vec::new();
        flood_fill_light_open_stop_into(
            &mut scratch,
            &w,
            5,
            5,
            &CastLightEnv {
                rgb,
                origin: Vec2::new(5.0, 5.0),
                range: 4.5,
            },
            &mut a,
        );
        let mut b = Vec::new();
        flood_fill_light_open_stop_into(
            &mut scratch,
            &w,
            8,
            8,
            &CastLightEnv {
                rgb,
                origin: Vec2::new(8.0, 8.0),
                range: 4.5,
            },
            &mut b,
        );
        let mut fresh = FloodScratch::default();
        let mut b_fresh = Vec::new();
        flood_fill_light_open_stop_into(
            &mut fresh,
            &w,
            8,
            8,
            &CastLightEnv {
                rgb,
                origin: Vec2::new(8.0, 8.0),
                range: 4.5,
            },
            &mut b_fresh,
        );
        assert!(!b.is_empty());
        assert_eq!(b, b_fresh, "the second origin must reuse the scratch cleanly");
    }

    // ---- W4-g18: the full hand-derived oracle replayed against the PRODUCTION
    // `christmas_hook_chain_lights` (the integration mirror in
    // `tests/main_addlight_batch1.rs` cannot import this binary crate's module). ----

    /// Hand-derived f32-exact fixtures: (centre, mount, expected lights).
    /// The tile sequence for the diagonal case pins the f32 rounding at
    /// the near-boundary links (e.g. link 10 sits at x=95.99999 -> tile 5,
    /// NOT 96 -> tile 6; link 15 at y=192.00003 -> tile 12).
    const ORACLE_FIXTURES: &[(Vec2, Vec2, &[(i32, i32, [f32; 3])])] = &[
        // A: the straight 160 px drop - 9 links, colours wrap 0..3,0..3,0;
        // exit at remaining 16 < 30.
        (
            Vec2::new(160.0, 160.0),
            Vec2::new(160.0, 320.0),
            &[
                (10, 10, [0.0, 0.2, 0.2]),
                (10, 11, [0.1, 0.2, 0.0]),
                (10, 12, [0.2, 0.1, 0.0]),
                (10, 13, [0.2, 0.0, 0.2]),
                (10, 14, [0.0, 0.2, 0.2]),
                (10, 15, [0.1, 0.2, 0.0]),
                (10, 16, [0.2, 0.1, 0.0]),
                (10, 17, [0.2, 0.0, 0.2]),
                (10, 18, [0.0, 0.2, 0.2]),
            ],
        ),
        // B: a hook closer than 30 px never lights (`:29740` exit first).
        (Vec2::new(160.0, 300.0), Vec2::new(160.0, 320.0), &[]),
        // C: 150 px - 8 links (the 9th gate reads 22 < 30 after the step).
        (
            Vec2::new(160.0, 160.0),
            Vec2::new(160.0, 310.0),
            &[
                (10, 10, [0.0, 0.2, 0.2]),
                (10, 11, [0.1, 0.2, 0.0]),
                (10, 12, [0.2, 0.1, 0.0]),
                (10, 13, [0.2, 0.0, 0.2]),
                (10, 14, [0.0, 0.2, 0.2]),
                (10, 15, [0.1, 0.2, 0.0]),
                (10, 16, [0.2, 0.1, 0.0]),
                (10, 17, [0.2, 0.0, 0.2]),
            ],
        ),
        // D: negative x - the truncate-first anchor reads -165 -> -10
        // (NOT -11: `>> 4` would floor; the source form is `(int)v / 16`).
        (
            Vec2::new(-165.0, 0.0),
            Vec2::new(-165.0, 160.0),
            &[
                (-10, 0, [0.0, 0.2, 0.2]),
                (-10, 1, [0.1, 0.2, 0.0]),
                (-10, 2, [0.2, 0.1, 0.0]),
                (-10, 3, [0.2, 0.0, 0.2]),
                (-10, 4, [0.0, 0.2, 0.2]),
                (-10, 5, [0.1, 0.2, 0.0]),
                (-10, 6, [0.2, 0.1, 0.0]),
                (-10, 7, [0.2, 0.0, 0.2]),
                (-10, 8, [0.0, 0.2, 0.2]),
            ],
        ),
    ];

    #[test]
    fn w4_g18_production_332_walk_replays_the_hand_derived_fixtures() {
        for (center, mount, expected) in ORACLE_FIXTURES {
            let mut out = Vec::new();
            christmas_hook_chain_lights(*center, *mount, &mut out);
            assert_eq!(out.as_slice(), *expected, "centre {center:?} mount {mount:?}");
        }
    }

    #[test]
    fn w4_g18_production_diagonal_walk_pins_the_f32_boundary_links() {
        // (0,0) -> (300,400): the 500 px diagonal, 16 px strides - 30 links.
        let mut out = Vec::new();
        christmas_hook_chain_lights(Vec2::ZERO, Vec2::new(300.0, 400.0), &mut out);
        let tiles: Vec<(i32, i32)> = out.iter().map(|&(x, y, _)| (x, y)).collect();
        assert_eq!(
            tiles,
            vec![
                (0, 0), (0, 0), (1, 1), (1, 2), (2, 3), (3, 4), (3, 4),
                (4, 5), (4, 6), (5, 7), (5, 8), (6, 8), (7, 9), (7, 10),
                (8, 11), (9, 12), (9, 12), (10, 13), (10, 14), (11, 15),
                (12, 16), (12, 16), (13, 17), (13, 18), (14, 19), (15, 19),
                (15, 20), (16, 21), (16, 22), (17, 23),
            ]
        );
        // The colours cycle 0,1,2,3 for all 30 links (30 = 7 full 4-row
        // cycles + rows 0,1: link i uses row i % 4, so the last two links
        // i=28,29 are rows 0 then 1).
        let rows = [
            [0.0f32, 0.2, 0.2],
            [0.1, 0.2, 0.0],
            [0.2, 0.1, 0.0],
            [0.2, 0.0, 0.2],
        ];
        assert_eq!(out.len(), 30);
        for (i, &(_, _, c)) in out.iter().enumerate() {
            assert_eq!(c, rows[i % 4], "link {i}");
        }
    }

    #[test]
    fn w4_g18_production_nan_hook_stays_dark_and_colours_are_verbatim() {
        // `:29745-29749` - a NaN distance exits before any light.
        let mut nan_out = Vec::new();
        christmas_hook_chain_lights(
            Vec2::new(f32::NAN, f32::NAN),
            Vec2::new(160.0, 320.0),
            &mut nan_out,
        );
        assert!(nan_out.is_empty());
        // The rows as written at Main.cs:29754/29758/29762/29766, and the
        // FIRST light rides the pre-step position (`:29750` before `:29768`).
        let mut out = Vec::new();
        christmas_hook_chain_lights(Vec2::new(160.0, 160.0), Vec2::new(160.0, 320.0), &mut out);
        assert_eq!(out[0], (10, 10, [0.0, 0.2, 0.2])); // `0f, 0.2f, 0.2f`
        assert_eq!(out[1].2, [0.1, 0.2, 0.0]); // `0.1f, 0.2f, 0f`
        assert_eq!(out[2].2, [0.2, 0.1, 0.0]); // `0.2f, 0.1f, 0f`
        assert_eq!(out[3].2, [0.2, 0.0, 0.2]); // `0.2f, 0f, 0.2f`
    }
}
