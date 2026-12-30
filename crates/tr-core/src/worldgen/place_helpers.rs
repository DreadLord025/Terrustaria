//! The shared WorldGen placement wrappers (W4-g39, `docs/research/12j`).
//!
//! The C# `WorldGen.Place*` helper family the worldgen passes call. The
//! per-module narrow copies (`temple.rs`'s chair/workbench slices,
//! `mini_biomes.rs`'s 141/411 slices, `evil.rs`'s altar `place_3x2`) stay
//! where they are — these are the GENERAL verbatim wrappers the pending
//! d10x/g37 passes (furniture, statues, houses) will call. Every RNG-taking
//! helper draws from the caller's pass stream (`&mut Rng` = the C#
//! `WorldGen.genRand` at the call site); no stream is invented here.
//!
//! These wrappers are wired: the executed `desert`, `mini_biomes`,
//! `dungeon_room_content` and `micro_finish` passes call them, so edits here
//! can move the world-hash pins (the `world_hash.rs` note).

use super::noise::Rng;
use crate::tile::FLAG_ACTIVE;
use crate::tiledata::TILE_SOLID_TOP;
use crate::world::World;

/// `WorldGen.InWorld(int, int, int)` (`WorldGen.cs:9640-9647`): the fluff
/// margin gate (the same copy the sibling worldgen modules carry).
fn in_world(world: &World, x: i32, y: i32, fluff: i32) -> bool {
    x >= fluff && x < world.width - fluff && y >= fluff && y < world.height - fluff
}

/// `WorldGen.SolidTile2(Tile)` (`WorldGen.cs:70895-70912`): the TILE
/// overload — a null/out-of-world tile reads as solid; active + `tileSolid`
/// + no slope + no half brick + not actuated-inactive. No `tileSolidTop`
/// exclusion (that is `SolidTile`'s extra term) and NO platform exemption;
/// only `place_2x2`'s default floor arm (`WorldGen.cs:51903`) passes a Tile.
fn solid_tile2_tile(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return true;
    };
    t.active()
        && world.tile_solid_live(t.kind)
        && t.slope() == 0
        && !t.half_brick()
        && !t.inactive()
}

/// `WorldGen.SolidTile2(int, int)` (`WorldGen.cs:71253-71270`): the
/// COORDINATE overload every placement wrapper calls — the Tile terms plus
/// the platform exemption: a platform (`TileID.Sets.Platforms`) passes with
/// a half brick OR a top slope (slope 1/2, `Tile.cs`) instead of slope 0.
/// An in-bounds null tile reads solid, but an out-of-range read throws into
/// the C# `catch` and returns FALSE. The port's grid is dense (no in-bounds
/// null cells), so `world.tile` is `None` exactly out of bounds — the `None`
/// arm is `false`.
fn solid_tile2(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    t.active()
        && world.tile_solid_live(t.kind)
        && ((crate::tiledata::SET_PLATFORMS.has(t.kind)
            && (t.half_brick() || matches!(t.slope(), 1 | 2)))
            || t.slope() == 0)
        && !t.half_brick()
        && !t.inactive()
}

/// `Main.tileTable` (`Main.cs:7165-7228`, `:8044-8045`, `:8318-8322`,
/// `:8328`, `:8337-8338`, `:8593`, `:10268`, `:10272-10281`): the table-top
/// set the on-table placement arms test. A local copy — `tiledata/` is generated and carries
/// no `TILE_TABLE` row (the same idiom as `mini_biomes.rs`'s
/// `general_placement_tile`). The `:10278` loop adds 435..=439.
fn tile_table(kind: u16) -> bool {
    matches!(
        kind,
        14 | 18
            | 19
            | 87
            | 88
            | 101
            | 114
            | 275
            | 276
            | 277
            | 278
            | 279
            | 280
            | 281
            | 285
            | 286
            | 296
            | 297
            | 298
            | 299
            | 309
            | 310
            | 339
            | 358
            | 359
            | 361
            | 362
            | 363
            | 364
            | 376
            | 380
            | 391
            | 392
            | 393
            | 394
            | 405
            | 413
            | 414
            | 427
            | 435
            | 436
            | 437
            | 438
            | 439
            | 469
            | 532
            | 533
            | 538
            | 542
            | 544
            | 550
            | 551
            | 553
            | 554
            | 555
            | 556
            | 558
            | 559
            | 582
            | 599
            | 600
            | 601
            | 602
            | 603
            | 604
            | 605
            | 606
            | 607
            | 608
            | 609
            | 610
            | 611
            | 612
            | 619
            | 629
            | 632
            | 640
            | 643
            | 644
            | 645
            | 710
    )
}

/// `WorldGen.Place1x2` (`WorldGen.cs:47109-47136`): the two-tall object
/// standing on a solid floor — the body is `(x, y-1)`/`(x, y)`,
/// `frameY = 40 * style + row * 18`. The sapling (type 20) rolls
/// `genRand.Next(3) * 18` into `frameX` FIRST (`:47112-47115`), before any
/// gate — the draw fires even when the placement is refused. The C#
/// null-tile news (`:47116-47123`) are the fixed-grid stand-in: the port
/// bounds-guards the two body cells instead (the sibling `temple.rs`
/// `place_chair` adaptation). Gate: `SolidTile2(x, y+1)` and the top cell
/// inactive (`:47124`). No `tileFrameImportant` write — the C# wrapper has
/// none (the boot statics carry it).
pub(crate) fn place_1x2(world: &mut World, rng: &mut Rng, x: i32, y: i32, kind: u16, style: i32) {
    // `:47111-47115` — the sapling variant roll precedes every gate.
    let frame_x = if kind == 20 {
        (rng.range(0, 3) * 18) as i16
    } else {
        0
    };
    if !in_world(world, x, y - 1, 0) || !in_world(world, x, y, 0) {
        return;
    }
    // `:47124` — the floor solid and the top cell empty.
    if !solid_tile2(world, x, y + 1) || world.tile(x, y - 1).is_some_and(|t| t.active()) {
        return;
    }
    let num = (style * 40) as i16;
    // `:47127-47134` — the top row then the bottom row, C# write order.
    for (row, frame_y) in [(y - 1, num), (y, num + 18)] {
        let i = world.index(x, row);
        let t = &mut world.tiles[i];
        t.flags |= FLAG_ACTIVE;
        t.frame_y = frame_y;
        t.frame_x = frame_x;
        t.kind = kind;
    }
}

/// [`place_1x2`] on the caller's runtime `genRand` (`Main.rand` /
/// `UnifiedRandom`): the edit-path `WorldGen.PlaceTile` arms pass the active
/// runtime stream, not a worldgen pass RNG. The stream is moved into the
/// `PassRng` newtype for the call and moved back, so the draw is the same.
pub(crate) fn place_1x2_runtime(
    world: &mut World,
    rng: &mut crate::UnifiedRandom,
    x: i32,
    y: i32,
    kind: u16,
    style: i32,
) {
    let mut pr = super::noise::PassRng(std::mem::replace(
        rng,
        crate::UnifiedRandom::new(0),
    ));
    place_1x2(world, &mut pr, x, y, kind, style);
    *rng = pr.0;
}

/// [`place_on_table_1x1`] on the caller's runtime `genRand` — see
/// [`place_1x2_runtime`].
pub(crate) fn place_on_table_1x1_runtime(
    world: &mut World,
    rng: &mut crate::UnifiedRandom,
    x: i32,
    y: i32,
    kind: i32,
    style: i32,
) {
    let mut pr = super::noise::PassRng(std::mem::replace(
        rng,
        crate::UnifiedRandom::new(0),
    ));
    place_on_table_1x1(world, &mut pr, x, y, kind, style);
    *rng = pr.0;
}

/// [`place_1x1`] on the caller's runtime `genRand` — see [`place_1x2_runtime`].
pub(crate) fn place_1x1_runtime(
    world: &mut World,
    rng: &mut crate::UnifiedRandom,
    x: i32,
    y: i32,
    kind: i32,
    style: i32,
) {
    let mut pr = super::noise::PassRng(std::mem::replace(
        rng,
        crate::UnifiedRandom::new(0),
    ));
    place_1x1(world, &mut pr, x, y, kind, style);
    *rng = pr.0;
}

/// `WorldGen.Place2x1` (`WorldGen.cs:47831-47869`): the two-wide, one-tall
/// object at `(x, y)`/`(x+1, y)`, `frameX = 36 * style + col * 18`,
/// `frameY = 0`. Two floor arms (`:47849-47857`): the general kinds need
/// `SolidTile2` under BOTH columns; the on-table pair (29 candle / 103
/// water candle) instead needs both floor cells active and `tileTable`.
/// Both arms also need both body cells inactive. The C# null-tile news
/// (`:47833-47848`) are the fixed-grid stand-in (the body-cell bounds
/// guard; the floor reads fall through `world.tile`'s `Option`).
pub(crate) fn place_2x1(world: &mut World, x: i32, y: i32, kind: u16, style: i32) {
    if !in_world(world, x, y, 0) || !in_world(world, x + 1, y, 0) {
        return;
    }
    let body_empty = !world.tile(x, y).is_some_and(|t| t.active())
        && !world.tile(x + 1, y).is_some_and(|t| t.active());
    // `:47850` — the general solid-floor arm (29/103 excluded).
    let general_arm = kind != 29
        && kind != 103
        && solid_tile2(world, x, y + 1)
        && solid_tile2(world, x + 1, y + 1)
        && body_empty;
    // `:47854` — the on-table arm: both floors active AND tables.
    let table_arm = (kind == 29 || kind == 103)
        && world
            .tile(x, y + 1)
            .is_some_and(|t| t.active() && tile_table(t.kind))
        && world
            .tile(x + 1, y + 1)
            .is_some_and(|t| t.active() && tile_table(t.kind))
        && body_empty;
    if !(general_arm || table_arm) {
        return;
    }
    // `:47860-47867` — the left cell then the right cell, C# write order.
    for (col, frame_x) in [(x, (36 * style) as i16), (x + 1, (36 * style + 18) as i16)] {
        let i = world.index(col, y);
        let t = &mut world.tiles[i];
        t.flags |= FLAG_ACTIVE;
        t.frame_y = 0;
        t.frame_x = frame_x;
        t.kind = kind;
    }
}

/// `WorldGen.Place3x1` (`WorldGen.cs:52560-52602`): the three-wide,
/// one-tall object centred on `x` — body `(x-1..=x+1, y)`,
/// `frameX = 54 * style + col * 18`, `frameY = 0`. The 5-tile bounds gate
/// (`:52562`), then per column: the body cell inactive AND `SolidTile2`
/// under it (`:52567-52585`). The C# null-tile news are the fixed-grid
/// stand-in (the bounds gate covers every read).
pub(crate) fn place_3x1(world: &mut World, x: i32, y: i32, kind: u16, style: i32) {
    if x < 5 || x > world.width - 5 || y < 5 || y > world.height - 5 {
        return;
    }
    let mut flag = true;
    for i in (x - 1)..(x + 2) {
        if world.tile(i, y).is_some_and(|t| t.active()) {
            flag = false;
        }
        if !solid_tile2(world, i, y + 1) {
            flag = false;
        }
    }
    if flag {
        let num = (54 * style) as i16;
        // `:52589-52600` — left, middle, right, C# write order.
        for (col, frame_x) in [(x - 1, num), (x, num + 18), (x + 1, num + 36)] {
            let i = world.index(col, y);
            let t = &mut world.tiles[i];
            t.flags |= FLAG_ACTIVE;
            t.frame_y = 0;
            t.frame_x = frame_x;
            t.kind = kind;
        }
    }
}

