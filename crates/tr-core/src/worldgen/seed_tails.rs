//! The secret-seed tail helpers the Skyblock generator calls
//! (`WorldGen.cs:22803-22815`) — `DoPooEverywhere` (`:2966-2993`),
//! `DoErrorWorldShuffleBlocks` (`:1094-1278` + `DoErrorWorldGetRandomBlock`
//! `:1084-1092` + `ErrorWorldSwapTiles` `:1280-1295` +
//! `Variations.errorWorldAdjustment` `:329-336`), and
//! `DoAdditionalChangesAroundSpawnIfNeeded` (`:24936-24951` +
//! `PlaceTorchesAroundSpawn` `:24989-25087` + `RemoveSpecificTilesUnderSpawn`
//! `:24953-24987`).
//!
//! W4-f24 lane A3. These are shared helpers (the C# also calls them from the
//! Beaches/Life Crystals passes, `:14894`/`:16761` — those call sites belong
//! to the sibling lanes); this slice ports the bodies for the skyblock
//! generator's tail. Every draw rides the caller's pass stream
//! (`WorldGen.genRand`); the torch placement rides the port's `place_torch`
//! seam and the under-spawn removal the `kill_tile(no_item)` seam (the C#
//! `KillTile(fail:false, effectOnly:false, noItem:true)`).
//!
//! UNWIRED until A4: no pipeline step calls these yet — both classic
//! world-hash pins stay; `a == b` untouched.

use super::tile_runner::{tile_runner, TileRunnerOpts};
use crate::seeds::{active_secret_seed_count, MicroSeedFlags, SeedFlags};
use crate::tile::{FLAG_ACTIVE, FLAG_FULLBRIGHT};
use crate::tiledata::{SET_CLOUDS, SET_REMOVE_WHEN_UNDER_SPAWN, TILE_SOLID, TILE_SOLID_TOP};
use crate::world::World;

/// `WorldGen.InWorld(int, int, int fluff)` (`WorldGen.cs:9688-9695`).
fn in_world(world: &World, x: i32, y: i32, fluff: i32) -> bool {
    x >= fluff && x < world.width - fluff && y >= fluff && y < world.height - fluff
}

/// `WorldGen.SolidTile(int, int)` (`WorldGen.cs:70111-70132`) — null reads
/// as solid; active + tileSolid + !tileSolidTop + !halfBrick + slope 0 +
/// !inActive.
fn solid_tile(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return true;
    };
    t.active()
        && TILE_SOLID.has(t.kind)
        && !TILE_SOLID_TOP.has(t.kind)
        && !t.half_brick()
        && t.slope() == 0
        && !t.inactive()
}

/// `Tile.anyShimmer()` (`Tile.cs:428-435`).
fn any_shimmer(world: &World, x: i32, y: i32) -> bool {
    world
        .tile(x, y)
        .is_some_and(|t| t.liquid > 0 && t.liquid_kind() == crate::tile::LiquidKind::Shimmer)
}

/// `WorldGen.IsTileNearby` (`WorldGen.cs:8862-8884`) — the 235 stride-3
/// special case kept.
fn is_tile_nearby(world: &World, x: i32, y: i32, kind: u16, distance: i32) -> bool {
    let stride = if kind == 235 { 3 } else { 1 };
    let mut i = x - distance;
    while i <= x + distance {
        for j in y - distance..=y + distance {
            if in_world(world, i, j, 0)
                && world.tile(i, j).is_some_and(|t| t.active() && t.kind == kind)
            {
                return true;
            }
        }
        i += stride;
    }
    false
}

/// `SecretSeed.Variations.errorWorldAdjustment(double)`
/// (`WorldGen.cs:329-336`) — `< 1` active seeds returns 4, else
/// `(int)(value * ((count + 3) / 4))` (integer division). The count is the
/// micro-only `activeSecretSeedCount` (A5-1/A10-4), so the classic flags a
/// world carries never scale this ladder.
pub(crate) fn error_world_adjustment(value: f64, micro: MicroSeedFlags) -> i32 {
    let count = active_secret_seed_count(micro);
    if count < 1 {
        return 4;
    }
    (value * ((count + 3) / 4) as f64) as i32
}

/// `SecretSeed.DoErrorWorldGetRandomBlock` (`WorldGen.cs:1084-1092`) — the
/// `Next(TileID.Count)` re-roll until a plain solid block (not solidTop, not
/// frameImportant, not dungeon, not 58/226/404).
pub(crate) fn do_error_world_get_random_block(
    world: &World,
    rng: &mut super::Rng,
) -> u16 {
    let mut num = rng.range(0, crate::tiledata::TILE_COUNT as i32);
    while !TILE_SOLID.has(num as u16)
        || TILE_SOLID_TOP.has(num as u16)
        || world.frame_important[num as usize]
        || super::dungeon_features::is_dungeon_tile(num as u16)
        || num == 58
        || num == 226
        || num == 404
    {
        num = rng.range(0, crate::tiledata::TILE_COUNT as i32);
    }
    num as u16
}

/// `SecretSeed.ErrorWorldSwapTiles(Tile, Tile)` (`WorldGen.cs:1280-1295`) —
/// swap type + active + color(paint) + fullbrightBlock + invisibleBlock.
/// The invisible bit rides the world extras (the port's `invisible_block`
/// seam), the rest the tile fields.
fn error_world_swap_tiles(world: &mut World, x1: i32, y1: i32, x2: i32, y2: i32) {
    let (Some(a), Some(b)) = (world.tile(x1, y1).copied(), world.tile(x2, y2).copied()) else {
        return;
    };
    let inv_a = world.invisible_block(x1, y1);
    let inv_b = world.invisible_block(x2, y2);
    if let Some(t) = world.tile_mut(x1, y1) {
        t.kind = b.kind;
        set_flag(t, FLAG_ACTIVE, b.active());
        t.set_paint(b.paint());
        set_flag(t, FLAG_FULLBRIGHT, b.fullbright_block());
    }
    if let Some(t) = world.tile_mut(x2, y2) {
        t.kind = a.kind;
        set_flag(t, FLAG_ACTIVE, a.active());
        t.set_paint(a.paint());
        set_flag(t, FLAG_FULLBRIGHT, a.fullbright_block());
    }
    world.set_invisible_block(x1, y1, inv_b);
    world.set_invisible_block(x2, y2, inv_a);
}

fn set_flag(t: &mut crate::tile::Tile, flag: u8, on: bool) {
    if on {
        t.flags |= flag;
    } else {
        t.flags &= !flag;
    }
}

