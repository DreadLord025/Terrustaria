//! The `Statues` pass (`WorldGen.cs:16961-17079`) + `SetupStatueList`
//! (`:4353-4392`) + `PlaceStatueTrap` (`:4394-4417`) + the `Place2xX`
//! (`:40098-40157`) / `Place1x1` (`:45626-45673`) slices the pass rides:
//! the statue cycle over the cave band, the wired pressure-plate traps for
//! the four trap statues.
//!
//! Deviations: the `Main.starGame` count multiplier (`:16977-16980`) is
//! evaluated with `starsHit = 0` (the port-wide starGame deferral: `starsHit`
//! is bumped only by an interactive star hit, so `Main.starGameMath(0.2)`
//! (`Main.cs:64548-64560`) is `1.0` and the branch is the identity); the
//! `dualDungeons` arm of the ocean re-draw loop
//! (`:17008`, `DungeonUtils.InAnyPotentialDungeonBounds`) reads both
//! dungeons' outer potential bounds from the published world anchors (a
//! dual world's `GenVars.dungeonGenVars` has one left and one right dungeon,
//! so the union is the two `CreatePotentialDungeonBounds` rects); the
//! skyblock count halving / budget-10 arms (`:16981-16986`)
//! key on `world.seeds`' SKYBLOCK flag here, because the C# pass gate is
//! `!Skyblock.denySomeGeneration` (`:16963`) rather than plain
//! `skyblockWorldGen` — the step calls the faithful
//! `skyblock_deny_some_generation` (`pipeline.rs:1510-1530`); the
//! `PlaceTile`/`Place2xX` `SquareTileFrame` calls ride the deferred
//! post-pipeline framing seam (105/349/135 are frame-important boot
//! statics, `Main.cs:7993`/`:8013`/`:8007` — the framer keeps the stored
//! frames).

use super::noise::Rng;
use crate::tile::{
    Tile, FLAG_ACTIVE, FLAG_FULLBRIGHT, FLAG_HALF_BRICK, FLAG_INACTIVE, LiquidKind,
};
use crate::tiledata::{SET_PLATFORMS, TILE_SOLID};
use crate::world::World;

/// `WorldGen.beachDistance` (`WorldGen.cs`, the 380 the ocean passes read —
/// the `evil.rs::BEACH_DISTANCE` slice).
const BEACH_DISTANCE: i32 = 380;

/// `GenVars.StatuesWithTraps` (`GenVars.cs:278`: {4, 7, 10, 18}).
const STATUES_WITH_TRAPS: [usize; 4] = [4, 7, 10, 18];

/// `WorldGen.SetupStatueList` (`WorldGen.cs:4353-4392`): the 44 base
/// (105, style) rows with the two overrides (34 → the jug 349 style 0,
/// 43 → style 50), then the 29 appended styles — 73 entries, verbatim
/// order (the pass cycles it in order).
fn statue_list() -> Vec<(u16, i32)> {
    let mut list: Vec<(u16, i32)> = (0..44).map(|i| (105u16, i)).collect();
    list[34] = (349, 0);
    list[43] = (105, 50);
    for style in [
        63, 64, 65, 66, 68, 69, 70, 71, 72, 73, 75, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61,
        62, 77, 78, 67, 74, 37, 2,
    ] {
        list.push((105, style));
    }
    list
}

/// `WorldGen.SolidTile2(Tile testTile)` (`WorldGen.cs:70895-70912`) — the
/// overload `PlaceStatueTrap` reads at `:4406`: active, `tileSolid`,
/// `slope() == 0`, no half-brick, not inactive; a null tile reads as solid
/// (`:70899-70902`). Unlike the coordinates overload below there is no
/// `Platforms && (halfBrick || topSlope)` arm.
///
/// Both `SolidTile2` overloads read `Main.tileSolid`, whose Statues-window
/// state differs from the port's boot table: earlier passes cleared entries
/// that are restored only after Statues (`:16961-17079`) — 190/192
/// (`:16707-16708`), 481-483 (`:16709` `SetCrackedBrickSolidity(false)`),
/// 226/162 (`:16796-16797`), 225 (`:16958`), 484 (`:15842`/`:16303`), 659
/// (`:11511`), plus 56 under `getGoodWorldGen` (`:16871`). Restores: 226/162/
/// 225/190 at `:17090-17093` (UndergroundHouses), 56 at `:21074`
/// (MicroBiomes). The port's boot table keeps them all solid, so both
/// helpers below subtract them here (the Statues module is the only consumer
/// inside that window; no pipeline flag is needed — F550 c3241, c31629,
/// c31630).
fn statues_solid(kind: u16, ftw: bool) -> bool {
    TILE_SOLID.has(kind)
        && !matches!(kind, 162 | 190 | 192 | 225 | 226 | 481 | 482 | 483 | 484 | 659)
        && !(ftw && kind == 56)
}

fn solid_tile2(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return true;
    };
    let ftw = world
        .seeds
        .contains(crate::seeds::SeedFlags::FOR_THE_WORTHY);
    t.active()
        && statues_solid(t.kind, ftw)
        && t.slope() == 0
        && !t.half_brick()
        && (t.flags & FLAG_INACTIVE) == 0
}

