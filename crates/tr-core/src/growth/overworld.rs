//! The OVERWORLD arms of `WorldGen.UpdateWorld_GrassGrowth`
//! (`WorldGen.cs:75342-75698`, the `switch (num10)` after the underground
//! slice's `return` at `:75340`; the function is declared at `:75101`) —
//! W4-g42 dispatcher follow-up D2. The port's
//! `grass.rs::update_world_grass_growth` carries the UNDERGROUND slice only;
//! the overground dispatcher (`growth.rs::update_world_overground_tile`) used
//! to route every grass kind through it, so the overworld plant rolls, the
//! jungle tree/plant arms and the overworld spread ladder never ran (the
//! case-70 precedent, T-3). This module lands the remaining overworld arms
//! verbatim: the shared forest/evil/hallow/golf arm (`:75345-75535`), the
//! jungle case-60 (`:75584-75646`), the jungle-plant case-226 (`:75647-75660`)
//! and the ash case-633 (`:75661-75697`). The case-70 arm (`:75536-75583`)
//! stays `growth.rs::overworld_mushroom_growth` (T-3).
//!
//! Deviations (ANALYSIS): the per-placement `netMode == 2` `SendTileSquare`
//! sends are the MP's job (the spread-broadcast squares go through the
//! caller's `GrowthSink::tile_square`); the flower `PlaceTile` liquid gate
//! reads `tile.liquid > 0 || tile.checkingLiquid()`, the checking-liquid half
//! from the runtime-published `World::checking_liquid` snapshot (see
//! `place_flower_tile`). `WorldGen.expertMode` is single-difficulty normal
//! (the port precedent): the underground life-fruit odds stay 40 and its
//! scan radius 60.

use crate::tile::{FLAG_ACTIVE, FLAG_FULLBRIGHT, FLAG_HALF_BRICK};
use crate::UnifiedRandom;
use crate::world::World;

use super::grass::{block_color_at, spread_grass_colored};

/// The shared overworld grass arm (`WorldGen.cs:75345-75535`): kinds
/// 2/23/32/109/199/352/477/492/661/662 (the 633 plant row at `:75406` is
/// dead code — 633 rides its own case at `:75661`, never this arm's label
/// set). `allowed` is `WorldGen.AllowedToSpreadInfections`.
pub(super) fn overworld_grass_growth(
    world: &mut World,
    i: i32,
    j: i32,
    min_i: i32,
    max_i: i32,
    min_j: i32,
    max_j: i32,
    allowed: bool,
    rng: &mut UnifiedRandom,
    mut sink: Option<&mut dyn super::GrowthSink>,
) {
    // `:75103`: the entry guard binds the overworld switch too.
    if !in_world_10(world, i, j) {
        return;
    }
    let Some(t) = world.tile(i, j) else {
        return;
    };
    // The callers gate on `nactive()` (`:72216`/`:73252`) — an actuated
    // grass grows nothing (W4-g42 GROWTH FINAL).
    if t.inactive() {
        return;
    }
    // `:75473`: the conversion cache the spread calls inherit.
    let color = block_color_at(world, i, j);
    let mut num10 = t.kind as i32;
    // The halloween pumpkin arm (`:75356-75378`): `Main.halloween &&
    // Next(75) == 0 && (2 || 109)` — the 100-tile type-254 census (step 2)
    // must find fewer than 6 pumpkins before `PlacePumpkin` plants the 2x2
    // above `(i, min_j)`. The `netMode == 2` send is MP's job (T-3).
    if world.halloween && rng.next_max(75) == 0 && (num10 == 2 || num10 == 109) {
        let mut pumpkins = 0;
        for x in (i - 100..i + 100).step_by(2) {
            for y in (j - 100..j + 100).step_by(2) {
                if x > 1
                    && x < world.width as i32 - 2
                    && y > 1
                    && y < world.height as i32 - 2
                    && world
                        .tile(x, y)
                        .is_some_and(|t| t.active() && t.kind == 254)
                {
                    pumpkins += 1;
                }
            }
        }
        if pumpkins < 6 {
            super::pumpkins::place_pumpkin(world, i, min_j, rng);
        }
    }
    // The plant-above roll (`:75379-75422`): the cell above must be inactive
    // AND dry; the else-if ladder draws ONE Next per kind (2 at Next(12),
    // the rest at Next(10)) and only when the kind matches.
    let above_free = !world.tile(i, min_j).is_some_and(|t| t.active())
        && world.tile(i, min_j).is_some_and(|t| t.liquid == 0);
    if above_free {
        let mut num17: i32 = -1;
        if num10 == 2 && rng.next_max(12) == 0 {
            num17 = 3;
        } else if num10 == 23 && rng.next_max(10) == 0 {
            num17 = 24;
        } else if num10 == 199 && rng.next_max(10) == 0 {
            num17 = 201;
        } else if num10 == 661 && rng.next_max(10) == 0 {
            num17 = 24;
        } else if num10 == 662 && rng.next_max(10) == 0 {
            num17 = 201;
        } else if num10 == 109 && rng.next_max(10) == 0 {
            num17 = 110;
        }
        if num17 != -1 {
            place_flower_above(world, i, j, min_j, num17 as u16, rng, super::reborrow_sink(&mut sink));
        }
    }
    // The thorn/golf remap (`:75423-75446`): 32→23 and 352→199 return early
    // when the infection spread is frozen — BEFORE any spread work.
    match num10 {
        32 => {
            num10 = 23;
            if !allowed {
                return;
            }
        }
        352 => {
            num10 = 199;
            if !allowed {
                return;
            }
        }
        477 => num10 = 2,
        492 => num10 = 109,
        _ => {}
    }
    // The grass pair (`:75447-75458`): the evil grasses carry their mud twin.
    let mut grass = num10;
    let mut num18: i32 = -1;
    if num10 == 23 || num10 == 661 {
        grass = 23;
        num18 = 661;
    }
    if num10 == 199 || num10 == 662 {
        grass = 199;
        num18 = 662;
    }
    // `flag8` (`:75459`): the infection-side shortcut — with the spread on,
    // the infection/hallow/golf-hallow grasses judge EVERY active neighbour.
    let flag8 = allowed
        && matches!(num10, 23 | 199 | 109 | 492 | 661 | 662)
        && in_world_10(world, i, j);
    // `flag7` (`:75423`): a neighbour took the target grass — the host's
    // `SendTileSquare(-1, i, j, 3)` broadcast at `:75530-75533`.
    let mut flag7 = false;
    for num19 in min_i..max_i {
        for num20 in min_j..max_j {
            if !in_world_10(world, num19, num20) || (i == num19 && j == num20) {
                continue;
            }
            let Some(n) = world.tile(num19, num20) else {
                continue;
            };
            if !n.active() {
                continue;
            }
            let type2 = n.kind as i32;
            // `:75469`: without flag8 only dirt (and the mud twin's soil)
            // proceeds.
            if !flag8 && type2 != 0 && (num18 == -1 || type2 != 59) {
                continue;
            }
            // The evil block (`:75474-75497`).
            if type2 == 0
                || (num18 > -1 && type2 == 59)
                || (matches!(num10, 23 | 661 | 199 | 662)
                    && matches!(type2, 2 | 109 | 477 | 492))
            {
                spread_grass_colored(world, num19, num20, 0, grass as u16, color, rng, super::reborrow_sink(&mut sink));
                if num18 > -1 {
                    spread_grass_colored(world, num19, num20, 59, num18 as u16, color, rng, super::reborrow_sink(&mut sink));
                }
                if allowed && matches!(num10, 23 | 199 | 661 | 662) {
                    spread_grass_colored(world, num19, num20, 2, grass as u16, color, rng, super::reborrow_sink(&mut sink));
                    spread_grass_colored(world, num19, num20, 109, grass as u16, color, rng, super::reborrow_sink(&mut sink));
                    spread_grass_colored(world, num19, num20, 477, grass as u16, color, rng, super::reborrow_sink(&mut sink));
                    spread_grass_colored(world, num19, num20, 492, grass as u16, color, rng, super::reborrow_sink(&mut sink));
                    if num18 > -1 {
                        spread_grass_colored(world, num19, num20, 60, num18 as u16, color, rng, super::reborrow_sink(&mut sink));
                    }
                }
                // `:75492-75496`: the caller-side `SquareTileFrame(num19,
                // num20)` after `SpreadGrass` took the target grass (on top of
                // the `:76056` frame inside `SpreadGrass`) and the `flag7`
                // broadcast latch.
                let took = world.tile(num19, num20).is_some_and(|t| {
                    let kind = t.kind as i32;
                    kind == num10 || (num18 > -1 && kind == num18)
                });
                if took {
                    super::decorations::square_tile_frame_runtime(
                        world, num19, num20, true, rng, super::reborrow_sink(&mut sink),
                    );
                    flag7 = true;
                }
            }
            // The hallow block (`:75498-75527`): dirt, or the hallow grasses
            // converting the plain/evil grasses.
            if type2 == 0
                || (matches!(num10, 109 | 492) && matches!(type2, 2 | 477 | 23 | 199))
            {
                spread_grass_colored(world, num19, num20, 0, grass as u16, color, rng, super::reborrow_sink(&mut sink));
                if num10 == 109 {
                    spread_grass_colored(world, num19, num20, 2, grass as u16, color, rng, super::reborrow_sink(&mut sink));
                }
                match num10 {
                    492 => spread_grass_colored(world, num19, num20, 477, grass as u16, color, rng, super::reborrow_sink(&mut sink)),
                    109 => spread_grass_colored(world, num19, num20, 477, 492, color, rng, super::reborrow_sink(&mut sink)),
                    _ => {}
                }
                if matches!(num10, 492 | 109) && allowed {
                    spread_grass_colored(world, num19, num20, 23, 109, color, rng, super::reborrow_sink(&mut sink));
                }
                if matches!(num10, 492 | 109) && allowed {
                    spread_grass_colored(world, num19, num20, 199, 109, color, rng, super::reborrow_sink(&mut sink));
                }
                // `:75522-75526`: the hallow block's caller-side
                // `SquareTileFrame` + `flag7` latch.
                if world.tile(num19, num20).is_some_and(|t| t.kind as i32 == num10) {
                    super::decorations::square_tile_frame_runtime(
                        world, num19, num20, true, rng, super::reborrow_sink(&mut sink),
                    );
                    flag7 = true;
                }
            }
        }
    }
    // `:75530-75533`: `if ((Main.netMode == 2) & flag7)
    // NetMessage.SendTileSquare(-1, i, j, 3)` — centred 3×3, origin (i - 1,
    // j - 1); the sink relays it on the host only.
    if flag7 {
        if let Some(sink) = super::reborrow_sink(&mut sink) {
            sink.tile_square(world, rng, i - 1, j - 1, 3, 3);
        }
    }
}

