//! Surface dressing: slope tiles, trees, small flora and desert cacti.

use std::collections::HashSet;

use super::noise::Rng;
use super::terrain::{Layers, SurfaceMap};
use super::{GenOptions, TILE_DIRT, TILE_GRASS, TILE_SAND, TILE_SNOW};
use crate::seeds::{MicroSeedFlags, SeedFlags};
use crate::spread::ConversionFlavor;
use crate::tile::{FLAG_ACTIVE, FLAG_HALF_BRICK, LiquidKind, Tile};
use crate::tiledata::{self as td, SET_CAN_BE_CLEARED_DURING_GENERATION, TILE_SOLID};
use crate::tree;
use crate::world::World;

/// A06-0118 / `WorldGen.KillTile` (`WorldGen.cs:64145-64548`, the
/// `isGeneratingOrLoadingWorld → noItem` path): the one gen-time kill shared
/// by `pass_smooth_world::kill_at` and `wavy::kill_tile_gen`. Runs
/// `CheckTileBreakability` (`:64165-64173`), the goodWorld 57 thorn spread
/// (`:64367-64417`), the 481-483 cracked-brick cascade (`:64418-64480`,
/// `Next(6)` / halved `Next(3)`), `CheckTileBreakability2_ShouldTileSurvive`
/// (`:64481-64484`), the 51-on-wall-62 roll (`:64485-64488`), the clear with
/// `ClearBlockPaintAndCoating` and `frameNumber(0)` (`:64514-64519`), the
/// `netMode != 1` liquid arms (`:64520-64536`), the 419/`TruncatesWalls`
/// wall reframe (`:64538-64545`) and `type = 0` / `inActive(false)`
/// (`:64546-64547`). The trailing `SquareTileFrame(i, j)` (`:64548`) stays
/// with the caller. `flags` is the world's seed flags. Returns `true` when
/// the cell was killed.
pub(crate) fn kill_tile_gen(
    world: &mut World,
    x: i32,
    y: i32,
    rng: &mut Rng,
    flags: SeedFlags,
) -> bool {
    let Some(head) = world.tile(x, y).copied() else {
        return false;
    };
    if !head.active() {
        return false;
    }
    // `:64165-64173`: `2` refuses silently; `1` sets `fail`, whose branch
    // (`:64338-64365`) converts none of the `breakability == 1` kinds (locked
    // door / boulder) and returns before the 57/481 tails.
    if crate::edit::check_tile_breakability(world, x, y) != 0 {
        return false;
    }
    let kind = head.kind;
    let good_world = flags.contains(SeedFlags::FOR_THE_WORTHY);
    // `:64367-64417` — the goodWorld thorn (57) spread runs BEFORE the
    // cracked-brick chain: 8 neighbours in C# order, `genRand.Next(2)` drawn
    // for each ACTIVE neighbour, a qualifying unsupported thorn killed
    // recursively (`noItem: true`).
    if good_world && kind == 57 {
        for (dx, dy) in [
            (-1, 0),
            (1, 0),
            (0, -1),
            (0, 1),
            (-1, -1),
            (1, -1),
            (-1, 1),
            (1, 1),
        ] {
            let (nx, ny) = (x + dx, y + dy);
            let Some(neighbour) = world.tile(nx, ny).copied() else {
                continue;
            };
            if !neighbour.active() {
                continue;
            }
            if rng.next_max(2) == 0
                && neighbour.kind == 57
                && !crate::edit::solid_tile(world, nx, ny + 1)
            {
                kill_tile_gen(world, nx, ny, rng, flags);
            }
        }
    }
    // `:64418-64480` — the 481-483 cracked-brick chain: 8 neighbours,
    // `genRand.Next(6)` (halved to 3 for the above arm, m == 2) drawn only for
    // an ACTIVE neighbour, then the 481-483 range gate; a hit deactivates the
    // outer cell (`:64460`) and kills the neighbour recursively (`noItem:
    // true`).
    if (481..=483).contains(&kind) {
        for (m, (dx, dy)) in [
            (-1, 0),
            (1, 0),
            (0, -1),
            (0, 1),
            (-1, -1),
            (1, -1),
            (-1, 1),
            (1, 1),
        ]
        .into_iter()
        .enumerate()
        {
            let (nx, ny) = (x + dx, y + dy);
            if !world.tile(nx, ny).is_some_and(|t| t.active()) {
                continue;
            }
            let max_value = if m == 2 { 3 } else { 6 };
            if rng.next_max(max_value) != 0 {
                continue;
            }
            let hit = world
                .tile(nx, ny)
                .is_some_and(|t| (481..=483).contains(&t.kind));
            if hit {
                let outer = world.index(x, y);
                world.tiles[outer].flags &= !FLAG_ACTIVE;
                kill_tile_gen(world, nx, ny, rng, flags);
            }
        }
    }
    // `:64481-64484` — `CheckTileBreakability2_ShouldTileSurvive` refuses a
    // stocked container / display doll / hat rack before the clear.
    if crate::edit::tile_survives_break(world, x, y) {
        return false;
    }
    // `:64485-64488`: the 51-on-wall-62 noItem roll still burns one draw.
    if kind == 51 && head.wall == 62 {
        let _ = rng.range(0, 4);
    }
    let i = world.index(x, y);
    // `:64514-64519`: active(false), halfBrick(false), frameX/Y = -1,
    // ClearBlockPaintAndCoating(), frameNumber(0).
    {
        let t = &mut world.tiles[i];
        t.flags &= !(FLAG_ACTIVE | FLAG_HALF_BRICK | crate::tile::FLAG_INACTIVE);
        t.set_slope(0);
        t.frame_x = -1;
        t.frame_y = -1;
        t.set_paint(0);
        t.flags &= !crate::tile::FLAG_FULLBRIGHT;
    }
    world.set_invisible_block(x, y, false);
    world.set_frame_number(i, 0);
    // `:64520-64536`: the liquid arms read the original type.
    if kind == 58 && y > world.height - 200 {
        // `:64522-64526`: hellstone below `Main.UnderworldLayer`.
        let t = &mut world.tiles[i];
        t.liquid = 128;
        t.set_liquid_kind(LiquidKind::Lava);
    } else if kind == 230 && good_world && rng.chance(2) {
        // `:64527-64531`: crispy honey on a good world.
        let t = &mut world.tiles[i];
        t.liquid = 128;
        t.set_liquid_kind(LiquidKind::Lava);
    } else if kind != 0
        && (kind as usize) < td::TILE_COUNT
        && (kind == 147 || kind == 224 || td::SET_ICES.has(kind))
        && good_world
        && flags.contains(SeedFlags::REMIX)
        && !flags.contains(SeedFlags::DRUNK)
        && rng.chance(2)
    {
        // `:64532-64536`: good-world remix ice melt.
        let t = &mut world.tiles[i];
        t.liquid = 64;
        t.set_liquid_kind(LiquidKind::Water);
    }
    // `:64538-64545`: the 419 logic-lamp poke is app-side wiring; the
    // `TruncatesWalls` wall reframe is the radius-1 wall pass. A06-0006 /
    // `Framing.cs:390`: the reset roll rides the pass stream, not `frame_rng`.
    if kind != 419 && td::SET_TRUNCATES_WALLS.has(kind) {
        let _ = crate::framing::reframe_walls_area_with_rng(world, x, y, 1, true, &mut rng.0);
    }
    // `:64546-64547`: type = 0, inActive(false).
    world.tiles[i].kind = 0;
    world.tiles[i].flags &= !crate::tile::FLAG_INACTIVE;
    true
}

/// `WorldGen.SmoothWorld` (`WorldGen.cs:16518-16710`) — the two 20..max-20
/// full-world sweeps: the slope/pound/kill repairs of the soil edges, the
/// sand `Tile.SmoothSlope` pass and the unsupported-slope removal. Every
/// draw rides the pass's own `genRand` stream (`streams.pass_rng()`), so the
/// insertion shifts no other step's ledger.
///
/// Port notes (the `cleanup.rs` precedent):
/// - The `SetCrackedBrickSolidity(true/false)` window (`:16521`/`:16709`)
///   needs no override: the sweeps run with 481-483 SOLID, which is the
///   static [`TILE_SOLID`] table's state (`Main.cs:8202-8206`).
/// - The trailing `Main.tileSolid[190] = false` / `[192] = false` /
///   `[137] = true` writes (`:16706-16708`) ride the live `World` slots
///   `tile_solid_190`/`tile_solid_192`/`tile_solid_137` (190/192 cleared here
///   and restored at the Piles tail `:19608-19609`; 137 restored here after
///   the JungleShrines tail cleared it at `:16223`).
/// - `KillTile` (`:64418-64480`, `:64514-64548`) runs its generation tail
///   (the goodWorld 57 cascade, the 481-483 cracked-brick cascade, the clear
///   with the coating and `frameNumber(0)` resets, the 58/230/147-224-ice
///   liquid arms and the `TruncatesWalls` wall reframe); the `SquareTileFrame`
///   refit is the pipeline's deferred framer (the same deferral
///   `biomes.rs::kill_tile_tail` records) and the 419 logic-lamp poke is
///   app-side wiring with no pool in the gen pass.
/// - The `TeleporterGenerator` arm (`:16699-16705`, `addTeleporters` +
///   `skyblock`) is ported below and runs at the pass tail after sweep 2 on
///   the pass's own stream.
pub(crate) fn pass_smooth_world(world: &mut World, rng: &mut Rng) {
    pass_smooth_world_impl(world, rng, false)
}

/// The `TeleporterGenerator` arm of `PotsGraveyardsAndBoulderPiles`
/// (`WorldGen.cs:18127-18133`, A06-0068): the `addTeleporters` arm outside
/// the SmoothWorld `Skyblock.denySomeGeneration` gate. The caller
/// (`structures::pass_pots`) applies the pass gate; this runs only the
/// generator on the pass stream, with no sweeps.
pub(crate) fn teleporters_pass_arm(world: &mut World, rng: &mut Rng) {
    pass_smooth_world_impl(world, rng, true)
}

fn pass_smooth_world_impl(world: &mut World, rng: &mut Rng, teleporters_only: bool) {
    /// A live cell read (the C# reads `Main.tile[...]` fresh at every use).
    fn cell(w: &World, x: i32, y: i32) -> Tile {
        w.tiles[w.index(x, y)]
    }
    fn act(w: &World, x: i32, y: i32) -> bool {
        cell(w, x, y).active()
    }
    /// `WorldGen.SolidTile(int, int)` (`WorldGen.cs:70872-70893`) with the
    /// LIVE `Main.tileSolid` table (`A06-0015`): active, not actuated,
    /// `tile_solid_live`, not `tileSolidTop`, no half brick, slope 0.
    fn solid(w: &World, x: i32, y: i32) -> bool {
        let Some(t) = w.tile(x, y) else {
            return false;
        };
        t.active()
            && !t.inactive()
            && w.tile_solid_live(t.kind)
            && !td::TILE_SOLID_TOP.has(t.kind)
            && !t.half_brick()
            && t.slope() == 0
    }
    fn kind_at(w: &World, x: i32, y: i32) -> u16 {
        cell(w, x, y).kind
    }
    fn half(w: &World, x: i32, y: i32) -> bool {
        cell(w, x, y).half_brick()
    }
    fn slope_of(w: &World, x: i32, y: i32) -> u8 {
        cell(w, x, y).slope()
    }
    /// `SlopeTile(x, y, s)` (`:82277`): gate + clear half + set slope. The
    /// generating flag skips the sound/reframe half (the port defers framing).
    fn slope_at(w: &mut World, rng: &mut crate::unified_random::UnifiedRandom, x: i32, y: i32, s: u8) {
        let _ = crate::edit::slope_tile(w, x, y, s, true, |_, _| false, rng);
    }
    /// `PoundTile(x, y)` (`:82314`): gate + half-brick toggle.
    fn pound_at(w: &mut World, rng: &mut crate::unified_random::UnifiedRandom, x: i32, y: i32) {
        let _ = crate::edit::pound_tile(w, x, y, true, |_, _| false, rng);
    }
    /// A06-0118: `KillTile(x, y)`'s generation tail delegates to the shared
    /// [`kill_tile_gen`] helper (all four guards and RNG arms). The 419
    /// logic-lamp poke is app-side wiring and the trailing `SquareTileFrame`
    /// refit stays the pipeline's deferred framer.
    fn kill_at(w: &mut World, x: i32, y: i32, rng: &mut Rng) {
        let flags = w.seeds;
        if kill_tile_gen(w, x, y, rng, flags) {
            w.revision = w.revision.wrapping_add(1);
            w.mark_chunk(x, y);
        }
    }
    /// `PlaceTile(x, y, kind)`'s general block write (`:59939`, the inactive
    /// cell arm): the empty-cell `Clear(Tile | TilePaint | Slope)` first, then
    /// `active(true); type = kind`. Framing is deferred.
    fn place_at(w: &mut World, x: i32, y: i32, kind: u16) {
        let idx = w.index(x, y);
        // `:60070-60073` — `Clear(Tile | TilePaint | Slope)` on the empty
        // cell: `ClearBlockPaintAndCoating` (`Tile.cs:904-909`) wipes the
        // paint, the Glow (fullbright) and the Echo coatings.
        w.set_invisible_block(x, y, false);
        let t = &mut w.tiles[idx];
        t.flags &= !FLAG_ACTIVE;
        t.flags &= !FLAG_HALF_BRICK;
        t.flags &= !crate::tile::FLAG_INACTIVE;
        t.flags &= !crate::tile::FLAG_FULLBRIGHT;
        t.set_slope(0);
        t.set_paint(0);
        t.frame_x = 0;
        t.frame_y = 0;
        t.kind = kind;
        t.flags |= FLAG_ACTIVE;
        // `:60831-60845` — the default `PlaceTile` arm's sand paint: the
        // plain anniversary 53/396/397 gets colour 7 (the rainbow micro-seed
        // mode folds off, the `edit/place.rs` precedent).
        if matches!(kind, 53 | 396 | 397)
            && w.seeds.contains(SeedFlags::TENTH_ANNIVERSARY)
            && !w
                .seeds
                .intersects(SeedFlags::REMIX | SeedFlags::NOT_THE_BEES | SeedFlags::DONT_STARVE)
        {
            t.set_paint(7);
        }
        w.revision = w.revision.wrapping_add(1);
        w.mark_chunk(x, y);
    }

    // --- `TeleporterGenerator` (`GameContent/Generation/TeleporterGenerator.cs`,
    // `WorldGen.cs:16699-16705`): the `addTeleporters` + `skyblock` arm. ---
    #[derive(Clone, Copy)]
    struct TeleState {
        pairs_to_place: i32,
        min_distance: i32,
        total_attempts: i32,
        total_placed: i32,
        wire_color: i32,
        /// bit 0 = `ForceSupports`, bit 1 = `ClearTiles`.
        flags: u8,
    }
    fn teleporter_in_dungeon_bounds(w: &World, x: i32, y: i32) -> bool {
        let underground = w.seeds.contains(SeedFlags::DRUNK)
            || w.micro_seeds.contains(MicroSeedFlags::NO_SURFACE);
        [true, false].iter().any(|&left| {
            let (_, outer) = super::dungeon_genvars::create_potential_dungeon_bounds(
                w.width,
                w.height,
                w.world_surface,
                w.surface_high,
                w.height - 200,
                left,
                underground,
            );
            outer.contains(x, y)
        })
    }
    fn teleporter_clear_tile(w: &mut World, x: i32, y: i32) {
        if !w.tile(x, y).is_some_and(|t| t.active()) {
            return;
        }
        let i = w.index(x, y);
        {
            let t = &mut w.tiles[i];
            // `Tile.ClearTile()` + `Tile.ClearBlockPaintAndCoating()`.
            t.set_slope(0);
            t.flags &= !(FLAG_ACTIVE | FLAG_HALF_BRICK | crate::tile::FLAG_INACTIVE);
            t.set_paint(0);
            t.flags &= !crate::tile::FLAG_FULLBRIGHT;
        }
        w.set_invisible_block(x, y, false);
    }
    fn teleporter_place_support(w: &mut World, x: i32, y: i32, fallback: u16) {
        let Some(prev) = w.tile(x, y).copied() else {
            return;
        };
        let i = w.index(x, y);
        let newly_active = !prev.active();
        // `:235` — `!Main.tileSolid[tile.type]` is the live table (`A06-0015`).
        let live_solid = w.tile_solid_live(prev.kind);
        let t = &mut w.tiles[i];
        if newly_active {
            t.flags |= FLAG_ACTIVE;
        }
        if newly_active || !live_solid {
            t.kind = fallback;
        }
        // `tile.ClearSlope()`.
        t.set_slope(0);
        t.flags &= !FLAG_HALF_BRICK;
    }
    fn teleporter_clean_up_support(w: &mut World, x: i32, y: i32) {
        teleporter_clear_tile(w, x - 1, y);
        teleporter_clear_tile(w, x, y);
        teleporter_clear_tile(w, x + 1, y);
        let below = w.tile(x, y + 1).copied().unwrap_or_default();
        // `:221` — `!Main.tileSolid[tile5.type]` is the live table.
        let fallback = if !below.active()
            || !w.tile_solid_live(below.kind)
            || w
                .frame_important
                .get(below.kind as usize)
                .copied()
                .unwrap_or(false)
        {
            1
        } else {
            below.kind
        };
        teleporter_place_support(w, x - 1, y + 1, fallback);
        teleporter_place_support(w, x, y + 1, fallback);
        teleporter_place_support(w, x + 1, y + 1, fallback);
    }
    fn teleporter_clear_area_above(w: &mut World, x: i32, y: i32) {
        for i in (x - 1)..=(x + 1) {
            for j in (y - 3)..=y {
                teleporter_clear_tile(w, i, j);
            }
        }
    }
    fn teleporter_add_wire(w: &mut World, x: i32, y: i32, color: i32) {
        let c = match color {
            0 => crate::wiring::WireColor::Red,
            1 => crate::wiring::WireColor::Blue,
            2 => crate::wiring::WireColor::Green,
            _ => crate::wiring::WireColor::Yellow,
        };
        w.wires.set(x, y, c, true);
    }
    fn teleporter_add_wire_from_point_to_point(
        w: &mut World,
        x: i32,
        y: i32,
        x2: i32,
        y2: i32,
        color: i32,
    ) {
        let in_world = |w: &World, x: i32, y: i32| {
            x >= 0 && y >= 0 && x < w.width && y < w.height
        };
        if !in_world(w, x, y) || !in_world(w, x2, y2) {
            return;
        }
        let (mut cx, mut cy) = (x2, y2);
        while cx != x || cy != y {
            teleporter_add_wire(w, cx, cy, color);
            if cx > x {
                cx -= 1;
            }
            if cx < x {
                cx += 1;
            }
            teleporter_add_wire(w, cx, cy, color);
            if cy > y {
                cy -= 1;
            }
            if cy < y {
                cy += 1;
            }
            teleporter_add_wire(w, cx, cy, color);
        }
    }
    fn teleporter_place_tile_235(w: &mut World, x: i32, y: i32) {
        if x < 0 || y < 0 || x >= w.width || y >= w.height {
            return;
        }
        let i = w.index(x, y);
        if !w.tiles[i].active() {
            w.set_invisible_block(x, y, false);
            let t = &mut w.tiles[i];
            t.flags &= !(FLAG_ACTIVE
                | FLAG_HALF_BRICK
                | crate::tile::FLAG_INACTIVE
                | crate::tile::FLAG_FULLBRIGHT);
            t.set_slope(0);
            t.set_paint(0);
            t.frame_x = 0;
            t.frame_y = 0;
        }
        // A06-0017 / `WorldGen.cs:60530-60534` (`PlaceTile` case 235:
        // `Place3x1(i, j, 235); SquareTileFrame(i, j);`) and
        // `TeleporterGenerator.cs:255`: the 5-border gate, 3-cell clear scan
        // (all three inactive), `SolidTile2` floor under every column and the
        // 3×1 frame write (frameX 0/18/36, frameY 0) all live in
        // [`super::place_helpers::place_3x1`].
        super::place_helpers::place_3x1(w, x, y, 235, 0);
        crate::edit::square_tile_frame_gen_legacy(w, x, y);
    }
    fn teleporter_place_plate(w: &mut World, x: i32, y: i32, style: i32) -> bool {
        if x < 2 || y < 2 || x >= w.width - 2 || y >= w.height - 2 {
            return false;
        }
        if w.tile(x, y).is_some_and(|t| t.active()) {
            return false;
        }
        // `Place1x1`'s `SolidTile2(x, y + 1)` floor gate, live `tileSolid`.
        let floor_solid = w.tile(x, y + 1).is_some_and(|t| {
            t.active()
                && w.tile_solid_live(t.kind)
                && ((td::SET_PLATFORMS.has(t.kind) && (t.half_brick() || t.top_slope()))
                    || t.slope() == 0)
                && !t.half_brick()
                && !t.inactive()
        });
        if !floor_solid {
            return false;
        }
        w.set_invisible_block(x, y, false);
        {
            let idx = w.index(x, y);
            let t = &mut w.tiles[idx];
            t.flags &= !(FLAG_HALF_BRICK | crate::tile::FLAG_FULLBRIGHT);
            t.set_slope(0);
            t.set_paint(0);
            t.frame_x = 0;
            t.frame_y = 0;
            t.flags |= FLAG_ACTIVE;
            t.kind = 135;
            t.frame_y = (18 * style) as i16;
        }
        crate::edit::square_tile_frame_gen_legacy(w, x, y);
        true
    }
    fn teleporter_can_put_here(
        w: &World,
        tile_x: i32,
        tile_y: i32,
        min_distance: i32,
        flags: u8,
    ) -> bool {
        let force_supports = flags & 1 != 0;
        let clear_tiles = flags & 2 != 0;
        let (Some(left), Some(center), Some(right)) = (
            w.tile(tile_x - 1, tile_y + 1).copied(),
            w.tile(tile_x, tile_y + 1).copied(),
            w.tile(tile_x + 1, tile_y + 1).copied(),
        ) else {
            return false;
        };
        let frame_important = |k: u16| {
            w.frame_important.get(k as usize).copied().unwrap_or(false)
        };
        if frame_important(left.kind)
            || frame_important(center.kind)
            || frame_important(right.kind)
        {
            return false;
        }
        if !force_supports
            && (!solid(w, tile_x - 1, tile_y + 1)
                || !solid(w, tile_x, tile_y + 1)
                || !solid(w, tile_x + 1, tile_y + 1))
        {
            return false;
        }
        let here = w.tile(tile_x, tile_y).copied().unwrap_or_default();
        let wall = here.wall;
        if matches!(wall, 7 | 8 | 9 | 94..=99)
            || wall == 87
            || wall == 86
            || td::SET_CLOUDS.has(center.kind)
        {
            return false;
        }
        if w.micro_seeds.contains(MicroSeedFlags::DUAL_DUNGEONS)
            && teleporter_in_dungeon_bounds(w, tile_x, tile_y)
        {
            return false;
        }
        if (tile_x - w.spawn_x).abs() + (tile_y - w.spawn_y).abs() < 20 {
            return false;
        }
        if super::traps::is_tile_nearby(w, tile_x, tile_y, 235, min_distance) {
            return false;
        }
        for i in (tile_x - 1)..=(tile_x + 1) {
            for j in (tile_y - 3)..=tile_y {
                let Some(cell) = w.tile(i, j).copied() else {
                    continue;
                };
                if cell.liquid > 0 && cell.liquid_kind() != crate::tile::LiquidKind::Water {
                    return false;
                }
                if cell.active()
                    && (!clear_tiles
                        || !crate::edit::can_kill_tile(w, i, j, |_, _| false))
                {
                    return false;
                }
            }
        }
        true
    }
    fn teleporter_find_spot(
        w: &World,
        rng: &mut Rng,
        placed: i32,
        min_distance: i32,
        flags: u8,
    ) -> Option<(i32, i32)> {
        let beach = 380; // `WorldGen.beachDistance`
        let mut x = rng.range(beach, w.width - beach);
        let underworld_layer = w.height - 200;
        let mut y = if w.seeds.contains(SeedFlags::SKYBLOCK) {
            if placed == 0 {
                50
            } else {
                rng.range(50, underworld_layer - 100)
            }
        } else {
            rng.range(w.world_surface as i32, underworld_layer - 100)
        };
        if w.tile(x, y).is_none_or(|t| t.active()) {
            return None;
        }
        let mut flag = false;
        let mut below = w.tile(x, y + 1).copied().unwrap_or_default();
        while !below.active() {
            y += 1;
            if y > underworld_layer {
                flag = true;
                break;
            }
            below = w.tile(x, y + 1).copied().unwrap_or_default();
        }
        // `TeleporterGenerator.cs:148` — `!Main.tileSolid[tile.type]` live.
        if flag || !w.tile_solid_live(below.kind) {
            return None;
        }
        if !teleporter_can_put_here(w, x, y, min_distance, flags) {
            return None;
        }
        Some((x, y))
    }
    fn teleporter_place_one(w: &mut World, x: i32, y: i32, wire_color: i32) {
        teleporter_place_tile_235(w, x, y);
        let _ = teleporter_place_plate(w, x, y - 1, 4);
        teleporter_add_wire(w, x, y - 1, wire_color);
        teleporter_add_wire(w, x, y, wire_color);
    }
    fn teleporter_try_pair(w: &mut World, rng: &mut Rng, st: &mut TeleState) -> bool {
        let Some((x, y)) =
            teleporter_find_spot(w, rng, st.total_placed, st.min_distance, st.flags)
        else {
            return false;
        };
        let mut num = 500;
        let mut second = None;
        loop {
            if let Some(p) =
                teleporter_find_spot(w, rng, st.total_placed, st.min_distance, st.flags)
            {
                second = Some(p);
                break;
            }
            num -= 1;
            if num <= 0 {
                break;
            }
        }
        let Some((x2, y2)) = second else {
            return false;
        };
        if st.flags & 1 != 0 {
            teleporter_clean_up_support(w, x, y);
            teleporter_clean_up_support(w, x2, y2);
        }
        if st.flags & 2 != 0 {
            teleporter_clear_area_above(w, x, y);
            teleporter_clear_area_above(w, x2, y2);
        }
        teleporter_place_one(w, x, y, st.wire_color);
        teleporter_place_one(w, x2, y2, st.wire_color);
        teleporter_add_wire_from_point_to_point(w, x, y, x2, y2, st.wire_color);
        st.total_placed += 1;
        st.wire_color += 1;
        if st.wire_color > 3 {
            st.wire_color = 1;
        }
        true
    }
    fn teleporters_ungated(w: &mut World, rng: &mut Rng) {
        let num = w.width as f32 / 4200.0f32;
        let pairs_to_place = (10.0f32 * num) as i32;
        let total_attempts = (40000.0f32 * num) as i32;
        let mut st = TeleState {
            pairs_to_place,
            min_distance: 300,
            total_attempts,
            total_placed: 0,
            wire_color: 1,
            flags: 0,
        };
        let mut i = 0i32;
        while (i as f32) < (total_attempts as f32) * 0.5f32 {
            if teleporter_try_pair(w, rng, &mut st) && st.total_placed >= st.pairs_to_place {
                return;
            }
            i += 1;
        }
        st.flags |= 1;
        let min_distance = st.min_distance;
        st.min_distance = min_distance / 2;
        while (i as f32) < (total_attempts as f32) * 0.75f32 {
            if teleporter_try_pair(w, rng, &mut st) && st.total_placed >= st.pairs_to_place {
                return;
            }
            i += 1;
        }
        st.flags |= 2;
        st.min_distance = min_distance / 3;
        while i < total_attempts {
            if teleporter_try_pair(w, rng, &mut st) && st.total_placed >= st.pairs_to_place {
                break;
            }
            i += 1;
        }
    }

    if teleporters_only {
        teleporters_ungated(world, rng);
        return;
    }

    let (max_x, max_y) = (world.width, world.height);
    // `slope_tile`/`pound_tile` take a `UnifiedRandom` for their `!generating`
    // effects; a generating pass never touches it (one shared stand-in).
    let mut frame_rng = crate::unified_random::UnifiedRandom::new(0);

    // --- sweep 1 (`:16522-16666`) ------------------------------------------
    for i in 20..max_x - 20 {
        for j in 20..max_y - 20 {
            // `:16527` — the PreventsSlopes pair.
            if (act(world, i, j)
                && td::SET_PREVENTS_SLOPES_DURING_GENERATION.has(kind_at(world, i, j)))
                || (act(world, i, j - 1)
                    && td::SET_PREVENTS_SLOPES_DURING_GENERATION.has(kind_at(world, i, j - 1)))
            {
                continue;
            }
            if !act(world, i, j - 1)
                && (!act(world, i - 1, j) || kind_at(world, i - 1, j) != 136)
                && (!act(world, i + 1, j) || kind_at(world, i + 1, j) != 136)
            {
                // `:16531-16609` — the soil-slope repair block.
                if solid(world, i, j)
                    && SET_CAN_BE_CLEARED_DURING_GENERATION.has(kind_at(world, i, j))
                {
                    let left_flat = !act(world, i - 1, j)
                        || crate::tileobject::block_type(&cell(world, i - 1, j)) == 0;
                    let right_flat = !act(world, i + 1, j)
                        || crate::tileobject::block_type(&cell(world, i + 1, j)) == 0;
                    if left_flat && right_flat {
                        // `:16535-16604` — the below-solid repairs.
                        if solid(world, i, j + 1) {
                            if !solid(world, i - 1, j)
                                && !half(world, i - 1, j + 1)
                                && solid(world, i - 1, j + 1)
                                && solid(world, i + 1, j)
                                && !act(world, i + 1, j - 1)
                            {
                                if rng.chance(2) {
                                    slope_at(world, &mut frame_rng, i, j, 2);
                                } else {
                                    pound_at(world, &mut frame_rng, i, j);
                                }
                            } else if !solid(world, i + 1, j)
                                && !half(world, i + 1, j + 1)
                                && solid(world, i + 1, j + 1)
                                && solid(world, i - 1, j)
                                && !act(world, i - 1, j - 1)
                            {
                                if rng.chance(2) {
                                    slope_at(world, &mut frame_rng, i, j, 1);
                                } else {
                                    pound_at(world, &mut frame_rng, i, j);
                                }
                            } else if solid(world, i + 1, j + 1)
                                && solid(world, i - 1, j + 1)
                                && !act(world, i + 1, j)
                                && !act(world, i - 1, j)
                            {
                                pound_at(world, &mut frame_rng, i, j);
                            }
                            // `:16563-16603` — the overhang removals (the
                            // `SolidTile(i, j)` recheck reads the writes above).
                            if solid(world, i, j) {
                                if solid(world, i - 1, j)
                                    && solid(world, i + 1, j + 2)
                                    && !act(world, i + 1, j)
                                    && !act(world, i + 1, j + 1)
                                    && !act(world, i - 1, j - 1)
                                {
                                    kill_at(world, i, j, rng);
                                } else if solid(world, i + 1, j)
                                    && solid(world, i - 1, j + 2)
                                    && !act(world, i - 1, j)
                                    && !act(world, i - 1, j + 1)
                                    && !act(world, i + 1, j - 1)
                                {
                                    kill_at(world, i, j, rng);
                                } else if !act(world, i - 1, j + 1)
                                    && !act(world, i - 1, j)
                                    && solid(world, i + 1, j)
                                    && solid(world, i, j + 2)
                                {
                                    if rng.chance(5) {
                                        kill_at(world, i, j, rng);
                                    } else if rng.chance(5) {
                                        pound_at(world, &mut frame_rng, i, j);
                                    } else {
                                        slope_at(world, &mut frame_rng, i, j, 2);
                                    }
                                } else if !act(world, i + 1, j + 1)
                                    && !act(world, i + 1, j)
                                    && solid(world, i - 1, j)
                                    && solid(world, i, j + 2)
                                {
                                    if rng.chance(5) {
                                        kill_at(world, i, j, rng);
                                    } else if rng.chance(5) {
                                        pound_at(world, &mut frame_rng, i, j);
                                    } else {
                                        slope_at(world, &mut frame_rng, i, j, 1);
                                    }
                                }
                            }
                        }
                        // `:16605-16608` — the unsupported middle kill.
                        if solid(world, i, j) && !act(world, i - 1, j) && !act(world, i + 1, j) {
                            kill_at(world, i, j, rng);
                        }
                    }
                } else if !act(world, i, j)
                    && solid(world, i, j + 1)
                    && kind_at(world, i, j + 1) != 151
                    && kind_at(world, i, j + 1) != 274
                {
                    // `:16611-16651` — the two hollow-arm fills (495 keeps 495).
                let fill = |w: &mut World, wx: i32, nx: i32| {
                    let kind = if kind_at(w, nx, j) == 495 {
                        495
                    } else {
                        kind_at(w, i, j + 1)
                    };
                    place_at(w, wx, j, kind);
                };
                if kind_at(world, i + 1, j) != 190
                    && kind_at(world, i + 1, j) != 48
                    && kind_at(world, i + 1, j) != 232
                    && solid(world, i - 1, j + 1)
                    && solid(world, i + 1, j)
                    && !act(world, i - 1, j)
                    && !act(world, i + 1, j - 1)
                {
                    fill(world, i, i + 1);
                    if rng.chance(2) {
                        slope_at(world, &mut frame_rng, i, j, 2);
                    } else {
                        pound_at(world, &mut frame_rng, i, j);
                    }
                }
                if kind_at(world, i - 1, j) != 190
                    && kind_at(world, i - 1, j) != 48
                    && kind_at(world, i - 1, j) != 232
                    && solid(world, i + 1, j + 1)
                    && solid(world, i - 1, j)
                    && !act(world, i + 1, j)
                    && !act(world, i - 1, j - 1)
                {
                    fill(world, i, i - 1);
                    if rng.chance(2) {
                        slope_at(world, &mut frame_rng, i, j, 1);
                    } else {
                        pound_at(world, &mut frame_rng, i, j);
                    }
                }
            }
            } else if !act(world, i, j + 1)
                && rng.chance(2)
                && solid(world, i, j)
                && solid(world, i, j - 1)
                && (!act(world, i + 1, j)
                    || crate::tileobject::block_type(&cell(world, i + 1, j)) == 0)
                && (!act(world, i - 1, j)
                    || crate::tileobject::block_type(&cell(world, i - 1, j)) == 0)
            {
                // `:16653-16663` — the unsupported-cell reverse slopes (3/4)
                // with the `Next(2)` draw before the `SolidTile` tests.
                if solid(world, i - 1, j) && !solid(world, i + 1, j) && solid(world, i - 1, j - 1)
                {
                    slope_at(world, &mut frame_rng, i, j, 3);
                } else if solid(world, i + 1, j)
                    && !solid(world, i - 1, j)
                    && solid(world, i + 1, j - 1)
                {
                    slope_at(world, &mut frame_rng, i, j, 4);
                }
            }
        }
    }

    // --- sweep 2 (`:16667-16698`), one roll per cell ------------------------
    for k in 20..max_x - 20 {
        for l in 20..max_y - 20 {
            if rng.chance(2)
                && !act(world, k, l - 1)
                && kind_at(world, k, l) != 137
                && kind_at(world, k, l) != 48
                && kind_at(world, k, l) != 232
                && kind_at(world, k, l) != 191
                && kind_at(world, k, l) != 151
                && kind_at(world, k, l) != 274
                && kind_at(world, k, l) != 75
                && kind_at(world, k, l) != 76
                && solid(world, k, l)
                && (!act(world, k - 1, l) || kind_at(world, k - 1, l) != 137)
                && (act(world, k + 1, l) || kind_at(world, k + 1, l) != 137)
            {
                if solid(world, k, l + 1) && solid(world, k + 1, l) && !act(world, k - 1, l) {
                    slope_at(world, &mut frame_rng, k, l, 2);
                }
                if solid(world, k, l + 1) && solid(world, k - 1, l) && !act(world, k + 1, l) {
                    slope_at(world, &mut frame_rng, k, l, 1);
                }
            }
            // `:16683-16686` — the sand smooth.
            if act(world, k, l) && td::SET_CONVERSION_SAND.has(kind_at(world, k, l)) {
                crate::edit::smooth_slope(world, k, l, false, true, |_, _| false);
            }
            // `:16687-16696` — the unsupported-slope removal.
            if slope_of(world, k, l) == 1 && !solid(world, k - 1, l) {
                slope_at(world, &mut frame_rng, k, l, 0);
                pound_at(world, &mut frame_rng, k, l);
            }
            if slope_of(world, k, l) == 2 && !solid(world, k + 1, l) {
                slope_at(world, &mut frame_rng, k, l, 0);
                pound_at(world, &mut frame_rng, k, l);
            }
        }
    }
    // `:16699-16705` — the `addTeleporters` + `skyblock` generator arm.
    if world.micro_seeds.contains(MicroSeedFlags::ADD_TELEPORTERS)
        && super::skyblock::deny_some_generation(world.seeds, world.micro_seeds)
    {
        teleporters_ungated(world, rng);
    }
    // `:16706-16709` — the trailing tileSolid writes: 137 is restored here
    // (the JungleShrines tail cleared it at `:16223`); 190/192 clear through
    // the live slots until Piles restores them (`:19608-19609`).
    world.tile_solid_137 = true;
    world.tile_solid_190 = false;
    world.tile_solid_192 = false;
}