/// The error-world shuffle's cell gate — `!tileSolid || tileSolidTop ||
/// frameImportant` (the re-roll condition, `WorldGen.cs:1107`), plus the
/// per-loop extra terms the callers add.
fn shuffle_rejects(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return true;
    };
    !TILE_SOLID.has(t.kind) || TILE_SOLID_TOP.has(t.kind) || world.frame_important[t.kind as usize]
}

/// `SecretSeed.DoErrorWorldShuffleBlocks` (`WorldGen.cs:1094-1278`) — the
/// four loops: random-block replacement (`maxTilesX*10/adjustment`, halved
/// on skyblock), the pair swaps (`maxTilesX/2/adjustment`, the spawn-band
/// veto), the rect swaps (same count, the ±50 band veto), and the line
/// extensions (`maxTilesX*10/adjustment`, the direction walk copying the
/// source tile into inactive cells). `rng` is the pass stream.
pub(crate) fn do_error_world_shuffle_blocks(
    world: &mut World,
    rng: &mut super::Rng,
    flags: SeedFlags,
    micro: MicroSeedFlags,
) {
    let num = 30;
    let num2 = 50;
    let max_x = world.width;
    let max_y = world.height;
    let skyblock = flags.contains(SeedFlags::SKYBLOCK);
    let adj = error_world_adjustment(1.0, micro);
    // `:1098-1117`: the random-block replacement loop.
    let mut num3 = max_x * 10 / adj;
    if skyblock {
        num3 /= 2;
    }
    for _ in 0..num3 {
        let mut x = rng.range(num, max_x - num);
        let mut y = rng.range(num + num2, max_y - num);
        while shuffle_rejects(world, x, y) {
            x = rng.range(num, max_x - num);
            y = rng.range(num + num2, max_y - num);
        }
        let kind = do_error_world_get_random_block(world, rng);
        if let Some(t) = world.tile_mut(x, y) {
            t.kind = kind;
            if skyblock {
                t.flags |= FLAG_ACTIVE;
            }
        }
    }
    // `:1118-1147`: the pair swaps (the anyShimmer + neighbour-frame gates).
    num3 = max_x / 2 / adj;
    for _ in 0..num3 {
        let mut x1 = rng.range(num, max_x - num);
        let mut y1 = rng.range(num + num2, max_y - num);
        while any_shimmer(world, x1, y1)
            || shuffle_rejects(world, x1, y1)
            || world.frame_important[world.tile(x1, y1 - 1).map(|t| t.kind).unwrap_or(0) as usize]
            || world.frame_important[world.tile(x1, y1 + 1).map(|t| t.kind).unwrap_or(0) as usize]
        {
            x1 = rng.range(num, max_x - num);
            y1 = rng.range(num + num2, max_y - num);
        }
        let mut x2 = rng.range(num, max_x - num);
        let mut y2 = rng.range(num + num2, max_y - num);
        while any_shimmer(world, x2, y2)
            || shuffle_rejects(world, x2, y2)
            || world.frame_important[world.tile(x2, y2 - 1).map(|t| t.kind).unwrap_or(0) as usize]
            || world.frame_important[world.tile(x2, y2 + 1).map(|t| t.kind).unwrap_or(0) as usize]
        {
            x2 = rng.range(num, max_x - num);
            y2 = rng.range(num + num2, max_y - num);
        }
        // `:1135-1145`: the spawn-band veto (remix: the underworld centre;
        // else: the surface centre).
        if flags.contains(SeedFlags::REMIX) {
            if (x1 > max_x / 2 - 30 && x1 < max_x / 2 + 30 && y1 > max_y - 200)
                || (x2 > max_x / 2 - 30 && x2 < max_x / 2 + 30 && y2 > max_y - 200)
            {
                continue;
            }
        } else if (x1 > max_x / 2 - 30
            && x1 < max_x / 2 + 30
            && (y1 as f64) < world.world_surface)
            || (x2 > max_x / 2 - 30 && x2 < max_x / 2 + 30 && (y2 as f64) < world.world_surface)
        {
            continue;
        }
        error_world_swap_tiles(world, x1, y1, x2, y2);
    }
    // `:1148-1225`: the rect swaps.
    num3 = max_x / 2 / adj;
    for _ in 0..num3 {
        let (mut w, mut h);
        if rng.range(0, 2) == 0 {
            w = rng.range(5, 21);
            h = rng.range(1, 4);
        } else {
            w = rng.range(1, 4);
            h = rng.range(5, 21);
        }
        let x1 = rng.range(num, max_x - num);
        let y1 = rng.range(num + num2, max_y - num);
        let mut bad = false;
        for l in x1..x1 + w {
            for m in y1..y1 + h {
                if any_shimmer(world, l, m)
                    || shuffle_rejects(world, l, m)
                    || world.frame_important[world.tile(l, m - 1).map(|t| t.kind).unwrap_or(0) as usize]
                    || world.frame_important[world.tile(l, m + 1).map(|t| t.kind).unwrap_or(0) as usize]
                {
                    bad = true;
                    break;
                }
            }
            if bad {
                break;
            }
        }
        if bad {
            continue;
        }
        let x2 = rng.range(num, max_x - num);
        let y2 = rng.range(num + num2, max_y - num);
        bad = false;
        for n in x2..x2 + w {
            for o in y2..y2 + h {
                if any_shimmer(world, n, o)
                    || shuffle_rejects(world, n, o)
                    || world.frame_important[world.tile(n, o - 1).map(|t| t.kind).unwrap_or(0) as usize]
                    || world.frame_important[world.tile(n, o + 1).map(|t| t.kind).unwrap_or(0) as usize]
                {
                    bad = true;
                    break;
                }
            }
            if bad {
                break;
            }
        }
        if bad {
            continue;
        }
        // `:1207-1217`: the ±50 spawn-band veto.
        if flags.contains(SeedFlags::REMIX) {
            if (x1 + w / 2 > max_x / 2 - 50 && x1 < max_x / 2 + 50 && y1 > max_y - 200)
                || (x2 + w / 2 > max_x / 2 - 50 && x2 < max_x / 2 + 50 && y2 > max_y - 200)
            {
                continue;
            }
        } else if (x1 + w / 2 > max_x / 2 - 50
            && x1 < max_x / 2 + 50
            && (y1 as f64) < world.world_surface)
            || (x2 + w / 2 > max_x / 2 - 50 && x2 < max_x / 2 + 50 && (y2 as f64) < world.world_surface)
        {
            continue;
        }
        for dx in 0..w {
            for dy in 0..h {
                error_world_swap_tiles(world, x1 + dx, y1 + dy, x2 + dx, y2 + dy);
            }
        }
    }
    // `:1226-1277`: the line extensions.
    num3 = max_x * 10 / adj;
    for _ in 0..num3 {
        let mut x = rng.range(num, max_x - num);
        let mut y = rng.range(num + num2, max_y - num);
        while shuffle_rejects(world, x, y)
            || super::dungeon_features::is_dungeon_tile(world.tile(x, y).map(|t| t.kind).unwrap_or(0))
        {
            x = rng.range(num, max_x - num);
            y = rng.range(num + num2, max_y - num);
        }
        // `:1236-1255`: the axis direction (two Next(2) rolls).
        let (mut dx, mut dy) = (0.0f64, 0.0f64);
        if rng.range(0, 2) == 0 {
            if rng.range(0, 2) == 0 {
                dx = -1.0;
            } else {
                dx = 1.0;
            }
        } else if rng.range(0, 2) == 0 {
            dy = -1.0;
        } else {
            dy = 1.0;
        }
        let steps = rng.range(5, 21);
        let (mut cx, mut cy) = (x, y);
        for _ in 0..steps {
            cx += dx as i32;
            cy += dy as i32;
            if world.tile(cx, cy).is_some_and(|t| t.active()) {
                break;
            }
            // `:1269-1275`: the source loses slope/halfBrick; the target
            // copies active/type/color/fullbright/invisible.
            if let Some(t) = world.tile_mut(x, y) {
                t.set_slope(0);
                t.flags &= !crate::tile::FLAG_HALF_BRICK;
            }
            let src = world.tile(x, y).copied();
            let inv = world.invisible_block(x, y);
            if let (Some(src), Some(t)) = (src, world.tile_mut(cx, cy)) {
                set_flag(t, FLAG_ACTIVE, src.active());
                t.kind = src.kind;
                t.set_paint(src.paint());
                set_flag(t, FLAG_FULLBRIGHT, src.fullbright_block());
            }
            world.set_invisible_block(cx, cy, inv);
        }
    }
}