/// The overworld plant write (`PlaceTile(i, minJ, num17, mute: true)` +
/// `CopyPaintAndCoating`, `:75412-75420`): the `WorldGen.PlaceTile` flower
/// arm ([`place_flower_tile`]) then the caller's paint copy gated on the
/// placed type (`type == num17` — the thorn conversions skip it).
fn place_flower_above(
    world: &mut World,
    i: i32,
    j: i32,
    min_j: i32,
    num: u16,
    rng: &mut UnifiedRandom,
    mut sink: Option<&mut dyn super::GrowthSink>,
) {
    place_flower_tile_sink(world, i, min_j, num, rng, super::reborrow_sink(&mut sink));
    // `WorldGen.PlaceTile`'s tail (`:60852-60858`): an active cell runs
    // `SquareTileFrame(i, minJ)` (the plant kinds never `TruncatesWalls`),
    // BEFORE the caller's `CopyPaintAndCoating` (`:75415`).
    if world.tile(i, min_j).is_some_and(|t| t.active()) {
        super::decorations::square_tile_frame_runtime(
            world,
            i,
            min_j,
            true,
            rng,
            super::reborrow_sink(&mut sink),
        );
    }
    if world.tile(i, min_j).is_some_and(|t| t.active() && t.kind == num) {
        copy_paint_from(world, i, min_j, i, j);
    }
}

/// `WorldGen.PlaceTile`'s flower arm (`WorldGen.cs:60104-60178`, kinds
/// 3/24/110/201/637): the `IsFitToPlaceFlowerIn` soil gate, the thorn
/// conversions (24→32 / 201→352 at `Next(13)`), the planter-box style list,
/// the wall-gated odd-frame rolls and the plain `Next(6)` frame. RNG order
/// is the C# chain verbatim; the thorn branches run their own `:60112`/
/// `:60118` `SquareTileFrame` and the caller runs `PlaceTile`'s tail frame
/// (`:60858`). Shared by the overworld plant rolls and the underground
/// slice's `PlaceTile(i, minJ, num3)` (`:75198`).
pub(crate) fn place_flower_tile(
    world: &mut World,
    i: i32,
    j: i32,
    num: u16,
    rng: &mut UnifiedRandom,
) {
    place_flower_tile_sink(world, i, j, num, rng, None);
}