/// The `Trees` generation pass (`WorldGen.cs:20102-20125`): the epic-tree
/// scatter (`GrowEpicTree`, `:27492-27945`) followed by the verbatim
/// `AddTrees` (`:31668-31754`).
///
/// The scatter runs `ceil(maxTilesX * 0.003)` times on classic worlds only
/// (`!drunkWorldGen && !tenthAnniversaryWorld`, `:20107`): each iteration
/// draws a centre column `Next(50, maxTilesX - 50)` and a half-width
/// `Next(25, 50)`, then attempts `GrowEpicTree` on every column/row of
/// `[centre - half, centre + half) x [20, worldSurface)` (`:20109-20121`).
///
/// `AddTrees` (`:31670-31671`) then draws the two beach-palm densities
/// (`0.1 + NextDouble() * 0.35`) and runs the interleaved per-column forest
/// loop (`:31676-31724`): the 380-tile palm band roll, the grass-2
/// `Next(num5)` gate (616/596 vanity trees on a hit, the kind-5 `GrowTree`
/// otherwise) and the two `Next(3)`/`Next(4)` column skips. On remix the
/// underground `Next(7)` arm (`:31730-31752`) follows, since the pass calls
/// `AddTrees()` with the default `undergroundOnly = false`.
pub(crate) fn plant_trees(world: &mut World, rng: &mut Rng, _surface: &[i32], world_surface: i32) {
    let width = world.width;
    let drunk = world.seeds.contains(SeedFlags::DRUNK);
    let tenth = world.seeds.contains(SeedFlags::TENTH_ANNIVERSARY);
    let remix = world.seeds.contains(SeedFlags::REMIX);
    // `:20107-20121` — the epic-tree scatter ahead of `AddTrees`.
    if !drunk && !tenth {
        // `for (i = 0; (double)i < (double)maxTilesX * 0.003; i++)`: the
        // fractional bound admits `ceil` iterations.
        let count = (width as f64 * 0.003).ceil() as i32;
        for _ in 0..count {
            let centre = rng.range(50, width - 50);
            let half = rng.range(25, 50);
            for j in (centre - half)..(centre + half) {
                for k in 20..world_surface {
                    grow_epic_tree(world, j, k, rng);
                }
            }
        }
    }
    // `:31670-31671` — the two beach densities, drawn once.
    let (palm_left, palm_right) = (0.1 + rng.next_f64() * 0.35, 0.1 + rng.next_f64() * 0.35);
    // `:31676-31724` — the surface forest, palm bands interleaved per row.
    let mut i = 1;
    while i < width - 1 {
        for j in 20..world_surface {
            // `:31680-31690` — the beach palm band. Only the two bands draw;
            // the middle band skips without a roll.
            if i < super::ocean::ZONE_MARGIN {
                if rng.next_f64() < palm_left
                    && world.tile(i, j).is_some_and(|t| t.liquid == 0)
                {
                    crate::growth::try_growing_tree_by_type(world, 323, i, j, rng);
                }
            } else if i > width - super::ocean::ZONE_MARGIN {
                if rng.next_f64() < palm_right
                    && world.tile(i, j).is_some_and(|t| t.liquid == 0)
                {
                    crate::growth::try_growing_tree_by_type(world, 323, i, j, rng);
                }
            }
            // `:31691-31699` — `num5 = 20; drunk /= 3; remix /= 2` (the
            // divisions stack, so a combined seed draws the third value).
            let mut num5 = 20;
            if drunk {
                num5 /= 3;
            }
            if remix {
                num5 /= 2;
            }
            // `:31700-31714` — the grass-2 gate and the 616/596 vs kind-5
            // dispatch.
            let grass2 = world
                .tile(i, j)
                .is_some_and(|t| t.active() && t.kind == TILE_GRASS);
            if grass2 && (tenth || rng.range(0, num5) == 0) {
                if rng.range(0, 2) == 0 {
                    crate::growth::try_growing_tree_by_type(world, 616, i, j, rng);
                } else {
                    crate::growth::try_growing_tree_by_type(world, 596, i, j, rng);
                }
            } else {
                // `:31713` — `TryGrowingTreeByType(5)` -> `GrowTree`.
                crate::growth::try_growing_tree_by_type(world, 5, i, j, rng);
            }
        }
        // `:31716-31723` — the two column skips; both rolls always draw.
        if rng.range(0, 3) == 0 {
            i += 1;
        }
        if rng.range(0, 4) == 0 {
            i += 1;
        }
        i += 1;
    }
    // `:31726-31753` — the remix underground arm (`AddTrees` with the default
    // `undergroundOnly = false` still runs it on remix worlds).
    if remix {
        let y0 = world_surface;
        let y1 = world.height - 300;
        for k in 1..width - 1 {
            for l in y0..y1 {
                let grass2 = world
                    .tile(k, l)
                    .is_some_and(|t| t.active() && t.kind == TILE_GRASS);
                if grass2 && (tenth || rng.range(0, 7) == 0) {
                    if rng.range(0, 2) == 0 {
                        crate::growth::try_growing_tree_by_type(world, 616, k, l, rng);
                    } else {
                        crate::growth::try_growing_tree_by_type(world, 596, k, l, rng);
                    }
                } else {
                    crate::growth::try_growing_tree_by_type(world, 5, k, l, rng);
                }
            }
        }
    }
}

/// `WorldGen.GrowEpicTree` (`WorldGen.cs:27492-27945`): the tall 1.4 epic tree
/// the `Trees` pass scatters over the surface before `AddTrees`. Walks the
/// sapling stack at `y`, then on a flat grass cell with a grass/jungle/
/// mushroom-109 neighbour and a clear `(i-2..=i+2) x (j-55..=j-1)` box grows
/// a 20-30-tall trunk (drunk: 3-6). The trunk loop is top-to-bottom: the
/// per-row `Next(3)` column variant then `Next(10)` branch style (the
/// bottom/top rows force the style to 0), the 5/7 left and 6/7 right branch
/// arms, then the neighbour-remapped forks/base and the `Next(13)` canopy cap,
/// closing with `RangeFrame`. Unlike `GrowTree` the epic tree has no
/// wall/liquid gate and copies no paint.
fn grow_epic_tree(world: &mut World, i: i32, y: i32, rng: &mut Rng) -> bool {
    if i < 0 || i >= world.width {
        return false;
    }
    // `:27498` — the eligibility neighbour test: active + a soil kind, no
    // half-brick/slope gate (that stricter shape is the base-orientation test
    // at `:27763`/`:27767`).
    let side_kind = |world: &World, dx: i32, row: i32| {
        world
            .tile(i + dx, row)
            .is_some_and(|t| t.active() && matches!(t.kind, TILE_GRASS | 23 | 60 | 109))
    };
    // `:27494-27497` — the sapling stack walk.
    let mut j = y;
    while world.tile(i, j).is_some_and(|t| t.active() && t.kind == 20) {
        j += 1;
    }
    // `:27498` — the ground/above/neighbour gates.
    let ground_ok = world.tile(i, j).is_some_and(|t| {
        t.active() && !t.half_brick() && t.slope() == 0 && t.kind == TILE_GRASS
    });
    if !ground_ok {
        return false;
    }
    let above_open = world
        .tile(i, j - 1)
        .is_some_and(|t| t.wall == 0 && t.liquid == 0);
    if !above_open || (!side_kind(world, -1, j) && !side_kind(world, 1, j)) {
        return false;
    }
    // `:27500-27501` — the 2-column, 55-row clear box.
    if !crate::growth::empty_tile_check(world, i - 2, i + 2, j - 55, j - 1, Some(20)) {
        return false;
    }
    // `:27503-27509` — the height roll (drunk overrides it with 3-6).
    let mut num2 = rng.range(20, 30);
    if world.seeds.contains(SeedFlags::DRUNK) {
        num2 = rng.range(3, 7);
    }
    // `:27510-27759` — the trunk loop, top (`j-num2`) to bottom (`j-1`).
    let mut left_last = false;
    let mut right_last = false;
    for k in (j - num2)..j {
        let num3 = rng.range(0, 3);
        let mut num4 = rng.range(0, 10);
        if k == j - 1 || k == j - num2 {
            num4 = 0;
        }
        while ((num4 == 5 || num4 == 7) && left_last)
            || ((num4 == 6 || num4 == 7) && right_last)
        {
            num4 = rng.range(0, 10);
        }
        left_last = num4 == 5 || num4 == 7;
        right_last = num4 == 6 || num4 == 7;
        // The column frame table (`:27535-27673`): frameX from the branch
        // style, frameY from the row variant `num3 * 22`.
        let (fx, fy0) = match num4 {
            1 => (0i16, 66i16),
            2 => (22, 0),
            3 => (44, 66),
            4 => (22, 66),
            5 => (88, 0),
            6 => (66, 66),
            7 => (110, 66),
            _ => (0, 0),
        };
        epic_put(world, i, k, fx, fy0 + num3 as i16 * 22);
        // `:27674-27715` — the left branch (`Next(3)` variant, `Next(3) < 2`
        // picking the 198+ canopy art).
        if num4 == 5 || num4 == 7 {
            let v = rng.range(0, 3) as i16;
            if rng.range(0, 3) < 2 {
                epic_put(world, i - 1, k, 44, 198 + v * 22);
            } else {
                epic_put(world, i - 1, k, 66, v * 22);
            }
        }
        // `:27716-27759` — the right branch.
        if num4 == 6 || num4 == 7 {
            let v = rng.range(0, 3) as i16;
            if rng.range(0, 3) < 2 {
                epic_put(world, i + 1, k, 66, 198 + v * 22);
            } else {
                epic_put(world, i + 1, k, 88, 66 + v * 22);
            }
        }
    }
    // `:27760-27800` — the base orientation remapped by the flat soil
    // neighbours (the stricter half-brick/slope predicate).
    let mut num5 = rng.range(0, 3);
    let flag3 = world.tile(i - 1, j).is_some_and(|t| {
        t.active()
            && !t.half_brick()
            && t.slope() == 0
            && matches!(t.kind, TILE_GRASS | 23 | 60 | 109)
    });
    let flag4 = world.tile(i + 1, j).is_some_and(|t| {
        t.active()
            && !t.half_brick()
            && t.slope() == 0
            && matches!(t.kind, TILE_GRASS | 23 | 60 | 109)
    });
    if !flag3 {
        if num5 == 0 {
            num5 = 2;
        }
        if num5 == 1 {
            num5 = 3;
        }
    }
    if !flag4 {
        if num5 == 0 {
            num5 = 1;
        }
        if num5 == 2 {
            num5 = 3;
        }
    }
    if flag3 && !flag4 {
        num5 = 2;
    }
    if flag4 && !flag3 {
        num5 = 1;
    }
    // `:27801-27821` — the right fork.
    if num5 == 0 || num5 == 1 {
        let v = rng.range(0, 3) as i16;
        epic_put(world, i + 1, j - 1, 22, 132 + v * 22);
    }
    // `:27822-27842` — the left fork.
    if num5 == 0 || num5 == 2 {
        let v = rng.range(0, 3) as i16;
        epic_put(world, i - 1, j - 1, 44, 132 + v * 22);
    }
    // `:27843-27897` — the centre base row (`num5 == 3` writes none).
    let v = rng.range(0, 3) as i16;
    match num5 {
        0 => epic_put(world, i, j - 1, 88, 132 + v * 22),
        1 => epic_put(world, i, j - 1, 0, 132 + v * 22),
        2 => epic_put(world, i, j - 1, 66, 132 + v * 22),
        _ => {}
    }
    // `:27898-27935` — the canopy cap: `Next(13) != 0` keeps the marker art.
    let canopy = rng.range(0, 13) != 0;
    let v = rng.range(0, 3) as i16;
    epic_put(world, i, j - num2, if canopy { 22 } else { 0 }, 198 + v * 22);
    // `:27936` — `WorldGen.RangeFrame(i - 2, j - num2 - 1, i + 2, j + 1)`
    // (`:81909-81922`) walks `[startX-1 ..= endX+1] x [startY-1 ..= endY+1]`
    // and calls `TileFrame(i, j)` + `Framing.WallFrame(i, j)` with their
    // default `resetFrame = false` (`:82837`, `Framing.cs:326`). That is the
    // inclusive rectangle `[i-3 ..= i+3] x [j-num2-2 ..= j+2]`. Tile 5 is
    // frame-important from `boot_statics`, so the frames just written survive
    // — no per-call global flag mutation.
    crate::framing::reframe_rect(world, i - 3, j - num2 - 2, i + 3, j + 2, false);
    true
}

/// The epic-tree field write (`Main.tile[x, y].active(true); .type = 5;
/// .frameX/Y`): a field mutation, so the wall/liquid/paint behind the tree
/// survive as in vanilla (the `GrowTree` `put_tree_tile` precedent, without
/// the paint copy the epic arm does not do).
fn epic_put(world: &mut World, x: i32, y: i32, fx: i16, fy: i16) {
    if x < 0 || y < 0 || x >= world.width || y >= world.height {
        return;
    }
    let idx = world.index(x, y);
    let t = &mut world.tiles[idx];
    t.flags |= FLAG_ACTIVE;
    t.kind = tree::TREE;
    t.frame_x = fx;
    t.frame_y = fy;
}

/// Ports the vanilla Weeds sweep (`GrassPlantsEvilPlantsAndPumpkinsOnSurface`,
/// `WorldGen.cs:20226-20283`). The C# loops every column/row with no scatter-RNG:
/// a grass-2 cell gets a tile-3 tuft, corrupt 23 → 24, crimson 199 → 201 and ash
/// 633 → 637, each placed through `PlaceTile(..., mute: true)` only when the cell
/// above is free. `place_flower` carries the per-cell style/frame rolls.
pub(crate) fn plant_surface_flora(world: &mut World, rng: &mut Rng, width: i32, _surface: &[i32]) {
    // Tile 3 contains the short grass, flowers and mushrooms; frames are explicit,
    // so the tile is flagged important.
    world.frame_important[3] = true;
    // `:20249` — the C# loops every column (`l = 0 .. Main.maxTilesX`), so the
    // edge columns 0 and width-1 also plant (and draw) before the interior.
    for x in 0..width {
        for y in 1..world.height {
            // `:20252-20280` — the ground kind and its `nactive` predicate.
            let (ground_kind, nactive) = match world.tile(x, y) {
                Some(t) => (t.kind, t.active() && !t.inactive()),
                None => continue,
            };
            let plant = match ground_kind {
                TILE_GRASS if nactive => 3u16,
                23 if nactive => 24u16,
                199 if nactive => 201u16,
                633 if nactive => 637u16,
                _ => continue,
            };
            // Every arm requires an inactive cell above (`!active()`).
            if world.tile(x, y - 1).is_some_and(|t| t.active()) {
                continue;
            }
            place_flower(world, x, y - 1, plant, rng);
            // `:20258-20259` — the grass-2 arm copies the ground's paint and
            // coating (`CopyPaintAndCoating`) to the tuft; the 23/199/633 arms
            // do not. `extras` is the port's coating/extra byte.
            if plant == 3 {
                let (dst, src) = (world.index(x, y - 1), world.index(x, y));
                let (paint, extras) = (world.tiles[src].paint(), world.extras_at(src));
                if let Some(tuft) = world.tile_mut(x, y - 1) {
                    tuft.set_paint(paint);
                }
                world.set_extras_at(dst, extras);
            }
        }
    }
}

/// Plants cacti (tile 80) on flat desert sand inside the desert band.
///
/// Retired with M5-OCEAN phase 5: the faithful `Cactus, Palm Trees, & Coral`
/// pass (`WorldGen.cs:21487`) тАФ its middle zone's `PlantCactus` covers the
/// desert's cacti with the vanilla density тАФ replaced this compact scatter.
#[allow(dead_code)]
pub(crate) fn plant_cacti(world: &mut World, rng: &mut Rng, map: &SurfaceMap, width: i32) {
    // --- desert cacti -------------------------------------------------------
    // Tile 80 is NOT frame-important (`Main.cs:7969-7971` skips 80): it is
    // framed by `CactusFrame`; the 7x3 grid here is y=0 top, 18 middle, 36 base.
    let desert_enabled = map.desert_enabled;
    let desert_start = map.desert_start;
    let desert_end = map.desert_end;
    let surface = &map.heights;
    if desert_enabled {
        let mut x = desert_start + 6;
        while x < desert_end - 6 {
            x += rng.range(6, 18);
            if x < 4 || x >= width - 4 {
                continue;
            }
            let top = surface[x as usize];
            if top < 8 {
                continue;
            }
            let flat = surface[(x - 1) as usize] == top && surface[(x + 1) as usize] == top;
            let ground_ok = world
                .tile(x, top)
                .is_some_and(|t| t.active() && t.kind == TILE_SAND && t.slope() == 0);
            if !flat || !ground_ok {
                continue;
            }
            let h = rng.range(2, 5);
            if top - h < 2 {
                continue;
            }
            let mut clear = true;
            for dy in 1..=h {
                if world.tile(x, top - dy).is_some_and(|t| t.active()) {
                    clear = false;
                    break;
                }
            }
            if !clear {
                continue;
            }
            for dy in 1..=h {
                let frame_y = if dy == h {
                    0
                } else if dy == 1 {
                    36
                } else {
                    18
                };
                let i = world.index(x, top - dy);
                world.tiles[i] = Tile {
                    kind: 80,
                    frame_x: 0,
                    frame_y,
                    flags: FLAG_ACTIVE,
                    ..Default::default()
                };
            }
        }
    }
}

/// The `Spreading Grass` pass's classic arm
/// (`WorldGen.cs:18366-18575`, W4-d104 pass 31 тАФ the full pass name is
/// `SpreadingGrassOnSurfaceSunflowersEvilsOnSurfaceAndLavaCleanup`): the
/// two surface sweeps. The remix arm (`:18483-18572` тАФ the surface-layer
/// grass, the sunflowers, the evil Convert band, the hive/lava cleanup) is
/// ported at [`pass_spreading_grass_remix`] (F489 c3402) and run by
/// `pipeline.rs::step_spreading_grass` after this classic body on the remix
/// lane. The classic arm draws NO RNG тАФ the step still takes its own
/// `pass_rng("Spreading Grass")` stream slot so the remix arm lands without
/// a ledger shift.
///
/// Sweep 1 (`:18371-18449`): over the ┬▒50-margin columns down to
/// `worldSurface`, the jungle-grass 60 spreads to adjacent dirt (grass
/// over open air, mud under a cover), and the stone/snow/ore cells take
/// the ┬▒3-box's biome flavour (the sand 53 latch, the 59/60/147/161/
/// 199/23 picks, the open-air-above `flag` gate, the evil cover veto and
/// the jungle-band grass/mud split).
///
/// Sweep 2 (`:18450-18481`): over the ┬▒10-margin columns, the FIRST
/// surface dirt cell (the `flag2` open-sky latch, reset by any wall-less
/// air cell) takes the LIVE `SpreadGrass(num3, num4)` call (`:18463`) тАФ
/// the defaults `dirt: 0, grass: 2, repeat: true` (`:75978`), so the
/// bounded 3├Ч3 recursion fires. The `repeat: false` call at `:18468` is
/// ONLY the unreachable `catch` fallback (SpreadGrass carries its own
/// try/catch `:75980/:76086` and never throws) тАФ research/86 ┬з6.1. The
/// column scan breaks past `worldSurfaceHigh`.
pub(crate) fn pass_spreading_grass(
    world: &mut World,
    world_surface: f64,
    surface_high: f64,
    jungle_min_x: i32,
    jungle_max_x: i32,
) {
    // --- sweep 1: the biome retypes (`:18371-18442`) -----------------------
    for i in 50..(world.width - 50) {
        let mut j = 50;
        while (j as f64) <= world_surface {
            if world.tile(i, j).is_some_and(|t| t.active()) {
                let kind = world.tile(i, j).map(|t| t.kind).unwrap_or(0);
                if kind == 60 {
                    // The jungle-grass spread (`:18378-18394`).
                    for k in (i - 1)..=(i + 1) {
                        for l in (j - 1)..=(j + 1) {
                            if world
                                .tile(k, l)
                                .is_some_and(|t| t.active() && t.kind == 0)
                            {
                                let covered = world.tile(k, l - 1).is_some_and(|t| t.active());
                                if let Some(t) = world.tile_mut(k, l) {
                                    t.kind = if covered { 59 } else { 60 };
                                }
                            }
                        }
                    }
                } else if kind == 1 || kind == 40 || crate::tiledata::SET_ORE.has(kind) {
                    // The ┬▒3 flavour scan (`:18395-18418`).
                    let num = 3;
                    let mut flag = false;
                    let mut num2 = 0u16;
                    for m in (i - num)..=(i + num) {
                        for n in (j - num)..=(j + num) {
                            if let Some(t) = world.tile(m, n) {
                                if t.active() {
                                    if t.kind == 53 || num2 == 53 {
                                        num2 = 53;
                                    } else if matches!(t.kind, 59 | 60 | 147 | 161 | 199 | 23) {
                                        num2 = t.kind;
                                    }
                                } else if n < j && t.wall == 0 {
                                    flag = true;
                                }
                            }
                        }
                    }
                    if flag {
                        // The cover vetoes (`:18421-18436`).
                        match num2 {
                            23 | 199 => {
                                if world.tile(i, j - 1).is_some_and(|t| t.active()) {
                                    num2 = 0;
                                }
                            }
                            59 | 60 => {
                                if i >= jungle_min_x && i <= jungle_max_x {
                                    let covered =
                                        world.tile(i, j - 1).is_some_and(|t| t.active());
                                    num2 = if covered { 59 } else { 60 };
                                }
                            }
                            _ => {}
                        }
                        if let Some(t) = world.tile_mut(i, j) {
                            // `:18444` - `Main.tile[i, j].type = num2` with no
                            // liquid gate (F10: the C# does not test liquid).
                            t.kind = num2;
                        }
                    }
                }
            }
            j += 1;
        }
    }
    // --- sweep 2: the first-surface grass (`:18450-18481`) -----------------
    for num3 in 10..(world.width - 10) {
        let mut flag2 = true;
        let mut num4 = 0;
        while (num4 as f64) < world_surface - 1.0 {
            if world.tile(num3, num4).is_some_and(|t| t.active()) {
                if flag2
                    && world.tile(num3, num4).is_some_and(|t| t.kind == 0)
                {
                    // The LIVE call `grassSpread = 0; SpreadGrass(num3,
                    // num4)` (`:18462-18463`) тАФ the default `repeat: true`
                    // (`:75978`); the `repeat: false` at `:18468` is the
                    // dead catch arm (research/86 ┬з6.1).
                    let mut grass_spread = 0i32;
                    super::evil::spread_evil_grass(
                        world,
                        num3,
                        num4,
                        0,
                        2,
                        world_surface,
                        &mut grass_spread,
                        true,
                    );
                }
                if (num4 as f64) > surface_high {
                    break;
                }
                flag2 = false;
            } else if world.tile(num3, num4).map(|t| t.wall).unwrap_or(0) == 0 {
                flag2 = true;
            }
            num4 += 1;
        }
    }
}

/// The remix arm of `Spreading Grass` (`WorldGen.cs:18483-18572`, F489
/// c3402): the surface-layer dirt→grass sweep, the 1-in-20 sunflower sweep
/// (`PlaceTile(..., 27, mute: true)`), the evil `Convert` band with
/// `color(0)`/`wallColor(0)`, and the `QuickWater(-2)` + liquid-box drain.
/// Runs on the pass's `genRand` stream after the classic arm (which draws no
/// RNG).
///
/// Wired in `pipeline.rs::step_spreading_grass` on the remix lane after the
/// classic arm with `gv.layers().rock_low as i32` (`GenVars.remixSurfaceLayerLow`,
/// `TerrainPass.cs:242`), `world.height - 350`
/// (`GenVars.remixSurfaceLayerHigh`, `TerrainPass.cs:240,243`),
/// `gv.water_line`, `gv.shimmer_position` and `&mut streams.pass_rng()`.
pub(crate) fn pass_spreading_grass_remix(
    world: &mut World,
    gv: &super::pipeline::GenVars,
    world_surface: f64,
    remix_layer_low: i32,
    remix_layer_high: i32,
    water_line: i32,
    shimmer_position: Option<(i32, i32)>,
    rng: &mut Rng,
) {
    let (width, height) = (world.width, world.height);
    // `:18486-18495` — the surface-layer dirt 0 → grass 2 sweep. The
    // `Next(-1, 2)` start roll is drawn ONCE per column (the C# loop init).
    for x in 5..width - 5 {
        let mut y = remix_layer_low + rng.range(-1, 2);
        while y < remix_layer_high {
            let is_dirt = world.tile(x, y).is_some_and(|t| t.kind == 0 && t.active());
            if is_dirt
                && (!world.tile_active(x - 1, y - 1)
                    || !world.tile_active(x, y - 1)
                    || !world.tile_active(x + 1, y - 1)
                    || !world.tile_active(x - 1, y)
                    || !world.tile_active(x + 1, y)
                    || !world.tile_active(x - 1, y + 1)
                    || !world.tile_active(x, y + 1)
                    || !world.tile_active(x + 1, y + 1))
            {
                if let Some(t) = world.tile_mut(x, y) {
                    t.kind = 2;
                }
            }
            y += 1;
        }
    }
    // `:18497-18506` — the sunflower sweep: grass 2 with open air above and
    // `Next(20) == 0` takes `PlaceTile(x, y - 1, 27, mute: true)`. The
    // `place_sunflower` wrapper carries the PlaceTile liquid gate + seat
    // clear + `PlaceSunflower` style draws, all on this stream.
    for x in 5..width - 5 {
        let mut y = remix_layer_low + rng.range(-1, 2);
        while y < remix_layer_high {
            if world.tile(x, y).is_some_and(|t| t.kind == 2)
                && !world.tile_active(x, y - 1)
                && rng.range(0, 20) == 0
            {
                place_sunflower(world, x, y - 1, world_surface, rng);
            }
            y += 1;
        }
    }
    // `:18508-18551` — the evil conversion band. `||` short-circuits: the
    // first `Next(3)` is drawn for EVERY cell, the second only when the
    // first test failed, the third only when both failed (`:18519`).
    let conversion_type = if world.crimson { 4 } else { 1 };
    let num9 = width / 7;
    let drunk = world.seeds.contains(SeedFlags::DRUNK);
    let crimson_left = world.crimson_left;
    for x in 10..width - 10 {
        for y in 10..height - 10 {
            let in_band = (y as f64) < world_surface + rng.range(0, 3) as f64
                || x < num9 + rng.range(0, 3)
                || x >= width - num9 - rng.range(0, 3);
            if !in_band {
                continue;
            }
            let flavor = if drunk {
                // `:18521-18542` — the drunk half split, `Next(-2, 3)` per
                // converted cell.
                let left = x < width / 2 + rng.range(-2, 3);
                if crimson_left {
                    if left {
                        ConversionFlavor::Crimson
                    } else {
                        ConversionFlavor::Corruption
                    }
                } else if left {
                    ConversionFlavor::Corruption
                } else {
                    ConversionFlavor::Crimson
                }
            } else if conversion_type == 4 {
                ConversionFlavor::Crimson
            } else {
                ConversionFlavor::Corruption
            };
            // `:18527-18545` — `Convert(x, y, type)` on the pass stream (the
            // stream-threaded arm, `finish_remix.rs`'s seam).
            crate::spread::convert_cell_flavor_rng(world, x, y, flavor, true, &mut rng.0);
            // `:18547-18548` — `color(0)` / `wallColor(0)`.
            if let Some(t) = world.tile_mut(x, y) {
                t.set_paint(0);
            }
            world.set_wall_paint(x, y, 0);
        }
    }
    // `:18553-18571` — `Main.tileSolid[225] = true` ... `QuickWater(-2)` ...
    // the liquid-box drain ... `tileSolid[225] = false` / `[484] = false`.
    // The Hive 225 and RollingCactus 484 slots are the live
    // `World::tile_solid_225`/`tile_solid_484` mirrors (read by
    // `LiquidSystem::kind_solid`): force 225 solid for the QuickWater, then
    // leave both non-solid for every later pass, as the C# does.
    world.tile_solid_225 = true;
    {
        let mut sys = crate::liquid::LiquidSystem::new(world);
        sys.set_gen_settle_context(water_line, world.lava_line, true);
        sys.set_gen_shimmer_position(shimmer_position);
        sys.set_gen_dungeon_context(Some(super::settle_liquids::dungeon_context(world, gv)));
        // `Liquid.QuickWater(-2)` (`Liquid.cs:104-148`) on the pass stream.
        sys.quick_water(world, &mut rng.0, -1, -1);
    }
    if !world.seeds.contains(SeedFlags::SKYBLOCK) {
        super::settle_liquids::liquid_interactions_cleanup(world);
    }
    let num12 = (width as f64 * 0.31) as i32;
    let num13 = (width as f64 * 0.69) as i32;
    let num14 = height - 135;
    for x in num12..num13 + 15 {
        for y in (height - 200)..num14 {
            if let Some(t) = world.tile_mut(x, y) {
                t.liquid = 0;
            }
        }
    }
    // `:18569-18570` — after the drain the C# leaves Hive 225 and
    // RollingCactus 484 non-solid for the following passes.
    world.tile_solid_225 = false;
    world.tile_solid_484 = false;
}

// --- Surface Ore and Stone (W4-d104 pass 32) --------------------------------

/// `WorldGen.SolidTile(i, j)` (`WorldGen.cs:70872-70893`) — the patch
/// scans' floor predicate: `active && tileSolid && !tileSolidTop &&
/// !halfBrick && slope == 0 && !inActive`; an out-of-bounds read throws in
/// C#, is swallowed by the catch and returns false (`:70889-70892`).
fn solid_tile_patch(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    t.active()
        && crate::tiledata::TILE_SOLID.has(t.kind)
        && !crate::tiledata::TILE_SOLID_TOP.has(t.kind)
        && !t.half_brick()
        && t.slope() == 0
        && !t.inactive()
}

/// `Main.tileDungeon` (`Main.cs:7992-7997`) тАФ the patch scans' dungeon
/// veto.
fn tile_dungeon(kind: u16) -> bool {
    matches!(kind, 41 | 43 | 44 | 677 | 678 | 679)
}

/// `WorldGen.OreHelper` (`WorldGen.cs:10202-10214`): the ┬▒1 box's stone
/// 1 / snow 40 cells retype to dirt around every ore write.
fn ore_helper(world: &mut World, x: i32, y: i32) {
    for i in (x - 1)..=(x + 1) {
        for j in (y - 1)..=(y + 1) {
            if let Some(t) = world.tile_mut(i, j) {
                if t.kind == 1 || t.kind == 40 {
                    t.kind = 0;
                }
            }
        }
    }
}