/// `WorldGen.SolidTile2(int i, int j)` (`WorldGen.cs:71253-71270`) — the
/// coordinates overload `Place2xX`'s floor (`:40143`) and `Place1x1`'s floor
/// (`:45652`) read: active, `tileSolid`, `(Platforms && (halfBrick ||
/// topSlope)) || slope == 0`, no half-brick, not inactive; out-of-bounds
/// reads as solid. (The platform half-brick sub-case is moot — the
/// `!halfBrick` veto below it always fires — but a top-sloped platform passes
/// here and fails the Tile overload above.)
fn solid_tile2_floor(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return true;
    };
    let ftw = world
        .seeds
        .contains(crate::seeds::SeedFlags::FOR_THE_WORTHY);
    t.active()
        && statues_solid(t.kind, ftw)
        && ((SET_PLATFORMS.has(t.kind) && (t.half_brick() || t.top_slope())) || t.slope() == 0)
        && !t.half_brick()
        && (t.flags & FLAG_INACTIVE) == 0
}

/// `WorldGen.oceanDepths` (`WorldGen.cs:10989-11000`) — the `evil.rs`
/// slice: above the ocean level and inside the ±beach margins.
fn ocean_depths(world: &World, x: i32, y: i32, ocean_level: f64) -> bool {
    if y as f64 > ocean_level {
        return false;
    }
    x < BEACH_DISTANCE || x > world.width - BEACH_DISTANCE
}

/// `DungeonUtils.InAnyPotentialDungeonBounds(x, y)` (`DungeonUtils.cs:2135-
/// 2154`) on a `dualDungeons` world: the point against every dungeon's
/// outer potential-bounds rect (`GenVars.dungeonGenVars`). A dual world
/// holds one left and one right dungeon with the same entrance-aware
/// top/bottom bands (`CreatePotentialDungeonBounds`, `DungeonUtils.cs:2113-
/// 2133`, called from `DungeonCrawler.cs:109` with 0.1 middle / 0.05
/// edges), so the union is the two side rects built from the published
/// world anchors. `DungeonBounds.Contains` is the XNA half-open test.
fn dual_in_any_potential_dungeon_bounds(world: &World, x: i32, y: i32) -> bool {
    let entrance_underground = world.seeds.contains(crate::seeds::SeedFlags::DRUNK)
        || world
            .micro_seeds
            .contains(crate::seeds::MicroSeedFlags::NO_SURFACE);
    [true, false].iter().any(|&left_dungeon| {
        let (_inner, outer) = super::dungeon_genvars::create_potential_dungeon_bounds(
            world.width,
            world.height,
            world.world_surface,
            world.surface_high,
            world.height - 200,
            left_dungeon,
            entrance_underground,
        );
        outer.contains(x, y)
    })
}

/// `Tile.Clear(TileDataType.Tile | TileDataType.TilePaint | TileDataType.Slope)`
/// (`Tile.cs:744-782`) — the free-cell reset `PlaceTile` runs on an inactive
/// target cell before the place (`WorldGen.cs:60070-60073`): `type = 0`,
/// `active(false)`, `frameX/frameY = 0`, paint/coating cleared, slope and
/// half-brick cleared. The invisible-block half of `ClearBlockPaintAndCoating`
/// (`Tile.cs:904-909`) lives in the world's side table, so callers clear it
/// before the borrow.
fn clear_free_cell(t: &mut Tile) {
    t.kind = 0;
    t.flags &= !(FLAG_ACTIVE | FLAG_FULLBRIGHT | FLAG_HALF_BRICK);
    t.frame_x = 0;
    t.frame_y = 0;
    t.set_paint(0); // `color(0)`
    t.set_slope(0);
}

/// `WorldGen.Place2xX` (`WorldGen.cs:40098-40157`) for the statue kinds
/// 105/349: the style-34 → 349 swap, the style/55 sheet offset, three body
/// rows empty over both columns, the `SolidTile2` floor under both, then
/// the 3×2 frame writes (`frameX = style*36 + col*18`, `frameY = row*18`).
fn place_2xx_statue(world: &mut World, x: i32, y: i32, mut kind: u16, mut style: i32) {
    // `WorldGen.cs:60070-60073` — `PlaceTile` runs the `Clear(Tile |
    // TilePaint | Slope)` on an inactive target cell BEFORE dispatching to
    // `Place2xX` (`:60673`), so the wipe lands even when the 3×2 clearance
    // or the floor gate below rejects the place. An active target is not
    // cleared (`!tile.active()` guard).
    if world.tile(x, y).is_some_and(|t| !t.active()) {
        world.set_invisible_block(x, y, false); // `ClearBlockPaintAndCoating`
        if let Some(t) = world.tile_mut(x, y) {
            clear_free_cell(t);
        }
    }
    let mut num = style * 36;
    let mut num2 = 0;
    let num3 = 3;
    // `:40103-40108` — the jug swap.
    if kind == 105 && style == 34 {
        kind = 349;
        style = 0;
        num = 0;
    }
    // `:40109-40114` — the second sprite sheet (styles 55+).
    if kind == 105 {
        let num4 = style / 55;
        num -= 1980 * num4;
        num2 += 54 * num4;
    }
    let _ = style;
    // `:40123-40142` — the 3×2 clearance.
    let mut flag = true;
    for row in (y - num3 + 1)..(y + 1) {
        for col in x..(x + 2) {
            if world.tile(col, row).is_some_and(|t| t.active()) {
                flag = false;
            }
        }
    }
    // `:40143-40155` — the floor gate and the writes.
    if flag && solid_tile2_floor(world, x, y + 1) && solid_tile2_floor(world, x + 1, y + 1) {
        // Only the `PlaceTile` target cell (the statue's bottom-left) was
        // cleared above; the other five cells were gated inactive and keep
        // their paint/coating, like the C#.
        for j in 0..num3 {
            for (col, fx) in [(x, num), (x + 1, num + 18)] {
                if let Some(t) = world.tile_mut(col, y - num3 + 1 + j) {
                    t.flags |= FLAG_ACTIVE;
                    t.frame_y = (num2 + j * 18) as i16;
                    t.frame_x = fx as i16;
                    t.kind = kind;
                }
            }
        }
    }
}

