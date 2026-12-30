//! The secret-seed tail helpers the Skyblock generator calls
//! (`WorldGen.cs:22993-23018`) — `DoPooEverywhere` (`:2962-2989`),
//! `DoErrorWorldShuffleBlocks` (`:1082-1269` + `DoErrorWorldGetRandomBlock`
//! `:1072-1080` + `ErrorWorldSwapTiles` `:1271-1286` +
//! `Variations.errorWorldAdjustment` `:317-324`), and
//! `DoAdditionalChangesAroundSpawnIfNeeded` (`:25210-25225` +
//! `PlaceTorchesAroundSpawn` `:25263-25361` + `RemoveSpecificTilesUnderSpawn`
//! `:25227-25261`).
//!
//! W4-f24 lane A3. These are shared helpers (the C# also calls them from the
//! Beaches/Life Crystals passes, `:14964`/`:16867` — those call sites belong
//! to the sibling lanes); this slice ports the bodies for the skyblock
//! generator's tail. Every draw rides the caller's pass stream
//! (`WorldGen.genRand`); the torch placement rides the port's `place_torch`
//! seam and the under-spawn removal the `kill_tile(no_item)` seam (the C#
//! `KillTile(fail:false, effectOnly:false, noItem:true)`).

use super::tile_runner::{tile_runner, TileRunnerOpts};
use crate::seeds::{active_secret_seed_count, MicroSeedFlags, SeedFlags};
use crate::tile::{FLAG_ACTIVE, FLAG_FULLBRIGHT};
use crate::tiledata::{SET_CLOUDS, SET_REMOVE_WHEN_UNDER_SPAWN, TILE_SOLID, TILE_SOLID_TOP};
use crate::world::World;

/// `WorldGen.InWorld(int, int, int fluff)` (`WorldGen.cs:9640-9647`).
fn in_world(world: &World, x: i32, y: i32, fluff: i32) -> bool {
    x >= fluff && x < world.width - fluff && y >= fluff && y < world.height - fluff
}

/// `WorldGen.SolidTile(int, int)` (`WorldGen.cs:70872-70893`) — null reads
/// as solid; active + tileSolid + !tileSolidTop + !halfBrick + slope 0 +
/// !inActive.
fn solid_tile(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return true;
    };
    t.active()
        // `A06-0015`: live `Main.tileSolid` (484/659/481-483 false in the
        // Finish* tail window).
        && world.tile_solid_live(t.kind)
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

/// `WorldGen.IsTileNearby` (`WorldGen.cs:8810-8832`) - the 235 stride-3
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
/// (`WorldGen.cs:317-324`) — `< 1` active seeds returns 4, else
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

/// `Main.tileFrameImportant[kind]`: the boot table
/// (`tileobject::FRAME_IMPORTANT`), OR'd with the partial per-world mirror
/// (`world.frame_important`, which also carries test-local entries).
fn frame_important(world: &World, kind: u16) -> bool {
    crate::tileobject::frame_important(kind)
        || world.frame_important.get(kind as usize).copied().unwrap_or(false)
}

/// `SecretSeed.DoErrorWorldGetRandomBlock` (`WorldGen.cs:1072-1080`) — the
/// `Next(TileID.Count)` re-roll until a plain solid block (not solidTop, not
/// frameImportant, not dungeon, not 58/226/404).
pub(crate) fn do_error_world_get_random_block(
    world: &World,
    rng: &mut super::Rng,
) -> u16 {
    let mut num = rng.range(0, crate::tiledata::TILE_COUNT as i32);
    // `:1075` — `Main.tileSolid[num]` is the LIVE table: Reset cleared 659
    // and the settle/smooth windows cleared 484/481-483/190/192/162/...
    // (`A06-0015`), so the live-false kinds are re-rolled here too.
    while !world.tile_solid_live(num as u16)
        || TILE_SOLID_TOP.has(num as u16)
        || frame_important(world, num as u16)
        || super::dungeon_features::is_dungeon_tile(num as u16)
        || num == 58
        || num == 226
        || num == 404
    {
        num = rng.range(0, crate::tiledata::TILE_COUNT as i32);
    }
    num as u16
}

/// `SecretSeed.ErrorWorldSwapTiles(Tile, Tile)` (`WorldGen.cs:1271-1286`) —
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
/// frameImportant` (the re-roll condition, `WorldGen.cs:1098`), plus the
/// per-loop extra terms the callers add. `Main.tileSolid` is the LIVE table
/// `A06-0015` (`tile_solid_live`: 659 cleared by Reset `:11511`, 481-483 /
/// 190-192 / 484 / 162 cleared by the SmoothWorld/Gems tails `:16709`/
/// `:16303`); the shuffle runs at the LifeCrystals head (`:16865-16867`).
fn shuffle_rejects(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return true;
    };
    !world.tile_solid_live(t.kind) || TILE_SOLID_TOP.has(t.kind) || frame_important(world, t.kind)
}