/// `WorldGen.OrePatch` (`WorldGen.cs:10588-10725`): the surface ore vein
/// тАФ the copper/iron tier roll, the drop scan, the grass-triplet + wall
/// vetoes, the ┬▒10├Ч+7..+30 body scan, the `Next(2)` sink, the seed write,
/// the `Next(8, 13)`-bounded vein walk (the per-step x/y drift + the
/// 1-in-3 extra sink + the 1-in-4 side pocket), then the drifting-blob
/// carve/ore pass (`num7` rounds of the ┬▒4┬╖num6 box, the per-cell
/// `num8`/`num9` radii with the 1-in-8 double).
fn ore_patch(
    world: &mut World,
    x: i32,
    y: i32,
    world_surface: f64,
    copper: u16,
    iron: u16,
    rng: &mut Rng,
) -> bool {
    // `:10601-10605`: the tier roll.
    let kind = if rng.range(0, 3) == 0 { iron } else { copper };
    let mut num = x;
    let mut num2 = y;
    // `:10606-10615`: the drop scan.
    while !solid_tile_patch(world, num, num2) {
        num2 += 1;
        if num2 as f64 > world_surface {
            return false;
        }
    }
    // `:10616-10623`: the grass triplet + the wall veto.
    let grass_at = |world: &World, px: i32| {
        world
            .tile(px, num2)
            .is_some_and(|t| crate::tiledata::SET_GRASS.has(t.kind))
    };
    if !grass_at(world, num) || !grass_at(world, num - 1) || !grass_at(world, num + 1) {
        return false;
    }
    if world.tile(num, num2).map(|t| t.wall).unwrap_or(0) > 0 {
        return false;
    }
    // `:10624-10633`: the body scan.
    for i in (num - 10)..=(num + 10) {
        for j in (num2 + 7)..=(num2 + 30) {
            let bad = world.tile(i, j).is_none_or(|t| {
                !t.active()
                    || tile_dungeon(t.kind)
                    || crate::tiledata::SET_CLOUDS.has(t.kind)
                    || crate::tiledata::SET_CONVERSION_SAND.has(t.kind)
                    || t.wall == 0
            });
            if bad {
                return false;
            }
        }
    }
    // `:10634-10637`: the sink + the seed write.
    num2 += rng.range(0, 2);
    if let Some(t) = world.tile_mut(num, num2) {
        t.kind = kind;
        t.flags |= FLAG_ACTIVE;
    }
    ore_helper(world, num, num2);
    // `:10642-10670`: the vein walk тАФ the bound re-rolls EVERY check.
    let num3 = num2;
    while num2 < num3 + rng.range(8, 13) {
        num += rng.range(-1, 2);
        num2 += rng.range(1, 3);
        if rng.range(0, 3) == 0 {
            num2 += 1;
        }
        if let Some(t) = world.tile_mut(num, num2) {
            t.kind = kind;
            t.flags |= FLAG_ACTIVE;
        }
        ore_helper(world, num, num2);
        if rng.range(0, 4) == 0 {
            let num4 = num + rng.range(-2, 3);
            let num5 = num2 + rng.range(0, 2);
            if let Some(t) = world.tile_mut(num4, num5) {
                t.kind = kind;
                t.flags |= FLAG_ACTIVE;
            }
            ore_helper(world, num4, num5);
        }
    }
    // `:10671-10723`: the drifting blob.
    let (mut cx, mut cy) = (num as f64, num2 as f64);
    let mut vel_x = rng.next_f64() * 0.6 - 0.3;
    let mut vel_y = rng.next_f64() * 0.5 + 0.5;
    let mut num6 = rng.range(5, 9) as f64;
    let mut num7 = rng.range(9, 14);
    if rng.range(0, 3) == 0 {
        num6 += rng.range(0, 2) as f64;
    }
    if rng.range(0, 3) == 0 {
        num7 += rng.range(0, 2);
    }
    while num7 > 0 {
        num7 -= 1;
        let reach = (num6 as i32) * 4;
        for k in (num - reach)..=(num + reach) {
            for l in (num2 - reach)..=(num2 + reach) {
                let num8 = num6 * (0.5 + rng.next_f64() * 0.5) * 0.1;
                let mut num9 = num6 * (0.7 + rng.next_f64() * 0.6) * 0.3;
                if rng.range(0, 8) == 0 {
                    num9 *= 2.0;
                }
                let (dx, dy) = (cx - k as f64, cy - l as f64);
                let dist = (dx * dx + dy * dy).sqrt();
                if dist < num8 {
                    if let Some(t) = world.tile_mut(k, l) {
                        t.flags &= !FLAG_ACTIVE;
                    }
                } else if dist < num9 {
                    if let Some(t) = world.tile_mut(k, l) {
                        t.kind = kind;
                        if rng.range(0, 4) == 0 {
                            t.flags |= FLAG_ACTIVE;
                        }
                    }
                    ore_helper(world, k, l);
                }
            }
        }
        cx += vel_x;
        cy += vel_y;
        vel_x += rng.next_f64() * 0.2 - 0.1;
        vel_y += rng.next_f64() * 0.2 - 0.1;
        // `WorldGen.cs:10311-10312` / `:10721-10722`: `Utils.Clamp(...)` is
        // called as a STATEMENT — the result is discarded, so vanilla does NOT
        // clamp the drift (A7-10). No statement here (a literal no-op would be
        // easy to "fix" back).
    }
    true
}

/// `WorldGen.StonePatch` (`WorldGen.cs:10216-10314`): the surface stone
/// blob тАФ the same drop/grass/wall/body gates (the body scan adds the
/// 199/23 evil veto), then the drifting-blob retype (the solid cells тЖТ
/// stone 1) with the pile decor on the stone-floor air cells (the 186
/// large pile `Next(7, 13)` style + the two 185 small piles).
fn stone_patch(world: &mut World, x: i32, y: i32, world_surface: f64, rng: &mut Rng) -> bool {
    let mut num = y;
    while !solid_tile_patch(world, x, num) {
        num += 1;
        if num as f64 > world_surface {
            return false;
        }
    }
    let grass_at = |world: &World, px: i32| {
        world
            .tile(px, num)
            .is_some_and(|t| crate::tiledata::SET_GRASS.has(t.kind))
    };
    if !grass_at(world, x) || !grass_at(world, x - 1) || !grass_at(world, x + 1) {
        return false;
    }
    if world.tile(x, num).map(|t| t.wall).unwrap_or(0) > 0 {
        return false;
    }
    for i in (x - 10)..=(x + 10) {
        for j in (num + 7)..=(num + 30) {
            let bad = world.tile(i, j).is_none_or(|t| {
                !t.active()
                    || tile_dungeon(t.kind)
                    || crate::tiledata::SET_CLOUDS.has(t.kind)
                    || crate::tiledata::SET_CONVERSION_SAND.has(t.kind)
                    || t.wall == 0
                    || t.kind == 199
                    || t.kind == 23
            });
            if bad {
                return false;
            }
        }
    }
    let (mut cx, mut cy) = (x as f64, num as f64);
    let mut vel_x = rng.next_f64() * 0.6 - 0.3;
    let mut vel_y = rng.next_f64() * 0.5 + 0.5;
    let mut num2 = rng.range(13, 18) as f64;
    let mut num3 = rng.range(13, 19);
    if rng.range(0, 3) == 0 {
        num2 += rng.range(0, 3) as f64;
    }
    if rng.range(0, 3) == 0 {
        num3 += rng.range(0, 3);
    }
    while num3 > 0 {
        num3 -= 1;
        let reach = (num2 as i32) * 4;
        for k in (x - reach)..=(x + reach) {
            for l in (num - reach)..=(num + reach) {
                let mut num4 = num2 * (0.7 + rng.next_f64() * 0.6) * 0.3;
                if rng.range(0, 8) == 0 {
                    num4 *= 2.0;
                }
                let (dx, dy) = (cx - k as f64, cy - l as f64);
                let dist = (dx * dx + dy * dy).sqrt();
                // The pile decor (`:10283-10294`): the air cell over a
                // stone floor with solid flanks.
                let pile_seat = dist < num4 * 2.0
                    && !world.tile(k, l).is_some_and(|t| t.active())
                    && world.tile(k, l + 1).is_some_and(|t| t.active() && t.kind == 1)
                    && rng.range(0, 7) == 0
                    && solid_tile_patch(world, k - 1, l + 1)
                    && solid_tile_patch(world, k + 1, l + 1);
                if pile_seat {
                    if rng.range(0, 3) != 0 {
                        // `PlaceTile(k, l, 186, style: Next(7, 13))` тАФ
                        // the `Place3x2` route (`:60590-60599`).
                        super::evil::place_3x2(world, k, l, 186, rng.range(7, 13));
                    }
                    if rng.range(0, 3) != 0 {
                        super::spider_gem_moss::place_small_pile(
                            world, k, l, rng.range(0, 6), 1,
                        );
                    }
                    super::spider_gem_moss::place_small_pile(
                        world, k, l, rng.range(0, 6), 0,
                    );
                }
                if dist < num4 {
                    if let Some(t) = world.tile_mut(k, l) {
                        if crate::tiledata::TILE_SOLID.has(t.kind) {
                            t.kind = 1;
                        }
                    }
                }
            }
        }
        cx += vel_x;
        cy += vel_y;
        vel_x += rng.next_f64() * 0.2 - 0.1;
        vel_y += rng.next_f64() * 0.2 - 0.1;
        // `WorldGen.cs:10311-10312` / `:10721-10722`: `Utils.Clamp(...)` is
        // called as a STATEMENT — the result is discarded, so vanilla does NOT
        // clamp the drift (A7-10). No statement here (a literal no-op would be
        // easy to "fix" back).
    }
    true
}

/// The `Surface Ore and Stone` pass (`WorldGen.cs:18576-18640`, W4-d104
/// pass 32): the ore-patch scatter (`Next(width*5/4200, width*10/4200)`
/// attempts, each a `width/420`-budget retry over the beach-excluded,
/// centre-excluded [0.48, 0.52] column band, the `worldSurfaceLow..
/// worldSurface` row, the ┬▒200 spacing from the recorded ore patches)
/// then the stone-patch scatter (`Next(1, width*7/4200)` attempts, the
/// [0.47, 0.53] centre band, the ┬▒100 spacing). The `GenVars.orePatchX/
/// numOrePatch` ledger (`GenVars.cs:240-244`, `maxOrePatch = 50` `:461`)
/// rides the caller's slice тАФ the record only fires below `maxOrePatch -
/// 1` (`:18604`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn pass_surface_ore_and_stone(
    world: &mut World,
    surface_low: f64,
    gen_world_surface: f64,
    world_surface: f64,
    copper: u16,
    iron: u16,
    ore_patch_x: &mut Vec<i32>,
    rng: &mut Rng,
) {
    // The sub-vanilla width guard. The C# pass does not terminate on narrow
    // worlds: below 600 the stone count `Next(1, width*7/4200)` throws,
    // below 760 the beach band `Next(380, width - 380)` throws (760 leaves
    // it a single value), and the two centre-exclusion re-rolls
    // (`:18589`/`:18621`) can only draw a column inside the excluded band
    // until `380 < 0.47*width` (first true at 809), so vanilla spins forever
    // for every width up to 808. The port skips the whole pass before any
    // draw (the evil pass's width-gate precedent).
    if world.width < 809 {
        return;
    }
    // --- the ore patches (`:18581-18612`) ----------------------------------
    let num = rng.range(world.width * 5 / 4200, world.width * 10 / 4200);
    for _ in 0..num {
        let mut num2 = world.width / 420;
        while num2 > 0 {
            num2 -= 1;
            let mut num3 = rng.range(380, world.width - 380);
            while (num3 as f64) >= world.width as f64 * 0.48
                && (num3 as f64) <= world.width as f64 * 0.52
            {
                num3 = rng.range(380, world.width - 380);
            }
            // `:18593` — `GenVars.worldSurface` (the running terrain height,
            // NOT `Main.worldSurface` which is `world_surface`).
            let y = rng.range(surface_low as i32, gen_world_surface as i32);
            let flag = ore_patch_x.iter().any(|px| (num3 - px).abs() < 200);
            if !flag && ore_patch(world, num3, y, world_surface, copper, iron, rng) {
                if ore_patch_x.len() < 50 - 1 {
                    ore_patch_x.push(num3);
                }
                break;
            }
        }
    }
    // --- the stone patches (`:18613-18638`) --------------------------------
    let num = rng.range(1, world.width * 7 / 4200);
    for _ in 0..num {
        let mut num4 = world.width / 420;
        while num4 > 0 {
            num4 -= 1;
            let mut num5 = rng.range(380, world.width - 380);
            while (num5 as f64) >= world.width as f64 * 0.47
                && (num5 as f64) <= world.width as f64 * 0.53
            {
                num5 = rng.range(380, world.width - 380);
            }
            // `:18625` — `GenVars.worldSurface` as above.
            let y2 = rng.range(surface_low as i32, gen_world_surface as i32);
            let flag2 = ore_patch_x.iter().any(|px| (num5 - px).abs() < 100);
            if !flag2 && stone_patch(world, num5, y2, world_surface, rng) {
                break;
            }
        }
    }
}

// --- Place Fallen Log (W4-d104 pass 33) --------------------------------------

/// The `Place Fallen Log` arm of `FallenLogsAndWaterFeatures`
/// (`WorldGen.cs:18642-18784`, W4-d104 pass 33): `width/2100 +
/// Next(-1, 2)` logs (the remix `Next(0, 2)` arm rides
/// [`pass_place_fallen_log_with_remix`], F489 c3403),
/// each a 30000-attempt retry тАФ the ┬▒400 beach margin column, the
/// `Next(10, worldSurface)` row, the budget-end relaxations (`flag` at
/// `num3 < 5000` skips the scans, the centre re-roll only above 2500,
/// the liquid gate relaxes below 1000), the drop scan, the
/// `worldSurface - 10` veto, the ┬▒50 cloud/sand/dungeon/evil scan, the
/// ┬▒10 overhead clear scan, the grass triplet, then `PlaceTile(num5,
/// j - 1, 488)` (the `Place3x2` route `:60485-60488`) and the 1-in-2
/// `GenVars.logX/logY` record (`:18772-18776`, the Guide pass's anchor).
/// The `extraLiquid` bubble-block arm (`:18646-18650`, `:1639-1800`) runs
/// before the `noSurface` gate inside `pipeline.rs::step_place_fallen_log`
/// (`do_extra_liquid_add_bubble_blocks`, shared `pass_rng` stream); the
/// `noSurface` gate reads the port's flag.
pub(crate) fn pass_place_fallen_log(
    world: &mut World,
    world_surface: f64,
    not_the_bees: bool,
    log_anchor: &mut Option<(i32, i32)>,
    rng: &mut Rng,
) {
    pass_place_fallen_log_with_remix(
        world,
        world_surface,
        not_the_bees,
        log_anchor,
        rng,
        None,
    );
}

/// [`pass_place_fallen_log`] with the remix arm's `GenVars.remixSurfaceLayer*`
/// band (`WorldGen.cs:18655, 18672-18703`, F489 c3403): `Some((low, high))`
/// runs the remix count roll `Next(0, 2)`, the second `j` draw
/// `Next(low, high)`, the drop-scan bound `j <= high` and the `!remix` gate on
/// the `worldSurface - 10` veto; `None` is the classic arm.
///
/// Wired from `pipeline.rs::step_place_fallen_log` (audit 4 c31781-c31785):
/// `Some((gv.layers().rock_low as i32, world.height - 350))` when
/// `opts.flags.contains(SeedFlags::REMIX)` — `GenVars.remixSurfaceLayerLow =
/// (int)GenVars.rockLayerLow` and `remixSurfaceLayerHigh = maxTilesY - 350`
/// (`TerrainPass.cs:240-243`).
pub(crate) fn pass_place_fallen_log_with_remix(
    world: &mut World,
    world_surface: f64,
    not_the_bees: bool,
    log_anchor: &mut Option<(i32, i32)>,
    rng: &mut Rng,
    remix_layer: Option<(i32, i32)>,
) {
    if world.micro_seeds.contains(crate::seeds::MicroSeedFlags::NO_SURFACE) {
        return;
    }
    let frozen = world.micro_seeds.contains(crate::seeds::MicroSeedFlags::WORLD_IS_FROZEN);
    let desert = world.micro_seeds.contains(crate::seeds::MicroSeedFlags::SURFACE_IS_DESERT);
    let skyblock = world.seeds.contains(crate::seeds::SeedFlags::SKYBLOCK);
    let remix = remix_layer.is_some();
    // `:18655` — classic `Next(-1, 2)`, remix `Next(0, 2)`.
    // `num` may go negative on narrow worlds тАФ the C# for-loop simply
    // runs zero times; Rust's `0..num` is empty the same way.
    let num = world.width / 2100
        + if remix {
            rng.range(0, 2)
        } else {
            rng.range(-1, 2)
        };
    // The sub-vanilla width guard: the column draw `Next(400, width - 400)`
    // throws on a <=800-wide world. C# rolls the count first and would throw
    // inside the loop; the port keeps the count draw and skips the loop.
    if world.width <= 800 {
        return;
    }
    for _ in 0..num {
        let num2 = 380 + 20;
        let mut num3 = if skyblock { 3000 } else { 30000 };
        let num4 = if skyblock { 500 } else { 5000 };
        while num3 > 0 {
            num3 -= 1;
            let mut num5 = rng.range(num2, world.width - num2);
            let mut j = rng.range(10, world_surface as i32);
            if let Some((low, high)) = remix_layer {
                // `:18672-18675` — the remix row override: a SECOND draw on
                // top of the classic `Next(10, worldSurface)` above.
                j = rng.range(low, high);
            }
            let flag = num3 < num4;
            if num3 > num4 / 2 {
                while (num5 as f64) > world.width as f64 * 0.4
                    && (num5 as f64) < world.width as f64 * 0.6
                {
                    num5 = rng.range(num2, world.width - num2);
                }
            }
            if world.tile(num5, j).is_some_and(|t| !t.active() && t.wall == 0) {
                let mut flag2 = true;
                // The drop scan (`:18691-18702`): classic stops at
                // `worldSurface`, remix at `remixSurfaceLayerHigh`.
                if let Some((_, high)) = remix_layer {
                    while world.tile(num5, j).is_some_and(|t| !t.active() && t.wall == 0)
                        && j <= high
                    {
                        j += 1;
                    }
                } else {
                    while world.tile(num5, j).is_some_and(|t| !t.active() && t.wall == 0)
                        && (j as f64) <= world_surface
                    {
                        j += 1;
                    }
                }
                // `:18703` — the veto is classic-only (`&& !remixWorldGen`),
                // so in remix mode the `else if (!flag)` scan below still
                // runs even when `j > worldSurface - 10`.
                if (j as f64) > world_surface - 10.0 && !remix {
                    flag2 = false;
                } else if !flag {
                    // The ┬▒50 biome scan (`:18704-18744`).
                    let num6 = 50;
                    for k in (num5 - num6)..(num5 + num6) {
                        if k > 10 && k < world.width - 10 {
                            for l in (j - num6)..(j + num6) {
                                if l > 10 && l < world.height - 10 {
                                    let kind = world.tile(k, l).map(|t| t.kind).unwrap_or(0);
                                    if kind == 189
                                        || kind == 53
                                        || tile_dungeon(kind)
                                        || crate::tiledata::SET_CRIMSON.has(kind)
                                        || crate::tiledata::SET_CORRUPT.has(kind)
                                    {
                                        flag2 = false;
                                    }
                                }
                            }
                        }
                    }
                    if flag2 {
                        // The ┬▒10 overhead clear scan (`:18745-18762`).
                        let num7 = 10;
                        let num8 = 10;
                        for m in (num5 - num7)..(num5 + num7) {
                            for n in (j - num8)..(j - 1) {
                                if let Some(t) = world.tile(m, n) {
                                    // Live `Main.tileSolid`: earlier passes cleared
                                    // 162/232/481-483/659/484/225/56.
                                    if t.active() && world.tile_solid_live(t.kind) {
                                        flag2 = false;
                                    }
                                    if t.wall != 0 {
                                        flag2 = false;
                                    }
                                }
                            }
                        }
                    }
                }
                // The grass triplet (`:18763-18766`) тАФ the classic arm is
                // grass 2; the notTheBees 60 / frozen 147 / desert 53
                // alternatives ride their seed flags.
                let ground_ok = |world: &World, px: i32| {
                    world.tile(px, j).is_some_and(|t| {
                        t.kind == 2
                            || (not_the_bees && t.kind == 60)
                            || (frozen && t.kind == 147)
                            || (desert && t.kind == 53)
                    })
                };
                let liquid_ok = world.tile(num5, j - 1).map(|t| t.liquid).unwrap_or(0) == 0
                    || num3 < num4 / 5;
                if flag2
                    && liquid_ok
                    && ground_ok(world, num5)
                    && ground_ok(world, num5 - 1)
                    && ground_ok(world, num5 + 1)
                {
                    j -= 1;
                    // `PlaceTile(num5, j, 488)` (`:18769`) - the wrapper's gen
                    // 488 veto (`:59942-59945`) + inactive-anchor `Clear`
                    // (`:60070-60073`) + the `Place3x2` dispatch (`:60485`).
                    place_tile_fallen_log(world, num5, j);
                    if world.tile(num5, j).is_some_and(|t| t.active() && t.kind == 488) {
                        if rng.range(0, 2) == 0 {
                            *log_anchor = Some((num5, j));
                        }
                        num3 = -1;
                    }
                }
            }
        }
    }
}

/// The g38 C1 / d104 pass-33 seam name (`anchors.txt`): the composed
/// `pass_place_fallen_log` above carries the verbatim pass body — the
/// width/2100 count roll, the 30000/5000 retry ladder, the +/-400 band,
/// the biome/headroom vetoes, the grass triplet, PlaceTile 488 via
/// Place3x2 and the 1-in-2 logX/logY record. This delegate keeps the
/// historic name live without a second copy of the mechanics or RNG draws.
pub(crate) fn place_fallen_log(
    world: &mut World,
    world_surface: f64,
    not_the_bees: bool,
    log_anchor: &mut Option<(i32, i32)>,
    rng: &mut Rng,
) {
    pass_place_fallen_log(world, world_surface, not_the_bees, log_anchor, rng);
}

// --- Spawn Point (W4-d104 pass 36) -------------------------------------------

// W4-d104 pass 36 Spawn Point: the single implementation is
// `pipeline.rs::pass_spawn_point` (`WorldGen.cs:19622-19749` — the skyblock
// drop, the noSurface area search and the SpawnOnBeach head included). The
// earlier surface.rs duplicate (`pass_spawn_point` / `solid_tile3`) was dead
// code missing those arms and is retired (audit 4 c31786-c31788).


/// `SunflowersPart2` (`WorldGen.cs:20060-20101`): `maxTilesX * 0.002` band
/// attempts тАФ each rolls a centre column `Next(maxTilesX)`, the band
/// `[centre - Next(10) - 7, centre + Next(10) + 7)` clamped to the world,
/// and scans every column from row 1 down to `worldSurface - 1`: the first
/// active cell stops the scan; a grass (2) top with air above gets
/// `PlaceTile(j, k - 1, 27)` тАФ the sunflower arm.
pub(crate) fn pass_sunflowers(world: &mut World, world_surface: f64, rng: &mut Rng) {
    // `:20065-20066` тАФ `double num = maxTilesX * 0.002; for (int i = 0;
    // (double)i < num; i++)`: the loop runs CEIL(num) times (i < num with a
    // fractional bound admits one more integer than truncation).
    let attempts = (world.width as f64 * 0.002).ceil() as i32;
    let last_row = world_surface as i32 - 1;
    for _ in 0..attempts {
        // `:20072-20074` тАФ the three draws, in order.
        let centre = rng.range(0, world.width);
        let mut left = centre - rng.range(0, 10) - 7;
        let mut right = centre + rng.range(0, 10) + 7;
        // `:20075-20082` тАФ the clamps.
        if left < 0 {
            left = 0;
        }
        if right > world.width - 1 {
            right = world.width - 1;
        }
        // `:20085-20098` тАФ the column scans (`k` from 1 to worldSurface - 1).
        for j in left..right {
            for k in 1..last_row {
                let Some(t) = world.tile(j, k).copied() else {
                    break;
                };
                // `:20089-20092` тАФ the grass-top arm (the type test reads
                // the cell even when inactive, the active gate rides it).
                if t.kind == 2 && t.active() && !world.tile(j, k - 1).is_some_and(|a| a.active()) {
                    place_sunflower(world, j, k - 1, world_surface, rng);
                }
                if t.active() {
                    break;
                }
            }
        }
    }
}

/// The `PlaceTile` wrapper's free-seat wipe: `tile.Clear(TileDataType.Tile |
/// TilePaint | Slope)` (`WorldGen.cs:60070-60073`, `Tile.cs:744-777`). Runs
/// only on an INACTIVE anchor: kind/active/frames reset, block paint + the
/// coatings (fullbright, echo/invisible) and slope/half-brick cleared; the
/// wall, the liquid and the wiring survive. `place_dye`/`place_sunflower`/
/// `place_2x2`/`place_flower` write the anchor arm directly instead of calling
/// the wrapper, so they carry this clear themselves.
fn clear_place_seat(world: &mut World, x: i32, y: i32) {
    if !world.in_bounds(x, y) || world.tile(x, y).is_some_and(|t| t.active()) {
        return;
    }
    if let Some(t) = world.tile_mut(x, y) {
        t.kind = 0;
        t.flags &= !FLAG_ACTIVE;
        t.frame_x = 0;
        t.frame_y = 0;
        t.set_paint(0);
        t.flags &= !crate::tile::FLAG_FULLBRIGHT;
        t.set_slope(0);
        t.flags &= !FLAG_HALF_BRICK;
    }
    world.set_invisible_block(x, y, false);
}

/// `WorldGen.PlaceSunflower` (`WorldGen.cs:54176-54226`): the 2├Ч4 sunflower
/// (tile 27) тАФ the surface gate, the eight-cell clear box (no active tile,
/// no wall), the two grass/hallowed-grass floor cells (flat, not half
/// brick), then the frame writes: the top two rows share one `Next(3)`
/// style, the bottom two roll per cell. The `PlaceTile` wrapper runs the
/// liquid gate (`:60051-60068`: tile 27 refuses any liquid), the
/// inactive-anchor `Clear` (`:60070-60073`) and the dispatch; its switch
/// case calls `SquareTileFrame(i, j)` unconditionally after `PlaceSunflower`
/// returns (`:60749-60751`) and the wrapper tail repeats it on an active
/// anchor (`:60852-60858`). Only the liquid-gate early return is draw-,
/// clear- and reframe-free.
fn place_sunflower(world: &mut World, x: i32, y: i32, world_surface: f64, rng: &mut Rng) {
    // The wrapper's post-dispatch reframe: the switch case's unconditional
    // `SquareTileFrame(i, j)` (`:60749-60751`) plus the tail's
    // `if (tile.active()) SquareTileFrame(i, j)` (`:60852-60858`).
    let reframe = |world: &mut World| {
        crate::edit::square_tile_frame_gen_legacy(world, x, y);
        if world.tile(x, y).is_some_and(|t| t.active()) {
            crate::edit::square_tile_frame_gen_legacy(world, x, y);
        }
    };
    // `:60051-60068` - the PlaceTile liquid gate (one anchor cell; tile 27 is in the
    // refusal list). `tile = Main.tile[i, j]` is the ONE anchor cell passed
    // to `PlaceTile(j, k - 1, 27)` (`:20091`), not both columns (A1-4). No
    // draw, clear or reframe on refusal (`:60065-60068` returns before the Clear).
    if world.tile(x, y).is_some_and(|t| t.liquid > 0) {
        return;
    }
    // `:60070-60073` - the wrapper's inactive-anchor `Clear` (27 passed the
    // liquid gate above), before `PlaceSunflower`'s own gates.
    clear_place_seat(world, x, y);
    // `:54178-54181` - below the surface line the arm refuses (the remix
    // bypass is `Main.remixWorld`, the runtime mirror of the gen flag); the
    // wrapper's post-dispatch `SquareTileFrame` (`:60751`) still runs.
    if y as f64 > world_surface - 1.0 && !world.seeds.contains(crate::seeds::SeedFlags::REMIX) {
        reframe(world);
        return;
    }
    // `:54182-54204` - the clear box + the floor. A failed box/floor returns
    // at `:54205-54208`; the wrapper's `SquareTileFrame` (`:60751`) runs after
    // that return as well.
    let mut ok = true;
    for i in x..x + 2 {
        for j in y - 3..y + 1 {
            match world.tile(i, j) {
                Some(t) if t.active() || t.wall > 0 => ok = false,
                None => ok = false,
                _ => {}
            }
        }
        let Some(floor) = world.tile(i, y + 1) else {
            ok = false;
            continue;
        };
        if !crate::tileobject::nactive(floor)
            || floor.half_brick()
            || floor.slope() != 0
            || (floor.kind != 2 && floor.kind != 109)
        {
            ok = false;
        }
    }
    if !ok {
        reframe(world);
        return;
    }
    // `:54209-54225` тАФ the writes. One shared style for the top two rows,
    // a fresh `Next(3)` per cell for the bottom two; the C# draws in
    // column-major order (k outer, l inner).
    let top_style = rng.range(0, 3);
    for k in 0..2 {
        for l in -3..1 {
            let mut fx = k * 18 + rng.range(0, 3) * 36;
            if l <= -2 {
                fx = k * 18 + top_style * 36;
            }
            let fy = (l + 3) * 18;
            let Some(t) = world.tile_mut(x + k, y + l) else {
                continue;
            };
            t.flags |= FLAG_ACTIVE;
            t.frame_x = fx as i16;
            t.frame_y = fy as i16;
            t.kind = 27;
        }
    }
    // The port's worldgen reframe seam (`reframe`: the case's
    // `SquareTileFrame(i, j)` plus the active-anchor tail call); tile 27 is
    // frame-important (boot statics), so the stored frames survive.
    reframe(world);
}

/// `AlchemyHerbs` (`WorldGen.cs:20126-20142`): `maxTilesX * 1.7` attempts
/// (the remix world ├Ч5), each a `PlantAlch` call. The loop bound is the
/// double test `(double)i < num` тАФ ceil semantics, like Sunflowers.
pub(crate) fn pass_herbs(
    world: &mut World,
    world_surface: f64,
    rock_layer: f64,
    remix: bool,
    rng: &mut Rng,
) {
    let mut attempts = world.width as f64 * 1.7;
    if remix {
        attempts *= 5.0;
    }
    let attempts = attempts.ceil() as i32;
    for _ in 0..attempts {
        plant_alch(world, world_surface, rock_layer, remix, rng);
    }
}

/// `WorldGen.PlantAlch` (`WorldGen.cs:46342-46391`): the column roll, the
/// depth-band pick (the 1/40 deep band, the 9/10 surface-to-bottom band,
/// the 1/10 anywhere band тАФ the remix world rolls anywhere directly), the
/// scan down to the first active cell, the floor/air/liquid gate, the
/// scaled herb-density box (15 ┬╖ width/4200, at most 5 herbs inside), then
/// `PlaceSuitableHerbHere`.
fn plant_alch(world: &mut World, world_surface: f64, rock_layer: f64, remix: bool, rng: &mut Rng) {
    // The sub-vanilla guard: the C# throws on an empty depth band; the port
    // skips the attempt before any draw (the S1-K-2 wave B convention). On
    // a classic world the 9/10 surface band and the 1/10 anywhere band must
    // both be non-empty; the 1/40 deep band's collapse skips after its roll.
    if world.width <= 40 || world.height <= 40 {
        return;
    }
    if !remix && world.height - 20 <= world_surface as i32 {
        return;
    }
    // `:46344` тАФ the column.
    let x = rng.range(20, world.width - 20);
    // `:46346-46357` тАФ the depth pick. The band collapses are guarded the same
    // way (the C# throws; the port skips the attempt, the column draw
    // already consumed).
    let mut y = if remix {
        rng.range(20, world.height - 20)
    } else if rng.range(0, 40) == 0 {
        let lo = ((rock_layer + world.height as f64) / 2.0) as i32;
        let hi = world.height - 20;
        if hi <= lo {
            return;
        }
        rng.range(lo, hi)
    } else if rng.range(0, 10) != 0 {
        rng.range(world_surface as i32, world.height - 20)
    } else {
        rng.range(20, world.height - 20)
    };
    // `:46358-46360` тАФ the scan down to the first active cell.
    while y < world.height - 20 && !world.tile(x, y).is_some_and(|t| t.active()) {
        y += 1;
    }
    // `:46361-46364` тАФ the floor must be nactive, the cell above free and
    // dry. An out-of-world floor reads inactive (the C# null tile).
    let floor_ok = world
        .tile(x, y)
        .is_some_and(|t| crate::tileobject::nactive(t));
    let above = world.tile(x, y - 1);
    if !floor_ok
        || above.is_some_and(|t| t.active())
        || above.is_some_and(|t| t.liquid != 0)
    {
        return;
    }
    // `:46365-46372` тАФ the density box: 15 scaled by width/4200 (truncated),
    // the four clamped bounds.
    let radius = (15.0 * (world.width as f64 / 4200.0)) as i32;
    let x0 = (x - radius).clamp(4, world.width - 4);
    let x1 = (x + radius).clamp(4, world.width - 4);
    let y0 = (y - radius).clamp(4, world.height - 4);
    let y1 = (y + radius).clamp(4, world.height - 4);
    // `:46373-46382` тАФ the herb count (`Main.tileAlch`, the type test reads
    // inactive cells too тАФ the C# tests `.type` with no active gate).
    let mut herbs = 0;
    for i in x0..=x1 {
        for j in y0..=y1 {
            if world
                .tile(i, j)
                .is_some_and(|t| crate::tileobject::tile_alch(t.kind))
            {
                herbs += 1;
            }
        }
    }
    // `:46383-46390` тАФ at most 5 herbs in the box; the netMode send is the
    // server-only arm (no port).
    if herbs < 5 {
        place_suitable_herb_here(world, x, y);
    }
}

/// `WorldGen.PlaceSuitableHerbHere` (`WorldGen.cs:46393-46423`): the soil
/// family picks the herb style тАФ grass/hallowed 0, jungle 1, dirt/mud 2,
/// the evil family 3, sand/pearlsand (inland of the beaches) 4, ash 5, the
/// snow/ice family 6. The C# runs every `if` (no else), but the soil sets
/// are disjoint, so at most one fires.
pub fn place_suitable_herb_here(world: &mut World, x: i32, y: i32) {
    let Some(kind) = world.tile(x, y).map(|t| t.kind) else {
        return;
    };
    // `WorldGen.beachDistance` = 380 (`WorldGen.cs:4058`).
    const BEACH_DISTANCE: i32 = 380;
    if kind == 2 || kind == 109 {
        crate::edit::place_alch(world, x, y - 1, 0);
    }
    if kind == 60 {
        crate::edit::place_alch(world, x, y - 1, 1);
    }
    if kind == 0 || kind == 59 {
        crate::edit::place_alch(world, x, y - 1, 2);
    }
    if matches!(kind, 23 | 661 | 25 | 203 | 199 | 662) {
        crate::edit::place_alch(world, x, y - 1, 3);
    }
    if (kind == 53 || kind == 116) && x >= BEACH_DISTANCE && x <= world.width - BEACH_DISTANCE {
        crate::edit::place_alch(world, x, y - 1, 4);
    }
    if kind == 57 || kind == 633 {
        crate::edit::place_alch(world, x, y - 1, 5);
    }
    if matches!(kind, 147 | 163 | 164 | 161 | 200) {
        crate::edit::place_alch(world, x, y - 1, 6);
    }
}