/// `SecretSeed.DoPooEverywhere` (`WorldGen.cs:2966-2993`) — the poo-666
/// TileRunner scatter: `area * 0.0002` sites divided by
/// `(2 + activeSecretSeedCount) / 3` (min 1), the 30-step downward solid
/// find, the dungeon/cloud/wall-73 veto (skyblock bypasses it), then
/// `TileRunner(x, y, Next(5,12), Next(10,31), 666, addTile:true)`.
pub(crate) fn do_poo_everywhere(
    world: &mut World,
    rng: &mut super::Rng,
    flags: SeedFlags,
    micro: MicroSeedFlags,
) {
    let num = 40;
    let mut count = ((world.width * world.height) as f64 * 0.0002) as i32;
    let mut div = (2 + active_secret_seed_count(micro)) as i32 / 3;
    if div < 1 {
        div = 1;
    }
    count /= div;
    let skyblock = flags.contains(SeedFlags::SKYBLOCK);
    let runner_opts = TileRunnerOpts {
        add_tile: true,
        ..TileRunnerOpts::for_world(world)
    };
    let world_surface = world.world_surface;
    for _ in 0..count {
        let x = rng.range(num, world.width - num);
        let mut y = rng.range(num, world.height - num);
        for _ in 0..30 {
            if solid_tile(world, x, y) {
                break;
            }
            y += 1;
        }
        let gate = world.tile(x, y).is_some_and(|t| {
            skyblock
                || !t.active()
                || (!super::dungeon_features::is_dungeon_tile(t.kind)
                    && !super::dungeon_features::is_dungeon_wall(t.wall)
                    && !SET_CLOUDS.has(t.kind)
                    && t.wall != 73)
        });
        if gate && solid_tile(world, x, y) {
            let strength = rng.range(5, 12);
            let steps = rng.range(10, 31);
            tile_runner(world, rng, x, y, strength as f64, steps, 666, world_surface, &runner_opts);
        }
    }
}

/// `WorldGen.RemoveSpecificTilesUnderSpawn` (`WorldGen.cs:24953-24987`) —
/// the 50-row × 5-column `RemoveWhenUnderSpawn` kill sweep under the spawn
/// (`KillTile(fail:false, effectOnly:false, noItem:true)` — the port's
/// `kill_tile(no_item)` seam).
pub(crate) fn remove_specific_tiles_under_spawn(world: &mut World, spawn_x: i32, spawn_y: i32) {
    for i in 0..50 {
        let y = spawn_y + i;
        if !in_world(world, spawn_x, y, 5) {
            continue;
        }
        for dx in [0, -1, -2, 1, 2] {
            let x = spawn_x + dx;
            if world
                .tile(x, y)
                .is_some_and(|t| t.active() && SET_REMOVE_WHEN_UNDER_SPAWN.has(t.kind))
            {
                crate::edit::kill_tile_legacy(world, x, y, true);
            }
        }
    }
}

/// `WorldGen.PlaceTorchesAroundSpawn` (`WorldGen.cs:24989-25087`) — the
/// 2000-attempt torch scatter: the growing ±num box (num caps at 120), the
/// 200-retry InWorld(50) find, the ±1 horizontal walk to the first solid
/// (maxTilesX/2 budget), the step-back, the torch-4 proximity gate
/// (distance 20, skyblock 15) and the biome style ladder
/// (60→21, 70→22, 161/147→9, 53→16, 25→18, 203→19). The placement rides the
/// port's `place_torch` seam (the C# `PlaceTile(…, 4, …, style)`).
pub(crate) fn place_torches_around_spawn(
    world: &mut World,
    rng: &mut super::Rng,
    flags: SeedFlags,
    spawn_x: i32,
    spawn_y: i32,
) {
    let mut num = 1;
    let distance = if flags.contains(SeedFlags::SKYBLOCK) { 15 } else { 20 };
    let mut i = 0;
    while i < 2000 {
        if num < 120 {
            num += 1;
        }
        let (min_x, max_x) = (spawn_x - num, spawn_x + num);
        let (min_y, max_y) = (spawn_y - num, spawn_y + num);
        let mut x = rng.range(min_x, max_x);
        let mut y = rng.range(min_y, max_y);
        let mut budget = 200;
        while budget > 0 && !in_world(world, x, y, 50) {
            budget -= 1;
            x = rng.range(min_x, max_x);
            y = rng.range(min_y, max_y);
        }
        if budget <= 0 {
            break;
        }
        let mut dir = 1;
        if rng.range(0, 2) == 0 {
            dir *= -1;
        }
        if world.tile(x, y).is_some_and(|t| !t.active() && t.liquid == 0) {
            let mut walk = world.width / 2;
            while !world.tile(x, y).is_some_and(|t| t.active()) {
                walk -= 1;
                if walk <= 0 {
                    break;
                }
                x += dir;
                if !in_world(world, x, y, 50) {
                    x -= dir;
                    break;
                }
            }
            if walk <= 0 {
                i += 1;
                continue;
            }
            x -= dir;
            if !is_tile_nearby(world, x, y, 4, distance) {
                let style = if is_tile_nearby(world, x, y, 60, 25) {
                    21
                } else if is_tile_nearby(world, x, y, 70, 25) {
                    22
                } else if is_tile_nearby(world, x, y, 161, 25) {
                    9
                } else if is_tile_nearby(world, x, y, 147, 25) {
                    9
                } else if is_tile_nearby(world, x, y, 53, 25) {
                    16
                } else if is_tile_nearby(world, x, y, 25, 25) {
                    18
                } else if is_tile_nearby(world, x, y, 203, 25) {
                    19
                } else {
                    0
                };
                crate::edit::place_torch(world, x, y, style);
            }
        } else {
            // `:25084`: the occupied-cell retry does not consume the attempt.
            i -= 1;
        }
        i += 1;
    }
}

