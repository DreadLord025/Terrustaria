//! The meteorite generator (`WorldGen.dropMeteor` + `WorldGen.meteor`,
//! `WorldGen.cs:6183-6495`) and the nightly resolution
//! (`Main.HandleMeteorFall`, `Main.cs:67310-67343`).
//!
//! The vanilla flow: the flag (`WorldGen.spawnMeteor`) raises at the
//! night bookend (`Main.cs:67071`'s `Next(50)` after the boss-2 downing)
//! and at the orb-boss deaths (`NPC.cs:80410-80413`); the 16200-tick dusk
//! resolution clears it and runs `dropMeteor` — the site pick (away
//! from the spawn, the open-sky scan) then the 5-phase ore stamp.

use crate::tile::FLAG_ACTIVE;
use crate::tiledata::{SET_BASIC_CHEST, SET_CLOUDS, SET_PLATFORMS};
use crate::unified_random::UnifiedRandom;
use crate::world::World;

/// `TileID.Meteorite` (`TileID.cs`'s 37).
pub const METEORITE: u16 = 37;

/// `Main.tileDungeon` (`Main.cs:8278-8283`): the dungeon-brick set the site
/// veto refuses (`meteor`'s `:6350`).
const TILE_DUNGEON: [u16; 6] = [41, 43, 44, 677, 678, 679];

/// `Main.cs:67071`'s night roll: `Main.rand.Next(50) == 0 && NPC.downedBoss2` —
/// the `Next(50)` draw happens every `UpdateTime_StartNight` (it is the
/// leftmost operand), the boss flag only gates the flag raise. The stream is
/// `_rngs["UpdateTime"]`: `UpdateTime_StartNight` runs inside `Main.UpdateTime`
/// (`Main.cs:17795`'s swap).
pub fn night_roll(rng: &mut UnifiedRandom, downed_boss2: bool) -> bool {
    rng.next_max(50) == 0 && downed_boss2
}

/// `NPC.cs:80410-80413`'s orb-boss death arm: the guaranteed first
/// (`!downedBoss2`, no draw), the `Next(2) == 0` afterwards. The stream is the
/// caller's — the death arm runs under `UpdateNPCs` (`NPC.checkDead` →
/// `DoDeathEvents` inside `NPC.UpdateNPC`, `Main.cs:17767-17769`), so the
/// npcs pass feeds `UpdateNPCs` (S1-A-11 P3) and the weather site would feed
/// `UpdateTime`.
pub fn boss_death_roll(rng: &mut UnifiedRandom, downed_boss2: bool) -> bool {
    !downed_boss2 || rng.next_max(2) == 0
}

/// The site-scan's decay threshold (`:6229`'s 600 -> the `:6293` 100
/// floor).
const OPEN_SKY_START: f64 = 600.0;
const OPEN_SKY_FLOOR: f64 = 100.0;

/// The destroy-for-meteors tile set (`TileID.cs:489`'s
/// `GetsDestroyedForMeteors`).
const DESTROYED_FOR_METEORS: [u16; 13] = [
    5, 32, 352, 583, 584, 585, 586, 587, 588, 589, 596, 616, 634,
];

fn destroyed_for_meteors(kind: u16) -> bool {
    DESTROYED_FOR_METEORS.contains(&kind)
}

/// The landing-row test (`:6251`): active, live `tileSolid` (`C0660`:
/// `Main.tileSolid[type]` reads `World::tile_solid_live`, so the 484/659
/// live-false slots are honoured), and not a platform.
fn landing_solid(w: &World, x: i32, y: i32) -> bool {
    w.tile(x, y).is_some_and(|t| {
        t.active() && w.tile_solid_live(t.kind) && !SET_PLATFORMS.has(t.kind)
    })
}

/// `WorldGen.InWorld(x, y, 2)` (`:6246`/`:6261`): the two-tile border margin.
fn in_world_margin_2(w: &World, x: i32, y: i32) -> bool {
    x >= 2 && y >= 2 && x < w.width - 2 && y < w.height - 2
}

/// `dropMeteor`'s surface-ore cap (`:6209-6228`): refuse while the active
/// meteorite count above the surface exceeds `400 * maxTilesX / 4200`.
fn surface_ore_exceeds_cap(w: &World) -> bool {
    let cap = (400.0 * (w.width as f64 / 4200.0)) as i32;
    let surface = w.world_surface.ceil() as i32;
    let mut count = 0;
    for x in 5..(w.width - 5) {
        for y in 5..surface {
            if w.tile(x, y)
                .is_some_and(|t| t.active() && t.kind == METEORITE)
            {
                count += 1;
                if count > cap {
                    return true;
                }
            }
        }
    }
    false
}

/// Runs a framing helper (`framing::reframe_tiles_area` /
/// `reframe_walls_area`) on the caller's `genRand` stream. `WorldGen.genRand`
/// IS `Main.rand` (`WorldGen.cs:4349`), so the framing variant rolls draw it
/// directly: `TileFrameCosmetic`'s `genRand.Next(0, 3)` (`WorldGen.cs:83217`)
/// and `Framing.WallFrame`'s reset roll (`Framing.cs:390`, plus the wall-21
/// `Next(2)` at `:391`). The port's framing helpers consume `World.frame_rng`
/// instead, so swap the caller's state in for the call, copy the advanced
/// state back into `rng`, and restore `frame_rng` untouched (c3285).
fn frame_on_gen_rng(world: &mut World, rng: &mut UnifiedRandom, run: impl FnOnce(&mut World)) {
    let saved = std::mem::replace(&mut world.frame_rng, rng.clone());
    run(world);
    *rng = world.frame_rng.clone();
    world.frame_rng = saved;
}

/// The successful stamp's caller-facing products: the crater centre `(i, j)`
/// (`NetMessage.SendTileSquare(-1, i, j, 75)`, `WorldGen.cs:6490-6493`) and
/// the `TileKill` records the crater's `KillTile`/`SquareTileFrame` cascade
/// produced for the app's drop sink.
#[derive(Debug, Default)]
pub struct MeteorStamp {
    pub x: i32,
    pub y: i32,
    pub kills: Vec<crate::edit::TileKill>,
}