/// `DyePlants` (`WorldGen.cs:20143-20156`): one `plantDye` attempt per
/// column (`Next(100, maxTilesX - 100)`, `Next(100, UnderworldLayer)`),
/// then `MatureTheHerbPlants`, `GrowGlowTulips`, `PlaceChilletEggs` тАФ the
/// four tails in the C#'s call order, all on the pass's stream.
pub(crate) fn pass_dye_plants(
    world: &mut World,
    world_surface: f64,
    rock_layer: f64,
    remix: bool,
    rng: &mut Rng,
) {
    // Sub-vanilla size guard, folded in from g38 C8: both the x band and
    // the underworld band must be non-empty or the C# `Next` throws; skip
    // the WHOLE pass (including the three tails, which would otherwise
    // still draw on a 120-tile witness world). On a vanilla-width world
    // this arm is unreachable, so draw order and stream are unchanged.
    if world.width <= 200 || world.height <= 300 {
        return;
    }
    // `Main.UnderworldLayer` = `maxTilesY - 200` (`Main.cs:2790`).
    let underworld_layer = world.height - 200;
    for _ in 0..world.width {
        let x = rng.range(100, world.width - 100);
        let y = rng.range(100, underworld_layer);
        plant_dye(world, x, y, world_surface, underworld_layer, remix, rng);
    }
    mature_the_herb_plants(world, rock_layer, rng);
    grow_glow_tulips(world, world_surface, remix, rng);
    place_chillet_eggs(world, rock_layer, remix, rng);
}

/// The dye-plant neighbour gate (`plantDye`'s three scans,
/// `WorldGen.cs:72072` / `:72156` / `:72209`): any active
/// tile 227 in the box bails. The classic arm (`exoticPlant` false) only
/// counts the pre-strange styles (`frameX < 272`); the box is half-open
/// `[x - radius, x + radius)` for the first two scans, the third uses the
/// unclamped bounds.
fn dye_nearby(world: &World, x: i32, y: i32, radius: i32, clamp: bool) -> bool {
    let (x0, x1, y0, y1) = if clamp {
        (
            (x - radius).clamp(1, world.width - 2),
            (x + radius).clamp(1, world.width - 2),
            (y - radius).clamp(1, world.height - 2),
            (y + radius).clamp(1, world.height - 2),
        )
    } else {
        (x - radius, x + radius, y - radius, y + radius)
    };
    for i in x0..x1 {
        for j in y0..y1 {
            if world.tile(i, j).is_some_and(|t| {
                t.active() && t.kind == 227 && (!clamp || t.frame_x < 272)
            }) {
                return true;
            }
        }
    }
    false
}

/// The above-cell plant gate (`:72066` / `:72150`): free, or one of the
/// cut plants (3/51/61/73/74/184).
fn dye_above_ok(world: &World, x: i32, y: i32) -> bool {
    match world.tile(x, y) {
        None => false,
        Some(t) => !t.active() || matches!(t.kind, 3 | 51 | 61 | 73 | 74 | 184),
    }
}

/// `WorldGen.plantDye` (`WorldGen.cs:72054-72223`, the classic
/// `exoticPlant = false` arm тАФ the pass never calls the exotic one): the
/// surface band, the underground band and the hanging-dirt tail. The
/// `PlaceTile` liquid gate (`:60051-60068` тАФ 227 is NOT in the refusal
/// list) passes every liquid cell, so the port's `place_dye` carries the
/// per-style liquid rules only.
///
/// This is the GEN-TIME port (the worldgen pass's xorshift `Rng` + the
/// explicit `world_surface`/`underworld_layer` anchors + the remix bypass).
/// The runtime growth twin (`growth::decorations::plant_dye`/`place_dye`)
/// reads `world.world_surface` and draws from `UnifiedRandom` тАФ the
/// `UpdateWorld` stream тАФ so the two cannot share a body without a stream
/// seam; the behaviour (the soil dispatch, the style picks, the density
/// boxes) is the same C# function, ported per caller like the other
/// gen/runtime pairs.
fn plant_dye(
    world: &mut World,
    x: i32,
    y: i32,
    world_surface: f64,
    underworld_layer: i32,
    remix: bool,
    rng: &mut Rng,
) {
    // `:72057-72060` тАФ the active + 95-border gate.
    let Some(kind) = world.tile(x, y).filter(|t| t.active()).map(|t| t.kind) else {
        return;
    };
    if x < 95 || x > world.width - 95 || y < 95 || y > world.height - 95 {
        return;
    }
    let radius = 90;
    // `:72066-72145` тАФ the surface band.
    if ((y as f64) < world_surface || remix) && dye_above_ok(world, x, y - 1) {
        if dye_nearby(world, x, y, radius, true) {
            return;
        }
        if kind == 2 || kind == 109 {
            // `:72097-72104` тАФ the grass pick: 1/4 orange (4), else green (3).
            let style = if rng.range(0, 4) == 0 { 4 } else { 3 };
            place_dye(world, x, y - 1, style);
        } else if kind == 60 {
            // `:72108-72115` тАФ the jungle pick: 1/2 teal (2), else orange (4).
            let style = if rng.range(0, 2) == 0 { 2 } else { 4 };
            place_dye(world, x, y - 1, style);
        } else if kind == 53
            && world.tile(x, y - 1).is_some_and(|t| t.liquid == u8::MAX)
            && world.tile(x, y - 2).is_some_and(|t| t.liquid == u8::MAX)
        {
            // `:72117-72120` тАФ the submerged sand: teal (2).
            place_dye(world, x, y - 1, 2);
        } else if kind == 80
            && !world.tile(x - 1, y - 1).is_some_and(|t| t.active())
            && !world.tile(x + 1, y - 1).is_some_and(|t| t.active())
        {
            // `:72121-72144` тАФ the cactus arm: no evil altar/tube (112/234)
            // in the 11├Ч21 box, then lime (6). The C#'s try/catch folds to
            // the port's bounds-safe reads.
            let mut clear = true;
            for m in x - 5..=x + 5 {
                for n in y - 5..=y + 15 {
                    if world
                        .tile(m, n)
                        .is_some_and(|t| t.active() && (t.kind == 112 || t.kind == 234))
                    {
                        clear = false;
                    }
                }
            }
            if clear {
                place_dye(world, x, y - 1, 6);
            }
        }
    }
    // `:72146-72149` тАФ the underground gate.
    if ((y as f64) < world_surface && !remix) || y >= underworld_layer {
        return;
    }
    // `:72150-72204` тАФ the underground band.
    if dye_above_ok(world, x, y - 1) {
        if dye_nearby(world, x, y, radius, true) {
            return;
        }
        if kind == 60 {
            // `:72176-72187` тАФ the jungle pick: 1/2 teal (2), else 1/2
            // plain (0), else red (1). The second roll draws only when the
            // first fails (the C# else-if).
            if rng.range(0, 2) == 0 {
                place_dye(world, x, y - 1, 2);
            } else if rng.range(0, 2) == 0 {
                place_dye(world, x, y - 1, 0);
            } else {
                place_dye(world, x, y - 1, 1);
            }
        } else if kind == 0 || kind == 1 || kind == 59 {
            // `:72191-72198` тАФ the dirt/stone/mud pick: 1/2 plain (0), else
            // red (1).
            let style = if rng.range(0, 2) == 0 { 0 } else { 1 };
            place_dye(world, x, y - 1, style);
        } else if world.tile(x, y - 1).is_some_and(|t| t.liquid == u8::MAX)
            && world.tile(x, y - 2).is_some_and(|t| t.liquid == u8::MAX)
        {
            // `:72200-72203` тАФ the submerged cell: blue (5).
            place_dye(world, x, y - 1, 5);
        }
    }
    // `:72205-72222` тАФ the hanging-dirt tail.
    if world.tile(x, y + 1).is_some_and(|t| t.active()) {
        return;
    }
    if dye_nearby(world, x, y, radius, false) {
        return;
    }
    if kind == 0 {
        place_dye(world, x, y + 1, 7);
    }
}

/// `WorldGen.PlaceDye` (`WorldGen.cs:54530-54606`): the per-style support
/// and liquid rules, then the write тАФ `type 227, active, halfBrick false,
/// slope 0, frameY 0, frameX 34 * style`. Styles 0-7 (the classic arm) and
/// 8-11 (the exotic arm's unconditional seat, `:54571-54576`); `plant_dye`
/// only reaches 0-7 today.
fn place_dye(world: &mut World, x: i32, y: i32, style: i32) {
    // `PlaceTile`'s inactive-anchor `Clear` (`:60070-60073`) runs before the
    // 227 dispatch; 227 is not on the `:60065` liquid-refusal list.
    clear_place_seat(world, x, y);
    // `PlaceTile` case 227's unconditional `SquareTileFrame(i, j)`
    // (`:60641`) plus the wrapper tail's second call on an active anchor
    // (`:60852-60858`), same pair as `place_sunflower`.
    let reframe = |world: &mut World| {
        crate::edit::square_tile_frame_gen_legacy(world, x, y);
        if world.tile(x, y).is_some_and(|t| t.active()) {
            crate::edit::square_tile_frame_gen_legacy(world, x, y);
        }
    };
    // `:54533-54536` тАФ both neighbours must exist.
    let (Some(above), Some(below)) = (world.tile(x, y - 1).copied(), world.tile(x, y + 1).copied())
    else {
        reframe(world);
        return;
    };
    let cell = match world.tile(x, y).copied() {
        Some(t) => t,
        None => {
            reframe(world);
            return;
        }
    };
    let mut ok = false;
    if style == 7 {
        // `:54537-54547` тАФ the hanging arm: the below cell free or a cut
        // plant, the above cell solid, the below cell inactive.
        if below.active() && !matches!(below.kind, 3 | 51 | 697 | 61 | 703 | 73 | 74 | 184) {
            reframe(world);
            return;
        }
        if crate::edit::solid_tile(world, x, y - 1) && !below.active() {
            ok = true;
        }
    } else {
        // `:54550-54553` тАФ the above cell free or a cut plant.
        if above.active() && !matches!(above.kind, 3 | 51 | 697 | 61 | 703 | 73 | 74 | 184) {
            reframe(world);
            return;
        }
        if style == 6 {
            // `:54554-54560` тАФ the cactus seat: a flat cactus below with
            // free sides.
            if crate::tileobject::nactive(&below)
                && below.kind == 80
                && !world.tile(x - 1, y + 1).is_some_and(|t| t.active())
                && !world.tile(x + 1, y + 1).is_some_and(|t| t.active())
            {
                ok = true;
            }
        } else if crate::edit::solid_tile(world, x, y + 1) && !above.active() {
            // `:54561-54595` тАФ the floor seat + the per-style liquid rules.
            match style {
                5 => {
                    // Full water only (no lava/honey/shimmer).
                    if cell.liquid == u8::MAX
                        && cell.liquid_kind() == crate::tile::LiquidKind::Water
                    {
                        ok = true;
                    }
                }
                8 | 9 | 10 | 11 => {
                    // `:54571-54576` - the exotic styles take the seat
                    // unconditionally (no liquid/wall test).
                    ok = true;
                }
                _ => {
                    if cell.liquid == 0 {
                        if style == 3 || style == 4 {
                            // The wall-less requirement.
                            if cell.wall == 0 {
                                ok = true;
                            }
                        } else {
                            ok = true;
                        }
                    }
                }
            }
        }
    }
    if ok {
        // `:54597-54605` тАФ the write.
        if let Some(t) = world.tile_mut(x, y) {
            t.kind = 227;
            t.flags |= FLAG_ACTIVE;
            t.flags &= !crate::tile::FLAG_HALF_BRICK;
            t.set_slope(0);
            t.frame_y = 0;
            t.frame_x = (34 * style) as i16;
        }
    }
    // `PlaceTile` case 227's unconditional `SquareTileFrame(i, j)`
    // (`:60641`) plus the wrapper tail's second call on an active anchor
    // (`:60858`).
    reframe(world);
}

/// `WorldGen.MatureTheHerbPlants` (`WorldGen.cs:46189-46216`): the
/// full-world sweep тАФ below the rock layer, a free dry cell above mud/dirt
/// solid floor grows a blinkroot (82, frameX 36) at 1/25; every herb cell
/// (the type test reads inactive cells too) matures 82 тЖТ 83 at 1/3, then
/// the blinkroot 36 тЖТ 84 at 1/2 and the snow style-6 herb 108 (frameX
/// 108) тЖТ 84 at 1/3.
fn mature_the_herb_plants(world: &mut World, rock_layer: f64, rng: &mut Rng) {
    for i in 10..world.width - 10 {
        for j in 10..world.height - 10 {
            // `:46195-46201` тАФ the wild blinkroot arm. The floor's type test
            // reads the cell even when inactive; `SolidTile` gates it.
            let floor_kind = world.tile(i, j + 1).map(|t| t.kind);
            if (j as f64) > rock_layer
                && matches!(floor_kind, Some(59) | Some(0))
                && crate::edit::solid_tile(world, i, j + 1)
                && !world.tile(i, j).is_some_and(|t| t.active())
                && world.tile(i, j).is_some_and(|t| t.liquid == 0)
                && rng.range(0, 25) == 0
            {
                if let Some(t) = world.tile_mut(i, j) {
                    t.flags |= FLAG_ACTIVE;
                    t.kind = 82;
                    t.frame_x = 36;
                    t.frame_y = 0;
                }
            }
            // `:46202-46213` тАФ the maturation arms. The C# reads `.type`
            // with no active gate; the port matches it.
            let herb = world.tile(i, j).map(|t| (t.kind, t.frame_x));
            if let Some((82, fx)) = herb {
                if rng.range(0, 3) == 0 {
                    if let Some(t) = world.tile_mut(i, j) {
                        t.kind = 83;
                    }
                    if fx == 36 && rng.range(0, 2) == 0 {
                        if let Some(t) = world.tile_mut(i, j) {
                            t.kind = 84;
                        }
                    }
                    if fx == 108 && rng.range(0, 3) == 0 {
                        if let Some(t) = world.tile_mut(i, j) {
                            t.kind = 84;
                        }
                    }
                }
            }
        }
    }
}

/// `TileID.Sets.Conversion.Grass` (`TileID.cs:86`): 2/23/199/109/477/492.
/// The generated tables carry no `SET_CONVERSION_GRASS` (the grass family
/// is the `SET_GRASS`/`SET_GRASS_SPECIAL` pair plus the golf grasses); the
/// literal set is the chillet/tulip ground gate's read.
const CONVERSION_GRASS: [u16; 6] = [2, 23, 199, 109, 477, 492];

/// `WorldGen.HasValidGroundForGlowTulipBelowSpot` /
/// `HasValidGroundForChilletEggBelowSpot` (`WorldGen.cs:73916-73937` /
/// `:46166-46187` тАФ the two bodies are identical): the floor cell must be
/// active, one of the dirt/mushroom/ash/mud/hive kinds, the conversion
/// grass/stone families or a moss, and `SolidTileAllowBottomSlope`.
///
/// The `PlaceTile` 656/701 arm (`WorldGen.cs:60092-60102`) gates on this
/// same test, so `edit::place` reuses it instead of duplicating the predicate
/// (mirrors `growth::decorations::has_valid_ground_for_abigails_flower_below_spot`'s
/// `pub(crate)` for the 624/700 arm at `:60080-60091`).
pub(crate) fn valid_ground_below(world: &World, x: i32, y: i32) -> bool {
    // `InWorld(x, y, 2)`.
    if x < 2 || y < 2 || x >= world.width - 2 || y >= world.height - 2 {
        return false;
    }
    let Some(floor) = world.tile(x, y + 1) else {
        return false;
    };
    if !floor.active() {
        return false;
    }
    let kind = floor.kind;
    if kind != 0
        && kind != 70
        && kind != 633
        && kind != 59
        && kind != 225
        && !CONVERSION_GRASS.contains(&kind)
        && !crate::tiledata::SET_CONVERSION_STONE.has(kind)
        && !crate::tiledata::TILE_MOSS.has(kind)
    {
        return false;
    }
    crate::edit::solid_tile_allow_bottom_slope(world, x, y + 1)
}

/// `WorldGen.NoNearbyGlowTulips` (`WorldGen.cs:73964-73983`): no active
/// 656 in the ┬▒120 box (clamped to the 10-border).
fn no_nearby_glow_tulips(world: &World, x: i32, y: i32) -> bool {
    let x0 = (x - 120).clamp(10, world.width - 11);
    let x1 = (x + 120).clamp(10, world.width - 11);
    let y0 = (y - 120).clamp(10, world.height - 11);
    let y1 = (y + 120).clamp(10, world.height - 11);
    for i in x0..=x1 {
        for j in y0..=y1 {
            if world.tile(i, j).is_some_and(|t| t.active() && t.kind == 656) {
                return false;
            }
        }
    }
    true
}

/// `WorldGen.NoNearbyChilletEggs` (`WorldGen.cs:46121-46139`): no active
/// 752 in the ┬▒20 box (clamped to the 10-border).
fn no_nearby_chillet_eggs(world: &World, x: i32, y: i32) -> bool {
    let x0 = (x - 20).clamp(10, world.width - 11);
    let x1 = (x + 20).clamp(10, world.width - 11);
    let y0 = (y - 20).clamp(10, world.height - 11);
    let y1 = (y + 20).clamp(10, world.height - 11);
    for i in x0..=x1 {
        for j in y0..=y1 {
            if world.tile(i, j).is_some_and(|t| t.active() && t.kind == 752) {
                return false;
            }
        }
    }
    true
}

/// `WorldGen.TryGrowingGlowTulip` (`WorldGen.cs:73939-73962`): five jitter
/// attempts (`Next(max(10, x-10), min(width-10, x+10))` per axis), each
/// gated on the ground + the neighbour box, then `PlaceTile(656)` тАФ the
/// glow-tulip arm (`:60092-60103`): a free/cut/breakable cell above valid
/// ground writes active 656, frames 0, slope 0, no half brick. The liquid
/// gate (`:60065`) refuses any liquid cell before the arm.
fn try_growing_glow_tulip(world: &mut World, x: i32, y: i32, rng: &mut Rng) -> bool {
    for _ in 0..5 {
        let nx = rng.range((x - 10).max(10), (x + 10).min(world.width - 10));
        let ny = rng.range((y - 10).max(10), (y + 10).min(world.height - 10));
        if !valid_ground_below(world, nx, ny) || !no_nearby_glow_tulips(world, nx, ny) {
            continue;
        }
        // The PlaceTile liquid gate + the 656 arm.
        let Some(cell) = world.tile(nx, ny).copied() else {
            continue;
        };
        if cell.liquid > 0 {
            continue;
        }
        if (!cell.active()
            || crate::tileobject::tile_cut(cell.kind)
            || crate::tileobject::breakable_when_placing(cell.kind))
            && valid_ground_below(world, nx, ny)
        {
            // `PlaceTile`'s inactive-anchor `Clear` (`:60070-60073`) runs
            // before the 656 write; 656 is not on the liquid-refusal list.
            clear_place_seat(world, nx, ny);
            if let Some(t) = world.tile_mut(nx, ny) {
                t.flags |= FLAG_ACTIVE;
                t.kind = 656;
                t.flags &= !crate::tile::FLAG_HALF_BRICK;
                t.set_slope(0);
                t.frame_x = 0;
                t.frame_y = 0;
            }
        }
        // `PlaceTile`'s tail (`:60852-60858`): `if (tile.active()) { ...
        // SquareTileFrame(i, j); result = true; }` — runs on the fresh 656
        // write and an already-active 656 anchor alike (`:60092-60102`).
        if world.tile(nx, ny).is_some_and(|t| t.active()) {
            crate::edit::square_tile_frame_gen_legacy(world, nx, ny);
        }
        if world.tile(nx, ny).is_some_and(|t| t.active() && t.kind == 656) {
            return true;
        }
    }
    false
}

/// `WorldGen.GrowGlowTulips` (`WorldGen.cs:46060-46089`): 2/4/6 tulips by
/// world size, the 10000-attempt budget тАФ the second half of the quota
/// prefers the right band (`width-300..width-100`) once 75% of the budget
/// is spent or a 1/2 roll passes; the y band is `worldSurface..height-200`
/// (remix `..height-350`).
fn grow_glow_tulips(world: &mut World, world_surface: f64, remix: bool, rng: &mut Rng) {
    // `GetWorldSize` (`:6505-6516`): 0 тЙд 4200, 1 тЙд 6400, 2 above.
    let size = if world.width <= 4200 {
        0
    } else if world.width <= 6400 {
        1
    } else {
        2
    };
    let quota = match size {
        1 => 4,
        2 => 6,
        _ => 2,
    };
    let mut placed = 0;
    let mut budget = 10000;
    let budget_floor = (10000.0 * 0.75) as i32;
    let y_hi = world.height - if remix { 350 } else { 200 };
    while placed < quota {
        budget -= 1;
        if budget <= 0 {
            break;
        }
        // The x-band pick: the ternary's condition draws `Next(2)` only
        // when the first half is already placed AND the budget is above
        // the floor (the C# `||` short-circuits).
        let right = placed >= quota / 2 && (budget <= budget_floor || rng.range(0, 2) != 0);
        // C# has no width guard here: the x band is non-empty for any width
        // (`Next(width-300, width-100)` / `Next(100, 300)`), so the draw runs.
        let x = if right {
            rng.range(world.width - 300, world.width - 100)
        } else {
            rng.range(100, 300)
        };
        let y_lo = world_surface as i32;
        if y_hi <= y_lo {
            break;
        }
        let y = rng.range(y_lo, y_hi);
        if try_growing_glow_tulip(world, x, y, rng) {
            placed += 1;
        }
    }
}

/// `WorldGen.TryPlacingChilletEgg` (`WorldGen.cs:46141-46164`): five jitter
/// attempts, each gated on the ground + the neighbour box, then
/// `PlaceTile(752)` тАФ the `Place2x2` arm (`:60793-60794` тЖТ
/// `:51859-51952`): the 2├Ч2 clear box on a solid/table floor, the frames
/// `k*18` / `style*36 + l*18`.
fn try_placing_chillet_egg(world: &mut World, x: i32, y: i32, rng: &mut Rng) -> bool {
    for _ in 0..5 {
        let nx = rng.range((x - 10).max(10), (x + 10).min(world.width - 10));
        let ny = rng.range((y - 10).max(10), (y + 10).min(world.height - 10));
        if !valid_ground_below(world, nx, ny) || !no_nearby_chillet_eggs(world, nx, ny) {
            continue;
        }
        place_2x2(world, nx, ny, 752, 0);
        if world.tile(nx, ny).is_some_and(|t| t.active() && t.kind == 752) {
            return true;
        }
    }
    false
}

/// `WorldGen.PlaceTile(i, j, 752)` wrapper slice (`WorldGen.cs:60070-60073`
/// inactive-anchor `Clear`, `:60793-60794` `Place2x2` dispatch, `:60852-60858`
/// tail `if (tile.active()) SquareTileFrame(i, j)`): clears the anchor seat,
/// runs the 2x2 placement, then reframes the original anchor `(x, y)` when it
/// is active (a successful write or an already-active anchor).
fn place_2x2(world: &mut World, x: i32, y: i32, kind: u16, style: i32) {
    // `:60070-60073` - the wrapper's inactive-anchor `Clear`; 752 is not on
    // the `:60065` liquid-refusal list, so the clear runs before dispatch.
    clear_place_seat(world, x, y);
    place_2x2_body(world, x, y, kind, style);
    // `:60852-60858` - the tail `if (tile.active()) { ... SquareTileFrame(i, j);
    // result = true; }`; the anchor is the original wrapper `i, j`.
    if world.tile(x, y).is_some_and(|t| t.active()) {
        crate::edit::square_tile_frame_gen_legacy(world, x, y);
    }
}

/// `WorldGen.SolidTile2(Tile)` (`WorldGen.cs:70895-70912`): the Tile-object
/// overload `Place2x2` calls (`:51903`) — active + `tileSolid` + slope 0 +
/// no half-brick + not actuated-inactive, with NO platform exemption (the
/// platform clause lives only in the `SolidTile2(int, int)` coordinate
/// overload, `:71261`, where the trailing `!halfBrick()` cancels its
/// half-brick arm so only a top-sloped platform passes). A null tile reads
/// solid in the C#; the port's in-bounds grid has none, so `None` is the
/// out-of-bounds read the 5-border gate already excluded.
fn solid_tile2_tile(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return true;
    };
    t.active()
        && TILE_SOLID.has(t.kind)
        && t.slope() == 0
        && !t.half_brick()
        && !t.inactive()
}

/// `WorldGen.Place2x2` (`WorldGen.cs:51859-51952`, the default floor arm тАФ
/// the 752 chillet egg's route): the 5-border gate, the 2├Ч2 clear box
/// (`x-1..x+1`, `y-1..y+1`), the two floor cells `nactive` and
/// (`SolidTile2(tileSafely)` `:51903` — the Tile overload `:70895-70912`, no
/// platform exemption — or `tileTable`), then the four writes at
/// `(x-1+k, y-1+l)` with `frameX k*18`, `frameY style*36 + l*18`. The
/// wrapper [`place_2x2`] owns the anchor `Clear` (`:60070-60073`) and the
/// tail `SquareTileFrame(i, j)` (`:60852-60858`); C# clears only one of the
/// four cells (the box refuses merely ACTIVE cells, so the other three keep
/// their paint/slope).
fn place_2x2_body(world: &mut World, x: i32, y: i32, kind: u16, style: i32) {
    // `:51865-51868` тАФ the border gate.
    if x < 5 || x > world.width - 5 || y < 5 || y > world.height - 5 {
        return;
    }
    // `:51878-51912` тАФ the clear box + the floor seats.
    for i in x - 1..x + 1 {
        for j in y - 1..y + 1 {
            if world.tile(i, j).is_some_and(|t| t.active()) {
                return;
            }
        }
        let Some(floor) = world.tile(i, y + 1) else {
            return;
        };
        if !crate::tileobject::nactive(floor)
            || (!solid_tile2_tile(world, i, y + 1)
                && !crate::tileobject::is_tile_table(floor.kind))
        {
            return;
        }
    }
    // `:51938-51951` тАФ the writes.
    for k in 0..2 {
        for l in 0..2 {
            if let Some(t) = world.tile_mut(x - 1 + k, y - 1 + l) {
                t.flags |= FLAG_ACTIVE;
                t.frame_x = (k * 18) as i16;
                t.frame_y = (style * 36 + l * 18) as i16;
                t.kind = kind;
            }
        }
    }
}

/// `WorldGen.PlaceChilletEggs` (`WorldGen.cs:46091-46119`): 6/9/12 eggs by
/// world size (the small world's 6 тАФ the C# switch's `_` arm), the
/// 10000-attempt budget, the x band `100..width-100`, the y band
/// `rockLayer..height-200` (remix `..height-350`).
fn place_chillet_eggs(world: &mut World, rock_layer: f64, remix: bool, rng: &mut Rng) {
    let size = if world.width <= 4200 {
        0
    } else if world.width <= 6400 {
        1
    } else {
        2
    };
    let quota = match size {
        1 => 9,
        2 => 12,
        _ => 6,
    };
    let mut placed = 0;
    let mut budget = 10000;
    let y_hi = world.height - if remix { 350 } else { 200 };
    while placed < quota {
        budget -= 1;
        if budget <= 0 {
            break;
        }
        let y_lo = rock_layer as i32;
        let x = rng.range(100, world.width - 100);
        if y_hi <= y_lo {
            break;
        }
        let y = rng.range(y_lo, y_hi);
        if try_placing_chillet_egg(world, x, y, rng) {
            placed += 1;
        }
    }
}

/// `Flowers` (`WorldGen.cs:20609-20760`): `maxTilesX * 0.004` patch
/// attempts (remix ├Ч6). The classic arm rolls a centre column
/// `Next(100, width-100)` and two half-sizes `Next(15, 30)`, scans down to
/// the first active cell, then dresses the ┬▒half-size box: the existing
/// grass tufts (3) recolour to the patch's flower style (and 2/3 become
/// jungle flowers 73), and the bare grass/stone/clay/ore tops get a
/// `PlaceTile(3)` flower. The remix arm is the underground twin (the log
/// anchor override, the `Next(15, 45)` half-sizes, the rock-layer y pick).
pub(crate) fn pass_flowers(
    world: &mut World,
    gv_log: &mut (i32, i32),
    world_surface: f64,
    rock_layer: f64,
    remix: bool,
    rng: &mut Rng,
) {
    let mut count = (world.width as f64 * 0.004) as i32;
    if remix {
        count *= 6;
    }
    for _ in 0..count {
        let mut cx = rng.range(100, world.width - 100);
        let mut half_x = rng.range(15, 30);
        let mut half_y = rng.range(15, 30);
        if remix {
            // `:20625-20635` тАФ the remix half-sizes + the underground y.
            half_x = rng.range(15, 45);
            half_y = rng.range(15, 45);
            // The sub-vanilla band collapse: the C# throws on an empty
            // `Next(rockLayer, height-350)`; the port draws the half-sizes
            // then skips the y pick (the wave B convention).
            let y_lo = rock_layer as i32;
            let y_hi = world.height - 350;
            if y_hi <= y_lo {
                continue;
            }
            let mut cy = rng.range(y_lo, y_hi);
            if gv_log.0 >= 0 {
                cx = gv_log.0;
                cy = gv_log.1;
                gv_log.0 = -1;
            }
            // `:20636` тАФ the patch style from the flower list.
            let style = FLOWER_STYLES[rng.range(0, FLOWER_STYLES.len() as i32) as usize];
            for j in cx - half_x..cx + half_x {
                for k in cy - half_y..cy + half_y {
                    flower_cell(world, j, k, style, rng);
                }
            }
        } else {
            // `:20690-20756` тАФ the classic scan down to the first active
            // cell, then the box dress.
            let mut l = half_y;
            while (l as f64) < world_surface - half_y as f64 - 1.0 {
                if world.tile(cx, l).is_some_and(|t| t.active()) {
                    // `:20694-20699` тАФ the log anchor override.
                    if gv_log.0 >= 0 {
                        cx = gv_log.0;
                        l = gv_log.1;
                        gv_log.0 = -1;
                    }
                    let style =
                        FLOWER_STYLES[rng.range(0, FLOWER_STYLES.len() as i32) as usize];
                    for m in cx - half_x..cx + half_x {
                        for n in l - half_y..l + half_y {
                            if in_world_flowers(world, m, n) {
                                flower_cell(world, m, n, style, rng);
                            }
                        }
                    }
                    break;
                }
                l += 1;
            }
        }
    }
}

/// The flower style list (`WorldGen.cs:20636` / `:20700`'s
/// `NextFromList<int>(21, 24, 27, 30, 33, 36, 39, 42)`).
const FLOWER_STYLES: [i32; 8] = [21, 24, 27, 30, 33, 36, 39, 42];

/// `WorldGen.InWorld(m, n, 5)` (`:20705`).
fn in_world_flowers(world: &World, x: i32, y: i32) -> bool {
    x >= 5 && y >= 5 && x < world.width - 5 && y < world.height - 5
}

/// One box cell of the Flowers pass (`WorldGen.cs:20641-20683` remix /
/// `:20707-20749` classic тАФ the two bodies are identical): the fallen-log
/// (488) and solid cells skip; an existing grass tuft (3) recolours to the
/// patch style (2/3 тЖТ jungle flower 73); a bare grass/stone/clay/ore top
/// with no wall behind gets a `PlaceTile(3)` flower (the soil converts to
/// grass first, the `KillTile` clears the cell, a 1/2 roll flattens the
/// floor, the flower plants and recolours).
fn flower_cell(world: &mut World, x: i32, y: i32, style: i32, rng: &mut Rng) {
    let Some(tile) = world.tile(x, y).copied() else {
        return;
    };
    let Some(below) = world.tile(x, y + 1).copied() else {
        return;
    };
    let below2 = world.tile(x, y + 2).copied();
    // `:20644` / `:20710` тАФ the log + solid gate.
    if (tile.active() && tile.kind == 488)
        || (tile.active() && world.tile_solid_live(tile.kind))
    {
        return;
    }
    if tile.active() && tile.kind == 3 {
        // `:20646-20653` / `:20712-20719` тАФ the recolour arm.
        if let Some(t) = world.tile_mut(x, y) {
            t.frame_x = ((style + rng.range(0, 3)) * 18) as i16;
        }
        if rng.range(0, 3) != 0 {
            if let Some(t) = world.tile_mut(x, y) {
                t.kind = 73;
            }
        }
    } else if below.wall == 0
        && below.active()
        && (below.kind == 2
            || ((below.kind == 40 || below.kind == 1 || crate::tiledata::SET_ORE.has(below.kind))
                && !tile.active()))
        && (!tile.active()
            || tile.kind == 185
            || tile.kind == 186
            || tile.kind == 187
            || (tile.kind == 5 && (x as f64) < world.width as f64 * 0.48)
            || (x as f64) > world.width as f64 * 0.52)
    {
        // `:20654-20683` / `:20720-20749` тАФ the bare-top flower arm.
        let below_is_soft =
            below.kind == 40 || below.kind == 1 || crate::tiledata::SET_ORE.has(below.kind);
        if below_is_soft {
            // The soil converts to grass (the cell and the one below it).
            if let Some(t) = world.tile_mut(x, y + 1) {
                t.kind = 2;
            }
            if below2.is_some_and(|t| {
                t.kind == 40 || t.kind == 1 || crate::tiledata::SET_ORE.has(t.kind)
            }) {
                if let Some(t) = world.tile_mut(x, y + 2) {
                    t.kind = 2;
                }
            }
        }
        // `WorldGen.KillTile(x, y)` тАФ the gen-time strip (the cell is
        // inactive or a pile/tree here; the cascade's noItem path).
        crate::edit::kill_tile_legacy(world, x, y, true);
        if rng.range(0, 2) == 0 {
            if let Some(t) = world.tile_mut(x, y + 1) {
                t.set_slope(0);
                t.flags &= !crate::tile::FLAG_HALF_BRICK;
            }
        }
        // `WorldGen.PlaceTile(x, y, 3)` тАФ the flower arm.
        place_flower(world, x, y, 3, rng);
        // The post-placement recolour (the cell is now a 3).
        let now = world.tile(x, y).copied();
        if now.is_some_and(|t| t.active() && t.kind == 3) {
            if let Some(t) = world.tile_mut(x, y) {
                t.frame_x = ((style + rng.range(0, 3)) * 18) as i16;
            }
            if rng.range(0, 3) != 0 {
                if let Some(t) = world.tile_mut(x, y) {
                    t.kind = 73;
                }
            }
        }
        // The trailing soil revert (the cell two below, if still soft).
        if world.tile(x, y + 2).is_some_and(|t| {
            t.kind == 40 || t.kind == 1 || crate::tiledata::SET_ORE.has(t.kind)
        }) {
            if let Some(t) = world.tile_mut(x, y + 2) {
                t.kind = 0;
            }
        }
    }
}