/// [`place_flower_tile`] with the growth-kill sink threaded (A05-0098): the
/// thorn branches' `SquareTileFrame` (`:60112`/`:60118`) hand their `Check*`
/// kill records to the caller's sink.
pub(super) fn place_flower_tile_sink(
    world: &mut World,
    i: i32,
    j: i32,
    num: u16,
    rng: &mut UnifiedRandom,
    mut sink: Option<&mut dyn super::GrowthSink>,
) {
    // `:60051-60069`: the PlaceTile liquid gate — 3/24/201/637 sit in the
    // `:60065` refusal list (110 does NOT). The C# test is `tile.liquid > 0 ||
    // tile.checkingLiquid()`: the checking-liquid half is the transient
    // `LiquidSystem` bit (`liquid.rs::checking_snapshot`), snapshotted into
    // `World::checking_liquid` by the app's runtime liquid/growth ticks and
    // read back through `World::is_checking_liquid`; worldgen/edit callers
    // with no `LiquidSystem` have an empty snapshot (false, the C# gen-time
    // value).
    if matches!(num, 3 | 24 | 201 | 637)
        && (world.tile(i, j).is_some_and(|t| t.liquid > 0) || world.is_checking_liquid(i, j))
    {
        return;
    }
    // `PlaceTile`'s pre-dispatch `Clear(Tile | TilePaint | Slope)`
    // (`WorldGen.cs:60070-60073`): runs before the flower arm's fit gate
    // (`:60106`), so a refused placement still clears the inactive target.
    if world.tile(i, j).is_some_and(|t| !t.active()) {
        if let Some(t) = world.tile_mut(i, j) {
            t.kind = 0;
            t.frame_x = 0;
            t.frame_y = 0;
            t.set_paint(0);
            t.set_slope(0);
            t.flags &= !(FLAG_HALF_BRICK | FLAG_FULLBRIGHT);
        }
        world.set_invisible_block(i, j, false);
    }
    if !is_fit_to_place_flower_in(world, i, j, num) {
        return;
    }
    // `:60108-60119`: the thorn conversions draw Next(13) for 24/201 only;
    // each branch runs its own `SquareTileFrame(i, j)` (the PlaceTile tail
    // then frames the active cell a second time).
    if num == 24 && rng.next_max(13) == 0 {
        write_plant(world, i, j, 32, 0);
        super::decorations::square_tile_frame_runtime(
            world, i, j, true, rng, super::reborrow_sink(&mut sink),
        );
        return;
    }
    if num == 201 && rng.next_max(13) == 0 {
        write_plant(world, i, j, 352, 0);
        super::decorations::square_tile_frame_runtime(
            world, i, j, true, rng, super::reborrow_sink(&mut sink),
        );
        return;
    }
    // `:60120-60139`: the planter boxes 78/380/579 — the 22-style list, the
    // 21+ multiples re-roll Next(3).
    let below_kind = world.tile(i, j + 1).map(|t| t.kind).unwrap_or(0);
    if matches!(below_kind, 78 | 380 | 579) {
        let mut num2 = rng.next_from_slice(&[
            6, 7, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 24, 27, 30, 33, 36, 39, 42,
        ]);
        if matches!(num2, 21 | 24 | 27 | 30 | 33 | 36 | 39 | 42) {
            num2 += rng.next_max(3);
        }
        write_plant(world, i, j, num, (num2 * 18) as i16);
        return;
    }
    // `:60140-60176`: the wall arm — both the cell's and the soil's wall in
    // `WallID.Sets.AllowsPlantsToGrow`.
    let wall_ok = world
        .tile(i, j)
        .is_some_and(|t| super::trees::allows_plants_to_grow(t.wall))
        && world
            .tile(i, j + 1)
            .is_some_and(|t| super::trees::allows_plants_to_grow(t.wall));
    if wall_ok {
        // `:60142`: `Next(50) == 0 || ((24 || 201) && Next(40) == 0)` — the
        // second draw only for the evil flowers when the first misses.
        if rng.next_max(50) == 0 || (matches!(num, 24 | 201) && rng.next_max(40) == 0) {
            let fx = if num == 201 { 270 } else { 144 };
            write_plant(world, i, j, num, fx);
        } else if rng.next_max(35) == 0
            || world.tile(i, j).is_some_and(|t| (63..=70).contains(&t.wall))
        {
            // `:60159-60167`: the per-flower style lists.
            let mut num3 = rng.next_from_slice(&[6, 7, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20]);
            if num == 201 {
                num3 = rng.next_from_slice(&[
                    6, 7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 18, 19, 20, 21, 22,
                ]);
            }
            if num == 637 {
                num3 = rng.next_from_slice(&[6, 7, 8, 9, 10]);
            }
            write_plant(world, i, j, num, (num3 * 18) as i16);
        } else {
            // `:60174`: the plain frame roll.
            let fx = (rng.next_max(6) * 18) as i16;
            write_plant(world, i, j, num, fx);
        }
    }
}

/// The plant cell write (`PlaceTile`'s `tile.active(true); tile.type = num;
/// tile.frameX = …`): the C# `Clear(Tile | TilePaint | Slope)`
/// (`WorldGen.cs:60070-60073`) runs only on an inactive target, so an
/// already-active cell keeps its frameY, paint, Glow (`fullbrightBlock`),
/// Echo (`invisibleBlock`) coating, slope and halfBrick; only the inactive
/// target is reset (wall with paint/coatings, liquid and wiring survive in
/// both cases). A05-0177.
///
/// No `frame_important[kind]` write: `Main.tileFrameImportant` is the static
/// boot table (`Main.cs:1530`, never assigned outside `Main.cs`); the
/// `boot_statics` mirror sets the true kinds (3/24/61/110/201/637/...), and
/// the thorn kinds 32/352/69 are `false` in the registry table.
pub(super) fn write_plant(world: &mut World, i: i32, j: i32, kind: u16, frame_x: i16) {
    let idx = world.index(i, j);
    // A05-0177 / `WorldGen.cs:60070-60073`: `if (!tile.active()) tile.Clear(
    // Tile | TilePaint | Slope)`. `Clear(Tile)`: active(false)/type 0/frameX
    // 0/frameY 0. `Clear(TilePaint)`: `ClearBlockPaintAndCoating` — color(0),
    // fullbrightBlock(false), invisibleBlock(false). The wall bits in
    // `extras` (0x1F wall paint, 0x40 invisibleWall, 0x80 fullbrightWall)
    // survive; only the block Echo bit 0x20 is cleared. `Clear(Slope)`:
    // slope(0) + halfBrick(false). `meta = 0` zeroes the slope and paint
    // together. An active target (PlaceTile on a cuttable/breakable plant)
    // skips the Clear: only active/kind/frameX are written.
    let tile = &mut world.tiles[idx];
    let was_active = tile.active();
    tile.flags |= FLAG_ACTIVE;
    tile.kind = kind;
    tile.frame_x = frame_x;
    if !was_active {
        tile.flags &= !(FLAG_HALF_BRICK | FLAG_FULLBRIGHT);
        tile.frame_y = 0;
        tile.meta = 0;
        let extras = world.extras_at(idx);
        if extras & 0x20 != 0 {
            world.set_extras_at(idx, extras & !0x20);
        }
    }
}