/// `WorldGen.meteor(int i, int j, bool ignorePlayers)` (`:6305-6495`): the
/// validity gates (the 50-border, the 70x70 impact box's player/NPC overlap
/// — `:6322-6343` — and the important-tile box) then the 5-phase stamp.
/// `occupied` carries the always-refused entity boxes in pixels
/// (`left, top, width, height` — the C# `Main.npc` loop at `:6333-6343`);
/// `players` the same shape for the player spawn-protection rects
/// (`:6322-6332`, which are `2044 x 1278` px centred on the player), skipped
/// when `ignore_players`. The port takes both from
/// the caller: the App owns the entities, `World` does not.
/// The vanilla's `genRand` arms port as `UnifiedRandom` draws (`rng` —
/// `Next(min, max)`/`Next(max)` per site; inside `HandleMeteorFall` the C#
/// `Main.rand` rides the caller's stream).
pub fn meteor(
    world: &mut World,
    i: i32,
    j: i32,
    rng: &mut UnifiedRandom,
    occupied: &[[f32; 4]],
    players: &[[f32; 4]],
    ignore_players: bool,
) -> bool {
    meteor_stamp(world, i, j, rng, occupied, players, ignore_players, false).is_some()
}

/// [`meteor`] returning the stamp's centre and cascade kill records.
/// `generating` selects the `isGeneratingOrLoadingWorld` arm of the framing
/// cascade (only [`drop_meteor_generating`] sets it, A06-0111).
#[allow(clippy::too_many_arguments)]
fn meteor_stamp(
    world: &mut World,
    i: i32,
    j: i32,
    rng: &mut UnifiedRandom,
    occupied: &[[f32; 4]],
    players: &[[f32; 4]],
    ignore_players: bool,
    generating: bool,
) -> Option<MeteorStamp> {
    // Gate 1 (`:6307-6314`): the 50-tile border.
    if i < 50 || i > world.width - 50 || j < 50 || j > world.height - 50 {
        return None;
    }
    // Gate 2 (`:6315-6343`): the impact box — `Rectangle((i-35)*16, (j-35)*16,
    // 70*16, 70*16)` in PIXELS — must touch no player's spawn-protection rect
    // (`:6322-6332`: centred on the player's centre, `NPC.sWidth + 2*safeRangeX`
    // x `NPC.sHeight + 2*safeRangeY` = 1920 + 124 x 1200 + 78 = 2044 x 1278 px,
    // i.e. +-1022 / +-639 — NOT the bare 62/39 `safeRange`) unless
    // `ignore_players`, and no live NPC box (`:6333-6343`). The caller builds
    // the rects (`world_sim/weather.rs`); the C# truncates the origin to int,
    // and `Rectangle.Intersects` is half-open: a shared edge is NOT an overlap.
    let left = ((i - 35) * 16) as f32;
    let top = ((j - 35) * 16) as f32;
    let right = left + (70 * 16) as f32;
    let bottom = top + (70 * 16) as f32;
    let intersects = |r: &[f32; 4]| {
        r[0] < right && left < r[0] + r[2] && r[1] < bottom && top < r[1] + r[3]
    };
    if !ignore_players && players.iter().any(&intersects) {
        return None;
    }
    if occupied.iter().any(&intersects) {
        return None;
    }
    // Gate 3 (`:6344-6366`): the 70x70 box must hold no "important"
    // tiles — any `BasicChest` (21/467) or `Main.tileDungeon` brick
    // (41/43/44/677/678/679) under the impact vetoes the site, and so do
    // the altar 26 and the trap/statue kinds.
    for x in (i - 35)..(i + 35) {
        for y in (j - 35)..(j + 35) {
            if let Some(t) = world.tile(x, y) {
                if t.active() {
                    if SET_BASIC_CHEST.has(t.kind) || TILE_DUNGEON.contains(&t.kind) {
                        return None;
                    }
                    if matches!(t.kind, 26 | 226 | 470 | 475 | 488 | 597) {
                        return None;
                    }
                }
            }
        }
    }
    // `:6367`/`:6488` — `stopDrops = true` for the whole 5-phase body: the
    // caller's `TileKill` records carry the flag so the app skips the
    // hit-cell sound and every `KillTile_DropItems` (`:64178`/`:64489`).
    let mut kills: Vec<crate::edit::TileKill> = Vec::new();
    crate::edit::with_stop_drops(|| {
    // Phase 1 (`:6367-6391`): the ore body — the jagged top edge first (a
    // draw for EVERY cell, band cells skipped untouched), then the 0.9
    // radius; a non-solid cell is deactivated before the type-37 write
    // (vanilla leaves an inactive type-37 in the air), and paint/coating/
    // slope are cleared.
    let num = rng.next_range(17, 23);
    for x in (i - num)..(i + num) {
        for y in (j - num)..(j + num) {
            if y <= j + rng.next_range(-2, 3) - 5 {
                continue;
            }
            let dx = (i - x).abs() as f32;
            let dy = (j - y).abs() as f32;
            if (dx * dx + dy * dy).sqrt() < num as f32 * 0.9 + rng.next_range(-4, 5) as f32 {
                let solid = world
                    .tile(x, y)
                    .is_some_and(|t| world.tile_solid_live(t.kind));
                if let Some(t) = world.tile_mut(x, y) {
                    if !solid {
                        t.flags &= !FLAG_ACTIVE;
                    }
                    // `paintTile(0)`/`paintCoatTile(0)` refuse an inactive
                    // tile (`:44548-44570`/`:44572-44618`).
                    if t.active() {
                        t.set_paint(0);
                    }
                }
                // A06-0110 / `WorldGen.cs:6385-6388`: `paintTile(0)` →
                // `paintCoatTile(0)` (its inner `SquareTileFrame(resetFrame:
                // false)` frames the OLD tile, `:44584-44591`) → `ClearSlope`
                // → `type = 37`.
                crate::edit::paint_coat_tile_opt(world, x, y, 0, rng);
                if let Some(t) = world.tile_mut(x, y) {
                    t.clear_slope();
                    t.kind = METEORITE;
                }
            }
        }
    }
    // Phase 2 (`:6392-6407`): the hollowing — the top-band draw gates every
    // cell; any tile inside the 0.8 radius is deactivated (its type stays).
    let num2 = rng.next_range(8, 14);
    for x in (i - num2)..(i + num2) {
        for y in (j - num2)..(j + num2) {
            if y <= j + rng.next_range(-2, 3) - 4 {
                continue;
            }
            let dx = (i - x).abs() as f32;
            let dy = (j - y).abs() as f32;
            if (dx * dx + dy * dy).sqrt() < num2 as f32 * 0.8 + rng.next_range(-3, 4) as f32 {
                if let Some(t) = world.tile_mut(x, y) {
                    t.flags &= !FLAG_ACTIVE;
                }
            }
        }
    }
    // Phase 3 (`:6408-6437`): the destroy-for-meteors sweep + the liquid
    // carve in the (j-centred) 25-35 radius, then the type-37 edge
    // isolation and the `SquareTileFrame` + `SquareWallFrame` on every cell
    // (`:6434-6435`).
    let num3 = rng.next_range(25, 35);
    for x in (i - num3)..(i + num3) {
        for y in (j - num3)..(j + num3) {
            let dx = (i - x).abs() as f32;
            let dy = (j - y).abs() as f32;
            if (dx * dx + dy * dy).sqrt() < num3 as f32 * 0.7 {
                // `:6417-6420` — `WorldGen.KillTile`, not a bare
                // deactivate: KillTile's terrain tail (frame reset, half-brick,
                // paint/slope clear, `type = 0`, its own `SquareTileFrame`)
                // runs here. `WorldGen.stopDrops = true` (`:6367`, reset at
                // `:6488`) is modelled by `with_stop_drops`: it gates only the
                // hit-cell `KillTile_DropItems`/sound (`:64178`/`:64489`), so
                // the record keeps the check-level drops while the hit-cell
                // drops stay suppressed (no `no_item` force).
                if world
                    .tile(x, y)
                    .is_some_and(|t| t.active() && destroyed_for_meteors(t.kind))
                {
                    if let Some(kill) = crate::edit::kill_tile(world, x, y, false, rng) {
                        if !kill.is_blank() {
                            kills.push(kill);
                        }
                    }
                }
                if let Some(t) = world.tile_mut(x, y) {
                    t.liquid = 0;
                }
            }
            if world.tile(x, y).is_some_and(|t| t.active() && t.kind == METEORITE) {
                // `:6423-6432` — `WorldGen.SolidTile` (active, solid, not
                // solid-top, not half-brick, slope == 0), not a loose
                // `tileSolid` probe: platforms/half-bricks/slopes are not
                // support for the crater-edge isolation.
                let solid_l = crate::edit::solid_tile(world, x - 1, y);
                let solid_r = crate::edit::solid_tile(world, x + 1, y);
                let solid_u = crate::edit::solid_tile(world, x, y - 1);
                let solid_d = crate::edit::solid_tile(world, x, y + 1);
                let isolated = !solid_l && !solid_r && !solid_u && !solid_d;
                let half = world.tile(x, y).is_some_and(|t| t.half_brick());
                let left_top = world.tile(x - 1, y).is_some_and(|t| t.top_slope());
                if isolated || ((half || left_top) && !solid_d) {
                    if let Some(t) = world.tile_mut(x, y) {
                        t.flags &= !FLAG_ACTIVE;
                    }
                }
            }
            // `:6434-6435` / `:6459`/`:6484` — the C# re-frames BOTH the tile
            // and the wall for every cell in the sweep (`SquareTileFrame` then
            // `SquareWallFrame`). `square_tile_frame_record` IS `SquareTileFrame`
            // (the frame-important cascade + the generic 3x3 reframe with the
            // centre reset roll `genRand.Next(0, 3)` at `:83217`), drawing the
            // caller's `genRand` stream `rng`; the wall half's centre reset
            // roll (`Framing.cs:390`) is aliased into `frame_rng` for the call
            // (c3285), so tile centre roll then wall centre roll, per cell as
            // in the C#. `SquareWallFrame` (`:81707-81718`) is the 3x3
            // (radius 1), not a 5x5 superset.
            // A06-0111 / `WorldGen.cs:81694-81705`, `Main.cs:67331-67342`:
            // `Main.HandleMeteorFall` calls `dropMeteor` with
            // `isGeneratingOrLoadingWorld == false`; only the generation arm
            // (`drop_meteor_generating`) runs the framing cascade under the
            // flag.
            let frame_kill = if generating {
                crate::edit::with_generating_or_loading(|| {
                    crate::edit::square_tile_frame_record(world, x, y, rng)
                })
            } else {
                crate::edit::square_tile_frame_record(world, x, y, rng)
            };
            if !frame_kill.is_blank() {
                kills.push(frame_kill);
            }
            frame_on_gen_rng(world, rng, |w| {
                crate::framing::reframe_walls_area(w, x, y, 1, true);
            });
        }
    }
    // Phases 4+5 (`:6438-6487`): the outer fill rings — the per-cell
    // top-band draw and `active` gate come BEFORE the 1/10 / 1/20 chance,
    // then the 0.8 / 0.85 radius writes meteorite (paint/slope cleared).
    // The two radii are exclusive-upper: phase 4 `Next(23,32)`, phase 5
    // `Next(30,38)` — keep each upper bound explicit (B4).
    for &(lo, hi, band_lo, band_hi, band_cut, chance, scale) in
        &[(23, 32, -3, 4, 3, 10, 0.8f32), (30, 38, -2, 3, 0, 20, 0.85f32)]
    {
        let n = rng.next_range(lo, hi);
        let r = n as f32 * scale;
        for x in (i - n)..(i + n) {
            for y in (j - n)..(j + n) {
                if y <= j + rng.next_range(band_lo, band_hi) - band_cut
                    || !world.tile(x, y).is_some_and(|t| t.active())
                    || rng.next_max(chance) != 0
                {
                    continue;
                }
                let dx = (i - x).abs() as f32;
                let dy = (j - y).abs() as f32;
                if (dx * dx + dy * dy).sqrt() >= r {
                    continue;
                }
                // `:6451-6454`/`:6476-6479` — `WorldGen.KillTile` (its full
                // terrain tail), not a bare deactivate. The global
                // `WorldGen.stopDrops` (`:6367`, reset `:6488`) gates the
                // hit-cell `KillTile_DropItems` (`:64489`), modelled by
                // `with_stop_drops` instead of a forced `no_item`.
                if world
                    .tile(x, y)
                    .is_some_and(|t| destroyed_for_meteors(t.kind))
                {
                    if let Some(kill) = crate::edit::kill_tile(world, x, y, false, rng) {
                        if !kill.is_blank() {
                            kills.push(kill);
                        }
                    }
                }
                if let Some(t) = world.tile_mut(x, y) {
                    t.set_paint(0);
                }
                // A06-0110 / `WorldGen.cs:6455-6458`, `:44584-44591` —
                // `paintTile(0)` → `paintCoatTile(0)` (the coating clear's
                // inner `SquareTileFrame(resetFrame: false)` frames the OLD
                // tile) → `ClearSlope` → `type = 37`.
                crate::edit::paint_coat_tile_opt(world, x, y, 0, rng);
                if let Some(t) = world.tile_mut(x, y) {
                    t.clear_slope();
                    t.kind = METEORITE;
                }
                // `:6459`/`:6484` — the `SquareTileFrame` half:
                // `square_tile_frame_record` runs the frame-important cascade
                // and the generic 3x3 reframe with the centre tile variant roll
                // (`TileFrameCosmetic` `genRand.Next(0, 3)`, `:83217`) on the
                // caller's `genRand` stream `rng` (c3285; no wall frame in this
                // phase).
                let frame_kill = if generating {
                    crate::edit::with_generating_or_loading(|| {
                        crate::edit::square_tile_frame_record(world, x, y, rng)
                    })
                } else {
                    crate::edit::square_tile_frame_record(world, x, y, rng)
                };
                if !frame_kill.is_blank() {
                    kills.push(frame_kill);
                }
            }
        }
    }
    });
    Some(MeteorStamp { x: i, y: j, kills })
}