/// `WorldGen.PlaceTile`'s flower arm (`WorldGen.cs:60104-60178`, types
/// 3/24/110/201/637): `IsFitToPlaceFlowerIn` gates the soil, then the planter-box
/// / wall / bare-ground style picks. The liquid gate (`:60065`) refuses any
/// liquid cell first. The `NextFromList` draws are uniform over the listed frames.
fn place_flower(world: &mut World, x: i32, y: i32, kind: u16, rng: &mut Rng) {
    // The liquid gate (`:60051-60068`/`:60065`): the 3/24/201/637 family
    // refuses any liquid (110 is exempt, but the Weeds scan never asks for it).
    if world.tile(x, y).is_some_and(|t| t.liquid > 0) {
        return;
    }
    // The wrapper's inactive-anchor `Clear` (`:60070-60073`): it runs after the
    // liquid gate and before the arm's `IsFitToPlaceFlowerIn` (`:60106`).
    clear_place_seat(world, x, y);
    if !is_fit_to_place_flower_in(world, x, y, kind) {
        return;
    }
    // `:60108-60119` — the thorn conversions draw Next(13) for 24/201 only and
    // write the tall 32/352 form.
    if kind == 24 && rng.range(0, 13) == 0 {
        if let Some(t) = world.tile_mut(x, y) {
            t.flags |= FLAG_ACTIVE;
            t.kind = 32;
            t.frame_x = 0;
            t.frame_y = 0;
        }
        crate::edit::square_tile_frame_gen_legacy(world, x, y);
        return;
    }
    if kind == 201 && rng.range(0, 13) == 0 {
        if let Some(t) = world.tile_mut(x, y) {
            t.flags |= FLAG_ACTIVE;
            t.kind = 352;
            t.frame_x = 0;
            t.frame_y = 0;
        }
        crate::edit::square_tile_frame_gen_legacy(world, x, y);
        return;
    }
    let below_kind = world.tile(x, y + 1).map(|t| t.kind);
    let cell_wall = world.tile(x, y).map(|t| t.wall).unwrap_or(0);
    let below_wall = world.tile(x, y + 1).map(|t| t.wall).unwrap_or(0);
    let mut wrote = false;
    if matches!(below_kind, Some(78) | Some(380) | Some(579)) {
        // `:60120-60139` тАФ the planter-box arm: the wide flower list.
        if let Some(t) = world.tile_mut(x, y) {
            t.flags |= FLAG_ACTIVE;
            t.kind = kind;
        }
        let list = PLANTER_FLOWER_STYLES;
        let mut frame = list[rng.range(0, list.len() as i32) as usize];
        if matches!(frame, 21 | 24 | 27 | 30 | 33 | 36 | 39 | 42) {
            frame += rng.range(0, 3);
        }
        if let Some(t) = world.tile_mut(x, y) {
            t.frame_x = (frame * 18) as i16;
        }
        wrote = true;
    } else if allows_plants_to_grow(cell_wall) && allows_plants_to_grow(below_wall) {
        // `:60140-60175` тАФ the walled arm: the 1/50 mushroom, the 1/35 (or
        // the cave-wall 63-70) tall flower, else the short grass tuft.
        if rng.range(0, 50) == 0 || (matches!(kind, 24 | 201) && rng.range(0, 40) == 0) {
            if let Some(t) = world.tile_mut(x, y) {
                t.flags |= FLAG_ACTIVE;
                t.kind = kind;
                t.frame_x = if kind == 201 { 270 } else { 144 };
            }
        } else if rng.range(0, 35) == 0 || (63..=70).contains(&cell_wall) {
            if let Some(t) = world.tile_mut(x, y) {
                t.flags |= FLAG_ACTIVE;
                t.kind = kind;
            }
            // `:60159` always draws the 14-entry tall list first; 201/637 then
            // re-draw (`:60162`/`:60166`), so those kinds consume two draws.
            let mut frame =
                TALL_FLOWER_STYLES[rng.range(0, TALL_FLOWER_STYLES.len() as i32) as usize];
            if kind == 201 {
                let list = CRIMSON_FLOWER_STYLES;
                frame = list[rng.range(0, list.len() as i32) as usize];
            }
            if kind == 637 {
                let list = ASH_FLOWER_STYLES;
                frame = list[rng.range(0, list.len() as i32) as usize];
            }
            if let Some(t) = world.tile_mut(x, y) {
                t.frame_x = (frame * 18) as i16;
            }
        } else {
            if let Some(t) = world.tile_mut(x, y) {
                t.flags |= FLAG_ACTIVE;
                t.kind = kind;
                t.frame_x = (rng.range(0, 6) * 18) as i16;
            }
        }
        wrote = true;
    }
    // `PlaceTile`'s tail `SquareTileFrame` (`:60852-60859`, the `if (tile.active())`
    // gate) тАФ only when a write landed.
    if wrote {
        crate::edit::square_tile_frame_gen_legacy(world, x, y);
    }
}

/// `WorldGen.IsFitToPlaceFlowerIn` (`WorldGen.cs:58820-58840`): the soil below
/// must be active, flat and of the flower's own family — grass 2 / planter boxes
/// 78/380/477/579 for 3, corrupt grass 23/661 for 24, hallow 109/492 for 110,
/// crimson 199/662 for 201, and ash 633 for 637.
fn is_fit_to_place_flower_in(world: &World, x: i32, y: i32, kind: u16) -> bool {
    if y < 1 || y > world.height - 1 {
        return false;
    }
    let Some(floor) = world.tile(x, y + 1) else {
        return false;
    };
    if !(floor.active() && floor.slope() == 0 && !floor.half_brick()) {
        return false;
    }
    match kind {
        3 => matches!(floor.kind, 2 | 78 | 380 | 477 | 579),
        24 => matches!(floor.kind, 23 | 661),
        110 => matches!(floor.kind, 109 | 492),
        201 => matches!(floor.kind, 199 | 662),
        637 => floor.kind == 633,
        _ => false,
    }
}

/// The planter-box flower list (`WorldGen.cs:60124`'s
/// `NextFromList<int>(6, 7, 9, .., 21, 24, .., 42)`).
const PLANTER_FLOWER_STYLES: [i32; 22] = [
    6, 7, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 24, 27, 30, 33, 36, 39, 42,
];

/// The tall-flower list (`WorldGen.cs:60159`'s
/// `NextFromList<int>(6, 7, 9, .., 20)`).
const TALL_FLOWER_STYLES: [i32; 14] = [6, 7, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20];

/// The crimson-grass tall-flower list (`WorldGen.cs:60162`'s
/// `NextFromList<int>(6, 7, 8, .., 22)`).
const CRIMSON_FLOWER_STYLES: [i32; 16] = [
    6, 7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 18, 19, 20, 21, 22,
];

/// The ash-grass tall-flower list (`WorldGen.cs:60166`'s
/// `NextFromList<int>(6, 7, 8, 9, 10)`).
const ASH_FLOWER_STYLES: [i32; 5] = [6, 7, 8, 9, 10];

/// `WallID.Sets.AllowsPlantsToGrow` (`WallID.cs:97`).
const ALLOWS_PLANTS_TO_GROW: [u16; 27] = [
    0, 150, 138, 145, 107, 152, 140, 139, 141, 106, 245, 315, 317, 63, 64, 65, 66, 67, 68, 69, 81,
    70, 264, 268, 265, 74, 80,
];

fn allows_plants_to_grow(wall: u16) -> bool {
    ALLOWS_PLANTS_TO_GROW.contains(&wall)
}

/// `Mushrooms` (`WorldGen.cs:20761-20858`): `maxTilesX * 0.002` patch
/// attempts (remix ├Ч9). The classic arm rolls a centre column
/// `Next(20, width-20)`, a half-width `Next(4, 10)` and a half-height
/// `Next(15, 30)`, scans down from row 1 to the first active cell, then
/// turns every grass tuft (3) / sunflower (24) in the box into a mushroom
/// (frameX 144) and every glowing mushroom (201) into its tall form
/// (frameX 270). The remix arm is the underground twin (`Next(8, 17)`
/// half-sizes, the rock-layer y pick, the active-anchor gate).
pub(crate) fn pass_mushrooms(
    world: &mut World,
    world_surface: f64,
    rock_layer: f64,
    remix: bool,
    rng: &mut Rng,
) {
    let mut count = (world.width as f64 * 0.002) as i32;
    if remix {
        count *= 9;
    }
    for _ in 0..count {
        let cx = rng.range(20, world.width - 20);
        let mut half_x = rng.range(4, 10);
        let mut half_y = rng.range(15, 30);
        if remix {
            // `:20777-20814` тАФ the remix half-sizes + the underground y.
            half_x = rng.range(8, 17);
            half_y = rng.range(8, 17);
            let y_lo = rock_layer as i32;
            let y_hi = world.height - 350;
            if y_hi <= y_lo {
                continue;
            }
            let cy = rng.range(y_lo, y_hi);
            // `:20782` тАФ the anchor must be active.
            if world.tile(cx, cy).is_some_and(|t| t.active()) {
                for j in cx - half_x..cx + half_x {
                    for k in cy - half_y..cy + half_y {
                        // `:20788-20803` тАФ the 10-border breaks.
                        if j < 10 || k < 0 || j > world.width - 10 || k > world.height - 10 {
                            break;
                        }
                        mushroom_cell(world, j, k);
                    }
                }
            }
        } else {
            // `:20818-20854` тАФ the classic scan down to the first active
            // cell, then the box dress.
            let mut l = 1;
            while (l as f64) < world_surface - 1.0 {
                if world.tile(cx, l).is_some_and(|t| t.active()) {
                    for m in cx - half_x..cx + half_x {
                        for n in l - half_y..l + half_y {
                            if m < 10 || n < 0 || m > world.width - 10 || n > world.height - 10 {
                                break;
                            }
                            mushroom_cell(world, m, n);
                        }
                    }
                    break;
                }
                l += 1;
            }
        }
    }
}

/// One box cell of the Mushrooms pass (`WorldGen.cs:20804-20811` remix /
/// `:20842-20849` classic тАФ the two bodies are identical): the grass tuft
/// (3) / sunflower (24) тЖТ frameX 144, the glowing mushroom (201) тЖТ frameX
/// 270. The C# tests `.type` with no active gate; the port matches it.
fn mushroom_cell(world: &mut World, x: i32, y: i32) {
    let Some(kind) = world.tile(x, y).map(|t| t.kind) else {
        return;
    };
    if kind == 3 || kind == 24 {
        if let Some(t) = world.tile_mut(x, y) {
            t.frame_x = 144;
        }
    } else if kind == 201 {
        if let Some(t) = world.tile_mut(x, y) {
            t.frame_x = 270;
        }
    }
}



// --- Grass Wall (W4-d106 R1) --------------------------------------------------

/// Wall ids the pass reads/writes (`ID/WallID.cs`): DirtUnsafe 2 (`:109`),
/// MudUnsafe 15 (`:135`), Cave6Unsafe 59 (`:223`), SpiderUnsafe 62 (`:229`),
/// GrassUnsafe 63 (`:231`), FlowerUnsafe 65 (`:235`).
const WALL_MUD_UNSAFE: u16 = 15;
const WALL_CAVE6_UNSAFE: u16 = 59;
const WALL_SPIDER_UNSAFE: u16 = 62;
const WALL_GRASS_UNSAFE: u16 = 63;
const WALL_FLOWER_UNSAFE: u16 = 65;

/// `WorldGen.maxTileCount` (`WorldGen.cs:4152` static ctor / `:19755` тАФ
/// the pass re-sets the same 3500) and `maxWallOut2` (`:4154`, never
/// rewritten тАФ 5000 for the whole generation).
const MAX_TILE_COUNT: i32 = 3500;
const MAX_WALL_OUT: i32 = 5000;

/// `WorldGen.InWorld(x, y, fluff)` (`WorldGen.cs:9640-9647`).
fn in_world(world: &World, x: i32, y: i32, fluff: i32) -> bool {
    x >= fluff && x < world.width - fluff && y >= fluff && y < world.height - fluff
}

/// `WallID.Sets.CannotBeReplacedByWallSpread` (`WallID.cs:98` тАФ
/// Wood 4, SnowWallUnsafe 40, EbonstoneUnsafe 3, CrimstoneUnsafe 83,
/// LihzahrdBrickUnsafe 87, LivingWoodUnsafe 244, SandstoneBrick 34).
fn cannot_be_replaced_by_wall_spread(wall: u16) -> bool {
    matches!(wall, 4 | 40 | 3 | 83 | 87 | 244 | 34)
}

/// `Spread.Wall2` (`WorldGen.cs:3343-3451`): the wave-front wall flood.
/// The two-list + visited-set structure is verbatim (`list` = this wave,
/// `list2` = the next; every popped point joins `hashSet` before its tile
/// tests). A non-solid cell converts and fans out 4-way тАФ plus the
/// diagonals and the ┬▒2 columns when `WallSpreadStopsAtAir[wallType]`
/// (`WallID.cs:99` тАФ the set is {63, 62}, true for both walls this pass
/// spreads) тАФ under the 5000-conversion budget; the budget hit skips the
/// write but still fans nothing (the C# `continue`s before the write).
/// A solid active cell takes the wall without fanning out (`:3445-3448`).
/// RNG-free.
fn spread_wall(world: &mut World, x: i32, y: i32, wall_type: u16) {
    // `!InWorld(x, y)` (`:3345`).
    if !in_world(world, x, y, 0) {
        return;
    }
    let stops_at_air = matches!(wall_type, WALL_GRASS_UNSAFE | WALL_SPIDER_UNSAFE);
    let mut wave: Vec<(i32, i32)> = vec![(x, y)];
    let mut visited: HashSet<(i32, i32)> = HashSet::new();
    let mut conversions = 0;
    while !wave.is_empty() {
        let mut next: Vec<(i32, i32)> = Vec::new();
        for (px, py) in wave.drain(..) {
            // `!InWorld(item.X, item.Y, 1)` (`:3364`).
            if !in_world(world, px, py, 1) {
                continue;
            }
            visited.insert((px, py));
            let t = world.tiles[world.index(px, py)];
            // `tile.wall == num || CannotBeReplacedByWallSpread[wall]` (`:3372`).
            if t.wall == wall_type || cannot_be_replaced_by_wall_spread(t.wall) {
                continue;
            }
            if !super::biome_detail::solid_tile(world, px, py) {
                // `WallSpreadStopsAtAir[num] && tile.wall == 0` (`:3378-3379`).
                if stops_at_air && t.wall == 0 {
                    continue;
                }
                conversions += 1;
                if conversions >= MAX_WALL_OUT {
                    continue;
                }
                let wall_idx = world.index(px, py);
                world.tiles[wall_idx].wall = wall_type;
                // The 4-way fan (`:3391-3410`).
                let mut fan = [
                    (px - 1, py),
                    (px + 1, py),
                    (px, py - 1),
                    (px, py + 1),
                ]
                .to_vec();
                if stops_at_air {
                    // The diagonals + the ┬▒2 columns (`:3411-3443`).
                    fan.extend([
                        (px - 1, py - 1),
                        (px + 1, py - 1),
                        (px - 1, py + 1),
                        (px + 1, py + 1),
                        (px - 2, py),
                        (px + 2, py),
                    ]);
                }
                for p in fan {
                    if !visited.contains(&p) {
                        next.push(p);
                    }
                }
            } else if t.active() {
                // The solid-active arm (`:3445-3448`): the wall only.
                let wall_idx = world.index(px, py);
                world.tiles[wall_idx].wall = wall_type;
            }
        }
        wave = next;
    }
}

/// `WorldGen.countDirtTiles` + `nextDirtCount` (`WorldGen.cs:9589-9632`):
/// the connected dirt-wall census the spread gate reads. The C# recurses
/// depth-first in a fixed 10-neighbour order; the port walks an explicit
/// LIFO stack with the neighbours pushed in reverse order so the pop order
/// is the C#'s call order exactly (the count saturates at `max`, so only
/// the traversal *set* matters, but the order is kept verbatim anyway).
/// The border touch (`x <= 1 || ...`, `:9603`) and the snow/ice tiles 147/
/// 161 or the structure walls 244/83/3/187/216 (`:9609-9616`) saturate the
/// count at `max`; only non-solid cells with wall 2/59 count (`:9617`).
/// RNG-free.
fn count_dirt_tiles(world: &World, x: i32, y: i32, max: i32) -> i32 {
    let mut count = 0;
    let mut counted: HashSet<(i32, i32)> = HashSet::new();
    let mut stack = vec![(x, y)];
    while let Some((cx, cy)) = stack.pop() {
        // `numTileCount >= maxTileCount` (`:9599`).
        if count >= max {
            return count;
        }
        if cx <= 1 || cx >= world.width - 1 || cy <= 1 || cy >= world.height - 1 {
            count = max;
            continue;
        }
        if counted.contains(&(cx, cy)) {
            continue;
        }
        let t = world.tiles[world.index(cx, cy)];
        if t.active() && matches!(t.kind, super::TILE_SNOW | super::TILE_ICE) {
            count = max;
            continue;
        }
        if matches!(t.wall, 244 | 83 | 3 | 187 | 216) {
            count = max;
            continue;
        }
        if !super::biome_detail::solid_tile(world, cx, cy)
            && matches!(t.wall, super::WALL_DIRT | WALL_CAVE6_UNSAFE)
        {
            counted.insert((cx, cy));
            count += 1;
            // The C#'s call order (`:9621-9630`) тАФ pushed reversed for the
            // LIFO pop.
            for p in [
                (cx + 2, cy),
                (cx - 2, cy),
                (cx + 1, cy + 1),
                (cx + 1, cy - 1),
                (cx - 1, cy + 1),
                (cx - 1, cy - 1),
                (cx, cy + 1),
                (cx, cy - 1),
                (cx + 1, cy),
                (cx - 1, cy),
            ] {
                stack.push(p);
            }
        }
    }
    count
}

/// `WorldGen.SpreadGrass(i, j)` тАФ the default-args call shape (`dirt = 0`,
/// `grass = 2`, `repeat = true`, `WorldGen.cs:75978-76087`), the slice this
/// pass runs. The generation-time surface rule (`:75994`: `j >=
/// worldSurface && dirt == 0` refuses) and the 3├Ч3 enclosure scan with the
/// lava exception (`:76018-76033`) are verbatim; the `CanBeClearedDuring-
/// Generation` gate (`:76034`, skipDualDungeonCheck) reads the tiledata
/// set; the flower-27 exclusions guard grasses 23/661/199/662/109, not
/// grass 2. The write (`:76052-76057`) kills an invalid tree above
/// (`:55356-55455` тАФ the shared growth helper), then converts the kind
/// only (`SquareTileFrame` is the post-pipeline framing seam, the port's
/// documented deferral). The recursion (`:76063-76084`) carries the
/// `grassSpread < 1000` cap. The helper draws from the caller's pass stream
/// (C# `genRand`), so this takes `rng` instead of a fresh seed stream.
fn spread_dirt_grass(
    world: &mut World,
    i: i32,
    j: i32,
    world_surface: f64,
    grass_spread: &mut i32,
    rng: &mut Rng,
) {
    // `!InWorld(i, j, 10) || !active || type != dirt` (`:75982`).
    if !in_world(world, i, j, 10) {
        return;
    }
    if !world.tile(i, j).is_some_and(|t| t.active() && t.kind == TILE_DIRT) {
        return;
    }
    // The generation-time else-if (`:75994-75997`): grass 2 is not 199/23,
    // `isGeneratingOrLoadingWorld` is true and `growGrassUnderground` false
    // тАФ only the surface rule can fire for dirt 0.
    if j as f64 >= world_surface {
        return;
    }
    // The clamped 3├Ч3 scan (`:75998-76033`).
    let num2 = (i - 1).max(0);
    let num3 = (i + 2).min(world.width);
    let num4 = (j - 1).max(0);
    let num5 = (j + 2).min(world.height);
    let mut flag = true;
    for k in num2..num3 {
        for l in num4..num5 {
            if let Some(t) = world.tile(k, l) {
                if !t.active() || !TILE_SOLID.has(t.kind) {
                    flag = false;
                }
                if t.liquid > 0 && t.liquid_kind() == LiquidKind::Lava {
                    flag = true;
                    break;
                }
            }
        }
    }
    if flag
        || !world
            .tile(i, j)
            .is_some_and(|t| SET_CAN_BE_CLEARED_DURING_GENERATION.has(t.kind))
    {
        return;
    }
    // `flag2` (`:76038`) is dead for dirt 0 (`Conversion.Grass` holds
    // 2/23/199/109/477/492, `TileID.cs:86`) тАФ the plain write runs.
    crate::growth::kill_invalid_tree_above(world, i, j, TILE_GRASS, &mut rng.0, None);
    if let Some(t) = world.tile_mut(i, j) {
        t.kind = TILE_GRASS;
    }
    // The 3├Ч3 recursion with the cap (`:76063-76084`).
    for m in num2..num3 {
        for n in num4..num5 {
            if world.tile(m, n).is_some_and(|t| t.active() && t.kind == TILE_DIRT)
                && *grass_spread < 1000
            {
                *grass_spread += 1;
                spread_dirt_grass(world, m, n, world_surface, grass_spread, rng);
                *grass_spread -= 1;
            }
        }
    }
}

/// The `Grass Wall` pass (`GenPassNameID.SurfaceDirtWallsToGrassWalls`,
/// `WorldGen.cs:19751-19846`): the surface dirt walls turn to grass walls
/// (63, the Don't Starve spider-wall 62 arm) behind exposed grass tiles,
/// then the flower-wall speckle (63 тЖТ 65 at 1/10) and the dirt-to-grass
/// fringe sweep. `Skyblock.denyAllGeneration` (`:19753` тЖТ `:3084` тАФ the
/// skyblock flag) skips the whole pass.
///
/// Draws, in C# order on the pass's own stream: one `Next(4)` per (i, j)
/// in `[50, maxTilesX тИТ 50) ├Ч [0, worldSurface тИТ 10)` (`:19757-19761`), the
/// Don't Starve `Next(maxValue)` only when a spread actually fires
/// (`:19803`, short-circuit: no draw when the seed is off), then one
/// `Next(10)` per (i, j) with wall 63 in `[5, maxTilesX тИТ 5) ├Ч [10,
/// worldSurface тИТ 1)` (`:19816-19820`, short-circuit: no draw on other
/// walls). `grassSpread` resets to 0 per conversion site тАФ the C# static
/// is 0 here because no earlier executed pass recursed `SpreadGrass`
/// (the jungle/evil sweeps zero it per site, `:12526`/`:14203`).
pub(crate) fn grass_wall(world: &mut World, world_surface: f64, rng: &mut Rng, opts: &GenOptions) {
    // `!Skyblock.denyAllGeneration` (`:19753`).
    if opts.flags.contains(SeedFlags::SKYBLOCK) {
        return;
    }
    // `maxTileCount = 3500` (`:19755`) тАФ the census cap, [`MAX_TILE_COUNT`].
    let dont_starve = opts.flags.contains(SeedFlags::DONT_STARVE);
    // `SecretSeed.Variations.noSpiders` (`WorldGen.cs:305-315`):
    // `noSpiderCaves.Enabled && !manySpiderCaves.Enabled` — no secret-seed
    // count term, and `MANY_SPIDER_CAVES` inverts it (F489 c3409).
    let no_spiders = opts.micro_flags.no_spiders();
    // The wall-spread sweep (`:19757-19815`) тАФ i-outer, j-inner, the
    // `Next(4)` gate first (`:19761`). The row count is the C# loop bound
    // `(double)j < worldSurface - 10.0` evaluated once (the house
    // convention, `biome_detail::pass_muds_walls_in_jungle`).
    let spread_rows = {
        let mut rows = 0i32;
        let mut j = 0i32;
        while (j as f64) < world_surface - 10.0 {
            rows += 1;
            j += 1;
        }
        rows
    };
    for i in 50..world.width - 50 {
        for j in 0..spread_rows {
            if rng.range(0, 4) != 0 {
                continue;
            }
            let mut flag = false;
            let mut num = -1;
            let mut num2 = -1;
            let seed_cell = world
                .tile(i, j)
                .is_some_and(|t| t.active() && t.kind == TILE_GRASS && matches!(t.wall, super::WALL_DIRT | WALL_GRASS_UNSAFE));
            if seed_cell {
                // The 3├Ч3 exposure scan (`:19768-19777`): a wall-0 non-solid
                // neighbour exposes the pocket. Out-of-world reads would
                // throw in C#; unreachable here (the seed cell is terrain,
                // far below row 0), so the port reads them as no-expose.
                for k in (i - 1)..=(i + 1) {
                    for l in (j - 1)..=(j + 1) {
                        let exposes = match world.tile(k, l) {
                            Some(t) => t.wall == 0 && !super::biome_detail::solid_tile(world, k, l),
                            None => false,
                        };
                        if exposes {
                            flag = true;
                        }
                    }
                }
                if flag {
                    // The 3├Ч3 target pick (`:19780-19790`): the LAST wall-2/
                    // 15 non-solid cell in scan order wins.
                    for m in (i - 1)..=(i + 1) {
                        for n in (j - 1)..=(j + 1) {
                            let candidate = match world.tile(m, n) {
                                Some(t) => {
                                    matches!(t.wall, super::WALL_DIRT | WALL_MUD_UNSAFE)
                                        && !super::biome_detail::solid_tile(world, m, n)
                                }
                                None => false,
                            };
                            if candidate {
                                num = m;
                                num2 = n;
                            }
                        }
                    }
                }
            }
            // The spread gate (`:19793-19812`).
            if flag && num > -1 && num2 > -1 && count_dirt_tiles(world, num, num2, MAX_TILE_COUNT) < MAX_TILE_COUNT {
                // `maxValue = 3`, for-the-worthy 10 (`:19797-19801`).
                let max_value = if opts.flags.contains(SeedFlags::FOR_THE_WORTHY) { 10 } else { 3 };
                let mut wall_type = WALL_GRASS_UNSAFE;
                // The Don't Starve spider-wall arm (`:19803-19806`) тАФ the
                // `Next(maxValue)` draw short-circuits behind dontStarve and
                // ahead of the noSpiderCaves check.
                if dont_starve && rng.range(0, max_value) != 0 && !no_spiders {
                    wall_type = WALL_SPIDER_UNSAFE;
                }
                spread_wall(world, num, num2, wall_type);
            }
        }
    }
    // The flower speckle + grass fringe sweep (`:19816-19844`) тАФ rows
    // `[10, worldSurface тИТ 1)`.
    let fringe_rows = {
        let mut rows = 0i32;
        let mut j = 0i32;
        while (j as f64) < world_surface - 1.0 {
            rows += 1;
            j += 1;
        }
        rows
    };
    for num3 in 5..world.width - 5 {
        for num4 in 10..fringe_rows {
            // The wall-63 speckle (`:19820-19823`) тАФ the `Next(10)` draw
            // short-circuits behind the wall test.
            if world.tile(num3, num4).is_some_and(|t| t.wall == WALL_GRASS_UNSAFE)
                && rng.range(0, 10) == 0
            {
                let wall_idx = world.index(num3, num4);
                world.tiles[wall_idx].wall = WALL_FLOWER_UNSAFE;
            }
            // The dirt fringe (`:19824-19842`): any wall-63/65 cell in the
            // 3├Ч3 converts the dirt tile via SpreadGrass. The C# `break`
            // exits the inner loop only, but `flag2` is only ever assigned
            // true (`:19833`) and the scan draws nothing тАФ breaking both
            // loops on the first hit is outcome-identical.
            if world.tile(num3, num4).is_some_and(|t| t.active() && t.kind == TILE_DIRT) {
                let mut flag2 = false;
                'scan: for num5 in (num3 - 1)..=(num3 + 1) {
                    for num6 in (num4 - 1)..=(num4 + 1) {
                        if world
                            .tile(num5, num6)
                            .is_some_and(|t| matches!(t.wall, WALL_GRASS_UNSAFE | WALL_FLOWER_UNSAFE))
                        {
                            flag2 = true;
                            break 'scan;
                        }
                    }
                }
                if flag2 {
                    // `grassSpread` is the C# static тАФ 0 at this site (no
                    // earlier executed pass left it non-zero).
                    let mut grass_spread = 0;
                    spread_dirt_grass(world, num3, num4, world_surface, &mut grass_spread, rng);
                }
            }
        }
    }
}

#[cfg(test)]
mod grass_wall_tests {
    use super::*;

    /// A synthetic surface world: air above row 50, a grass row with wall
    /// 2 at row 50 across `[50, width тИТ 50)`, dirt with wall 2 below тАФ plus
    /// an exposed wall-2 air pocket at row 49 (the overhang the C# pass
    /// spreads into: the seed cell needs a non-solid wall-2/15 target).
    fn wall_world(width: i32, height: i32) -> World {
        let mut world = World::new("gw".into(), width, height);
        for x in 50..width - 50 {
            for y in 50..height - 10 {
                let i = world.index(x, y);
                let mut t = Tile::default();
                t.kind = if y == 50 { TILE_GRASS } else { TILE_DIRT };
                t.wall = super::super::WALL_DIRT;
                t.flags |= FLAG_ACTIVE;
                world.tiles[i] = t;
            }
        }
        // The pocket: inactive cells with wall 2 one row above the grass,
        // every third column left wall-0 air so the seed cells' 3├Ч3
        // exposure scan (`:19772`, wall == 0 && !SolidTile) always finds an
        // exposer while the target scan still finds wall-2 candidates.
        for x in 55..width - 55 {
            if x % 3 != 0 {
                let __bi = world.index(x, 49);
                world.tiles[__bi].wall = super::super::WALL_DIRT;
            }
        }
        world
    }

    /// W4-d106 R1: `Spread.Wall2` converts the exposed pocket and takes the
    /// wall behind solid active cells (`WorldGen.cs:3445-3448`), while
    /// wall-0 air stops the spread (`WallSpreadStopsAtAir`, `:3378-3379`)
    /// and the protected walls (`WallID.cs:98`) are never replaced.
    #[test]
    fn r1_wall2_converts_the_pocket_and_stops_at_air_and_protected_walls() {
        let mut w = World::new("gw".into(), 60, 60);
        // A dirt-wall pocket: (30,30) and (31,30) carry wall 2, air.
        for (x, y) in [(30, 30), (31, 30), (30, 31)] {
            let __bi = w.index(x, y);
            w.tiles[__bi].wall = super::super::WALL_DIRT;
        }
        // A solid grass cell beside the pocket and a protected wood wall.
        let i = w.index(29, 30);
        w.tiles[i].kind = TILE_GRASS;
        w.tiles[i].flags |= FLAG_ACTIVE;
        let __bi = w.index(32, 30);
        w.tiles[__bi].wall = 4; // Wood тАФ CannotBeReplacedByWallSpread.
        spread_wall(&mut w, 30, 30, WALL_GRASS_UNSAFE);
        assert_eq!(w.tile(30, 30).unwrap().wall, WALL_GRASS_UNSAFE);
        assert_eq!(w.tile(31, 30).unwrap().wall, WALL_GRASS_UNSAFE);
        assert_eq!(w.tile(30, 31).unwrap().wall, WALL_GRASS_UNSAFE);
        // The solid-active arm (`:3445-3448`): the wall lands behind it.
        assert_eq!(w.tile(29, 30).unwrap().wall, WALL_GRASS_UNSAFE);
        // The protected wall survives; wall-0 air never converts.
        assert_eq!(w.tile(32, 30).unwrap().wall, 4);
        assert_eq!(w.tile(33, 30).unwrap().wall, 0);
    }

    /// W4-d106 R1: `countDirtTiles` counts the connected wall-2/59 pocket
    /// and saturates at the structure walls (`WorldGen.cs:9613-9616`) and
    /// the snow/ice tiles (`:9609-9612`).
    #[test]
    fn r1_count_dirt_tiles_counts_and_saturates() {
        let mut w = World::new("gw".into(), 60, 60);
        for (x, y) in [(30, 30), (31, 30), (30, 31)] {
            let __bi = w.index(x, y);
            w.tiles[__bi].wall = super::super::WALL_DIRT;
        }
        assert_eq!(count_dirt_tiles(&w, 30, 30, MAX_TILE_COUNT), 3);
        // A crimstone wall (83) in reach saturates the census.
        let __bi = w.index(32, 30);
        w.tiles[__bi].wall = 83;
        assert_eq!(count_dirt_tiles(&w, 30, 30, MAX_TILE_COUNT), MAX_TILE_COUNT);
        // An ice tile (161) saturates too.
        let __bi = w.index(32, 30);
        w.tiles[__bi].wall = 0;
        let i = w.index(32, 30);
        w.tiles[i].kind = super::super::TILE_ICE;
        w.tiles[i].flags |= FLAG_ACTIVE;
        assert_eq!(count_dirt_tiles(&w, 30, 30, MAX_TILE_COUNT), MAX_TILE_COUNT);
    }

    /// W4-d106 R1: the `SpreadGrass(0, 2)` slice converts an exposed dirt
    /// cell above the surface line and refuses below it (`:75994`) or when
    /// enclosed (`:76018-76033`).
    #[test]
    fn r1_spread_dirt_grass_converts_exposed_dirt_above_the_surface() {
        let mut w = World::new("gw".into(), 60, 60);
        let i = w.index(30, 30);
        w.tiles[i].kind = TILE_DIRT;
        w.tiles[i].flags |= FLAG_ACTIVE;
        let mut spread = 0;
        spread_dirt_grass(&mut w, 30, 30, 100.0, &mut spread, &mut Rng(7));
        assert_eq!(w.tile(30, 30).unwrap().kind, TILE_GRASS);
        // Below the surface line the generation-time rule refuses.
        let j = w.index(30, 40);
        w.tiles[j].kind = TILE_DIRT;
        w.tiles[j].flags |= FLAG_ACTIVE;
        spread_dirt_grass(&mut w, 30, 40, 35.0, &mut spread, &mut Rng(7));
        assert_eq!(w.tile(30, 40).unwrap().kind, TILE_DIRT);
    }