/// `WorldGen.IsFitToPlaceFlowerIn` (`WorldGen.cs:58820-58840`): the soil
/// below must be active, flat and of the flower's own family (the planter
/// boxes count for the plain flower 3); the ash soil 633 accepts only 637.
pub fn is_fit_to_place_flower_in(world: &World, x: i32, y: i32, num: u16) -> bool {
    if y < 1 || y > world.height as i32 - 1 {
        return false;
    }
    let Some(t) = world.tile(x, y + 1) else {
        return false;
    };
    if !(t.active() && t.slope() == 0 && !t.half_brick()) {
        return false;
    }
    let soil_ok = (matches!(t.kind, 2 | 78 | 380 | 477 | 579) && num == 3)
        || (matches!(t.kind, 23 | 661) && num == 24)
        || (matches!(t.kind, 109 | 492) && num == 110)
        || (matches!(t.kind, 199 | 662) && num == 201);
    if !soil_ok {
        if t.kind == 633 {
            return num == 637;
        }
        return false;
    }
    true
}

/// `WorldGen.InWorld(i, j, 10)` — the 10-tile margin the spread scans use.
/// The `UpdateWorld_GrassGrowth` entry guard (`:75103`) sits BEFORE the
/// `if (underground)` split, so it binds the overworld switch too.
pub(super) fn in_world_10(world: &World, i: i32, j: i32) -> bool {
    i >= 10 && j >= 10 && i < world.width as i32 - 10 && j < world.height as i32 - 10
}

/// The overworld jungle arm (`WorldGen.cs:75584-75646`, `case 60`): the
/// `Next(7)` plant-61 roll, ELSE the `Next(500)` tree roll (the above cell
/// free or a 61/74/69 plant), ELSE the `Next(25)` jungle-rose roll (dry cell
/// above) — the if/else-if chain draws only until a branch is taken. The
/// 3×3 scan spreads the jungle grass over the mud 59 neighbours
/// (`:75626-75640`, no InWorld guard — the C# reads the raw cells).
pub(super) fn overworld_jungle_growth(
    world: &mut World,
    i: i32,
    j: i32,
    min_i: i32,
    max_i: i32,
    min_j: i32,
    max_j: i32,
    rng: &mut UnifiedRandom,
    mut sink: Option<&mut dyn super::GrowthSink>,
    players: &[(bool, f32, f32, f32, f32)],
) {
    // `:75103`: the entry guard binds the overworld switch too.
    if !in_world_10(world, i, j) {
        return;
    }
    // The C# arm (`:75584-75646`) has no `nactive()` test of its own: the
    // `liquid > 32` call site (`:72987-73002`) gates only `active()`, and the
    // `nactive()` restriction lives in the dispatcher's grass pass
    // (`growth.rs:1288`). An actuated (FLAG_INACTIVE) kind-60 tile under deep
    // liquid therefore still grows — the old arm-level guard diverged.
    // `:75625`: the mud→jungle-grass conversions inherit the source colours.
    let color = block_color_at(world, i, j);
    let above_active = world.tile(i, min_j).is_some_and(|t| t.active());
    // `:75586`: `!active && Next(7) == 0` → PlaceTile(61).
    if !above_active && rng.next_max(7) == 0 {
        // The `WorldGen.PlaceTile` num-61 arm (`:60179-60227`): the flat
        // 60/226 soil gate, then the thorn/bamboo/flower frame ladder.
        // The `:75589-75592` paint copy is gated on the cell taking.
        place_jungle_plant_tile(world, i, min_j, rng, super::reborrow_sink(&mut sink));
        // `WorldGen.PlaceTile`'s tail (`:60852-60858`): an active cell runs
        // `SquareTileFrame(i, minJ)` (the thorn 69 already ran its own
        // `:60193` frame, so it is framed twice like the C#).
        if world.tile(i, min_j).is_some_and(|t| t.active()) {
            super::decorations::square_tile_frame_runtime(
                world, i, min_j, true, rng, super::reborrow_sink(&mut sink),
            );
        }
        if world.tile(i, min_j).is_some_and(|t| t.active()) {
            copy_paint_from(world, i, min_j, i, j);
        }
    } else if rng.next_max(500) == 0
        && (!above_active
            || world
                .tile(i, min_j)
                .is_some_and(|t| matches!(t.kind, 61 | 74 | 69)))
    {
        // `:75598-75604`: the tree roll — `TryGrowingTreeByType(5, i, j) &&
        // PlayerLOS(i, j)` (short-circuit: LOS is read only on success), then
        // `TreeGrowFXCheck(i, j - 1)`.
        let grew = super::trees::try_growing_tree_by_type_runtime(world, 5, i, j, rng);
        if grew {
            // `if (Main.netMode == 2) NetMessage.SendTileSquare(-1, i - 1,
            // j - num2, 3, num2)` (`:30551-30554`).
            if let Some((sx, sy, sw, sh)) = super::trees::grown_tree_tile_square(world, i, j) {
                if let Some(sink) = super::reborrow_sink(&mut sink) {
                    sink.tile_square(world, rng, sx, sy, sw, sh);
                }
            }
            if crate::tree::player_los(i, j, players)
                && crate::tree::tree_grow_fx_check(world, i, j - 1).is_some()
            {
                if let Some(sink) = super::reborrow_sink(&mut sink) {
                    sink.tree_grow_fx(world, rng, i, j - 1);
                }
            }
        }
    } else if rng.next_max(25) == 0
        && world.tile(i, min_j).is_some_and(|t| t.liquid == 0)
    {
        // `:75605-75623`: the jungle rose 233 — the 3-wide style first
        // (`Next(8)`), the 2-wide fallback (`Next(12)`, styleY 1) when the
        // cell did not take.
        super::jungle::place_jungle_plant(world, i, min_j, 233, rng.next_max(8), 0, true, rng);
        if !world.tile(i, min_j).is_some_and(|t| t.kind == 233) {
            super::jungle::place_jungle_plant(world, i, min_j, 233, rng.next_max(12), 1, true, rng);
        }
    }
    // The 3×3 mud→jungle-grass scan (`:75626-75640`).
    let mut flag9 = false;
    for num21 in min_i..max_i {
        for num22 in min_j..max_j {
            if (i != num21 || j != num22)
                && world
                    .tile(num21, num22)
                    .is_some_and(|t| t.active() && t.kind == 59)
            {
                spread_grass_colored(world, num21, num22, 59, 60, color, rng, super::reborrow_sink(&mut sink));
                // `:75633-75637`: the caller-side `SquareTileFrame` after the
                // nested `SpreadGrass` took the jungle grass.
                if world.tile(num21, num22).is_some_and(|t| t.kind == 60) {
                    super::decorations::square_tile_frame_runtime(
                        world, num21, num22, true, rng, super::reborrow_sink(&mut sink),
                    );
                    flag9 = true;
                }
            }
        }
    }
    // `:75641-75644`: `if ((Main.netMode == 2) & flag9)
    // NetMessage.SendTileSquare(-1, i, j, 3)` — centred 3×3, host only.
    if flag9 {
        if let Some(sink) = super::reborrow_sink(&mut sink) {
            sink.tile_square(world, rng, i - 1, j - 1, 3, 3);
        }
    }
}