/// `WorldGen.DoAdditionalChangesAroundSpawnIfNeeded`
/// (`WorldGen.cs:24936-24951`) — the torch scatter + the noTraps under-spawn
/// removal. The default spawn coords read `Main.spawnTileX/Y` (the port's
/// `world.spawn_x/y`).
pub(crate) fn do_additional_changes_around_spawn_if_needed(
    world: &mut World,
    rng: &mut super::Rng,
    flags: SeedFlags,
) {
    let spawn_x = world.spawn_x;
    let spawn_y = world.spawn_y;
    place_torches_around_spawn(world, rng, flags, spawn_x, spawn_y);
    if flags.contains(SeedFlags::NO_TRAPS) {
        remove_specific_tiles_under_spawn(world, spawn_x, spawn_y);
    }
}

// --- RandomizeWorldSpawn / CheckForGoodTeleportationSpot --------------------
//
// `SecretSeed.DoRandomSpawn` (`WorldGen.cs:1883-1890`), `WorldGen.RandomizeWorldSpawn`
// (`WorldGen.cs:24111-24198`), the `DoNoSurface` tail (`:1035-1039`) and
// `Utils.CheckForGoodTeleportationSpot` (`Utils.cs:518-649`) with the
// `Collision.*` probes the search calls (`Collision.cs:1575-1690`,
// `:2299-2460`, `:2713-2746`, `:3123-3238`). The collision probes are the
// static generation-time subset (no players, no doors/hoiks): the runtime
// copies live in tr-app's `collision.rs`, which tr-core cannot see.

use crate::tile::Tile;

/// `Main.tile[x, y]` with a null/out-of-world read resolving to the default
/// empty tile (`new Tile()`).
fn tile_or_default(world: &World, x: i32, y: i32) -> Tile {
    world.tile(x, y).copied().unwrap_or_default()
}

/// `Main.tileSolid[type]` (`TileSet` lookup with the `type < Count` guard).
fn kind_solid(kind: u16) -> bool {
    (kind as usize) < crate::tiledata::TILE_COUNT && TILE_SOLID.has(kind)
}

/// `Collision.SolidCollision(Position, Width, Height)` (`Collision.cs:2713-2746`):
/// active, not actuated, `tileSolid[type] && !tileSolidTop[type]`, half-brick
/// top shrunk by 8 px, AABB test against the tile's box.
fn solid_collision(world: &World, px: f32, py: f32, width: i32, height: i32) -> bool {
    let xmax = (world.width - 1).max(0);
    let ymax = (world.height - 40).max(0);
    let x0 = ((px / 16.0) as i32 - 1).clamp(0, xmax);
    let x1 = (((px + width as f32) / 16.0) as i32 + 2).clamp(0, xmax);
    let y0 = ((py / 16.0) as i32 - 1).clamp(0, ymax);
    let y1 = (((py + height as f32) / 16.0) as i32 + 2).clamp(0, ymax);
    for i in x0..x1 {
        for j in y0..y1 {
            let Some(t) = world.tile(i, j) else { continue };
            if t.inactive() || !t.active() || !TILE_SOLID.has(t.kind) || TILE_SOLID_TOP.has(t.kind) {
                continue;
            }
            let rx = i as f32 * 16.0;
            let mut ry = j as f32 * 16.0;
            let mut rh = 16.0f32;
            if t.half_brick() {
                ry += 8.0;
                rh -= 8.0;
            }
            if px + width as f32 > rx && px < rx + 16.0 && py + height as f32 > ry && py < ry + rh {
                return true;
            }
        }
    }
    false
}

/// `Collision.WetCollision` (`Collision.cs:1575-1655`): the `honey`/`shimmer`
/// statics it also sets are not read by the generation callers.
fn wet_collision(world: &World, px: f32, py: f32, width: i32, height: i32) -> bool {
    let num = 10.min(width);
    let num2 = (height / 2).min(height);
    let mut cx = px + (width / 2) as f32;
    let mut cy = py + (height / 2) as f32;
    cx -= (num / 2) as f32;
    cy -= (num2 / 2) as f32;
    let xmax = (world.width - 1).max(0);
    let ymax = (world.height - 40).max(0);
    let x0 = ((px / 16.0) as i32 - 1).clamp(0, xmax);
    let x1 = (((px + width as f32) / 16.0) as i32 + 2).clamp(0, xmax);
    let y0 = ((py / 16.0) as i32 - 1).clamp(0, ymax);
    let y1 = (((py + height as f32) / 16.0) as i32 + 2).clamp(0, ymax);
    for i in x0..x1 {
        for j in y0..y1 {
            let Some(t) = world.tile(i, j) else { continue };
            let rx = i as f32 * 16.0;
            if t.liquid > 0 {
                let num5 = (256 - t.liquid as i32) as f32 / 32.0;
                let ry = j as f32 * 16.0 + num5 * 2.0;
                let rh = 16 - (num5 * 2.0) as i32;
                if cx + num as f32 > rx
                    && cx < rx + 16.0
                    && cy + num2 as f32 > ry
                    && cy < ry + rh as f32
                {
                    return true;
                }
            } else if t.active() && t.slope() != 0 && j > 0 {
                if world.tile(i, j - 1).is_some_and(|u| u.liquid > 0) {
                    let ry = j as f32 * 16.0;
                    if cx + num as f32 > rx
                        && cx < rx + 16.0
                        && cy + num2 as f32 > ry
                        && cy < ry + 16.0
                    {
                        return true;
                    }
                }
            }
        }
    }
    false
}