/// `WorldGen.dropMeteor()` (`:6183-6303`): the site pick and the stamp.
/// This is the runtime arm (`!isGeneratingOrLoadingWorld`), called from
/// `resolve`: the `netMode` / `isThereAWorldSurface` arms fold to the surface
/// guard. The active-player
/// scan (`:6196-6203`) is the `players` list: empty refuses the pick, exactly
/// as the C# leaves `flag` true and never enters the `while (!flag)` loop.
/// The generation arm (`isGeneratingOrLoadingWorld == true`, `:6205-6208`) is
/// [`drop_meteor_generating`].
/// The ore-cap pre-scan (`:6209-6228`), the X pick (`:6239-6243`,
/// `Next(150, maxTilesX - 150)` plus the spawn-band `while`), the 30x30 count
/// (`:6244-6291`, `SolidTile` with the cloud/202 `-100`) and the `meteor`
/// retry loop are 1:1. `occupied`/`ignore_players` are the impact-box entity
/// rects, forwarded to [`meteor`].
pub fn drop_meteor(
    world: &mut World,
    spawn_x: i32,
    rng: &mut UnifiedRandom,
    occupied: &[[f32; 4]],
    players: &[[f32; 4]],
    ignore_players: bool,
    spawn_under_ground: bool,
) -> bool {
    drop_meteor_with(
        world,
        spawn_x,
        rng,
        occupied,
        players,
        ignore_players,
        spawn_under_ground,
        false,
    )
    .is_some()
}