/// `WorldGen.PlaceTile`'s num-61 arm (`WorldGen.cs:60179-60227`): the jungle
/// plant 61 on flat jungle grass 60 / jungle-plant 226 soil. The frame
/// ladder: the thorn 69 at `Next(16)` (surface-only, not on 226), the
/// bamboo-tip frames 144/162 at `Next(60)`/`Next(230)` (the `&` conjunction
/// draws even when the depth gate is off), the `Next(15)` odd-frame arm
/// (`Next(3)` then `Next(2)`/`Next(13)`) and the plain `Next(6)` frame.
/// `flag2` = below the rock layer (the port has no remix worldgen flag —
/// the REMIX seed flag stands in, the trees.rs precedent). Shared by the
/// overworld case-60/226 rolls and the underground slice's `PlaceTile`
/// (`:75198`); the caller's paint copy is gated on the placed type.
pub(super) fn place_jungle_plant_tile(
    world: &mut World,
    i: i32,
    j: i32,
    rng: &mut UnifiedRandom,
    mut sink: Option<&mut dyn super::GrowthSink>,
) {
    // `WorldGen.PlaceTile`'s pre-dispatch `Clear(Tile | TilePaint | Slope)`
    // (`WorldGen.cs:60070-60073`): an inactive target is cleared BEFORE the
    // num-61 soil gate (`:60181`), so a refused placement still wipes the
    // stale kind/frames/paint/Glow/Echo/slope/half-brick (wall, liquid and
    // wiring survive).
    if world.tile(i, j).is_some_and(|t| !t.active()) {
        if let Some(t) = world.tile_mut(i, j) {
            t.kind = 0;
            t.frame_x = 0;
            t.frame_y = 0;
            t.set_paint(0);
            t.set_slope(0);
            t.flags &= !(FLAG_HALF_BRICK | FLAG_FULLBRIGHT);
        }
        world.set_invisible_block(i, j, false);
    }
    let Some(below) = world.tile(i, j + 1) else {
        return;
    };
    if !(j + 1 < world.height as i32
        && below.active()
        && below.slope() == 0
        && !below.half_brick()
        && matches!(below.kind, 60 | 226))
    {
        return;
    }
    let flag = below.kind == 226;
    let remix = world.seeds.contains(crate::seeds::SeedFlags::REMIX);
    let mut flag2 = (j as f64) > world.rock_layer || remix;
    if flag {
        flag2 = false;
    }
    // `:60189`: the thorn conversion — Next(16) drawn only above the world
    // surface and not on 226 (the `&&` order: roll, surface, !flag).
    if rng.next_max(16) == 0 && (j as f64) > world.world_surface && !flag {
        write_plant(world, i, j, 69, 0);
        // `:60193`: the `SquareTileFrame(i, j)` right after the type-69 write
        // (69 is not frame-important — the caller's PlaceTile tail at
        // `:60858` frames the active cell a second time).
        super::decorations::square_tile_frame_runtime(
            world, i, j, true, rng, super::reborrow_sink(&mut sink),
        );
        return;
    }
    // `:60195-60206`: the `&` conjunctions — BOTH draws happen regardless of
    // flag2 (the C# `&` is non-short-circuiting).
    if (rng.next_max(60) == 0) & flag2 {
        write_plant(world, i, j, 61, 144);
        return;
    }
    if (rng.next_max(230) == 0) & flag2 {
        write_plant(world, i, j, 61, 162);
        return;
    }
    // `:60207-60225`: the odd-frame arm, then the plain frame.
    if rng.next_max(15) == 0 && !flag {
        let fx = if rng.next_max(3) != 0 {
            (rng.next_max(2) * 18 + 108) as i16
        } else {
            (rng.next_max(13) * 18 + 180) as i16
        };
        write_plant(world, i, j, 61, fx);
        return;
    }
    let fx = (rng.next_max(6) * 18) as i16;
    write_plant(world, i, j, 61, fx);
}

/// The overworld jungle-plant arm (`WorldGen.cs:75647-75660`, `case 226`):
/// the `Next(7)` plant-61 roll behind the free-above gate AND the
/// `TooManyJunglePlantsNearby` density veto (the C# `&&` order: the roll
/// draws before the scan). No spread scan — the 226 tile is not a grass.
pub(super) fn overworld_jungle_plant_growth(
    world: &mut World,
    i: i32,
    j: i32,
    min_j: i32,
    rng: &mut UnifiedRandom,
    mut sink: Option<&mut dyn super::GrowthSink>,
) {
    // `:75103`: the entry guard binds the overworld switch too.
    if !in_world_10(world, i, j) {
        return;
    }
    // The C# arm (`:75647-75660`) has no `nactive()` test of its own: the
    // `liquid > 32` call site (`:72987-73002`) gates only `active()`, and the
    // `nactive()` restriction lives in the dispatcher's grass pass
    // (`growth.rs:1288`). An actuated kind-226 tile under deep liquid still
    // grows — the old arm-level guard diverged.
    if !world.tile(i, min_j).is_some_and(|t| t.active())
        && rng.next_max(7) == 0
        && !super::jungle::too_many_jungle_plants_nearby(world, i, min_j, 2)
    {
        place_jungle_plant_tile(world, i, min_j, rng, super::reborrow_sink(&mut sink));
        // `WorldGen.PlaceTile`'s tail (`:60852-60858`): an active cell runs
        // `SquareTileFrame(i, minJ)` before the caller's paint copy.
        if world.tile(i, min_j).is_some_and(|t| t.active()) {
            super::decorations::square_tile_frame_runtime(
                world, i, min_j, true, rng, super::reborrow_sink(&mut sink),
            );
        }
        // `:75651-75654`: the paint copy on the cell taking.
        if world.tile(i, min_j).is_some_and(|t| t.active()) {
            copy_paint_from(world, i, min_j, i, j);
        }
    }
}

/// `Tile.CopyPaintAndCoating(other)` — copies only the paint bits and the
/// Glow/Echo coating (`Tile.cs::CopyPaintAndCoating`); the source cell's
/// slope/half-brick (packed into `meta`) is NOT copied, so a placed plant
/// stays flat on sloped ground.
pub(super) fn copy_paint_from(world: &mut World, dx: i32, dy: i32, sx: i32, sy: i32) {
    let (di, si) = (world.index(dx, dy), world.index(sx, sy));
    super::copy_paint_and_coating(world, di, si);
}