/// `Collision.LavaCollision` (`Collision.cs:1657-1690`).
fn lava_collision(world: &World, px: f32, py: f32, width: i32, height: i32) -> bool {
    let xmax = (world.width - 1).max(0);
    let ymax = (world.height - 40).max(0);
    let x0 = ((px / 16.0) as i32 - 1).clamp(0, xmax);
    let x1 = (((px + width as f32) / 16.0) as i32 + 2).clamp(0, xmax);
    let y0 = ((py / 16.0) as i32 - 1).clamp(0, ymax);
    let y1 = (((py + height as f32) / 16.0) as i32 + 2).clamp(0, ymax);
    for i in x0..x1 {
        for j in y0..y1 {
            let Some(t) = world.tile(i, j) else { continue };
            if t.liquid == 0 || t.liquid_kind() != crate::tile::LiquidKind::Lava {
                continue;
            }
            let rx = i as f32 * 16.0;
            let num3 = (256 - t.liquid as i32) as f32 / 32.0;
            let ry = j as f32 * 16.0 + num3 * 2.0;
            let rh = 16 - (num3 * 2.0) as i32;
            if px + width as f32 > rx && px < rx + 16.0 && py + height as f32 > ry && py < ry + rh as f32 {
                return true;
            }
        }
    }
    false
}

/// `Collision.CanTileHurt(type, i, j, null)` (`Collision.cs:3219-3238`) at
/// generation time: no player, so `fireWalk` is false and the hot set hurts.
fn can_tile_hurt(kind: u16, good_world: bool, dont_starve: bool) -> bool {
    if kind == 230 && !good_world {
        return false;
    }
    if kind == 80 && !dont_starve {
        return false;
    }
    crate::tiledata::SET_TOUCH_DAMAGE_BLEEDING.has(kind)
        || crate::tiledata::SET_SUFFOCATE.has(kind)
        || ((kind as usize) < crate::tiledata::TILE_COUNT
            && crate::tiledata::SET_TOUCH_DAMAGE_IMMEDIATE[kind as usize] > 0)
        || crate::tiledata::SET_TOUCH_DAMAGE_HOT.has(kind)
}

/// `Collision.AnyHurtingTiles` (`Collision.cs:3123-3126`) → `HurtTiles`
/// (`:3128-3217`): the hurting-tile probe (the `HurtTile` it returns only
/// ever matters as `type >= 0` here).
fn any_hurting_tiles(
    world: &World,
    px: f32,
    py: f32,
    width: i32,
    height: i32,
    good_world: bool,
    dont_starve: bool,
) -> bool {
    let x0 = ((px / 16.0) as i32 - 1).max(0);
    let x1 = (((px + width as f32) / 16.0) as i32 + 2).clamp(0, world.width);
    let y0 = ((py / 16.0) as i32 - 1).max(0);
    let y1 = (((py + height as f32) / 16.0) as i32 + 2).clamp(0, (world.height - 40).max(0));
    for i in x0..x1 {
        for j in y0..y1 {
            let Some(t) = world.tile(i, j) else { continue };
            if t.inactive() || !t.active() {
                continue;
            }
            let rx = i as f32 * 16.0;
            let mut ry = j as f32 * 16.0;
            let mut rh = 16.0f32;
            if t.half_brick() {
                ry += 8.0;
                rh -= 8.0;
            }
            let num6: f32 = if crate::tiledata::SET_SUFFOCATE.has(t.kind) { 2.0 } else { 0.0 };
            if px + width as f32 - num6 < rx
                || px + num6 > rx + 16.0
                || py + height as f32 - num6 < ry - 0.5
                || py + num6 > ry + rh + 0.5
                || !can_tile_hurt(t.kind, good_world, dont_starve)
            {
                continue;
            }
            if t.slope() > 0 {
                if num6 > 0.0 {
                    continue;
                }
                let mut num7 = 0;
                if t.right_slope() && px > rx {
                    num7 += 1;
                }
                if t.left_slope() && px + width as f32 < rx + 16.0 {
                    num7 += 1;
                }
                if t.bottom_slope() && py > ry {
                    num7 += 1;
                }
                if t.top_slope() && py + height as f32 < ry + rh {
                    num7 += 1;
                }
                if num7 == 2 {
                    continue;
                }
            }
            return true;
        }
    }
    false
}

/// `Main.tileSolid || (Main.tileSolidTop && frameY == 0)` — the `Collision.TileCollision`
/// per-tile gate (active, not actuated; leaf 192 is solid at runtime).
fn tc_solid(t: &Tile) -> bool {
    if !t.active() || t.inactive() {
        return false;
    }
    if (t.kind as usize) >= crate::tiledata::TILE_COUNT {
        return false;
    }
    TILE_SOLID.has(t.kind) || (TILE_SOLID_TOP.has(t.kind) && t.frame_y == 0)
}

