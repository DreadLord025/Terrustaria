//! The decorations family of the world-growth ticks (S1-K-3 split out of
//! `growth.rs`; behaviour frozen - verbatim move). The cattail passes
//! (`WorldGen.CheckCatTail` `:59337-59510`, `GrowCatTail` `:59569-59680`),
//! `GrowCheckSeaweed` (`:59512-59567`), the dungeon `GrowWeb` (`:74909-74946`),
//! the dye plants (`plantDye` `:72054-72223`, `PlaceDye` `:54530-54606`) and
//! Abigail's flower (`TryGrowingAbigailsFlower` `:73869-73894` + its ground
//! and distance rules `:73846-73867`/`:73896-73914`). The public seams stay
//! re-exported from `growth`.
//!
//! Two C# stream splits are deliberately collapsed onto the caller's single
//! genRand stream (ANALYSIS, M5-SPREAD-1): Abigail's `Main.rand` gate vs the
//! `genRand` spot draws, and `plantDye`'s exotic `genRand.Next(8, 12)` arm vs
//! the `Main.rand` normal rolls.

use crate::tile::FLAG_ACTIVE;
use crate::UnifiedRandom;
use crate::world::World;

/// `WorldGen.catTailDistance` (`WorldGen.cs:4305`, seeded to 8):
/// the deepest a cattail stalk may stand above the water surface.
pub(super) const CAT_TAIL_DISTANCE: i32 = 8;

/// `Main.tile[x, y]` read as the C# `null` check plus the accessor: `None`
/// stands for the out-of-world cell the source returns early on.
#[inline]
fn cell(world: &World, x: i32, y: i32) -> Option<crate::tile::Tile> {
    world.tile(x, y).copied()
}

/// `Tile.nactive()` (`Tile.cs:240-247`): the active bit set with the
/// actuated-off bit clear.
#[inline]
fn nactive(t: &crate::tile::Tile) -> bool {
    t.active() && !t.inactive()
}

/// `WorldGen.TileFrame(i, j, resetFrame: true)` on ONE cell — `GrowWeb`'s
/// framing tail (`WorldGen.cs:74940`). Unlike `SquareTileFrame` this frames the
/// centre cell only and never runs `Framing.WallFrame`; the body is the
/// `reframe_area_inner` active/non-important path for a single centre: the
/// five-tile edge guard (`:82839`), the inactive clear (`:82847-82852`), the
/// `tileFrameImportant` early return and the variant roll + `frameX/frameY`
/// write. The reset roll is `genRand.Next(0, 3)` (`:83215-83223`) drawn from
/// the CALLER's `genRand` stream (`rng`) — not `world.frame_rng` — because the
/// C# `GrowWeb` and the `TileFrame` it calls share the one `WorldGen.genRand`.
/// The port drops `TileFrame`'s `Liquid.AddWater` wake (no liquid engine here —
/// the same standing visual skip as the edit path).
fn tile_frame_single(world: &mut World, x: i32, y: i32, rng: &mut UnifiedRandom) {
    if x <= 5 || y <= 5 || x >= world.width - 5 || y >= world.height - 5 {
        return;
    }
    let Some(t) = cell(world, x, y) else { return };
    if !t.active() {
        if let Some(t) = world.tile_mut(x, y) {
            t.flags &= !crate::tile::FLAG_HALF_BRICK;
            t.set_paint(0);
            t.flags &= !crate::tile::FLAG_FULLBRIGHT;
            t.set_slope(0);
        }
        world.set_invisible_block(x, y, false);
        return;
    }
    if world.frame_important.get(t.kind as usize).copied().unwrap_or(false) {
        return;
    }
    let variant = rng.next_range(0, 3) as usize;
    let idx = world.index(x, y);
    world.set_frame_number(idx, variant as u8);
    if let Some((fx, fy)) = crate::framing::frame_of_variant(world, x, y, variant) {
        let t = &mut world.tiles[idx];
        t.frame_x = fx;
        t.frame_y = fy;
    }
}

/// `WorldGen.SquareTileFrame(i, j, resetFrame)` (`WorldGen.cs:81694-81705`)
/// on the caller's `genRand` stream (`rng`): the nine `TileFrame` cells in
/// x-outer order (`:81696-81704`) run as ONE interleaved walk, `resetFrame`
/// passed only to the centre (`:81700`, default `true`), the ring defaulting
/// to `false` (`:82837`). Each cell runs its `TileFrame` in place: the
/// `TileFrameImportant` / `Check*` dispatch (`:82862-82868`, `:86473+`)
/// through the single-cell edit seam [`crate::edit::tile_frame_at_reset`] —
/// the 519 `CheckCatTail` (`:86480-86481`), 549 `CheckUnderwaterPlant`
/// (`:86483-86485`), 227 `CheckDye` (`:86753-86755`) arms included — or, for
/// a plain active cell, the cosmetic path: the centre `genRand.Next(0, 3)`
/// reset roll (`:83215-83223`) and the stored-variant read for the ring. The
/// centre roll therefore draws at call #5, between the checks of cells 1-4
/// and 6-9 (c28178-c28183). `reframe_tiles_area` is cosmetic-only and skipped
/// frame-important tiles, so the `Check*` dispatch runs here (c3046/c3048/
/// c3049). The reset roll is drawn from the CALLER's `genRand` stream, like
/// the C# `WorldGen.genRand` (W4-g83 contract §2). The dispatch's `TileKill`
/// record (the nested `Check*` → `KillTile` drops/events/liquid wakes, e.g.
/// `CheckCatTail` `:59483`, `CheckUnderwaterPlant` `:59174`/`:59179`,
/// `CheckDye` `:86753-86755`) is handed to the caller's growth-kill sink
/// instead of being discarded (A05-0098).
pub(crate) fn square_tile_frame_runtime(
    world: &mut World,
    cx: i32,
    cy: i32,
    reset: bool,
    rng: &mut UnifiedRandom,
    mut kills: Option<&mut dyn crate::growth::GrowthSink>,
) {
    // `SquareTileFrame(i, j)` (`:81695-81705`) walks x-outer, y-inner.
    const SQUARE_FRAME_ORDER: [(i32, i32); 9] = [
        (-1, -1),
        (-1, 0),
        (-1, 1),
        (0, -1),
        (0, 0),
        (0, 1),
        (1, -1),
        (1, 0),
        (1, 1),
    ];
    let mut destroy_object = false;
    let mut kill = crate::edit::TileKill::default();
    for (dx, dy) in SQUARE_FRAME_ORDER {
        let (x, y) = (cx + dx, cy + dy);
        // `WorldGen.TileFrame(x, y, cell_reset)` (`:82837-82897`): the
        // frame-important `Check*` dispatch (or non-solid arm) of THIS cell,
        // through the single-cell edit seam on the caller's `genRand`.
        crate::edit::tile_frame_at_reset(
            world,
            x,
            y,
            reset && dx == 0 && dy == 0,
            &mut destroy_object,
            &mut kill,
            rng,
        );
        if x <= 5 || y <= 5 || x >= world.width - 5 || y >= world.height - 5 {
            continue;
        }
        if crate::framing::generating_world() {
            // `WorldGen.cs:82889`: `TileFrameCosmetic` is skipped while
            // `WorldGen.generatingWorld` is true — the `TileFrameImportant`
            // dispatch above runs, the variant roll / frame rewrite does not
            // (A06-0007).
            continue;
        }
        let Some(t) = cell(world, x, y) else { continue };
        if !t.active() {
            continue;
        }
        // `Main.tileFrameImportant[type]` (`:82862`) is the boot-static
        // table (`Main.cs:7655`/`:7659`/`:7680`) mirrored per world; fall
        // back to the boot truth so an unseeded fixture table cannot clobber
        // the stored frames of 519/549/227.
        let important = crate::tileobject::frame_important(t.kind)
            || world
                .frame_important
                .get(t.kind as usize)
                .copied()
                .unwrap_or(false);
        if important {
            continue;
        }
        let idx = world.index(x, y);
        let variant = if reset && dx == 0 && dy == 0 {
            let rolled = rng.next_range(0, 3) as usize;
            world.set_frame_number(idx, rolled as u8);
            rolled
        } else {
            world.frame_number(idx) as usize
        };
        if let Some((fx, fy)) = crate::framing::frame_of_variant(world, x, y, variant) {
            let t = &mut world.tiles[idx];
            t.frame_x = fx;
            t.frame_y = fy;
        }
    }
    if !kill.is_blank() {
        if let Some(sink) = kills.as_mut() {
            sink.kill(world, rng, kill);
        }
    }
}

/// `WorldGen.CheckCatTail` (`WorldGen.cs:59337-59510`): the cattail (519)
/// validity sweep. It walks the stalk's column — down to the ground, back up
/// through the water — and marks the run invalid when the water column is too
/// shallow (`liquid < 127`, rolled at `Next(4)`), the stalk stands more than
/// [`CAT_TAIL_DISTANCE`] above the water, the ground type has no frame row, or
/// the tip frames disagree; an invalid run is killed whole (a 4-tile look-back
/// above the stalk start through the ground), a valid one gets its soil frame
/// row in `frameY`. Each `KillTile(x, i)` (`:59483`, default `noItem = false`)
/// pushes its [`crate::edit::TileKill`] onto `kills` — the caller's loot queue
/// (the `SetSlowlyDiesInWater` seam, `growth.rs`'s `C1-2` rows).
pub fn check_cat_tail(
    world: &mut World,
    x: i32,
    j: i32,
    rng: &mut UnifiedRandom,
    mut kills: Option<&mut dyn crate::growth::GrowthSink>,
) {
    if cell(world, x, j).is_none() {
        return;
    }
    let max_y = world.height as i32 - 50;
    let mut flag = false;
    let mut num2 = j;
    // `:59345-59362`: the ground scan — down to the first cell that is active,
    // `tileSolid` and not `tileSolidTop`.
    while num2 < max_y
        && !cell(world, x, num2).is_some_and(|t| {
            t.active()
                && crate::tiledata::TILE_SOLID.has(t.kind)
                && !crate::tiledata::TILE_SOLID_TOP.has(t.kind)
        })
    {
        let Some(t) = cell(world, x, num2) else { return };
        if t.active() && t.kind != 519 {
            flag = true;
        }
        if !t.active() {
            break;
        }
        num2 += 1;
        if cell(world, x, num2).is_none() {
            return;
        }
    }
    let mut num = num2 - 1;
    if cell(world, x, num).is_none() {
        return;
    }
    // `:59367-59379`: the water column walk — anything but the cattail itself
    // or non-water liquid invalidates the run.
    while num > 50 && cell(world, x, num).is_some_and(|t| t.liquid > 0) {
        let Some(t) = cell(world, x, num) else { return };
        if (t.active() && t.kind != 519) || t.liquid_kind() != crate::tile::LiquidKind::Water {
            flag = true;
        }
        num -= 1;
        if cell(world, x, num).is_none() {
            return;
        }
    }
    num += 1;
    if cell(world, x, num).is_none() {
        return;
    }
    let num3 = num;
    if num2 - num3 > CAT_TAIL_DISTANCE {
        flag = true;
    }
    // `:59390-59422`: the soil's frame row. The pair (2, 477) shares row 0;
    // the sand 53 row 18; the corrupt/crimson/hallow grounds row 54; the
    // evil/crimson grass row 72; the mushroom grass row 90.
    let ground = cell(world, x, num2).map(|t| t.kind).unwrap_or(0);
    let num4: i32 = match ground {
        2 | 477 => 0,
        53 => 18,
        199 | 234 | 662 => 54,
        23 | 112 | 661 => 72,
        70 => 90,
        _ => -1,
    };
    if !cell(world, x, num2).is_some_and(|t| nactive(&t)) {
        flag = true;
    }
    if num4 < 0 {
        flag = true;
    }
    // `:59423-59443`: the stalk's lowest cell — the topmost 519 within
    // `num3..=num2 - 1` when the cell directly above the ground is free.
    num = num2 - 1;
    if cell(world, x, num).is_some_and(|t| !t.active()) {
        let mut n5 = num;
        while n5 >= num3 {
            let Some(t) = cell(world, x, n5) else { return };
            if t.active() && t.kind == 519 {
                num = n5;
                break;
            }
            n5 -= 1;
        }
    }
    while cell(world, x, num).is_some_and(|t| t.active() && t.kind == 519) {
        num -= 1;
    }
    num += 1;
    // `:59444-59451`: the shallow-water and the deep-tip rolls — the C#'s
    // `&&` short-circuits, so the `Next(4)` draw only happens when the liquid
    // test passes; the `isGeneratingOrLoadingWorld ||` gate (`:59444`/`:59448`)
    // short-circuits the roll and forces `flag` while generating/loading
    // (c28185-c28190).
    let generating = crate::edit::generating_or_loading_frame();
    if cell(world, x, num2 - 1).is_some_and(|t| t.liquid < 127)
        && (generating || rng.next_max(4) == 0)
    {
        flag = true;
    }
    if cell(world, x, num).is_some_and(|t| t.frame_x >= 180 && t.liquid > 127)
        && (generating || rng.next_max(4) == 0)
    {
        flag = true;
    }
    // `:58848-58863`: the tip frame agreement.
    if cell(world, x, num).is_some_and(|t| t.frame_x > 18) {
        if let Some(above) = cell(world, x, num2 - 1) {
            let cur = cell(world, x, num).map(|t| t.frame_x).unwrap_or(0);
            if !(36..=72).contains(&above.frame_x) {
                flag = true;
            } else if cur < 90 {
                flag = true;
            } else if (108..=162).contains(&cur) {
                if let Some(t) = world.tile_mut(x, num) {
                    t.frame_x = 90;
                }
            }
        }
    }
    // `:58864-58872`: a dry cell four above the stalk base under a 519 three
    // above it means the run is floating out of the water.
    if num2 > num + 4
        && cell(world, x, num + 4).is_some_and(|t| t.liquid == 0)
        && cell(world, x, num + 3).is_some_and(|t| t.kind == 519)
    {
        flag = true;
    }
    if flag {
        // `:58874-58890`: the kill sweep — every 519 from four above the
        // lowest stalk cell down to the ground dies and reframes.
        let mut num6 = num3;
        if num < num3 {
            num6 = num;
        }
        for i in (num6 - 4)..=num2 {
            if cell(world, x, i).is_some_and(|t| t.active() && t.kind == 519) {
                // W4-g83: the cascade rides the caller's ACTIVE genRand
                // stream (the growth tick's UpdateWorldGen).
                if let Some(kill) = crate::edit::kill_tile(world, x, i, false, rng) {
                    if let Some(sink) = kills.as_mut() {
                        sink.kill(world, rng, kill);
                    }
                }
                // `SquareTileFrame(x, i)` (`:59488`, `:81694-81705`): the 3×3
                // walk dispatches its 519 cells to `CheckCatTail`
                // (`TileFrameImportant` case 519, `:86480-86481`); the
                // cosmetic-only `reframe_tiles_area` skipped frame-important
                // tiles and made this a no-op (c3046).
                square_tile_frame_runtime(world, x, i, true, rng, super::reborrow_sink(&mut kills));
            }
        }
    } else {
        // `:58891-58928`: the frame-row writeback over the stalk run.
        if cell(world, x, num).is_some_and(|t| i32::from(t.frame_y) == num4) {
            return;
        }
        for k in num..num2 {
            if cell(world, x, k).is_some_and(|t| t.active() && t.kind == 519) {
                if let Some(t) = world.tile_mut(x, k) {
                    t.frame_y = num4 as i16;
                }
            }
        }
    }
}