/// The overworld ash arm (`WorldGen.cs:75661-75697`, `case 633`): the
/// `Next(10)` plant-637 roll (the free-above gate first — no draw when the
/// cell is occupied), then the 3×3 ash-grass spread over the ash 57
/// neighbours. The paint copy is gated on the placed type (`:75666`).
pub(super) fn overworld_ash_growth(
    world: &mut World,
    i: i32,
    j: i32,
    min_i: i32,
    max_i: i32,
    min_j: i32,
    max_j: i32,
    rng: &mut UnifiedRandom,
    mut sink: Option<&mut dyn super::GrowthSink>,
) {
    // `:75103`: the entry guard binds the overworld switch too.
    if !in_world_10(world, i, j) {
        return;
    }
    // The callers gate on `nactive()` (`:72216`/`:73252`).
    if world.tile(i, j).is_some_and(|t| t.inactive()) {
        return;
    }
    // `:75675`: the ash→ash-grass conversions inherit the source colours.
    let color = block_color_at(world, i, j);
    if !world.tile(i, min_j).is_some_and(|t| t.active()) && rng.next_max(10) == 0 {
        place_flower_above(world, i, j, min_j, 637, rng, super::reborrow_sink(&mut sink));
    }
    // The 3×3 ash→ash-grass scan (`:75676-75691`).
    let mut flag6 = false;
    for num11 in min_i..max_i {
        for num12 in min_j..max_j {
            if (i != num11 || j != num12)
                && world
                    .tile(num11, num12)
                    .is_some_and(|t| t.active() && t.kind == 57)
            {
                spread_grass_colored(world, num11, num12, 57, 633, color, rng, super::reborrow_sink(&mut sink));
                // `:75684-75688`: the caller-side `SquareTileFrame` after the
                // nested `SpreadGrass` took the ash grass.
                if world.tile(num11, num12).is_some_and(|t| t.kind == 633) {
                    super::decorations::square_tile_frame_runtime(
                        world, num11, num12, true, rng, super::reborrow_sink(&mut sink),
                    );
                    flag6 = true;
                }
            }
        }
    }
    // `:75692-75695`: `if ((Main.netMode == 2) & flag6)
    // NetMessage.SendTileSquare(-1, i, j, 3)` — centred 3×3, host only.
    if flag6 {
        if let Some(sink) = super::reborrow_sink(&mut sink) {
            sink.tile_square(world, rng, i - 1, j - 1, 3, 3);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::Tile;

    fn world() -> World {
        let mut w = World::new("t".into(), 4200, 400);
        w.world_surface = 250.0;
        w.rock_layer = 300.0;
        w
    }

    fn put(w: &mut World, x: i32, y: i32, kind: u16) {
        let i = w.index(x, y);
        w.tiles[i] = Tile { kind, flags: FLAG_ACTIVE, ..Default::default() };
    }

    /// W4-g42 D2: the overworld kind-2 plant roll is `Next(12)` (NOT the
    /// underground table's maxValue 1) and the flower write rides the
    /// `PlaceTile` flower ladder (`:60104-60176`). Wall 0 IS in
    /// `WallID.Sets.AllowsPlantsToGrow` (`WallID.cs:97`), so the wall arm
    /// runs even with no wall: `Next(50)` → (miss) `Next(35)` → (miss)
    /// `Next(6)` plain frame. Stream-pinned per seed.
    #[test]
    fn w4_g42_d2_overworld_plain_grass_plant_roll_and_frame_draws() {
        let mut placed = false;
        for seed in 1i32..400 {
            let mut w = world();
            put(&mut w, 100, 200, 2); // the grass source, no walls
            let mut rng = UnifiedRandom::new(seed);
            let mut witness = UnifiedRandom::new(seed);
            overworld_grass_growth(&mut w, 100, 200, 99, 102, 199, 202, true, &mut rng, None);
            let roll = witness.next_max(12);
            if roll == 0 {
                // The flower ladder: Next(50), then Next(35) on the miss,
                // then the plain Next(6) frame (wall 0 is not 63..70).
                // The written frame per arm (`WorldGen.cs:60152`/`:60159-60168`
                // /`:60174`): 144 on the Next(50) hit, `style * 18` on the
                // Next(35) hit's 14-item list, `Next(6) * 18` otherwise.
                let odd = witness.next_max(50);
                let mut expected_fx = 144i16;
                if odd != 0 {
                    let listed = witness.next_max(35);
                    if listed != 0 {
                        expected_fx = (witness.next_max(6) * 18) as i16;
                    } else {
                        const STYLE: [i32; 14] =
                            [6, 7, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20];
                        expected_fx = (STYLE[witness.next_max(14) as usize] * 18) as i16;
                    }
                }
                assert!(
                    w.tile(100, 199).is_some_and(|t| t.active() && t.kind == 3),
                    "seed {seed}: the hit places the flower 3"
                );
                assert_eq!(
                    w.tile(100, 199).unwrap().frame_x,
                    expected_fx,
                    "seed {seed}: the flower frame matches the branch that hit"
                );
                placed = true;
            } else {
                assert!(
                    !w.tile(100, 199).is_some_and(|t| t.active()),
                    "seed {seed}: the miss places nothing"
                );
            }
            assert_eq!(rng, witness, "seed {seed}: the draw chain matches");
        }
        assert!(placed, "some stream hits the Next(12) roll");
    }

    /// W4-g42 D2: the overworld spread ladder — the corrupt grass 23
    /// converts the plain grass 2 neighbour (`:75483`, the infection arm
    /// the underground slice never ran on the surface) and the mud twin
    /// 661 spreads over the mud 59 (`:75479`). The thorn remap 32→23
    /// returns early when the spread is frozen (`:75426-75431`).
    #[test]
    fn w4_g42_d2_overworld_evil_ladder_converts_grass_and_mud() {
        let mut w = world();
        put(&mut w, 100, 200, 23); // the corrupt source
        put(&mut w, 101, 200, 2); // the plain-grass neighbour
        put(&mut w, 102, 200, 59); // the mud neighbour (air above → exposed)
        let mut rng = UnifiedRandom::new(7);
        overworld_grass_growth(&mut w, 100, 200, 99, 103, 199, 201, true, &mut rng, None);
        assert_eq!(w.tile(101, 200).unwrap().kind, 23, "the plain grass corrupts");
        assert_eq!(w.tile(102, 200).unwrap().kind, 661, "the mud grows the corrupt twin");
        // The frozen spread: the thorn 32 remaps to 23 then RETURNS — no
        // conversion, and the Next(3) thorn roll of the caller still runs
        // (the C# returns from GrassGrowth, not from the caller).
        let mut w2 = world();
        put(&mut w2, 100, 200, 32);
        put(&mut w2, 101, 200, 2);
        let mut rng2 = UnifiedRandom::new(7);
        let mut witness = UnifiedRandom::new(7);
        overworld_grass_growth(&mut w2, 100, 200, 99, 102, 199, 202, false, &mut rng2, None);
        assert_eq!(w2.tile(101, 200).unwrap().kind, 2, "the frozen spread converts nothing");
        assert_eq!(rng2, witness, "the thorn arm draws nothing (no plant row for 32)");
    }

    /// W4-g42 D2: the overworld jungle case-60 draw ladder — the `Next(7)`
    /// plant roll, ELSE `Next(500)` tree, ELSE `Next(25)` rose (`:75586-
    /// 75623`). With the cell above OCCUPIED by a non-plant tile the first
    /// arm's gate fails without a draw, the Next(500) draws (a hit still
    /// misses the plant gate — the stone is no 61/74/69), the Next(25)
    /// draws; a rose-gate hit draws Next(8) + Next(12) (both placements
    /// refuse on the stone in the box — no further draws).
    #[test]
    fn w4_g42_d2_overworld_jungle_draw_order_when_the_above_is_blocked() {
        let mut w = world();
        put(&mut w, 100, 200, 60); // the jungle grass
        put(&mut w, 100, 199, 1); // a stone block above — no plant, no tree
        let mut rng = UnifiedRandom::new(11);
        let mut witness = UnifiedRandom::new(11);
        overworld_jungle_growth(&mut w, 100, 200, 99, 102, 199, 202, &mut rng, None, &[]);
        let _tree_roll = witness.next_max(500);
        let rose = witness.next_max(25);
        if rose == 0 {
            let _style3 = witness.next_max(8);
            let _style2 = witness.next_max(12);
        }
        assert_eq!(rng, witness, "Next(500), Next(25), then the rose styles on a hit");
        // The free-above control: the Next(7) draws FIRST; on a miss the
        // Next(500) follows, and on its miss the Next(25) rose gate (the
        // rose placements refuse — no solid-60 ground under the side
        // columns — so a rose hit draws Next(8) + Next(12) and no more).
        let mut saw_chain = false;
        for seed in 1i32..400 {
            let mut w2 = world();
            put(&mut w2, 100, 200, 60);
            let mut rng = UnifiedRandom::new(seed);
            let mut witness = UnifiedRandom::new(seed);
            overworld_jungle_growth(&mut w2, 100, 200, 99, 102, 199, 202, &mut rng, None, &[]);
            let plant = witness.next_max(7);
            if plant != 0 {
                let tree = witness.next_max(500);
                if tree != 0 {
                    let rose = witness.next_max(25);
                    if rose == 0 {
                        let _s3 = witness.next_max(8);
                        let _s2 = witness.next_max(12);
                    }
                    assert_eq!(rng, witness, "seed {seed}: Next(7), Next(500), Next(25) + rose styles");
                    saw_chain = true;
                }
            }
        }
        assert!(saw_chain, "some stream walks the full miss chain");
    }

    /// W4-g42 D2: the overworld ash case-633 — the `Next(10)` plant-637
    /// roll draws only when the cell above is free; on a hit the flower
    /// ladder runs (wall 0 is in the plant set — the Next(50)/Next(35)/
    /// Next(6) chain, the 637 style list is 5 items). The 3×3 scan spreads
    /// the ash grass over the ash 57 neighbours (`:75681-75684`).
    #[test]
    fn w4_g42_d2_overworld_ash_plant_roll_and_spread() {
        let mut hit = false;
        for seed in 1i32..400 {
            let mut w = world();
            put(&mut w, 100, 200, 633);
            put(&mut w, 101, 200, 57); // the ash neighbour
            let mut rng = UnifiedRandom::new(seed);
            let mut witness = UnifiedRandom::new(seed);
            overworld_ash_growth(&mut w, 100, 200, 99, 102, 199, 202, &mut rng, None);
            let roll = witness.next_max(10);
            if roll == 0 {
                let odd = witness.next_max(50);
                if odd != 0 {
                    let listed = witness.next_max(35);
                    if listed != 0 {
                        let _frame = witness.next_max(6);
                    } else {
                        let _ = witness.next_max(14); // the unconditional flower list (`:60159`)
                        let _style = witness.next_max(5); // the 637 list
                    }
                }
                hit = true;
            }
            // c28225/c28259: the ash-57 conversion's two `SquareTileFrame`
            // centre resets draw `Next(0, 3)` each from the caller's genRand
            // after the plant arm: the `SpreadGrass`-internal `:76056` frame,
            // then the caller-side `:75686` frame.
            let _inner_spread_frame = witness.next_range(0, 3);
            let _caller_spread_frame = witness.next_range(0, 3);
            assert_eq!(rng, witness, "seed {seed}: the draw chain matches");
            assert_eq!(w.tile(101, 200).unwrap().kind, 633, "the ash spreads over the ash soil");
        }
        assert!(hit, "some stream hits the Next(10) roll");
        // The occupied-above control: no draw at all.
        let mut w2 = world();
        put(&mut w2, 100, 200, 633);
        put(&mut w2, 100, 199, 1);
        let mut rng2 = UnifiedRandom::new(7);
        let witness2 = UnifiedRandom::new(7);
        overworld_ash_growth(&mut w2, 100, 200, 99, 102, 199, 202, &mut rng2, None);
        assert_eq!(rng2, witness2, "the occupied cell above spends no draw");
    }

    /// W4-g42 D2: the overworld case-226 density veto — the `Next(7)` roll
    /// draws BEFORE the `TooManyJunglePlantsNearby` scan (`:75648`'s `&&`
    /// order), and three 61/74 plants in the ±9×±5 box refuse the placement.
    #[test]
    fn w4_g42_d2_overworld_jungle_plant_density_veto_spends_the_roll() {
        let mut w = world();
        put(&mut w, 100, 200, 226);
        // Three jungle plants inside the box (the cap is 2).
        put(&mut w, 96, 198, 61);
        put(&mut w, 104, 198, 74);
        put(&mut w, 100, 196, 61);
        let mut placed_any = false;
        for seed in 1i32..200 {
            let mut rng = UnifiedRandom::new(seed);
            let mut witness = UnifiedRandom::new(seed);
            overworld_jungle_plant_growth(&mut w, 100, 200, 199, &mut rng, None);
            let _roll = witness.next_max(7);
            assert_eq!(rng, witness, "seed {seed}: the roll draws, the veto adds none");
            if w.tile(100, 199).is_some_and(|t| t.active()) {
                placed_any = true;
            }
        }
        assert!(!placed_any, "the crowded box never places");
    }

    /// W4-g42 GROWTH FINAL: the `:75103` InWorld(i,j,10) entry guard binds
    /// the OVERWORLD switch too (it sits before the `if (underground)`
    /// split) — a grass cell at the margin draws NOTHING. The `nactive()`
    /// caller gate (`:72216`/`:73252`) folds in as well for the grass arm:
    /// an actuated grass grows nothing through it (the arm-level guard is
    /// redundant with the dispatcher's `!inactive`, but the C# has no
    /// arm-level test, so the liquid-branch jungle arms below do grow).
    #[test]
    fn w4_g42_final_the_overworld_entry_guards_skip_margin_and_actuated() {
        // The margin: the kind-2 cell at (100, 9) — outside InWorld(10).
        let mut w = world();
        put(&mut w, 100, 9, 2);
        let mut rng = UnifiedRandom::new(5);
        let witness = UnifiedRandom::new(5);
        overworld_grass_growth(&mut w, 100, 9, 99, 102, 8, 11, true, &mut rng, None);
        assert_eq!(rng, witness, "the margin cell draws nothing");
        // The actuated control: the same cell in-world but actuated.
        let mut w = world();
        put(&mut w, 100, 200, 2);
        let i = w.index(100, 200);
        w.tiles[i].flags |= crate::tile::FLAG_INACTIVE;
        put(&mut w, 101, 200, 0); // the dirt neighbour the arm would convert
        let mut rng = UnifiedRandom::new(5);
        let witness = UnifiedRandom::new(5);
        overworld_grass_growth(&mut w, 100, 200, 99, 102, 199, 202, true, &mut rng, None);
        assert_eq!(rng, witness, "the actuated cell draws nothing");
        assert_eq!(w.tile(101, 200).unwrap().kind, 0, "no spread off the actuated grass");
        // The liquid-arm control: an actuated (FLAG_INACTIVE) kind-60 cell is
        // still grown by the arm — the C# `liquid > 32` branch (`:72987-73002`)
        // gates only `active()`, and `UpdateWorld_GrassGrowth` itself
        // (`:75101-75106`) has no `nactive()` test. With a stone above the
        // Next(7) gate short-circuits and the chain is Next(500) → Next(25) +
        // the rose styles (`:75586-75623`); the old arm-level guard skipped it.
        let mut wl = world();
        put(&mut wl, 100, 200, 60);
        let idx = wl.index(100, 200);
        wl.tiles[idx].liquid = 64; // the `liquid > 32` branch
        wl.tiles[idx].flags |= crate::tile::FLAG_INACTIVE;
        put(&mut wl, 100, 199, 1); // a stone block above — the plant gate misses
        let mut rngl = UnifiedRandom::new(5);
        let mut witnessl = UnifiedRandom::new(5);
        overworld_jungle_growth(&mut wl, 100, 200, 99, 102, 199, 202, &mut rngl, None, &[]);
        let _tree = witnessl.next_max(500);
        let rose = witnessl.next_max(25);
        if rose == 0 {
            let _s3 = witnessl.next_max(8);
            let _s2 = witnessl.next_max(12);
        }
        assert_eq!(rngl, witnessl, "the actuated kind-60 under deep liquid still grows");
    }

    /// c3055 (`15/a15-098`): `write_plant` must not mark the placed kind
    /// frame-important. `Main.tileFrameImportant` (`Main.cs:1530`) is a
    /// static table; the thorn kinds 32 (flower 24 conversion), 352 (201
    /// conversion) and 69 (jungle 61 thorn) are `false` there
    /// (`tileobject::FRAME_IMPORTANT`), so the per-world mirror stays false.
    #[test]
    fn c3055_write_plant_does_not_mark_thorns_frame_important() {
        let mut w = world();
        w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        for (x, kind) in [(100i32, 32u16), (101, 352), (102, 69), (103, 61)] {
            write_plant(&mut w, x, 200, kind, 0);
            assert!(
                !w.frame_important[kind as usize],
                "write_plant must not flip frame_important[{kind}]"
            );
        }
        // The C# PlaceTile never mutates the static table at all, so a fresh
        // world keeps the table's exact length and zeros.
        assert_eq!(w.frame_important.len(), crate::tiledata::TILE_COUNT);
        assert!(w.frame_important.iter().all(|&b| !b));
    }

    /// c3055 (`15/a15-099`): `WorldGen.cs:60070-60073` runs
    /// `Clear(Tile | TilePaint | Slope)` on the inactive target before the
    /// write. TilePaint clears the block color + Glow (`fullbrightBlock`) +
    /// Echo (`invisibleBlock`); Slope clears slope + halfBrick; the wall
    /// (and its paint/wall coatings), liquid and wiring survive.
    #[test]
    fn c3055_write_plant_clears_block_paint_slope_halfbrick_and_coatings() {
        let mut w = world();
        let idx = w.index(100, 200);
        w.tiles[idx] = Tile {
            kind: 0,
            wall: 42,
            frame_x: 111,
            frame_y: 222,
            liquid: 128,
            flags: FLAG_FULLBRIGHT | FLAG_HALF_BRICK,
            meta: 0,
            wall_frame: 0,
            ..Default::default()
        };
        w.tiles[idx].set_paint(7);
        w.tiles[idx].set_slope(2);
        w.tiles[idx].set_wall_frame(3, 2);
        // Wall paint 5 + block Echo 0x20 + wall Echo 0x40 + wall Glow 0x80.
        w.set_extras_at(idx, 0x05 | 0x20 | 0x40 | 0x80);

        write_plant(&mut w, 100, 200, 3, 144);

        let t = *w.tile(100, 200).unwrap();
        assert!(t.active(), "the plant is active");
        assert_eq!(t.kind, 3);
        assert_eq!((t.frame_x, t.frame_y), (144, 0));
        assert_eq!(t.meta, 0, "TilePaint color 0 + Slope slope 0");
        assert!(!t.half_brick(), "Clear(Slope): halfBrick(false)");
        assert!(!t.fullbright_block(), "Clear(TilePaint): fullbrightBlock(false)");
        assert!(!w.invisible_block(100, 200), "Clear(TilePaint): Echo block coating cleared");
        // The wall, its paint/coatings and the liquid survive.
        assert_eq!(t.wall, 42, "Clear(Tile|TilePaint|Slope) leaves the wall");
        assert_eq!((t.wall_col(), t.wall_row()), (3, 2), "wall frame survives");
        assert_eq!(w.wall_paint(100, 200), 5, "wall paint survives");
        assert!(w.invisible_wall(100, 200), "wall Echo coating survives");
        assert!(w.fullbright_wall(100, 200), "wall Glow coating survives");
        assert_eq!(t.liquid, 128, "liquid survives");
    }

    /// A05-0177: `WorldGen.cs:60070-60073` runs `Clear(Tile | TilePaint |
    /// Slope)` only when `!tile.active()`. An already-active target (e.g.
    /// `PlaceTile` replacing a cuttable plant) writes only active/kind/frameX
    /// and keeps its frameY, paint, coatings, slope and halfBrick.
    #[test]
    fn a05_0177_write_plant_on_active_cell_preserves_framey_paint_coatings_slope() {
        let mut w = world();
        let idx = w.index(100, 200);
        w.tiles[idx] = Tile {
            kind: 3,
            frame_x: 0,
            frame_y: 222,
            flags: FLAG_ACTIVE | FLAG_FULLBRIGHT | FLAG_HALF_BRICK,
            ..Default::default()
        };
        w.tiles[idx].set_paint(7);
        w.tiles[idx].set_slope(2);
        w.set_extras_at(idx, 0x05 | 0x20 | 0x40 | 0x80);
        let meta_before = w.tiles[idx].meta;

        write_plant(&mut w, 100, 200, 32, 144);

        let t = *w.tile(100, 200).unwrap();
        assert!(t.active());
        assert_eq!(t.kind, 32, "the write still sets the new kind");
        assert_eq!(t.frame_x, 144, "the write still sets frameX");
        assert_eq!(t.frame_y, 222, "active target keeps frameY");
        assert_eq!(t.meta, meta_before, "active target keeps paint and slope");
        assert!(t.half_brick(), "active target keeps halfBrick");
        assert!(t.fullbright_block(), "active target keeps Glow");
        assert!(w.invisible_block(100, 200), "active target keeps Echo coating");
        assert_eq!(w.extras_at(idx) & 0x20, 0x20, "block Echo bit 0x20 survives");
    }
}