/// `WorldGen.dropMeteor`'s `isGeneratingOrLoadingWorld` arm (`WorldGen.cs:6186-6228`):
/// during generation the `netMode`/`isThereAWorldSurface` guard, the
/// active-player scan (`flag` is forced false) and the surface-ore cap
/// (`:6209-6228`) are all skipped, so the pick loop runs even on a
/// `world_surface <= 50` noSurface world (25.0). `DoNoSurface` uses this.
pub fn drop_meteor_generating(
    world: &mut World,
    spawn_x: i32,
    rng: &mut UnifiedRandom,
    occupied: &[[f32; 4]],
    players: &[[f32; 4]],
    ignore_players: bool,
    spawn_under_ground: bool,
) -> bool {
    drop_meteor_with(
        world,
        spawn_x,
        rng,
        occupied,
        players,
        ignore_players,
        spawn_under_ground,
        true,
    )
    .is_some()
}

#[allow(clippy::too_many_arguments)]
fn drop_meteor_with(
    world: &mut World,
    spawn_x: i32,
    rng: &mut UnifiedRandom,
    occupied: &[[f32; 4]],
    players: &[[f32; 4]],
    ignore_players: bool,
    spawn_under_ground: bool,
    generating: bool,
) -> Option<MeteorStamp> {
    // `isThereAWorldSurface` (`Main.cs:2788`) and the degenerate small-world
    // guard: below 358 columns a centred spawn's +-8% band covers every
    // candidate, so the C# `while` re-pick could never terminate (the splitmix
    // fixture worlds stay at 60/400; vanilla's floor is 4200). Skipped while
    // generating (`:6186-6228`).
    if !generating {
        if world.world_surface <= 50.0 || world.width < 358 {
            return None;
        }
        // `:6196-6203` — no active player: the C# `flag` stays true, the pick loop
        // never runs, and the function falls through to `return false` (`:6302`).
        if players.is_empty() {
            return None;
        }
        // `:6209-6228` — the 400 x maxTilesX/4200 surface-ore cap.
        if surface_ore_exceeds_cap(world) {
            return None;
        }
    }
    // `:6232-6235` — the buried-meteorite arm of the noSurface seed.
    let num5 = if spawn_under_ground {
        rng.next_range(
            ((world.world_surface + world.rock_layer) as i32) / 2,
            // `Main.UnderworldLayer = maxTilesY - 200` (`Liquid.cs:468` reader,
            // `liquid.rs:502` convention).
            world.height - 200,
        )
    } else {
        (world.world_surface * 0.3) as i32
    };
    let mut num3 = OPEN_SKY_START;
    let mut attempts = 0;
    let max_attempts = world.width * 5;
    let band = world.width as f64 * 0.08;
    loop {
        // `:6238-6243` — the X pick, redrawn while inside the spawn +-8%.
        let mut x = rng.next_range(150, world.width - 150);
        while (x as f64) > spawn_x as f64 - band && (x as f64) < spawn_x as f64 + band {
            x = rng.next_range(150, world.width - 150);
        }
        // `:6244-6291` — the row scan: the first solid non-platform row,
        // then the 30x30 `SolidTile` count (clouds/202 subtract 100).
        for l in num5..world.height {
            if !in_world_margin_2(world, x, l) {
                continue;
            }
            if !landing_solid(world, x, l) {
                continue;
            }
            let mut num8 = 0i32;
            for m in (x - 15)..(x + 15) {
                for n in (l - 15)..(l + 15) {
                    if !in_world_margin_2(world, m, n) {
                        continue;
                    }
                    if crate::edit::solid_tile(world, m, n) {
                        num8 += 1;
                        if world
                            .tile(m, n)
                            .is_some_and(|t| SET_CLOUDS.has(t.kind) || t.kind == 202)
                        {
                            num8 -= 100;
                        }
                    } else if world.tile(m, n).is_some_and(|t| t.liquid > 0) {
                        num8 -= 1;
                    }
                }
            }
            if num8 as f64 >= num3 {
                if let Some(stamp) =
                    meteor_stamp(world, x, l, rng, occupied, players, ignore_players, generating)
                {
                    return Some(stamp);
                }
                // `:6283-6285` — a refused stamp breaks to a new X.
                break;
            }
            num3 -= 0.5;
            break;
        }
        attempts += 1;
        if num3 < OPEN_SKY_FLOOR {
            return None;
        }
        if attempts >= max_attempts {
            return None;
        }
    }
}