/// `WorldGen.GrowCatTail` (`WorldGen.cs:59569-59680`): one growth step of a
/// water-column cattail — the bottom cell's `frameX` advances 0 → 18 →
/// `18 * Next(2, 5)` and then the tip chain (90 → 108/126..162) which spawns
/// the next 519 cell above with the matching paired frame, so the stalk gains
/// one tile per successful tip step.
pub fn grow_cat_tail(
    world: &mut World,
    x: i32,
    j: i32,
    rng: &mut UnifiedRandom,
    mut kills: Option<&mut dyn crate::growth::GrowthSink>,
) {
    let max_y = world.height as i32 - 50;
    let mut num = j;
    // `:59575-59579`: up through the liquid.
    while num > 50 && cell(world, x, num).is_some_and(|t| t.liquid > 0) {
        num -= 1;
    }
    // `:59582-59584`: down to the ground.
    let mut i = num + 1;
    while i < max_y
        && !cell(world, x, i).is_some_and(|t| {
            t.active()
                && crate::tiledata::TILE_SOLID.has(t.kind)
                && !crate::tiledata::TILE_SOLID_TOP.has(t.kind)
        })
    {
        i += 1;
    }
    num = i - 1;
    // `:59586-59590`: back down to the stalk's own bottom cell.
    while cell(world, x, num).is_some_and(|t| t.active() && t.kind == 519) {
        num -= 1;
    }
    num += 1;
    if !cell(world, x, num).is_some_and(|t| t.active() && t.kind == 519) {
        return;
    }
    // `:59595-59602`: a full tip (frameX 90) with a cuttable tile above it
    // clears that tile first.
    if cell(world, x, num).is_some_and(|t| t.frame_x == 90)
        && cell(world, x, num - 1).is_some_and(|t| t.active() && crate::tileobject::tile_cut(t.kind))
    {
        // W4-g83: the cascade rides the caller's ACTIVE genRand stream.
        // C# `KillTile(x, num - 1)` drops with `noItem = false` (`:59597`):
        // the record goes to the caller's growth-kill sink (c28163).
        if let Some(kill) = crate::edit::kill_tile(world, x, num - 1, false, rng) {
            if let Some(sink) = kills.as_mut() {
                sink.kill(world, rng, kill);
            }
        }
    }
    if cell(world, x, num - 1).is_some_and(|t| t.active()) {
        return;
    }
    let frame_x = cell(world, x, num).map(|t| t.frame_x).unwrap_or(0);
    let frame_y = cell(world, x, num).map(|t| t.frame_y).unwrap_or(0);
    let paint = cell(world, x, num).map(|t| t.paint()).unwrap_or(0);
    let glow = cell(world, x, num).is_some_and(|t| t.fullbright_block());
    let echo = world.invisible_block(x, num);
    // `:59625`/`:59645`/`:59658`/`:59671`: the new
    // cell above inherits the base cell's paint + Echo/Glow coating
    // (`Tile.CopyPaintAndCoating`, `Tile.cs:867-872`) and drops any stale
    // half-brick/slope left in the emptied cell.
    let place_above = |world: &mut World, frame_x_above: i16| {
        if let Some(t) = world.tile_mut(x, num - 1) {
            t.flags |= FLAG_ACTIVE;
            t.kind = 519;
            t.frame_x = frame_x_above;
            t.frame_y = frame_y;
            t.flags &= !crate::tile::FLAG_HALF_BRICK;
            t.set_slope(0);
            t.set_paint(paint);
            if glow {
                t.flags |= crate::tile::FLAG_FULLBRIGHT;
            } else {
                t.flags &= !crate::tile::FLAG_FULLBRIGHT;
            }
        }
        world.set_invisible_block(x, num - 1, echo);
    };
    if frame_x == 0 {
        // `:59607-59615`: the first segment.
        if let Some(t) = world.tile_mut(x, num) {
            t.frame_x = 18;
        }
        square_tile_frame_runtime(world, x, num, true, rng, super::reborrow_sink(&mut kills));
    } else if frame_x == 18 {
        // `:59616-59631`: the stalk grows its paired tip cell above.
        let len = 18 * rng.next_range(2, 5) as i16;
        if let Some(t) = world.tile_mut(x, num) {
            t.frame_x = len;
        }
        place_above(world, 90);
        square_tile_frame_runtime(world, x, num, true, rng, super::reborrow_sink(&mut kills));
    } else if frame_x == 90 {
        // `:59632-59674`: the tip arms — the submerged arm takes the 108 tip,
        // the dry arm dies at `Next(3)` or takes a 126/144/162 tip with its
        // 180/198/216 partner.
        if cell(world, x, num - 1).is_some_and(|t| t.liquid == 0) {
            let wet_below = cell(world, x, num).is_some_and(|t| t.liquid > 0)
                || cell(world, x, num + 1).is_some_and(|t| t.liquid > 0)
                || cell(world, x, num + 2).is_some_and(|t| t.liquid > 0);
            if !cell(world, x, num - 2).is_some_and(|t| t.active()) && wet_below && rng.next_max(3) == 0
            {
                if let Some(t) = world.tile_mut(x, num) {
                    t.frame_x = 108;
                }
                place_above(world, 90);
                // `SquareTileFrame(x, num)` (`:59646`).
                square_tile_frame_runtime(world, x, num, true, rng, super::reborrow_sink(&mut kills));
            } else {
                let pick = rng.next_max(3) as i16;
                if let Some(t) = world.tile_mut(x, num) {
                    t.frame_x = 126 + pick * 18;
                }
                place_above(world, 180 + pick * 18);
                // `SquareTileFrame(x, num)` (`:59659`).
                square_tile_frame_runtime(world, x, num, true, rng, super::reborrow_sink(&mut kills));
            }
        } else {
            if let Some(t) = world.tile_mut(x, num) {
                t.frame_x = 108;
            }
            place_above(world, 90);
            // `SquareTileFrame(x, num)` (`:59672`).
            square_tile_frame_runtime(world, x, num, true, rng, super::reborrow_sink(&mut kills));
        }
    }
    // `:59675`: the final reframe of the cell pair, `resetFrame: false`,
    // still dispatching the 519 `CheckCatTail` (`:86480-86481`).
    square_tile_frame_runtime(world, x, num - 1, false, rng, super::reborrow_sink(&mut kills));
}

/// `WorldGen.PlaceUnderwaterPlant` (`WorldGen.cs:59113-59131`) at its
/// `PlaceTile` call site (`:60246`): the guarded underwater-plant write — the
/// `CanUnderwaterPlantGrowHere` gate, the floor's slope/half-brick clear, the
/// floor's paint/coating copy (`Tile.BlockColorAndCoating` → `UseBlockColors`),
/// the active/frame-0 write and the `SquareTileFrame(x, y)` tail (tiles only),
/// whose frame-important dispatch (`TileFrameImportant` case 549,
/// `:86483-86485`) re-rolls the 549 `frameX` columns on the caller's `rng`.
pub(crate) fn place_underwater_plant_runtime(
    world: &mut World,
    kind: u16,
    x: i32,
    y: i32,
    rng: &mut UnifiedRandom,
) {
    place_underwater_plant_runtime_sink(world, kind, x, y, rng, None);
}

fn place_underwater_plant_runtime_sink(
    world: &mut World,
    kind: u16,
    x: i32,
    y: i32,
    rng: &mut UnifiedRandom,
    mut kills: Option<&mut dyn crate::growth::GrowthSink>,
) {
    if !crate::vine_checks::can_underwater_plant_grow_here(world, kind, x, y, false) {
        return;
    }
    let paint = cell(world, x, y + 1).map(|t| t.paint()).unwrap_or(0);
    let glow = cell(world, x, y + 1).is_some_and(|t| t.fullbright_block());
    let echo = world.invisible_block(x, y + 1);
    if let Some(below) = world.tile_mut(x, y + 1) {
        below.set_slope(0);
        below.flags &= !crate::tile::FLAG_HALF_BRICK;
    }
    if let Some(t) = world.tile_mut(x, y) {
        t.flags |= FLAG_ACTIVE;
        t.kind = kind;
        t.frame_x = 0;
        t.frame_y = 0;
        t.set_slope(0);
        t.flags &= !crate::tile::FLAG_HALF_BRICK;
        t.set_paint(paint);
        if glow {
            t.flags |= crate::tile::FLAG_FULLBRIGHT;
        } else {
            t.flags &= !crate::tile::FLAG_FULLBRIGHT;
        }
    }
    world.set_invisible_block(x, y, echo);
    // `PlaceUnderwaterPlant` ends with `SquareTileFrame(x, y)` (`:59129`) and
    // the `PlaceTile(549)` call site (`:60246`) then falls through to the
    // common active tail's second `SquareTileFrame(i, j)` (`:60852-60858`).
    // Each `SquareTileFrame` (`:81694-81705`) walks the full 3×3 and dispatches
    // EVERY frame-important cell (`TileFrameImportant` `:82862-82868`/`:86473+`:
    // 549 `CheckUnderwaterPlant` `:86483-86485` -> `:59170-59219` re-rolling
    // the centre `Next(7,13)*18` / stalk `Next(1,8)*18`, 519 `CheckCatTail`,
    // 227 `CheckDye`, ...) on the caller's `genRand` (`rng`); the two passes
    // are C# `SquareTileFrame` x2 (c28195/c28196). The manual 549-only loop +
    // cosmetic-only `reframe_tiles_area` skipped the other important
    // neighbours. The `CheckUnderwaterPlant` kills (`:59174`/`:59179`) ride
    // the caller's growth-kill sink (c28163).
    square_tile_frame_runtime(world, x, y, true, rng, super::reborrow_sink(&mut kills));
    square_tile_frame_runtime(world, x, y, true, rng, super::reborrow_sink(&mut kills));
}