/// `WorldGen.Place1x1` (`WorldGen.cs:45626-45673`) for the pressure plate
/// 135 (the `PlaceStatueTrap` consumer): the `InWorld(x, y, 2)` guard, the
/// `SolidTile2` floor + empty-cell gate, the default frame arm
/// (`frameY = style*18`, frameX untouched). The mechanism/boulder veto
/// (`:45652`) is moot for 135 over a solid floor.
fn place_1x1_plate(world: &mut World, x: i32, y: i32) {
    if x < 2 || y < 2 || x >= world.width - 2 || y >= world.height - 2 {
        return;
    }
    // `WorldGen.cs:60070-60073` — `PlaceTile` runs `tile.Clear(Tile |
    // TilePaint | Slope)` (`Tile.cs:744-782`) on an inactive target cell
    // before dispatching to `Place1x1` (`:60735`), so stale
    // frameX/frameY/paint/coating/slope are wiped even when the floor gate
    // below rejects the place. An active target is not cleared.
    if world.tile(x, y).is_some_and(|t| !t.active()) {
        world.set_invisible_block(x, y, false); // `ClearBlockPaintAndCoating`
        if let Some(t) = world.tile_mut(x, y) {
            clear_free_cell(t);
        }
    }
    if solid_tile2_floor(world, x, y + 1) && world.tile(x, y).is_some_and(|t| !t.active()) {
        if let Some(t) = world.tile_mut(x, y) {
            t.flags |= FLAG_ACTIVE;
            t.kind = 135;
            t.frame_y = 0; // style 0, the default arm (`:45668-45670`)
        }
    }
}

/// `WorldUtils.WireLine(start, end)` (`WorldUtils.cs:109-129`) — the
/// `mini_biomes.rs::wire_line` slice: the endpoint captures happen BEFORE
/// the swaps (the horizontal run rides the ORIGINAL start.Y, the vertical
/// run the ORIGINAL end.X).
fn wire_line(world: &mut World, start: (i32, i32), end: (i32, i32)) {
    let point = start;
    let point2 = end;
    let (mut sx, mut sy) = start;
    let (mut ex, mut ey) = end;
    if ex < sx {
        std::mem::swap(&mut ex, &mut sx);
    }
    if ey < sy {
        std::mem::swap(&mut ey, &mut sy);
    }
    for i in sx..=ex {
        world.wires.set(i, point.1, crate::wiring::WireColor::Red, true);
    }
    for j in sy..=ey {
        world.wires.set(point2.0, j, crate::wiring::WireColor::Red, true);
    }
}

/// `WorldGen.PlaceStatueTrap` (`WorldGen.cs:4394-4417`): the 21×21 scan
/// around the statue for an air cell over a `SolidTile2` floor (not the
/// bubble 162), the plate place, and the red wire run back to the statue
/// on success. The `actuallyNoTrapsForRealIMeanIt` veto and the
/// `InWorld(x, y, 20)` guard ride the head.
fn place_statue_trap(world: &mut World, x: i32, y: i32, actually_no_traps: bool) {
    if actually_no_traps
        || x < 20
        || y < 20
        || x >= world.width - 20
        || y >= world.height - 20
    {
        return;
    }
    for i in -10..=10 {
        for j in -10..=10 {
            // `:4406` — `SolidTile2(Tile)` (`:70895-70912`, no platform
            // arm), not the coordinates overload. The `tile.type != 162`
            // guard is already implied by `statues_solid` (162 is false in
            // the Statues `tileSolid` window, `:16797`).
            let below_solid = solid_tile2(world, x + i, y + j + 1);
            let here_air = !world.tile(x + i, y + j).is_some_and(|t| t.active());
            if here_air && below_solid {
                // `:4408` — `PlaceTile(x+i, y+j, 135, mute)` (not forced;
                // 135 is non-solid so the PlaceTile gate passes).
                place_1x1_plate(world, x + i, y + j);
                if world
                    .tile(x + i, y + j)
                    .is_some_and(|t| t.active() && t.kind == 135)
                {
                    wire_line(world, (x, y), (x + i, y + j));
                    return;
                }
            }
        }
    }
}