/// `Collision.TileCollision` (`Collision.cs:2299-2460`) with `gravDir = 1`,
/// `fallThrough = false`, `fall2 = false`, no door/aetherium exemptions — the
/// four axis probes `CheckForGoodTeleportationSpot` runs (`Utils.cs:626-645`).
/// Returns the resolved velocity (the caller compares it against `vel`).
fn teleport_tile_collision(world: &World, pos: [f32; 2], vel: [f32; 2], width: f32, height: f32) -> [f32; 2] {
    let mut result = vel;
    let target = [pos[0] + vel[0], pos[1] + vel[1]];
    let x0 = (pos[0] / 16.0) as i32 - 1;
    let x1 = ((pos[0] + width) / 16.0) as i32 + 2;
    let y0 = (pos[1] / 16.0) as i32 - 1;
    let y1 = ((pos[1] + height) / 16.0) as i32 + 2;
    let mut num = -1i32;
    let mut num2 = -1i32;
    let mut num3 = -1i32;
    let mut num4 = -1i32;
    let cx0 = x0.clamp(0, (world.width - 1).max(0));
    let cx1 = x1.clamp(0, (world.width - 1).max(0));
    let bottom = (world.height - 40).max(0);
    let cy0 = y0.clamp(0, bottom);
    let cy1 = y1.clamp(0, bottom);
    let mut num6 = (cy1 + 3) as f32 * 16.0;
    for i in cx0..cx1 {
        for j in cy0..cy1 {
            let Some(t) = world.tile(i, j) else { continue };
            if !tc_solid(t) {
                continue;
            }
            let rx = i as f32 * 16.0;
            let mut ry = j as f32 * 16.0;
            let mut rh = 16.0f32;
            if t.half_brick() {
                ry += 8.0;
                rh -= 8.0;
            }
            if !(target[0] + width > rx)
                || !(target[0] < rx + 16.0)
                || !(target[1] + height > ry)
                || !(target[1] < ry + rh)
            {
                continue;
            }
            let mut flag2 = false;
            let mut flag3 = false;
            let s = t.slope();
            if s > 2 {
                if s == 3 && pos[1] + vel[0].abs() >= ry && pos[0] >= rx {
                    flag3 = true;
                }
                if s == 4 && pos[1] + vel[0].abs() >= ry && pos[0] + width <= rx + 16.0 {
                    flag3 = true;
                }
            } else if s > 0 {
                flag2 = true;
                if s == 1 && pos[1] + height - vel[0].abs() <= ry + rh && pos[0] >= rx {
                    flag3 = true;
                }
                if s == 2 && pos[1] + height - vel[0].abs() <= ry + rh && pos[0] + width <= rx + 16.0 {
                    flag3 = true;
                }
            }
            if flag3 {
                continue;
            }
            let solid_top = TILE_SOLID_TOP.has(t.kind);
            if pos[1] + height <= ry {
                if !solid_top && num6 > ry {
                    num3 = i;
                    num4 = j;
                    if rh < 16.0 {
                        num4 += 1;
                    }
                    if num3 != num && !flag2 {
                        result[1] = ry - (pos[1] + height);
                        num6 = ry;
                    }
                }
            } else if pos[0] + width <= rx && !solid_top {
                let ls = world.tile(i - 1, j).map(|t| t.slope()).unwrap_or(0);
                if ls != 2 && ls != 4 {
                    num = i;
                    num2 = j;
                    if num2 != num4 {
                        result[0] = rx - (pos[0] + width);
                    }
                    if num3 == num {
                        result[1] = vel[1];
                    }
                }
            } else if pos[0] >= rx + 16.0 && !solid_top {
                let rs = world.tile(i + 1, j).map(|t| t.slope()).unwrap_or(0);
                if rs != 1 && rs != 3 {
                    num = i;
                    num2 = j;
                    if num2 != num4 {
                        result[0] = rx + 16.0 - pos[0];
                    }
                    if num3 == num {
                        result[1] = vel[1];
                    }
                }
            } else if pos[1] >= ry + rh && !solid_top {
                num3 = i;
                num4 = j;
                result[1] = ry + rh - pos[1] + 0.01;
                if num4 == num2 {
                    result[0] = vel[0];
                }
            }
        }
    }
    result
}

/// `Utils.CheckForGoodTeleportationSpot_CheckNoInvalidTiles`
/// (`Utils.cs:484-516`): false when any active tile in the ±range square
/// around `(tpx, tpy)` is in the avoid list.
fn teleport_check_no_invalid_tiles(
    world: &World,
    tpx: i32,
    tpy: i32,
    tiles_to_avoid: &[i32],
    range: i32,
) -> bool {
    if range > 0 && !tiles_to_avoid.is_empty() {
        for i in -range..=range {
            for j in -range..=range {
                let x = tpx + i;
                let y = tpy + j;
                if !in_world(world, x, y, 2) {
                    continue;
                }
                let Some(t) = world.tile(x, y) else { continue };
                if !t.active() {
                    continue;
                }
                if tiles_to_avoid.contains(&(t.kind as i32)) {
                    return false;
                }
            }
        }
    }
    true
}

/// `Utils.RandomTeleportationAttemptSettings` (`Utils.cs:38-69`) — the fields
/// the two generation callers set. `teleporteeVelocity` is always zero (its
/// `SlopeCollision` call result is discarded: pass-by-value return unused),
/// `allowSolidTopFloor` is always false.
struct TeleportAttemptSettings<'a> {
    avoid_lava: bool,
    avoid_any_liquid: bool,
    avoid_hurt_tiles: bool,
    avoid_walls: bool,
    mostly_solid_floor: bool,
    strict_range: bool,
    max_fall: i32,
    attempts: i32,
    tiles_to_avoid: &'a [i32],
    tiles_to_avoid_range: i32,
    specialized: Option<&'a dyn Fn(i32, i32, &Tile, &Tile, &Tile) -> bool>,
    good_world: bool,
    dont_starve: bool,
    dual_dungeons: bool,
}