/// `WorldGen.GrowCheckSeaweed` (`WorldGen.cs:59512-59567`): the seaweed (549)
/// on sand. Out of water (`liquid < 200` on the cell or the one above) a stand
/// dies at `genRand.Next(2)`; in water the arm stands down on an occupied or
/// over-dense neighbourhood (the 9×13 box's 30-cap) and otherwise places the
/// next 549 above when the water below the surface is deep enough
/// (`k - y < 17 - Next(20)`).
pub fn grow_check_seaweed(
    world: &mut World,
    x: i32,
    y: i32,
    rng: &mut UnifiedRandom,
    mut kills: Option<&mut dyn crate::growth::GrowthSink>,
) {
    let Some(here) = cell(world, x, y) else { return };
    if (here.kind == 549 && here.liquid < 200)
        || cell(world, x, y - 1).is_some_and(|t| t.liquid < 200)
    {
        // `:59519-59529`: the dry-out kill — the cascade's framing dispatch
        // (incl. the neighbouring seaweed tips' re-rolls) rides the SAME
        // active genRand stream (W4-g83 contract §2). C# `KillTile(x, y)`
        // drops with `noItem = false` (`:59523`): the record goes to the
        // caller's growth-kill sink (c28165/c28166/c28167).
        if here.active() && here.kind == 549 && rng.next_max(2) == 0 {
            if let Some(kill) = crate::edit::kill_tile(world, x, y, false, rng) {
                if let Some(sink) = kills.as_mut() {
                    sink.kill(world, rng, kill);
                }
            }
        }
        return;
    }
    // `:59532`: `if (y-1.active || y-2.active || genRand.Next(1) != 0 ||
    // y-2.liquid != 255 || y-3.liquid != 255) return;` — the `||` short-circuit
    // means `Next(1)` is NOT drawn when a cell above is occupied (C2-12).
    let blocked = cell(world, x, y - 1).is_some_and(|t| t.active())
        || cell(world, x, y - 2).is_some_and(|t| t.active());
    if blocked
        || rng.next_max(1) != 0
        || !cell(world, x, y - 2).is_some_and(|t| t.liquid == 255)
        || !cell(world, x, y - 3).is_some_and(|t| t.liquid == 255)
    {
        return;
    }
    // `:59536-59553`: the 9×13 density box's 30-cap.
    let mut count = 0;
    for i in (x - 4)..=(x + 4) {
        for j in y..=(y + 12) {
            if cell(world, i, j).is_some_and(|t| t.active() && t.kind == 549) {
                count += 1;
                if count > 30 {
                    return;
                }
            }
        }
    }
    // `:59554-59557`: the depth to the sea floor.
    let max_y = world.height as i32 - 50;
    let mut k = y;
    while k < max_y && !crate::edit::solid_tile(world, x, k) {
        k += 1;
    }
    // `:59558-59565`: the `17 - Next(20)` window and the write.
    if k - y < 17 - rng.next_max(20) {
        // `PlaceTile(x, y - 1, 549, mute: true)` (`:59560`) → the 549 arm
        // (`:60246`) → `PlaceUnderwaterPlant`, NOT a bare field poke: the
        // gate + the `Clear(Tile|TilePaint|Slope)` of the seat the prior
        // version skipped (leaving stale frames/paint/slope on the empty cell).
        place_underwater_plant_runtime_sink(world, 549, x, y - 1, rng, kills);
    }
}

/// `WorldGen.GrowWeb` (`WorldGen.cs:74909-74946`): the dungeon web (51) — one
/// `Next(10)` per pick, then a `Next(2, 4)` radius whose box must touch a
/// solid, or on the `notTheBees` + `forTheWorthy` + no-anniversary seed
/// combination any non-62 dungeon wall (`:74930-74933`); an inactive cell
/// becomes a web and reframes.
pub(super) fn grow_web(
    world: &mut World,
    i: i32,
    j: i32,
    rng: &mut UnifiedRandom,
    mut sink: Option<&mut dyn crate::growth::GrowthSink>,
) {
    if rng.next_max(10) != 0 {
        return;
    }
    let num = rng.next_range(2, 4);
    let bee_worthy = world
        .seeds
        .not_the_bees_and_for_the_worthy_no_celebration();
    let mut flag = false;
    'outer: for k in (i - num)..=(i + num) {
        for l in (j - num)..=(j + num) {
            if crate::edit::solid_tile(world, k, l) {
                flag = true;
                break 'outer;
            }
            // `:74930-74933`: the bees+worthy box test accepts any cell whose
            // wall is not the dungeon's 62 (no solid neighbour required).
            if bee_worthy && world.tile(k, l).is_some_and(|t| t.wall != 62) {
                flag = true;
                break 'outer;
            }
        }
    }
    if flag && !world.tile(i, j).is_some_and(|t| t.active()) {
        // `PlaceTile(i, j, 51, mute: true)` (`:74939`): the inactive-seat
        // pre-arm `Clear(Tile | TilePaint | Slope)` (`:60070-60073`,
        // `Tile.cs:744-790`) wipes the stale frames/paint/coating/half-brick/
        // slope before the default-arm write (`:60831-60833`: active, type
        // 51). The liquid veto (`:60065` lists 51) is already enforced by
        // the `wall == 62 && liquid == 0` dispatcher gate.
        if let Some(t) = world.tile_mut(i, j) {
            t.kind = 0;
            t.frame_x = 0;
            t.frame_y = 0;
            t.set_paint(0);
            t.flags &= !(crate::tile::FLAG_FULLBRIGHT | crate::tile::FLAG_HALF_BRICK);
            t.set_slope(0);
        }
        world.set_invisible_block(i, j, false);
        if let Some(t) = world.tile_mut(i, j) {
            t.kind = 51;
            t.flags |= FLAG_ACTIVE;
        }
        // `SquareTileFrame(i, j)` (`:60858`, `:81694-81705`): the full 3×3
        // walk — frame-important neighbours dispatch their checks and the
        // non-important ring re-frames; the centre cell runs
        // `TileFrame(i, j, resetFrame: true)` (`:81700`), drawing the FIRST
        // `genRand.Next(0, 3)` reset roll (`:83215-83223`). The `GrowWeb`
        // tail then calls `TileFrame(i, j, resetFrame: true)` again
        // (`:74940`), consuming a SECOND roll on the same `genRand` stream.
        square_tile_frame_runtime(world, i, j, true, rng, super::reborrow_sink(&mut sink));
        tile_frame_single(world, i, j, rng);
    }
}

/// The kinds a dye plant may grow over or under (`WorldGen.plantDye`
/// free-above gates `:72066`/`:72150` and `PlaceDye`'s free-side list
/// `:54539`/`:54550`): the
/// grass 3, the web 51, the flower vines 697/703, the lily 61, the jungle
/// flower 73, the flower 74 and the mushroom 184.
const DYE_FREE_SIDES: [u16; 8] = [3, 51, 697, 703, 61, 73, 74, 184];

/// `WorldGen.PlaceDye` (`WorldGen.cs:54530-54606`): the dye plant (227) write
/// with its `frameX = 34 * style` layout. The seat rules are per style: 7
/// hangs below a solid with a free cell below; 6 sits on the mushroom grass
/// 80 between two free cells; 5 needs a full water cell over the solid; 8-11
/// take any dry solid floor; 3/4 need an open (wall == 0) cell; the rest any
/// dry solid floor. Returns whether the write happened.
pub fn place_dye(world: &mut World, x: i32, y: i32, style: i32) -> bool {
    let Some(here) = cell(world, x, y) else { return false };
    let Some(below) = cell(world, x, y + 1) else { return false };
    let Some(above) = cell(world, x, y - 1) else { return false };
    let free = |t: &crate::tile::Tile| !t.active() || DYE_FREE_SIDES.contains(&t.kind);
    let mut flag = false;
    if style == 7 {
        if !free(&below) {
            return false;
        }
        if crate::edit::solid_tile(world, x, y - 1) && !below.active() {
            flag = true;
        }
    } else {
        if !free(&above) {
            return false;
        }
        if style == 6 {
            if below.active()
                && !below.inactive()
                && below.kind == 80
                && !cell(world, x - 1, y + 1).is_some_and(|t| t.active())
                && !cell(world, x + 1, y + 1).is_some_and(|t| t.active())
            {
                flag = true;
            }
        } else if crate::edit::solid_tile(world, x, y + 1) && !above.active() {
            match style {
                // `:54565-54570`: the water style needs full, non-lava/honey/
                // shimmer liquid in the plant's own cell.
                5 => {
                    flag = here.liquid == 255
                        && here.liquid_kind() == crate::tile::LiquidKind::Water;
                }
                // `:54571-54576`: the exotic styles take any dry floor.
                8 | 9 | 10 | 11 => flag = true,
                _ => {
                    if here.liquid != 0 {
                        // `:54578-54581`: the liquid break.
                    } else if style == 3 || style == 4 {
                        if here.wall == 0 {
                            flag = true;
                        }
                    } else {
                        flag = true;
                    }
                }
            }
        }
    }
    if !flag {
        return false;
    }
    // `:54597-54605`: the write — active, no half brick/slope, `frameY` 0 and
    // the style column `34 * style`.
    if let Some(t) = world.tile_mut(x, y) {
        t.kind = 227;
        t.flags |= FLAG_ACTIVE;
        t.flags &= !crate::tile::FLAG_HALF_BRICK;
        t.set_slope(0);
        t.frame_y = 0;
        t.frame_x = (34 * style) as i16;
    }
    true
}

/// `WorldGen.PlaceTile(i, j, 227, mute: true, style: style)` at the
/// `plantDye` call sites (`:72092`/`:72099`/`:72103`/... `:72221`): the
/// inactive-seat pre-arm `Clear(Tile | TilePaint | Slope)` (`:60070-60073`,
/// `Tile.cs:744-790`), the `PlaceDye` write (case 227, `:60639-60642` /
/// `:54530-54606`), the case-227 `SquareTileFrame(i, j)` (`:60641`,
/// unconditional after `PlaceDye`) and the common active tail
/// `SquareTileFrame(i, j)` (`:60852-60859`). Both `SquareTileFrame`s walk the
/// 3×3 and dispatch its frame-important 227 cells to `CheckDye`
/// (`TileFrameImportant` case 227, `:86753-86755`; `CheckDye` `:54336-54359`),
/// which the direct `place_dye` call skipped (c3049).
fn place_dye_tile(
    world: &mut World,
    x: i32,
    y: i32,
    style: i32,
    rng: &mut UnifiedRandom,
    mut sink: Option<&mut dyn crate::growth::GrowthSink>,
) -> bool {
    let Some(prev) = cell(world, x, y) else {
        return false;
    };
    if !prev.active() {
        // `:60070-60073` `Clear(TileDataType.Tile | TilePaint | Slope)`:
        // type = 0, frames 0, paint/coating clear, slope/half-brick clear.
        if let Some(t) = world.tile_mut(x, y) {
            t.kind = 0;
            t.frame_x = 0;
            t.frame_y = 0;
            t.set_paint(0);
            t.flags &= !(crate::tile::FLAG_FULLBRIGHT | crate::tile::FLAG_HALF_BRICK);
            t.set_slope(0);
        }
        world.set_invisible_block(x, y, false);
    }
    let placed = place_dye(world, x, y, style);
    // `:60641` — the case arm frames unconditionally (even on a refusal).
    square_tile_frame_runtime(world, x, y, true, rng, super::reborrow_sink(&mut sink));
    // `:60852-60858` — the common tail frames again while the cell is active.
    if world.tile(x, y).is_some_and(|t| t.active()) {
        square_tile_frame_runtime(world, x, y, true, rng, super::reborrow_sink(&mut sink));
    }
    placed
}