/// `SecretSeed.DoErrorWorldShuffleBlocks` (`WorldGen.cs:1082-1269`) - the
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
    // `:1094-1108`: the random-block replacement loop.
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
    // `:1109-1138`: the pair swaps (the anyShimmer + neighbour-frame gates).
    num3 = max_x / 2 / adj;
    for _ in 0..num3 {
        let mut x1 = rng.range(num, max_x - num);
        let mut y1 = rng.range(num + num2, max_y - num);
        while any_shimmer(world, x1, y1)
            || shuffle_rejects(world, x1, y1)
            || frame_important(world, world.tile(x1, y1 - 1).map(|t| t.kind).unwrap_or(0))
            || frame_important(world, world.tile(x1, y1 + 1).map(|t| t.kind).unwrap_or(0))
        {
            x1 = rng.range(num, max_x - num);
            y1 = rng.range(num + num2, max_y - num);
        }
        let mut x2 = rng.range(num, max_x - num);
        let mut y2 = rng.range(num + num2, max_y - num);
        while any_shimmer(world, x2, y2)
            || shuffle_rejects(world, x2, y2)
            || frame_important(world, world.tile(x2, y2 - 1).map(|t| t.kind).unwrap_or(0))
            || frame_important(world, world.tile(x2, y2 + 1).map(|t| t.kind).unwrap_or(0))
        {
            x2 = rng.range(num, max_x - num);
            y2 = rng.range(num + num2, max_y - num);
        }
        // `:1126-1136`: the spawn-band veto (remix: the underworld centre;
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
    // `:1139-1216`: the rect swaps.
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
                    || frame_important(world, world.tile(l, m - 1).map(|t| t.kind).unwrap_or(0))
                    || frame_important(world, world.tile(l, m + 1).map(|t| t.kind).unwrap_or(0))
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
                    || frame_important(world, world.tile(n, o - 1).map(|t| t.kind).unwrap_or(0))
                    || frame_important(world, world.tile(n, o + 1).map(|t| t.kind).unwrap_or(0))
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
        // `:1198-1208`: the ±50 spawn-band veto.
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
    // `:1217-1268`: the line extensions.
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
        // `:1227-1246`: the axis direction (two Next(2) rolls).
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
            // `:1260-1266`: the source loses slope/halfBrick; the target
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

/// `SecretSeed.DoPooEverywhere` (`WorldGen.cs:2962-2989`) - the poo-666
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

/// `WorldGen.RemoveSpecificTilesUnderSpawn` (`WorldGen.cs:25227-25261`) —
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

/// `WorldGen.PlaceTorchesAroundSpawn` (`WorldGen.cs:25263-25361`) - the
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
            // `:25358`: the occupied-cell retry does not consume the attempt.
            i -= 1;
        }
        i += 1;
    }
}

/// `WorldGen.DoAdditionalChangesAroundSpawnIfNeeded`
/// (`WorldGen.cs:25210-25225`) — the torch scatter + the noTraps under-spawn
/// removal. The default spawn coords read `Main.spawnTileX/Y` (the port's
/// `world.spawn_x/y`).
pub(crate) fn do_additional_changes_around_spawn_if_needed(
    world: &mut World,
    rng: &mut super::Rng,
    flags: SeedFlags,
) {
    let spawn_x = world.spawn_x;
    let spawn_y = world.spawn_y;
    do_additional_changes_around_spawn_at(world, rng, flags, spawn_x, spawn_y);
}