/// `Utils.CheckForGoodTeleportationSpot` (`Utils.cs:518-649`): the 5000/250-
/// attempt random spawn search. Returns `(canSpawn, vector.X, vector.Y)`.
/// Generation statics: `NPC.downedPlantBoss`/`downedBoss3` are false, so the
/// wall-87 and underground-dungeon-wall vetoes always apply.
fn check_for_good_teleportation_spot(
    world: &World,
    rng: &mut super::Rng,
    start_x: i32,
    range_x: i32,
    start_y: i32,
    range_y: i32,
    s: &TeleportAttemptSettings<'_>,
) -> (bool, f32, f32) {
    let num6 = 20i32;
    let num2 = 42i32;
    let rect_left = start_x;
    let rect_top = start_y;
    let rect_right = start_x + range_x + 1;
    let rect_bottom = start_y + range_y + 1;
    let contains = |x: i32, y: i32| {
        x >= rect_left && x < rect_right && y >= rect_top && y < rect_bottom
    };
    let mut can_spawn = false;
    let mut vector = (0.0f32, 0.0f32);
    let mut num3 = 0;
    while !can_spawn && num3 < s.attempts {
        num3 += 1;
        let mut num4 = rng.range(rect_left, rect_right + 1);
        let mut num5 = rng.range(rect_top, rect_bottom + 1);
        let clamp_x_hi = (world.width - 45).max(45);
        let clamp_y_hi = (world.height - 45).max(45);
        num4 = num4.clamp(45, clamp_x_hi);
        num5 = num5.clamp(45, clamp_y_hi);
        if s.strict_range && !contains(num4, num5) {
            continue;
        }
        vector = (
            num4 as f32 * 16.0 + (-(num6 / 2) + 8) as f32,
            num5 as f32 * 16.0 - num2 as f32,
        );
        if solid_collision(world, vector.0, vector.1, num6, num2) {
            continue;
        }
        let tile = tile_or_default(world, num4, num5);
        if (s.avoid_walls && tile.wall > 0)
            || tile.wall == 87
            || (super::dungeon_features::is_dungeon_wall(tile.wall)
                && num5 as f64 > world.world_surface)
            || !teleport_check_no_invalid_tiles(
                world,
                num4,
                num5,
                s.tiles_to_avoid,
                s.tiles_to_avoid_range,
            )
        {
            continue;
        }
        let mut flag = false;
        let mut num8 = 0i32;
        while num8 < s.max_fall {
            if s.strict_range && !contains(num4, num5 + num8) {
                flag = true;
                break;
            }
            let tile2 = tile_or_default(world, num4, num5 + num8);
            vector = (
                num4 as f32 * 16.0 + (-(num6 / 2) + 8) as f32,
                (num5 + num8) as f32 * 16.0 - num2 as f32,
            );
            // `Collision.SlopeCollision(vector, teleporteeVelocity, num6, num2,
            // teleporteeGravityDirection)` (`Utils.cs:571`): both arguments are
            // passed by value and the result is discarded — no observable effect.
            if !solid_collision(world, vector.0, vector.1, num6, num2 + 1) {
                num8 += 1;
                continue;
            }
            if tile2.active() && !tile2.inactive() && kind_solid(tile2.kind) {
                break;
            }
            num8 += 1;
        }
        if flag {
            continue;
        }
        let num9 = (vector.0 / 16.0) as i32;
        let num10 = (vector.1 / 16.0) as i32;
        if !teleport_check_no_invalid_tiles(world, num9, num10, s.tiles_to_avoid, s.tiles_to_avoid_range) {
            continue;
        }
        let num11 = ((vector.0 + num6 as f32 * 0.5) / 16.0) as i32;
        let num12 = ((vector.1 + num2 as f32) / 16.0) as i32;
        let tile_safely = tile_or_default(world, num9, num10);
        let tile_safely2 = tile_or_default(world, num11, num12);
        let tile_safely3 = tile_or_default(world, num11 - 1, num12);
        let tile_safely4 = tile_or_default(world, num11 + 1, num12);
        if let Some(f) = s.specialized {
            if !f(num11, num12, &tile_safely2, &tile_safely3, &tile_safely4) {
                continue;
            }
        }
        if s.avoid_any_liquid && tile_safely2.liquid > 0 {
            continue;
        }
        if s.mostly_solid_floor {
            let flag2 = tile_safely3.active()
                && !tile_safely3.inactive()
                && kind_solid(tile_safely3.kind)
                && !TILE_SOLID_TOP.has(tile_safely3.kind);
            let flag3 = tile_safely4.active()
                && !tile_safely4.inactive()
                && kind_solid(tile_safely4.kind)
                && !TILE_SOLID_TOP.has(tile_safely4.kind);
            if !flag2 && !flag3 {
                continue;
            }
        }
        if (s.avoid_walls && tile_safely.wall > 0)
            || (s.avoid_any_liquid && wet_collision(world, vector.0, vector.1, num6, num2))
            || (s.avoid_lava && lava_collision(world, vector.0, vector.1, num6, num2))
            || (s.avoid_hurt_tiles
                && any_hurting_tiles(world, vector.0, vector.1, num6, num2, s.good_world, s.dont_starve))
            || solid_collision(world, vector.0, vector.1, num6, num2)
            || num8 >= s.max_fall - 1
        {
            continue;
        }
        if teleport_tile_collision(
            world,
            [vector.0 - 16.0, vector.1],
            [16.0, 0.0],
            num6 as f32,
            num2 as f32,
        ) != [16.0, 0.0]
        {
            continue;
        }
        if teleport_tile_collision(
            world,
            [vector.0 + 16.0, vector.1],
            [-16.0, 0.0],
            num6 as f32,
            num2 as f32,
        ) != [-16.0, 0.0]
        {
            continue;
        }
        if teleport_tile_collision(
            world,
            [vector.0, vector.1 - 16.0],
            [0.0, 16.0],
            num6 as f32,
            num2 as f32,
        ) != [0.0, 16.0]
        {
            continue;
        }
        let down = teleport_tile_collision(
            world,
            [vector.0, vector.1 + 16.0],
            [0.0, -16.0],
            num6 as f32,
            num2 as f32,
        );
        if down == [0.0, -16.0]
            && !(s.dual_dungeons && crate::scene::inside_unbreakable_walls(world, num9, num10))
        {
            can_spawn = true;
            break;
        }
    }
    (can_spawn, vector.0, vector.1)
}

/// `WorldGen.GetRightMostDungeonTile` (`WorldGen.cs:24065-24086`): the right-
/// most dungeon tile/wall inside dungeon 0's `outerPotentialDungeonBounds`;
/// 300 when there is no dungeon-0 genvars entry.
fn right_most_dungeon_tile(world: &World, gv: &super::pipeline::GenVars) -> i32 {
    let ctx = super::settle_liquids::dungeon_context(world, gv);
    let Some(&(left, top, right, bottom)) = ctx.outer_bounds.first() else {
        return 300;
    };
    let mut result = left;
    for i in left..right {
        for j in top..bottom {
            if let Some(t) = world.tile(i, j) {
                if (t.active() && super::dungeon_features::is_dungeon_tile(t.kind))
                    || super::dungeon_features::is_dungeon_wall(t.wall)
                {
                    result = i;
                    break;
                }
            }
        }
    }
    result
}

/// `WorldGen.GetLeftMostDungeonTile` (`WorldGen.cs:24088-24109`).
fn left_most_dungeon_tile(world: &World, gv: &super::pipeline::GenVars) -> i32 {
    let ctx = super::settle_liquids::dungeon_context(world, gv);
    let Some(&(left, top, right, bottom)) = ctx.outer_bounds.first() else {
        return world.width - 300;
    };
    let mut num = right;
    let mut num2 = right;
    while num2 > left {
        for i in top..bottom {
            if let Some(t) = world.tile(num2, i) {
                if (t.active() && super::dungeon_features::is_dungeon_tile(t.kind))
                    || super::dungeon_features::is_dungeon_wall(t.wall)
                {
                    num = num2;
                    break;
                }
            }
        }
        num2 -= 1;
    }
    num
}