/// `WorldGen.TryGrowingAbigailsFlower` (`WorldGen.cs:73869-73894`): the
/// tombstone arm of `UpdateWorld` (`:72868-72871`). One `Main.rand.Next(30)`
/// gates it, then one or two spots are drawn in the 20x20 box around the grave
/// (`Math.Max(10, i - 10) .. Math.Min(maxTilesX - 10, i + 10)`, the same shape
/// on `j`) and the first one with valid Abigail ground, no flower within
/// `120` tiles and a successful `PlaceTile(624)` takes the flower. A Don't
/// Starve world rolls twice (`Main.dontStarveWorld`).
///
/// Deviation: the C# mixes `Main.rand` (the gate) with `WorldGen.genRand` (the
/// two spot draws); the port's single `rng` stream feeds both, like every other
/// growth arm (ANALYSIS, M5-SPREAD-1).
pub(super) fn try_growing_abigails_flower(
    world: &mut World,
    i: i32,
    j: i32,
    rng: &mut UnifiedRandom,
    mut sink: Option<&mut dyn crate::growth::GrowthSink>,
) -> bool {
    if rng.next_max(30) != 0 {
        return false;
    }
    let rolls = if world.seeds.contains(crate::seeds::SeedFlags::DONT_STARVE) {
        2
    } else {
        1
    };
    let max_x = world.width - 10;
    let max_y = world.height - 10;
    for _ in 0..rolls {
        let lo_x = (i - 10).max(10);
        let hi_x = (i + 10).min(max_x);
        let lo_y = (j - 10).max(10);
        let hi_y = (j + 10).min(max_y);
        // A05-0175 / `UnifiedRandom.cs:121-133`: `genRand.Next(min, max)` with
        // `min == max` still draws one `Sample()` and returns `min` (only
        // `min > max` throws in C#, a box needing a world narrower than the
        // 10-tile clamp). So a collapsed box still draws both rolls and tries
        // the `min` spot.
        if hi_x < lo_x || hi_y < lo_y {
            return false;
        }
        let nx = rng.next_range(lo_x, hi_x);
        let ny = rng.next_range(lo_y, hi_y);
        if has_valid_ground_for_abigails_flower_below_spot(world, nx, ny)
            && no_nearby_abigails_flower(world, nx, ny)
            && crate::edit::place_tile_with_entities(world, nx, ny, 624, true, rng, false)
        {
            // `PlaceTile(624, mute: true)` (`:73884`) writes the flower through
            // the 624/700 arm (`:60080-60091`, active + frame 0/0) and then
            // runs the common active tail `SquareTileFrame(i, j)`
            // (`:60852-60858`, `:81694-81705`): the full 3×3 walk dispatching
            // the centre 624 `Check1x1` (`:45675-45696`) and every
            // frame-important ring neighbour's `Check*` on the caller's
            // `genRand` (`rng`). The old `place_tile` legacy stream + radius-2
            // cosmetic reframe was a 5×5 cosmetic-only pass (c28204).
            square_tile_frame_runtime(world, nx, ny, true, rng, super::reborrow_sink(&mut sink));
            return true;
        }
    }
    false
}

/// `WorldGen.HasValidGroundForAbigailsFlowerBelowSpot`
/// (`WorldGen.cs:73846-73867`): the spot is in-world with a 2-tile margin, the
/// tile below is active, its type is the mushroom grass 70, the ash grass 633
/// or a `Conversion.Grass` member, and that tile is solid allowing a bottom
/// slope.
///
/// `pub(crate)`: the `num == 624 || num == 700` arm of `PlaceTile`
/// (`WorldGen.cs:60080-60091`) writes only when this passes, so `edit::place`
/// reuses it instead of duplicating the test.
pub(crate) fn has_valid_ground_for_abigails_flower_below_spot(
    world: &World,
    x: i32,
    y: i32,
) -> bool {
    // `WorldGen.InWorld(x, y, 2)` (`WorldGen.cs:3106-3115`).
    if x < 2 || x > world.width - 3 || y < 2 || y > world.height - 3 {
        return false;
    }
    let Some(below) = world.tile(x, y + 1) else {
        return false;
    };
    if !below.active() {
        return false;
    }
    if !(below.kind == 70 || below.kind == 633 || crate::tiledata::SET_GRASS.has(below.kind)) {
        return false;
    }
    crate::edit::solid_tile_allow_bottom_slope(world, x, y + 1)
}

/// `WorldGen.NoNearbyAbigailsFlower` (`WorldGen.cs:73896-73914`): no active
/// flower 624 in the `120`-tile box, clamped to the world's `10`-tile margin.
fn no_nearby_abigails_flower(world: &World, i: i32, j: i32) -> bool {
    // `Utils.Clamp` (`Utils.cs`) tests `value > max` first and `value < min`
    // second, so on a sub-21-tile world (`max < min`) it returns an inverted
    // box without panicking; the inclusive loop then runs zero times (C1083).
    let cs_clamp = |value: i32, min: i32, max: i32| {
        if value > max {
            max
        } else if value < min {
            min
        } else {
            value
        }
    };
    let max_x = world.width - 11;
    let max_y = world.height - 11;
    let lo_x = cs_clamp(i - 120, 10, max_x);
    let hi_x = cs_clamp(i + 120, 10, max_x);
    let lo_y = cs_clamp(j - 120, 10, max_y);
    let hi_y = cs_clamp(j + 120, 10, max_y);
    if hi_x < lo_x || hi_y < lo_y {
        return true;
    }
    for x in lo_x..=hi_x {
        for y in lo_y..=hi_y {
            if world.tile(x, y).is_some_and(|t| t.active() && t.kind == 624) {
                return false;
            }
        }
    }
    true
}

/// `WorldGen.plantDye` (`WorldGen.cs:72054-72223`): the dye-plant (227) sprout
/// on an `nactive` cell inside the 95-tile margins. Three passes — the surface
/// band (`j < worldSurface`), the underground band
/// (`worldSurface <= j < UnderworldLayer`) and the hanging style 7 below an
/// empty dirt cell. Each pass first refuses when the ±`num` box already holds
/// a 227 of its own family (the `frameX < 272` normal / `>= 272` exotic split)
/// and then dispatches on the soil kind to a style (2 dirt/109, 60 jungle,
/// 53 sand in full water, 80 mushroom grass, 0/1/59 dirt/stone/clay, the
/// full-water 5, the exotic `Next(8, 12)`).
///
/// a03-G5-6 deviation: the C# picks `genRand` for the exotic arm's
/// `Next(8, 12)` (`:72092`/`:72171`) and `isGeneratingOrLoadingWorld ? genRand
/// : Main.rand` (`:72056`) for the normal `Next(4)`/`Next(2)` rolls; the port
/// feeds every draw of this runtime tick from the one caller stream, exactly
/// like the Abigail gate above (ANALYSIS, M5-SPREAD-1).
pub fn plant_dye(world: &mut World, i: i32, j: i32, exotic: bool, rng: &mut UnifiedRandom) {
    plant_dye_sink(world, i, j, exotic, rng, None);
}

/// [`plant_dye`] with the growth-kill sink threaded: the `PlaceDye` 3×3
/// reframes hand their `CheckDye`/`KillTile` records to the caller's sink
/// instead of discarding them (A05-0098).
pub(super) fn plant_dye_sink(
    world: &mut World,
    i: i32,
    j: i32,
    exotic: bool,
    rng: &mut UnifiedRandom,
    mut sink: Option<&mut dyn crate::growth::GrowthSink>,
) {
    let Some(here) = cell(world, i, j) else { return };
    if !here.active() || i < 95 || i > world.width - 95 || j < 95 || j > world.height - 95 {
        return;
    }
    let num = if exotic { 240 } else { 90 };
    let water_above_full = cell(world, i, j - 1).is_some_and(|t| t.liquid == 255)
        && cell(world, i, j - 2).is_some_and(|t| t.liquid == 255);
    // `:72066`/`:72150`: the free-above gate shared by both bands — only the
    // plant kinds C# frees (3/51/61/73/74/184); the
    // echo replicas 697/703 are NOT in this gate (they stay in
    // `DYE_FREE_SIDES`, which mirrors the separate `PlaceDye` list).
    let free_above = |world: &World| {
        cell(world, i, j - 1).is_some_and(|t| {
            !t.active() || matches!(t.kind, 3 | 51 | 61 | 73 | 74 | 184)
        })
    };
    // The band 1 arm (`:72066-72145`): `j < worldSurface || remixWorldGen`
    // — the remix bypass lets the surface arm run at any depth (W4-d105
    // doc-sweep: the remix half was missing; the gen-time twin
    // `worldgen::surface::plant_dye` carries it).
    let remix = world.seeds.contains(crate::seeds::SeedFlags::REMIX);
    if ((j as f64) < world.world_surface || remix) && free_above(world) {
        if dye_density_blocked(world, i, j, num, exotic) {
            return;
        }
        if exotic {
            // `:72082-72094`: the grass/moss/dirt arm behind the lava/honey
            // veto.
            let mut ok = crate::tiledata::SET_GRASS.has(here.kind)
                || crate::tiledata::SET_CONVERSION_MOSS.has(here.kind)
                || here.kind == 0;
            if let Some(t) = cell(world, i, j - 1) {
                // `:72086-72089`: the veto is `liquid > 0 && (lava() ||
                // honey())` — water and shimmer pass (W4-d105 doc-sweep:
                // the prior `!= Water` also vetoed shimmer).
                if t.liquid > 0
                    && matches!(
                        t.liquid_kind(),
                        crate::tile::LiquidKind::Lava | crate::tile::LiquidKind::Honey
                    )
                {
                    ok = false;
                }
            }
            if ok {
                let style = rng.next_range(8, 12);
                place_dye_tile(world, i, j - 1, style, rng, super::reborrow_sink(&mut sink));
            }
        } else if here.kind == 2 || here.kind == 109 {
            // `:72095-72105`: the dirt/grass pair rolls 3 or 4.
            let style = if rng.next_max(4) == 0 { 4 } else { 3 };
            place_dye_tile(world, i, j - 1, style, rng, super::reborrow_sink(&mut sink));
        } else if here.kind == 60 {
            // `:72106-72116`: the jungle grass rolls 2 or 4.
            let style = if rng.next_max(2) == 0 { 2 } else { 4 };
            place_dye_tile(world, i, j - 1, style, rng, super::reborrow_sink(&mut sink));
        } else if here.kind == 53 && water_above_full {
            // `:72117-72120`: the sand arm's water style.
            place_dye_tile(world, i, j - 1, 2, rng, super::reborrow_sink(&mut sink));
        } else if here.kind == 80
            && !cell(world, i - 1, j - 1).is_some_and(|t| t.active())
            && !cell(world, i + 1, j - 1).is_some_and(|t| t.active())
        {
            // `:72121-72144`: the mushroom grass arm and its 11×21 evil box.
            let mut ok = true;
            for m in (i - 5)..=(i + 5) {
                for n in (j - 5)..=(j + 15) {
                    if cell(world, m, n).is_some_and(|t| t.active() && matches!(t.kind, 112 | 234)) {
                        ok = false;
                    }
                }
            }
            if ok {
                place_dye_tile(world, i, j - 1, 6, rng, super::reborrow_sink(&mut sink));
            }
        }
    }
    // `:72146-72149`: the underground band's gate —
    // `if (!(j >= worldSurface) && !remixWorldGen || j >= UnderworldLayer)
    // return;` i.e. the band runs only at/below the surface (or on remix)
    // and above the underworld layer. (W4-d105 doc-sweep: the remix half
    // was missing — the gen-time twin carries it.)
    if ((j as f64) < world.world_surface && !remix) || j >= world.height - 200 {
        return;
    }
    if free_above(world) {
        if dye_density_blocked(world, i, j, num, exotic) {
            return;
        }
        if exotic {
            if crate::tiledata::SET_GRASS.has(here.kind)
                || crate::tiledata::SET_CONVERSION_MOSS.has(here.kind)
                || here.kind == 0
            {
                let style = rng.next_range(8, 12);
                place_dye_tile(world, i, j - 1, style, rng, super::reborrow_sink(&mut sink));
            }
        } else if here.kind == 60 {
            // `:72174-72188`: the jungle arm's 2 / 0 / 1 cascade.
            if rng.next_max(2) == 0 {
                place_dye_tile(world, i, j - 1, 2, rng, super::reborrow_sink(&mut sink));
            } else if rng.next_max(2) == 0 {
                place_dye_tile(world, i, j - 1, 0, rng, super::reborrow_sink(&mut sink));
            } else {
                place_dye_tile(world, i, j - 1, 1, rng, super::reborrow_sink(&mut sink));
            }
        } else if matches!(here.kind, 0 | 1 | 59) {
            // `:72189-72199`: the dirt/stone/clay arm rolls 0 or 1.
            let style = if rng.next_max(2) == 0 { 0 } else { 1 };
            place_dye_tile(world, i, j - 1, style, rng, super::reborrow_sink(&mut sink));
        } else if water_above_full {
            // `:72200-72203`: the full-water style.
            place_dye_tile(world, i, j - 1, 5, rng, super::reborrow_sink(&mut sink));
        }
    }
    // `:72205-72222`: the hanging pass — only below an empty cell, refused by
    // any 227 in the ±num box, writing style 7 under a kind-0 cell.
    if cell(world, i, j + 1).is_some_and(|t| t.active()) || exotic {
        return;
    }
    for m in (i - num)..(i + num) {
        for n in (j - num)..(j + num) {
            if cell(world, m, n).is_some_and(|t| t.active() && t.kind == 227) {
                return;
            }
        }
    }
    if here.kind == 0 {
        place_dye_tile(world, i, j + 1, 7, rng, super::reborrow_sink(&mut sink));
    }
}