/// `WorldGen.SolidTile(Tile)` (`WorldGen.cs:70717-70734`): the TILE
/// overload — null reads solid; `nactive()` (active AND not
/// actuated-inactive) + `tileSolid` + NOT `tileSolidTop` + no half brick
/// + no slope. `CanPlaceSink` passes a Tile, so the inactive veto applies.
fn solid_tile_t(world: &World, t: Option<&crate::tile::Tile>) -> bool {
    let Some(t) = t else {
        return true;
    };
    t.active()
        && !t.inactive()
        && world.tile_solid_live(t.kind)
        && !TILE_SOLID_TOP.has(t.kind)
        && !t.half_brick()
        && t.slope() == 0
}

/// `WorldGen.SolidTile(int, int)` (`WorldGen.cs:70872-70893`, `noDoors`
/// default false): the coordinate overload — the Tile terms PLUS the
/// `inActive()` veto. An out-of-world read throws into the C# `catch` and
/// returns FALSE; the port's `None` is exactly out of bounds, so it is
/// `false` (in-bounds null cells do not exist in the port's dense grid).
fn solid_tile(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    t.active()
        && world.tile_solid_live(t.kind)
        && !TILE_SOLID_TOP.has(t.kind)
        && !t.half_brick()
        && t.slope() == 0
        && !t.inactive()
}

/// `WorldGen.CanPlaceSink` (`WorldGen.cs:52421-52448`): the 5-tile bounds
/// gate, then the 2×2 body at `(x-1, y-1)` empty and both floor columns
/// `(x-1, y+1)`/`(x, y+1)` `nactive()` (active and not actuated-inactive)
/// and `SolidTile` (the Tile overload).
fn can_place_sink(world: &World, x: i32, y: i32) -> bool {
    if x < 5 || x > world.width - 5 || y < 5 || y > world.height - 5 {
        return false;
    }
    let mut result = true;
    let (x, y) = (x - 1, y - 1);
    for i in 0..2 {
        for j in 0..2 {
            if world.tile(x + i, y + j).is_some_and(|t| t.active()) {
                result = false;
            }
        }
        let floor = world.tile(x + i, y + 2);
        if !floor.is_some_and(|t| t.active() && !t.inactive()) || !solid_tile_t(world, floor) {
            result = false;
        }
    }
    result
}

/// `WorldGen.Place2x2` (`WorldGen.cs:51859-51952`): the general 2×2
/// object at `(x-1, y-1)`. The hanging pair (95/126) bumps `y` FIRST
/// (`:51861-51864`), then the 5-tile bounds gate. The sink (172) rides
/// `CanPlaceSink`; every other kind scans the 2×2 body empty (the
/// campfire 98 also refuses any liquid, `:51883`) and per column:
/// - 95/126: the CEILING `(i, y-2)` active + `tileSolid` + not
///   `tileSolidTop` (`:51890-51899`);
/// - 132 (the hanging bottle): no floor term in the scan (`:51909`);
/// - default: the floor `(i, y+1)` active AND (`SolidTile2` OR
///   `tileTable`) (`:51900-51908`).
///
/// The 132 wall arm (`:51914-51937`): both floors must be active +
/// (solid2 or table); if not, all four body walls must be >= 1 — the C#
/// `:51933` tests `(x-1, y)` TWICE (the `(x, y)` cell is never read);
/// kept verbatim. The frame stride is 38 for the sink, 36 otherwise
/// (`:51940`): `frameX = k * 18`, `frameY = style * num + l * 18`.
pub(crate) fn place_2x2(world: &mut World, x: i32, y: i32, kind: u16, style: i32) {
    let mut y = y;
    if kind == 95 || kind == 126 {
        y += 1;
    }
    if x < 5 || x > world.width - 5 || y < 5 || y > world.height - 5 {
        return;
    }
    if kind == 172 {
        if !can_place_sink(world, x, y) {
            return;
        }
    } else {
        for i in (x - 1)..(x + 1) {
            for j in (y - 1)..(y + 1) {
                let cell = world.tile(i, j);
                if cell.is_some_and(|t| t.active() || (kind == 98 && t.liquid > 0)) {
                    return;
                }
            }
            match kind {
                // `:51890-51899` — the ceiling arm.
                95 | 126 => {
                    let ceil = world.tile(i, y - 2);
                    if !ceil.is_some_and(|t| {
                        t.active()
                            && !t.inactive()
                            && world.tile_solid_live(t.kind)
                            && !TILE_SOLID_TOP.has(t.kind)
                    }) {
                        return;
                    }
                }
                // `:51909-51910` — the hanging bottle: no floor term.
                132 => {}
                // `:51900-51908` — the floor arm.
                _ => {
                    let floor = world.tile(i, y + 1);
                    let ok = floor.is_some_and(|t| t.active() && !t.inactive())
                        && (solid_tile2_tile(world, i, y + 1)
                            || floor.is_some_and(|t| tile_table(t.kind)));
                    if !ok {
                        return;
                    }
                }
            }
        }
    }
    if kind == 132 {
        // `:51914-51937` — the floor-or-wall arm (the duplicated
        // `(x-1, y)` wall test kept verbatim).
        let mut flag = true;
        for col in [x - 1, x] {
            let floor = world.tile(col, y + 1);
            if !floor.is_some_and(|t| t.active() && !t.inactive())
                || !(solid_tile2(world, col, y + 1) || floor.is_some_and(|t| tile_table(t.kind)))
            {
                flag = false;
            }
        }
        let wall_ok = |wx: i32, wy: i32| world.tile(wx, wy).is_some_and(|t| t.wall >= 1);
        if !flag
            && (!wall_ok(x - 1, y - 1)
                || !wall_ok(x, y - 1)
                || !wall_ok(x - 1, y)
                || !wall_ok(x - 1, y))
        {
            return;
        }
    }
    let (x, y) = (x - 1, y - 1);
    let num = if kind == 172 { 38 } else { 36 };
    for k in 0..2 {
        for l in 0..2 {
            let i = world.index(x + k, y + l);
            let t = &mut world.tiles[i];
            t.flags |= FLAG_ACTIVE;
            t.frame_x = (k * 18) as i16;
            t.frame_y = (style * num + l * 18) as i16;
            t.kind = kind;
        }
    }
}

/// `WorldGen.InvalidTileForPilesOrSpeleothems` (`WorldGen.cs:39414-39429`):
/// `InWorld(x, y, 2)`, then an active tile is invalid iff it is a boulder.
fn invalid_tile_for_piles(world: &World, x: i32, y: i32) -> bool {
    if !in_world(world, x, y, 2) {
        return false;
    }
    world
        .tile(x, y)
        .is_some_and(|t| t.active() && crate::tiledata::SET_BOULDERS.has(t.kind))
}

/// `WorldGen.Place3x2` (`WorldGen.cs:52604-52734`): the general 3×2
/// object centred on `x`. The 5-tile bounds gate. The picnic table
/// (14 style 25) is the ONE-ROW arm (`flag`, `:52612-52620`): only row `y`
/// is scanned and only row `y` is written (`frameY = 0`, `:52693-52707`).
/// The body scan (`:52621-52638`): every cell inactive, and a campfire
/// kind (`TileID.Sets.Campfires`) also refuses liquid. Per-column floor
/// arms (`:52643-52677`):
/// - 285/286/298/299/310/361-364 AND 582/619 (the `goto case 285`):
///   `SolidTile2` OR an active `tileSolidTop` with `frameY == 0`;
/// - default: the piles pair (186/187) refuses a boulder floor
///   (`InvalidTileForPilesOrSpeleothems`), the altar (26) refuses a
///   boulder floor directly, and `SolidTile2` is required.
///
/// The chest arm (88, `:52679-52689`): the C# `Chest.CreateChest(x-1, y-1)`
/// ledger write (the `netMode == 1` SendData is runtime-only). `CreateChest`
/// (`Chest.cs:586-603`) runs `FindEmptyChest` (`Chest.cs:518-541`: -1 on a
/// taken coordinate or the 8000-chest `Main.maxChests` cap) then
/// `CreateWorldChest` (`Chest.cs:100-106`): the chest record starts empty
/// (`FillWithEmptyInstances`, no loot roll). The port's chest ledger is
/// `World.chests`; a refusal sets `flag2 = false` and the tiles are not
/// written. Frames: `frameX = 54 * style + col * 18`, `frameY = row * 18`.
pub(crate) fn place_3x2(world: &mut World, x: i32, y: i32, kind: u16, style: i32) {
    if x < 5 || x > world.width - 5 || y < 5 || y > world.height - 5 {
        return;
    }
    let one_row = kind == 14 && style == 25;
    let num = if one_row { y } else { y - 1 };
    let mut flag2 = true;
    for i in (x - 1)..(x + 2) {
        for j in num..(y + 1) {
            let cell = world.tile(i, j);
            if cell.is_some_and(|t| t.active()) {
                flag2 = false;
            }
            if crate::tiledata::SET_CAMPFIRES.has(kind)
                && cell.is_some_and(|t| t.liquid > 0)
            {
                flag2 = false;
            }
        }
        let floor = world.tile(i, y + 1);
        match kind {
            // `:52663-52676` (+ the 582/619 goto, `:52646-52662`): the
            // solidTop-with-frameY-0 alternative floor.
            285 | 286 | 298 | 299 | 310 | 361 | 362 | 363 | 364 | 582 | 619 => {
                let solid_top_ok = floor.is_some_and(|t| {
                    t.active()
                        && !t.inactive()
                        && TILE_SOLID_TOP.has(t.kind)
                        && t.frame_y == 0
                });
                if !solid_tile2(world, i, y + 1) && !solid_top_ok {
                    flag2 = false;
                }
            }
            _ => {
                if (kind == 186 || kind == 187) && invalid_tile_for_piles(world, i, y + 1) {
                    flag2 = false;
                }
                if kind == 26 && floor.is_some_and(|t| crate::tiledata::SET_BOULDERS.has(t.kind)) {
                    flag2 = false;
                }
                if !solid_tile2(world, i, y + 1) {
                    flag2 = false;
                }
            }
        }
    }
    if kind == 88 && !create_chest(world, x - 1, y - 1) {
        // `WorldGen.cs:52679-52689`: `if (Chest.CreateChest(x - 1, y - 1) ==
        // -1) flag2 = false;` — runs after the scan/floor checks and before
        // the tile write, unconditionally on `type == 88`.
        flag2 = false;
    }
    if flag2 {
        let num2 = (54 * style) as i16;
        if one_row {
            // `:52695-52706` — the single row, frameY 0.
            for (col, fx) in [(x - 1, num2), (x, num2 + 18), (x + 1, num2 + 36)] {
                let i = world.index(col, y);
                let t = &mut world.tiles[i];
                t.flags |= FLAG_ACTIVE;
                t.frame_y = 0;
                t.frame_x = fx;
                t.kind = kind;
            }
            return;
        }
        // `:52709-52732` — row-major, top row then bottom row.
        for (col, row) in [
            (x - 1, y - 1),
            (x, y - 1),
            (x + 1, y - 1),
            (x - 1, y),
            (x, y),
            (x + 1, y),
        ] {
            let fx = num2 + ((col - (x - 1)) * 18) as i16;
            let fy = if row == y { 18 } else { 0 };
            let i = world.index(col, row);
            let t = &mut world.tiles[i];
            t.flags |= FLAG_ACTIVE;
            t.frame_y = fy;
            t.frame_x = fx;
            t.kind = kind;
        }
    }
}