/// `DoAdditionalChangesAroundSpawnIfNeeded(spawnX, spawnY)`
/// (`WorldGen.cs:25210-25225`) with explicit coordinates — the variant
/// `ExtraSpawnPointManager.PrepareExtraSpawns` calls for each team point
/// (`ExtraSpawnPointManager.cs:425`, A06-0059).
pub(crate) fn do_additional_changes_around_spawn_at(
    world: &mut World,
    rng: &mut super::Rng,
    flags: SeedFlags,
    spawn_x: i32,
    spawn_y: i32,
) {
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

/// `Main.tileSolid[type]` (`TileSet` lookup with the `type < Count` guard) —
/// live table (`A06-0015`: 484/659/481-483 false in the Finish* tail window).
fn kind_solid(world: &World, kind: u16) -> bool {
    (kind as usize) < crate::tiledata::TILE_COUNT && world.tile_solid_live(kind)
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
            if t.inactive()
                || !t.active()
                || !world.tile_solid_live(t.kind)
                || TILE_SOLID_TOP.has(t.kind)
            {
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
                if t.left_slope() && (px + width as f32) < rx + 16.0 {
                    num7 += 1;
                }
                if t.bottom_slope() && py > ry {
                    num7 += 1;
                }
                if t.top_slope() && (py + height as f32) < ry + rh {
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
/// per-tile gate (active, not actuated; leaf 192 is solid at runtime). A5
/// C1139: the solid term reads the live `Main.tileSolid` (`Collision.cs:2330`).
fn tc_solid(world: &World, t: &Tile) -> bool {
    if !t.active() || t.inactive() {
        return false;
    }
    if (t.kind as usize) >= crate::tiledata::TILE_COUNT {
        return false;
    }
    world.tile_solid_live(t.kind) || (TILE_SOLID_TOP.has(t.kind) && t.frame_y == 0)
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
            if !tc_solid(world, t) {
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
                // A06-0058 / `Collision.cs:2388-2391`: with `fallThrough=false`
                // the `tileSolidTop & fallThrough` clause is always ORed away,
                // so the down branch blocks on solid-top tiles too.
                if num6 > ry {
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
    let rect_right = (start_x + range_x + 1).max(start_x);
    let rect_bottom = (start_y + range_y + 1).max(start_y);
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
            if tile2.active() && !tile2.inactive() && kind_solid(world, tile2.kind) {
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
                && kind_solid(world, tile_safely3.kind)
                && !TILE_SOLID_TOP.has(tile_safely3.kind);
            let flag3 = tile_safely4.active()
                && !tile_safely4.inactive()
                && kind_solid(world, tile_safely4.kind)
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

/// A06-0049: `GenVars.CurrentDungeonGenVars` at this tail is dungeon 0
/// (`CurrentDungeon` resets to 0 after the Dungeon pass), so
/// `DungeonUtils.IsConsideredDungeonTile/Wall` (`WorldGen.cs:24065-24109`)
/// read dungeon 0's augmented sets on a dual-dungeon world
/// (`DungeonCrawler.cs:111-183`). `None` on a classic world (base statics).
fn current_dungeon_tile_sets(
    world: &World,
    gv: &super::pipeline::GenVars,
) -> Option<super::dungeon_room_content::DungeonTileSets> {
    let setup = gv.dual_dungeons.as_ref()?;
    let first = setup.setups.first()?;
    let style0 = super::dungeon_room_content::current_dungeon_style(
        first.color.brick_tile(),
        first.color.cracked_tile(),
        first.brick_wall,
        first.color.window_glass_wall(),
        first.color.window_closed_glass_wall(),
        first.color.window_edge_wall(),
    );
    let evil = if world.crimson {
        super::dungeon_room_content::CRIMSON
    } else {
        super::dungeon_room_content::CORRUPTION
    };
    let styles = [
        super::dungeon_room_content::CAVERN,
        evil,
        super::dungeon_room_content::JUNGLE,
        style0,
    ];
    Some(super::dungeon_room_content::DungeonTileSets::build(
        &styles, true,
    ))
}

fn considered_dungeon_hit(
    t: &crate::tile::Tile,
    sets: Option<&super::dungeon_room_content::DungeonTileSets>,
) -> bool {
    match sets {
        Some(s) => {
            let arr = std::slice::from_ref(s);
            (t.active()
                && super::dungeon_room_content::is_considered_dungeon_tile(
                    arr,
                    0,
                    t.kind,
                    false,
                ))
                || super::dungeon_room_content::is_considered_dungeon_wall(arr, 0, t.wall, false)
        }
        None => {
            (t.active() && super::dungeon_features::is_dungeon_tile(t.kind))
                || super::dungeon_features::is_dungeon_wall(t.wall)
        }
    }
}

/// `WorldGen.GetRightMostDungeonTile` (`WorldGen.cs:24065-24086`): the right-
/// most dungeon tile/wall inside dungeon 0's `outerPotentialDungeonBounds`;
/// 300 when there is no dungeon-0 genvars entry.
fn right_most_dungeon_tile(world: &World, gv: &super::pipeline::GenVars) -> i32 {
    let ctx = super::settle_liquids::dungeon_context(world, gv);
    let Some(&(left, top, right, bottom)) = ctx.outer_bounds.first() else {
        return 300;
    };
    let sets = current_dungeon_tile_sets(world, gv);
    let mut result = left;
    for i in left..right {
        for j in top..bottom {
            if let Some(t) = world.tile(i, j) {
                if considered_dungeon_hit(t, sets.as_ref()) {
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
    let sets = current_dungeon_tile_sets(world, gv);
    let mut num = right;
    let mut num2 = right;
    while num2 > left {
        for i in top..bottom {
            if let Some(t) = world.tile(num2, i) {
                if considered_dungeon_hit(t, sets.as_ref()) {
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

// --- ExtraSpawnPointManager.GenerateExtraSpawns (teamBasedSpawns) -----------
//
// `SecretSeed.FinalizeSecretSeeds`'s `teamBasedSpawns` arm (`WorldGen.cs:662-674`)
// → `ExtraSpawnPointManager.GenerateExtraSpawns` (`ExtraSpawnPointManager.cs:91-113`)
// with its Setup / TryFindSpawnRandomly / TryFindSpawnAt / GetFallbackSpawn /
// IterateDownToFloor helpers (`:40-82`, `:115-415`). Draws on the FinalCleanup
// `genRand` stream (`WorldGen.genRand`) and writes the six
// `World.extra_spawn_points` (`PlayerTeamID.Count = 6`).

/// `PlayerTeamID.Count` (`PlayerTeamID.cs:21`) — teams 0..=5.
const PLAYER_TEAM_COUNT: i32 = 6;

/// `ExtraSpawnSettings` (`ExtraSpawnSettings.cs`) — the per-world inputs the
/// `teamBasedSpawns` arm builds (`WorldGen.cs:664-672`).
struct ExtraSpawnSettings {
    surface: bool,
    remix: bool,
    round_landmass: bool,
    skyblock: bool,
    extra_liquid: bool,
}

/// `LandmassData.Top` (`LandmassData.cs:17-27`): `Position - (0, RadiusOrHalfSize)`.
fn landmass_top(lm: &super::skyblock::LandmassData) -> (f32, f32) {
    (lm.position.0, lm.position.1 - lm.radius_or_half_size as f32)
}

/// `Utils.Remap(float, float, float, float, float, clamped: true)` (`Utils.cs:345-348`)
/// — the clamped float remap the world-percentile helper calls.
fn remap_clamped_f32(value: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    let t = if value < from_min {
        0.0
    } else if value > from_max {
        1.0
    } else {
        (value - from_min) / (from_max - from_min)
    };
    to_min + (to_max - to_min) * t
}

/// `WorldGen.GetTilesToAvoidForSpawn_TeamBasedSpawns` (`WorldGen.cs:8198-8264`).
fn tiles_to_avoid_team_based(flags: SeedFlags, micro: MicroSeedFlags) -> Vec<i32> {
    let mut array: Vec<i32> = vec![
        70, 23, 199, 661, 662, 41, 43, 44, 226, 57, 633, 397, 396, 25, 163, 112, 398, 400, 203,
        200, 234, 399, 401, 117, 164, 116, 402, 403, 379, 135, 37, 189, 196, 460, 717, 718, 719,
    ];
    let no_traps = flags.contains(SeedFlags::NO_TRAPS);
    let extra_liquid = micro.contains(MicroSeedFlags::EXTRA_LIQUID);
    let skyblock = flags.contains(SeedFlags::SKYBLOCK);
    let remix = flags.contains(SeedFlags::REMIX);
    let error = micro.contains(MicroSeedFlags::ERROR_WORLD);
    let frozen = micro.contains(MicroSeedFlags::WORLD_IS_FROZEN);
    let infected = micro.contains(MicroSeedFlags::WORLD_IS_INFECTED);
    let not_the_bees = flags.contains(SeedFlags::NOT_THE_BEES);
    for v in array.iter_mut() {
        let a = *v;
        if no_traps && a == 135 {
            *v = -1;
        }
        if extra_liquid && a == 379 {
            *v = -1;
        }
        if skyblock {
            if matches!(a, 189 | 196 | 460 | 717 | 718 | 719) {
                *v = -1;
            }
            if remix
                && matches!(
                    a,
                    23 | 661 | 25 | 163 | 112 | 398 | 400 | 474 | 199 | 662 | 203 | 200 | 234 | 399
                        | 401 | 195 | 57 | 633
                )
            {
                *v = -1;
            }
        }
        if remix && a == 70 {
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
    array
}

/// `ExtraSpawnPointManager.GenerateExtraSpawns_IterateDownToFloor`
/// (`ExtraSpawnPointManager.cs:391-415`): the first solid floor cell from
/// `spawnY` down to `maxY` (`extraLiquid` lets liquid cells count; remix skips
/// 195/474).
fn extra_spawn_iterate_down_to_floor(
    world: &World,
    settings: &ExtraSpawnSettings,
    spawn_x: i32,
    spawn_y: i32,
    max_y: i32,
) -> i32 {
    let max_tiles_y = world.height;
    let mut spawn_y = spawn_y;
    if spawn_y > max_tiles_y - 5 {
        spawn_y = max_tiles_y - 5;
    } else if spawn_y < 5 {
        spawn_y = 5;
    }
    if max_y <= spawn_y {
        return spawn_y;
    }
    let extra_liquid = settings.extra_liquid;
    let mut i = spawn_y;
    while i < max_y && i < max_tiles_y {
        if let Some(t) = world.tile(spawn_x, i) {
            if t.active()
                && (extra_liquid || t.liquid <= 0)
                && kind_solid(world, t.kind)
                && (!settings.remix || (t.kind != 195 && t.kind != 474))
            {
                return i;
            }
        }
        i += 1;
    }
    spawn_y
}

/// `ExtraSpawnPointManager.GenerateExtraSpawns_WorldPercentileAvoidWorldSpawnIfNeeded`
/// (`ExtraSpawnPointManager.cs:377-389`).
fn extra_spawn_world_percentile(current_percentile: f32, settings: &ExtraSpawnSettings) -> f32 {
    if settings.surface || settings.remix {
        let num = 0.1f32;
        if current_percentile < 0.5 {
            remap_clamped_f32(current_percentile, 0.0, 0.5, 0.0, 0.5 - num)
        } else {
            remap_clamped_f32(current_percentile, 0.5, 1.0, 0.5 + num, 1.0)
        }
    } else {
        current_percentile
    }
}

/// `ExtraSpawnPointManager.GenerateExtraSpawns_GetFallbackSpawn`
/// (`ExtraSpawnPointManager.cs:319-375`).
#[allow(clippy::too_many_arguments)]
fn extra_spawn_fallback(
    world: &World,
    settings: &ExtraSpawnSettings,
    landmasses: &[super::skyblock::LandmassData],
    iteration: i32,
    iteration_max: i32,
    remix_surface_low: i32,
    remix_mushroom_high: i32,
) -> (i32, i32) {
    if settings.skyblock {
        for lm in landmasses.iter() {
            if lm.extra_data == iteration {
                let t = landmass_top(lm);
                return (t.0 as i32, t.1 as i32);
            }
        }
    }
    let num = extra_spawn_world_percentile(iteration as f32 / iteration_max as f32, settings);
    let num2 = (world.width as f32 * num) as i32;
    let underworld_layer = world.height - 200;
    let mut num4 = 50;
    let mut max_y = world.world_surface as i32;
    if !settings.surface {
        num4 = (world.height as f32 * 0.5) as i32;
        max_y = underworld_layer - 50;
    }
    if settings.round_landmass {
        if settings.surface {
            num4 = 50;
            max_y = world.world_surface as i32;
        } else {
            num4 = world.world_surface as i32 + 100;
            max_y = underworld_layer - 50;
        }
    }
    if settings.remix {
        num4 = (remix_surface_low as f32
            + (remix_mushroom_high as f32 - remix_surface_low as f32) * 0.5) as i32;
        max_y = remix_mushroom_high - 50;
    }
    let mut num3 = num4;
    let mut tile = tile_or_default(world, num2, num3);
    let mut flag = !tile.active()
        || (!super::dungeon_features::is_dungeon_tile(tile.kind) && tile.kind != 226);
    while !flag {
        num3 -= 1;
        tile = tile_or_default(world, num2, num3);
        flag = !tile.active()
            || (!super::dungeon_features::is_dungeon_tile(tile.kind) && tile.kind != 226);
        if num3 <= 50 {
            break;
        }
    }
    num3 = extra_spawn_iterate_down_to_floor(world, settings, num2, num3, max_y);
    (num2, num3)
}

/// `ExtraSpawnPointManager.GenerateExtraSpawns_TryFindSpawnAt`
/// (`ExtraSpawnPointManager.cs:203-317`): the 250-attempt
/// `CheckForGoodTeleportationSpot` probe with the team-spawn
/// `specializedConditions` (`:230-292`). On success rewrites `spawn_x`/
/// `spawn_y` to `(int)(vector.XY / 16f)`.
#[allow(clippy::too_many_arguments)]
fn extra_spawn_try_find_at(
    world: &World,
    rng: &mut super::Rng,
    spawn_points: &[(i32, i32)],
    spawn_x: &mut i32,
    spawn_y: &mut i32,
    max_y: i32,
    settings: &ExtraSpawnSettings,
    flags: SeedFlags,
    micro: MicroSeedFlags,
    remix_surface_low: i32,
    remix_mushroom_high: i32,
    good_world: bool,
    dont_starve: bool,
) -> bool {
    let mut sy = extra_spawn_iterate_down_to_floor(world, settings, *spawn_x, *spawn_y, max_y);
    if settings.remix && settings.skyblock {
        sy -= 2;
        *spawn_x -= 10;
        *spawn_x += rng.range(0, 21);
        *spawn_y = sy;
        return true;
    }
    let mut num = 50;
    if settings.skyblock {
        num = 15;
    }
    if settings.extra_liquid {
        num = 30;
    }
    let start_x = (*spawn_x - num).max(0);
    let range_x = num;
    let start_y = (sy - num).max(0);
    let range_y = num;
    let tiles = tiles_to_avoid_team_based(flags, micro);
    let world_size = if world.width <= 4200 {
        0
    } else if world.width <= 6400 {
        1
    } else {
        2
    };
    let world_surface = world.world_surface;
    let underworld_layer = world.height - 200;
    let skyblock = settings.skyblock;
    let remix = settings.remix;
    let extra_liquid = settings.extra_liquid;
    let round = settings.round_landmass;
    let avoid_kind = |kind: u16| -> bool {
        matches!(kind, 135 | 48 | 232 | 750) || crate::tiledata::SET_BOULDERS.has(kind)
    };
    let lava_in = |t: &Tile| -> bool {
        t.liquid > 0 && t.liquid_kind() == crate::tile::LiquidKind::Lava
    };
    let specialized = |x: i32,
                       y: i32,
                       tile: &Tile,
                       left_tile: &Tile,
                       right_tile: &Tile|
     -> bool {
        if avoid_kind(tile.kind) {
            return false;
        }
        if left_tile.active() && avoid_kind(left_tile.kind) {
            return false;
        }
        if right_tile.active() && avoid_kind(right_tile.kind) {
            return false;
        }
        if super::dungeon_features::is_dungeon_tile(tile.kind) || tile.kind == 226 {
            return false;
        }
        if (tile.half_brick() || tile.top_slope())
            && ((left_tile.liquid > 0 && lava_in(left_tile))
                || (right_tile.liquid > 0 && lava_in(right_tile)))
        {
            return false;
        }
        let point = (x, y);
        let mut num2 = 250;
        if extra_liquid && tile.kind == 379 {
            return false;
        }
        if skyblock && tile.kind != 0 {
            return false;
        }
        if remix {
            if world_size == 0 {
                num2 = 150;
            }
            if !skyblock && (y < remix_surface_low || y > remix_mushroom_high) {
                return false;
            }
            if skyblock && y < underworld_layer {
                return false;
            }
        }
        if round && world_size == 0 {
            num2 = 150;
        }
        for sp in spawn_points.iter() {
            let num3 = (sp.0 - point.0).abs();
            let num4 = (sp.1 - point.1).abs();
            if num3 < num2 && num4 < num2 {
                return false;
            }
        }
        true
    };
    let tp = TeleportAttemptSettings {
        avoid_lava: true,
        avoid_any_liquid: true,
        avoid_hurt_tiles: true,
        avoid_walls: true,
        mostly_solid_floor: true,
        strict_range: true,
        max_fall: 100,
        attempts: 250,
        tiles_to_avoid: &tiles,
        tiles_to_avoid_range: 50,
        specialized: Some(&specialized as &dyn Fn(i32, i32, &Tile, &Tile, &Tile) -> bool),
        good_world,
        dont_starve,
        dual_dungeons: micro.contains(MicroSeedFlags::DUAL_DUNGEONS),
    };
    let (can_spawn, vx, vy) =
        check_for_good_teleportation_spot(world, rng, start_x, range_x, start_y, range_y, &tp);
    if can_spawn {
        *spawn_x = (vx / 16.0) as i32;
        *spawn_y = (vy / 16.0) as i32;
        return true;
    }
    false
}

/// `ExtraSpawnPointManager.GenerateExtraSpawns_TryFindSpawnRandomly`
/// (`ExtraSpawnPointManager.cs:115-201`): 500 attempts, alternating the left
/// (`[60, maxX/2)`) and right (`[maxX/2, maxX-60)`) half of the `num4` draw
/// (`flag = !flag` after each attempt), the skyblock/round-landmass/
/// extra-liquid landmass draw, then `TryFindSpawnAt`; on success pushes the
/// point and removes the picked landmass from the list, else pushes the fallback.
#[allow(clippy::too_many_arguments)]
fn extra_spawn_try_find_randomly(
    world: &World,
    rng: &mut super::Rng,
    spawn_points: &mut Vec<(i32, i32)>,
    fallback: (i32, i32),
    settings: &ExtraSpawnSettings,
    landmasses: &mut Vec<super::skyblock::LandmassData>,
    flags: SeedFlags,
    micro: MicroSeedFlags,
    remix_surface_low: i32,
    remix_mushroom_high: i32,
    good_world: bool,
    dont_starve: bool,
) -> bool {
    let default_lm = super::skyblock::LandmassData {
        data_type: super::skyblock::LandmassDataType::RoundLandmass,
        position: (0.0, 0.0),
        radius_or_half_size: 0,
        style: 0,
        extra_data: 0,
    };
    let mut flag = true;
    let mut item: Option<super::skyblock::LandmassData> = None;
    let max_x = world.width;
    let max_y = world.height;
    let underworld_layer = max_y - 200;
    let world_surface = world.world_surface;
    for _ in 0..500 {
        let mut num5 = 70.max(world_surface as i32);
        let half = (max_x / 2).max(60);
        let mut num4 = if !flag {
            rng.range(half, (max_x - 60).max(half))
        } else {
            rng.range(60, half)
        };
        let mut spawn_y = 60;
        if !settings.surface {
            num5 = underworld_layer - 50;
            let lo = world_surface as i32 + 200;
            if num5 > lo {
                spawn_y = rng.range(lo, num5);
            }
        }
        if settings.remix {
            num5 = remix_mushroom_high;
            spawn_y = remix_surface_low + 50;
        }
        if settings.skyblock {
            let mut lm = default_lm;
            let mut num6 = 500;
            while num6 > 0 {
                num6 -= 1;
                if landmasses.is_empty() {
                    break;
                }
                let idx = rng.range(0, landmasses.len() as i32) as usize;
                lm = landmasses[idx];
                if (!settings.surface || !((lm.position.1 as f64) > world_surface))
                    && (!settings.remix
                        || (lm.data_type == super::skyblock::LandmassDataType::SkyblockIsland
                            && lm.style == 13))
                {
                    break;
                }
            }
            let top = landmass_top(&lm);
            num4 = top.0.clamp(60.0, (max_x - 60).max(60) as f32) as i32;
            spawn_y = top.1.clamp(60.0, (max_y - 60).max(60) as f32) as i32;
            num5 = (spawn_y + lm.radius_or_half_size).clamp(60, (max_y - 60).max(60));
            item = Some(lm);
        } else if settings.round_landmass || settings.extra_liquid {
            let mut lm = default_lm;
            let mut vector = (0.0f32, 0.0f32);
            let mut num7 = 500;
            while num7 > 0 {
                num7 -= 1;
                if landmasses.is_empty() {
                    break;
                }
                let idx = rng.range(0, landmasses.len() as i32) as usize;
                lm = landmasses[idx];
                vector = lm.position;
                if settings.round_landmass {
                    vector = landmass_top(&lm);
                }
                let cond_surface =
                    !settings.surface || !((vector.1 as f64) > world_surface);
                let cond_remix = !settings.remix
                    || (!(vector.1 < remix_surface_low as f32)
                        && !(vector.1 > remix_mushroom_high as f32));
                let cond_round =
                    !settings.round_landmass || num7 <= 250 || lm.radius_or_half_size >= 40;
                let cond_liquid =
                    !settings.extra_liquid || num7 <= 250 || lm.radius_or_half_size >= 10;
                if cond_surface && cond_remix && cond_round && cond_liquid {
                    break;
                }
            }
            num4 = vector.0.clamp(60.0, (max_x - 60).max(60) as f32) as i32;
            spawn_y = vector.1.clamp(60.0, (max_y - 60).max(60) as f32) as i32;
            num5 = (max_y - 60).max(60);
            item = Some(lm);
        }
        flag = !flag;
        let mut sx = num4;
        let mut sy = spawn_y;
        if extra_spawn_try_find_at(
            world,
            rng,
            spawn_points,
            &mut sx,
            &mut sy,
            num5,
            settings,
            flags,
            micro,
            remix_surface_low,
            remix_mushroom_high,
            good_world,
            dont_starve,
        ) {
            spawn_points.push((sx, sy));
            if let Some(it) = item {
                let is_default = it.data_type
                    == super::skyblock::LandmassDataType::RoundLandmass
                    && it.position == (0.0, 0.0)
                    && it.radius_or_half_size == 0
                    && it.style == 0
                    && it.extra_data == 0;
                if !is_default {
                    if let Some(pos) = landmasses.iter().position(|x| {
                        x.data_type == it.data_type
                            && x.position == it.position
                            && x.radius_or_half_size == it.radius_or_half_size
                            && x.style == it.style
                            && x.extra_data == it.extra_data
                    }) {
                        landmasses.remove(pos);
                    }
                }
            }
            return true;
        }
    }
    spawn_points.push(fallback);
    false
}

/// `SecretSeed.FinalizeSecretSeeds`'s `teamBasedSpawns` arm (`WorldGen.cs:662-674`)
/// → `ExtraSpawnPointManager.GenerateExtraSpawns` (`ExtraSpawnPointManager.cs:91-113`):
/// the `GenerateExtraSpawns_Setup` landmass filter (`:40-82`), one
/// `TryFindSpawnRandomly` per team `1..5`, then the `genRand.Next(list.Count)`
/// pick-and-remove assignment into `World.extra_spawn_points` (`:100-112`).
/// `surface` is the C# setting `!GenVars.worldSpawnHasBeenRandomized &&
/// Main.isThereAWorldSurface`.
pub(crate) fn generate_team_based_extra_spawns(
    world: &mut World,
    gv: &super::pipeline::GenVars,
    rng: &mut super::Rng,
    flags: SeedFlags,
    micro: MicroSeedFlags,
    surface: bool,
) {
    let settings = ExtraSpawnSettings {
        surface,
        remix: flags.contains(SeedFlags::REMIX),
        round_landmass: micro.contains(MicroSeedFlags::ROUND_LANDMASSES),
        skyblock: flags.contains(SeedFlags::SKYBLOCK),
        extra_liquid: micro.contains(MicroSeedFlags::EXTRA_LIQUID),
    };
    // `GenerateExtraSpawns_Setup` (`:40-82`).
    let mut landmasses: Vec<super::skyblock::LandmassData> = Vec::new();
    let spawn = (world.spawn_x as f32, world.spawn_y as f32);
    let far_from_spawn = |pos: (f32, f32)| -> bool {
        let dx = pos.0 - spawn.0;
        let dy = pos.1 - spawn.1;
        !((dx * dx + dy * dy).sqrt() < 300.0)
    };
    if settings.skyblock {
        for lm in gv.landmass_data.iter() {
            if lm.data_type == super::skyblock::LandmassDataType::SkyblockIsland
                && lm.style == 13
            {
                landmasses.push(*lm);
            }
        }
    } else if settings.round_landmass {
        for lm in gv.landmass_data.iter() {
            if lm.data_type == super::skyblock::LandmassDataType::RoundLandmass
                && far_from_spawn(lm.position)
            {
                landmasses.push(*lm);
            }
        }
    } else if settings.extra_liquid {
        for lm in gv.landmass_data.iter() {
            if lm.data_type == super::skyblock::LandmassDataType::ExtraLiquidBubbleSquare
                && far_from_spawn(lm.position)
            {
                landmasses.push(*lm);
            }
        }
    }
    let remix_surface_low = gv.layers().rock_low as i32;
    let remix_mushroom_high = world.height - 200;
    let good_world = flags.contains(SeedFlags::FOR_THE_WORTHY);
    let dont_starve = flags.contains(SeedFlags::DONT_STARVE);
    let mut points: Vec<(i32, i32)> = Vec::new();
    for i in 1..PLAYER_TEAM_COUNT {
        let fallback = extra_spawn_fallback(
            world,
            &settings,
            &landmasses,
            i,
            PLAYER_TEAM_COUNT,
            remix_surface_low,
            remix_mushroom_high,
        );
        extra_spawn_try_find_randomly(
            world,
            rng,
            &mut points,
            fallback,
            &settings,
            &mut landmasses,
            flags,
            micro,
            remix_surface_low,
            remix_mushroom_high,
            good_world,
            dont_starve,
        );
    }
    let mut extra: Vec<(i16, i16)> = vec![(0, 0); PLAYER_TEAM_COUNT as usize];
    extra[0] = (world.spawn_x as i16, world.spawn_y as i16);
    for j in 1..PLAYER_TEAM_COUNT {
        if points.is_empty() {
            break;
        }
        let idx = rng.range(0, points.len() as i32) as usize;
        let point = points[idx];
        extra[j as usize] = (point.0 as i16, point.1 as i16);
        points.remove(idx);
    }
    world.extra_spawn_points = extra;
}

/// `ExtraSpawnPointManager.PrepareExtraSpawns`
/// (`ExtraSpawnPointManager.cs:417-428`, called at `WorldGen.cs:22682` right
/// after the LiquidCheck merge sweep; A06-0059): every team point `1..`
/// inside `[worldSurface, UnderworldLayer)` gets
/// `DoAdditionalChangesAroundSpawnIfNeeded(point.X, point.Y)` on the
/// FinalCleanup `genRand` stream. `GenerateExtraSpawns_Setup` only refills
/// `_listOfLandmasses`, which no later step reads, so it is not repeated.
pub(crate) fn prepare_extra_spawns(
    world: &mut World,
    rng: &mut super::Rng,
    flags: SeedFlags,
) {
    let points = world.extra_spawn_points.clone();
    let underworld_layer = world.height - 200;
    let world_surface = world.world_surface;
    for &(px, py) in points.iter().skip(1) {
        let (x, y) = (px as i32, py as i32);
        if (y as f64) >= world_surface && y < underworld_layer {
            do_additional_changes_around_spawn_at(world, rng, flags, x, y);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `errorWorldAdjustment`: < 1 active seed returns 4; else the
    /// (count+3)/4 integer scale (`WorldGen.cs:317-324`).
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
    /// dungeon/58/226/404 kind (`WorldGen.cs:1072-1080`); a == b replay.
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
            assert!(!frame_important(&w, k));
            assert!(!super::super::dungeon_features::is_dungeon_tile(k));
            assert!(!matches!(k, 58 | 226 | 404));
        }
        let _ = &mut w;
    }

    /// `ErrorWorldSwapTiles` swaps type/active/paint/fullbright/invisible
    /// (`WorldGen.cs:1271-1286`).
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

    /// The shuffle gates read `Main.tileFrameImportant` (the full boot table),
    /// not just the partial `boot_statics` mirror: kind 387 is solid, not
    /// solidTop, frame-important in `tileobject::FRAME_IMPORTANT` and absent
    /// from the mirror (`WorldGen.cs:1098`).
    #[test]
    fn error_world_shuffle_reads_the_boot_frame_important_table() {
        let mut w = World::new("fi".into(), 64, 64);
        assert!(TILE_SOLID.has(387));
        assert!(!TILE_SOLID_TOP.has(387));
        assert!(!w.frame_important.get(387 as usize).copied().unwrap_or(false));
        assert!(frame_important(&w, 387));
        if let Some(t) = w.tile_mut(5, 5) {
            t.kind = 387;
        }
        assert!(shuffle_rejects(&w, 5, 5));
    }

    /// `WorldGen.GetTilesToAvoidForSpawn_TeamBasedSpawns` (`WorldGen.cs:8198-8264`):
    /// 135 is cleared under noTraps, 379 under extraLiquid.
    #[test]
    fn team_based_spawn_avoid_table_applies_the_seed_filters() {
        let plain = tiles_to_avoid_team_based(SeedFlags::none(), MicroSeedFlags::none());
        assert_eq!(plain.len(), 37);
        assert!(plain.contains(&135));
        assert!(plain.contains(&379));
        let no_traps =
            tiles_to_avoid_team_based(SeedFlags::from(SeedFlags::NO_TRAPS), MicroSeedFlags::none());
        assert!(!no_traps.contains(&135));
        assert!(no_traps.contains(&379));
        let liquid = tiles_to_avoid_team_based(
            SeedFlags::none(),
            MicroSeedFlags::from(MicroSeedFlags::EXTRA_LIQUID),
        );
        assert!(!liquid.contains(&379));
        assert!(liquid.contains(&135));
    }

    /// `Collision.SolidCollision` (`Collision.cs:2713-2746`): an active solid
    /// tile blocks the 20×42 box; an actuated one does not.
    #[test]
    fn teleport_solid_collision_sees_active_solid_tiles_only() {
        let mut w = World::new("tp".into(), 96, 96);
        let idx = w.index(20, 20);
        w.tiles[idx] = Tile::default();
        w.tiles[idx].kind = 1;
        w.tiles[idx].flags |= FLAG_ACTIVE;
        assert!(solid_collision(&w, 310.0, 290.0, 20, 42));
        assert!(!solid_collision(&w, 310.0, 100.0, 20, 42));
        w.tiles[idx].flags |= crate::tile::FLAG_INACTIVE;
        assert!(!solid_collision(&w, 310.0, 290.0, 20, 42));
    }

    /// `Utils.CheckForGoodTeleportationSpot_CheckNoInvalidTiles` (`Utils.cs:484-516`):
    /// an active listed tile inside the ±range square vetoes the spot.
    #[test]
    fn teleport_invalid_tile_probe_vetoes_listed_tiles() {
        let mut w = World::new("tp2".into(), 96, 96);
        let idx = w.index(50, 50);
        w.tiles[idx] = Tile::default();
        w.tiles[idx].kind = 60;
        w.tiles[idx].flags |= FLAG_ACTIVE;
        assert!(!teleport_check_no_invalid_tiles(&w, 50, 50, &[60], 1));
        assert!(teleport_check_no_invalid_tiles(&w, 53, 53, &[60], 1));
        w.tiles[idx].flags &= !FLAG_ACTIVE;
        assert!(teleport_check_no_invalid_tiles(&w, 50, 50, &[60], 1));
    }

    /// A5 C1139 (`Collision.cs:2330`): the teleport-spot probe's per-tile
    /// solid gate reads the live `Main.tileSolid` — at the FinalCleanup tail
    /// 481-483/484/659 are live-false while the boot `TILE_SOLID` keeps them
    /// solid.
    #[test]
    fn a5_c1139_tc_solid_reads_live_tile_solid() {
        let mut w = World::new("tc".into(), 96, 96);
        let idx = w.index(20, 20);
        for kind in [481u16, 484, 659] {
            w.tiles[idx] = Tile {
                kind,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
            assert!(TILE_SOLID.has(kind));
            assert!(tc_solid(&w, &w.tiles[idx]), "boot-solid {kind} blocks");
        }
        w.tile_solid_481 = false;
        w.tile_solid_484 = false;
        w.tile_solid_659 = false;
        for kind in [481u16, 484, 659] {
            w.tiles[idx].kind = kind;
            assert!(
                !tc_solid(&w, &w.tiles[idx]),
                "live-false {kind} must not block the teleport probe"
            );
        }
        // Plain stone stays solid regardless of the live slots.
        w.tiles[idx].kind = 1;
        assert!(tc_solid(&w, &w.tiles[idx]));
    }

    /// A06-0058 / `Collision.cs:2388-2391`: `TileCollision` with
    /// `fallThrough = false` blocks the down branch on an active solid-top
    /// tile (`frameY == 0`), while the left branch still ignores solid-top.
    #[test]
    fn a06_0058_teleport_tile_collision_down_blocks_solid_top() {
        let mut w = World::new("tp3".into(), 96, 96);
        let idx = w.index(20, 20);
        w.tiles[idx] = Tile::default();
        w.tiles[idx].kind = 19; // wood platform: TILE_SOLID_TOP, frameY == 0
        w.tiles[idx].flags |= FLAG_ACTIVE;
        assert!(TILE_SOLID_TOP.has(19));
        assert_eq!(w.tiles[idx].frame_y, 0);
        // Tile box is y 320..336. Feet at 316, falling by 5 → target feet 321:
        // the down branch hits and clamps the velocity to 320 - 316 = 4.
        assert_eq!(
            teleport_tile_collision(&w, [322.0, 274.0], [0.0, 5.0], 20.0, 42.0),
            [0.0, 4.0]
        );
        // Moving right into the platform's left face: solid-top exempts the
        // left branch (`Collision.cs:2406`), so the velocity is unchanged.
        assert_eq!(
            teleport_tile_collision(&w, [296.0, 300.0], [5.0, 0.0], 20.0, 42.0),
            [5.0, 0.0]
        );
    }

    /// A06-0059 / `ExtraSpawnPointManager.cs:417-428`, `WorldGen.cs:22682`:
    /// `prepare_extra_spawns` skips point 0 and points outside
    /// `[worldSurface, UnderworldLayer)`, and runs the torch scatter (same
    /// FinalCleanup draws and edits as `do_additional_changes_around_spawn_at`)
    /// at each in-band team point.
    #[test]
    fn a06_0059_prepare_extra_spawns_filters_band_and_runs_torch_scatter() {
        let build = || {
            let mut w = World::new("es".into(), 256, 300);
            // worldSurface = 75.0, UnderworldLayer = 100.
            assert_eq!(w.world_surface, 75.0);
            // Solid column inside the scatter box so the horizontal walk finds
            // a support and torches land at x = 127 / 129.
            for y in 50..100 {
                let idx = w.index(128, y);
                w.tiles[idx] = Tile::default();
                w.tiles[idx].kind = 1;
                w.tiles[idx].flags |= FLAG_ACTIVE;
            }
            // [0] skipped; (128,80) in band; (128,100) == UnderworldLayer and
            // (60,74) < worldSurface are both filtered out.
            w.extra_spawn_points = vec![(128, 75), (128, 80), (128, 100), (60, 74)];
            w
        };
        let mut a = build();
        let mut ra = super::super::Rng::from_seed(11);
        prepare_extra_spawns(&mut a, &mut ra, SeedFlags::none());
        let mut b = build();
        let mut rb = super::super::Rng::from_seed(11);
        do_additional_changes_around_spawn_at(&mut b, &mut rb, SeedFlags::none(), 128, 80);
        assert_eq!(ra, rb);
        assert!(a.tiles == b.tiles);
        assert!(a.tiles.iter().filter(|t| t.active() && t.kind == 4).count() > 0);
    }

    /// A5 C0665 — `DoErrorWorldShuffleBlocks`' re-roll gate and
    /// `DoErrorWorldGetRandomBlock` read the LIVE `Main.tileSolid`
    /// (`WorldGen.cs:1075,1098,1114,1121,1161,1183,1222`): at the LifeCrystals
    /// head 659 (Reset `:11511`) and 481-483/190/192/484 (SmoothWorld/Gems
    /// tails `:16709`/`:16707-16708`/`:16303`) are live-false while the boot
    /// `TILE_SOLID` keeps them solid.
    #[test]
    fn a5_c0665_error_world_shuffle_reads_live_tile_solid() {
        let mut w = World::new("ew".into(), 64, 64);
        assert!(TILE_SOLID.has(659) && TILE_SOLID.has(481) && TILE_SOLID.has(190));
        for (x, kind) in [(5, 659u16), (6, 481), (7, 190)] {
            w.tile_mut(x, 5).unwrap().kind = kind;
            assert!(!shuffle_rejects(&w, x, 5), "boot-solid admits {kind}");
        }
        w.tile_solid_659 = false;
        w.tile_solid_481 = false;
        w.tile_solid_190 = false;
        assert!(shuffle_rejects(&w, 5, 5), "live-false 659 re-rolls");
        assert!(shuffle_rejects(&w, 6, 5), "live-false 481 re-rolls");
        assert!(shuffle_rejects(&w, 7, 5), "live-false 190 re-rolls");
        w.tile_solid_659 = true;
        assert!(!shuffle_rejects(&w, 5, 5), "restored 659 is admitted");
        // The random-block sampler never returns a live-false kind.
        w.tile_solid_659 = false;
        let mut rng = super::super::Rng::from_seed(9);
        for _ in 0..200 {
            let k = do_error_world_get_random_block(&w, &mut rng);
            assert!(w.tile_solid_live(k), "live-false {k} was sampled");
            assert!(!matches!(k, 190 | 481..=483 | 659), "live-false {k} was sampled");
        }
    }
}