/// The `plantDye` density scan (`WorldGen.cs:72068-72081`/`:72152-72165`): any 227 in the
/// `±num` box counts — the exotic pass matches the `frameX >= 272` styles and
/// the normal pass the `frameX < 272` ones.
fn dye_density_blocked(world: &World, i: i32, j: i32, num: i32, exotic: bool) -> bool {
    let min_i = (i - num).clamp(1, world.width - 2);
    let max_i = (i + num).clamp(1, world.width - 2);
    let min_j = (j - num).clamp(1, world.height - 2);
    let max_j = (j + num).clamp(1, world.height - 2);
    for k in min_i..max_i {
        for l in min_j..max_j {
            if cell(world, k, l).is_some_and(|t| {
                t.active()
                    && t.kind == 227
                    && (!exotic || t.frame_x >= 272)
                    && (exotic || t.frame_x < 272)
            }) {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::growth::test_fixtures::{put, world};
    use crate::growth::{update_world_overground_tile, update_world_underground_tile};
    use crate::tile::Tile;

    /// Sets a cell's wall (the wall-arm tests' natural/evil walls).
    fn set_wall(w: &mut World, x: i32, y: i32, wall: u16) {
        let i = w.index(x, y);
        w.tiles[i].wall = wall;
    }

    #[test]
    fn the_cat_tail_frame_row_follows_the_soil() {
        // `CheckCatTail`'s soil table (`:58797-58819`): the frame row is 0 on
        // dirt/grass (2/477), 18 on sand (53), 54 on the corrupt/crimson/hallow
        // grounds (199/234/662), 72 on the evil grass (23/112) and 90 on the
        // mushroom grass (70). A valid run writes the row into every stalk
        // cell's `frameY` (`:59494-59508`).
        for (soil, row) in [(2u16, 0i16), (53, 18), (199, 54), (234, 54), (23, 72), (70, 90)] {
            let mut w = world();
            w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
            w.frame_important[519] = true;
            // The water column: 195..=200, six deep, well inside the 8-tile
            // distance cap, with the stalk's only cell at 201 on the soil.
            for y in 195..=200 {
                let i = w.index(100, y);
                w.tiles[i].liquid = 200;
            }
            put(&mut w, 100, 202, soil, 0);
            put(&mut w, 100, 201, 519, 0);
            let i = w.index(100, 201);
            w.tiles[i].liquid = 200;
            // a03-G9-3: a NON-zero sentinel frameY so the soil-2 → row-0 case
            // also proves the writeback loop ran (a default 0 already equals
            // the expected row, and `:59494-59495` would early-return).
            w.tiles[i].frame_y = 0x7FFF;
            let mut rng = UnifiedRandom::new(7);
            check_cat_tail(&mut w, 100, 201, &mut rng, None);
            assert_eq!(
                w.tile(100, 201).map(|t| t.frame_y),
                Some(row),
                "soil {soil} writes frameY {row}"
            );
        }
    }

    #[test]
    fn the_cat_tail_grows_a_base_and_a_tip() {
        // `GrowCatTail` (`:59569-59680`): the base cell walks 0 → 18 →
        // `18 * Next(2, 5)` and spawns the paired 90 tip above, so the stalk
        // gains one cell per armed tip step; the base keeps a 36..=72 row (the
        // `CheckCatTail` frame agreement, `:58848-58863`).
        let mut w = world();
        w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        w.frame_important[519] = true;
        put(&mut w, 100, 202, 53, 0); // the sand ground
        put(&mut w, 100, 201, 519, 0); // the stalk's base
        for y in 196..=201 {
            let i = w.index(100, y);
            w.tiles[i].liquid = 200;
        }
        // A non-default colour + frameY on the base so the tip's
        // `CopyPaintAndCoating` / `frameY = tile[x, num].frameY` copies
        // (`:59622-59625`) are observable. The first `GrowCatTail` step's
        // `SquareTileFrame(x, num)` (`:59610`, `:81694-81705`) dispatches
        // `TileFrameImportant` case 519 -> `CheckCatTail` (`:86480-86481`),
        // whose soil-row writeback (`:59494-59508`) normalizes the base's
        // `frameY` from 22 to the sand row 18 before the tip copies it.
        let bi = w.index(100, 201);
        w.tiles[bi].set_paint(7);
        w.tiles[bi].frame_y = 22;
        let mut rng = UnifiedRandom::new(11);
        for _ in 0..4 {
            grow_cat_tail(&mut w, 100, 201, &mut rng, None);
        }
        let stalk: Vec<i16> = (190..=201)
            .filter(|&y| w.tile(100, y).is_some_and(|t| t.active() && t.kind == 519))
            .map(|y| w.tile(100, y).map(|t| t.frame_x).unwrap_or(0))
            .collect();
        assert!(stalk.len() >= 2, "the stalk gains a cell above the base");
        let base = w.tile(100, 201).map(|t| t.frame_x).unwrap_or(0);
        assert!(
            [36i16, 54, 72].contains(&base),
            "the base takes a 36/54/72 row, got {base}"
        );
        // The tip cell above the stalk: the `18 -> 18*Next(2,5)` arm
        // activates it with `frameX = 90`, the base's frameY and the copied
        // paint/coating (`:59616-59625`; every later call walks the tip).
        let top_y = (190..=201)
            .find(|&y| w.tile(100, y).is_some_and(|t| t.active() && t.kind == 519))
            .expect("a stalk cell");
        let top = w.tile(100, top_y).unwrap();
        assert_eq!(top.frame_x, 90, "the tip cell's frameX (`:59622`)");
        assert_eq!(
            top.frame_y, 18,
            "frameY copied from the base, normalized to the sand soil row 18 (`:59494-59508` via `:59610` -> `:86480-86481`)"
        );
        assert_eq!(top.paint(), 7, "CopyPaintAndCoating colour");
    }

    #[test]
    fn the_cat_tail_dies_out_of_water() {
        // `CheckCatTail` (`:59444-59451`): the cell just above the ground with
        // `liquid < 127` rolls `Next(4)` and an invalid run is killed whole
        // (`:59471-59490`) — a dry stalk never survives a long stream.
        let mut w = world();
        put(&mut w, 100, 202, 2, 0); // dry dirt
        put(&mut w, 100, 201, 519, 0); // the stalk
        let mut rng = UnifiedRandom::new(5);
        for _ in 0..64 {
            check_cat_tail(&mut w, 100, 201, &mut rng, None);
            if !w.tile(100, 201).is_some_and(|t| t.active() && t.kind == 519) {
                break;
            }
        }
        assert!(
            !w.tile(100, 201).is_some_and(|t| t.active() && t.kind == 519),
            "the dry stalk is killed"
        );
    }

    #[test]
    fn the_seaweed_grows_only_in_full_water() {
        // `GrowCheckSeaweed` (`:59512-59567`): the cell must sit in water
        // (`liquid >= 200`), the two cells above must be full water
        // (`liquid == 255`, `:59532`), the `Next(1)` gate always passes and
        // the write needs the `17 - Next(20)` depth window.
        let mut w = world();
        w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        w.frame_important[549] = true;
        put(&mut w, 100, 210, 53, 0); // the sand floor
        // The existing stalk cell at `y` (the C# caller passes a live 549):
        // `PlaceUnderwaterPlant`'s gate requires the cell BELOW the new plant
        // to be `nactive` and (sand || the same kind), so a bare water cell at
        // 209 would refuse the write (`:58561-58569`).
        put(&mut w, 100, 209, 549, 0);
        for y in 200..=209 {
            let i = w.index(100, y);
            w.tiles[i].liquid = 255;
        }
        let mut placed = false;
        for seed in 1..64u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            grow_check_seaweed(&mut w, 100, 209, &mut rng, None);
            if w.tile(100, 208).is_some_and(|t| t.active() && t.kind == 549) {
                placed = true;
                break;
            }
        }
        assert!(placed, "the seaweed grows above the sand in full water");

        // The same cell with a half-full water column: no write ever.
        let mut w2 = world();
        put(&mut w2, 100, 210, 53, 0);
        for y in 200..=209 {
            let i = w2.index(100, y);
            w2.tiles[i].liquid = 200;
        }
        for seed in 1..64u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            grow_check_seaweed(&mut w2, 100, 209, &mut rng, None);
            assert!(
                !w2.tile(100, 208).is_some_and(|t| t.active()),
                "no growth under a 200-level column"
            );
        }
    }

    #[test]
    fn the_seaweed_dies_out_of_water() {
        // `:59519-59529`: a 549 with `liquid < 200` on itself or the cell above
        // rolls `Next(2)` and dies.
        let mut w = world();
        w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        w.frame_important[549] = true;
        put(&mut w, 100, 210, 53, 0);
        put(&mut w, 100, 209, 549, 0);
        for seed in 1..64u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            grow_check_seaweed(&mut w, 100, 209, &mut rng, None);
            if !w.tile(100, 209).is_some_and(|t| t.active()) {
                break;
            }
        }
        assert!(
            !w.tile(100, 209).is_some_and(|t| t.active()),
            "the dry stand is killed"
        );
    }

    #[test]
    fn the_web_grows_on_a_dungeon_wall() {
        // `GrowWeb` (`:74088-74122`): `Next(10)` per pick, a `Next(2, 4)`
        // radius whose box must touch a solid, then the 51 write in the empty
        // cell. The dispatcher arm (`:73803-73806`) gates on wall 62 and no
        // liquid.
        let mut w = world();
        w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        for x in 98..=102 {
            put(&mut w, x, 208, 1, 0); // the solid floor inside `Next(2, 4)`
        }
        for x in 98..=102 {
            set_wall(&mut w, x, 205, 62);
        }
        let mut placed = false;
        for seed in 1..64u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            update_world_underground_tile(&mut w, 100, 205, 3, true, true, false, &mut rng);
            if w.tile(100, 205).is_some_and(|t| t.active() && t.kind == 51) {
                placed = true;
                break;
            }
        }
        assert!(placed, "the web fills an empty wall-62 cell");

        // Without the wall the arm never fires.
        let mut w2 = world();
        for x in 98..=102 {
            put(&mut w2, x, 208, 1, 0);
        }
        for seed in 1..64u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            update_world_underground_tile(&mut w2, 100, 205, 3, true, true, false, &mut rng);
            assert!(
                !w2.tile(100, 205).is_some_and(|t| t.active()),
                "no web without the 62 wall"
            );
        }
    }

    #[test]
    fn the_dye_plant_styles_follow_the_soil() {
        // `plantDye` band 1 (`:72066-72145`): the dirt/grass pair rolls style
        // 3 or 4 (`frameX` 102/136), the jungle grass style 2/4, the mushroom
        // grass 6; `PlaceDye` (`:54530-54606`) writes `frameX = 34 * style`.
        let mut w = world();
        w.world_surface = 250.0;
        put(&mut w, 100, 220, 2, 0);
        let mut seen = Vec::new();
        for k in 0..2048u64 {
            // The sweep spreads the seeds with the 64-bit golden ratio (the
            // FastRandom-era fixture kept; the i32 truncation preserves the
            // distinct low bits, so consecutive k still land on new styles).
            let seed = k.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let mut rng = UnifiedRandom::new(seed as i32);
            plant_dye(&mut w, 100, 220, false, &mut rng);
            let fx = w.tile(100, 219).map(|t| t.frame_x).unwrap_or(0);
            if !seen.contains(&fx) {
                seen.push(fx);
            }
            // clear the plant so the density scan stays quiet
            if let Some(t) = w.tile_mut(100, 219) {
                t.flags &= !FLAG_ACTIVE;
            }
        }
        seen.sort_unstable();
        assert!(
            seen.contains(&102) && seen.contains(&136),
            "the dirt pair takes both 3 (102) and 4 (136), saw {seen:?}"
        );

        // a03-G9-9: the band-1 pair is `type == 2 || type == 109` (`:72095`,
        // the `Next(4) == 0 ? 4 : 3` roll) — 109 is hallow grass. Type 0
        // (dirt) is NOT in that arm: it has no band-1 weed at all and only
        // reaches band 2's 0/1/59 arm below the surface.
        let mut w109 = world();
        w109.world_surface = 250.0;
        put(&mut w109, 100, 220, 109, 0);
        let mut hallow = Vec::new();
        for k in 0..2048u64 {
            let seed = k.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let mut rng = UnifiedRandom::new(seed as i32);
            plant_dye(&mut w109, 100, 220, false, &mut rng);
            hallow.push(w109.tile(100, 219).map(|t| t.frame_x).unwrap_or(0));
            if let Some(t) = w109.tile_mut(100, 219) {
                t.flags &= !FLAG_ACTIVE;
            }
        }
        assert!(
            hallow.contains(&102) && hallow.contains(&136),
            "hallow grass 109 rolls the same 3/4 pair, saw {hallow:?}"
        );
        let mut w0 = world();
        w0.world_surface = 250.0;
        put(&mut w0, 100, 220, 0, 0); // dirt above the surface
        for k in 0..512u64 {
            let seed = k.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let mut rng = UnifiedRandom::new(seed as i32);
            plant_dye(&mut w0, 100, 220, false, &mut rng);
            assert!(
                !w0.tile(100, 219).is_some_and(|t| t.active() && t.kind == 227),
                "dirt (0) has no band-1 weed (seed {k})"
            );
        }

        // The jungle grass 60 rolls style 2 or 4.
        let mut w2 = world();
        w2.world_surface = 250.0;
        put(&mut w2, 100, 220, 60, 0);
        let mut jungle = Vec::new();
        for k in 0..2048u64 {
            let seed = k.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let mut rng = UnifiedRandom::new(seed as i32);
            plant_dye(&mut w2, 100, 220, false, &mut rng);
            jungle.push(w2.tile(100, 219).map(|t| t.frame_x).unwrap_or(0));
            if let Some(t) = w2.tile_mut(100, 219) {
                t.flags &= !FLAG_ACTIVE;
            }
        }
        assert!(
            jungle.contains(&68) && jungle.contains(&136),
            "the jungle arm takes 2 (68) and 4 (136), saw {jungle:?}"
        );

        // The mushroom grass arm (`:72121-72144`) keys on tile type 80
        // (cactus): the `PlaceTile` tail's SquareTileFrame dispatches
        // `CheckCactus` (`:54116-54158`), whose ground test needs the cactus
        // base to stand on conversion sand (53) — otherwise the soil dies and
        // `CheckDye` takes the new plant with it.
        let mut w3 = world();
        w3.world_surface = 250.0;
        put(&mut w3, 100, 220, 80, 0);
        put(&mut w3, 100, 221, 53, 0); // sand ground under the cactus-80 soil
        let mut rng = UnifiedRandom::new(3);
        plant_dye(&mut w3, 100, 220, false, &mut rng);
        assert_eq!(
            w3.tile(100, 219).map(|t| (t.kind, t.frame_x)),
            Some((227, 204)),
            "the mushroom grass takes style 6"
        );
    }

    #[test]
    fn the_dye_plant_water_and_hanging_styles() {
        // `:72200-72203`: the underground band's full-water style 5 (170) for a
        // non-jungle soil over a solid, and `:72205-72222`: the hanging style 7
        // (238) written into the empty cell BELOW a kind-0 cell.
        let mut w = world();
        w.world_surface = 100.0; // the cell sits in the underground band
        put(&mut w, 100, 150, 53, 0); // sand
        put(&mut w, 100, 151, 1, 0); // the solid floor
        for y in 148..=149 {
            let i = w.index(100, y);
            w.tiles[i].liquid = 255;
        }
        let mut rng = UnifiedRandom::new(5);
        plant_dye(&mut w, 100, 150, false, &mut rng);
        assert_eq!(
            w.tile(100, 149).map(|t| (t.kind, t.frame_x)),
            Some((227, 170)),
            "the full-water cell takes style 5"
        );

        // The hanging pass: a kind-0 cell with a solid above and an empty cell
        // below.
        let mut w2 = world();
        w2.world_surface = 100.0;
        put(&mut w2, 100, 150, 0, 0); // the active dirt block the pick lands on
        // A solid above stands band 2's free-above gate down, so the hanging
        // pass is not blocked by the 227 band 2 would have written.
        put(&mut w2, 100, 149, 1, 0);
        let mut rng = UnifiedRandom::new(5);
        plant_dye(&mut w2, 100, 150, false, &mut rng);
        assert_eq!(
            w2.tile(100, 151).map(|t| (t.kind, t.frame_x)),
            Some((227, 238)),
            "the hanging style 7 lands below the dirt"
        );
    }

    #[test]
    fn the_dye_plant_exotic_styles() {
        // `:72082-72094`: the exotic arm takes `Next(8, 12)` (styles 8-11,
        // `frameX` 272..374) on grass/moss/dirt, and the density scan keeps the
        // two families apart (`frameX >= 272` counts as exotic).
        let mut w = world();
        w.world_surface = 250.0;
        put(&mut w, 100, 220, 2, 0);
        let mut rng = UnifiedRandom::new(9);
        plant_dye(&mut w, 100, 220, true, &mut rng);
        let fx = w.tile(100, 219).map(|t| t.frame_x).unwrap_or(0);
        assert!(
            (272..=374).contains(&fx) && fx % 34 == 0,
            "the exotic arm writes a 272..374 style column, got {fx}"
        );
        // The exotic density scan stops a second exotic plant in the box.
        let mut w2 = world();
        w2.world_surface = 250.0;
        put(&mut w2, 100, 220, 2, 0);
        put(&mut w2, 130, 219, 227, 272);
        let mut rng = UnifiedRandom::new(9);
        plant_dye(&mut w2, 100, 220, true, &mut rng);
        assert!(
            !w2.tile(100, 219).is_some_and(|t| t.active()),
            "the exotic density scan blocks the neighbour"
        );
    }

    /// W4-d105 doc-sweep: the remix bypass (`WorldGen.cs:72066` /
    /// `:72146`) — on a remix world the surface arm runs at any depth and
    /// the underground gate no longer refuses the above-surface band. The
    /// gen-time twin (`worldgen::surface::plant_dye`) already carried both
    /// halves; the runtime growth twin was missing them.
    #[test]
    fn w4_d105_the_runtime_dye_carries_the_remix_bypass() {
        // A grass cell BELOW the surface (j 220 > world_surface 100): on a
        // classic world band 1 refuses (j >= surface) and band 2's grass
        // dispatch has no grass arm — nothing plants. On remix, band 1's
        // `|| remixWorldGen` lets the grass pick run.
        let mut w = world();
        w.world_surface = 100.0;
        put(&mut w, 100, 220, 2, 0);
        let mut rng = UnifiedRandom::new(9);
        plant_dye(&mut w, 100, 220, false, &mut rng);
        assert!(
            !w.tile(100, 219).is_some_and(|t| t.active() && t.kind == 227),
            "classic: the below-surface grass cell plants nothing"
        );
        let mut w = world();
        w.world_surface = 100.0;
        w.seeds |= crate::seeds::SeedFlags::REMIX;
        put(&mut w, 100, 220, 2, 0);
        let mut rng = UnifiedRandom::new(9);
        plant_dye(&mut w, 100, 220, false, &mut rng);
        assert!(
            w.tile(100, 219).is_some_and(|t| t.active() && t.kind == 227),
            "remix: band 1 runs below the surface"
        );
        // The underground gate's remix half (`:72146`):
        // `(j < worldSurface && !remixWorldGen) || j >= UnderworldLayer`
        // returns before band 2. A stone cell (kind 1) belongs to no band-1
        // arm, so band 2's 0/1/59 arm is the only writer: classic returns at
        // the gate (nothing plants); remix must carry the `&& !remixWorldGen`
        // bypass to reach the arm (one Next(2) draw + a style 0/1 write).
        let mut classic = world();
        classic.world_surface = 250.0;
        put(&mut classic, 100, 170, 1, 0);
        let mut r1 = UnifiedRandom::new(9);
        plant_dye(&mut classic, 100, 170, false, &mut r1);
        assert!(
            !classic.tile(100, 169).is_some_and(|t| t.active() && t.kind == 227),
            "classic: the underground gate refuses the below-surface cell"
        );
        let mut remix = world();
        remix.world_surface = 250.0;
        remix.seeds |= crate::seeds::SeedFlags::REMIX;
        put(&mut remix, 100, 170, 1, 0);
        let mut r2 = UnifiedRandom::new(9);
        plant_dye(&mut remix, 100, 170, false, &mut r2);
        let fx = remix.tile(100, 169).map(|t| t.frame_x);
        assert!(
            matches!(fx, Some(0) | Some(34)),
            "remix: band 2's 0/1/59 arm plants through the bypass, got {fx:?}"
        );
    }

    /// W4-d105 doc-sweep: the exotic arm's liquid veto
    /// (`WorldGen.cs:72086-72089`) is `lava() || honey()` only — shimmer
    /// passes (the prior `!= Water` port also vetoed shimmer).
    #[test]
    fn w4_d105_the_exotic_veto_is_lava_and_honey_only() {
        use crate::tile::LiquidKind;
        // Shimmer above the grass cell: the exotic plant still lands.
        let mut w = world();
        w.world_surface = 250.0;
        put(&mut w, 100, 220, 2, 0);
        let i = w.index(100, 219);
        w.tiles[i].liquid = 100;
        w.tiles[i].set_liquid_kind(LiquidKind::Shimmer);
        let mut rng = UnifiedRandom::new(9);
        plant_dye(&mut w, 100, 220, true, &mut rng);
        assert!(
            w.tile(100, 219).is_some_and(|t| t.active() && t.kind == 227),
            "shimmer does not veto the exotic arm"
        );
        // Honey above: the veto holds.
        let mut w = world();
        w.world_surface = 250.0;
        put(&mut w, 100, 220, 2, 0);
        let i = w.index(100, 219);
        w.tiles[i].liquid = 100;
        w.tiles[i].set_liquid_kind(LiquidKind::Honey);
        let mut rng = UnifiedRandom::new(9);
        plant_dye(&mut w, 100, 220, true, &mut rng);
        assert!(
            !w.tile(100, 219).is_some_and(|t| t.active() && t.kind == 227),
            "honey vetoes the exotic arm"
        );
        // Lava above: the veto holds.
        let mut w = world();
        w.world_surface = 250.0;
        put(&mut w, 100, 220, 2, 0);
        let i = w.index(100, 219);
        w.tiles[i].liquid = 100;
        w.tiles[i].set_liquid_kind(LiquidKind::Lava);
        let mut rng = UnifiedRandom::new(9);
        plant_dye(&mut w, 100, 220, true, &mut rng);
        assert!(
            !w.tile(100, 219).is_some_and(|t| t.active() && t.kind == 227),
            "lava vetoes the exotic arm"
        );
    }

    #[test]
    fn the_dye_plants_arrive_through_the_dispatchers() {
        // The heads (`:73024-73031` overground `Next(3000)`, `:74075-74082`
        // underground `Next(2500)`) sit behind every `nactive` pick.
        let mut w = world();
        w.world_surface = 100.0;
        put(&mut w, 100, 150, 1, 0); // stone in the underground band
        let mut seen = false;
        for seed in 1..=40000u64 {
            let mut rng = UnifiedRandom::new(seed as i32);
            update_world_underground_tile(&mut w, 100, 150, 3, true, true, false, &mut rng);
            if w.tile(100, 149).is_some_and(|t| t.active() && t.kind == 227) {
                seen = true;
                break;
            }
        }
        assert!(seen, "the underground dye head plants a 227");

        // The overground twin (`:73024-73031`, `Next(3000)`) on a surface
        // dirt cell.
        let mut w2 = world();
        w2.world_surface = 200.0;
        put(&mut w2, 100, 190, 2, 0);
        let mut seen = false;
        for k in 0..40000u64 {
            let seed = k.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let mut rng = UnifiedRandom::new(seed as i32);
            update_world_overground_tile(&mut w2, 100, 190, true, false, 0.0, 0.0, &mut rng);
            if w2.tile(100, 189).is_some_and(|t| t.active() && t.kind == 227) {
                seen = true;
                break;
            }
        }
        assert!(seen, "the overground dye head plants a 227");
    }

    #[test]
    fn the_tombstone_grows_abigails_flower() {
        // `WorldGen.TryGrowingAbigailsFlower` (`:73869-73894`) from the
        // tombstone arm of `UpdateWorld` (`:72868-72871`): a 1/30 gate, then a
        // spot in the 20x20 box around the grave whose ground is
        // mushroom/ash/conversion grass and which holds no flower within 120.
        let mut w = world();
        for x in 100..=140 {
            put(&mut w, x, 150, 2, 0); // the grass floor
        }
        put(&mut w, 120, 149, 85, 0); // the grave
        let mut flower = None;
        for k in 0..40000u64 {
            let seed = k.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let mut rng = UnifiedRandom::new(seed as i32);
            update_world_overground_tile(&mut w, 120, 149, true, false, 0.0, 0.0, &mut rng);
            flower = flower.or((110..130).find_map(|x| {
                (139..159)
                    .find(|&y| w.tile(x, y).is_some_and(|t| t.active() && t.kind == 624))
                    .map(|y| (x, y))
            }));
            if flower.is_some() {
                break;
            }
        }
        let (fx, fy) = flower.expect("the grave grows a flower");
        // The 20x20 draw box (`Math.Max(10, i - 10) .. Math.Min(maxX - 10, i + 10)`,
        // `WorldGen.cs:73882-73883`); `genRand.Next(min, max)` is half-open, so
        // for the grave at (120, 149) it is x [110, 130) and y [139, 159).
        assert!((110..130).contains(&fx), "x {fx} inside the draw box");
        assert!((139..159).contains(&fy), "y {fy} inside the draw box");
        // The flower sits ON the grass row, never inside it.
        assert_eq!(fy, 149, "the flower stands above the grass");
        assert!(
            w.tile(fx, fy + 1).is_some_and(|t| t.kind == 2),
            "the flower's ground is grass"
        );
        // Frame 0/0 (`WorldGen.cs:60080-60091`), not an autotile frame.
        let t = *w.tile(fx, fy).unwrap();
        assert_eq!((t.frame_x, t.frame_y), (0, 0), "the flower stays unframed");
        // One grave, one flower: the 120-tile box refuses a second.
        let before = (100..160)
            .flat_map(|x| (139..159).map(move |y| (x, y)))
            .filter(|&(x, y)| w.tile(x, y).is_some_and(|t| t.active() && t.kind == 624))
            .count();
        assert_eq!(before, 1);
        for k in 0..20000u64 {
            let seed = k.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(7);
            let mut rng = UnifiedRandom::new(seed as i32);
            update_world_overground_tile(&mut w, 120, 149, true, false, 0.0, 0.0, &mut rng);
        }
        let after = (100..160)
            .flat_map(|x| (139..159).map(move |y| (x, y)))
            .filter(|&(x, y)| w.tile(x, y).is_some_and(|t| t.active() && t.kind == 624))
            .count();
        assert_eq!(after, 1, "the nearby-flower rule blocks the second");
    }

    #[test]
    fn the_abigails_flower_ground_and_distance_rules() {
        // `HasValidGroundForAbigailsFlowerBelowSpot` (`:73846-73867`): the
        // mushroom grass 70, the ash grass 633 and every `Conversion.Grass`
        // member pass; dirt, sand and air do not.
        let mut w = world();
        for (kind, ok) in [(2u16, true), (70, true), (633, true), (199, true), (0, false), (53, false), (1, false)]
        {
            let i = w.index(200, 151);
            w.tiles[i] = Tile {
                kind,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
            assert_eq!(
                has_valid_ground_for_abigails_flower_below_spot(&w, 200, 150),
                ok,
                "ground kind {kind}"
            );
        }
        // a03-G9-5: the `SolidTileAllowBottomSlope(x, y + 1)` half of the gate
        // (`:70928-70944`) — the type set passes but the ground is a half
        // brick, a non-platform top slope or actuated; all three refuse.
        for (label, kind_of_defect) in [("half brick", 0u8), ("top slope", 1), ("actuated", 2)] {
            put(&mut w, 200, 151, 2, 0);
            let i = w.index(200, 151);
            match kind_of_defect {
                0 => w.tiles[i].flags |= crate::tile::FLAG_HALF_BRICK,
                1 => w.tiles[i].set_slope(1),
                _ => w.tiles[i].flags |= crate::tile::FLAG_INACTIVE,
            }
            assert!(
                !has_valid_ground_for_abigails_flower_below_spot(&w, 200, 150),
                "the {label} ground refuses"
            );
        }
        // Air below is no ground, and the 2-tile margin is refused
        // (`WorldGen.InWorld(x, y, 2)`).
        let i = w.index(200, 151);
        w.tiles[i].flags &= !FLAG_ACTIVE;
        assert!(!has_valid_ground_for_abigails_flower_below_spot(&w, 200, 150));
        put(&mut w, 200, 151, 2, 0);
        assert!(!has_valid_ground_for_abigails_flower_below_spot(&w, 1, 150));
        assert!(!has_valid_ground_for_abigails_flower_below_spot(&w, 200, 1));
        // `NoNearbyAbigailsFlower` (`:73896-73914`): the 120-tile box.
        put(&mut w, 300, 150, 624, 0);
        assert!(!no_nearby_abigails_flower(&w, 200, 150), "100 away is too close");
        assert!(no_nearby_abigails_flower(&w, 100, 150), "200 away is clear");
        // The gate: a non-zero `Main.rand.Next(30)` draws once and writes
        // nothing.
        let mut w2 = world();
        for x in 100..=140 {
            put(&mut w2, x, 150, 2, 0);
        }
        let mut rng = UnifiedRandom::new(4);
        let placed = try_growing_abigails_flower(&mut w2, 120, 149, &mut rng, None);
        if !placed {
            // The draw-count observable: the stream left its pristine state.
            assert_ne!(rng, UnifiedRandom::new(4), "the gate always draws");
        }
        assert!(
            (100..160)
                .flat_map(|x| (139..159).map(move |y| (x, y)))
                .filter(|&(x, y)| w2.tile(x, y).is_some_and(|t| t.active() && t.kind == 624))
                .count()
                <= 1
        );
    }

    /// C2-12 (`WorldGen.cs:59532`): the growth gate's `||` short-circuit
    /// means `Next(1)` is not drawn when a cell above is occupied.
    #[test]
    fn c2_12_a_blocked_seaweed_skips_the_roll() {
        let mut w = world();
        put(&mut w, 100, 99, 1, 0);
        let ai = w.index(100, 99);
        // Wet above, so the dry-out kill arm is skipped and the growth gate runs.
        w.tiles[ai].liquid = 255;
        let mut rng = UnifiedRandom::new(5);
        let pristine = rng.clone();
        grow_check_seaweed(&mut w, 100, 100, &mut rng, None);
        assert_eq!(rng, pristine, "the blocked short-circuit does not draw Next(1)");
    }

    /// c3045 — `GrowWeb` (`WorldGen.cs:74909-74946`): the `PlaceTile(51)`
    /// `SquareTileFrame` centre (`:60858` -> `:81700`, `:81705-81709` roll #1)
    /// and the `GrowWeb` tail `TileFrame(i, j, resetFrame: true)` (`:74940`,
    /// roll #2) draw BOTH variant rolls from the caller's `genRand` stream
    /// (`rng`), not `world.frame_rng`; the stored variant is the second roll.
    #[test]
    fn c3045_grow_web_draws_both_reset_rolls_from_the_caller_stream() {
        let mut placed = false;
        for seed in 1..64u64 {
            let mut w = world();
            w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
            w.frame_rng = UnifiedRandom::new(999);
            let frame_before = w.frame_rng.clone();
            for x in 98..=102 {
                put(&mut w, x, 208, 1, 0); // the solid floor inside Next(2, 4)
            }
            for x in 98..=102 {
                set_wall(&mut w, x, 205, 62);
            }
            let mut rng = UnifiedRandom::new(seed as i32);
            let mut expect = UnifiedRandom::new(seed as i32);
            if expect.next_max(10) != 0 {
                continue;
            }
            let _ = expect.next_range(2, 4);
            let _roll1 = expect.next_range(0, 3);
            let roll2 = expect.next_range(0, 3);
            grow_web(&mut w, 100, 205, &mut rng, None);
            if !w.tile(100, 205).is_some_and(|t| t.active() && t.kind == 51) {
                continue;
            }
            placed = true;
            // Both rolls were drawn from `rng`: the stream matches the replay.
            assert_eq!(rng, expect, "Next(10), Next(2,4), Next(0,3), Next(0,3)");
            assert_eq!(
                w.frame_number(w.index(100, 205)),
                roll2 as u8,
                "the stored variant is the SECOND reset roll"
            );
            assert_eq!(w.frame_rng, frame_before, "world.frame_rng is untouched");
            break;
        }
        assert!(placed, "some seed places the web");
    }

    /// c3047 — `PlaceUnderwaterPlant`'s `SquareTileFrame(x, y)` tail
    /// (`WorldGen.cs:59129`) dispatches the frame-important 549 cells
    /// (`TileFrameImportant` case 549, `:86483-86485`) to `CheckUnderwaterPlant`
    /// (`:59170-59219`): the freshly placed cell stacked on the stalk gets
    /// `Next(7,13)*18` (`:59200-59209`) and the stalk below `Next(1,8)*18`
    /// (`:59189-59199`) — not the 0/0 the cosmetic-only skip leaves.
    #[test]
    fn c3047_place_underwater_plant_reframes_the_seaweed_tip_and_below() {
        let mut placed = false;
        for seed in 1..256u64 {
            let mut w = world();
            w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
            w.frame_important[549] = true;
            put(&mut w, 100, 210, 53, 0); // sand floor
            put(&mut w, 100, 209, 549, 0); // the stalk below (frameX 0)
            for y in 200..=209 {
                let i = w.index(100, y);
                w.tiles[i].liquid = 255;
            }
            let mut rng = UnifiedRandom::new(seed as i32);
            grow_check_seaweed(&mut w, 100, 209, &mut rng, None);
            let Some(tip) = w
                .tile(100, 208)
                .filter(|t| t.active() && t.kind == 549)
                .copied()
            else {
                continue;
            };
            let below = *w.tile(100, 209).unwrap();
            assert!(
                (7..=12).contains(&(tip.frame_x / 18)),
                "the tip column is Next(7,13): frameX {}",
                tip.frame_x
            );
            assert_eq!(tip.frame_y, 0);
            assert!(
                (1..=7).contains(&(below.frame_x / 18)),
                "the stalk below is Next(1,8): frameX {}",
                below.frame_x
            );
            assert_eq!(below.frame_y, 0);
            placed = true;
            break;
        }
        assert!(placed, "some seed places the seaweed");
    }

    /// c3046 — `GrowCatTail`/`CheckCatTail` call `SquareTileFrame`
    /// (`WorldGen.cs:59610`/`:59626`/`:59646`/`:59659`/`:59672`/`:59675`,
    /// `:59488`; `:81694-81705`), whose `TileFrameImportant` case 519
    /// (`:86480-86481`) dispatches every 519 in the 3×3 to `CheckCatTail`
    /// (`:59337-59510`). The cosmetic `reframe_tiles_area` skipped
    /// frame-important tiles, so the nested check never ran.
    #[test]
    fn c3046_cat_tail_reframe_dispatches_check_cat_tail() {
        // Grow arm: one `frame_x == 0` step sets 18 and frames the 3×3; the
        // 519 dispatch's `CheckCatTail` writes the sand soil row 18 into the
        // base's stale `frameY` 22 (`:59494-59508`).
        let mut w = world();
        w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        w.frame_important[519] = true;
        put(&mut w, 100, 202, 53, 0); // sand ground
        put(&mut w, 100, 201, 519, 0); // the stalk
        for y in 196..=201 {
            let i = w.index(100, y);
            w.tiles[i].liquid = 200;
        }
        let bi = w.index(100, 201);
        w.tiles[bi].frame_y = 22;
        let mut rng = UnifiedRandom::new(11);
        grow_cat_tail(&mut w, 100, 201, &mut rng, None);
        let base = *w.tile(100, 201).unwrap();
        assert_eq!(base.frame_x, 18, "the 0 -> 18 growth step");
        assert_eq!(
            base.frame_y, 18,
            "CheckCatTail's soil-row writeback rides the GrowCatTail SquareTileFrame"
        );

        // Kill arm (`:59488`): the invalid dry stalk dies and its 3×3
        // `SquareTileFrame` dispatches the horizontal 519 neighbour to
        // `CheckCatTail`, which kills it too (only the nested dispatch can
        // reach the neighbour — `reframe_tiles_area` skipped 519).
        let mut w2 = world();
        w2.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        w2.frame_important[519] = true;
        put(&mut w2, 100, 202, 2, 0); // dry dirt
        put(&mut w2, 100, 201, 519, 0); // the dry stalk
        put(&mut w2, 101, 201, 519, 0); // the unsupported 3×3 neighbour
        let mut died_together = false;
        for seed in 0..64i32 {
            let mut r = UnifiedRandom::new(seed);
            check_cat_tail(&mut w2, 100, 201, &mut r, None);
            if !w2.tile(100, 201).is_some_and(|t| t.active() && t.kind == 519) {
                assert!(
                    !w2.tile(101, 201).is_some_and(|t| t.active() && t.kind == 519),
                    "seed {seed}: the nested 519 dispatch kills the 3x3 neighbour"
                );
                died_together = true;
                break;
            }
        }
        assert!(died_together, "some seed kills the dry stalk");
    }

    /// c3048 — `GrowWeb`'s `PlaceTile(i, j, 51, mute: true)` (`:74939`): the
    /// inactive-seat `Clear(Tile | TilePaint | Slope)` (`:60070-60073`), the
    /// default-arm write (`:60831-60833`) and the 3×3 `SquareTileFrame(i, j)`
    /// (`:60858`, `:81694-81705`) that reframes the plain neighbours and
    /// re-rolls the centre (`:83215-83223`), before the GrowWeb tail
    /// `TileFrame(i, j, resetFrame: true)` (`:74940`).
    #[test]
    fn c3048_grow_web_clears_the_seat_and_reframes_the_3x3() {
        let mut placed = false;
        for seed in 1..64u64 {
            let mut w = world();
            w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
            // Ring block with stale frames (also satisfies the solid-in-box
            // test so no floor is needed).
            put(&mut w, 99, 205, 1, 999);
            let ri = w.index(99, 205);
            w.tiles[ri].frame_y = 888;
            // Stale inactive seat: paint 5, slope 2, half brick, fullbright,
            // echo coating, frames 777/888.
            let ti = w.index(100, 205);
            w.tiles[ti].kind = 0;
            w.tiles[ti].frame_x = 777;
            w.tiles[ti].frame_y = 888;
            w.tiles[ti].set_paint(5);
            w.tiles[ti].set_slope(2);
            w.tiles[ti].flags |=
                crate::tile::FLAG_HALF_BRICK | crate::tile::FLAG_FULLBRIGHT;
            w.set_invisible_block(100, 205, true);
            let mut rng = UnifiedRandom::new(seed as i32);
            grow_web(&mut w, 100, 205, &mut rng, None);
            let Some(web) = w.tile(100, 205).filter(|t| t.active() && t.kind == 51) else {
                continue;
            };
            placed = true;
            assert_eq!(web.paint(), 0, "Clear(TilePaint) wiped the stale paint");
            assert_eq!(web.slope(), 0, "Clear(Slope) wiped the stale slope");
            assert!(!web.half_brick(), "Clear(Slope) dropped the half brick");
            assert!(
                !web.fullbright_block(),
                "ClearBlockPaintAndCoating dropped the coating"
            );
            assert!(!w.invisible_block(100, 205), "the echo coating is cleared");
            assert_ne!(
                (web.frame_x, web.frame_y),
                (777, 888),
                "Clear(Tile) reset the stale frames before the variant roll"
            );
            let ring = *w.tile(99, 205).unwrap();
            assert_ne!(ring.frame_x, 999, "the 3x3 ring block is reframed");
            assert_ne!(ring.frame_y, 888, "the 3x3 ring block's frameY is reframed");
            break;
        }
        assert!(placed, "some seed places the web");
    }

    /// c3049 — `plantDye` places through `PlaceTile(i, j - 1, 227, mute:
    /// true, style)` (`:72092`/`:72099`/... `:72221`): the inactive-seat
    /// `Clear(Tile | TilePaint | Slope)` (`:60070-60073`) and the case-227 +
    /// common-tail `SquareTileFrame(i, j)` (`:60639-60642`, `:60852-60859`),
    /// whose 3×3 `CheckDye` dispatch (`TileFrameImportant` case 227,
    /// `:86753-86755`; `CheckDye` `:54336-54359`) kills an unsupported 227.
    #[test]
    fn c3049_plant_dye_place_tile_clears_the_seat_and_frames_3x3() {
        // Clear + 3×3 ring reframe around the planted 227.
        let mut w = world();
        w.world_surface = 250.0;
        w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        w.frame_important[227] = true; // boot statics `Main.cs:7680`
        put(&mut w, 100, 220, 2, 0); // grass soil
        put(&mut w, 99, 219, 1, 999); // ring block with stale frames
        w.tile_mut(99, 219).unwrap().frame_y = 888;
        let ti = w.index(100, 219);
        w.tiles[ti].kind = 0;
        w.tiles[ti].frame_x = 777;
        w.tiles[ti].frame_y = 888;
        w.tiles[ti].set_paint(5);
        w.tiles[ti].set_slope(2);
        w.tiles[ti].flags |= crate::tile::FLAG_HALF_BRICK | crate::tile::FLAG_FULLBRIGHT;
        w.set_invisible_block(100, 219, true);
        let mut rng = UnifiedRandom::new(7);
        plant_dye(&mut w, 100, 220, false, &mut rng);
        let plant = *w.tile(100, 219).unwrap();
        assert!(plant.active() && plant.kind == 227, "the dye plant placed");
        assert!(
            matches!(plant.frame_x, 102 | 136),
            "style 3/4 column, got {}",
            plant.frame_x
        );
        assert_eq!(plant.paint(), 0, "Clear(TilePaint) wiped the stale paint");
        assert_eq!(plant.slope(), 0, "Clear(Slope) wiped the stale slope");
        assert!(!plant.half_brick(), "Clear(Slope) dropped the half brick");
        assert!(
            !plant.fullbright_block(),
            "ClearBlockPaintAndCoating dropped the coating"
        );
        assert!(!w.invisible_block(100, 219), "the echo coating is cleared");
        let ring = *w.tile(99, 219).unwrap();
        assert_ne!(ring.frame_x, 999, "the 3x3 ring block is reframed");
        assert_ne!(ring.frame_y, 888, "the 3x3 ring block's frameY is reframed");

        // `CheckDye` dispatch: an unsupported 227 next to the new plant is
        // killed by the 3×3 `SquareTileFrame`. The exotic arm's density scan
        // ignores the normal-family (frameX < 272) neighbour, so the plant
        // still lands.
        let mut w2 = world();
        w2.world_surface = 250.0;
        w2.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        w2.frame_important[227] = true; // boot statics `Main.cs:7680`
        put(&mut w2, 100, 220, 2, 0); // grass soil
        put(&mut w2, 101, 219, 227, 170); // style 5 with no solid below (101,220 empty)
        let mut rng2 = UnifiedRandom::new(9);
        plant_dye(&mut w2, 100, 220, true, &mut rng2);
        assert!(
            w2.tile(100, 219).is_some_and(|t| t.active()
                && t.kind == 227
                && (272..=374).contains(&t.frame_x)),
            "the exotic 227 landed"
        );
        assert!(
            !w2.tile(101, 219).is_some_and(|t| t.active() && t.kind == 227),
            "CheckDye killed the unsupported 227 neighbour via the 3x3 SquareTileFrame"
        );
    }

    /// A05-0098 — `square_tile_frame_runtime` used to drop the `TileKill`
    /// record of its 3×3 `Check*` dispatch; the sink must now receive the
    /// `CheckDye` kill of an unsupported 227 ring neighbour (`WorldGen.cs:
    /// 82862-82868` → `TileFrameImportant` `:86753-86755` → `KillTile`
    /// `:54336-54359`), with the world/RNG result unchanged by the sink.
    #[test]
    fn a05_0098_square_tile_frame_runtime_flushes_check_kills_to_sink() {
        let mut w = world();
        w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        w.frame_important[227] = true;
        // Unsupported dye plant in the ring: style 5 (frameX 170) with no
        // solid floor below -> CheckDye kills it in the 3×3 walk.
        put(&mut w, 101, 219, 227, 170);
        let mut rng = UnifiedRandom::new(9);
        let mut kills: Vec<crate::edit::TileKill> = Vec::new();
        square_tile_frame_runtime(
            &mut w,
            100,
            219,
            true,
            &mut rng,
            Some(crate::growth::kill_queue_sink(&mut kills)),
        );
        assert!(
            !w.tile(101, 219).is_some_and(|t| t.active() && t.kind == 227),
            "CheckDye killed the unsupported 227 ring neighbour"
        );
        assert!(
            kills.iter().any(|k| k
                .cell_kills
                .iter()
                .any(|c| c.x == 101 && c.y == 219 && c.kind == 227)),
            "the CheckDye kill record reached the growth sink: {kills:?}"
        );
        // The sink does not change the world or the RNG stream: the sink-less
        // twin ends with the same tiles and the same stream state.
        let mut w2 = world();
        w2.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        w2.frame_important[227] = true;
        put(&mut w2, 101, 219, 227, 170);
        let mut rng2 = UnifiedRandom::new(9);
        square_tile_frame_runtime(&mut w2, 100, 219, true, &mut rng2, None);
        assert_eq!(rng, rng2, "same genRand stream with and without a sink");
        assert_eq!(w.tiles, w2.tiles, "same tiles with and without a sink");
    }

    /// A05-0175 — `genRand.Next(min, max)` with `min == max` still draws one
    /// sample and returns `min` (`UnifiedRandom.cs:121-133`); the collapsed
    /// box at the world's clamp corner (`i == maxTilesX`) must still draw both
    /// spot rolls and try the `min` spot, not return early without draws.
    #[test]
    fn a05_0175_collapsed_abigail_box_still_draws_and_places() {
        let canvas = world();
        let mut placed = false;
        for seed in 1..4000i32 {
            let mut gate = UnifiedRandom::new(seed);
            if gate.next_max(30) != 0 {
                continue;
            }
            // The collapsed x box still draws (A05-0175): x is 4190, the third
            // draw rolls y in [140, 160). Build the fixture so that rolled spot
            // is open air above grass.
            let mut probe = UnifiedRandom::new(seed);
            let _ = probe.next_max(30);
            let _ = probe.next_range(4190, 4190);
            let ny = probe.next_range(140, 160);
            let mut w = canvas.clone();
            put(&mut w, 4190, ny + 1, 2, 0);
            let mut rng = UnifiedRandom::new(seed);
            let ok = try_growing_abigails_flower(&mut w, 4200, 150, &mut rng, None);
            assert!(ok, "seed {seed}: collapsed x box still places at min");
            assert!(
                rng.draws() >= 3,
                "seed {seed}: gate + two Next(lo, lo)/Next(lo, hi) draws consumed"
            );
            assert!(
                w.tile(4190, ny).is_some_and(|t| t.active() && t.kind == 624),
                "seed {seed}: flower at (4190, {ny})"
            );
            placed = true;
            break;
        }
        assert!(placed, "some seed hits the Next(30) gate");
    }

    /// C1083: `WorldGen.NoNearbyAbigailsFlower` (`WorldGen.cs:73896-73914`)
    /// uses `Utils.Clamp` (max tested first, no panic), so a sub-21-tile world
    /// collapses the 120-tile box without panicking; the `try_growing` reach
    /// path also completes and places the flower at the collapsed spot.
    #[test]
    fn a5_c1083_tiny_world_abigail_scan_uses_csharp_clamp() {
        for (width, height) in [(20, 20), (20, 64), (64, 20), (13, 13), (1, 1), (21, 21)] {
            let w = World::new("tiny".into(), width, height);
            for x in 0..=width {
                for y in 0..=height {
                    let _ = no_nearby_abigails_flower(&w, x, y);
                }
            }
        }
        // 20x20: `Utils.Clamp(10 - 120, 10, 9) = 10`, `Utils.Clamp(10 + 120, 10, 9) = 9`
        // (max wins first), so the box is empty and even a flower at (10, 10)
        // is outside it — exactly the C# loop's zero iterations.
        let mut w = World::new("tiny".into(), 20, 20);
        put(&mut w, 10, 11, 2, 0); // mushroom grass under the spot
        assert!(no_nearby_abigails_flower(&w, 10, 10));
        // A gate-hitting seed reaches `no_nearby_abigails_flower` through
        // `try_growing_abigails_flower` (was an Ord::clamp panic) and places.
        let mut placed = false;
        for seed in 1..4000i32 {
            let mut gate = UnifiedRandom::new(seed);
            if gate.next_max(30) != 0 {
                continue;
            }
            let mut rng = UnifiedRandom::new(seed);
            let ok = try_growing_abigails_flower(&mut w, 10, 10, &mut rng, None);
            assert!(ok, "seed {seed}: collapsed box places the flower");
            assert!(
                w.tile(10, 10).is_some_and(|t| t.active() && t.kind == 624),
                "seed {seed}: flower at the collapsed spot"
            );
            placed = true;
            break;
        }
        assert!(placed, "some seed hits the Next(30) gate");
    }
}