/// `Chest.CreateChest(X, Y, id: -1)` (`Chest.cs:586-603`) on the port's chest
/// ledger: `FindEmptyChest` (`Chest.cs:518-541`) returns -1 when a chest
/// already occupies `(x, y)` or the 8000-slot `Main.maxChests` store is full
/// (the port's dense `World.chests` list); `CreateWorldChest`
/// (`Chest.cs:100-106`) then allocates the empty chest (`World.chests.push`).
fn create_chest(world: &mut World, x: i32, y: i32) -> bool {
    const MAX_CHESTS: usize = 8000;
    if world.chests.len() >= MAX_CHESTS {
        return false;
    }
    if world.chests.iter().any(|c| c.x == x && c.y == y) {
        return false;
    }
    world.chests.push(crate::save::ChestRecord {
        x,
        y,
        name: String::new(),
        slots: Vec::new(),
        max_items: 40,
    });
    true
}

/// `WorldGen.PlaceLogicTiles` (`WorldGen.cs:45747-45776`): the logic
/// sensor/gate placement. The 419 (logic sensor) arm stacks ONLY on an
/// active 419/420 below (`:45759-45767`): `frameX = 18 * style`,
/// `frameY = 0`. Every other kind needs an empty cell (`:45769-45775`):
/// `frameX = 0`, `frameY = 18 * style`. No floor/solid gate at all.
pub(crate) fn place_logic_tiles(world: &mut World, x: i32, y: i32, kind: i32, style: i32) {
    if !in_world(world, x, y, 0) || !in_world(world, x, y + 1, 0) {
        return;
    }
    if kind == 419 {
        let below_ok = world
            .tile(x, y + 1)
            .is_some_and(|t| t.active() && (t.kind == 419 || t.kind == 420));
        if below_ok {
            let i = world.index(x, y);
            let t = &mut world.tiles[i];
            t.flags |= FLAG_ACTIVE;
            t.kind = kind as u16;
            t.frame_x = (style * 18) as i16;
            t.frame_y = 0;
        }
    } else if !world.tile(x, y).is_some_and(|t| t.active()) {
        let i = world.index(x, y);
        let t = &mut world.tiles[i];
        t.flags |= FLAG_ACTIVE;
        t.kind = kind as u16;
        t.frame_x = 0;
        t.frame_y = (18 * style) as i16;
    }
}

/// `WorldGen.PlaceOnTable1x1` (`WorldGen.cs:45778-45816`): the on-table
/// 1x1 object. Two floor arms: an active `tileTable` top (`:45789`), or —
/// for the book (78) only — an active `tileSolid` top with no half brick
/// and no slope (`:45793`). Both need the cell empty. Frames: the candle
/// (33) writes `frameY = 22 * style` (`frameX = 0`), every other kind
/// `frameX = 18 * style`, `frameY = 0`; the book (50) then rolls
/// `genRand.Next(5) * 18` over `frameX` (`:45811-45814`, AFTER the write).
pub(crate) fn place_on_table_1x1(
    world: &mut World,
    rng: &mut Rng,
    x: i32,
    y: i32,
    kind: i32,
    style: i32,
) {
    if !in_world(world, x, y, 0) || !in_world(world, x, y + 1, 0) {
        return;
    }
    let empty = !world.tile(x, y).is_some_and(|t| t.active());
    let below = world.tile(x, y + 1);
    let table_arm = empty
        && below.is_some_and(|t| t.active() && !t.inactive() && tile_table(t.kind));
    let book_arm = kind == 78
        && empty
        && below.is_some_and(|t| {
            t.active()
                && !t.inactive()
                && world.tile_solid_live(t.kind)
                && !t.half_brick()
                && t.slope() == 0
        });
    if table_arm || book_arm {
        let i = world.index(x, y);
        let t = &mut world.tiles[i];
        t.flags |= FLAG_ACTIVE;
        t.kind = kind as u16;
        if kind == 33 {
            t.frame_x = 0;
            t.frame_y = (style * 22) as i16;
        } else {
            t.frame_x = (style * 18) as i16;
            t.frame_y = 0;
        }
        if kind == 50 {
            t.frame_x = (18 * rng.range(0, 5)) as i16;
        }
    }
}

/// The shared wall-painting core (`WorldGen.Place{3x2,3x3,2x3,4x3,6x4}Wall`
/// — `WorldGen.cs:45163-45194`/`:44692-44730`/`:45006-45037`/
/// `:45292-45324`/`:45384-45417`): every body cell must be inactive AND
/// carry a wall (`wall != 0`), then the rect is written active with
/// `frameX = fx_base + col * 18`, `frameY = fy_base + row * 18`,
/// column-major (the C# loop order). The C# `break` exits only the inner
/// loop, but `flag = false` is sticky — a full scan is equivalent. The
/// port bounds-guards the rect (the C# null-tile reads would throw; every
/// worldgen caller sits well inside the world).
fn place_wall_rect(
    world: &mut World,
    x0: i32,
    y0: i32,
    w: i32,
    h: i32,
    kind: u16,
    fx_base: i32,
    fy_base: i32,
) {
    for i in x0..(x0 + w) {
        for j in y0..(y0 + h) {
            let ok = world
                .tile(i, j)
                .is_some_and(|t| !t.active() && t.wall != 0);
            if !ok {
                return;
            }
        }
    }
    for k in x0..(x0 + w) {
        for l in y0..(y0 + h) {
            let i = world.index(k, l);
            let t = &mut world.tiles[i];
            t.flags |= FLAG_ACTIVE;
            t.kind = kind;
            t.frame_x = (fx_base + 18 * (k - x0)) as i16;
            t.frame_y = (fy_base + 18 * (l - y0)) as i16;
        }
    }
}

/// `WorldGen.Place3x2Wall` (`WorldGen.cs:45163-45194`): the 3×2 painting
/// at `(x-1, y)` — `frameX = col * 18`, `frameY = 36 * style + row * 18`.
pub(crate) fn place_3x2_wall(world: &mut World, x: i32, y: i32, kind: u16, style: i32) {
    place_wall_rect(world, x - 1, y, 3, 2, kind, 0, style * 36);
}

/// `WorldGen.Place3x3Wall` (`WorldGen.cs:44692-44730`): the 3×3 painting
/// at `(x-1, y-1)` — the style wraps every 36 rows (`while style > 35`:
/// `:44713-44717`): `frameX = (style % 36) * 54 + col * 18`,
/// `frameY = (style / 36) * 54 + row * 18` (the C# subtractive loop keeps
/// the `> 35` boundary: style 36 wraps once, style 35 does not — the
/// modulo form matches for non-negative styles).
pub(crate) fn place_3x3_wall(world: &mut World, x: i32, y: i32, kind: u16, style: i32) {
    let mut style = style;
    let mut rows = 0;
    while style > 35 {
        rows += 1;
        style -= 36;
    }
    place_wall_rect(world, x - 1, y - 1, 3, 3, kind, style * 54, rows * 54);
}

/// `WorldGen.Place2x3Wall` (`WorldGen.cs:45006-45037`): the 2×3 painting
/// at `(x, y-1)` — `frameX = 36 * style + col * 18`, `frameY = row * 18`.
pub(crate) fn place_2x3_wall(world: &mut World, x: i32, y: i32, kind: u16, style: i32) {
    place_wall_rect(world, x, y - 1, 2, 3, kind, style * 36, 0);
}

/// `WorldGen.Place4x3Wall` (`WorldGen.cs:45292-45324`): the 4×3 painting
/// at `(x-1, y-1)` — `frameX = col * 18` (the C# `num3` stays 0),
/// `frameY = 54 * style + row * 18`.
pub(crate) fn place_4x3_wall(world: &mut World, x: i32, y: i32, kind: u16, style: i32) {
    place_wall_rect(world, x - 1, y - 1, 4, 3, kind, 0, style * 54);
}

/// `WorldGen.Place6x4Wall` (`WorldGen.cs:45384-45417`): the 6×4 painting
/// at `(x-2, y-2)` — the 27-per-sheet-row wrap (`:45404-45406`):
/// `frameX = (style / 27) * 108 + col * 18`,
/// `frameY = (style % 27) * 72 + row * 18`.
pub(crate) fn place_6x4_wall(world: &mut World, x: i32, y: i32, kind: u16, style: i32) {
    place_wall_rect(
        world,
        x - 2,
        y - 2,
        6,
        4,
        kind,
        style / 27 * 108,
        style % 27 * 72,
    );
}

/// `WorldGen.Place6x3` (`WorldGen.cs:50991-51038`): the 6-wide, 3-tall
/// bed — body `(x-3..=x+2, y-2..=y)` empty, each floor column
/// `SolidTile2` OR an active `tileSolidTop` with `frameY == 0`
/// (`:51015`). The 5-tile bounds gate. The C# `direction`/`style`
/// parameters are UNUSED in the body (the bed sheet has one orientation);
/// the port keeps them out of the signature — the callers pass the
/// defaults. Frames: column-major `frameX = col * 18`,
/// `frameY = row * 18` (the C# loop order, `:51025-51037`).
pub(crate) fn place_6x3(world: &mut World, x: i32, y: i32, kind: u16) {
    if x < 5 || x > world.width - 5 || y < 5 || y > world.height - 5 {
        return;
    }
    let mut flag = true;
    for i in (x - 3)..(x + 3) {
        for j in (y - 2)..=y {
            if world.tile(i, j).is_some_and(|t| t.active()) {
                flag = false;
            }
        }
        let solid_top_ok = world.tile(i, y + 1).is_some_and(|t| {
            t.active()
                && !t.inactive()
                && TILE_SOLID_TOP.has(t.kind)
                && t.frame_y == 0
        });
        if !solid_tile2(world, i, y + 1) && !solid_top_ok {
            flag = false;
        }
    }
    if !flag {
        return;
    }
    // `:51024-51037` — column-major write order.
    let mut num = 0i16;
    for k in (x - 3)..(x + 3) {
        let mut num2 = 0i16;
        for l in (y - 2)..=y {
            let i = world.index(k, l);
            let t = &mut world.tiles[i];
            t.flags |= FLAG_ACTIVE;
            t.frame_y = num2;
            t.frame_x = num;
            t.kind = kind;
            num2 += 18;
        }
        num += 18;
    }
}

/// `WorldGen.Place4x2` (`WorldGen.cs:51040-51110`): the 4-wide, 2-tall
/// object at `(x-1..=x+2, y-1..=y)` — body empty, `SolidTile2` under all
/// four columns; the 5-tile bounds gate. `direction == 1` flips to the
/// right-facing sheet half (`frameX += 72`, `:51070-51073`);
/// `frameY = 36 * style + row * 18`, `frameX = col * 18 + num`.
pub(crate) fn place_4x2(world: &mut World, x: i32, y: i32, kind: u16, direction: i32, style: i32) {
    if x < 5 || x > world.width - 5 || y < 5 || y > world.height - 5 {
        return;
    }
    let mut flag = true;
    for i in (x - 1)..(x + 3) {
        for j in (y - 1)..(y + 1) {
            if world.tile(i, j).is_some_and(|t| t.active()) {
                flag = false;
            }
        }
        if !solid_tile2(world, i, y + 1) {
            flag = false;
        }
    }
    let num: i16 = if direction == 1 { 72 } else { 0 };
    let num2 = (36 * style) as i16;
    if flag {
        // `:51077-51108` — row-major, top row then bottom row.
        for (col, row) in [
            (x - 1, y - 1),
            (x, y - 1),
            (x + 1, y - 1),
            (x + 2, y - 1),
            (x - 1, y),
            (x, y),
            (x + 1, y),
            (x + 2, y),
        ] {
            let fx = num + ((col - (x - 1)) * 18) as i16;
            let fy = num2 + if row == y { 18 } else { 0 };
            let i = world.index(col, row);
            let t = &mut world.tiles[i];
            t.flags |= FLAG_ACTIVE;
            t.frame_y = fy;
            t.frame_x = fx;
            t.kind = kind;
        }
    }
}