    /// W4-d106 R1: the pass is deterministic (a == b on the same seed) and
    /// the skyblock gate (`:19753`) skips it tile-for-tile.
    #[test]
    fn r1_the_pass_is_deterministic_and_skyblock_skips_it() {
        let opts = GenOptions {
            width: 512,
            height: 512,
            seed: 42,
            ..Default::default()
        };
        let mut a = wall_world(200, 120);
        let mut b = wall_world(200, 120);
        grass_wall(&mut a, 100.0, &mut Rng(42), &opts);
        grass_wall(&mut b, 100.0, &mut Rng(42), &opts);
        assert_eq!(a.tiles, b.tiles, "a == b");
        // The classic pass converts at least one pocket wall to 63 (the
        // 100-column grass band rolls ~100 Next(4) chances at row 50).
        assert!(
            a.tiles.iter().any(|t| t.wall == WALL_GRASS_UNSAFE),
            "the classic pass must spread grass walls"
        );
        let mut sky = wall_world(200, 120);
        let before = sky.tiles.clone();
        let sky_opts = GenOptions {
            flags: SeedFlags::from(SeedFlags::SKYBLOCK),
            ..opts.clone()
        };
        grass_wall(&mut sky, 100.0, &mut Rng(42), &sky_opts);
        assert_eq!(sky.tiles, before, "skyblock skips the pass");
    }

    /// F489 c3409: `WorldGen.cs:19803` reads
    /// `SecretSeed.Variations.noSpiders` (`WorldGen.cs:305-315`):
    /// `noSpiderCaves.Enabled && !manySpiderCaves.Enabled`. A lone
    /// `NO_SPIDER_CAVES` disables the Don't Starve spider wall (62);
    /// `MANY_SPIDER_CAVES` re-enables it, independent of the secret-seed
    /// count (the old `activeSecretSeedCount < 4` predicate let 4+ seeds fire
    /// and ignored `MANY_SPIDER_CAVES`).
    #[test]
    fn f489_no_spiders_gates_the_spider_wall() {
        let run = |micro: u64, seed: u64| -> usize {
            let opts = GenOptions {
                width: 512,
                height: 512,
                seed: 42,
                flags: SeedFlags::from(SeedFlags::DONT_STARVE),
                micro_flags: MicroSeedFlags::from(micro),
                ..Default::default()
            };
            let mut w = wall_world(200, 120);
            grass_wall(&mut w, 100.0, &mut Rng(seed), &opts);
            w.tiles.iter().filter(|t| t.wall == WALL_SPIDER_UNSAFE).count()
        };
        for seed in 1..=20 {
            assert_eq!(
                run(MicroSeedFlags::NO_SPIDER_CAVES, seed),
                0,
                "noSpiders: the 62 spider wall arm is off (seed {seed})"
            );
        }
        assert!(
            (1..=20).any(|s| run(
                MicroSeedFlags::NO_SPIDER_CAVES | MicroSeedFlags::MANY_SPIDER_CAVES,
                s
            ) > 0),
            "manySpiderCaves re-enables the 62 wall"
        );
        assert!(
            (1..=20).any(|s| run(MicroSeedFlags::MANY_SPIDER_CAVES, s) > 0),
            "manySpiderCaves without noSpiderCaves keeps the 62 wall"
        );
    }
}

// --- W4-g38 C1: the Place Fallen Log pass ------------------------------------

/// `WorldGen.SolidTile2(int, int)` (`WorldGen.cs:71253-71267`) тАФ the
/// `Place3x2` floor test: active + `tileSolid` + (platform half-brick/top-
/// slope exemption OR slope 0) + not half-brick + not inactive. Null reads
/// solid; out-of-bounds reads false (the C# catch).
fn solid_tile2(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    t.active()
        && TILE_SOLID.has(t.kind)
        && ((td::SET_PLATFORMS.has(t.kind) && (t.half_brick() || t.top_slope()))
            || t.slope() == 0)
        && !t.half_brick()
        && !t.inactive()
}

/// `WorldGen.Place3x2` (`WorldGen.cs:52604-52734`), the type-488 path the
/// fallen-log placement runs тАФ no RNG: the 5-tile bounds guard, the 3├Ч2
/// clear scan (`y-1..y+1` тАФ the `14/25` picnic one-row arm never fires for
/// 488), the campfire liquid veto (dead for 488), the default-case floor
/// (`SolidTile2` under every column; the 186/187 piles veto and the 26
/// boulder veto are dead kinds here), then the row-major frame write
/// (`frameX = 54*style + dx*18`, `frameY = dy*18`). The 88 chest ledger and
/// the 582/619 solid-top arm are other kinds' paths.
fn place_3x2(world: &mut World, x: i32, y: i32, kind: u16, style: i32) {
    if x < 5 || x > world.width - 5 || y < 5 || y > world.height - 5 {
        return;
    }
    let mut ok = true;
    for i in (x - 1)..(x + 2) {
        for j in (y - 1)..(y + 1) {
            if let Some(t) = world.tile(i, j) {
                if t.active() {
                    ok = false;
                }
                // `TileID.Sets.Campfires[488]` is false тАФ the liquid veto
                // never fires for this kind (`:52634-52637`).
            }
        }
        if !solid_tile2(world, i, y + 1) {
            ok = false;
        }
    }
    if !ok {
        return;
    }
    let num2 = (54 * style) as i16;
    let write = |world: &mut World, x: i32, y: i32, frame_x: i16, frame_y: i16| {
        if let Some(t) = world.tile_mut(x, y) {
            t.flags |= FLAG_ACTIVE;
            t.kind = kind;
            t.frame_x = frame_x;
            t.frame_y = frame_y;
        }
    };
    // The 3├Ч2 write (`:52709-52732`), C# row-major order.
    write(world, x - 1, y - 1, num2, 0);
    write(world, x, y - 1, num2 + 18, 0);
    write(world, x + 1, y - 1, num2 + 36, 0);
    write(world, x - 1, y, num2, 18);
    write(world, x, y, num2 + 18, 18);
    write(world, x + 1, y, num2 + 36, 18);
}

/// `WorldGen.PlaceTile(i, j, 488)` (`WorldGen.cs:59939-60892`), the slice
/// the fallen-log pass runs: the gen-time existing-log veto (`:59942`),
/// the empty/non-solid entry (`:59970` тАФ `Main.tileSolid[488]` is false,
/// so the entry always passes), the inactive-cell `Clear(Tile|TilePaint|
/// Slope)` (`:60070-60073`), the active-cell `ResetsHalfBrickPlacementAttempt`
/// arm (`:60074-60079`, c3410), the `Place3x2` dispatch (`:60485-60488`), and
/// the post-dispatch success flag (`:60852-60859`). The `SquareTileFrame`
/// re-frame rides the port's post-pipeline seam (the d106 convention).
/// Returns the C# `result` тАФ whether the centre cell ended active.
fn place_tile_fallen_log(world: &mut World, x: i32, y: i32) -> bool {
    // `:59942`: during generation an existing fallen log blocks placement.
    if world
        .tile(x, y)
        .is_some_and(|t| t.active() && t.kind == 488)
    {
        return false;
    }
    let Some(t) = world.tile(x, y).copied() else {
        return false;
    };
    // `:59970` entry: `Collision.EmptyTile || !tileSolid[488]` тАФ 488 is not
    // in `Main.tileSolid`, so the second disjunct always admits. The
    // torch/flower/moss/Abigail special arms are other kinds' paths.
    // `:60070-60073`: an inactive cell clears tile + paint/coating + slope
    // (wall, liquid and wiring survive).
    if !t.active() {
        if let Some(c) = world.tile_mut(x, y) {
            c.kind = 0;
            c.flags &= !FLAG_ACTIVE;
            c.frame_x = 0;
            c.frame_y = 0;
            c.set_paint(0);
            c.flags &= !crate::tile::FLAG_FULLBRIGHT;
            c.set_slope(0);
            c.flags &= !FLAG_HALF_BRICK;
        }
        world.set_invisible_block(x, y, false);
    } else if td::SET_RESETS_HALF_BRICK_PLACEMENT_ATTEMPT.has(488)
        && !world
            .frame_important
            .get(t.kind as usize)
            .copied()
            .unwrap_or(false)
    {
        // `:60074-60079`: `else if (TileID.Sets.ResetsHalfBrickPlacementAttempt[num]
        // && (!tile.active() || !Main.tileFrameImportant[tile.type]))` —
        // inside the else arm `tile.active()` is true, so the condition is
        // `ResetsHalfBrickPlacementAttempt[488] && !tileFrameImportant[t.kind]`.
        // 488 is default-true in the set (`TileID.cs:181`, not in its
        // exception list) and the reset runs BEFORE `Place3x2`, so it clears
        // the half-brick + both frame fields on an active target cell.
        if let Some(c) = world.tile_mut(x, y) {
            c.flags &= !FLAG_HALF_BRICK;
            c.frame_y = 0;
            c.frame_x = 0;
        }
    }
    place_3x2(world, x, y, 488, 0);
    // `:60852-60859`: `result = tile.active()` тАФ `TruncatesWalls[488]` is
    // false, the sound/dust arms are mute-irrelevant at gen time.
    world.tile(x, y).is_some_and(|t| t.active())
}

/// `Main.tileDungeon` (`Main.cs:7992-7997`) тАФ the six dungeon brick kinds
/// the fallen-log neighbourhood veto reads.
const TILE_DUNGEON: [u16; 6] = [41, 43, 44, 677, 678, 679];

#[cfg(test)]
mod dye_tests {
    use super::*;
    use crate::tiledata::TILE_COUNT;

    /// A grass-2 surface row at `ground` with air above, dirt below.
    fn grass_world(width: i32, height: i32, ground: i32) -> World {
        let mut w = World::new("dye".into(), width, height);
        w.frame_important = vec![false; TILE_COUNT];
        for x in 0..width {
            for y in ground..height {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind: if y == ground { 2 } else { 1 },
                    flags: FLAG_ACTIVE,
                    ..Default::default()
                };
            }
        }
        w
    }

    /// W4-g38 C8: the pass plants dye on the surface band, the budget
    /// loops run without panic on a small live world, and the
    /// denyAllGeneration gate + the degenerate-size guard skip without
    /// draws.
    #[test]
    fn w4_g38_c8_pass_plants_and_gates() {
        // 400×400 clears the size guards; the grass row is 160, so the
        // surface line sits just below it (161) — the `plantDye` surface arm
        // is `y < worldSurface`, and the drawn y must land ON the grass row
        // for the plant to take the cell above it.
        let mut w = grass_world(400, 400, 160);
        pass_dye_plants(&mut w, 161.0, 220.0, false, &mut Rng(4));
        let dye = w.tiles.iter().filter(|t| t.active() && t.kind == 227).count();
        assert!(dye > 0, "the 400-wide world plants dye");
        // The skyblock gate now rides the pipeline adapter. Repointed
        // witness: assert the gate, skip as the adapter does, keep the
        // no-tiles / no-draws assertions.
        let mut w = grass_world(400, 400, 160);
        let before = w.tiles.clone();
        let mut opts = GenOptions::default();
        opts.flags.insert(SeedFlags::SKYBLOCK);
        let mut rng = Rng(4);
        let denied = super::super::pipeline::skyblock_deny_all_generation(&opts);
        assert!(denied);
        if !denied {
            pass_dye_plants(&mut w, 150.0, 220.0, false, &mut rng);
        }
        assert_eq!(w.tiles, before);
        assert_eq!(rng.next_u32(), Rng(4).next_u32(), "no draw");
        // The degenerate-size guard: a 120-wide world skips draw-free.
        let mut w = grass_world(120, 120, 60);
        let before = w.tiles.clone();
        let mut rng = Rng(4);
        pass_dye_plants(&mut w, 50.0, 70.0, false, &mut rng);
        assert_eq!(w.tiles, before);
        assert_eq!(rng.next_u32(), Rng(4).next_u32(), "no draw");
    }
}

#[cfg(test)]
mod fallen_log_tests {
    use super::*;
    use crate::tiledata::TILE_COUNT;