/// The `Statues` pass (`WorldGen.cs:16961-17079`). The C# gate is
/// `!Skyblock.denySomeGeneration` (`:16963`), which the step calls
/// faithfully (`skyblock_deny_some_generation`, `pipeline.rs:1510-1530`).
/// Sub-vanilla size guard (the mining-explosives convention): the x band
/// needs >= 40 wide, the y band needs height − 300 above its floor, and a
/// remix world's discarded redraw band needs
/// height − 400 above the surface — the C# `Next` throws only for min > max,
/// while min == max is legal and still draws a Sample (`WorldGen.cs:17002`).
pub(crate) fn pass_statues(
    world: &mut World,
    world_surface: f64,
    rock_layer: f64,
    remix: bool,
    no_traps: bool,
    anniversary_or_bees: bool,
    actually_no_traps: bool,
    rng: &mut Rng,
) {
    let band_lo = ((world_surface * 2.0 + rock_layer) as i32) / 3;
    if world.width < 40
        || world.height - 300 < band_lo
        || (remix && world.height - 400 < world_surface as i32)
    {
        return;
    }
    let list = statue_list();
    let skyblock = world.seeds.contains(crate::seeds::SeedFlags::SKYBLOCK);
    let dual_dungeons = world
        .micro_seeds
        .contains(crate::seeds::MicroSeedFlags::DUAL_DUNGEONS);
    // `:16966-16976` — the count: `statueList.Length * 2 * width/4200`,
    // the no-traps ×15 (÷5 under anniversary/bees), which the C# also
    // requires to be a non-skyblock world (`:16969`).
    let mut num = 0usize;
    let num2 = world.width as f64 / 4200.0;
    let mut num3 = ((list.len() * 2) as f64 * num2) as i32;
    if no_traps && !skyblock {
        num3 *= 15;
        if anniversary_or_bees {
            num3 /= 5;
        }
    }
    // `:16977-16980` — `Main.starGame` is true on everythingWorldGen
    // (`:11238-11240`, `SeedFlags::ZENITH`); `Main.starGameMath(0.2)`
    // (`Main.cs:64548-64560`) is `1 + min(starsHit, 200)/200 * 0.2`, and
    // `starsHit` is 0 throughout worldgen (`Main.cs:64874-64876` bumps it
    // only on an interactive star hit), so the factor is 1.0 here.
    if world.seeds.contains(crate::seeds::SeedFlags::ZENITH) {
        let stars_hit: f64 = 0.0;
        let factor = 1.0 + (stars_hit / 200.0).min(1.0) * 0.2;
        num3 = (num3 as f64 * factor) as i32;
    }
    // `:16981-16986` — the retry budget: 10000, or 10 with the halved
    // statue count on a skyblock world.
    let mut num4 = 10000;
    if skyblock {
        num4 = 10;
        num3 /= 2;
    }
    let ocean_level = (world_surface + rock_layer) / 2.0 + 40.0;
    for _ in 0..num3 {
        // `:16989-16994` — the cycle and the current statue's kind/style.
        if num >= list.len() {
            num = 0;
        }
        let (x_kind, y_style) = list[num];
        let mut flag = false;
        let mut num5 = 0;
        while !flag {
            // `:17000-17005` — the point pair; the remix redraw is
            // CONSUMED AND DISCARDED (the C# quirk, verbatim).
            let mut num6 = rng.range(20, world.width - 20);
            let mut num7 = rng.range(band_lo, world.height - 300);
            if remix {
                let _ = rng.range(world_surface as i32, world.height - 400);
            }
            // `:17006-17020` — the ocean re-draw loop (budget 100; a
            // dualDungeons point inside any potential dungeon bound re-rolls
            // too, `:17008`).
            let mut num8 = 100;
            while ocean_depths(world, num6, num7, ocean_level)
                || (dual_dungeons && dual_in_any_potential_dungeon_bounds(world, num6, num7))
            {
                num8 -= 1;
                if num8 <= 0 {
                    break;
                }
                num6 = rng.range(20, world.width - 20);
                num7 = rng.range(band_lo, world.height - 300);
                if remix {
                    let _ = rng.range(world_surface as i32, world.height - 400);
                }
            }
            if num8 <= 0 {
                flag = true;
                continue;
            }
            // `:17027-17034` — the down-scan to the first active cell.
            while !world.tile(num6, num7).is_some_and(|t| t.active()) {
                num7 += 1;
                if num7 >= world.height {
                    break;
                }
            }
            if num7 >= world.height {
                flag = true;
                continue;
            }
            num7 -= 1;
            // `:17043-17052` — the pre-place vetoes: a frame-important
            // non-cut tile or shimmer in the cell refuses the place.
            let cell = world.tile(num6, num7);
            let mut flag2 = true;
            if let Some(t) = cell {
                if t.active()
                    && world.frame_important.get(t.kind as usize).copied().unwrap_or(false)
                    && !crate::tileobject::tile_cut(t.kind)
                {
                    flag2 = false;
                }
                if t.liquid > 0 && t.liquid_kind() == LiquidKind::Shimmer {
                    flag2 = false;
                }
            }
            if flag2 {
                // `:17055` — `PlaceTile(num6, num7, x, mute, forced, -1, y)`:
                // the 488 statue-peace veto (`:59942-59945`), then the
                // Place2xX arm (`:60668-60675`).
                let peace = world
                    .tile(num6, num7)
                    .is_some_and(|t| t.active() && t.kind == 488);
                if !peace {
                    place_2xx_statue(world, num6, num7, x_kind, y_style);
                }
            }
            // `:17057-17073` — the post-place read: success advances the
            // cycle (and wires the trap statues), failure burns the budget.
            let placed = world
                .tile(num6, num7)
                .is_some_and(|t| t.active() && t.kind == x_kind);
            if placed {
                flag = true;
                if STATUES_WITH_TRAPS.contains(&num) {
                    place_statue_trap(world, num6, num7, actually_no_traps);
                }
                num += 1;
            } else {
                num5 += 1;
                if num5 >= num4 {
                    flag = true;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stone world with a 6-wide × 5-row air pocket over the floor row
    /// 64 — a statue at x=50, y=63 clears its 3×2 body (rows 61-63) and
    /// stands on the solid row 64.
    fn pocket_world() -> World {
        let mut world = World::new("st".into(), 200, 500);
        for y in 0..500 {
            for x in 0..200 {
                let i = world.index(x, y);
                world.tiles[i].kind = 1;
                world.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        for y in 59..64 {
            for x in 47..54 {
                let i = world.index(x, y);
                world.tiles[i].flags &= !FLAG_ACTIVE;
            }
        }
        world.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        world.frame_important[105] = true;
        world.frame_important[349] = true;
        world.frame_important[135] = true;
        world
    }

    #[test]
    fn statue_list_matches_the_csharp_setup() {
        let list = statue_list();
        assert_eq!(list.len(), 73);
        assert_eq!(list[0], (105, 0));
        assert_eq!(list[34], (349, 0));
        assert_eq!(list[43], (105, 50));
        assert_eq!(list[44], (105, 63));
        assert_eq!(list[72], (105, 2));
    }

    #[test]
    fn place_2xx_writes_the_3x2_frames() {
        let mut world = pocket_world();
        place_2xx_statue(&mut world, 50, 63, 105, 3);
        for row in 0..3 {
            for col in 0..2 {
                let t = world.tile(50 + col, 61 + row).unwrap();
                assert!(t.active() && t.kind == 105);
                assert_eq!(t.frame_x, (3 * 36 + col * 18) as i16);
                assert_eq!(t.frame_y, (row * 18) as i16);
            }
        }
    }

    #[test]
    fn place_2xx_style_34_swaps_to_the_jug() {
        let mut world = pocket_world();
        place_2xx_statue(&mut world, 50, 63, 105, 34);
        let t = world.tile(50, 63).unwrap();
        assert_eq!(t.kind, 349);
        assert_eq!((t.frame_x, t.frame_y), (0, 36));
    }

    #[test]
    fn place_2xx_style_55_shifts_the_sheet() {
        let mut world = pocket_world();
        place_2xx_statue(&mut world, 50, 63, 105, 55);
        let t = world.tile(50, 61).unwrap();
        // num = 55*36 − 1980 = 0, num2 = 54.
        assert_eq!((t.frame_x, t.frame_y), (0, 54));
    }

    #[test]
    fn place_1x1_plate_clears_the_stale_cell() {
        let mut world = pocket_world();
        {
            let t = world.tile_mut(50, 63).unwrap();
            t.frame_x = 77;
            t.frame_y = 88;
            t.set_paint(5);
            t.set_slope(2);
            t.flags |= FLAG_HALF_BRICK;
        }
        place_1x1_plate(&mut world, 50, 63);
        let t = world.tile(50, 63).unwrap();
        assert!(t.active() && t.kind == 135);
        // `PlaceTile`'s `tile.Clear(Tile | TilePaint | Slope)`
        // (`WorldGen.cs:60071-60074`) — nothing stale survives.
        assert_eq!((t.frame_x, t.frame_y), (0, 0));
        assert_eq!((t.slope(), t.paint()), (0, 0));
        assert!(!t.half_brick());
    }

    #[test]
    fn statue_trap_places_the_plate_and_the_wire() {
        let mut world = pocket_world();
        place_2xx_statue(&mut world, 50, 63, 105, 4);
        place_statue_trap(&mut world, 50, 63, false);
        // The scan finds the pocket floor beside the statue — a plate 135
        // exists within the ±10 box and a red wire connects it.
        let plate = (40..=60)
            .flat_map(|x| (53..=73).map(move |y| (x, y)))
            .find(|&(x, y)| {
                world
                    .tile(x, y)
                    .is_some_and(|t| t.active() && t.kind == 135)
            });
        assert!(plate.is_some(), "the plate places");
        let (px, py) = plate.unwrap();
        assert!(
            world.wires.get(px, py, crate::wiring::WireColor::Red),
            "the wire reaches the plate"
        );
    }

    #[test]
    fn statues_pass_is_deterministic_for_a_seed() {
        let base = pocket_world();
        let mut a = base.clone();
        let mut b = base.clone();
        pass_statues(&mut a, 20.0, 100.0, false, false, false, false, &mut Rng(42));
        pass_statues(&mut b, 20.0, 100.0, false, false, false, false, &mut Rng(42));
        assert_eq!(a.tiles, b.tiles, "a == b");
        // WireState has no PartialEq — compare the red-wire cells directly.
        for y in 0..a.height {
            for x in 0..a.width {
                assert_eq!(
                    a.wires.get(x, y, crate::wiring::WireColor::Red),
                    b.wires.get(x, y, crate::wiring::WireColor::Red),
                    "a == b (wires at {x},{y})"
                );
            }
        }
    }

    #[test]
    fn statues_size_guard_draws_nothing() {
        let mut world = World::new("tiny".into(), 30, 100);
        let mut rng = Rng(0x5EED);
        pass_statues(&mut world, 20.0, 50.0, false, false, false, false, &mut rng);
        assert_eq!(rng.0, Rng(0x5EED).0, "the size guard draws nothing");
    }

    /// A5 C1141 — `Next(min, max)` is legal for `min == max` and still draws a
    /// Sample (`WorldGen.cs:17002`), so the guard must only return on strict
    /// `min > max`; width == 40 (num3 == 1) runs its iteration and draws.
    #[test]
    fn a5_c1141_statues_guard_equality_runs_and_draws() {
        let mut world = World::new("edge40".into(), 40, 500);
        let mut rng = Rng(0x5EED);
        pass_statues(&mut world, 20.0, 100.0, false, false, false, false, &mut rng);
        assert_ne!(
            rng.0,
            Rng(0x5EED).0,
            "width == 40 is legal: Next(20, 20) and the band draw run"
        );
        // Strictly below 40 still takes the sub-vanilla guard and draws nothing.
        let mut tiny = World::new("edge39".into(), 39, 500);
        let mut tiny_rng = Rng(0x5EED);
        pass_statues(&mut tiny, 20.0, 100.0, false, false, false, false, &mut tiny_rng);
        assert_eq!(tiny_rng.0, Rng(0x5EED).0, "width 39 returns before any draw");

        // height - 300 == band_lo ((40 + 100) / 3 == 46) is also legal: the
        // y band is Next(46, 46), not a throw.
        let mut edge_y = World::new("edgeY".into(), 200, 346);
        let mut y_rng = Rng(0x5EED);
        pass_statues(&mut edge_y, 20.0, 100.0, false, false, false, false, &mut y_rng);
        assert_ne!(
            y_rng.0,
            Rng(0x5EED).0,
            "height - 300 == band_lo still runs the pass"
        );

        // Remix height - 400 == worldSurface is a legal Next(worldSurface, ...).
        let mut edge_remix = World::new("edgeRemix".into(), 200, 500);
        let mut remix_rng = Rng(0x5EED);
        pass_statues(
            &mut edge_remix,
            100.0,
            200.0,
            true,
            false,
            false,
            false,
            &mut remix_rng,
        );
        assert_ne!(
            remix_rng.0,
            Rng(0x5EED).0,
            "remix height - 400 == worldSurface still runs the pass"
        );
    }

    /// c3379 / `WorldGen.cs:17008`: a dualDungeons point inside either
    /// dungeon's outer potential bounds (`DungeonUtils.InAnyPotentialDungeonBounds`
    /// — one left and one right rect, `CreatePotentialDungeonBounds`) is
    /// re-rolled by the ocean redraw loop. The entrance-aware top band uses
    /// `GenVars.worldSurfaceHigh` when the entrance is underground (drunk or
    /// noSurface, `SpecialSeedFeatures.DungeonEntranceIsUnderground`).
    #[test]
    fn c3379_dual_dungeons_checks_both_potential_dungeon_bounds() {
        let mut world = World::new("dual".into(), 500, 800);
        world.seeds = crate::seeds::SeedFlags::from(crate::seeds::SeedFlags::DRUNK);
        world.micro_seeds =
            crate::seeds::MicroSeedFlags::from(crate::seeds::MicroSeedFlags::DUAL_DUNGEONS);
        world.world_surface = 20.0;
        world.surface_high = 30.0;
        // Left rect x [25, 224), right rect x [275, 475), y [40, 590).
        assert!(dual_in_any_potential_dungeon_bounds(&world, 50, 100), "left dungeon bound");
        assert!(dual_in_any_potential_dungeon_bounds(&world, 300, 100), "right dungeon bound");
        assert!(!dual_in_any_potential_dungeon_bounds(&world, 250, 100), "centre gap");
        assert!(!dual_in_any_potential_dungeon_bounds(&world, 10, 100), "outside the edge");
        assert!(!dual_in_any_potential_dungeon_bounds(&world, 50, 35), "above the top band");
        assert!(!dual_in_any_potential_dungeon_bounds(&world, 300, 600), "below the bottom");
        assert!(dual_in_any_potential_dungeon_bounds(&world, 300, 500), "bottom inside");
    }

    /// c3377 / `WorldGen.cs:71253-71270`: the coordinates `SolidTile2(int,
    /// int)` lets a `Platforms` tile through the slope gate when it is a
    /// top slope (`:71261`), while the `!halfBrick` veto still fires; the
    /// Tile overload (`:70895-70912`) used by `PlaceStatueTrap` (`:4406`)
    /// has no platform arm.
    #[test]
    fn c3377_solid_tile2_floor_overload_takes_the_platform_top_slope_arm() {
        let mut world = pocket_world();
        for x in [50, 51] {
            let t = world.tile_mut(x, 64).unwrap();
            t.kind = 19; // platform: tileSolid (`Main.cs:8179`) + Platforms
            t.set_slope(1); // topSlope (`Tile.cs:290-298`)
        }
        assert!(solid_tile2_floor(&world, 50, 64), "coords overload: platform topSlope");
        assert!(!solid_tile2(&world, 50, 64), "Tile overload: no platform arm");

        // `Place2xX`'s floor gate (`:40143`) and `Place1x1`'s (`:45652`)
        // call the coordinates overload: both accept the platform floor.
        place_2xx_statue(&mut world, 50, 63, 105, 3);
        assert!(world.tile(50, 63).is_some_and(|t| t.active() && t.kind == 105));
        assert!(world.tile(51, 61).is_some_and(|t| t.active() && t.kind == 105));

        let mut world = pocket_world();
        {
            let t = world.tile_mut(50, 64).unwrap();
            t.kind = 19;
            t.set_slope(2); // topSlope
        }
        place_1x1_plate(&mut world, 50, 63);
        assert!(world.tile(50, 63).is_some_and(|t| t.active() && t.kind == 135));

        // Bottom slope (3/4) is not topSlope and slope != 0: rejected. A
        // half-bricked platform hits the `!halfBrick` veto. A sloped
        // non-platform stone fails both overloads.
        let mut world = pocket_world();
        {
            let t = world.tile_mut(50, 64).unwrap();
            t.kind = 19;
            t.set_slope(3);
        }
        assert!(!solid_tile2_floor(&world, 50, 64), "bottom-slope platform");
        {
            let t = world.tile_mut(50, 64).unwrap();
            t.set_slope(0);
            t.flags |= FLAG_HALF_BRICK;
        }
        assert!(!solid_tile2_floor(&world, 50, 64), "half-brick platform veto");
        {
            let t = world.tile_mut(50, 64).unwrap();
            t.kind = 1;
            t.flags &= !FLAG_HALF_BRICK;
            t.set_slope(1);
        }
        assert!(!solid_tile2_floor(&world, 50, 64), "sloped stone");
        assert!(!solid_tile2(&world, 50, 64), "Tile overload: sloped stone");
    }

    /// c3377: `PlaceStatueTrap`'s scan (`WorldGen.cs:4406`) reads the Tile
    /// overload `SolidTile2(tile)` (`:70895-70912`), so a top-sloped
    /// platform floor does not ground the plate.
    #[test]
    fn c3377_statue_trap_keeps_the_tile_overload_without_the_platform_arm() {
        let mut world = pocket_world();
        for x in 40..=60 {
            let t = world.tile_mut(x, 64).unwrap();
            t.kind = 19;
            t.set_slope(1);
        }
        place_statue_trap(&mut world, 50, 63, false);
        let placed = (40..=60)
            .flat_map(|x| (53..=73).map(move |y| (x, y)))
            .any(|(x, y)| {
                world
                    .tile(x, y)
                    .is_some_and(|t| t.active() && t.kind == 135)
            });
        assert!(!placed, "no plate on a top-sloped platform floor");
    }

    /// c3378 / `WorldGen.cs:60070-60073`: `PlaceTile` runs
    /// `tile.Clear(Tile | TilePaint | Slope)` on an inactive target cell
    /// BEFORE dispatching to `Place2xX` (`:60673`), so a rejected statue
    /// attempt still wipes the cell's stale type/frames/paint/coating/slope.
    #[test]
    fn c3378_failed_statue_place_still_clears_the_inactive_target() {
        let mut world = pocket_world();
        {
            let t = world.tile_mut(50, 63).unwrap();
            t.kind = 7;
            t.frame_x = 77;
            t.frame_y = 88;
            t.set_paint(5);
            t.set_slope(2);
            t.flags |= FLAG_HALF_BRICK | FLAG_FULLBRIGHT;
        }
        world.set_invisible_block(50, 63, true);
        // Block the 3×2 clearance at (51, 62) so the place is rejected.
        {
            let t = world.tile_mut(51, 62).unwrap();
            t.kind = 1;
            t.flags |= FLAG_ACTIVE;
        }
        place_2xx_statue(&mut world, 50, 63, 105, 3);
        let t = world.tile(50, 63).unwrap();
        assert!(!t.active() && t.kind == 0, "Clear(Tile): type 0, inactive");
        assert_eq!((t.frame_x, t.frame_y), (0, 0));
        assert_eq!((t.slope(), t.paint()), (0, 0));
        assert!(!t.half_brick() && !t.fullbright_block());
        assert!(!world.invisible_block(50, 63), "ClearBlockPaintAndCoating");
        assert!(!world.tile(50, 61).unwrap().active(), "no statue written");

        // Floor-gate rejection clears the inactive target too.
        let mut world = pocket_world();
        {
            let t = world.tile_mut(50, 63).unwrap();
            t.kind = 7;
            t.frame_x = 12;
            t.set_paint(3);
        }
        {
            let t = world.tile_mut(51, 64).unwrap();
            t.flags &= !FLAG_ACTIVE;
            t.kind = 0;
        }
        place_2xx_statue(&mut world, 50, 63, 105, 3);
        let t = world.tile(50, 63).unwrap();
        assert!(!t.active() && t.kind == 0 && t.frame_x == 0 && t.paint() == 0);
        assert!(!world.tile(50, 61).unwrap().active());

        // An active target cell is not cleared (`!tile.active()` guard).
        let mut world = pocket_world();
        {
            let t = world.tile_mut(50, 63).unwrap();
            t.kind = 1;
            t.flags |= FLAG_ACTIVE;
            t.set_paint(4);
        }
        place_2xx_statue(&mut world, 50, 63, 105, 3);
        let t = world.tile(50, 63).unwrap();
        assert!(t.active() && t.kind == 1 && t.paint() == 4);
    }

    /// c3378 for `Place1x1` (`:45652`): the clear runs before the floor gate
    /// and only on an inactive target.
    #[test]
    fn c3378_place_1x1_clears_the_inactive_target_before_the_floor_gate() {
        let mut world = pocket_world();
        {
            let t = world.tile_mut(50, 63).unwrap();
            t.kind = 7;
            t.frame_x = 77;
            t.frame_y = 88;
            t.set_paint(5);
            t.set_slope(2);
            t.flags |= FLAG_HALF_BRICK | FLAG_FULLBRIGHT;
        }
        world.set_invisible_block(50, 63, true);
        {
            let t = world.tile_mut(50, 64).unwrap();
            t.flags &= !FLAG_ACTIVE;
            t.kind = 0;
        }
        place_1x1_plate(&mut world, 50, 63);
        let t = world.tile(50, 63).unwrap();
        assert!(!t.active() && t.kind == 0);
        assert_eq!((t.frame_x, t.frame_y), (0, 0));
        assert_eq!((t.slope(), t.paint()), (0, 0));
        assert!(!t.half_brick() && !t.fullbright_block());
        assert!(!world.invisible_block(50, 63));

        // Active target: no clear, no place.
        let mut world = pocket_world();
        {
            let t = world.tile_mut(50, 63).unwrap();
            t.kind = 1;
            t.flags |= FLAG_ACTIVE;
            t.set_paint(4);
            t.set_slope(1);
        }
        place_1x1_plate(&mut world, 50, 63);
        let t = world.tile(50, 63).unwrap();
        assert!(t.active() && t.kind == 1 && t.paint() == 4 && t.slope() == 1);
    }

    /// F550 c3241 / `WorldGen.cs:16958`: the LifeCrystals tail sets
    /// `Main.tileSolid[225] = false` for the Statues pass (restored at
    /// `:17092`), so a Hive floor does not ground a statue or a trap plate.
    #[test]
    fn c3241_hive_225_reads_non_solid_in_the_statues_pass() {
        let mut world = pocket_world();
        for x in [50, 51] {
            let t = world.tile_mut(x, 64).unwrap();
            t.kind = 225; // Hive: `tileSolid[225]` is true in the boot table
        }
        assert!(TILE_SOLID.has(225), "boot table keeps 225 solid");
        assert!(!solid_tile2_floor(&world, 50, 64), "coords overload: 225 non-solid");
        assert!(!solid_tile2(&world, 50, 64), "Tile overload: 225 non-solid");
        place_2xx_statue(&mut world, 50, 63, 105, 3);
        assert!(
            !world.tile(50, 63).unwrap().active(),
            "a Hive floor refuses the statue"
        );
        place_1x1_plate(&mut world, 50, 63);
        assert!(
            !world.tile(50, 63).unwrap().active(),
            "a Hive floor refuses the plate"
        );
    }

    /// c31629 / c31630: the Statues pass reads the live `Main.tileSolid`,
    /// where 162/190/192/225/226/481-484/659 are false (restored only after
    /// Statues) and 56 is false under For the Worthy — none of those cells
    /// ground a statue or a trap plate.
    #[test]
    fn c31629_c31630_statues_window_tile_solid_overrides() {
        for kind in [162u16, 190, 192, 225, 226, 481, 482, 483, 484, 659] {
            let mut world = pocket_world();
            for x in [50, 51] {
                world.tile_mut(x, 64).unwrap().kind = kind;
            }
            assert!(TILE_SOLID.has(kind), "boot table keeps {kind} solid");
            assert!(!solid_tile2_floor(&world, 50, 64), "{kind}: coords overload non-solid");
            assert!(!solid_tile2(&world, 50, 64), "{kind}: Tile overload non-solid");
            place_2xx_statue(&mut world, 50, 63, 105, 3);
            assert!(!world.tile(50, 63).unwrap().active(), "{kind} floor refuses the statue");
            place_1x1_plate(&mut world, 50, 63);
            assert!(!world.tile(50, 63).unwrap().active(), "{kind} floor refuses the plate");
        }
        // Obsidian (56): solid in vanilla, non-solid under For the Worthy.
        for (ftw, expect_solid) in [(false, true), (true, false)] {
            let mut world = pocket_world();
            if ftw {
                world.seeds =
                    crate::seeds::SeedFlags::from(crate::seeds::SeedFlags::FOR_THE_WORTHY);
            }
            for x in [50, 51] {
                world.tile_mut(x, 64).unwrap().kind = 56;
            }
            assert_eq!(solid_tile2_floor(&world, 50, 64), expect_solid, "ftw={ftw}: coords");
            assert_eq!(solid_tile2(&world, 50, 64), expect_solid, "ftw={ftw}: tile");
        }
    }

    /// c31633: `Main.starGameMath(0.2)` is `1.0` with `starsHit = 0`
    /// (`Main.cs:64548-64560`), so the Everything/ZENITH count multiplier is
    /// the identity during worldgen.
    #[test]
    fn c31633_zenith_star_game_multiplier_is_identity() {
        let mut base = pocket_world();
        let mut zenith = pocket_world();
        zenith.seeds = crate::seeds::SeedFlags::from(crate::seeds::SeedFlags::ZENITH);
        pass_statues(&mut base, 20.0, 100.0, false, false, false, false, &mut Rng(42));
        pass_statues(&mut zenith, 20.0, 100.0, false, false, false, false, &mut Rng(42));
        assert_eq!(base.tiles, zenith.tiles);
    }
}