/// `WorldGen.Place2x2Horizontal` (`WorldGen.cs:44300-44356`): the 2-wide,
/// 2-tall horizontal object (85/376/457) at `(x..=x+1, y-1..=y)` — the
/// `x-2..x+3` / `y-2..y+3` border guard, `SolidTile2(x, y+1) &&
/// SolidTile2(x+1, y+1)`, a 2x2 empty body, `frameX = 36 * style + 18 * k`,
/// `frameY = 18 * l`. `false` = refused, nothing written (A06-0080).
pub(crate) fn place_2x2_horizontal(world: &mut World, x: i32, y: i32, kind: u16, style: i32) -> bool {
    // `:44302-44321` — `num = x-2, num2 = x+3, num3 = y-2, num4 = y+3` guard.
    if x < 2 || x + 3 > world.width || y < 2 || y + 3 > world.height {
        return false;
    }
    // `:44334` — both floor cells must be `SolidTile2(int, int)`.
    if !(solid_tile2(world, x, y + 1) && solid_tile2(world, x + 1, y + 1)) {
        return false;
    }
    // `:44336-44341` — `num5 = y - 1`; the 2x2 body at (x..=x+1, y-1..=y) must
    // be inactive.
    let top = y - 1;
    for k in 0..2 {
        for l in 0..2 {
            if world
                .tile(x + k, top + l)
                .is_some_and(|t| t.active())
            {
                return false;
            }
        }
    }
    // `:44342-44353` — the 2x2 write, row-major (k outer, l inner).
    let base = (36 * style) as i16;
    for k in 0..2 {
        for l in 0..2 {
            let i = world.index(x + k, top + l);
            let t = &mut world.tiles[i];
            t.flags |= FLAG_ACTIVE;
            t.kind = kind;
            t.frame_x = base + 18 * k as i16;
            t.frame_y = 18 * l as i16;
        }
    }
    true
}

/// `WorldGen.Place3x4` (`WorldGen.cs:52450-52499`): the 3-wide, 4-tall
/// object — body `(x-1..=x+1, y-3..=y)` empty, `SolidTile2` under all
/// three columns; the 5-tile bounds gate. `frameX = 54 * style + col*18`,
/// `frameY = (3 + k) * 18` for the row offset `k` in `-3..=0`.
pub(crate) fn place_3x4(world: &mut World, x: i32, y: i32, kind: u16, style: i32) {
    if x < 5 || x > world.width - 5 || y < 5 || y > world.height - 5 {
        return;
    }
    let mut flag = true;
    for i in (x - 1)..(x + 2) {
        for j in (y - 3)..(y + 1) {
            if world.tile(i, j).is_some_and(|t| t.active()) {
                flag = false;
            }
        }
        if !solid_tile2(world, i, y + 1) {
            flag = false;
        }
    }
    if flag {
        let num = style * 54;
        for k in -3..=0 {
            let frame_y = ((3 + k) * 18) as i16;
            for (col, fx) in [(x - 1, num), (x, num + 18), (x + 1, num + 36)] {
                let i = world.index(col, y + k);
                let t = &mut world.tiles[i];
                t.flags |= FLAG_ACTIVE;
                t.frame_y = frame_y;
                t.frame_x = fx as i16;
                t.kind = kind;
            }
        }
    }
}

/// `WorldGen.Place5x4` (`WorldGen.cs:52501-52558`): the 5-wide, 4-tall
/// object — body `(x-2..=x+2, y-3..=y)` empty, `SolidTile2` under all five
/// columns; the 5-tile bounds gate. The C# writes `x-2, x-1, x, x+1` and
/// then `x+1` AGAIN with `num + 36` (`:52552-52555`): `x+2` is scanned by
/// the body loop but never written, and the `x+1` cell ends on `num + 36`.
/// The style-0 sheet offset of `x-2` goes negative (`num - 36`), kept
/// verbatim.
pub(crate) fn place_5x4(world: &mut World, x: i32, y: i32, kind: u16, style: i32) {
    if x < 5 || x > world.width - 5 || y < 5 || y > world.height - 5 {
        return;
    }
    let mut flag = true;
    for i in (x - 2)..(x + 3) {
        for j in (y - 3)..(y + 1) {
            if world.tile(i, j).is_some_and(|t| t.active()) {
                flag = false;
            }
        }
        if !solid_tile2(world, i, y + 1) {
            flag = false;
        }
    }
    if flag {
        let num = style * 54;
        for k in -3..=0 {
            let frame_y = ((3 + k) * 18) as i16;
            for (col, fx) in [
                (x - 2, num - 36),
                (x - 1, num - 18),
                (x, num),
                (x + 1, num + 18),
                (x + 1, num + 36),
            ] {
                let i = world.index(col, y + k);
                let t = &mut world.tiles[i];
                t.flags |= FLAG_ACTIVE;
                t.frame_y = frame_y;
                t.frame_x = fx as i16;
                t.kind = kind;
            }
        }
    }
}

/// `WorldGen.Place3x3` (`WorldGen.cs:54074-54174`): the 3×3 object with
/// TWO orientations. The standing family (106/212/219/220/228/231/243/
/// 247/283/300-308/354/355/642/733/753, `:54078`) sits on the floor:
/// `num = -2`, the body `(x-1..=x+1, y-2..=y)` empty, and each floor
/// column `SolidTile2` — EXCEPT a 753 floor tile under another 753
/// (the stackable ammo box, `:54102`). Every other kind HANGS: the body
/// `(x-1..=x+1, y..=y+2)` empty and the ceiling `(x, y-1)` active +
/// `tileSolid` + not `tileSolidTop` (`:54129`). No bounds gate in the C#
/// (the null-tile news cover it); the port guards the written cells.
/// `frameX = 54 * style + col * 18`, `frameY = row * 18`.
pub(crate) fn place_3x3(world: &mut World, x: i32, y: i32, kind: u16, style: i32) {
    let mut flag = true;
    let standing = matches!(
        kind,
        106 | 212
            | 219
            | 220
            | 228
            | 231
            | 243
            | 247
            | 283
            | 300..=308
            | 354
            | 355
            | 642
            | 733
            | 753
    );
    let num = if standing { -2 } else { 0 };
    if standing {
        for i in (x - 1)..(x + 2) {
            for j in (y - 2)..(y + 1) {
                if world.tile(i, j).is_some_and(|t| t.active()) {
                    flag = false;
                }
            }
        }
        for k in (x - 1)..(x + 2) {
            // `:54102` — the 753-on-753 stacking exemption.
            let stack_ok = kind == 753
                && world
                    .tile(k, y + 1)
                    .is_some_and(|t| t.active() && !t.inactive() && t.kind == 753);
            if !stack_ok && !solid_tile2(world, k, y + 1) {
                flag = false;
                break;
            }
        }
    } else {
        for l in (x - 1)..(x + 2) {
            for m in y..(y + 3) {
                if world.tile(l, m).is_some_and(|t| t.active()) {
                    flag = false;
                }
            }
        }
        let ceil = world.tile(x, y - 1);
        if !ceil.is_some_and(|t| {
            t.active()
                && !t.inactive()
                && world.tile_solid_live(t.kind)
                && !TILE_SOLID_TOP.has(t.kind)
        }) {
            flag = false;
        }
    }
    if flag {
        let num2 = style * 18 * 3;
        // `:54137-54172` — row-major over the three rows at y+num..y+num+2.
        for row in 0..3 {
            for (col, fx) in [(x - 1, num2), (x, num2 + 18), (x + 1, num2 + 36)] {
                let py = y + num + row;
                if !in_world(world, col, py, 0) {
                    continue;
                }
                let i = world.index(col, py);
                let t = &mut world.tiles[i];
                t.flags |= FLAG_ACTIVE;
                t.frame_y = (row * 18) as i16;
                t.frame_x = fx as i16;
                t.kind = kind;
            }
        }
    }
}

/// `WorldGen.Place2x2Style` (`WorldGen.cs:52736-52795`): the style-column
/// 2×2 at `(x-1, y-1)` — the 5-tile bounds gate, the body empty, both
/// floors `SolidTile` (the coordinate overload — WITH the inactive veto).
/// The lihzahrd plate (254) adds the position-derived
/// `frameY = (x % 12 / 2) * 36` (`:52743-52747`) and demands a grass floor
/// (2/477/492/109, `:52770-52773`). `frameX = 36 * style + col * 18`,
/// `frameY = num + row * 18`.
pub(crate) fn place_2x2_style(world: &mut World, x: i32, y: i32, kind: u16, style: i32) {
    if x < 5 || x > world.width - 5 || y < 5 || y > world.height - 5 {
        return;
    }
    let num: i16 = if kind == 254 {
        ((x % 12 / 2) * 36) as i16
    } else {
        0
    };
    let mut flag = true;
    for i in (x - 1)..(x + 1) {
        for j in (y - 1)..(y + 1) {
            if world.tile(i, j).is_some_and(|t| t.active()) {
                flag = false;
            }
        }
        if !solid_tile(world, i, y + 1) {
            flag = false;
        }
        if kind == 254
            && !world
                .tile(i, y + 1)
                .is_some_and(|t| matches!(t.kind, 2 | 477 | 492 | 109))
        {
            flag = false;
        }
    }
    if flag {
        let num2 = (36 * style) as i16;
        // `:52777-52793` — row-major, C# write order.
        for (col, row) in [(x - 1, y - 1), (x, y - 1), (x - 1, y), (x, y)] {
            let fx = num2 + if col == x { 18 } else { 0 };
            let fy = num + if row == y { 18 } else { 0 };
            let i = world.index(col, row);
            let t = &mut world.tiles[i];
            t.flags |= FLAG_ACTIVE;
            t.frame_y = fy;
            t.frame_x = fx;
            t.kind = kind;
        }
    }
}

/// `WorldGen.Place1x1` (`WorldGen.cs:45626-45673`): the general 1x1
/// frame-important object. `InWorld(x, y, 2)` (`:45628`). Two arms:
/// - the seashell (324, `:45642-45651`): a `SolidTile2` floor OR an active
///   `tileTable` top; NO empty-cell gate (it overwrites); `frameX =
///   22 * Next(3)` (the plain three-way roll — NOT
///   `RollRandomSeaShellStyle`, which only the dead inner switch arm
///   calls), `frameY = 22 * style`.
/// - the general arm (`:45652-45671`): not a mechanism-on-boulder pair
///   (`TileID.Sets.Wiring.IsAMechanism` / `Sets.Boulders`), a `SolidTile2`
///   floor and an empty cell; `frameX` stays stored except the 36/144/239
///   timers (`style * 18`, `frameY = 0`); the default writes
///   `frameY = style * 18` only.
///
/// The C# inner `case 324` (`:45658-45661`) is DEAD — the outer
/// `if (type == 324)` catches 324 first — so the port omits it (the
/// `RollRandomSeaShellStyle` draw never fires from this wrapper).
/// `tile2.type < 0` (`:45652`) is always false (`Tile.type` is `ushort`).
pub(crate) fn place_1x1(world: &mut World, rng: &mut Rng, x: i32, y: i32, kind: i32, style: i32) {
    if !in_world(world, x, y, 2) {
        return;
    }
    let below = world.tile(x, y + 1);
    if kind == 324 {
        // `:45644` — the floor solid OR an active table top.
        let table_top = below.is_some_and(|t| t.active() && !t.inactive() && tile_table(t.kind));
        if solid_tile2(world, x, y + 1) || table_top {
            // `:45646-45649` — the plain Next(3) variant roll.
            let frame_x = (22 * rng.range(0, 3)) as i16;
            let i = world.index(x, y);
            let t = &mut world.tiles[i];
            t.flags |= FLAG_ACTIVE;
            t.kind = kind as u16;
            t.frame_x = frame_x;
            t.frame_y = (22 * style) as i16;
        }
    } else {
        // `:45652` — the mechanism-on-boulder veto, the floor and the
        // empty-cell gate.
        let mechanism_on_boulder = kind >= 0
            && crate::tiledata::SET_IS_A_MECHANISM.has(kind as u16)
            && below.is_some_and(|t| crate::tiledata::SET_BOULDERS.has(t.kind));
        let empty = !world.tile(x, y).is_some_and(|t| t.active());
        if !mechanism_on_boulder && solid_tile2(world, x, y + 1) && empty {
            let i = world.index(x, y);
            let t = &mut world.tiles[i];
            t.flags |= FLAG_ACTIVE;
            t.kind = kind as u16;
            match kind {
                // `:45662-45667` — the timers: style into frameX, frameY 0.
                36 | 144 | 239 => {
                    t.frame_x = (style * 18) as i16;
                    t.frame_y = 0;
                }
                // `:45668-45670` — the default: frameY only, frameX stored.
                _ => {
                    t.frame_y = (style * 18) as i16;
                }
            }
        }
    }
}