    /// A flat dirt-2 ground row with air above тАФ the fallen-log seat the
    /// C# scan finds (`:18766`'s three-column dirt test).
    fn seat_world() -> World {
        let mut w = World::new("log".into(), 64, 64);
        w.frame_important = vec![false; TILE_COUNT];
        w.frame_important[488] = true;
        for x in 0..64 {
            let i = w.index(x, 30);
            w.tiles[i] = Tile {
                kind: 2,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
        }
        w
    }

    /// W4-g38 C1: `Place3x2`'s type-488 path тАФ the 3├Ч2 frame write
    /// (`WorldGen.cs:52709-52732`): frameX = dx*18, frameY = dy*18, the
    /// floor `SolidTile2` under every column, the clear-body veto.
    #[test]
    fn w4_g38_c1_place_3x2_writes_the_log_frames_on_a_solid_floor() {
        let mut w = seat_world();
        place_3x2(&mut w, 30, 29, 488, 0);
        // The six cells: rows y-1/y, columns x-1..x+1.
        for (dx, dy) in [(-1i32, -1i32), (0, -1), (1, -1), (-1, 0), (0, 0), (1, 0)] {
            let t = w.tile(30 + dx, 29 + dy).unwrap();
            assert!(t.active(), "cell ({dx},{dy})");
            assert_eq!(t.kind, 488);
            assert_eq!(t.frame_x, ((dx + 1) * 18) as i16);
            assert_eq!(t.frame_y, ((dy + 1) * 18) as i16);
        }
        // An occupied body cell vetoes the whole write.
        let mut w2 = seat_world();
        let i = w2.index(30, 28);
        w2.tiles[i] = Tile { kind: 1, flags: FLAG_ACTIVE, ..Default::default() };
        place_3x2(&mut w2, 30, 29, 488, 0);
        assert!(!w2.tile(30, 29).unwrap().active());
        // A missing floor column vetoes too (`SolidTile2`, `:52656`).
        let mut w3 = seat_world();
        let i = w3.index(31, 30);
        w3.tiles[i] = Tile::default();
        place_3x2(&mut w3, 30, 29, 488, 0);
        assert!(!w3.tile(30, 29).unwrap().active());
        // The 5-tile bounds guard (`:52606`).
        let mut w4 = seat_world();
        place_3x2(&mut w4, 3, 29, 488, 0);
        assert!(!w4.tile(3, 29).unwrap().active());
    }

    /// W4-g38 C1: `PlaceTile(488)`'s gen-time slice тАФ the existing-log veto
    /// (`WorldGen.cs:59942`) and the success flag (`:60852-60859`).
    #[test]
    fn w4_g38_c1_place_tile_fallen_log_vetoes_an_existing_log() {
        let mut w = seat_world();
        assert!(place_tile_fallen_log(&mut w, 30, 29));
        assert!(w.tile(30, 29).is_some_and(|t| t.active() && t.kind == 488));
        // A second placement on the same centre is refused, world unchanged.
        let before = w.tiles.clone();
        assert!(!place_tile_fallen_log(&mut w, 30, 29));
        assert_eq!(w.tiles, before);
    }

    /// c3410 (`a19-208`): `PlaceTile(488)`'s active-cell arm
    /// (`WorldGen.cs:60074-60079`):
    /// `else if (TileID.Sets.ResetsHalfBrickPlacementAttempt[num] &&
    /// (!tile.active() || !Main.tileFrameImportant[tile.type])) {
    /// tile.halfBrick(false); tile.frameY = 0; tile.frameX = 0; }`.
    /// 488 is default-true in `ResetsHalfBrickPlacementAttempt`
    /// (`TileID.cs:181`, not in its exception list), so an ACTIVE,
    /// non-frame-important target cell loses its half-brick + frames before
    /// `Place3x2`; a frame-important target keeps them.
    #[test]
    fn c3410_place_tile_fallen_log_resets_half_brick_on_an_active_target() {
        // An active, non-frame-important target with a stale half-brick and
        // frames. `Place3x2` vetoes on the active target cell itself
        // (`WorldGen.cs:52630-52633`), so the log never lands and the reset is
        // the observable write (the pass result reads the still-active cell,
        // `:60852-60859`).
        let mut w = seat_world();
        let i = w.index(30, 29);
        w.tiles[i] = Tile {
            kind: 2,
            flags: FLAG_ACTIVE | FLAG_HALF_BRICK,
            frame_x: 44,
            frame_y: 66,
            ..Default::default()
        };
        assert!(place_tile_fallen_log(&mut w, 30, 29), "the cell stays active");
        let t = w.tile(30, 29).unwrap();
        assert_eq!(t.kind, 2, "the vetoed Place3x2 leaves the kind");
        assert!(!t.half_brick(), "the half-brick reset (`:60076`)");
        assert_eq!((t.frame_x, t.frame_y), (0, 0), "frameX/frameY reset (`:60077-60078`)");

        // A frame-important active target (`Main.tileFrameImportant[kind]`)
        // does NOT take the reset arm.
        let mut w = seat_world();
        w.frame_important[10] = true;
        let i = w.index(30, 29);
        w.tiles[i] = Tile {
            kind: 10,
            flags: FLAG_ACTIVE | FLAG_HALF_BRICK,
            frame_x: 44,
            frame_y: 66,
            ..Default::default()
        };
        assert!(place_tile_fallen_log(&mut w, 30, 29), "the cell stays active");
        let t = w.tile(30, 29).unwrap();
        assert_eq!(t.kind, 10);
        assert!(t.half_brick(), "a frame-important target keeps its half-brick");
        assert_eq!((t.frame_x, t.frame_y), (44, 66), "and its frames");

        // The inactive-cell arm still clears and places the log as before.
        let mut w = seat_world();
        let i = w.index(30, 29);
        w.tiles[i] = Tile {
            flags: FLAG_HALF_BRICK,
            frame_x: 44,
            frame_y: 66,
            ..Default::default()
        };
        assert!(place_tile_fallen_log(&mut w, 30, 29));
        let t = w.tile(30, 29).unwrap();
        assert_eq!(t.kind, 488);
        assert!(!t.half_brick(), "the Clear arm drops the half-brick");
        assert_eq!((t.frame_x, t.frame_y), (18, 18), "the 3x2 centre frames");
    }

    /// W4-g38 C1: the pass gates тАФ skyblock's `denySomeGeneration`
    /// (`WorldGen.cs:3086-3100`) and the noSurface skip (`:18651`); the
    /// sub-vanilla width guard draws only the count roll.
    #[test]
    fn w4_g38_c1_the_pass_gates_skip_without_tile_writes() {
        let layers = Layers {
            avg_surface: 30.0,
            world_surface: 30.0,
            rock_layer: 50.0,
            hell_top: 60,
            surface_low: 30.0,
            surface_high: 30.0,
            rock_low: 46.0,
            rock_high: 52.0,
        };
        // Repointed to the one surviving (d104) pass body. g38's opts gate
        // now rides the pipeline adapter, so the witness mirrors the
        // adapter: assert the gate, skip when denied, copy opts onto the
        // world as `run` does, then call the canonical body.
        let mut sky = GenOptions::default();
        sky.flags.insert(SeedFlags::SKYBLOCK);
        assert!(super::super::skyblock::deny_some_generation(sky.flags, sky.micro_flags));
        let mut w = seat_world();
        let before = w.tiles.clone();
        let mut anchor = None;
        let mut rng_denied = Rng(7);
        if !super::super::pipeline::skyblock_deny_some_generation(&sky) {
            pass_place_fallen_log(
                &mut w,
                layers.world_surface,
                sky.flags.contains(SeedFlags::NOT_THE_BEES),
                &mut anchor,
                &mut rng_denied,
            );
        }
        assert_eq!(w.tiles, before);
        assert_eq!(anchor, None);
        assert_eq!(rng_denied.next_u32(), Rng(7).next_u32(), "no draw");
        sky.micro_flags.insert(MicroSeedFlags::EXTRA_LIVING_TREES);
        assert!(!super::super::skyblock::deny_some_generation(sky.flags, sky.micro_flags));
        w.seeds = sky.flags;
        w.micro_seeds = sky.micro_flags;
        let mut rng_admitted = Rng(7);
        pass_place_fallen_log(
            &mut w,
            layers.world_surface,
            sky.flags.contains(SeedFlags::NOT_THE_BEES),
            &mut anchor,
            &mut rng_admitted,
        );
        assert_eq!(w.tiles, before);
        let mut admitted_count = Rng(7);
        let _ = admitted_count.range(-1, 2);
        assert_eq!(
            rng_admitted.next_u32(),
            admitted_count.next_u32(),
            "width guard: only the count roll is consumed"
        );
        // noSurface skips the log loop (`:18651`).
        let mut nos = GenOptions::default();
        nos.micro_flags.insert(MicroSeedFlags::NO_SURFACE);
        w.seeds = nos.flags;
        w.micro_seeds = nos.micro_flags;
        let mut rng_nos = Rng(7);
        pass_place_fallen_log(
            &mut w,
            layers.world_surface,
            false,
            &mut anchor,
            &mut rng_nos,
        );
        assert_eq!(w.tiles, before);
        assert_eq!(rng_nos.next_u32(), Rng(7).next_u32(), "no draw");
        // The 64-wide world: C# rolls the count (`Next(-1, 2)`, `:18655`)
        // before the loop, so the port consumes that one draw and then skips
        // the loop (whose column band would throw).
        let classic = GenOptions::default();
        w.seeds = classic.flags;
        w.micro_seeds = classic.micro_flags;
        let mut rng_b = Rng(7);
        pass_place_fallen_log(
            &mut w,
            layers.world_surface,
            false,
            &mut anchor,
            &mut rng_b,
        );
        assert_eq!(w.tiles, before);
        let mut count_only = Rng(7);
        let _ = count_only.range(-1, 2);
        assert_eq!(rng_b.next_u32(), count_only.next_u32(), "count roll only");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// W4-d104 pass 31: the first-surface dirt takes grass; with the
    /// LIVE `repeat: true` call (research/86 ┬з6.1) the recursion carries
    /// the grass DOWN the open-flanked column until the surface rule
    /// (`j >= worldSurface && dirt == 0`, `:75994`) refuses at row 100.
    /// (Stale-by-design re-derivation: the pre-fix `repeat: false` port
    /// grassed only row 60 and left row 70 dirt тАФ the faithful recursion
    /// grasses rows 60..99.) Two runs are byte-equal (a == b тАФ the
    /// classic arm draws no RNG).
    #[test]
    fn w4_d104_31_the_surface_dirt_takes_grass() {
        let build = || {
            let mut w = World::new("sg".into(), 300, 200);
            // A dirt column at x=150: the surface cell at row 60 (open
            // sky above), the column runs down past worldSurface 100.
            for y in 60..200 {
                let i = w.index(150, y);
                w.tiles[i].kind = 0;
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
            w
        };
        let mut a = build();
        let mut b = build();
        pass_spreading_grass(&mut a, 100.0, 90.0, -1, -1);
        pass_spreading_grass(&mut b, 100.0, 90.0, -1, -1);
        assert_eq!(a.tiles, b.tiles, "a == b: the classic arm replays");
        assert_eq!(a.tile(150, 60).unwrap().kind, 2, "the first dirt takes grass");
        assert_eq!(
            a.tile(150, 70).unwrap().kind,
            2,
            "the recursion grasses down the open-flanked column"
        );
        assert_eq!(
            a.tile(150, 99).unwrap().kind,
            2,
            "the last above-surface cell grasses"
        );
        assert_eq!(
            a.tile(150, 100).unwrap().kind,
            0,
            "the surface rule refuses at worldSurface"
        );
    }

    /// W4-d104 pass 31: the ┬▒3 flavour scan retypes an exposed stone to
    /// the neighbouring snow (147), and the sand latch wins over it.
    #[test]
    fn w4_d104_31_the_stone_takes_the_biome_flavour() {
        let mut w = World::new("sg".into(), 300, 200);
        // An exposed stone at (150, 60) with snow two cells away.
        let i = w.index(150, 60);
        w.tiles[i].kind = 1;
        w.tiles[i].flags |= FLAG_ACTIVE;
        let i = w.index(152, 60);
        w.tiles[i].kind = 147;
        w.tiles[i].flags |= FLAG_ACTIVE;
        pass_spreading_grass(&mut w, 100.0, 90.0, -1, -1);
        assert_eq!(w.tile(150, 60).unwrap().kind, 147, "the snow flavour wins");
        // The sand latch: a sand cell in the box overrides the snow.
        let i = w.index(148, 60);
        w.tiles[i].kind = 53;
        w.tiles[i].flags |= FLAG_ACTIVE;
        let i = w.index(150, 60);
        w.tiles[i].kind = 1;
        pass_spreading_grass(&mut w, 100.0, 90.0, -1, -1);
        assert_eq!(w.tile(150, 60).unwrap().kind, 53, "the sand latch wins");
    }

    /// W4-d104 pass 31 fix (research/86 ┬з6.1): the LIVE `:18463` call
    /// takes the default `repeat: true` тАФ the grass spreads along the
    /// whole first-surface dirt run (the 3├Ч3 recursion), not just the
    /// seed cell. The covered dirt (row 70 under the grassed column)
    /// stays: the recursion's enclosure scan refuses a buried cell.
    #[test]
    fn w4_d104_31_the_grass_spread_recurses() {
        let build = || {
            let mut w = World::new("sg".into(), 300, 200);
            // A horizontal dirt shelf at row 60, columns 100..200, open
            // sky above тАФ every cell is a "first surface" candidate, but
            // only the leftmost fires the call; the recursion must carry
            // the grass to the far end.
            for x in 100..200 {
                let i = w.index(x, 60);
                w.tiles[i].kind = 0;
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
            w
        };
        let mut a = build();
        let mut b = build();
        pass_spreading_grass(&mut a, 100.0, 90.0, -1, -1);
        pass_spreading_grass(&mut b, 100.0, 90.0, -1, -1);
        assert_eq!(a.tiles, b.tiles, "a == b: the recursive arm replays");
        for x in 100..200 {
            assert_eq!(
                a.tile(x, 60).unwrap().kind,
                2,
                "the recursion grassed the whole shelf (x={x})"
            );
        }
    }

    /// W4-d104 pass 31 fix: the recursion's `grassSpread < 1000` cap
    /// (`:76073`) bounds DEPTH (the counter increments before the call,
    /// decrements after) тАФ a linear shelf recurses one deeper per cell,
    /// so the walk from the first seed saturates near depth 1000; the
    /// outer column loop then RE-SEEDS the next un-grassed first-surface
    /// dirt with a fresh `grassSpread = 0` (`:18462`), exactly like the
    /// C#. The shelf grasses end-to-end either way.
    #[test]
    fn w4_d104_31_the_long_shelf_grasses_past_the_depth_cap() {
        let mut w = World::new("sg".into(), 1200, 200);
        // A 1100-cell dirt shelf at row 60 (columns 50..1150), open sky
        // above тАФ deeper than the 1000 cap counts, but the counter
        // decrements on unwind so the walk never saturates.
        for x in 50..1150 {
            let i = w.index(x, 60);
            w.tiles[i].kind = 0;
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        pass_spreading_grass(&mut w, 100.0, 90.0, -1, -1);
        for x in 50..1150 {
            assert_eq!(w.tile(x, 60).unwrap().kind, 2, "the long shelf grassed (x={x})");
        }
    }

    /// W4-d104 pass 32: the ore patch drops a vein into the grass floor
    /// and the stone patch retypes the blob тАФ two same-stream runs replay
    /// byte-equal (a == b).
    #[test]
    fn w4_d104_32_the_patches_place_and_replay() {
        let build = || {
            let mut w = World::new("so".into(), 4200, 1200);
            // A grass surface at row 300 with the dirt wall body below
            // (the patch's ┬▒10├Ч+7..+30 scan needs walls).
            for x in 0..w.width {
                for y in 300..1200 {
                    let i = w.index(x, y);
                    w.tiles[i].kind = if y == 300 { 2 } else { 0 };
                    w.tiles[i].flags |= FLAG_ACTIVE;
                    if y > 302 {
                        w.tiles[i].wall = 2;
                    }
                }
            }
            w.world_surface = 325.0;
            w
        };
        let mut a = build();
        let mut b = build();
        let mut pa = Vec::new();
        let mut pb = Vec::new();
        pass_surface_ore_and_stone(&mut a, 300.0, 325.0, 325.0, 7, 166, &mut pa, &mut crate::worldgen::noise::Rng(42));
        pass_surface_ore_and_stone(&mut b, 300.0, 325.0, 325.0, 7, 166, &mut pb, &mut crate::worldgen::noise::Rng(42));
        assert_eq!(a.tiles, b.tiles, "a == b: the pass stream replays");
        assert_eq!(pa, pb, "the ore-patch ledger replays");
        assert!(
            a.tiles.iter().any(|t| t.active() && (t.kind == 7 || t.kind == 166)),
            "an ore vein landed"
        );
    }

    /// W4-d104 pass 33: the log lands on the grass triplet and two
    /// same-stream runs replay byte-equal (a == b).
    #[test]
    fn w4_d104_33_the_fallen_log_places_and_replays() {
        let build = || {
            let mut w = World::new("fl".into(), 4200, 1200);
            for x in 0..w.width {
                for y in 300..1200 {
                    let i = w.index(x, y);
                    w.tiles[i].kind = if y == 300 { 2 } else { 0 };
                    w.tiles[i].flags |= FLAG_ACTIVE;
                    if y > 302 {
                        w.tiles[i].wall = 2;
                    }
                }
            }
            w.world_surface = 325.0;
            w
        };
        let mut a = build();
        let mut b = build();
        let mut la = None;
        let mut lb = None;
        pass_place_fallen_log(&mut a, 325.0, false, &mut la, &mut crate::worldgen::noise::Rng(42));
        pass_place_fallen_log(&mut b, 325.0, false, &mut lb, &mut crate::worldgen::noise::Rng(42));
        assert_eq!(a.tiles, b.tiles, "a == b: the pass stream replays");
        assert_eq!(la, lb, "the log anchor replays");
        assert!(
            a.tiles.iter().any(|t| t.active() && t.kind == 488),
            "a fallen log landed"
        );
    }
}

#[cfg(test)]
mod a06_0017_tests {
    use super::*;

    /// A06-0017 / `WorldGen.cs:60530-60534` (`PlaceTile` case 235):
    /// `TeleporterGenerator.PlaceTeleporter` (`TeleporterGenerator.cs:255`)
    /// routes 235 through `Place3x1` — three active cells with frameX
    /// 0/18/36 and frameY 0 — then `SquareTileFrame`. The pre-fix port wrote
    /// only the centre cell, leaving a broken 1/3 teleporter that `Check3x1`
    /// (`WorldGen.cs:49602-49652`) rejects.
    #[test]
    fn a06_0017_teleporter_place_tile_235_lays_full_3x1() {
        // 481 (cracked brick) is `TILE_SOLID` but outside
        // `SET_CAN_BE_CLEARED_DURING_GENERATION`, so the SmoothWorld repair
        // blocks leave this seat floor untouched (dirt/stone would not).
        let floor_kind = 481u16;
        let mut w = World::new("tp235".into(), 800, 400);
        w.seeds = SeedFlags::from(SeedFlags::SKYBLOCK);
        w.micro_seeds = MicroSeedFlags::from(MicroSeedFlags::ADD_TELEPORTERS);
        w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        w.frame_important[235] = true;
        for x in 370..=430 {
            let i = w.index(x, 120);
            w.tiles[i].kind = floor_kind;
            w.tiles[i].flags = FLAG_ACTIVE;
        }
        let mut rng = Rng::from_seed(3);
        pass_smooth_world(&mut w, &mut rng);

        let mut cells: Vec<(i32, i32, Tile)> = Vec::new();
        for y in 0..w.height {
            for x in 0..w.width {
                let t = *w.tile(x, y).unwrap();
                if t.active() && t.kind == 235 {
                    cells.push((x, y, t));
                }
            }
        }
        assert!(
            cells.len() >= 3,
            "the teleporter pass placed at least one teleporter (got {} cells)",
            cells.len()
        );
        assert_eq!(cells.len() % 3, 0, "every teleporter is a 3-cell object");
        let mut lefts: Vec<(i32, i32)> = cells
            .iter()
            .filter(|(_, _, t)| t.frame_x == 0 && t.frame_y == 0)
            .map(|(x, y, _)| (*x, *y))
            .collect();
        lefts.sort();
        assert!(!lefts.is_empty(), "each teleporter has a frameX=0 left cell");
        assert_eq!(
            lefts.len() * 3,
            cells.len(),
            "every 235 cell belongs to a frameX=0 triplet"
        );
        for (lx, y) in lefts {
            assert!(lx >= 379, "left cell comes from a valid generator seat ({lx})");
            for (col, fx) in [(lx, 0i16), (lx + 1, 18), (lx + 2, 36)] {
                let t = *w.tile(col, y).unwrap();
                assert!(
                    t.active() && t.kind == 235 && t.frame_x == fx && t.frame_y == 0,
                    "3x1 cell ({col},{y}) must be active 235 frameX {fx} frameY 0; got active={} kind={} frameX={} frameY={}",
                    t.active(),
                    t.kind,
                    t.frame_x,
                    t.frame_y
                );
            }
        }
    }
}

#[cfg(test)]
mod d105_tests {
    use super::*;

    /// A flat grass world: grass row `surface`, dirt below, air above;
    /// `frame_important` sized so the reframe seam keeps stored frames.
    fn grass_world(width: i32, height: i32, surface: i32) -> World {
        let mut w = World::new("sf".into(), width, height);
        w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        w.frame_important[27] = true;
        for x in 0..width {
            for y in surface..height {
                let i = w.index(x, y);
                w.tiles[i].kind = if y == surface { TILE_GRASS } else { 0 };
                w.tiles[i].flags |= FLAG_ACTIVE;
            }
        }
        w
    }

    /// `PlaceSunflower` (`WorldGen.cs:54176-54226`): the 2├Ч4 write on a
    /// grass floor тАФ the top two rows share the style, the bottom two roll
    /// per cell; eight cells, all type 27, frameY 0/18/36/54.
    #[test]
    fn place_sunflower_writes_the_2x4_frames() {
        let mut w = grass_world(100, 100, 50);
        let mut rng = Rng::from_seed(3);
        place_sunflower(&mut w, 40, 49, 80.0, &mut rng);
        let count = w
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == 27)
            .count();
        assert_eq!(count, 8, "the 2x4 sunflower");
        // The top two rows (y 46/47) share one style column pair; the
        // frameX values are k*18 + style*36.
        let top_left = w.tile(40, 46).unwrap().frame_x;
        let top_right = w.tile(41, 46).unwrap().frame_x;
        assert_eq!(top_right - top_left, 18, "the column offset");
        assert_eq!(w.tile(40, 47).unwrap().frame_x, top_left);
        assert_eq!(w.tile(41, 47).unwrap().frame_x, top_right);
        assert!(top_left % 36 == 0, "the style multiple");
        for (dy, fy) in [(0, 0), (1, 18), (2, 36), (3, 54)] {
            assert_eq!(w.tile(40, 46 + dy).unwrap().frame_y, fy);
        }
        // C# `:54209-54218`: one shared `Next(3)` style for the top rows
        // (l <= -2) plus one `Next(3)` per cell in column-major order — 9
        // draws total. The bottom two rows (y 48/49) keep the per-cell roll.
        let mut replay = Rng::from_seed(3);
        let shared = replay.range(0, 3);
        for k in 0..2 {
            for l in -3..1 {
                let roll = replay.range(0, 3);
                let style = if l <= -2 { shared } else { roll };
                let fx = w.tile(40 + k, 49 + l).unwrap().frame_x;
                assert_eq!(
                    fx,
                    (k * 18 + style * 36) as i16,
                    "cell k={k} l={l} frameX"
                );
            }
        }
        assert_eq!(rng.0, replay.0, "PlaceSunflower draws exactly 9 Next(3)");
    }

    /// The floor gate (`:54200-54203`): a stone floor refuses тАФ no write,
    /// no draw.
    #[test]
    fn place_sunflower_refuses_a_stone_floor() {
        let mut w = grass_world(100, 100, 50);
        let i = w.index(40, 50);
        w.tiles[i].kind = 1;
        let mut rng = Rng::from_seed(3);
        let mut replay = Rng::from_seed(3);
        place_sunflower(&mut w, 40, 49, 80.0, &mut rng);
        assert!(!w.tiles.iter().any(|t| t.active() && t.kind == 27));
        assert_eq!(rng.next_u32(), replay.next_u32(), "no draw on refusal");
    }

    /// The wall gate (`:54191-54194`): a wall in the clear box refuses.
    #[test]
    fn place_sunflower_refuses_a_walled_box() {
        let mut w = grass_world(100, 100, 50);
        let i = w.index(41, 47);
        w.tiles[i].wall = 2;
        let mut rng = Rng::from_seed(3);
        place_sunflower(&mut w, 40, 49, 80.0, &mut rng);
        assert!(!w.tiles.iter().any(|t| t.active() && t.kind == 27));
    }

    /// The surface gate (`:54178-54181`): below `worldSurface - 1` refuses
    /// on a classic world.
    #[test]
    fn place_sunflower_refuses_below_the_surface_line() {
        let mut w = grass_world(100, 100, 50);
        let mut rng = Rng::from_seed(3);
        place_sunflower(&mut w, 40, 49, 40.0, &mut rng);
        assert!(!w.tiles.iter().any(|t| t.active() && t.kind == 27));
    }

    /// A1-4: the `PlaceTile` liquid gate reads ONE anchor cell `(x, y)` — a
    /// liquid only in the second sunflower column (`x + 1`) does not refuse;
    /// liquid in the anchor column does (no write, no draw).
    #[test]
    fn place_sunflower_liquid_gate_reads_one_cell() {
        // Liquid only in the right column: the anchor is dry, so it places.
        let mut w = grass_world(100, 100, 50);
        let right = w.index(41, 49);
        w.tiles[right].liquid = 255;
        let mut rng = Rng::from_seed(3);
        place_sunflower(&mut w, 40, 49, 80.0, &mut rng);
        assert!(
            w.tiles.iter().any(|t| t.active() && t.kind == 27),
            "the right-column liquid does not block the dry anchor"
        );
        // Liquid in the anchor column refuses without a draw.
        let mut w = grass_world(100, 100, 50);
        let anchor = w.index(40, 49);
        w.tiles[anchor].liquid = 255;
        let mut rng = Rng::from_seed(3);
        let mut replay = Rng::from_seed(3);
        place_sunflower(&mut w, 40, 49, 80.0, &mut rng);
        assert!(!w.tiles.iter().any(|t| t.active() && t.kind == 27));
        assert_eq!(rng.next_u32(), replay.next_u32(), "no draw on refusal");
    }

    /// The pass (`:20060-20101`): the band attempts plant sunflowers on the
    /// grass tops; the count is `width * 0.002` attempts, each drawing
    /// exactly three band rolls before any placement draw.
    #[test]
    fn the_pass_plants_sunflowers_on_the_grass() {
        let mut w = grass_world(4200, 400, 200);
        let mut rng = Rng::from_seed(9);
        pass_sunflowers(&mut w, 250.0, &mut rng);
        let flowers = w
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == 27)
            .count();
        assert!(flowers > 0, "the sunflowers planted ({flowers})");
        assert_eq!(flowers % 8, 0, "whole 2x4 flowers only");
        // Every flower sits above a grass/hallowed floor.
        for x in 0..w.width {
            for y in 0..w.height {
                if w.tile(x, y).is_some_and(|t| t.active() && t.kind == 27 && t.frame_y == 54) {
                    let floor = w.tile(x, y + 1).unwrap();
                    assert!(floor.active() && (floor.kind == 2 || floor.kind == 109));
                }
            }
        }
    }

    /// `PlantAlch` (`WorldGen.cs:46342-46391`) + `PlaceSuitableHerbHere`
    /// (`:46393-46423`): the herbs land on the grass tops as active tile 82
    /// with the style-0 frame (frameX 0); a density box (`:46365-46384`,
    /// 15 scaled by width/4200) already holding 5 herbs refuses new ones.
    #[test]
    fn the_herbs_pass_plants_daybloom_on_the_grass() {
        // Air above the grass row 300 with world_surface 200: the 9/10
        // surface band (`Next(worldSurface, height - 20)`) and the 1/10
        // anywhere band scan down onto the grass top instead of hitting an
        // already-active cell above it.
        let mut w = grass_world(4200, 1200, 300);
        let mut rng = Rng::from_seed(5);
        pass_herbs(&mut w, 200.0, 600.0, false, &mut rng);
        let herbs: Vec<_> = w
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == 82)
            .collect();
        assert!(!herbs.is_empty(), "the herbs planted");
        // Every herb is an active style-0 daybloom (frameX 0) seated on the
        // row-300 grass top (herb cell 299, floor 300).
        for x in 0..w.width {
            for y in 1..w.height {
                if w.tile(x, y).is_some_and(|t| t.active() && t.kind == 82) {
                    let herb = w.tile(x, y).unwrap();
                    assert_eq!(herb.frame_x, 0, "the herb at {x},{y} is style 0");
                    assert_eq!(y, 299, "the herb lands on the grass top");
                    let floor = w.tile(x, y + 1).unwrap();
                    assert!(floor.active(), "the herb at {x},{y} has a floor");
                }
            }
        }
        // The density cap (`:46365-46384`): five herb types inside the box of
        // a landing refuse the placement. Re-run the same seed with five
        // pre-placed 82 cells in the first plant's box.
        let first = w
            .tiles
            .iter()
            .enumerate()
            .find(|(_, t)| t.active() && t.kind == 82)
            .map(|(i, _)| (i as i32 % w.width, i as i32 / w.width))
            .unwrap()
            .0;
        let mut capped = grass_world(4200, 1200, 300);
        for dy in 0..5 {
            let i = capped.index(first, 300 + dy);
            capped.tiles[i].kind = 82;
            capped.tiles[i].flags &= !FLAG_ACTIVE;
        }
        pass_herbs(&mut capped, 200.0, 600.0, false, &mut Rng::from_seed(5));
        for x in (first - 15).max(0)..=(first + 15).min(capped.width - 1) {
            assert!(
                !capped
                    .tile(x, 299)
                    .is_some_and(|t| t.active() && t.kind == 82),
                "the 5-herb density box at column {x} refuses new herbs"
            );
        }
    }

    /// The soil families (`:46393-46423`): jungle grass тЖТ style 1 (frameX
    /// 18), mud тЖТ style 2 (frameX 36), ash тЖТ style 5 (frameX 90), snow тЖТ
    /// style 6 (frameX 108).
    #[test]
    fn place_suitable_herb_picks_the_soil_style() {
        for (soil, style) in [(60u16, 1i16), (59, 2), (57, 5), (147, 6)] {
            let mut w = grass_world(100, 100, 50);
            let i = w.index(50, 50);
            w.tiles[i].kind = soil;
            place_suitable_herb_here(&mut w, 50, 50);
            let herb = w.tile(50, 49).unwrap();
            assert!(herb.active() && herb.kind == 82, "soil {soil} plants");
            assert_eq!(herb.frame_x, style * 18, "soil {soil} тЖТ style {style}");
        }
    }

    /// The sand style's beach gate (`:46411-46412`): sand inside 380 of
    /// either edge refuses; inland sand plants style 4.
    #[test]
    fn place_suitable_herb_sand_needs_the_inland_band() {
        let mut w = grass_world(1000, 100, 50);
        for x in [100, 500] {
            let i = w.index(x, 50);
            w.tiles[i].kind = 53;
        }
        place_suitable_herb_here(&mut w, 100, 50);
        place_suitable_herb_here(&mut w, 500, 50);
        assert!(!w.tile(100, 49).unwrap().active(), "the beach sand refuses");
        let inland = w.tile(500, 49).unwrap();
        assert!(inland.active() && inland.kind == 82 && inland.frame_x == 72);
    }

    /// `PlaceDye` (`WorldGen.cs:54530-54606`): the grass style 3 needs a
    /// wall-less cell; the write is frameX 34*style, frameY 0.
    #[test]
    fn place_dye_writes_the_style_frame() {
        let mut w = grass_world(200, 200, 100);
        // The cell above the grass at (100, 99): free, no wall, dry.
        place_dye(&mut w, 100, 99, 3);
        let t = w.tile(100, 99).unwrap();
        assert!(t.active() && t.kind == 227);
        assert_eq!(t.frame_x, 34 * 3);
        assert_eq!(t.frame_y, 0);
        // A walled cell refuses style 3 (no draw, no write).
        let i = w.index(110, 99);
        w.tiles[i].wall = 2;
        place_dye(&mut w, 110, 99, 3);
        assert!(!w.tile(110, 99).unwrap().active());
        // Style 0 accepts the wall.
        place_dye(&mut w, 110, 99, 0);
        assert!(w.tile(110, 99).is_some_and(|t| t.active() && t.kind == 227));
    }

    /// The hanging style 7 (`:54537-54547`): a solid ceiling above, free
    /// below тАФ the write lands under the dirt overhang.
    #[test]
    fn place_dye_style_7_hangs_from_a_ceiling() {
        let mut w = grass_world(200, 200, 100);
        // A dirt ceiling at (100, 50), air below.
        let i = w.index(100, 50);
        w.tiles[i].kind = 0;
        w.tiles[i].flags |= FLAG_ACTIVE;
        place_dye(&mut w, 100, 51, 7);
        let t = w.tile(100, 51).unwrap();
        assert!(t.active() && t.kind == 227 && t.frame_x == 34 * 7);
    }

    /// `MatureTheHerbPlants` (`:46189-46216`): the 82 тЖТ 83 maturation and
    /// the blinkroot 36 тЖТ 84 bloom fire on their rolls; a snow style-6
    /// (frameX 108) herb blooms at 1/3.
    #[test]
    fn mature_the_herb_plants_blooms_the_herbs() {
        // Only the target cell (50, 40) is a herb: rock_layer 1000 disables
        // the wild blinkroot arm, so the sweep draws on that one cell only.
        let herb_world = |kind: u16, frame_x: i16| {
            let mut w = grass_world(100, 100, 50);
            let i = w.index(50, 40);
            w.tiles[i].kind = kind;
            w.tiles[i].frame_x = frame_x;
            w.tiles[i].flags |= FLAG_ACTIVE;
            w
        };
        let kind_at = |w: &World| w.tile(50, 40).unwrap().kind;
        // 82 (blinkroot, frameX 36): Next(3)==0 -> 83, then Next(2)==0 -> 84.
        let (mut bloomed, mut unbloomed) = (false, false);
        for seed in 0..40u64 {
            let mut rng = Rng::from_seed(seed);
            let mut w = herb_world(82, 36);
            mature_the_herb_plants(&mut w, 1000.0, &mut rng);
            match kind_at(&w) {
                84 => bloomed = true,
                83 => unbloomed = true,
                _ => {}
            }
            if bloomed && unbloomed {
                break;
            }
        }
        assert!(bloomed, "a seed blooms the blinkroot 36 -> 84");
        assert!(unbloomed, "a seed matures 82 -> 83 without the bloom");
        // 108 (the snow style-6 herb): Next(3)==0 -> 83, then Next(3)==0 -> 84.
        let mut snow_bloom = false;
        for seed in 0..80u64 {
            let mut rng = Rng::from_seed(seed);
            let mut w = herb_world(82, 108);
            mature_the_herb_plants(&mut w, 1000.0, &mut rng);
            if kind_at(&w) == 84 {
                snow_bloom = true;
                break;
            }
        }
        assert!(snow_bloom, "a seed blooms the snow style-6 108 -> 84 at 1/3");
    }

    /// `Place2x2` (`:51859-51952`): the chillet egg's 2├Ч2 write on a solid
    /// floor тАФ frames k*18 / l*18, the clear-box gate.
    #[test]
    fn place_2x2_writes_the_chillet_egg() {
        let mut w = grass_world(200, 200, 100);
        place_2x2(&mut w, 100, 99, 752, 0);
        for k in 0..2 {
            for l in 0..2 {
                let t = w.tile(99 + k, 98 + l).unwrap();
                assert!(t.active() && t.kind == 752);
                assert_eq!(t.frame_x, (k * 18) as i16);
                assert_eq!(t.frame_y, (l * 18) as i16);
            }
        }
        // An occupied box refuses.
        let i = w.index(120, 98);
        w.tiles[i].kind = 1;
        w.tiles[i].flags |= FLAG_ACTIVE;
        place_2x2(&mut w, 120, 99, 752, 0);
        assert!(!w.tile(119, 98).is_some_and(|t| t.kind == 752));
    }

    /// The full pass (`:20143-20156`): dye plants land on the grass, the
    /// herb maturation runs, and the glow tulips / chillet eggs place on
    /// the valid ground.
    #[test]
    fn the_dye_plants_pass_dresses_the_world() {
        let mut w = grass_world(4200, 1200, 300);
        let mut rng = Rng::from_seed(11);
        pass_dye_plants(&mut w, 350.0, 600.0, false, &mut rng);
        let dye = w
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == 227)
            .count();
        assert!(dye > 0, "the dye plants planted ({dye})");
        // Every dye frame is a 34-multiple (the style columns).
        for t in w.tiles.iter().filter(|t| t.active() && t.kind == 227) {
            assert_eq!(t.frame_x % 34, 0, "the dye style frame");
            assert_eq!(t.frame_y, 0);
        }
    }

    /// `IsFitToPlaceFlowerIn` (`WorldGen.cs:58820-58840`, type 3): the flat
    /// grass floor passes; a sloped or stone floor refuses.
    #[test]
    fn is_fit_to_place_flower_checks_the_soil() {
        let mut w = grass_world(100, 100, 50);
        assert!(is_fit_to_place_flower_in(&w, 50, 49, 3));
        // A stone floor refuses.
        let i = w.index(60, 50);
        w.tiles[i].kind = 1;
        assert!(!is_fit_to_place_flower_in(&w, 60, 49, 3));
        // A sloped grass floor refuses.
        let i = w.index(70, 50);
        w.tiles[i].set_slope(1);
        assert!(!is_fit_to_place_flower_in(&w, 70, 49, 3));
    }

    /// The recolour arm (`:20712-20719`): an existing grass tuft (3) takes
    /// the patch style frame and 2/3 becomes a jungle flower (73).
    #[test]
    fn flower_cell_recolours_the_grass_tuft() {
        let mut w = grass_world(200, 200, 100);
        // A grass tuft at (100, 99).
        let i = w.index(100, 99);
        w.tiles[i].kind = 3;
        w.tiles[i].frame_x = 0;
        w.tiles[i].flags |= FLAG_ACTIVE;
        let mut rng = Rng::from_seed(2);
        flower_cell(&mut w, 100, 99, 21, &mut rng);
        let t = w.tile(100, 99).unwrap();
        assert!(t.active());
        assert!(t.kind == 3 || t.kind == 73, "the tuft recolours");
        // The frame is a patch-style multiple of 18 (21..23).
        assert!(t.frame_x >= 21 * 18 && t.frame_x <= 23 * 18);
    }

    /// The full pass (`:20609-20760`): the flower patches dress the grass
    /// surface тАФ the jungle flowers (73) and the recoloured tufts land.
    #[test]
    fn the_flowers_pass_dresses_the_surface() {
        let mut w = grass_world(4200, 1200, 300);
        // Pre-seed some grass tufts so the recolour arm has targets.
        for x in (100..4100).step_by(7) {
            let i = w.index(x, 299);
            w.tiles[i].kind = 3;
            w.tiles[i].frame_x = 0;
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        let mut log = (-1, 0);
        let mut rng = Rng::from_seed(13);
        pass_flowers(&mut w, &mut log, 350.0, 600.0, false, &mut rng);
        let jungle_flowers = w
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == 73)
            .count();
        assert!(jungle_flowers > 0, "the jungle flowers ({jungle_flowers})");
    }

    /// `mushroom_cell` (`WorldGen.cs:20842-20849`): the grass tuft (3) and
    /// sunflower (24) take frameX 144, the glowing mushroom (201) takes
    /// frameX 270; other kinds stay.
    #[test]
    fn mushroom_cell_sets_the_frames() {
        let mut w = grass_world(100, 100, 50);
        for (x, kind, want) in [(40, 3u16, 144i16), (45, 24, 144), (50, 201, 270)] {
            let i = w.index(x, 49);
            w.tiles[i].kind = kind;
            w.tiles[i].frame_x = 0;
            w.tiles[i].flags |= FLAG_ACTIVE;
            mushroom_cell(&mut w, x, 49);
            assert_eq!(w.tile(x, 49).unwrap().frame_x, want, "kind {kind}");
        }
        // A stone cell stays untouched.
        let i = w.index(55, 49);
        w.tiles[i].kind = 1;
        w.tiles[i].frame_x = 18;
        w.tiles[i].flags |= FLAG_ACTIVE;
        mushroom_cell(&mut w, 55, 49);
        assert_eq!(w.tile(55, 49).unwrap().frame_x, 18);
    }

    /// The full pass (`:20761-20858`): the mushroom patches turn the
    /// pre-seeded grass tufts into mushrooms (frameX 144).
    #[test]
    fn the_mushrooms_pass_turns_the_tufts() {
        let mut w = grass_world(4200, 1200, 300);
        for x in (100..4100).step_by(5) {
            let i = w.index(x, 299);
            w.tiles[i].kind = 3;
            w.tiles[i].frame_x = 0;
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        let mut rng = Rng::from_seed(17);
        pass_mushrooms(&mut w, 350.0, 600.0, false, &mut rng);
        let mushrooms = w
            .tiles
            .iter()
            .filter(|t| t.active() && t.kind == 3 && t.frame_x == 144)
            .count();
        assert!(mushrooms > 0, "the mushrooms ({mushrooms})");
    }

    /// A19-198 / c3401: the `SmoothWorld` sweep-1 `else-if`
    /// (`WorldGen.cs:16653-16663`) draws `genRand.Next(2)` for every cell whose
    /// above neighbour is active and whose below neighbour is inactive, BEFORE
    /// the `SolidTile(i, j)` / `SolidTile(i, j - 1)` tests. An all-air world
    /// draws nothing in sweep 1 and 400 sweep-2 `Next(2)` rolls (20 × 20
    /// cells); one active cell above (30, 30) adds exactly one draw.
    #[test]
    fn w4_a19_smooth_world_else_if_draws_next_2_for_the_unsupported_branch() {
        // F240 c3400 witness fix: the active cell is a grass tuft (3), not
        // dirt (0). Dirt is `SolidTile` and in `CanBeClearedDuringGeneration`,
        // so the `:16605-16608` middle kill (`if (SolidTile(i, j) &&
        // !Main.tile[i - 1, j].active() && !Main.tile[i + 1, j].active())
        // KillTile(i, j);`) destroyed it before (30, 30) was visited, making
        // `!Main.tile[30, 29].active()` true and skipping the `:16653` else-if
        // chain without a draw (400, not 401).
        let mut w = World::new("sm".into(), 60, 60);
        let i = w.index(30, 29);
        w.tiles[i].kind = 3;
        w.tiles[i].flags |= FLAG_ACTIVE;
        let mut rng = Rng::from_seed(7);
        pass_smooth_world(&mut w, &mut rng);
        let mut replay = Rng::from_seed(7);
        for _ in 0..401 {
            let _ = replay.range(0, 2);
        }
        assert_eq!(
            rng.0, replay.0,
            "sweep 1's new-branch Next(2) + sweep 2's 400 rolls"
        );
        // The tuft is not solid, so the kill arm leaves it active and (30, 30)
        // reaches the else-if with its above neighbour active.
        assert!(w.tile(30, 29).is_some_and(|t| t.active() && t.kind == 3));
    }

    /// A19-198 / c3401: the `else-if` body (`WorldGen.cs:16655-16662`) sets
    /// the reverse slopes 3/4: `SolidTile(i - 1, j) && !SolidTile(i + 1, j) &&
    /// SolidTile(i - 1, j - 1)` → slope 3; the mirrored right shoulder →
    /// slope 4.
    #[test]
    fn w4_a19_smooth_world_else_if_slopes_the_unsupported_edges() {
        fn put(w: &mut World, x: i32, y: i32, kind: u16) {
            let i = w.index(x, y);
            w.tiles[i].kind = kind;
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        for (left, expected) in [(true, 3u8), (false, 4u8)] {
            let mut found = false;
            for seed in 1u64..=400 {
                let mut w = World::new("sm".into(), 60, 60);
                // Target (30, 29): solid cap (30, 28) above, air (30, 30)
                // below, so the new else-if reaches `SolidTile(i, j) &&
                // SolidTile(i, j - 1)` true.
                put(&mut w, 30, 28, 1);
                put(&mut w, 30, 29, 1);
                if left {
                    // slope 3 shoulder: left (29, 29) + upper-left (29, 28).
                    put(&mut w, 29, 28, 1);
                    put(&mut w, 29, 29, 1);
                    // Active NON-SOLID below the shoulder stops its own
                    // `!act(i, j + 1)` else-if from re-sloping it first.
                    // Kind 3 (Plants) is active non-solid; kind 0 is Dirt and
                    // `Main.tileSolid[0] == true` (it would trigger the
                    // `SolidTile(i, j + 2)` rim-slope arm at the shoulder).
                    put(&mut w, 29, 30, 3);
                } else {
                    // slope 4 shoulder: right (31, 29) + upper-right (31, 28).
                    put(&mut w, 31, 28, 1);
                    put(&mut w, 31, 29, 1);
                    put(&mut w, 31, 30, 3);
                }
                let mut rng = Rng::from_seed(seed);
                pass_smooth_world(&mut w, &mut rng);
                let t = w.tile(30, 29).unwrap();
                if t.slope() == expected {
                    assert!(t.active(), "the sloped target stays active");
                    assert_eq!(t.kind, 1, "the sloped target keeps its kind");
                    found = true;
                    break;
                }
                assert_eq!(t.slope(), 0, "a failed chance leaves the target flat");
            }
            assert!(found, "a seed rolls the Next(2) hit for slope {expected}");
        }
    }

    /// c31749/c31750: the `:16611-16651` hollow-fill else-if belongs to the
    /// inner `SolidTile && CanBeClearedDuringGeneration` if (`:16531`), not
    /// to the outer `:16529` branch. An empty cell (30, 29) over a solid
    /// floor (30, 30), with the `:16613` arm-1 shoulders — solid right
    /// (31, 29) and lower-left (29, 30), inactive left (29, 29) and
    /// upper-right (31, 28) — therefore fills itself with the floor's kind
    /// and draws the `Next(2)` slope roll.
    #[test]
    fn w4_a19_smooth_world_hollow_fill_is_else_of_inner_if() {
        let mut w = World::new("sm".into(), 60, 60);
        for (x, y, k) in [(29, 30, 1u16), (30, 30, 1), (31, 29, 1)] {
            let i = w.index(x, y);
            w.tiles[i].kind = k;
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        let mut rng = Rng::from_seed(7);
        pass_smooth_world(&mut w, &mut rng);
        let filled = w.tile(30, 29).unwrap();
        assert!(
            filled.active() && filled.kind == 1,
            "the hollow fill copies the floor kind into (30, 29)"
        );
        // Sweep 1: the hollow-fill `Next(2)` at (30, 29) plus the four
        // `:16653` cells whose above neighbour is active ((29, 31), (30, 31),
        // (31, 30), and (30, 30) once (30, 29) is filled); sweep 2: 400 rolls.
        let mut replay = Rng::from_seed(7);
        for _ in 0..405 {
            let _ = replay.range(0, 2);
        }
        assert_eq!(rng.0, replay.0, "one hollow-fill Next(2) + 4 + sweep 2");
    }
}

#[cfg(test)]
mod f489_tests {
    use super::*;

    fn remix_world(width: i32, height: i32) -> World {
        let mut w = World::new("sgr".into(), width, height);
        w.seeds = SeedFlags::from(SeedFlags::REMIX);
        w
    }

    /// F489 c3402: the remix arm's draw ledger on an empty world: per column
    /// the two `Next(-1, 2)` sweep-start rolls, per evil-band cell exactly ONE
    /// `Next(3)` (the C# `||` short-circuits on the true first test), and no
    /// other draws (`QuickWater`/cleanup draw nothing on air). Width 60 →
    /// 50 grass-sweep columns + 50 sunflower columns; the 40 × 20 evil band
    /// with `worldSurface = 1000` always passes the first test.
    #[test]
    fn c3402_spreading_grass_remix_draw_ledger_and_no_tile_writes() {
        let mut w = remix_world(60, 40);
        let before = w.tiles.clone();
        let seed = 7u64;
        let mut rng = Rng(seed);
        pass_spreading_grass_remix(&mut w, &crate::worldgen::pipeline::GenVars::default(), 1000.0, 10, 25, 100, None, &mut rng);
        assert_eq!(w.tiles, before, "an empty world keeps its tiles");
        let expected = 2 * (60 - 10) + (60 - 20) * (40 - 20);
        let mut replay = Rng(seed);
        for _ in 0..expected {
            let _ = replay.next_u32();
        }
        assert_eq!(rng.0, replay.0, "exactly {expected} pass samples");
    }

    /// F489 c3402: the remix arm's three sweeps on a hand-crafted world:
    /// exposed dirt 0 → grass 2, buried dirt stays, the 1-in-20 sunflower
    /// (`PlaceTile(27)`) lands on a grass pair, the evil band `Convert(1)`
    /// turns grass 2 into corrupt grass 23 and clears `color`/`wallColor`
    /// (paint), and the crimson world converts to 199.
    #[test]
    fn c3402_spreading_grass_remix_grasses_plants_converts_and_clears_paint() {
        let build = || {
            let mut w = remix_world(80, 80);
            let put = |w: &mut World, x: i32, y: i32, kind: u16, wall: u16| {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind,
                    wall,
                    flags: FLAG_ACTIVE,
                    ..Default::default()
                };
            };
            // Exposed dirt at (25,29): becomes grass. It sits in the middle
            // band (worldSurface 21 keeps the y band below row 24; the x
            // bands cover only x < 14 / x >= 66) so the evil conversion does
            // not turn the new grass into 23.
            put(&mut w, 25, 29, TILE_DIRT, 0);
            // Buried dirt at (8,25): all 8 neighbours active → stays dirt.
            for x in 7..=9 {
                for y in 24..=26 {
                    if (x, y) != (8, 25) {
                        put(&mut w, x, y, 1, 0);
                    }
                }
            }
            put(&mut w, 8, 25, TILE_DIRT, 0);
            // A grass row with open air above for the sunflower sweep (y = 25
            // is below the worldSurface-21 conversion band, so the sunflowers
            // survive the later Convert pass).
            for x in 20..=60 {
                put(&mut w, x, 25, TILE_GRASS, 0);
            }
            // Painted grass in the evil band: Convert(1) + color(0)/wallColor(0).
            put(&mut w, 15, 15, TILE_GRASS, 2);
            if let Some(t) = w.tile_mut(15, 15) {
                t.set_paint(5);
            }
            w.set_wall_paint(15, 15, 7);
            w
        };
        let mut placed = false;
        for seed in 1u64..=30 {
            let mut w = build();
            let mut rng = Rng(seed);
            pass_spreading_grass_remix(&mut w, &crate::worldgen::pipeline::GenVars::default(), 21.0, 20, 40, 100, None, &mut rng);
            assert_eq!(w.tile(25, 29).unwrap().kind, 2, "exposed dirt takes grass");
            assert_eq!(w.tile(8, 25).unwrap().kind, 0, "buried dirt stays dirt");
            let painted = w.tile(15, 15).unwrap();
            assert_eq!(painted.kind, 23, "corruption converts grass 2 → 23");
            assert_eq!(painted.paint(), 0, "color(0) clears the tile paint");
            assert_eq!(w.wall_paint(15, 15), 0, "wallColor(0) clears wall paint");
            if w.tiles.iter().any(|t| t.active() && t.kind == 27) {
                placed = true;
                break;
            }
        }
        assert!(placed, "a seed rolls the 1-in-20 sunflower on the grass row");
        // Crimson world flavour (`conversionType = 4`).
        let mut w = build();
        w.crimson = true;
        let mut rng = Rng(1);
        pass_spreading_grass_remix(&mut w, &crate::worldgen::pipeline::GenVars::default(), 21.0, 20, 40, 100, None, &mut rng);
        assert_eq!(w.tile(15, 15).unwrap().kind, 199, "crimson converts to 199");
    }

    /// Audit 4 c31770: the remix Spreading Grass arm leaves Hive 225 and
    /// RollingCactus 484 non-solid (`WorldGen.cs:18569-18570`) after forcing
    /// 225 solid around its `QuickWater(-2)` (`:18555`), so every later pass
    /// reads them through the live `World::tile_solid_225`/`tile_solid_484`
    /// slots.
    #[test]
    fn c31770_spreading_grass_remix_clears_hive_225_and_cactus_484() {
        let mut w = remix_world(80, 80);
        assert!(w.tile_solid_225, "boot table carries Hive 225 solid");
        w.tile_solid_484 = true;
        let mut rng = Rng(1);
        pass_spreading_grass_remix(
            &mut w,
            &crate::worldgen::pipeline::GenVars::default(),
            100.0,
            20,
            40,
            100,
            None,
            &mut rng,
        );
        assert!(!w.tile_solid_225, "tileSolid[225] = false after the remix arm");
        assert!(!w.tile_solid_484, "tileSolid[484] = false after the remix arm");
    }

    /// Audit 4 c31772: `WorldGen.SolidTile` returns false on an out-of-world
    /// read (the C# index throw falls through the catch to `return false`,
    /// `WorldGen.cs:70889-70892`) — never true.
    #[test]
    fn c31772_solid_tile_patch_out_of_world_is_false() {
        let w = remix_world(60, 40);
        assert!(!solid_tile_patch(&w, -1, 0));
        assert!(!solid_tile_patch(&w, 60, 0));
        assert!(!solid_tile_patch(&w, 0, 40));
    }

    /// A flat grass-2 floor row at `ground` in a 2100-wide world
    /// (`width/2100 == 1`, so the remix count `1 + Next(0, 2)` never runs
    /// zero iterations).
    fn log_world(ground: i32) -> World {
        let mut w = World::new("fl".into(), 2100, 900);
        for x in 0..2100 {
            let i = w.index(x, ground);
            w.tiles[i] = Tile {
                kind: TILE_GRASS,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
        }
        w
    }

    /// F489 c3403: the remix arm's differences on the fallen-log pass: the
    /// count roll `Next(0, 2)`, the second `j` draw `Next(low, high)`, the
    /// drop-scan bound `j <= high`, and the `!remix` gate on the
    /// `worldSurface - 10` veto. Ground at 500, worldSurface 325 (classic
    /// rejects it): classic places nothing; remix capped at 450 places
    /// nothing; remix bound 550 reaches the ground, places a 488 and replays
    /// byte-equal.
    #[test]
    fn c3403_fallen_log_remix_band_and_veto() {
        let mut classic = log_world(500);
        let mut c_anchor = None;
        pass_place_fallen_log(&mut classic, 325.0, false, &mut c_anchor, &mut Rng(42));
        assert!(
            !classic.tiles.iter().any(|t| t.active() && t.kind == 488),
            "classic veto: ground below worldSurface is never reached"
        );
        // Skyblock's 3000/500 attempt ladder keeps the failing drop-scan
        // retries cheap; a grass floor at 30 below band high 12 is never
        // reached by the bounded drop scan (which stops at high + 1 = 13).
        let mut capped = World::new("fl".into(), 2100, 40);
        capped.seeds = SeedFlags::from(SeedFlags::SKYBLOCK);
        for x in 0..2100 {
            let i = capped.index(x, 30);
            capped.tiles[i] = Tile {
                kind: TILE_GRASS,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
        }
        let mut cap_anchor = None;
        pass_place_fallen_log_with_remix(
            &mut capped,
            325.0,
            false,
            &mut cap_anchor,
            &mut Rng(42),
            Some((5, 12)),
        );
        assert!(
            !capped.tiles.iter().any(|t| t.active() && t.kind == 488),
            "the remix drop scan is bounded by remixSurfaceLayerHigh"
        );
        let mut a = log_world(500);
        let mut b = log_world(500);
        let mut la = None;
        let mut lb = None;
        pass_place_fallen_log_with_remix(
            &mut a,
            325.0,
            false,
            &mut la,
            &mut Rng(42),
            Some((300, 550)),
        );
        pass_place_fallen_log_with_remix(
            &mut b,
            325.0,
            false,
            &mut lb,
            &mut Rng(42),
            Some((300, 550)),
        );
        assert!(
            a.tiles.iter().any(|t| t.active() && t.kind == 488),
            "the remix arm places the fallen log below worldSurface"
        );
        assert_eq!(a.tiles, b.tiles, "remix a == b");
        assert_eq!(la, lb, "the log anchor replays");
    }

    /// F489 c3403: RNG ledger on an all-air 1100×40 world with the skyblock
    /// 3000/500 attempt ladder, replayed draw-for-draw. Classic: count
    /// `Next(-1, 2)` then per attempt `num5`, `j` and the centre-band
    /// `num5` re-rolls. Remix: count `Next(0, 2)` (a seed where it is 1 while
    /// `Next(-1, 2)` is not 1), then the classic `num5` + `j` PLUS the remix
    /// `Next(low, high)` override before the re-roll = one extra draw per
    /// attempt; the drop scan and ground rejection add nothing.
    #[test]
    fn c3403_fallen_log_count_and_second_j_draw_ledger() {
        let skyblock = SeedFlags::from(SeedFlags::SKYBLOCK);
        let remix_seed = (1u64..=1000)
            .find(|&s| {
                let mut p = Rng(s);
                let a = p.range(0, 2);
                let mut q = Rng(s);
                let b = q.range(-1, 2);
                a == 1 && b != 1
            })
            .expect("a seed where remix count is 1 and classic is not");
        let mut w = World::new("fl".into(), 1100, 40);
        w.seeds = skyblock;
        let mut rng = Rng(remix_seed);
        let mut anchor = None;
        pass_place_fallen_log_with_remix(
            &mut w,
            30.0,
            false,
            &mut anchor,
            &mut rng,
            Some((5, 15)),
        );
        // Replay the C# draw schedule: count, then per attempt num5, the
        // classic j, the remix j override, then the centre-band num5 re-roll.
        let mut rep = Rng(remix_seed);
        assert_eq!(rep.range(0, 2), 1);
        let mut num3 = 3000i32;
        while num3 > 0 {
            num3 -= 1;
            let mut num5 = rep.range(400, 1100 - 400);
            let _classic_j = rep.range(10, 30);
            let _remix_j = rep.range(5, 15);
            if num3 > 250 {
                while (num5 as f64) > 1100.0 * 0.4 && (num5 as f64) < 1100.0 * 0.6 {
                    num5 = rep.range(400, 1100 - 400);
                }
            }
        }
        assert_eq!(
            rng.0, rep.0,
            "remix: count Next(0,2)=1 + num5 + classic j + remix j per attempt"
        );
        let classic_seed = (1u64..=1000)
            .find(|&s| {
                let mut q = Rng(s);
                q.range(-1, 2) == 1
            })
            .expect("a seed where the classic count roll is +1");
        let mut w = World::new("fl".into(), 1100, 40);
        w.seeds = skyblock;
        let mut rng = Rng(classic_seed);
        let mut anchor = None;
        pass_place_fallen_log(&mut w, 30.0, false, &mut anchor, &mut rng);
        let mut rep = Rng(classic_seed);
        assert_eq!(rep.range(-1, 2), 1);
        let mut num3 = 3000i32;
        while num3 > 0 {
            num3 -= 1;
            let mut num5 = rep.range(400, 1100 - 400);
            let _j = rep.range(10, 30);
            if num3 > 250 {
                while (num5 as f64) > 1100.0 * 0.4 && (num5 as f64) < 1100.0 * 0.6 {
                    num5 = rep.range(400, 1100 - 400);
                }
            }
        }
        assert_eq!(
            rng.0, rep.0,
            "classic: count Next(-1,2)=1 + num5 + j per attempt (no second j draw)"
        );
    }
}

#[cfg(test)]
mod f240_tests {
    use super::*;

    /// A flat grass-2 floor row at `surface` (air above), frame_important
    /// sized so the reframe seam keeps stored frames.
    fn flat_floor_world(width: i32, height: i32, surface: i32) -> World {
        let mut w = World::new("f240".into(), width, height);
        w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        for x in 0..width {
            let i = w.index(x, surface);
            w.tiles[i] = Tile {
                kind: TILE_GRASS,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
        }
        w
    }

    /// F240 c3400: `KillTile`'s generation tail (`WorldGen.cs:64514-64548`):
    /// Hellstone (58) below `UnderworldLayer` (`maxTilesY - 200`,
    /// `:64522-64526`) floods the cell with full lava;
    /// `ClearBlockPaintAndCoating` (`:64518`, `Tile.cs:904-909`) clears the
    /// paint + Glow/Echo coatings; `frameNumber(0)` (`:64519`) resets the
    /// brick variant; frames -1, type 0.
    #[test]
    fn c3400_kill_at_hellstone_tail_clears_coatings_and_frame_number() {
        let mut w = World::new("sm".into(), 60, 60);
        let i = w.index(30, 30);
        w.tiles[i] = Tile {
            kind: 58,
            flags: FLAG_ACTIVE | crate::tile::FLAG_FULLBRIGHT,
            frame_x: 20,
            frame_y: 40,
            ..Default::default()
        };
        w.tiles[i].set_paint(7);
        w.set_frame_number(i, 2);
        w.set_invisible_block(30, 30, true);
        let mut rng = Rng::from_seed(7);
        pass_smooth_world(&mut w, &mut rng);
        let t = *w.tile(30, 30).unwrap();
        assert!(!t.active() && t.kind == 0, "killed (`:64514`/`:64546`)");
        assert_eq!(
            t.liquid, 128,
            "Hellstone below UnderworldLayer leaves lava (`:64525`)"
        );
        assert_eq!(t.liquid_kind(), LiquidKind::Lava, "`tile.lava(true)` (`:64524`)");
        assert_eq!((t.frame_x, t.frame_y), (-1, -1), "frames -1 (`:64516-64517`)");
        assert_eq!(t.paint(), 0, "color(0) (`Tile.cs:906`)");
        assert!(!t.fullbright_block(), "fullbrightBlock(false) (`Tile.cs:907`)");
        assert!(!w.invisible_block(30, 30), "invisibleBlock(false) (`Tile.cs:908`)");
        assert_eq!(w.frame_number(i), 0, "frameNumber(0) (`:64519`)");
        // 58 draws no RNG: sweep 1 is draw-free, sweep 2 draws 20x20 Next(2).
        let mut replay = Rng::from_seed(7);
        for _ in 0..400 {
            let _ = replay.range(0, 2);
        }
        assert_eq!(rng.0, replay.0, "the 58 arm draws nothing");
    }

    /// F240 c3400: the good-world Crispy Honey 230 arm (`:64527-64531`) and
    /// the good-world remix ice 147/224/`Sets.Ices` melt arm
    /// (`:64532-64536`): each rolls `genRand.Next(2)` and floods lava 128 /
    /// half water 64 on a hit; a drunk remix world and a non-good world never
    /// reach the roll.
    #[test]
    fn c3400_kill_at_good_world_230_and_remix_ice_liquid_arms() {
        // Crispy Honey 230 on a good world: Next(2) at 1/2 leaves lava.
        let mut honey_hit = false;
        for seed in 1u64..=64 {
            let mut w = World::new("sm".into(), 60, 60);
            w.seeds = SeedFlags::from(SeedFlags::FOR_THE_WORTHY);
            let i = w.index(30, 30);
            w.tiles[i] = Tile {
                kind: 230,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
            let mut rng = Rng::from_seed(seed);
            pass_smooth_world(&mut w, &mut rng);
            let t = *w.tile(30, 30).unwrap();
            assert_eq!(t.kind, 0, "230 is killed");
            // One Next(2) in the kill tail + the 400 sweep-2 rolls.
            let mut replay = Rng::from_seed(seed);
            for _ in 0..401 {
                let _ = replay.range(0, 2);
            }
            assert_eq!(rng.0, replay.0, "230 roll + sweep 2 (seed {seed})");
            if t.liquid == 128 {
                assert_eq!(t.liquid_kind(), LiquidKind::Lava, "lava(true) + liquid 128");
                honey_hit = true;
                break;
            }
            assert_eq!(t.liquid, 0, "a missed 230 roll leaves no liquid");
        }
        assert!(honey_hit, "a seed rolls the goodWorld 230 Next(2) hit");

        // Good-world remix ice (161 is in TileID.Sets.Ices): Next(2) at 1/2
        // leaves a half-water cell.
        let mut ice_hit = false;
        for seed in 1u64..=64 {
            let mut w = World::new("sm".into(), 60, 60);
            w.seeds = SeedFlags::from(SeedFlags::FOR_THE_WORTHY | SeedFlags::REMIX);
            let i = w.index(30, 30);
            w.tiles[i] = Tile {
                kind: 161,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
            let mut rng = Rng::from_seed(seed);
            pass_smooth_world(&mut w, &mut rng);
            let t = *w.tile(30, 30).unwrap();
            assert_eq!(t.kind, 0, "161 is killed");
            let mut replay = Rng::from_seed(seed);
            for _ in 0..401 {
                let _ = replay.range(0, 2);
            }
            assert_eq!(rng.0, replay.0, "ice roll + sweep 2 (seed {seed})");
            if t.liquid == 64 {
                assert_eq!(t.liquid_kind(), LiquidKind::Water, "liquidType(0) + liquid 64");
                ice_hit = true;
                break;
            }
            assert_eq!(t.liquid, 0, "a missed ice roll leaves no liquid");
        }
        assert!(ice_hit, "a seed rolls the goodWorld remix ice Next(2) hit");

        // Drunk blocks the ice arm before the Next(2): 400 rolls only.
        let mut w = World::new("sm".into(), 60, 60);
        w.seeds =
            SeedFlags::from(SeedFlags::FOR_THE_WORTHY | SeedFlags::REMIX | SeedFlags::DRUNK);
        let i = w.index(30, 30);
        w.tiles[i] = Tile {
            kind: 161,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        let mut rng = Rng::from_seed(7);
        pass_smooth_world(&mut w, &mut rng);
        let t = *w.tile(30, 30).unwrap();
        assert_eq!(t.liquid, 0, "drunk remix never melts");
        let mut replay = Rng::from_seed(7);
        for _ in 0..400 {
            let _ = replay.range(0, 2);
        }
        assert_eq!(rng.0, replay.0, "the !drunk gate short-circuits before Next(2)");

        // 230 outside the good world: no roll (400 sweeps only).
        let mut w = World::new("sm".into(), 60, 60);
        let i = w.index(30, 30);
        w.tiles[i] = Tile {
            kind: 230,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        let mut rng = Rng::from_seed(7);
        pass_smooth_world(&mut w, &mut rng);
        let t = *w.tile(30, 30).unwrap();
        assert_eq!(t.liquid, 0, "230 outside getGoodWorld leaves no lava");
        let mut replay = Rng::from_seed(7);
        for _ in 0..400 {
            let _ = replay.range(0, 2);
        }
        assert_eq!(rng.0, replay.0, "no good-world draw");
    }

    /// F240 c3405: `PlaceTile(27)` (`WorldGen.cs:60749-60751`) calls
    /// `SquareTileFrame(i, j)` unconditionally after `PlaceSunflower`; a refused
    /// placement (surface gate `:54178-54181`, clear box/floor `:54205-54208`)
    /// therefore still runs the 3x3 `TileFrame` walk whose inactive-cell
    /// cleanup (`:82847-82852`: halfBrick off, ClearBlockPaintAndCoating,
    /// slope 0) wipes stale coating/paint/slope. Only the wrapper's liquid
    /// gate (`:60065-60068`) returns before dispatch, so it stays
    /// clear/reframe-free.
    #[test]
    fn c3405_place_sunflower_refusals_still_square_tile_frame() {
        // Clear-box/floor refusal: stone under the left column (`:54200-54203`).
        let mut w = flat_floor_world(100, 100, 50);
        w.frame_important[27] = true;
        w.tile_mut(40, 50).unwrap().kind = 1;
        let n = w.index(41, 48);
        w.tiles[n].set_slope(2);
        w.tiles[n].set_paint(9);
        w.tiles[n].flags |= crate::tile::FLAG_FULLBRIGHT;
        w.set_invisible_block(41, 48, true);
        let mut rng = Rng::from_seed(3);
        let mut replay = Rng::from_seed(3);
        place_sunflower(&mut w, 40, 49, 80.0, &mut rng);
        assert!(
            !w.tiles.iter().any(|t| t.active() && t.kind == 27),
            "stone floor refuses"
        );
        let n = *w.tile(41, 48).unwrap();
        assert_eq!(n.slope(), 0, "the refusal reframes: slope 0 (`:82851`)");
        assert_eq!(n.paint(), 0, "the refusal reframes: paint cleared (`:82850`)");
        assert!(!n.fullbright_block(), "the refusal reframes: Glow cleared");
        assert!(!w.invisible_block(41, 48), "the refusal reframes: Echo cleared");
        assert_eq!(rng.next_u32(), replay.next_u32(), "no style draw on refusal");

        // Surface-gate refusal (`:54178-54181`): the wrapper Clear
        // (`:60070-60073`) ran first, then the post-dispatch reframe.
        let mut w = flat_floor_world(100, 100, 50);
        w.frame_important[27] = true;
        let a = w.index(40, 49);
        w.tiles[a].frame_x = 44;
        w.tiles[a].frame_y = 66;
        w.tiles[a].set_paint(5);
        w.tiles[a].flags |= crate::tile::FLAG_FULLBRIGHT;
        w.set_invisible_block(40, 49, true);
        let n = w.index(41, 48);
        w.tiles[n].set_slope(2);
        w.tiles[n].set_paint(9);
        w.tiles[n].flags |= crate::tile::FLAG_FULLBRIGHT;
        w.set_invisible_block(41, 48, true);
        let mut rng = Rng::from_seed(3);
        place_sunflower(&mut w, 40, 49, 40.0, &mut rng);
        assert!(
            !w.tiles.iter().any(|t| t.active() && t.kind == 27),
            "below-surface refuses"
        );
        let a = *w.tile(40, 49).unwrap();
        assert_eq!(a.kind, 0, "wrapper Clear ran before PlaceSunflower (`:60070-60073`)");
        assert_eq!((a.frame_x, a.frame_y), (0, 0), "Clear resets the frames");
        assert_eq!(a.paint(), 0, "Clear wipes the paint");
        assert!(!a.fullbright_block(), "Clear wipes the Glow coating");
        assert!(!w.invisible_block(40, 49), "Clear wipes the Echo coating");
        let n = *w.tile(41, 48).unwrap();
        assert_eq!(n.slope(), 0, "the surface-gate refusal still reframes");

        // Liquid-gate refusal (`:60065-60068`): returns before the Clear and
        // the switch, so the stale neighbour is NOT reframed.
        let mut w = flat_floor_world(100, 100, 50);
        w.frame_important[27] = true;
        w.tile_mut(40, 49).unwrap().liquid = 255;
        let n = w.index(41, 48);
        w.tiles[n].set_slope(2);
        w.tiles[n].set_paint(9);
        w.tiles[n].flags |= crate::tile::FLAG_FULLBRIGHT;
        w.set_invisible_block(41, 48, true);
        place_sunflower(&mut w, 40, 49, 80.0, &mut Rng::from_seed(3));
        let n = *w.tile(41, 48).unwrap();
        assert_eq!(n.slope(), 2, "the liquid gate returns before dispatch");
        assert_eq!(n.paint(), 9);
        assert!(n.fullbright_block());
        assert!(w.invisible_block(41, 48));
    }

    /// F240 c3406: `TryGrowingGlowTulip` (`WorldGen.cs:73950`) calls
    /// `PlaceTile(num2, num3, 656)`; the wrapper tail (`:60852-60858`) runs
    /// `SquareTileFrame(i, j)` on the active anchor (fresh 656 or an
    /// already-active 656). `TileFrame`'s inactive cleanup (`:82847-82852`) on
    /// the 3x3 ring is the observable tail.
    #[test]
    fn c3406_try_growing_glow_tulip_reframes_after_the_656_place() {
        let build = || {
            let mut w = World::new("gt".into(), 200, 200);
            w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
            // Grass floor only at row 11, columns 10..21: the jitter range
            // `Next(10, 22)` lands on row 10 with any drawn column.
            for x in 10..22 {
                let i = w.index(x, 11);
                w.tiles[i] = Tile {
                    kind: TILE_GRASS,
                    flags: FLAG_ACTIVE,
                    ..Default::default()
                };
            }
            // Stale inactive cells on the rows around the landing row.
            for x in 8..24 {
                for y in [9, 12] {
                    let i = w.index(x, y);
                    w.tiles[i].set_slope(2);
                    w.tiles[i].set_paint(9);
                    w.tiles[i].flags |= crate::tile::FLAG_FULLBRIGHT;
                    w.set_invisible_block(x, y, true);
                }
            }
            w
        };
        let mut placed = None;
        for seed in 1u64..=200 {
            let mut w = build();
            let mut rng = Rng::from_seed(seed);
            if try_growing_glow_tulip(&mut w, 12, 12, &mut rng) {
                let pos = (10..22)
                    .flat_map(|x| (9..11).map(move |y| (x, y)))
                    .find(|&(x, y)| w.tile(x, y).is_some_and(|t| t.active() && t.kind == 656))
                    .expect("the placed 656");
                assert_eq!(pos.1, 10, "floor row 11 seats the cell at row 10");
                let ring = *w.tile(pos.0, 9).unwrap();
                assert_eq!(ring.slope(), 0, "the 656 tail reframes the ring (slope 0)");
                assert_eq!(ring.paint(), 0, "paint cleared (`:82850`)");
                assert!(!ring.fullbright_block(), "Glow cleared");
                assert!(!w.invisible_block(pos.0, 9), "Echo cleared");
                // The 3x3 stops at row 11: row 12 keeps its stale decorations.
                let outside = *w.tile(pos.0, 12).unwrap();
                assert_eq!(outside.paint(), 9, "outside the 3x3 SquareTileFrame ring");
                placed = Some(pos);
                break;
            }
        }
        assert!(placed.is_some(), "a seed lands the 656 in five attempts");
    }

    /// F240 c3407: `Place2x2` (`WorldGen.cs:51903`) passes the Tile to
    /// `SolidTile2(Tile)` (`:70895-70912`): `active && tileSolid &&
    /// slope() == 0 && !halfBrick && !inActive` — NO platform exemption (only
    /// the `SolidTile2(int, int)` coordinate overload `:71261` has a platform
    /// clause whose trailing `!halfBrick()` cancels the half-brick arm, so it
    /// accepts a top-sloped platform only). The floor gate is
    /// `!SolidTile2(tileSafely) && !Main.tileTable[type]`: a top-sloped
    /// platform still fails the Tile overload, but `Main.tileTable[19]` is
    /// true (`Main.cs:8321`), so the table disjunct seats it; a top-sloped
    /// non-table solid (brick 41) is refused.
    #[test]
    fn c3407_place_2x2_floor_is_solid_tile2_tile_without_the_platform_clause() {
        let platform_world = |slope: u8| {
            let mut w = World::new("p22".into(), 200, 200);
            w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
            for x in 99..=100 {
                let i = w.index(x, 100);
                w.tiles[i] = Tile {
                    kind: 19,
                    flags: FLAG_ACTIVE,
                    ..Default::default()
                };
                w.tiles[i].set_slope(slope);
            }
            w
        };
        // Top-sloped platform (`Tile.topSlope`): SolidTile2(Tile) needs slope 0.
        let mut sloped = platform_world(1);
        assert!(
            !solid_tile2_tile(&sloped, 99, 100),
            "a top-sloped platform fails SolidTile2(Tile) (`:70903`)"
        );
        place_2x2(&mut sloped, 100, 99, 752, 0);
        assert!(
            sloped.tiles.iter().any(|t| t.active() && t.kind == 752),
            "tileTable[19] (`Main.cs:8321`) seats the platform despite the Tile overload"
        );
        // Flat platform: slope() == 0 passes SolidTile2(Tile) on its own.
        let mut flat = platform_world(0);
        assert!(solid_tile2_tile(&flat, 99, 100));
        place_2x2(&mut flat, 100, 99, 752, 0);
        assert!(flat.tile(100, 99).is_some_and(|t| t.active() && t.kind == 752));
        // Half-brick platform: rejected by SolidTile2(Tile); the coordinate
        // overload's `!halfBrick()` cancels the half-brick arm as well.
        let mut half = platform_world(0);
        for x in 99..=100 {
            let hi = half.index(x, 100);
            half.tiles[hi].flags |= FLAG_HALF_BRICK;
        }
        assert!(!solid_tile2_tile(&half, 99, 100));
        // Top-sloped brick 41: not in `tileTable` (`Main.cs` writes) and
        // rejected by SolidTile2(Tile) → Place2x2 refuses.
        let mut brick = platform_world(0);
        for x in 99..=100 {
            let i = brick.index(x, 100);
            brick.tiles[i].kind = 41;
            brick.tiles[i].set_slope(1);
        }
        assert!(!solid_tile2_tile(&brick, 99, 100));
        place_2x2(&mut brick, 100, 99, 752, 0);
        assert!(
            !brick.tiles.iter().any(|t| t.active() && t.kind == 752),
            "a top-sloped non-table floor fails the Place2x2 gate (`:51903`)"
        );
    }

    /// F240 c3408: `PlaceTile(752)` (`WorldGen.cs:60793-60795`) dispatches
    /// `Place2x2` and the wrapper tail (`:60852-60858`) runs
    /// `SquareTileFrame(i, j)` on the active anchor `(x, y)`. The 3x3
    /// `TileFrame` walk's inactive cleanup (`:82847-82852`) wipes stale
    /// coating/paint/slope on the ring.
    #[test]
    fn c3408_place_2x2_runs_the_place_tile_tail_square_tile_frame() {
        let mut w = World::new("p22f".into(), 200, 200);
        w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        for x in 0..200 {
            let i = w.index(x, 100);
            w.tiles[i] = Tile {
                kind: TILE_GRASS,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
        }
        let n = w.index(101, 98);
        w.tiles[n].set_slope(2);
        w.tiles[n].set_paint(9);
        w.tiles[n].flags |= crate::tile::FLAG_FULLBRIGHT;
        w.set_invisible_block(101, 98, true);
        place_2x2(&mut w, 100, 99, 752, 0);
        assert!(
            w.tile(100, 99).is_some_and(|t| t.active() && t.kind == 752),
            "writes landed"
        );
        let n = *w.tile(101, 98).unwrap();
        assert_eq!(n.slope(), 0, "the 2x2 tail reframes the ring (slope 0, `:82851`)");
        assert_eq!(n.paint(), 0, "paint cleared (`:82850`)");
        assert!(!n.fullbright_block(), "Glow cleared");
        assert!(!w.invisible_block(101, 98), "Echo cleared");
    }
}

/// A06-0118: the shared gen-time `WorldGen.KillTile` tail ([`kill_tile_gen`])
/// that `pass_smooth_world::kill_at` and `wavy::kill_tile_gen` both call.
#[cfg(test)]
mod a06_0118_tests {
    use super::*;

    fn put(w: &mut World, x: i32, y: i32, kind: u16) {
        let i = w.index(x, y);
        w.tiles[i].kind = kind;
        w.tiles[i].flags |= FLAG_ACTIVE;
    }

    /// The goodWorld 57 spread (`WorldGen.cs:64367-64417`): `Next(2)` per
    /// active neighbour, a roll 0 kills the unsupported thorn recursively.
    #[test]
    fn a06_0118_kill_tile_gen_goodworld_57_spread() {
        let mut world = World::new("a06_0118".into(), 60, 60);
        put(&mut world, 30, 30, 57);
        put(&mut world, 31, 30, 57);
        // Draw 1 (parent sees the right thorn active): 0 -> kill it. Draw 2
        // (the right thorn sees the parent on its left): 1 -> the parent is
        // not killed early; its own loop finishes the clear.
        let mut seed = 1u64;
        let mut rng = loop {
            let mut probe = Rng::from_seed(seed);
            if probe.next_max(2) == 0 && probe.next_max(2) == 1 {
                break Rng::from_seed(seed);
            }
            seed += 1;
        };
        assert!(kill_tile_gen(
            &mut world,
            30,
            30,
            &mut rng,
            SeedFlags::from(SeedFlags::FOR_THE_WORTHY)
        ));
        assert!(!world.tile(30, 30).unwrap().active(), "the hit thorn dies");
        let right = world.tile(31, 30).unwrap();
        assert!(!right.active() && right.kind == 0, "the neighbour thorn died");

        // Without the goodWorld flag the 57 branch is skipped: no spread, no
        // draw.
        let mut classic = World::new("a06_0118".into(), 60, 60);
        put(&mut classic, 30, 30, 57);
        put(&mut classic, 31, 30, 57);
        let mut rng = Rng::from_seed(seed);
        let before = rng.clone();
        assert!(kill_tile_gen(
            &mut classic,
            30,
            30,
            &mut rng,
            SeedFlags::default()
        ));
        assert!(!classic.tile(30, 30).unwrap().active());
        assert!(
            classic.tile(31, 30).unwrap().active(),
            "classic: the neighbour thorn stays"
        );
        assert_eq!(rng, before, "classic 57 burns no draw");
    }

    /// The 481-483 cracked-brick cascade (`WorldGen.cs:64418-64480`):
    /// `Next(6)` per active neighbour (`Next(3)` above) and a hit kills the
    /// neighbour recursively after deactivating the outer cell.
    #[test]
    fn a06_0118_kill_tile_gen_481_cascade() {
        let mut world = World::new("a06_0118".into(), 60, 60);
        put(&mut world, 30, 30, 481);
        put(&mut world, 29, 30, 482);
        let mut seed = 1u64;
        let mut rng = loop {
            let mut probe = Rng::from_seed(seed);
            if probe.next_max(6) == 0 {
                break Rng::from_seed(seed);
            }
            seed += 1;
        };
        assert!(kill_tile_gen(
            &mut world,
            30,
            30,
            &mut rng,
            SeedFlags::default()
        ));
        assert!(
            !world.tile(30, 30).unwrap().active(),
            "the outer cracked brick dies"
        );
        let left = world.tile(29, 30).unwrap();
        assert!(
            !left.active() && left.kind == 0,
            "the cascade killed the left cracked brick"
        );
    }

    /// The 51-on-wall-62 draw (`WorldGen.cs:64485-64488`) burns one `Next(4)`
    /// on the pass stream even during generation.
    #[test]
    fn a06_0118_kill_tile_gen_51_on_wall_62_draws_next_4() {
        let mut world = World::new("a06_0118".into(), 40, 40);
        let i = world.index(10, 10);
        world.tiles[i].kind = 51;
        world.tiles[i].wall = 62;
        world.tiles[i].flags |= FLAG_ACTIVE;
        let mut rng = Rng::from_seed(0xA06);
        assert!(kill_tile_gen(
            &mut world,
            10,
            10,
            &mut rng,
            SeedFlags::default()
        ));
        assert!(!world.tile(10, 10).unwrap().active());
        let mut replay = Rng::from_seed(0xA06);
        let _ = replay.range(0, 4);
        assert_eq!(rng.0, replay.0, "the 51-on-62 roll is one Next(4) draw");
    }

    /// `CheckTileBreakability` (`WorldGen.cs:64165-64173`): a palm trunk
    /// (323, frameX 66) above the target refuses (2); the cell stays untouched
    /// with no draw.
    #[test]
    fn a06_0118_kill_tile_gen_check_tile_breakability_refuses() {
        let mut world = World::new("a06_0118".into(), 40, 40);
        put(&mut world, 10, 20, 1);
        put(&mut world, 10, 19, 323);
        let k19 = world.index(10, 19);
        world.tiles[k19].frame_x = 66;
        let mut rng = Rng::from_seed(0xA06);
        let before = rng.clone();
        assert!(!kill_tile_gen(
            &mut world,
            10,
            20,
            &mut rng,
            SeedFlags::default()
        ));
        let t = world.tile(10, 20).unwrap();
        assert!(t.active() && t.kind == 1, "the refused cell stays intact");
        assert_eq!(rng, before, "a refusal burns no draw");
    }

    /// `CheckTileBreakability2_ShouldTileSurvive` (`WorldGen.cs:64481-64484`):
    /// a stocked basic chest (21) refuses before the clear.
    #[test]
    fn a06_0118_kill_tile_gen_should_tile_survive_refuses_stocked_chest() {
        let mut world = World::new("a06_0118".into(), 40, 40);
        put(&mut world, 10, 20, 21);
        world.stocked_chests.insert((10, 20));
        let mut rng = Rng::from_seed(0xA06);
        let before = rng.clone();
        assert!(!kill_tile_gen(
            &mut world,
            10,
            20,
            &mut rng,
            SeedFlags::default()
        ));
        let t = world.tile(10, 20).unwrap();
        assert!(t.active() && t.kind == 21, "the stocked chest survives");
        assert_eq!(rng, before, "the refusal burns no draw");
    }
}

#[cfg(test)]
mod a5_c0669_tests {
    use super::*;

    /// A5 C0669 — `TeleporterGenerator`'s solidity checks read the live
    /// `Main.tileSolid` (`TeleporterGenerator.cs:148,221,235`), not the boot
    /// `TILE_SOLID`: 484/481-483/659/137/162/232/... are live-false in the
    /// SmoothWorld/Pots windows, so teleporter seats on them refuse exactly
    /// like the C# and consume no genRand draws that would place a pair.
    #[test]
    fn a5_c0669_teleporter_helpers_read_live_tile_solid() {
        assert!(TILE_SOLID.has(484) && TILE_SOLID.has(481), "boot-solid floors");
        let run = |kind: u16, live: bool| -> usize {
            let mut w = World::new("tpg".into(), 2000, 500);
            w.seeds = SeedFlags::from(SeedFlags::SKYBLOCK);
            w.micro_seeds = MicroSeedFlags::from(MicroSeedFlags::ADD_TELEPORTERS);
            w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
            w.world_surface = 100.0;
            w.spawn_x = 0;
            w.spawn_y = 0;
            for x in 0..w.width {
                let i = w.index(x, 200);
                w.tiles[i].kind = kind;
                w.tiles[i].flags = FLAG_ACTIVE;
                // Stone under the floor so the test kind's TileFrame keeps it.
                for y in 201..w.height {
                    let i = w.index(x, y);
                    w.tiles[i].kind = 1;
                    w.tiles[i].flags = FLAG_ACTIVE;
                }
            }
            match kind {
                484 => w.tile_solid_484 = live,
                481 => w.tile_solid_481 = live,
                _ => unreachable!(),
            }
            let mut rng = Rng::from_seed(3);
            teleporters_pass_arm(&mut w, &mut rng);
            w.tiles
                .iter()
                .filter(|t| t.active() && t.kind == 235)
                .count()
        };
        assert_eq!(run(484, false), 0, "live-false 484 floor refuses every seat");
        assert!(run(484, true) >= 3, "live-solid 484 floor seats a teleporter");
        assert_eq!(run(481, false), 0, "live-false 481-483 floor refuses every seat");
        assert!(run(481, true) >= 3, "live-solid 481 floor seats a teleporter");
    }
}

#[cfg(test)]
mod a5_c1144_tests {
    use super::*;
    use crate::tiledata::TILE_COUNT;

    /// A grass-floor world with an active live-non-solid tile (162) in the
    /// overhead band above the log seat. The active 162 rows 20..=28 sit
    /// inside the `num5 +- 10` / `j - 10 .. j - 2` clear scan when the drop
    /// lands on the grass row 30.
    fn overhead_world(kind: u16, live_solid: bool) -> World {
        let mut w = World::new("loglive".into(), 2100, 80);
        w.frame_important = vec![false; TILE_COUNT];
        w.frame_important[488] = true;
        w.tile_solid_162 = live_solid;
        for x in 0..w.width {
            // Rows 20..=27 sit in the scan band; row 28 stays clear for the
            // 3x2 log body placed at y = 29.
            for y in 20..=27 {
                let i = w.index(x, y);
                w.tiles[i] = Tile {
                    kind,
                    flags: FLAG_ACTIVE,
                    ..Default::default()
                };
            }
            let i = w.index(x, 30);
            w.tiles[i] = Tile {
                kind: 2,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
        }
        w
    }

    /// A5 C1144 — the fallen-log overhead clear scan reads the live
    /// `Main.tileSolid` (`WorldGen.cs:18747-18752`), not the boot table:
    /// active breakable ice 162 is live-false after CaveWalls, so it must not
    /// veto the log.
    #[test]
    fn a5_c1144_fallen_log_overhead_reads_live_tile_solid() {
        assert!(TILE_SOLID.has(162), "162 is boot-solid");
        let mut placed = 0usize;
        for seed in 1u64..=200 {
            let mut w = overhead_world(162, false);
            assert!(!w.tile_solid_live(162), "live tileSolid[162] is false");
            let mut anchor = None;
            let mut rng = Rng::from_seed(seed);
            pass_place_fallen_log(&mut w, 60.0, false, &mut anchor, &mut rng);
            placed += w
                .tiles
                .iter()
                .filter(|t| t.active() && t.kind == 488)
                .count();
            if placed > 0 {
                break;
            }
        }
        assert!(placed > 0, "a live-false 162 overhead does not veto the log");

        // Control: if the live slot were still solid (boot state), the exact
        // same active 162 overhead vetoes every candidate.
        let mut w = overhead_world(162, true);
        assert!(w.tile_solid_live(162), "live tileSolid[162] is solid here");
        let mut anchor = None;
        let mut rng = Rng::from_seed(1);
        pass_place_fallen_log(&mut w, 60.0, false, &mut anchor, &mut rng);
        assert_eq!(
            w.tiles
                .iter()
                .filter(|t| t.active() && t.kind == 488)
                .count(),
            0,
            "a solid overhead kind still vetoes the log"
        );
    }

    /// A5 C1144 — the Flowers pass `flower_cell` solid gate
    /// (`WorldGen.cs:20644`/`:20710`) also reads live `Main.tileSolid`: an
    /// active 162 on the right 48% of the world takes the flower arm once the
    /// live slot is false.
    #[test]
    fn a5_c1144_flower_cell_reads_live_tile_solid() {
        assert!(TILE_SOLID.has(162), "162 is boot-solid");
        let mut w = World::new("flowerlive".into(), 200, 120);
        w.frame_important = vec![false; TILE_COUNT];
        w.tile_solid_162 = false;
        // Grass floor row 100 under the target.
        for x in 0..w.width {
            let i = w.index(x, 100);
            w.tiles[i] = Tile {
                kind: 2,
                flags: FLAG_ACTIVE,
                ..Default::default()
            };
        }
        // Target at x=150 (> 52% of 200): active 162 (live non-solid).
        let i = w.index(150, 99);
        w.tiles[i] = Tile {
            kind: 162,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        let mut rng = Rng::from_seed(5);
        flower_cell(&mut w, 150, 99, 21, &mut rng);
        let t = w.tile(150, 99).unwrap();
        assert!(
            t.active() && (t.kind == 3 || t.kind == 73),
            "the live-false 162 cell takes the flower arm (kind {})",
            t.kind
        );

        // Control: with the live slot solid (boot state) the gate returns.
        let mut c = w.clone();
        c.tile_solid_162 = true;
        let i = c.index(150, 99);
        c.tiles[i] = Tile {
            kind: 162,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        c.tile_solid_162 = true;
        let mut rng2 = Rng::from_seed(5);
        flower_cell(&mut c, 150, 99, 21, &mut rng2);
        let ct = c.tile(150, 99).unwrap();
        assert!(
            ct.active() && ct.kind == 162,
            "a solid 162 cell is vetoed by the gate"
        );
    }
}