/// `WorldGen.RandomizeWorldSpawn` (`WorldGen.cs:24111-24198`): sets
/// `worldSpawnHasBeenRandomized`, builds the avoid-tile table with the seed
/// filters, and moves `Main.spawnTileX/Y` to the `CheckForGoodTeleportationSpot`
/// result (`spawnTileX/Y = (int)(vector.XY / 16f)`). The C# draws `Main.rand`
/// (the FinalCleanup stream).
pub(crate) fn randomize_world_spawn(
    world: &mut World,
    gv: &mut super::pipeline::GenVars,
    rng: &mut super::Rng,
    flags: SeedFlags,
    micro: MicroSeedFlags,
) {
    gv.world_spawn_has_been_randomized = true;
    let _ = (world.spawn_x, world.spawn_y);
    let max_x = world.width;
    let num = max_x / 10;
    let (num2, num3);
    if gv.dungeon_side_left {
        // `GenVars.CurrentDungeonGenVars.dungeonSide <= DungeonSide.Left`
        num2 = right_most_dungeon_tile(world, gv);
        num3 = max_x - num2 - num;
    } else {
        num2 = num;
        num3 = left_most_dungeon_tile(world, gv) - num2;
    }
    let teleport_start_y = world.world_surface as i32 + 200;
    let teleport_range_y = world.rock_layer as i32;
    let mut tiles: Vec<i32> = vec![
        60, 70, 23, 199, 661, 662, 161, 147, 162, 41, 43, 44, 226, 57, 633, 53, 397, 396, 25, 163,
        112, 398, 400, 203, 200, 234, 399, 401, 117, 164, 116, 402, 403, 379, 135, 37,
    ];
    let no_traps = flags.contains(SeedFlags::NO_TRAPS);
    let error = micro.contains(MicroSeedFlags::ERROR_WORLD);
    let frozen = micro.contains(MicroSeedFlags::WORLD_IS_FROZEN);
    let infected = micro.contains(MicroSeedFlags::WORLD_IS_INFECTED);
    let not_the_bees = flags.contains(SeedFlags::NOT_THE_BEES);
    for v in tiles.iter_mut() {
        let a = *v;
        if no_traps && a == 135 {
            *v = -1;
        }
        if error && matches!(a, 57 | 70 | 161 | 53 | 397 | 396 | 163 | 200 | 135 | 379 | 37) {
            *v = -1;
        }
        if frozen {
            if matches!(a, 161 | 147 | 162) {
                *v = -1;
            }
            if infected && matches!(a, 163 | 200) {
                *v = -1;
            }
        }
        if not_the_bees {
            if a == 60 {
                *v = -1;
            }
            if infected && matches!(a, 661 | 662) {
                *v = -1;
            }
        }
        if infected && matches!(a, 23 | 199 | 25 | 203) {
            *v = -1;
        }
    }
    let settings = TeleportAttemptSettings {
        avoid_lava: true,
        avoid_any_liquid: true,
        avoid_hurt_tiles: true,
        avoid_walls: true,
        mostly_solid_floor: true,
        strict_range: true,
        max_fall: 100,
        attempts: 5000,
        tiles_to_avoid: &tiles,
        tiles_to_avoid_range: 60,
        specialized: None,
        good_world: flags.contains(SeedFlags::FOR_THE_WORTHY),
        dont_starve: flags.contains(SeedFlags::DONT_STARVE),
        dual_dungeons: micro.contains(MicroSeedFlags::DUAL_DUNGEONS),
    };
    let (flag, vx, vy) =
        check_for_good_teleportation_spot(world, rng, num2, num3, teleport_start_y, teleport_range_y, &settings);
    if flag {
        world.spawn_x = (vx / 16.0) as i32;
        world.spawn_y = (vy / 16.0) as i32;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `errorWorldAdjustment`: < 1 active seed returns 4; else the
    /// (count+3)/4 integer scale (`WorldGen.cs:329-336`).
    #[test]
    fn w4_f24_error_world_adjustment_ladder() {
        let none = MicroSeedFlags::none();
        assert_eq!(error_world_adjustment(1.0, none), 4);
        // One micro-seed: (1+3)/4 = 1.
        let one = MicroSeedFlags::from(MicroSeedFlags::POO_EVERYWHERE);
        assert_eq!(error_world_adjustment(1.0, one), 1);
        // Five micro-seeds: (5+3)/4 = 2.
        let five = MicroSeedFlags::from(
            MicroSeedFlags::POO_EVERYWHERE
                | MicroSeedFlags::ERROR_WORLD
                | MicroSeedFlags::NO_SURFACE
                | MicroSeedFlags::EXTRA_LIQUID
                | MicroSeedFlags::RANDOM_SPAWN,
        );
        assert_eq!(error_world_adjustment(1.0, five), 2);
        // A5-1/A10-4 red-before: the retired classic-flag argument counted
        // the nine `WorldSeedOption_*` bits, so `one` + all classic flags
        // scaled to 3 (count 9 → (9+3)/4). C# `activeSecretSeedCount` is
        // micro-only, so the ladder stays at 1.
        assert_eq!(active_secret_seed_count(one), 1);
    }

    /// `DoErrorWorldGetRandomBlock` never returns a solidTop/frameImportant/
    /// dungeon/58/226/404 kind (`WorldGen.cs:1084-1092`); a == b replay.
    #[test]
    fn w4_f24_error_world_random_block_is_plain_solid() {
        let mut w = crate::worldgen::generate(&crate::worldgen::GenOptions {
            width: 512,
            height: 512,
            seed: 42,
            ..Default::default()
        });
        let pick = |w: &World| {
            let mut rng = super::super::Rng::from_seed(9);
            (0..20).map(|_| do_error_world_get_random_block(w, &mut rng)).collect::<Vec<_>>()
        };
        let a = pick(&w);
        let b = pick(&w);
        assert_eq!(a, b);
        for k in a {
            assert!(TILE_SOLID.has(k));
            assert!(!TILE_SOLID_TOP.has(k));
            assert!(!w.frame_important[k as usize]);
            assert!(!super::super::dungeon_features::is_dungeon_tile(k));
            assert!(!matches!(k, 58 | 226 | 404));
        }
        let _ = &mut w;
    }

    /// `ErrorWorldSwapTiles` swaps type/active/paint/fullbright/invisible
    /// (`WorldGen.cs:1280-1295`).
    #[test]
    fn w4_f24_error_world_swap_is_symmetric() {
        let mut w = World::new("t".into(), 64, 64);
        if let Some(t) = w.tile_mut(1, 1) {
            t.kind = 1;
            t.flags |= FLAG_ACTIVE;
            t.set_paint(3);
        }
        if let Some(t) = w.tile_mut(2, 2) {
            t.kind = 40;
            t.set_paint(7);
            t.flags |= FLAG_FULLBRIGHT;
        }
        w.set_invisible_block(1, 1, true);
        error_world_swap_tiles(&mut w, 1, 1, 2, 2);
        let a = w.tile(1, 1).unwrap();
        let b = w.tile(2, 2).unwrap();
        assert_eq!(a.kind, 40);
        assert!(!a.active());
        assert_eq!(a.paint(), 7);
        assert!(a.fullbright_block());
        assert_eq!(b.kind, 1);
        assert!(b.active());
        assert_eq!(b.paint(), 3);
        assert!(!b.fullbright_block());
        assert!(!w.invisible_block(1, 1));
        assert!(w.invisible_block(2, 2));
        // Swapping back restores the original.
        error_world_swap_tiles(&mut w, 1, 1, 2, 2);
        assert_eq!(w.tile(1, 1).unwrap().kind, 1);
        assert_eq!(w.tile(2, 2).unwrap().kind, 40);
    }
}