/// `WorldGen.Place1xX` (`WorldGen.cs:39612-39646`): the one-wide,
/// variable-height object bottom-anchored at `y` — height 3, or 6 for the
/// lamp post (92, `:39616-39619`). The body `(x, y-h+1..=y)` must be
/// inactive, and the liquid-refusing kind (93) also refuses any liquid in
/// the body (`:39631-39634`); the floor needs `SolidTile2(x, y+1)`
/// (`:39636`). Frames: `frameX = 0`,
/// `frameY = j * 18 + h * (style * 18)` (`:39641` — the style stride is
/// multiplied by the HEIGHT, so 92 strides 108 per style). The C#
/// null-tile news (`:39623-39626`) are the fixed-grid stand-in: the port
/// bounds-guards each body row; the floor read falls through
/// `world.tile`'s `Option` (out-of-world reads as false, matching the C#
/// catch arm).
pub(crate) fn place_1x_x(world: &mut World, x: i32, y: i32, kind: u16, style: i32) {
    let num = style * 18;
    let height = if kind == 92 { 6 } else { 3 };
    let mut flag = true;
    for i in (y - height + 1)..(y + 1) {
        if !in_world(world, x, i, 0) {
            return;
        }
        let cell = world.tile(x, i);
        if cell.is_some_and(|t| t.active()) {
            flag = false;
        }
        if kind == 93 && cell.is_some_and(|t| t.liquid > 0) {
            flag = false;
        }
    }
    if flag && solid_tile2(world, x, y + 1) {
        // `:39638-39644` — top row down, C# write order.
        for j in 0..height {
            let i = world.index(x, y - height + 1 + j);
            let t = &mut world.tiles[i];
            t.flags |= FLAG_ACTIVE;
            t.frame_y = (j * 18 + height * num) as i16;
            t.frame_x = 0;
            t.kind = kind;
        }
    }
}

/// `WorldGen.Place2xX` (`WorldGen.cs:40098-40157`): the two-wide,
/// variable-height object bottom-anchored at `y` — height 3, or 5 for the
/// grandfather clock (104, `:40115-40118`), or 4 for the water fountain
/// (207, `:40119-40122`). The statue (105) remaps FIRST: style 34 becomes
/// the Echo Chamber (349) style 0 with `num = 0` (`:40103-40108`); every
/// other 105 style wraps every 55 sheet columns (`:40109-40114`):
/// `num = style * 36 - 1980 * (style / 55)`, `frameY` base
/// `54 * (style / 55)`. The body `(x..=x+1, y-h+1..=y)` must be inactive
/// (no liquid veto here) and both floor columns need `SolidTile2`
/// (`:40143`). Frames: left `frameX = num`, right `num + 18`,
/// `frameY = base + j * 18` (`:40147-40154`). The C# null-tile news are
/// the fixed-grid stand-in (the body-row bounds guard).
pub(crate) fn place_2x_x(world: &mut World, x: i32, y: i32, kind: u16, style: i32) {
    let mut kind = kind;
    let mut style = style;
    let mut num = style * 36;
    let mut num2 = 0;
    let mut height = 3;
    // `:40103-40108` — the 105/34 → 349/0 remap precedes the wrap.
    if kind == 105 && style == 34 {
        kind = 349;
        style = 0;
        num = 0;
    }
    // `:40109-40114` — the statue's 55-per-sheet-row wrap.
    if kind == 105 {
        let num4 = style / 55;
        num -= 1980 * num4;
        num2 += 54 * num4;
    }
    if kind == 104 {
        height = 5;
    }
    if kind == 207 {
        height = 4;
    }
    let mut flag = true;
    for i in (y - height + 1)..(y + 1) {
        if !in_world(world, x, i, 0) || !in_world(world, x + 1, i, 0) {
            return;
        }
        if world.tile(x, i).is_some_and(|t| t.active()) {
            flag = false;
        }
        if world.tile(x + 1, i).is_some_and(|t| t.active()) {
            flag = false;
        }
    }
    if flag && solid_tile2(world, x, y + 1) && solid_tile2(world, x + 1, y + 1) {
        // `:40145-40155` — top row down, left cell then right cell.
        for j in 0..height {
            let row = y - height + 1 + j;
            let fy = (num2 + j * 18) as i16;
            for (col, fx) in [(x, num as i16), (x + 1, (num + 18) as i16)] {
                let i = world.index(col, row);
                let t = &mut world.tiles[i];
                t.flags |= FLAG_ACTIVE;
                t.frame_y = fy;
                t.frame_x = fx;
                t.kind = kind;
            }
        }
    }
}

/// The shared mannequin core (`WorldGen.PlaceMan`/`PlaceWoman` —
/// `WorldGen.cs:46758-46802`/`:46804-46848`): the two bodies are identical
/// except the tile type. The 2-wide, 3-tall body `(x..=x+1, y-2..=y)` must
/// be inactive (column-major scan, `:46760-46769`), both floor columns
/// need `SolidTile2` (`:46770`). `dir == 1` flips to the right-facing
/// sheet half (`frameX += 36`, `:46772-46776`). Writes: the LEFT column
/// top-down first, then the right column top-down (`:46777-46800`),
/// `frameX = b` / `18 + b`, `frameY = row * 18`. The C# body reads have no
/// null guard (a null tile would throw); the port bounds-guards the rect.
fn place_mannequin(world: &mut World, x: i32, y: i32, dir: i32, kind: u16) {
    for k in x..(x + 2) {
        for l in (y - 2)..(y + 1) {
            if !in_world(world, k, l, 0) {
                return;
            }
            if world.tile(k, l).is_some_and(|t| t.active()) {
                return;
            }
        }
    }
    if solid_tile2(world, x, y + 1) && solid_tile2(world, x + 1, y + 1) {
        let b: i16 = if dir == 1 { 36 } else { 0 };
        for (col, fx) in [(x, b), (x + 1, 18 + b)] {
            for row in 0..3 {
                let i = world.index(col, y - 2 + row);
                let t = &mut world.tiles[i];
                t.flags |= FLAG_ACTIVE;
                t.frame_y = (row * 18) as i16;
                t.frame_x = fx;
                t.kind = kind;
            }
        }
    }
}

/// `WorldGen.PlaceMan` (`WorldGen.cs:46758-46802`): the male mannequin
/// (128) — see `place_mannequin` for the shared body.
pub(crate) fn place_man(world: &mut World, x: i32, y: i32, dir: i32) {
    place_mannequin(world, x, y, dir, 128);
}

/// `WorldGen.PlaceWoman` (`WorldGen.cs:46804-46848`): the female
/// mannequin (269) — the same body, only the type differs.
pub(crate) fn place_woman(world: &mut World, x: i32, y: i32, dir: i32) {
    place_mannequin(world, x, y, dir, 269);
}

/// `WorldGen.PlatformProperTopFrame` (`WorldGen.cs:70914-70926`): the
/// flat-platform-segment test — `frameX / PlatformFrameWidth()` (tile 19's
/// `CoordinateFullWidth` = 18, `TileObjectData.cs:5121-5124`) must land in
/// 0..=7, 12..=16 or 25..=26.
fn platform_proper_top_frame(frame_x: i16) -> bool {
    let num = frame_x as i32 / 18;
    if (num < 0 || num > 7) && (num < 12 || num > 16) {
        if num >= 25 {
            return num <= 26;
        }
        return false;
    }
    true
}

/// `WorldGen.SolidTileNoPlatforms(int, int)` (`WorldGen.cs:70957-70979`):
/// out-of-world/null reads solid; active + NOT a platform + (`tileSolid`
/// OR `tileSolidTop`) + not actuated-inactive. NOTE: no slope or
/// half-brick terms — a sloped stone still passes.
pub(crate) fn solid_tile_no_platforms(world: &World, x: i32, y: i32) -> bool {
    if !in_world(world, x, y, 0) {
        return true;
    }
    let Some(t) = world.tile(x, y) else {
        return true;
    };
    t.active()
        && !crate::tiledata::SET_PLATFORMS.has(t.kind)
        && (world.tile_solid_live(t.kind) || TILE_SOLID_TOP.has(t.kind))
        && !t.inactive()
}

/// `WorldGen.SolidTileAllowPlatformTopFrame` (`WorldGen.cs:70981-71003`):
/// `SolidTileNoPlatforms` with the platform exemption — a platform passes
/// when its `frameX` is a proper top frame (`PlatformProperTopFrame`).
pub(crate) fn solid_tile_allow_platform_top_frame(world: &World, x: i32, y: i32) -> bool {
    if !in_world(world, x, y, 0) {
        return true;
    }
    let Some(t) = world.tile(x, y) else {
        return true;
    };
    t.active()
        && (!crate::tiledata::SET_PLATFORMS.has(t.kind) || platform_proper_top_frame(t.frame_x))
        && (world.tile_solid_live(t.kind) || TILE_SOLID_TOP.has(t.kind))
        && !t.inactive()
}

/// `WorldGen.SolidTileAllowTopSlope` (`WorldGen.cs:71081-71099`): NO
/// `InWorld` gate in the C# — an in-bounds null tile reads solid, but an
/// out-of-bounds read throws into the catch and returns FALSE. The port's
/// dense grid makes `None` exactly that out-of-bounds case, so the `None`
/// arm is `false`. Active + (`tileSolid` OR the minecart track
/// bump 380) + the slope split: a non-platform must not be a bottomSlope
/// (slope 3/4, `Tile.cs` bottomSlope), a platform must be a half brick;
/// not actuated-inactive. Top slopes (1/2) pass for non-platforms.
pub(crate) fn solid_tile_allow_top_slope(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    let platform = crate::tiledata::SET_PLATFORMS.has(t.kind);
    t.active()
        && (world.tile_solid_live(t.kind) || t.kind == 380)
        && ((!platform && !matches!(t.slope(), 3 | 4)) || (platform && t.half_brick()))
        && !t.inactive()
}

/// `WorldGen.SolidTileAllowLeftSlope` (`WorldGen.cs:71101-71119`): no
/// `InWorld` gate — an out-of-bounds read throws into the C# catch and
/// returns FALSE, which is the port's `None` arm (`false`). Active +
/// `tileSolid` + no half brick + NOT a rightSlope (slope 1/3,
/// `Tile.cs:320-328`) + not a platform + not actuated-inactive — the floor
/// for objects leaning on a LEFT slope (2/4).
pub(crate) fn solid_tile_allow_left_slope(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    t.active()
        && world.tile_solid_live(t.kind)
        && !t.half_brick()
        && !matches!(t.slope(), 1 | 3)
        && !crate::tiledata::SET_PLATFORMS.has(t.kind)
        && !t.inactive()
}