/// `WorldGen.StartMeteorShower` (`WorldGen.cs:6176-6181`): the falling-star
/// shower's count — `genRand.Next(650, 751) * 4`, then the
/// `Lang.gen[92]` broadcast (`ChatColors.World`, emitted by the caller). Inside
/// `HandleMeteorFall` the C# draws `genRand`; the port rides the caller's
/// `UpdateTime` stream (the same deviation as `resolve`).
pub fn start_meteor_shower(world: &mut World, rng: &mut UnifiedRandom) {
    world.meteor_shower_count = rng.next_range(650, 751) * 4;
}

/// `Main.HandleMeteorFall` (`Main.cs:67310-67342`): the dusk resolution —
/// `time > 16200 && spawnMeteor` clears the flag and lands the ore. The
/// stream is the caller's `UpdateTime` (`HandleMeteorFall` runs inside
/// `Main.UpdateTime`, `Main.cs:65141`). `WorldGen.Skyblock.lowTiles`
/// (`:67334-67337`) short-circuits to a guaranteed shower — no `dropMeteor`,
/// no `Next(3)`; otherwise the failed pick rolls `Next(3) == 0` ->
/// `StartMeteorShower` (`:67338-67341`). `occupied`/`players`/`ignore_players`
/// are the entity impact-box rects forwarded to [`drop_meteor`]
/// (`:6322-6343`).
///
/// Returns `(ran, landed, shower)`: `ran` is the flag-clear; `landed` means
/// `meteor()` stamped and the vanilla broadcasts `Lang.gen[59]`
/// (`WorldGen.cs:6489`); `shower` means `StartMeteorShower` ran and the
/// vanilla broadcasts `Lang.gen[92]` (`:6180`). The caller emits the chat
/// lines (`resolve` folds them for callers that only want the `ran` bool).
pub fn resolve_outcome(
    world: &mut World,
    time: f64,
    rng: &mut UnifiedRandom,
    occupied: &[[f32; 4]],
    players: &[[f32; 4]],
    ignore_players: bool,
) -> (bool, bool, bool) {
    let (ran, landed, shower, _stamp) =
        resolve_outcome_landed(world, time, rng, occupied, players, ignore_players);
    (ran, landed, shower)
}

/// [`resolve_outcome`] plus the landed [`MeteorStamp`] (the crater centre for
/// `NetMessage.SendTileSquare(-1, i, j, 75)` at `WorldGen.cs:6490-6493` and
/// the cascade's kill records for the app's drop sink).
pub fn resolve_outcome_landed(
    world: &mut World,
    time: f64,
    rng: &mut UnifiedRandom,
    occupied: &[[f32; 4]],
    players: &[[f32; 4]],
    ignore_players: bool,
) -> (bool, bool, bool, Option<MeteorStamp>) {
    if time <= 16200.0 || !world.spawn_meteor {
        return (false, false, false, None);
    }
    world.spawn_meteor = false;
    let spawn_x = world.spawn_x;
    // `:67333` clears the flag first, then the `Skyblock.lowTiles` arm
    // (`:67334-67337`) runs `StartMeteorShower` outright — no `dropMeteor`, no
    // `Next(3)`. Otherwise `:67338`: `!dropMeteor() && Main.rand.Next(3) == 0`
    // -> the shower (short-circuit: the `Next(3)` draw only runs on a failed
    // pick).
    if world.skyblock_low_tiles {
        // Zero extra draws beyond `StartMeteorShower`'s `Next(650, 751)`.
        start_meteor_shower(world, rng);
        (true, false, true, None)
    } else if let Some(stamp) =
        drop_meteor_with(world, spawn_x, rng, occupied, players, ignore_players, false, false)
    {
        (true, true, false, Some(stamp))
    } else if rng.next_max(3) == 0 {
        start_meteor_shower(world, rng);
        (true, false, true, None)
    } else {
        (true, false, false, None)
    }
}

/// [`resolve_outcome`]'s `ran` flag only.
pub fn resolve(
    world: &mut World,
    time: f64,
    rng: &mut UnifiedRandom,
    occupied: &[[f32; 4]],
    players: &[[f32; 4]],
    ignore_players: bool,
) -> bool {
    resolve_outcome(world, time, rng, occupied, players, ignore_players).0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ground(w: &mut World, top: i32) {
        for x in 0..w.width {
            for y in top..w.height {
                let i = w.index(x, y);
                w.tiles[i] = crate::tile::Tile {
                    kind: 1,
                    ..Default::default()
                };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w.world_surface = top as f64;
    }

    /// A 1 px player box far outside any test world: satisfies
    /// `drop_meteor`'s active-player requirement (`:6259-6266`) without ever
    /// touching an impact box.
    const FAR_PLAYER: [[f32; 4]; 1] = [[-100_000.0, -100_000.0, 1.0, 1.0]];

    #[test]
    fn the_meteor_stamps_the_ore_body() {
        // `meteor`'s phase 1: the ore body carves the air and writes the
        // meteorite tiles around the site. (S1-A-11 P2: the draws moved from
        // the splitmix `random_int` bridge to `UnifiedRandom` — the structural
        // pins survive, the seed fixtures are stream states now.)
        let mut w = World::new("t".into(), 400, 400);
        ground(&mut w, 120);
        let mut rng = UnifiedRandom::new(9);
        assert!(meteor(&mut w, 200, 130, &mut rng, &[], &[], false));
        let ore = w
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == METEORITE)
            .count();
        assert!(ore > 100, "the ore body stamped ({ore})");
        // The hollowing keeps the centre open-ish.
        let centre = w.tile(200, 130).unwrap();
        let _ = centre;
    }

    #[test]
    fn the_dusk_resolution_lands_once() {
        // `HandleMeteorFall`: the flag clears on the first dusk pass.
        let mut w = World::new("t".into(), 400, 400);
        ground(&mut w, 120);
        w.spawn_meteor = true;
        let mut rng = UnifiedRandom::new(4);
        assert!(resolve(&mut w, 16201.0, &mut rng, &[], &FAR_PLAYER, false));
        assert!(!w.spawn_meteor, "the flag cleared");
        assert!(
            !resolve(&mut w, 16202.0, &mut rng, &[], &FAR_PLAYER, false),
            "no second landing"
        );
        // The day-time is inert.
        let mut w2 = World::new("t".into(), 400, 400);
        ground(&mut w2, 120);
        w2.spawn_meteor = true;
        assert!(!resolve(&mut w2, 15000.0, &mut rng, &[], &FAR_PLAYER, false));
    }

    #[test]
    fn the_rolls_gate_on_the_boss_flag() {
        // The night roll needs the boss-2 downing (`Main.cs:65230` — but the
        // `Next(50)` draw happens BEFORE the flag read, every StartNight);
        // the death roll is the guaranteed-first with no draw (`NPC.cs:79450`).
        let mut rng = UnifiedRandom::new(1);
        assert!(
            !night_roll(&mut rng, false),
            "the flag still gates the raise"
        );
        let mut hits = 0;
        for _ in 0..500 {
            if night_roll(&mut rng, true) {
                hits += 1;
            }
        }
        assert!(hits > 0 && hits < 40, "the 1/50 rate ({hits})");
        assert!(boss_death_roll(&mut rng, false), "the guaranteed first");
    }

    /// DW-2.2 (S1-A-11): the night roll consumes exactly one `Next(50)` draw
    /// even when the boss flag is down — the C#'s leftmost operand
    /// (`Main.cs:65230`) draws before the flag read. Pinned by twin-stream
    /// equality: two `Next(50)` draws land the stream in the same state as a
    /// night_roll(gated) + night_roll(rolling) pair.
    #[test]
    fn the_night_roll_draws_next50_before_the_boss_flag_read() {
        let mut rng = UnifiedRandom::new(42);
        let mut twin = UnifiedRandom::new(42);
        assert!(!night_roll(&mut rng, false));
        twin.next_max(50);
        assert_eq!(rng, twin, "exactly one Next(50) draw when gated off");
        // The rolling call consumes one more draw.
        let _ = night_roll(&mut rng, true);
        twin.next_max(50);
        assert_eq!(rng, twin, "one Next(50) draw per rolling call");
    }

    /// W4-f45 — `StartMeteorShower` (`WorldGen.cs:6239-6244`): the count is
    /// `Next(650, 751) * 4` (one draw, the ×4 scale), and the failed-pick
    /// `resolve` arm rolls `Next(3) == 0` into it (`Main.cs:65497-65500`).
    /// Written, NOT run (code-only mode).
    #[test]
    fn w4_f45_the_meteor_shower_count_rolls_and_the_failed_pick_arms_it() {
        let mut w = World::new("t".into(), 400, 400);
        let mut rng = UnifiedRandom::new(42);
        let mut twin = UnifiedRandom::new(42);
        start_meteor_shower(&mut w, &mut rng);
        let draw = twin.next_range(650, 751);
        assert_eq!(w.meteor_shower_count, draw * 4, "Next(650,751)*4");
        assert_eq!(rng, twin, "exactly one draw");
        assert!(w.meteor_shower_count >= 2600 && w.meteor_shower_count <= 3000);
        // The failed-pick resolve: an all-air world has no landing site, so
        // drop_meteor returns None and the Next(3) arm rolls. A small world
        // keeps the pick's attempt cap low; find a seed that arms the shower
        // and one that misses it.
        let mut armed = false;
        let mut missed = false;
        for seed in 0..30i32 {
            let mut air = World::new("t".into(), 60, 60);
            air.world_surface = 20.0;
            air.spawn_meteor = true;
            let mut r = UnifiedRandom::new(seed);
            resolve(&mut air, 16201.0, &mut r, &[], &FAR_PLAYER, false);
            if air.meteor_shower_count > 0 {
                armed = true;
            } else {
                missed = true;
            }
            if armed && missed {
                break;
            }
        }
        assert!(armed, "some seed arms the shower (Next(3)==0)");
        assert!(missed, "some seed misses it (the count stays 0)");
    }

    /// a02-MET1-2 — the skyblock `lowTiles` arm (`Main.cs:67333-67337`): the
    /// flag clears first, then the shower is granted unconditionally —
    /// `dropMeteor` and the `Next(3)` roll are skipped entirely, so the only
    /// draw is `StartMeteorShower`'s `Next(650, 751)`. Written, NOT run
    /// (code-only mode).
    #[test]
    fn the_skyblock_low_tiles_arm_guarantees_the_shower() {
        let mut w = World::new("t".into(), 400, 400);
        ground(&mut w, 120);
        w.skyblock_low_tiles = true;
        w.spawn_meteor = true;
        let mut rng = UnifiedRandom::new(7);
        let mut twin = UnifiedRandom::new(7);
        assert!(resolve(&mut w, 16201.0, &mut rng, &[], &[], false));
        assert!(!w.spawn_meteor, "the flag cleared first");
        let draw = twin.next_range(650, 751);
        assert_eq!(w.meteor_shower_count, draw * 4, "StartMeteorShower count");
        assert_eq!(
            rng, twin,
            "the skyblock arm draws no Next(3) (and no dropMeteor pick)"
        );
    }

    /// meteor_100 — the impact-box occupancy gate (`WorldGen.cs:6379-6397`):
    /// the 70x70 tile box (`(i-35)*16, (j-35)*16, 70*16, 70*16` in pixels) is
    /// refused when it half-open-overlaps a player spawn-protection rect
    /// (skippable via `ignore_players`) or any live NPC box (never skippable),
    /// and `drop_meteor` refuses outright with no active player (`:6259-6266`).
    /// Written, NOT run (code-only mode).
    #[test]
    fn meteor_100_the_impact_box_vetoes_players_and_npcs() {
        let mut w = World::new("t".into(), 400, 400);
        ground(&mut w, 120);
        // The impact box of a (200, 130) site, in pixels: left/top/width/height.
        let hit = [
            (200 - 35) as f32 * 16.0,
            (130 - 35) as f32 * 16.0,
            70.0 * 16.0,
            70.0 * 16.0,
        ];
        let mut rng = UnifiedRandom::new(9);
        assert!(
            !meteor(&mut w, 200, 130, &mut rng, &[], &[hit], false),
            "the player rect vetoes the site"
        );
        assert!(
            !meteor(&mut w, 200, 130, &mut rng, &[hit], &[], true),
            "the npc rect still vetoes under ignore_players"
        );
        let spawn_x = w.spawn_x;
        assert!(
            !drop_meteor(&mut w, spawn_x, &mut rng, &[], &[], false, false),
            "no active player refuses the pick"
        );
        assert!(
            meteor(&mut w, 200, 130, &mut rng, &[], &FAR_PLAYER, false),
            "a clear rect lets the stamp through"
        );
    }

    /// c31226-c31233 — `WorldGen.dropMeteor`'s `isGeneratingOrLoadingWorld`
    /// arm (`WorldGen.cs:6186-6228`): a noSurface world publishes
    /// `world_surface = 25.0` and `DoNoSurface` passes no players, so the
    /// runtime entry refuses before any draw; the generation entry skips the
    /// surface/player/ore-cap guards and stamps the buried meteorite
    /// (`spawnUnderGround: true`, `:6234`).
    #[test]
    fn the_generation_entry_stamps_on_a_no_surface_world() {
        let mut w = World::new("t".into(), 400, 400);
        ground(&mut w, 120);
        w.world_surface = 25.0;
        let spawn_x = w.spawn_x;
        let mut rng = UnifiedRandom::new(9);
        assert!(
            !drop_meteor(&mut w, spawn_x, &mut rng, &[], &[], true, true),
            "the runtime entry refuses a world_surface <= 50 world"
        );
        let mut gen_rng = UnifiedRandom::new(9);
        assert!(drop_meteor_generating(
            &mut w,
            spawn_x,
            &mut gen_rng,
            &[],
            &[],
            true,
            true
        ));
        let ore = w
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == METEORITE)
            .count();
        assert!(ore > 100, "the buried ore body stamped ({ore})");
    }

    /// c3285 (`WorldGen.cs:4349`, `:6434-6435`, `:83217`, `Framing.cs:390`):
    /// the meteor's `SquareTileFrame`/`SquareWallFrame` variant re-rolls draw
    /// the caller's `genRand` stream (`genRand` IS `Main.rand`), not the
    /// private `World.frame_rng`. Two worlds identical except for `frame_rng`
    /// must end with identical tiles and identical caller-stream state, with
    /// `frame_rng` restored untouched.
    #[test]
    fn c3285_meteor_framing_rolls_ride_the_callers_gen_rand_stream() {
        let run = |frame_seed: i32| {
            let mut w = World::new("t".into(), 400, 400);
            ground(&mut w, 120);
            w.frame_rng = UnifiedRandom::new(frame_seed);
            let frame_before = w.frame_rng.clone();
            let mut rng = UnifiedRandom::new(9);
            assert!(meteor(&mut w, 200, 130, &mut rng, &[], &[], false));
            assert_eq!(w.frame_rng, frame_before, "frame_rng is restored untouched");
            (w, rng)
        };
        let (wa, ra) = run(111);
        let (wb, rb) = run(222);
        assert_eq!(
            ra, rb,
            "the framing rolls consume the caller's stream identically"
        );
        assert_eq!(
            wa.tiles, wb.tiles,
            "the meteor's frames must not depend on the private frame_rng"
        );

        // The wall half: an all-air world with a wall on every cell takes one
        // `Next(0, 3)` per phase-3 cell (`Framing.WallFrame`'s centre reset,
        // `Framing.cs:390`) from the caller's stream; the wall-less twin draws
        // none, so the caller stream states differ after the call.
        let walled = |with_walls: bool| {
            let mut w = World::new("t".into(), 400, 400);
            if with_walls {
                for t in &mut w.tiles {
                    t.wall = 1;
                }
            }
            w.frame_rng = UnifiedRandom::new(111);
            let mut rng = UnifiedRandom::new(9);
            assert!(meteor(&mut w, 200, 130, &mut rng, &[], &[], false));
            assert_eq!(
                w.frame_rng,
                UnifiedRandom::new(111),
                "frame_rng is restored untouched"
            );
            rng
        };
        let rng_walls = walled(true);
        let rng_no_walls = walled(false);
        assert_ne!(
            rng_walls, rng_no_walls,
            "the wall centre rolls advance the caller's genRand stream"
        );
    }

    /// c30786 — `resolve_outcome` exposes the two chat-announce arms:
    /// `landed` on a successful `meteor()` stamp (`Lang.gen[59]`,
    /// `WorldGen.cs:6489`) and `shower` on `StartMeteorShower` (`Lang.gen[92]`,
    /// `:6180`); `resolve` keeps the old `ran` bool.
    #[test]
    fn resolve_outcome_reports_the_landing_and_shower_arms() {
        let mut w = World::new("t".into(), 400, 400);
        ground(&mut w, 120);
        w.spawn_meteor = true;
        let mut rng = UnifiedRandom::new(4);
        let (ran, landed, shower) =
            resolve_outcome(&mut w, 16201.0, &mut rng, &[], &FAR_PLAYER, false);
        assert!(
            ran && landed && !shower,
            "the pick landed ({ran},{landed},{shower})"
        );
        // An all-air world has no landing site: the pick fails and the
        // `Next(3)` arm decides the shower.
        let mut armed = false;
        for seed in 0..30i32 {
            let mut air = World::new("t".into(), 60, 60);
            air.world_surface = 20.0;
            air.spawn_meteor = true;
            let mut r = UnifiedRandom::new(seed);
            let (ran, landed, shower) =
                resolve_outcome(&mut air, 16201.0, &mut r, &[], &FAR_PLAYER, false);
            assert!(ran && !landed, "no site on an all-air world");
            if shower {
                armed = true;
            }
        }
        assert!(armed, "some seed arms the shower (Next(3)==0)");
    }

    /// A06-0110 / `WorldGen.cs:6385-6388`, `:6455-6459`, `:44584-44591`:
    /// `paintTile(0)` → `paintCoatTile(0)` → `ClearSlope` → `type = 37`.
    /// `paintCoatTile(0)`'s inner `SquareTileFrame(resetFrame: false)` frames
    /// the OLD tile, so a Glow-coated lone broken boulder trap (138, solid)
    /// inside the crater is destroyed by `Check2x2` during the coat clear
    /// (the later `type = 37` write leaves it INACTIVE), while the same
    /// uncoated boulder takes `paintCoatTile`'s early return and survives as
    /// an ACTIVE meteorite cell.
    #[test]
    fn a06_0110_paint_coat_frames_the_old_tile_before_clear_slope_and_type37() {
        let stamp = |cell: Option<(i32, i32)>, coat: bool, seed: i32| -> World {
            let mut w = World::new("t".into(), 400, 400);
            ground(&mut w, 120);
            if let Some((tx, ty)) = cell {
                let idx = w.index(tx, ty);
                w.tiles[idx].kind = 138; // lone broken boulder trap (solid, frame 0,0)
                w.tiles[idx].frame_x = 0;
                w.tiles[idx].frame_y = 0;
                if coat {
                    w.tiles[idx].flags |= crate::tile::FLAG_FULLBRIGHT;
                }
            }
            let mut rng = UnifiedRandom::new(seed);
            assert!(meteor(&mut w, 200, 130, &mut rng, &[], &[], false));
            w
        };
        // Find a base world with an ACTIVE meteorite cell that phase 1 is
        // guaranteed to hit: `ty >= 128` (above the max `j + 2 - 5` top-band
        // cut) and `dx^2 + dy^2 <= 121` (inside the min `17*0.9 - 4 = 11.3`
        // radius). Being active in the base run, the cell was not hollowed by
        // phase 2 or isolated by phase 3.
        let (seed, tx, ty) = (0..256i32)
            .find_map(|seed| {
                let base = stamp(None, false, seed);
                base.tiles.iter().enumerate().find_map(|(idx, t)| {
                    let tx = idx as i32 % base.width;
                    let ty = idx as i32 / base.width;
                    let dx = tx - 200;
                    let dy = ty - 130;
                    (t.active()
                        && t.kind == METEORITE
                        && ty >= 128
                        && dx * dx + dy * dy <= 121)
                        .then_some((seed, tx, ty))
                })
            })
            .expect("a phase-1-hit active meteorite cell");
        let coated = stamp(Some((tx, ty)), true, seed);
        let t = coated.tile(tx, ty).expect("in-bounds cell");
        assert!(
            !t.active(),
            "coated boulder is Check2x2-killed while the coat clear frames the old tile ({tx},{ty})"
        );
        assert_eq!(t.kind, METEORITE, "type = 37 is written after the coat clear");
        let plain = stamp(Some((tx, ty)), false, seed);
        let t = plain.tile(tx, ty).expect("in-bounds cell");
        assert!(
            t.active() && t.kind == METEORITE,
            "uncoated boulder: paintCoatTile(0) returns early, the cell stays active ({tx},{ty})"
        );
    }

    /// A06-0111 / `Main.cs:67331-67342`, `WorldGen.cs:6186-6228`,
    /// `:82853-82856`: the `isGeneratingOrLoadingWorld` framing wrapper around
    /// `SquareTileFrame` belongs to the generation arm
    /// (`drop_meteor_generating`) only; the runtime `HandleMeteorFall` /
    /// `WorldGen.meteor` path runs the cascade without the flag. Source-scan
    /// of the two frame sites + the entry plumbing, plus the runtime call
    /// leaving the flag clear.
    #[test]
    fn a06_0111_framing_generating_flag_is_threaded_only_for_generation() {
        let src = include_str!("meteor.rs").replace("\r\n", "\n");
        let prod = src.split("#[cfg(test)]").next().unwrap_or(&src);
        assert!(
            src.contains("ignore_players: bool,\n    generating: bool,\n) -> Option<MeteorStamp>"),
            "meteor_stamp carries the generating flag"
        );
        assert!(
            src.contains(
                "meteor_stamp(world, i, j, rng, occupied, players, ignore_players, false)"
            ),
            "the runtime meteor() entry passes generating = false"
        );
        assert!(
            src.contains(
                "meteor_stamp(world, x, l, rng, occupied, players, ignore_players, generating)"
            ),
            "drop_meteor_with forwards its generating flag"
        );
        assert_eq!(
            prod.matches("let frame_kill = if generating {").count(),
            2,
            "both SquareTileFrame sites wrap with_generating_or_loading only when generating"
        );
        assert_eq!(
            prod.matches("crate::edit::with_generating_or_loading(|| {").count(),
            2,
            "exactly the two guarded frame sites use the wrapper"
        );
        // Runtime behaviour: the public runtime entry leaves the flag clear.
        let mut w = World::new("t".into(), 400, 400);
        ground(&mut w, 120);
        let mut rng = UnifiedRandom::new(9);
        assert!(meteor(&mut w, 200, 130, &mut rng, &[], &[], false));
        assert!(!crate::edit::generating_or_loading_frame());
    }

    /// C0660 — the meteor landing scan and phase-1 solidity read live
    /// `Main.tileSolid` (`WorldGen.cs:6251`/`:6381`): with the 484/659
    /// live-false slots the landing scan rejects those kinds and an all-484
    /// crater ground is deactivated before the type-37 write (inactive
    /// type-37, no active meteorite), while the boot-solid slot stamps ore.
    #[test]
    fn a5_c0660_meteor_solidity_reads_live_tile_solid() {
        let mut probe = World::new("probe".into(), 40, 40);
        for (y, kind) in [(5, 484u16), (7, 659u16), (9, 1u16)] {
            let i = probe.index(10, y);
            probe.tiles[i].kind = kind;
            probe.tiles[i].flags |= FLAG_ACTIVE;
        }
        probe.tile_solid_484 = false;
        probe.tile_solid_659 = false;
        assert!(!landing_solid(&probe, 10, 5), "live tileSolid[484] = false");
        assert!(!landing_solid(&probe, 10, 7), "live tileSolid[659] = false");
        assert!(landing_solid(&probe, 10, 9), "dirt is a landing surface");
        probe.tile_solid_484 = true;
        assert!(landing_solid(&probe, 10, 5), "boot-solid 484 lands");

        let all_484 = |solid: bool| {
            let mut w = World::new("t".into(), 400, 400);
            for x in 0..w.width {
                for y in 120..w.height {
                    let i = w.index(x, y);
                    w.tiles[i] = crate::tile::Tile {
                        kind: 484,
                        ..Default::default()
                    };
                    w.tiles[i].flags |= FLAG_ACTIVE;
                }
            }
            w.world_surface = 120.0;
            w.tile_solid_484 = solid;
            let mut rng = UnifiedRandom::new(9);
            assert!(meteor(&mut w, 200, 130, &mut rng, &[], &[], false));
            w.tiles
                .iter()
                .filter(|t| t.active() && t.kind == METEORITE)
                .count()
        };
        assert_eq!(
            all_484(false),
            0,
            "live-false 484 deactivates the crater cells (inactive type-37)"
        );
        assert!(
            all_484(true) > 100,
            "boot-solid 484 stamps the active ore body"
        );
    }
}