/// `WorldGen.SolidTileAllowRightSlope` (`WorldGen.cs:71121-71139`): the
/// mirror — NOT a leftSlope (slope 2/4, `Tile.cs:310-318`); every other
/// term matches `SolidTileAllowLeftSlope` (out-of-world is FALSE).
pub(crate) fn solid_tile_allow_right_slope(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    t.active()
        && world.tile_solid_live(t.kind)
        && !t.half_brick()
        && !matches!(t.slope(), 2 | 4)
        && !crate::tiledata::SET_PLATFORMS.has(t.kind)
        && !t.inactive()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small world with a stone floor row at `y = 20`.
    fn floor_world() -> World {
        let mut w = World::new("ph".into(), 60, 60);
        for x in 0..w.width {
            let i = w.index(x, 20);
            w.tiles[i].flags |= FLAG_ACTIVE;
            w.tiles[i].kind = 1; // stone — tileSolid, not solidTop
        }
        w
    }

    /// `Place1x2` lays the chair (15) two-tall over the floor with the
    /// 40-px style stride, and the sapling draw fires before the gates.
    #[test]
    fn place_1x2_lays_the_two_rows_with_the_40_stride() {
        let mut w = floor_world();
        let mut rng = Rng(7);
        place_1x2(&mut w, &mut rng, 10, 19, 15, 3);
        let top = w.tile(10, 18).unwrap();
        let bottom = w.tile(10, 19).unwrap();
        assert!(top.active() && bottom.active());
        assert_eq!(top.kind, 15);
        assert_eq!(bottom.kind, 15);
        assert_eq!(top.frame_y, 120); // 40 * 3
        assert_eq!(bottom.frame_y, 138); // 40 * 3 + 18
        assert_eq!(top.frame_x, 0);
        // The sapling (20) draws one Next(3) even when the floor refuses:
        // the post-call stream equals one range(0,3) consumed from seed 7.
        let mut w2 = World::new("ph".into(), 60, 60); // no floor
        let mut a = Rng(7);
        place_1x2(&mut w2, &mut a, 10, 19, 20, 0);
        let mut b = Rng(7);
        b.range(0, 3);
        assert_eq!(a.0, b.0);
        assert!(!w2.tile(10, 18).unwrap().active());
    }

    /// `Place2x1`'s general arm needs both floor columns solid; the
    /// candle (29) instead needs two active table tops.
    #[test]
    fn place_2x1_general_and_table_arms() {
        let mut w = floor_world();
        place_2x1(&mut w, 10, 19, 18, 2);
        let left = w.tile(10, 19).unwrap();
        let right = w.tile(11, 19).unwrap();
        assert!(left.active() && right.active());
        assert_eq!(left.frame_x, 72); // 36 * 2
        assert_eq!(right.frame_x, 90); // 36 * 2 + 18
        assert_eq!(left.frame_y, 0);
        // The candle refuses on stone (not a table) …
        let mut w2 = floor_world();
        place_2x1(&mut w2, 20, 19, 29, 0);
        assert!(!w2.tile(20, 19).unwrap().active());
        // … and places on two table (14) tops.
        for x in [30, 31] {
            let i = w2.index(x, 20);
            w2.tiles[i].kind = 14;
        }
        place_2x1(&mut w2, 30, 19, 29, 1);
        assert!(w2.tile(30, 19).unwrap().active());
        assert_eq!(w2.tile(30, 19).unwrap().frame_x, 36);
        assert_eq!(w2.tile(31, 19).unwrap().frame_x, 54);
    }

    /// `Place3x1` lays the three columns with the 54-px style stride and
    /// refuses when any floor column is missing.
    #[test]
    fn place_3x1_lays_three_columns_over_the_floor() {
        let mut w = floor_world();
        place_3x1(&mut w, 10, 19, 79, 2);
        for (col, fx) in [(9, 108), (10, 126), (11, 144)] {
            let t = w.tile(col, 19).unwrap();
            assert!(t.active());
            assert_eq!(t.kind, 79);
            assert_eq!(t.frame_x, fx);
            assert_eq!(t.frame_y, 0);
        }
        // A gap in the floor refuses the whole placement.
        let mut w2 = floor_world();
        let i = w2.index(21, 20);
        w2.tiles[i].flags &= !FLAG_ACTIVE;
        place_3x1(&mut w2, 20, 19, 79, 0);
        assert!(!w2.tile(20, 19).unwrap().active());
    }

    /// `Place1x1`: the seashell draws one plain Next(3) (22-px stride) and
    /// overwrites an occupied cell; the general arm keeps frameX stored
    /// and writes frameY = 18*style; the timer arm writes frameX instead.
    #[test]
    fn place_1x1_seashell_general_and_timer_arms() {
        let mut w = floor_world();
        let mut rng = Rng(11);
        let mut probe = Rng(11);
        let variant = probe.range(0, 3);
        place_1x1(&mut w, &mut rng, 10, 19, 324, 1);
        let t = w.tile(10, 19).unwrap();
        assert!(t.active() && t.kind == 324);
        assert_eq!(t.frame_x, (22 * variant) as i16);
        assert_eq!(t.frame_y, 22);
        assert_eq!(rng.0, probe.0); // exactly one draw
        // The general arm: frameX keeps its stored value, frameY = style*18.
        let i = w.index(12, 19);
        w.tiles[i].frame_x = 7;
        place_1x1(&mut w, &mut rng, 12, 19, 4, 3);
        let t = w.tile(12, 19).unwrap();
        assert!(t.active() && t.kind == 4);
        assert_eq!(t.frame_x, 7);
        assert_eq!(t.frame_y, 54);
        // The timer arm (36): frameX = style*18, frameY = 0.
        place_1x1(&mut w, &mut rng, 14, 19, 36, 2);
        let t = w.tile(14, 19).unwrap();
        assert_eq!(t.frame_x, 36);
        assert_eq!(t.frame_y, 0);
        // An occupied cell refuses the general arm (no overwrite).
        place_1x1(&mut w, &mut rng, 12, 19, 4, 0);
        assert_eq!(w.tile(12, 19).unwrap().frame_y, 54);
    }

    /// `Place2x2` lays the 2×2 at (x-1, y-1) with the 36-px style stride;
    /// the sink rides the 38-px stride and the Tile-overload floor (no
    /// inactive veto); the campfire refuses liquid.
    #[test]
    fn place_2x2_general_sink_and_campfire_arms() {
        let mut w = floor_world();
        place_2x2(&mut w, 10, 19, 79, 2);
        for (col, row, fx, fy) in [(9, 18, 0, 72), (10, 18, 18, 72), (9, 19, 0, 90), (10, 19, 18, 90)]
        {
            let t = w.tile(col, row).unwrap();
            assert!(t.active() && t.kind == 79);
            assert_eq!((t.frame_x, t.frame_y), (fx, fy));
        }
        // The sink (172): `CanPlaceSink` reads `nactive()` on the floor
        // (`WorldGen.cs:52442-52445` — active AND NOT actuated-inactive), so
        // an actuated-inactive floor refuses the whole placement.
        let mut w2 = floor_world();
        for col in [20, 21] {
            let i = w2.index(col, 20);
            w2.tiles[i].flags |= crate::tile::FLAG_INACTIVE;
        }
        place_2x2(&mut w2, 21, 19, 172, 1);
        assert!(!w2.tile(20, 18).unwrap().active(), "nactive floor refuses");
        // A plain floor passes; the sink writes the 38-px style stride.
        let mut w2b = floor_world();
        place_2x2(&mut w2b, 21, 19, 172, 1);
        assert!(w2b.tile(20, 18).unwrap().active());
        assert_eq!(w2b.tile(20, 19).unwrap().frame_y, 56); // 38 * 1 + 18
        // The campfire (98) refuses a body cell carrying liquid.
        let mut w3 = floor_world();
        let i = w3.index(29, 18);
        w3.tiles[i].liquid = 5;
        place_2x2(&mut w3, 30, 19, 98, 0);
        assert!(!w3.tile(29, 18).unwrap().active());
    }

    /// `Place2x2Style` lays the style columns; the lihzahrd plate (254)
    /// needs a grass floor and carries the position-derived frameY.
    #[test]
    fn place_2x2_style_and_the_lihzahrd_plate() {
        let mut w = floor_world();
        place_2x2_style(&mut w, 10, 19, 246, 3);
        let t = w.tile(9, 18).unwrap();
        assert!(t.active() && t.kind == 246);
        assert_eq!(t.frame_x, 108); // 36 * 3
        assert_eq!(t.frame_y, 0);
        assert_eq!(w.tile(10, 19).unwrap().frame_x, 126);
        // 254 refuses stone …
        place_2x2_style(&mut w, 20, 19, 254, 0);
        assert!(!w.tile(19, 18).unwrap().active());
        // … and places on grass with frameY = (x % 12 / 2) * 36.
        for col in [29, 30] {
            let i = w.index(col, 20);
            w.tiles[i].kind = 2;
        }
        place_2x2_style(&mut w, 30, 19, 254, 0);
        let t = w.tile(29, 18).unwrap();
        assert!(t.active() && t.kind == 254);
        assert_eq!(t.frame_y, ((30 % 12 / 2) * 36) as i16); // 108
        assert_eq!(w.tile(29, 19).unwrap().frame_y, 126);
    }

    /// `Place3x2` lays the six cells row-major; the picnic table (14/25)
    /// writes only row y; the altar refuses a boulder floor; the
    /// solidTop-frameY-0 arm accepts a platform floor.
    #[test]
    fn place_3x2_general_picnic_and_floor_arms() {
        let mut w = floor_world();
        place_3x2(&mut w, 10, 19, 26, 1);
        for (col, row, fx, fy) in [
            (9, 18, 54, 0),
            (10, 18, 72, 0),
            (11, 18, 90, 0),
            (9, 19, 54, 18),
            (10, 19, 72, 18),
            (11, 19, 90, 18),
        ] {
            let t = w.tile(col, row).unwrap();
            assert!(t.active() && t.kind == 26);
            assert_eq!((t.frame_x, t.frame_y), (fx, fy));
        }
        // The picnic table: only row y, frameY 0 everywhere.
        let mut w2 = floor_world();
        place_3x2(&mut w2, 20, 19, 14, 25);
        assert!(!w2.tile(19, 18).unwrap().active());
        assert!(w2.tile(19, 19).unwrap().active());
        assert_eq!(w2.tile(21, 19).unwrap().frame_x, (54 * 25 + 36) as i16);
        // The altar refuses a boulder (138) floor.
        let mut w3 = floor_world();
        let i = w3.index(30, 20);
        w3.tiles[i].kind = 138;
        place_3x2(&mut w3, 30, 19, 26, 0);
        assert!(!w3.tile(30, 18).unwrap().active());
        // The 285 arm accepts an active solidTop floor with frameY 0.
        // Tile 19 (platform) is BOTH tileSolid and tileSolidTop in 1.4.5.8
        // (`Main.cs:8178-8179`), so SolidTile2 already accepts it and the
        // frameY gate never fires. Use a table (14) — solidTop, not solid —
        // so the `!SolidTile2 && (... || frameY != 0)` arm is exercised.
        let mut w4 = floor_world();
        for col in [39, 40, 41] {
            let i = w4.index(col, 20);
            w4.tiles[i].kind = 14; // table: tileSolidTop, not tileSolid
            w4.tiles[i].frame_y = 0;
        }
        place_3x2(&mut w4, 40, 19, 285, 0);
        assert!(w4.tile(40, 18).unwrap().active());
        // … but a framed table (frameY != 0) refuses.
        let mut w5 = floor_world();
        for col in [44, 45, 46] {
            let i = w5.index(col, 20);
            w5.tiles[i].kind = 14;
            w5.tiles[i].frame_y = 18;
        }
        place_3x2(&mut w5, 45, 19, 285, 0);
        assert!(!w5.tile(45, 18).unwrap().active());
    }

    /// `Place3x4`/`Place5x4` lay the tall bodies bottom-anchored at y with
    /// the 54-px style stride. `Place5x4` writes `x-2, x-1, x, x+1` and then
    /// `x+1` AGAIN with `num + 36` (`WorldGen.cs:52552-52555`): `x+2` is
    /// scanned by the body loop but NEVER written, and `x+1` ends on
    /// `num + 36`.
    #[test]
    fn place_3x4_and_5x4_tall_bodies() {
        let mut w = floor_world();
        place_3x4(&mut w, 10, 19, 79, 1);
        let top = w.tile(9, 16).unwrap();
        assert!(top.active() && top.kind == 79);
        assert_eq!(top.frame_y, 0); // (3 + -3) * 18
        assert_eq!(top.frame_x, 54);
        assert_eq!(w.tile(11, 19).unwrap().frame_y, 54);
        assert_eq!(w.tile(11, 19).unwrap().frame_x, 90);
        let mut w2 = floor_world();
        place_5x4(&mut w2, 20, 19, 244, 1);
        assert!(w2.tile(18, 16).unwrap().active());
        assert_eq!(w2.tile(18, 16).unwrap().frame_x, 18); // 54 - 36
        // x+1's second write wins: `num + 36` = 90.
        assert_eq!(w2.tile(21, 19).unwrap().frame_x, 90); // 54 + 36
        // x+2 is never written (the C# only scans it for emptiness).
        assert!(!w2.tile(22, 19).unwrap().active(), "x+2 unwritten");
        // Style 0 keeps the negative sheet offset verbatim.
        let mut w3 = floor_world();
        place_5x4(&mut w3, 30, 19, 244, 0);
        assert_eq!(w3.tile(28, 16).unwrap().frame_x, -36);
    }

    /// `Place3x3`: the standing family sits on the floor (num=-2); the
    /// hanging family needs a solid ceiling; 753 stacks on 753.
    #[test]
    fn place_3x3_standing_hanging_and_the_753_stack() {
        let mut w = floor_world();
        place_3x3(&mut w, 10, 19, 219, 2); // standing: body y-2..y
        assert!(w.tile(9, 17).unwrap().active());
        assert_eq!(w.tile(9, 17).unwrap().frame_x, 108); // 54 * 2
        assert_eq!(w.tile(11, 19).unwrap().frame_y, 36);
        // Hanging (e.g. 42 lantern): needs the ceiling at (x, y-1).
        let mut w2 = floor_world();
        place_3x3(&mut w2, 20, 10, 42, 0); // no ceiling — refused
        assert!(!w2.tile(20, 10).unwrap().active());
        let i = w2.index(20, 9);
        w2.tiles[i].flags |= FLAG_ACTIVE;
        w2.tiles[i].kind = 1;
        place_3x3(&mut w2, 20, 10, 42, 1);
        assert!(w2.tile(19, 10).unwrap().active());
        assert_eq!(w2.tile(21, 12).unwrap().frame_y, 36);
        // 753 on an active 753 floor passes without SolidTile2. The C#
        // gate is PER COLUMN (`:54102`), and the body sits over all three
        // floor columns (`x-1..=x+1`), so all three must carry the 753 —
        // only then does the whole 3-wide body pass.
        let mut w3 = World::new("ph".into(), 60, 60);
        for col in [29, 30, 31] {
            let i = w3.index(col, 20);
            w3.tiles[i].flags |= FLAG_ACTIVE;
            w3.tiles[i].kind = 753;
        }
        place_3x3(&mut w3, 30, 19, 753, 0);
        assert!(w3.tile(30, 17).unwrap().active());
    }

    /// `Place6x3` lays the bed column-major and accepts a platform floor;
    /// `Place4x2` flips to the +72 sheet half on direction 1.
    #[test]
    fn place_6x3_bed_and_4x2_direction_flip() {
        let mut w = floor_world();
        place_6x3(&mut w, 10, 19, 79);
        assert!(w.tile(7, 17).unwrap().active());
        assert_eq!(w.tile(7, 17).unwrap().frame_x, 0);
        assert_eq!(w.tile(12, 19).unwrap().frame_x, 90); // col 5 * 18
        assert_eq!(w.tile(12, 19).unwrap().frame_y, 36);
        // The platform (solidTop, frameY 0) floor passes.
        let mut w2 = floor_world();
        for col in 17..23 {
            let i = w2.index(col, 20);
            w2.tiles[i].kind = 19;
            w2.tiles[i].frame_y = 0;
        }
        place_6x3(&mut w2, 20, 19, 79);
        assert!(w2.tile(20, 17).unwrap().active());
        // 4x2: direction 1 shifts every frameX by 72.
        let mut w3 = floor_world();
        place_4x2(&mut w3, 30, 19, 90, 1, 2);
        let t = w3.tile(29, 18).unwrap();
        assert!(t.active() && t.kind == 90);
        assert_eq!(t.frame_x, 72);
        assert_eq!(t.frame_y, 72); // 36 * 2
        assert_eq!(w3.tile(32, 19).unwrap().frame_x, 126); // 72 + 54
        assert_eq!(w3.tile(32, 19).unwrap().frame_y, 90);
    }

    /// The wall paintings need a wall under every body cell; the frame
    /// strides and the style wraps match the C# per wrapper.
    #[test]
    fn wall_paintings_need_walls_and_wrap_their_styles() {
        let mut w = World::new("ph".into(), 60, 60);
        for x in 0..w.width {
            for y in 0..w.height {
                let i = w.index(x, y);
                w.tiles[i].wall = 1;
            }
        }
        place_3x2_wall(&mut w, 10, 10, 240, 2);
        assert!(w.tile(9, 10).unwrap().active());
        assert_eq!(w.tile(9, 10).unwrap().frame_y, 72); // 36 * 2
        assert_eq!(w.tile(11, 11).unwrap().frame_x, 36);
        // A wall-less cell refuses the whole painting.
        let i = w.index(20, 10);
        w.tiles[i].wall = 0;
        place_3x3_wall(&mut w, 20, 10, 241, 0);
        assert!(!w.tile(19, 9).unwrap().active());
        // 3x3 style wrap: style 36 → frameX 0, frameY 54.
        place_3x3_wall(&mut w, 30, 10, 241, 36);
        assert_eq!(w.tile(29, 9).unwrap().frame_x, 0);
        assert_eq!(w.tile(29, 9).unwrap().frame_y, 54);
        // 2x3 at (x, y-1): frameX = 36*style.
        place_2x3_wall(&mut w, 40, 10, 242, 1);
        assert_eq!(w.tile(40, 9).unwrap().frame_x, 36);
        assert_eq!(w.tile(41, 11).unwrap().frame_y, 36);
        // 4x3: frameY = 54*style.
        place_4x3_wall(&mut w, 50, 10, 243, 1);
        assert_eq!(w.tile(49, 9).unwrap().frame_y, 54);
        assert_eq!(w.tile(52, 11).unwrap().frame_x, 54);
        // 6x4 at (x-2, y-2): style 28 → frameX 108, frameY 72.
        place_6x4_wall(&mut w, 10, 30, 244, 28);
        assert_eq!(w.tile(8, 28).unwrap().frame_x, 108);
        assert_eq!(w.tile(8, 28).unwrap().frame_y, 72);
        assert_eq!(w.tile(13, 31).unwrap().frame_x, 198); // 108 + 90
    }

    /// `PlaceLogicTiles`: 419 stacks only on 419/420; other kinds need an
    /// empty cell. `PlaceOnTable1x1`: the table arm, the 78 solid arm,
    /// the 33 22-px stride and the 50 Next(5) book roll.
    #[test]
    fn logic_tiles_and_on_table_arms() {
        let mut w = World::new("ph".into(), 60, 60);
        // 419 refuses on stone …
        let i = w.index(10, 20);
        w.tiles[i].flags |= FLAG_ACTIVE;
        w.tiles[i].kind = 1;
        place_logic_tiles(&mut w, 10, 19, 419, 1);
        assert!(!w.tile(10, 19).unwrap().active());
        // … and stacks on an active 420.
        w.tiles[i].kind = 420;
        place_logic_tiles(&mut w, 10, 19, 419, 1);
        assert!(w.tile(10, 19).unwrap().active());
        assert_eq!(w.tile(10, 19).unwrap().frame_x, 18);
        // The general arm: empty cell, frameY = 18*style.
        place_logic_tiles(&mut w, 12, 19, 423, 2);
        assert_eq!(w.tile(12, 19).unwrap().frame_y, 36);
        // On-table: a table (14) top accepts the bottle (33) with the
        // 22-px stride.
        let mut w2 = floor_world();
        let i = w2.index(20, 20);
        w2.tiles[i].kind = 14;
        let mut rng = Rng(5);
        place_on_table_1x1(&mut w2, &mut rng, 20, 19, 33, 2);
        assert_eq!(w2.tile(20, 19).unwrap().frame_y, 44);
        // The book (78) accepts plain stone; the book (50) rolls Next(5).
        place_on_table_1x1(&mut w2, &mut rng, 22, 19, 78, 0);
        assert!(w2.tile(22, 19).unwrap().active());
        // Type 50 is NOT in the 78 solid arm (`:45793`): it needs a table
        // below, so plant one under the roll site.
        let i = w2.index(24, 20);
        w2.tiles[i].kind = 14;
        let mut probe = Rng(5);
        let roll = probe.range(0, 5);
        place_on_table_1x1(&mut w2, &mut rng, 24, 19, 50, 0);
        assert_eq!(w2.tile(24, 19).unwrap().frame_x, (18 * roll) as i16);
        assert_eq!(rng.0, probe.0);
        // 78 refuses a half-brick floor.
        let i = w2.index(26, 20);
        w2.tiles[i].flags |= crate::tile::FLAG_HALF_BRICK;
        place_on_table_1x1(&mut w2, &mut rng, 26, 19, 78, 0);
        assert!(!w2.tile(26, 19).unwrap().active());
    }

    /// `Place1xX` lays the 3-tall body with the height-multiplied style
    /// stride; 92 is 6 tall (108 per style); 93 refuses liquid.
    /// `Place2xX` wraps the statue sheet at 55, remaps 105/34 to 349,
    /// and the clock (104) is 5 tall.
    #[test]
    fn place_1x_x_and_2x_x_variable_height_bodies() {
        let mut w = floor_world();
        place_1x_x(&mut w, 10, 19, 93, 2);
        // frameY = j*18 + 3*(2*18) → top 108, bottom 144.
        assert!(w.tile(10, 17).unwrap().active());
        assert_eq!(w.tile(10, 17).unwrap().frame_y, 108);
        assert_eq!(w.tile(10, 19).unwrap().frame_y, 144);
        assert_eq!(w.tile(10, 17).unwrap().frame_x, 0);
        // 93 refuses a liquid body cell.
        let i = w.index(12, 18);
        w.tiles[i].liquid = 3;
        place_1x_x(&mut w, 12, 19, 93, 0);
        assert!(!w.tile(12, 17).unwrap().active());
        // 92: six tall, stride 6 * 18 * style = 108 at style 1.
        place_1x_x(&mut w, 20, 19, 92, 1);
        assert!(w.tile(20, 14).unwrap().active());
        assert_eq!(w.tile(20, 14).unwrap().frame_y, 108);
        assert_eq!(w.tile(20, 19).unwrap().frame_y, 198); // 5*18 + 108
        // 2xX: the statue wrap — style 55 → frameX 0, frameY base 54.
        let mut w2 = floor_world();
        place_2x_x(&mut w2, 10, 19, 105, 55);
        let left = w2.tile(10, 17).unwrap();
        assert!(left.active() && left.kind == 105);
        assert_eq!(left.frame_x, 0); // 55*36 - 1980
        assert_eq!(left.frame_y, 54);
        assert_eq!(w2.tile(11, 19).unwrap().frame_x, 18);
        assert_eq!(w2.tile(11, 19).unwrap().frame_y, 90); // 54 + 2*18
        // The 105/34 remap: type 349, style 0, plain frames.
        place_2x_x(&mut w2, 20, 19, 105, 34);
        let t = w2.tile(20, 17).unwrap();
        assert!(t.active() && t.kind == 349);
        assert_eq!((t.frame_x, t.frame_y), (0, 0));
        // The grandfather clock (104) is 5 tall, stride 36 per style.
        place_2x_x(&mut w2, 30, 19, 104, 1);
        assert!(w2.tile(30, 15).unwrap().active());
        assert_eq!(w2.tile(30, 15).unwrap().frame_x, 36);
        assert_eq!(w2.tile(31, 19).unwrap().frame_y, 72); // 4*18
    }

    /// `PlaceMan`/`PlaceWoman` lay the 2×3 mannequin, dir 1 flips +36,
    /// and an occupied body cell refuses the whole placement.
    #[test]
    fn mannequins_lay_the_2x3_body_with_the_direction_flip() {
        let mut w = floor_world();
        place_man(&mut w, 10, 19, 0);
        let head = w.tile(10, 17).unwrap();
        assert!(head.active() && head.kind == 128);
        assert_eq!((head.frame_x, head.frame_y), (0, 0));
        assert_eq!(w.tile(11, 19).unwrap().frame_x, 18);
        assert_eq!(w.tile(11, 19).unwrap().frame_y, 36);
        // dir 1: the +36 sheet half on both columns.
        place_woman(&mut w, 20, 19, 1);
        let t = w.tile(20, 17).unwrap();
        assert!(t.active() && t.kind == 269);
        assert_eq!(t.frame_x, 36);
        assert_eq!(w.tile(21, 18).unwrap().frame_x, 54);
        assert_eq!(w.tile(21, 18).unwrap().frame_y, 18);
        // An occupied body cell refuses.
        let i = w.index(31, 18);
        w.tiles[i].flags |= FLAG_ACTIVE;
        place_man(&mut w, 30, 19, 0);
        assert!(!w.tile(30, 17).unwrap().active());
    }

    /// The SolidTile variant family: NoPlatforms keeps sloped stone but
    /// refuses platforms; AllowPlatformTopFrame admits flat-frame
    /// platforms; AllowTopSlope splits platform/non-platform slope arms;
    /// the left/right variants mirror the slope veto.
    #[test]
    fn solid_tile_variants_split_platforms_and_slopes() {
        let mut w = World::new("ph".into(), 60, 60);
        let set = |w: &mut World, x: i32, kind: u16, slope: u8, half: bool, fx: i16| {
            let i = w.index(x, 20);
            w.tiles[i].flags |= FLAG_ACTIVE;
            w.tiles[i].kind = kind;
            w.tiles[i].set_slope(slope);
            if half {
                w.tiles[i].flags |= crate::tile::FLAG_HALF_BRICK;
            }
            w.tiles[i].frame_x = fx;
        };
        // Sloped stone passes NoPlatforms (no slope term) …
        set(&mut w, 10, 1, 2, false, 0);
        assert!(solid_tile_no_platforms(&w, 10, 20));
        // … a platform does not, unless its frameX is a proper top frame.
        set(&mut w, 12, 19, 0, false, 90); // 90/18 = 5 ∈ 0..=7
        assert!(!solid_tile_no_platforms(&w, 12, 20));
        assert!(solid_tile_allow_platform_top_frame(&w, 12, 20));
        set(&mut w, 14, 19, 0, false, 162); // 162/18 = 9 — refused
        assert!(!solid_tile_allow_platform_top_frame(&w, 14, 20));
        // Out-of-world reads solid for the gated pair.
        assert!(solid_tile_no_platforms(&w, -1, 20));
        assert!(solid_tile_allow_platform_top_frame(&w, -1, 20));
        // The ungated readers have no `InWorld` gate: an out-of-bounds read
        // hits the C# catch and is FALSE, so the port's `None` arm is too.
        assert!(!solid_tile2(&w, -1, 20));
        assert!(!solid_tile(&w, -1, 20));
        assert!(!solid_tile_allow_top_slope(&w, -1, 20));
        assert!(!solid_tile_allow_left_slope(&w, -1, 20));
        assert!(!solid_tile_allow_right_slope(&w, -1, 20));
        // AllowTopSlope: a top-sloped (1) stone passes, a bottom-sloped
        // (3) stone refuses; a platform needs the half brick.
        set(&mut w, 16, 1, 1, false, 0);
        assert!(solid_tile_allow_top_slope(&w, 16, 20));
        set(&mut w, 18, 1, 3, false, 0);
        assert!(!solid_tile_allow_top_slope(&w, 18, 20));
        set(&mut w, 20, 19, 0, true, 0);
        assert!(solid_tile_allow_top_slope(&w, 20, 20));
        // The left/right mirrors: slope 2 (left) passes AllowLeftSlope
        // and refuses AllowRightSlope; slope 1 does the reverse.
        set(&mut w, 22, 1, 2, false, 0);
        assert!(solid_tile_allow_left_slope(&w, 22, 20));
        assert!(!solid_tile_allow_right_slope(&w, 22, 20));
        set(&mut w, 24, 1, 1, false, 0);
        assert!(!solid_tile_allow_left_slope(&w, 24, 20));
        assert!(solid_tile_allow_right_slope(&w, 24, 20));
        // Both refuse platforms and half bricks outright.
        set(&mut w, 26, 19, 0, false, 0);
        assert!(!solid_tile_allow_left_slope(&w, 26, 20));
        set(&mut w, 28, 1, 0, true, 0);
        assert!(!solid_tile_allow_right_slope(&w, 28, 20));
    }

    /// `WorldGen.cs:52679-52689`: `Place3x2` type 88 runs
    /// `Chest.CreateChest(x - 1, y - 1)` before the tile write — the dresser
    /// gets its chest record at the top-left `(19, 18)`; a taken coordinate
    /// (the `FindEmptyChest` duplicate rule) refuses the tiles and adds no
    /// second record.
    #[test]
    fn place_3x2_type_88_registers_the_dresser_chest() {
        let mut w = floor_world();
        place_3x2(&mut w, 20, 19, 88, 5);
        assert_eq!(w.chests.len(), 1, "the dresser created one chest record");
        assert_eq!((w.chests[0].x, w.chests[0].y), (19, 18));
        assert!(w.chests[0].slots.is_empty(), "CreateChest starts empty");
        assert!(w.tile(19, 18).is_some_and(|t| t.active() && t.kind == 88));
        assert!(w.tile(21, 19).is_some_and(|t| t.active() && t.kind == 88));

        // A chest already recorded at the dresser's top-left blocks it.
        let mut w2 = floor_world();
        w2.chests.push(crate::save::ChestRecord {
            x: 19,
            y: 18,
            name: String::new(),
            slots: Vec::new(),
            max_items: 40,
        });
        place_3x2(&mut w2, 20, 19, 88, 5);
        assert_eq!(w2.chests.len(), 1, "no duplicate chest record");
        assert!(
            !w2.tile(19, 18).unwrap().active(),
            "the refused CreateChest leaves the tiles unwritten"
        );
    }

    /// A5 C0664 — `WorldGen.SolidTile*` and the `Place*` inline `tileSolid`
    /// arms read the live `Main.tileSolid` (`World::tile_solid_live`), not the
    /// boot `TILE_SOLID` table (`WorldGen.cs:70725,70880,70903,71261,11511,
    /// 16303`): 484 boots solid but is cleared for the settle window.
    #[test]
    fn a5_c0664_place_helpers_read_live_tile_solid() {
        let mut w = floor_world();
        assert!(crate::tiledata::TILE_SOLID.has(484), "484 boots solid");
        for x in 0..w.width {
            let i = w.index(x, 20);
            w.tiles[i].kind = 484;
        }
        assert!(solid_tile(&w, 10, 20));
        assert!(solid_tile2(&w, 10, 20));
        assert!(solid_tile2_tile(&w, 10, 20));
        assert!(solid_tile_t(&w, w.tile(10, 20)));
        assert!(solid_tile_no_platforms(&w, 10, 20));
        assert!(solid_tile_allow_platform_top_frame(&w, 10, 20));
        assert!(solid_tile_allow_top_slope(&w, 10, 20));
        assert!(solid_tile_allow_left_slope(&w, 10, 20));
        assert!(solid_tile_allow_right_slope(&w, 10, 20));
        w.tile_solid_484 = false;
        assert!(!solid_tile(&w, 10, 20));
        assert!(!solid_tile2(&w, 10, 20));
        assert!(!solid_tile2_tile(&w, 10, 20));
        assert!(!solid_tile_t(&w, w.tile(10, 20)));
        assert!(!solid_tile_no_platforms(&w, 10, 20));
        assert!(!solid_tile_allow_platform_top_frame(&w, 10, 20));
        assert!(!solid_tile_allow_top_slope(&w, 10, 20));
        assert!(!solid_tile_allow_left_slope(&w, 10, 20));
        assert!(!solid_tile_allow_right_slope(&w, 10, 20));
        // `place_on_table_1x1`'s book (78) arm reads the same live slot.
        let mut rng = Rng::from_seed(3);
        place_on_table_1x1(&mut w, &mut rng, 10, 19, 78, 0);
        assert!(!w.tile(10, 19).is_some_and(|t| t.active()));
        w.tile_solid_484 = true;
        place_on_table_1x1(&mut w, &mut rng, 10, 19, 78, 0);
        assert!(w.tile(10, 19).is_some_and(|t| t.active() && t.kind == 78));
        // `place_2x2` ceiling arm (95): the boot-solid / live-false ceiling
        // refuses.
        let ceiling_world = || {
            let mut c = World::new("ph".into(), 60, 60);
            for col in [9, 10] {
                let i = c.index(col, 18);
                c.tiles[i].flags |= FLAG_ACTIVE;
                c.tiles[i].kind = 484;
            }
            c
        };
        let mut c = ceiling_world();
        place_2x2(&mut c, 10, 19, 95, 0);
        assert!(c.tile(10, 19).is_some_and(|t| t.active() && t.kind == 95));
        let mut c = ceiling_world();
        c.tile_solid_484 = false;
        place_2x2(&mut c, 10, 19, 95, 0);
        assert!(!c.tile(10, 19).is_some_and(|t| t.active()));
        // `place_3x3` hanging ceiling arm (42 is not in the standing set).
        let mut h = World::new("ph".into(), 60, 60);
        let ci = h.index(10, 9);
        h.tiles[ci].flags |= FLAG_ACTIVE;
        h.tiles[ci].kind = 484;
        h.tile_solid_484 = false;
        place_3x3(&mut h, 10, 10, 42, 0);
        assert!(!h.tile(10, 10).unwrap().active());
        h.tile_solid_484 = true;
        place_3x3(&mut h, 10, 10, 42, 0);
        assert!(h.tile(10, 10).is_some_and(|t| t.active() && t.kind == 42));
    }
}