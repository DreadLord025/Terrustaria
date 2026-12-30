//! The tile-placement family (`WorldGen.PlaceTile` and the item-use route).
//!
//! S1-K-4: extracted verbatim from `edit.rs` — behaviour frozen. The shared
//! edit helpers (`touch`, `after_edit`, `liquid_flags`, `ensure_frame_important`,
//! `ALCH_SOILS`) stay in the parent module; a child module sees its parent's
//! private items, so no seam changed.

use super::{ensure_frame_important, touch, ALCH_SOILS, WALL_UNBREAKABLE};
use crate::framing;
use crate::tile::Tile;
use crate::tiledata as td;
use crate::world::World;
use crate::UnifiedRandom;

/// Places a block/torch into an empty cell, preserving the wall. The caller checks
/// reach and support; [`place_tile_with_entities`] additionally applies the C#
/// `Collision.EmptyTile` player/NPC veto (`Collision.cs:1359-1381`).
///
/// The `genRand` tail (the flower arm `:60104-60178`) needs a stream this
/// wrapper does not have; it feeds the [`super::kill::legacy_gen_rng`]
/// stand-in (the edit-path convention). A stream-aware caller uses
/// [`place_tile_with_entities`] instead.
pub fn place_tile(world: &mut World, x: i32, y: i32, kind: u16) -> bool {
    let mut rng = super::kill::legacy_gen_rng(world);
    // The direct `WorldGen.PlaceTile(i, j, Type, style: 0)` route: share the
    // item dispatcher's legacy arm chain (alch/19/380/314/4/129/137/227 and
    // the 61/71/184/518/519/529/571/549 arms), then the legacy single-tile
    // core (`place_tile_with_entities`).
    let mut kills = Vec::new();
    place_legacy_tile(world, x, y, kind, 0, &mut kills, &mut rng, &[], false)
}

/// `WorldGen.PlacePot` (`WorldGen.cs:54608-54656`): the 2x2 clay-pot write
/// guarded by the empty 2x2 box and the two nactive flat solid floor cells.
/// `style` is the caller's `genRand.Next(4)`; the shape roll is `Next(3)`.
fn place_pot_runtime(
    world: &mut World,
    x: i32,
    y: i32,
    kind: u16,
    style: i32,
    rng: &mut UnifiedRandom,
) -> bool {
    let mut flag = true;
    // A06-0077 / `WorldGen.cs:54610-54613` — the Remix centre-strip/underworld
    // refusal: `remixWorldGen && x > maxTilesX*0.48 && x < maxTilesX*0.52 &&
    // y > maxTilesY - 220` sets `flag = false` before the 2x2/floor scan (and
    // skips the `Next(3)` shape roll below).
    if world.seeds.contains(crate::seeds::SeedFlags::REMIX)
        && (x as f64) > (world.width as f64) * 0.48
        && (x as f64) < (world.width as f64) * 0.52
        && y > world.height - 220
    {
        flag = false;
    }
    for ix in x..x + 2 {
        for jy in (y - 1)..y + 1 {
            if world.tile(ix, jy).is_none_or(|t| t.active()) {
                flag = false;
            }
        }
        let floor_ok = world.tile(ix, y + 1).is_some_and(|t| {
            crate::tileobject::nactive(t)
                && !t.half_brick()
                && t.slope() == 0
                && td::TILE_SOLID.has(t.kind)
        });
        if !floor_ok {
            flag = false;
        }
    }
    if !flag {
        return false;
    }
    let num = rng.next_max(3) * 36;
    for k in 0..2 {
        for l in -1..1 {
            let num2 = k * 18 + num;
            let num3 = (l + 1) * 18;
            if let Some(t) = world.tile_mut(x + k, y + l) {
                t.flags |= crate::tile::FLAG_ACTIVE;
                t.frame_x = num2 as i16;
                t.frame_y = (num3 + style * 36) as i16;
                t.kind = kind;
                t.flags &= !crate::tile::FLAG_HALF_BRICK;
            }
        }
    }
    true
}

/// [`place_tile`] with the entity half of `Collision.EmptyTile` threaded in
/// (`Collision.cs:1359-1381`): `entity_free` is false when a live, non-dead,
/// non-ghost player rectangle or any active NPC rectangle intersects the
/// target cell. The core [`World`] carries no live entity list, so an
/// entity-aware caller must compute it: the item-use route builds the player
/// boxes in `editing.rs` (`can_place` + `place_item_tile_kills_with_rng_players`),
/// the net route gates in `net_apply.rs` (`place_tile_gate_open`), and the
/// boulder death/lava-merge callers pass `tile_cell_entity_free` through
/// `place_tile_with_entities`.
pub fn place_tile_with_entities(
    world: &mut World,
    x: i32,
    y: i32,
    kind: u16,
    entity_free: bool,
    rng: &mut UnifiedRandom,
    forced: bool,
) -> bool {
    place_tile_with_entities_collect(
        world,
        x,
        y,
        kind,
        0,
        entity_free,
        rng,
        &mut Vec::new(),
        forced,
    )
}

/// [`place_tile_with_entities`] with the caller's kill collector: the
/// `SquareTileFrame` tail `CheckTorch` removals (`WorldGen.cs:87772`
/// `KillTile(x, y)`) ride back as `ObjectDrop` records so the torch item
/// still spawns (the `edit/kill.rs:604-612` contract). `style` is the
/// `WorldGen.PlaceTile(..., style)` placement style (0 on the legacy
/// [`place_tile`]/[`place_tile_with_entities`] wrappers, the item/packet
/// style on [`place_legacy_tile`]).
#[allow(clippy::too_many_arguments)]
fn place_tile_with_entities_collect(
    world: &mut World,
    x: i32,
    y: i32,
    kind: u16,
    style: i32,
    entity_free: bool,
    rng: &mut UnifiedRandom,
    kills: &mut Vec<super::TileKill>,
    forced: bool,
) -> bool {
    // `WorldGen.cs:59946-59949` - `if (num >= TileID.Count) return false;`,
    // the very first gate: an out-of-range kind from the net packet 17 read
    // (`:1165-1174`, `e.value` is an arbitrary `i16`) used to land in the
    // write below and then panic on `LARGE_FRAMES[kind]` during the re-frame
    // (`framing.rs:1453`). Vanilla refuses before touching the cell.
    if kind as usize >= crate::tiledata::TILE_COUNT {
        return false;
    }
    // S1-P-i42 — the torch family rides its own arm (`WorldGen.PlaceTile`
    // case 4, style 0): the support gate + the liquid gate + `frameY =
    // 22 * style` + `CheckTorch`, exactly like the item-use path
    // (`place_item_tile`). The pre-fix legacy write placed a torch with NO
    // support gate and frameY 0; the dev `TR_PLACE` hook and the liquid-merge
    // caller now judge a torch the same way vanilla does.
    if kind == 4 {
        return place_torch_collect(world, x, y, style, kills);
    }
    let Some(t) = world.tile(x, y).copied() else {
        return false;
    };
    // B3-21 - `WorldGen.PlaceTile` (`WorldGen.cs:59939-60892`) has NO wall
    // gate: blocks/torches/platforms/planters place in front of the
    // unbreakable dungeon/echo wall 350 too. (`CanKillTile`'s 350 test is a
    // BREAK-side gate, not a placement one.)
    // `WorldGen.cs:59959-59969` - the pre-gate type rewrites (grass seeds
    // onto jungle/mushroom grass become the hallowed variants).
    let mut num = kind;
    if t.active() {
        if num == 23 && t.kind == 59 {
            num = 661;
        }
        if num == 199 && t.kind == 59 {
            num = 662;
        }
    }
    let solid = (num as usize) < crate::tiledata::TILE_COUNT && td::TILE_SOLID.has(num);
    // `:59970-59971` - the occupancy gate: an empty cell, a non-solid kind, or
    // the convert-on-place family (grass seeds / mowed grass / moss) onto its
    // matching block. B3-6: the port used to refuse every active cell, so
    // grass/moss seeds could never be planted.
    let convert = (num == 23 && t.kind == 0 && t.active())
        || (num == 199 && t.kind == 0 && t.active())
        || (num == 2 && t.kind == 0 && t.active())
        || (num == 109 && t.kind == 0 && t.active())
        || (num == 60 && t.kind == 59 && t.active())
        || (num == 661 && t.kind == 59 && t.active())
        || (num == 662 && t.kind == 59 && t.active())
        || (num == 70 && t.kind == 59 && t.active())
        || (num == 633 && t.kind == 57 && t.active())
        || (td::TILE_MOSS.has(num) && (t.kind == 1 || t.kind == 38) && t.active());
    // `:59970` — `Collision.EmptyTile` is the tile half (`!t.active()`) AND
    // the entity half (no player/NPC rectangle); `!solid` and the convert
    // arms bypass it. The core `World` carries no entity list, so
    // `entity_free` holds the entity half an aware caller would compute
    // (`place_tile` passes true — see [`place_tile_with_entities`]).
    let empty = !t.active() && entity_free;
    // `WorldGen.cs:59970` — the `forced` disjunct ahead of `Collision.EmptyTile`
    // bypasses this occupancy gate only; the post-gate arm checks below still
    // run.
    if !(forced || empty || !solid || convert) {
        return false;
    }
    // The post-gate equality checks (`:59972-60007`).
    if num == 23 && (t.kind != 0 || !t.active()) {
        return false;
    }
    if num == 199 && (t.kind != 0 || !t.active()) {
        return false;
    }
    if num == 2 && (t.kind != 0 || !t.active()) {
        return false;
    }
    if num == 109 && (t.kind != 0 || !t.active()) {
        return false;
    }
    if num == 60 && (t.kind != 59 || !t.active()) {
        return false;
    }
    if num == 661 && (t.kind != 59 || !t.active()) {
        return false;
    }
    if num == 662 && (t.kind != 59 || !t.active()) {
        return false;
    }
    if num == 70 && (t.kind != 59 || !t.active()) {
        return false;
    }
    if num == 633 && (t.kind != 57 || !t.active()) {
        return false;
    }
    // `:60008-60027` - the moss rewrite: a moss item on mossy stone (1) or
    // mossy brick (38); the brick family maps to its mossy counterpart.
    if td::TILE_MOSS.has(num) {
        if !((t.kind == 1 || t.kind == 38) && t.active()) {
            return false;
        }
        if t.kind == 38 {
            num = match num {
                381 => 517,
                534 => 535,
                536 => 537,
                539 => 540,
                625 => 626,
                627 => 628,
                _ => 512 + num - 179,
            };
        }
    }
    // `:60028-60046` — the tile-81 (coral) anchor: the cell above must be
    // inactive and the cell below active, solid, un-sloped and not a half
    // brick. The C# creates a null cell as a fresh inactive one first.
    if num == 81 {
        let above_ok = world.tile(x, y - 1).is_none_or(|t| !t.active());
        let below_ok = world.tile(x, y + 1).is_some_and(|t| {
            t.active() && is_solid_kind(t.kind) && !t.half_brick() && t.slope() == 0
        });
        if !above_ok || !below_ok {
            return false;
        }
    }
    // `:60047-60050` — a drip tile refuses when the cell above is null (the C#
    // reads a fresh inactive cell) or carries a bottom slope.
    if td::SET_IS_A_DRIP_TILE.has(num)
        && world.tile(x, y - 1).is_none_or(|t| t.bottom_slope())
    {
        return false;
    }
    // `:60051-60068` — a liquid-filled cell refuses the listed kinds. The
    // torch arm routes above (`place_torch` owns its `WaterPlacement` gate);
    // the `tile.checkingLiquid()` half is the runtime-published
    // `World::checking_liquid` snapshot (`World::is_checking_liquid`).
    if (t.liquid > 0 || world.is_checking_liquid(x, y))
        && matches!(
            num,
            3 | 20
                | 24
                | 27
                | 32
                | 51
                | 69
                | 72
                | 201
                | 352
                | 529
                | 624
                | 700
                | 637
                | 656
                | 701
                | 697
        )
    {
        return false;
    }
    let i = world.index(x, y);
    // `:60070-60079` — `Clear(Tile | TilePaint | Slope)` (`Tile.cs:744-790`)
    // runs only on an INACTIVE cell: it resets type/frames/paint/coating/
    // slope/half-brick, while the wall, liquid, wiring and the Actuator/
    // `inActive` bits survive. Starting from the occupant mirrors that mask
    // instead of rebuilding a fresh `Tile` (the port used to drop every flag
    // but the liquid kind and write the `-1` frame sentinel — F6/F4).
    let mut tile: Tile = t;
    if !t.active() {
        // `Tile.Clear(TileDataType.Tile)` resets `type = 0` (`Tile.cs:748`).
        tile.kind = 0;
        tile.frame_x = 0;
        tile.frame_y = 0;
        tile.set_paint(0);
        tile.flags &= !crate::tile::FLAG_FULLBRIGHT;
        world.set_invisible_block(x, y, false); // `ClearBlockPaintAndCoating`
        tile.set_slope(0);
        tile.flags &= !crate::tile::FLAG_HALF_BRICK;
    } else if crate::tiledata::SET_RESETS_HALF_BRICK_PLACEMENT_ATTEMPT.has(num)
        && !world
            .frame_important
            .get(t.kind as usize)
            .copied()
            .unwrap_or(false)
    {
        // `:60074-60079` — the ACTIVE-cell reset: half-brick + frames only,
        // and only when the occupant is not frame-important. The convert-on-
        // place kinds are excluded from the set (`TileID.cs:497`), so their
        // paint/coating/slope survive (B5).
        tile.flags &= !crate::tile::FLAG_HALF_BRICK;
        tile.frame_x = 0;
        tile.frame_y = 0;
    }
    // `:60080-60103` — the Abigail-flower (624/700) and glow-tulip (656/701)
    // arms sit BEFORE the flower arm in the C# `else if` chain and write
    // NOTHING when the occupancy/cut/`BreakableWhenPlacing` gate or the ground
    // predicate fails (a18-p1-2). The prepared `tile` copy is committed first:
    // the `:60070-60079` Clear / half-brick reset mutates the live cell before
    // the arm runs, and a refusal leaves the cleared cell behind.
    if matches!(num, 624 | 700) {
        world.tiles[i] = tile;
        let reachable = !tile.active()
            || crate::tileobject::tile_cut(tile.kind)
            || td::SET_BREAKABLE_WHEN_PLACING.has(tile.kind);
        if reachable && abigail_ground_below(world, x, y) {
            let cell = &mut world.tiles[i];
            cell.kind = num;
            cell.flags |= crate::tile::FLAG_ACTIVE;
            cell.flags &= !crate::tile::FLAG_HALF_BRICK;
            cell.set_slope(0);
            cell.frame_x = 0;
            cell.frame_y = 0;
        }
        let placed = world.tiles[i].active();
        if placed || world.tiles[i] != t {
            touch(world, x, y);
        }
        if placed {
            square_tile_frame_into(world, x, y, kills);
        }
        return placed;
    }
    if matches!(num, 656 | 701) {
        world.tiles[i] = tile;
        let reachable = !tile.active()
            || crate::tileobject::tile_cut(tile.kind)
            || td::SET_BREAKABLE_WHEN_PLACING.has(tile.kind);
        if reachable && crate::worldgen::valid_ground_below(world, x, y) {
            let cell = &mut world.tiles[i];
            cell.kind = num;
            cell.flags |= crate::tile::FLAG_ACTIVE;
            cell.flags &= !crate::tile::FLAG_HALF_BRICK;
            cell.set_slope(0);
            cell.frame_x = 0;
            cell.frame_y = 0;
        }
        let placed = world.tiles[i].active();
        if placed || world.tiles[i] != t {
            touch(world, x, y);
        }
        if placed {
            square_tile_frame_into(world, x, y, kills);
        }
        return placed;
    }
    // `:60104-60178` — the FLOWER arm: kinds 3/24/110/201/637 run the shared
    // growth write ([`crate::growth::place_flower_tile`]: the
    // `IsFitToPlaceFlowerIn` soil gate, the 24→32 / 201→352 thorn conversions
    // at `Next(13)`, the planter-box style list and the wall-gated frame
    // rolls) INSTEAD of the generic default write below. The `genRand` draws
    // are the arm's own chain, drawn from the caller's active stream.
    if matches!(num, 3 | 24 | 110 | 201 | 637) {
        // `Tile` is a class in the C#: the `:60070-60079` `Clear`/half-brick
        // reset mutates the live `Main.tile[i, j]` before the arm runs, and
        // the arm then writes that same cell. Commit the prepared copy first
        // so the arm starts from the cleared state and a refusal leaves the
        // cleared cell behind, exactly like the C#.
        world.tiles[i] = tile;
        crate::growth::place_flower_tile(world, x, y, num, rng);
        // `:60852-60859` — the tail runs only when the cell ends active:
        // `TruncatesWalls` (54/328/459/748 — never a flower kind) would run
        // `SquareWallFrame`, then `SquareTileFrame` and `result = true`. A
        // refusal on an empty cell leaves it inactive → `false`; an
        // already-active occupant survives the refusal → it re-frames and
        // answers `true`, like the C#.
        let placed = world.tiles[i].active();
        if placed || world.tiles[i] != t {
            touch(world, x, y);
        }
        if placed {
            square_tile_frame_into(world, x, y, kills);
        }
        return placed;
    }
    // `:60813-60817` — the tile-81 (coral) case: the style variant is a
    // `genRand.Next(6)` draw (`frameX = 26 * Next(6)`), and
    // `Main.tileFrameImportant[81]` is a boot static (`Main.cs:7970`), so the
    // re-frame keeps the drawn column instead of clobbering it (a18-p1-3 /
    // a18-pt2-3; the dedicated gen lane draws the same at `ocean.rs:2282`).
    if num == 81 {
        tile.frame_x = (26 * rng.next_max(6)) as i16;
        tile.kind = num;
        tile.flags |= crate::tile::FLAG_ACTIVE;
        ensure_frame_important(world, 81);
        world.tiles[i] = tile;
        touch(world, x, y);
        square_tile_frame_into(world, x, y, kills);
        return true;
    }
    // `:60179-60227` — the vine arm (61): the cell below must be active,
    // flat (slope 0, not half brick) and mud 60 or jungle grass 226; the
    // genRand chain keeps its exact draw order (the `& flag2` terms do NOT
    // short-circuit the draw). A miss writes nothing.
    if num == 61 {
        world.tiles[i] = tile;
        let below = world.tile(x, y + 1).copied();
        let supported = y + 1 < world.height
            && below.is_some_and(|b| {
                b.active()
                    && b.slope() == 0
                    && !b.half_brick()
                    && (b.kind == 60 || b.kind == 226)
            });
        if supported {
            let b = below.unwrap_or_default();
            let flag = b.kind == 226;
            let mut flag2 =
                (y as f64) > world.rock_layer || world.seeds.contains(crate::seeds::SeedFlags::REMIX);
            if flag {
                flag2 = false;
            }
            if rng.next_max(16) == 0 && (y as f64) > world.world_surface && !flag {
                {
                    let cell = &mut world.tiles[i];
                    cell.flags |= crate::tile::FLAG_ACTIVE;
                    cell.kind = 69;
                }
                square_tile_frame_into(world, x, y, kills);
            } else if (rng.next_max(60) == 0) & flag2 {
                let cell = &mut world.tiles[i];
                cell.flags |= crate::tile::FLAG_ACTIVE;
                cell.kind = num;
                cell.frame_x = 144;
            } else if (rng.next_max(230) == 0) & flag2 {
                let cell = &mut world.tiles[i];
                cell.flags |= crate::tile::FLAG_ACTIVE;
                cell.kind = num;
                cell.frame_x = 162;
            } else if rng.next_max(15) == 0 && !flag {
                let fx = if rng.next_max(3) != 0 {
                    rng.next_max(2) * 18 + 108
                } else {
                    rng.next_max(13) * 18 + 180
                };
                let cell = &mut world.tiles[i];
                cell.flags |= crate::tile::FLAG_ACTIVE;
                cell.kind = num;
                cell.frame_x = fx as i16;
            } else {
                let fx = rng.next_max(6) * 18;
                let cell = &mut world.tiles[i];
                cell.flags |= crate::tile::FLAG_ACTIVE;
                cell.kind = num;
                cell.frame_x = fx as i16;
            }
        }
        let placed = world.tiles[i].active();
        if placed || world.tiles[i] != t {
            touch(world, x, y);
        }
        if placed {
            square_tile_frame_into(world, x, y, kills);
        }
        return placed;
    }
    // `:60277-60287` — the crystal shard (129): the multi-directional anchor
    // gate + style column.
    if num == 129 {
        return place_crystal_shard(world, x, y, style, kills);
    }
    // `:60288-60299` — the exposed-gems arm (178): the multi-directional
    // anchor gate, `frameX = style * 18`, then `frameY = genRand.Next(3) * 18`.
    if num == 178 {
        world.tiles[i] = tile;
        let placed = if check_and_adjust_multi_directional_tile(world, x, y).is_some() {
            let fy = (rng.next_max(3) * 18) as i16;
            let cell = &mut world.tiles[i];
            cell.kind = num;
            cell.flags |= crate::tile::FLAG_ACTIVE;
            cell.frame_x = (style * 18) as i16;
            cell.frame_y = fy;
            // A06-0078 / `WorldGen.cs:60296` — the arm's own SquareTileFrame;
            // the common tail (`:60857`) then runs the second 3x3 pass.
            square_tile_frame_into(world, x, y, kills);
            true
        } else {
            world.tiles[i].active()
        };
        if placed || world.tiles[i] != t {
            touch(world, x, y);
        }
        if placed {
            square_tile_frame_into(world, x, y, kills);
        }
        return placed;
    }
    // `:60300-60318` — the moss-gem arm (184): a solid moss / moss-brick
    // neighbour writes the tile with `frameY = genRand.Next(3) * 18`; the
    // two tests are independent (`if` then `if`), each draws its own roll and
    // runs its own `SquareTileFrame`.
    if num == 184 {
        world.tiles[i] = tile;
        let neighbours = [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)];
        let any_moss = neighbours.iter().any(|&(nx, ny)| {
            world.tile(nx, ny).is_some_and(|n| {
                td::TILE_MOSS.has(n.kind) && crate::edit::solid_tile(world, nx, ny)
            })
        });
        if any_moss {
            let fy = (rng.next_max(3) * 18) as i16;
            let cell = &mut world.tiles[i];
            cell.kind = num;
            cell.flags |= crate::tile::FLAG_ACTIVE;
            cell.frame_x = (style * 18) as i16;
            cell.frame_y = fy;
            square_tile_frame_into(world, x, y, kills);
        }
        let any_moss_brick = neighbours.iter().any(|&(nx, ny)| {
            world.tile(nx, ny).is_some_and(|n| {
                td::SET_TILE_MOSS_BRICK.has(n.kind) && crate::edit::solid_tile(world, nx, ny)
            })
        });
        if any_moss_brick {
            let fy = (rng.next_max(3) * 18) as i16;
            let cell = &mut world.tiles[i];
            cell.kind = num;
            cell.flags |= crate::tile::FLAG_ACTIVE;
            cell.frame_x = (style * 18) as i16;
            cell.frame_y = fy;
            square_tile_frame_into(world, x, y, kills);
        }
        let placed = world.tiles[i].active();
        if placed || world.tiles[i] != t {
            touch(world, x, y);
        }
        if placed {
            square_tile_frame_into(world, x, y, kills);
        }
        return placed;
    }
    // `:60347-60352` — the trap arm (137).
    if num == 137 {
        return place_trap(world, x, y, style, forced, entity_free, kills);
    }
    // `:60353-60372` / `:60374-60393` — the hanging-decor arms 136/442: a
    // supported side or floor writes the tile; 136 additionally accepts a
    // walled cell (`tile.wall > 0`).
    if num == 136 || num == 442 {
        world.tiles[i] = tile;
        let supported = decoration_side_or_floor_support(world, x, y)
            || (num == 136 && world.tiles[i].wall > 0);
        if supported {
            let cell = &mut world.tiles[i];
            cell.kind = num;
            cell.flags |= crate::tile::FLAG_ACTIVE;
        }
        let placed = world.tiles[i].active();
        if placed || world.tiles[i] != t {
            touch(world, x, y);
        }
        if placed {
            square_tile_frame_into(world, x, y, kills);
        }
        return placed;
    }
    // The existing item-route arms (`:60639-60642` 227, `:60818-60822` 19,
    // `:60823-60826` 380, `:60828-60830` 314): direct `place_tile` callers
    // (style 0) reuse the same helpers as the item dispatcher instead of the
    // plain default write.
    if num == 227 {
        return place_dye_item(world, x, y, style, kills);
    }
    if num == 19 {
        return place_platform(world, x, y, style, forced, entity_free, kills);
    }
    if num == 380 {
        return place_planter_box(world, x, y, style, forced, entity_free, kills);
    }
    if num == 314 {
        return place_track(world, x, y, style, kills);
    }
    // `:60228-60231` — lily pad (518): `PlaceLilyPad(i, j)`.
    if num == 518 {
        let Some(prev) = legacy_pre_clear(world, x, y, 518) else {
            return false;
        };
        let _ = crate::worldgen::place_lily_pad(world, x, y, rng);
        return finish_legacy_arm_tail(world, x, y, prev, kills);
    }
    // `:60232-60235` — cattail (519): `PlaceCatTail(i, j)`.
    if num == 519 {
        let Some(prev) = legacy_pre_clear(world, x, y, 519) else {
            return false;
        };
        let _ = crate::growth::place_cat_tail_runtime(world, x, y, rng);
        return finish_legacy_arm_tail(world, x, y, prev, kills);
    }
    // `:60236-60239` — sea oat (529): `PlantSeaOat(i, j)`.
    if num == 529 {
        let Some(prev) = legacy_pre_clear(world, x, y, 529) else {
            return false;
        };
        let _ = crate::growth::plant_sea_oat_runtime(world, x, y, rng);
        return finish_legacy_arm_tail(world, x, y, prev, kills);
    }
    // `:60240-60243` — bamboo (571): `PlaceBamboo(i, j)`.
    if num == 571 {
        let Some(prev) = legacy_pre_clear(world, x, y, 571) else {
            return false;
        };
        let _ = crate::growth::place_bamboo(world, x, y, rng);
        return finish_legacy_arm_tail(world, x, y, prev, kills);
    }
    // `:60244-60247` — underwater plant (549): `PlaceUnderwaterPlant(549, i, j)`.
    if num == 549 {
        let Some(prev) = legacy_pre_clear(world, x, y, 549) else {
            return false;
        };
        crate::growth::place_underwater_plant_runtime(world, 549, x, y, rng);
        return finish_legacy_arm_tail(world, x, y, prev, kills);
    }
    // `:60248-60275` — the 71 mushroom-grass arm: a deep column runs
    // `PlaceCatTail` (an in-world result ends the arm at runtime); the
    // out-of-world fallback writes the plain 71 with `frameX = Next(5) * 18`.
    if num == 71 {
        let Some(prev) = legacy_pre_clear(world, x, y, 71) else {
            return false;
        };
        let below_ok = y + 1 < world.height
            && world.tile(x, y + 1).is_some_and(|t| {
                t.active() && t.slope() == 0 && !t.half_brick() && t.kind == 70
            });
        if below_ok {
            let mut point = (-1, -1);
            if (y as f64) > world.world_surface {
                point = crate::growth::place_cat_tail_runtime(world, x, y, rng);
            }
            let in_world = point.0 >= 0
                && point.1 >= 0
                && point.0 < world.width
                && point.1 < world.height;
            // `:60259-60267` is the `isGeneratingOrLoadingWorld` branch (never
            // true on the runtime edit route).
            if !in_world {
                let frame_x = (rng.next_max(5) * 18) as i16;
                if let Some(cell) = world.tile_mut(x, y) {
                    cell.flags |= crate::tile::FLAG_ACTIVE;
                    cell.kind = 71;
                    cell.frame_x = frame_x;
                }
            }
        }
        return finish_legacy_arm_tail(world, x, y, prev, kills);
    }
    // `:60509-60519` — the 149 multi-directional arm: the anchor gate, then
    // `frameX = 18 * style`, active + type.
    if num == 149 {
        let Some(prev) = legacy_pre_clear(world, x, y, 149) else {
            return false;
        };
        if check_and_adjust_multi_directional_tile(world, x, y).is_some() {
            let idx = world.index(x, y);
            let cell = &mut world.tiles[idx];
            cell.flags |= crate::tile::FLAG_ACTIVE;
            cell.kind = 149;
            cell.frame_x = (18 * style) as i16;
            ensure_frame_important(world, 149);
        }
        return finish_legacy_arm_tail(world, x, y, prev, kills);
    }
    // `:60753-60755` — clay pot (28): `PlacePot(i, j, 28, genRand.Next(4))`,
    // then `SquareTileFrame(i, j)` (the common tail reframes an active cell).
    if num == 28 {
        let Some(prev) = legacy_pre_clear(world, x, y, 28) else {
            return false;
        };
        let style = rng.next_max(4) as i32;
        let _ = place_pot_runtime(world, x, y, 28, style, rng);
        return finish_legacy_arm_tail(world, x, y, prev, kills);
    }
    // The remaining `WorldGen.PlaceTile` arms (`WorldGen.cs:60319-60850`): the
    // multi-tile furniture families route to the shared `WorldGen.Place*`
    // wrappers ([`legacy_furniture_arm`]); kinds whose helper is not yet
    // runtime-ported reserve the cell instead of silently taking the
    // single-tile default write below. The common tail (`:60852-60859`) runs
    // on the cell state the arm left.
    if legacy_furniture_arm(world, x, y, num, style, rng, &tile) {
        let placed = world.tiles[i].active();
        if placed || world.tiles[i] != t {
            touch(world, x, y);
        }
        if placed {
            square_tile_frame_into(world, x, y, kills);
        }
        return placed;
    }
    // `:60234-60248` — the default arm (active + type), then the 53/396/397
    // paint arm (`:60834-60843`): `RainbowSandAndBlackSandWalls`
    // (`SpecialSeedFeatures.cs:93` = `Main.onlyShimmerOceanWorlds`,
    // `Main.cs:2873-2883`) is checked BEFORE the anniversary `color(7)` arm.
    tile.kind = num;
    tile.flags |= crate::tile::FLAG_ACTIVE;
    if matches!(num, 53 | 396 | 397) {
        if only_shimmer_ocean_worlds(world) {
            tile.set_paint(super::replace::rainbow_paint_id(x, y, true));
        } else if world.seeds.contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY)
            && !world.seeds.intersects(
                crate::seeds::SeedFlags::REMIX
                    | crate::seeds::SeedFlags::NOT_THE_BEES
                    | crate::seeds::SeedFlags::DONT_STARVE,
            )
        {
            tile.set_paint(7);
        }
    }
    world.tiles[i] = tile;
    // `:60854-60857` — the `TruncatesWalls` wall re-frame (`SquareWallFrame`)
    // runs before the tile frame (`TruncatesWalls = {54, 328, 459, 748}`,
    // `TileID.cs:365`; a18-p1-7).
    if td::SET_TRUNCATES_WALLS.has(num) {
        // `SquareWallFrame(i, j)` (`WorldGen.cs:81707-81717`) is the 3x3
        // nine-`WallFrame` walk, so the radius is 1 (not the radius-2 5x5).
        framing::reframe_walls_area(world, x, y, 1, true);
    }
    touch(world, x, y);
    // `WorldGen.cs:60852-60859` — the tail: `if (tile.active()) { … SquareTileFrame(i, j);
    // result = true; }`. The cell is active after the write, so the re-frame runs
    // and the answer is `true`. The torch family already routed to `place_torch`
    // above (`SET_TORCHES` is `{4}` alone, `tiledata/sets.rs:950`), so a
    // `CheckTorch` tail can never fire here (a18-p1-5: the old `kept` guard was
    // dead — the table carries no second torch kind).
    // `SquareTileFrame(i, j)` (`WorldGen.cs:81694-81705`) is the exact 3x3
    // walk; the radius-2 `after_edit` superset would touch 16 extra cells.
    square_tile_frame_into(world, x, y, kills);
    true
}

/// The FORCED-placement route — `WorldGen.PlaceTile(i, j, Type, mute,
/// forced: true, plr: -1, style: 0)` (`WorldGen.cs:59939-60870`) for the
/// falling-block family's death placement (`Projectile.cs:77545`, W4-d1
/// retire — the forced flag's exact bypass set, censused whole).
///
/// The forced flag is the FIRST disjunct of the `:59373` gate, so it
/// bypasses `Collision.EmptyTile` (`Collision.cs:1359-1381` — the active
/// occupant AND the player/NPC rectangle overlap scan) and the port's
/// wall-unbreakable refusal (the `place_tile` head's `CanKillTile`-derived
/// gate — the C# `PlaceTile` carries no such refusal at all). The
/// `:59375-59430` grass-on-dirt/moss rewrites never match a served kind
/// (53/112/116/123/224/234/59/57/330-333/495/0 — no 2/23/60/70/109/199/
/// 633/661/662, no `Main.tileMoss` member); the `:60047` drip gate and the
/// `:60051-60068` liquid refusals never match either (no torch, no
/// 3/20/24/27/32/51/69/72/201/352/529/624/637/656/697/700/701). The cell
/// gate is the caller's (`Kill_ExplodeTiles`'s `!Main.tile[..].active()`
/// `:77516` — the forced route itself does NOT re-check occupancy). The
/// port serves the free-cell shape (the only caller today) and, if an
/// occupied cell is ever passed, starts from the occupant and mirrors the
/// C# active branch (no `Clear`; the `:59477`
/// `ResetsHalfBrickPlacementAttempt` reset only for a non-frame-important
/// occupant), so the occupant's paint/coating/slope survive exactly as in
/// the `place_tile` write.
///
/// The write is the legacy default arm (`:60234-60250`: `active = true`,
/// `type = num`): the `:60070-60073` `Clear(Tile | TilePaint | Slope)` on
/// the free cell (the stale frames/paint/slope wipe — the liquid and wall
/// survive, the `place_tile` precedent), then the type write with the
/// frames left for the tail's `SquareTileFrame` (`:60854-60858`, the
/// exact 3x3 `SquareTileFrame` — the `TruncatesWalls` `SquareWallFrame`
/// never fires for a served kind). The 53/396/397 paint arms
/// (`:60834-60843`) ride the world's seed flags: the rainbow paint
/// (`SpecialSeedFeatures.RainbowSandAndBlackSandWalls` =
/// `Main.onlyShimmerOceanWorlds`, `Main.cs:2873-2883`) is checked first and
/// paints `GetRainbowPaintIDForPosition(i, j, wiggly: true)`; otherwise the
/// anniversary `color(7)` needs `tenthAnniversaryWorld &&
/// !remixWorld && !notTheBeesWorld && !dontStarveWorld` — ported verbatim
/// over `world.seeds`. The `:60263-60290` sound/dust tail is the caller's
/// (the falling arm queues the `place_tile_sound` cue on the pool's sound
/// intent — the `mute: false` arm; the 22/140 dust never matches).
pub fn place_tile_forced(world: &mut World, x: i32, y: i32, kind: u16) -> bool {
    place_tile_forced_collect(world, x, y, kind, &mut Vec::new())
}

/// [`place_tile_forced`] with the caller's kill collector: the tail
/// `SquareTileFrame` → `CheckTorch` torch removals (`WorldGen.cs:87772`)
/// ride back as `ObjectDrop` records (`edit/kill.rs:604-612` contract).
fn place_tile_forced_collect(
    world: &mut World,
    x: i32,
    y: i32,
    kind: u16,
    kills: &mut Vec<super::TileKill>,
) -> bool {
    // `:59349-59352` — `num >= TileID.Count` refuses; `:59354` the bounds.
    if kind as usize >= crate::tiledata::TILE_COUNT || !world.in_bounds(x, y) {
        return false;
    }
    // `:59345-59348` — the gen-time 488 refusal (`isGeneratingOrLoadingWorld`)
    // never fires at runtime (the flag folds false).
    let i = world.index(x, y);
    let prev = world.tiles[i];
    // `:60070-60073` — `Clear(Tile | TilePaint | Slope)` on the free cell
    // (`Tile.cs:744-790`): the wall, liquid, wiring and the Actuator/
    // `inActive` bits survive. Starting from the occupant keeps those bits
    // instead of rebuilding a fresh `Tile` (F6).
    let mut tile = prev;
    if !prev.active() {
        tile.frame_x = 0;
        tile.frame_y = 0;
        tile.set_paint(0);
        tile.flags &= !crate::tile::FLAG_FULLBRIGHT;
        world.set_invisible_block(x, y, false); // `ClearBlockPaintAndCoating`
        tile.set_slope(0);
        tile.flags &= !crate::tile::FLAG_HALF_BRICK;
    } else if crate::tiledata::SET_RESETS_HALF_BRICK_PLACEMENT_ATTEMPT.has(kind)
        && !world
            .frame_important
            .get(prev.kind as usize)
            .copied()
            .unwrap_or(false)
    {
        // `:59477-59482` — the active-cell reset, mirroring the plain route.
        tile.flags &= !crate::tile::FLAG_HALF_BRICK;
        tile.frame_x = 0;
        tile.frame_y = 0;
    }
    // `:60234-60247` — the default arm, then the sand paint arm
    // (`:60834-60843`): the rainbow branch
    // (`RainbowSandAndBlackSandWalls` = `Main.onlyShimmerOceanWorlds`) first,
    // then the anniversary `color(7)` arm.
    tile.kind = kind;
    tile.flags |= crate::tile::FLAG_ACTIVE;
    if matches!(kind, 53 | 396 | 397) {
        if only_shimmer_ocean_worlds(world) {
            tile.set_paint(super::replace::rainbow_paint_id(x, y, true));
        } else if world.seeds.contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY)
            && !world.seeds.intersects(
                crate::seeds::SeedFlags::REMIX
                    | crate::seeds::SeedFlags::NOT_THE_BEES
                    | crate::seeds::SeedFlags::DONT_STARVE,
            )
        {
            tile.set_paint(7);
        }
    }
    world.tiles[i] = tile;
    // `:60257-60260` — `if (TileID.Sets.TruncatesWalls[tile.type])
    // SquareWallFrame(i, j);` (a18-p1-7; no served kind is in the set today,
    // but the tail is the C# shape and a future kind needs it).
    if td::SET_TRUNCATES_WALLS.has(kind) {
        framing::reframe_walls_area(world, x, y, 1, true);
    }
    touch(world, x, y);
    // `:60255-60262` — the tile is active: the SquareTileFrame re-frame
    // (the served kinds are not frame-important — the generic block chain
    // assigns the merge frames). `result = true` (`:60262`). Exact 3x3
    // `SquareTileFrame` (`WorldGen.cs:81694-81705`), not the radius-2
    // `after_edit` superset.
    square_tile_frame_into(world, x, y, kills);
    true
}

/// The item-use placement route (`Player.PlaceThing_Tiles_TryPlacing`,
/// `Player.cs:40156-40180`, entering `PlaceThing_Tiles_PlaceIt` :40505): a tile
/// with registered `TileObjectData` (`TileObjectData.CustomPlace`,
/// `TileObjectData.cs:5016`) is placed through `TileObject.CanPlace`/`Place`;
/// tile 82 is registered but explicitly excluded from that route (:40164) and
/// the rest keeps the legacy `WorldGen.PlaceTile` paths (`WorldGen.cs:59939`):
/// the `Main.tileAlch` kinds through `PlaceAlch` (`WorldGen.cs:45818`), tile 380
/// through its own case (`WorldGen.cs:60823-60826`), everything else through the legacy
/// single-tile write. `style` is the item's `placeStyle`, `dir` the player
/// direction (`Player.direction`: -1 left, 1 right). `false` = refused, the
/// world is unchanged.
pub fn place_item_tile(world: &mut World, x: i32, y: i32, kind: u16, style: i32, dir: i32) -> bool {
    let mut rng = super::kill::legacy_gen_rng(world);
    place_item_tile_with_rng(world, x, y, kind, style, dir, &mut rng)
}

/// [`place_item_tile`] with the caller's ACTIVE `genRand` stream threaded in:
/// the `WorldGen.PlaceTile` flower arm (`WorldGen.cs:59507-59581`) draws its
/// 24/201 thorn and frame rolls from it. The edit path passes its
/// `UpdatePlayers` stream here; the plain wrapper feeds the
/// [`super::kill::legacy_gen_rng`] stand-in.
pub fn place_item_tile_with_rng(
    world: &mut World,
    x: i32,
    y: i32,
    kind: u16,
    style: i32,
    dir: i32,
    rng: &mut UnifiedRandom,
) -> bool {
    place_item_tile_impl(world, x, y, kind, style, dir, &mut Vec::new(), rng, &[], false, &mut Vec::new())
}

/// [`place_item_tile`] returning the `KillTile` records the object route's
/// cut/breakable-cell loop produced (B2-6). `None` = the placement was refused.
pub fn place_item_tile_kills(
    world: &mut World,
    x: i32,
    y: i32,
    kind: u16,
    style: i32,
    dir: i32,
) -> Option<Vec<super::TileKill>> {
    let mut rng = super::kill::legacy_gen_rng(world);
    place_item_tile_kills_with_rng(world, x, y, kind, style, dir, &mut rng)
}

/// [`place_item_tile_kills`] with the caller's ACTIVE `genRand` stream
/// threaded in (the player's item-use route: `editing.rs` hands it the
/// `UpdatePlayers` stream, so the flower arm's draws match C#).
pub fn place_item_tile_kills_with_rng(
    world: &mut World,
    x: i32,
    y: i32,
    kind: u16,
    style: i32,
    dir: i32,
    rng: &mut UnifiedRandom,
) -> Option<Vec<super::TileKill>> {
    place_item_tile_kills_impl(world, x, y, kind, style, dir, rng, &[], false)
}

/// [`place_item_tile_kills_with_rng`] with the live player hitboxes threaded
/// in for `Player.PlaceThing_Tiles_BlockPlacementIfOverPlayers`
/// (`Player.cs:41826-41886`). Each box is `(x, y, width, height)` in world
/// pixels of an active, non-dead, non-ghost player (the C# `Player.Hitbox`).
/// An empty slice keeps the legacy pass-through (used by callers with no
/// entity roster).
pub fn place_item_tile_kills_with_rng_players(
    world: &mut World,
    x: i32,
    y: i32,
    kind: u16,
    style: i32,
    dir: i32,
    rng: &mut UnifiedRandom,
    players: &[(f32, f32, f32, f32)],
) -> Option<Vec<super::TileKill>> {
    place_item_tile_kills_impl(world, x, y, kind, style, dir, rng, players, false)
}

/// [`place_item_tile_kills_with_rng_players`] with the `WorldGen.PlaceTile`
/// `forced` flag threaded through the legacy/special arms (`WorldGen.cs:59970`):
/// `forced = true` bypasses ONLY the occupancy refusal of the special arms
/// (platform 19 / planter box 380 / trap 137) like the C# `forced` disjunct;
/// every arm's own post-gate refusal (torch support, liquid, alch soil, ...) is
/// kept.
pub fn place_item_tile_kills_with_rng_players_forced(
    world: &mut World,
    x: i32,
    y: i32,
    kind: u16,
    style: i32,
    dir: i32,
    rng: &mut UnifiedRandom,
    players: &[(f32, f32, f32, f32)],
    forced: bool,
) -> Option<Vec<super::TileKill>> {
    place_item_tile_kills_impl(world, x, y, kind, style, dir, rng, players, forced)
}

/// The DIRECT `WorldGen.PlaceTile` entry for the net `17` action-1 replay
/// (`MessageBuffer.cs:1225`: `WorldGen.PlaceTile(num189, num190, num191,
/// mute: false, forced, -1, num192)`): C# calls `WorldGen.PlaceTile` straight,
/// NOT `Player.PlaceThing_Tiles_TryPlacing`, so the `TileObjectData.CustomPlace`
/// registry route (`routes_through_tile_object`, `Player.cs:40164`) never runs
/// for the packet — every kind takes the legacy arm chain (`place_legacy_tile`,
/// `WorldGen.cs:59939-60891`). `dir` is not a `WorldGen.PlaceTile` parameter
/// (the C# `plr = -1` only folds to the `Place4x2` direction 1 inside the
/// legacy arms). A06-0031.
pub fn place_legacy_tile_kills_with_rng_players_forced(
    world: &mut World,
    x: i32,
    y: i32,
    kind: u16,
    style: i32,
    rng: &mut UnifiedRandom,
    players: &[(f32, f32, f32, f32)],
    forced: bool,
) -> Option<Vec<super::TileKill>> {
    let mut kills = Vec::new();
    if place_legacy_tile(world, x, y, kind, style, &mut kills, rng, players, forced) {
        Some(kills)
    } else {
        None
    }
}

fn place_item_tile_kills_impl(
    world: &mut World,
    x: i32,
    y: i32,
    kind: u16,
    style: i32,
    dir: i32,
    rng: &mut UnifiedRandom,
    players: &[(f32, f32, f32, f32)],
    forced: bool,
) -> Option<Vec<super::TileKill>> {
    let mut kills = Vec::new();
    if place_item_tile_impl(world, x, y, kind, style, dir, &mut kills, rng, players, forced, &mut Vec::new()) {
        Some(kills)
    } else {
        None
    }
}

/// The support predicate shared by the hanging-decor arms 136/442
/// (`WorldGen.cs:60367` / `:60388`): a cardinal neighbour that is `nactive`,
/// flat, not half-brick and not `NotReallySolid` and is either `SolidTile`,
/// a beam, or a 3-tall tree-trunk triple (`5` above/below), OR the cell below
/// (`nactive`, flat, `SolidTile`). The wall conjunct (`tile.wall > 0`) is
/// 136-only and tested by the caller.
fn decoration_side_or_floor_support(world: &World, x: i32, y: i32) -> bool {
    let side_ok = |nx: i32| -> bool {
        let Some(n) = world.tile(nx, y) else {
            return false;
        };
        if !(crate::tileobject::nactive(n)
            && !n.half_brick()
            && !crate::tileobject::not_really_solid(n.kind)
            && n.slope() == 0)
        {
            return false;
        }
        if crate::edit::solid_tile(world, nx, y) || td::SET_IS_BEAM.has(n.kind) {
            return true;
        }
        n.kind == 5
            && world.tile(nx, y - 1).is_some_and(|d| d.kind == 5)
            && world.tile(nx, y + 1).is_some_and(|d| d.kind == 5)
    };
    side_ok(x - 1)
        || side_ok(x + 1)
        || world.tile(x, y + 1).is_some_and(|b| {
            crate::tileobject::nactive(b)
                && !b.half_brick()
                && crate::edit::solid_tile(world, x, y + 1)
                && b.slope() == 0
        })
}

/// `Player.PlaceThing_Tiles_BlockPlacementIfOverPlayers`
/// (`Player.cs:41826-41886`): a live, non-dead, non-ghost player whose hitbox
/// intersects the object's placement rectangle (per-type sizes for
/// 138/664/711-716/484/235/476/387) vetoes the placement. The core `World`
/// carries no player list; `players` are the caller's live player boxes in
/// world pixels `(x, y, width, height)` — an empty slice (the legacy
/// [`place_item_tile`] wrappers) passes `can_place` through unchanged.
pub fn place_thing_tiles_block_placement_if_over_players_with_players(
    can_place: bool,
    instance: &crate::tileobject::TileObjectInstance,
    players: &[(f32, f32, f32, f32)],
) -> bool {
    let (w, h): (i32, i32) = match instance.kind {
        138 | 664 | 711 | 712 | 713 | 714 | 715 | 716 | 484 => (32, 32),
        235 => (48, 16),
        476 => (16, 16),
        387 => (32, 16),
        _ => return can_place,
    };
    let rx = (instance.x_coord * 16) as f32;
    let ry = (instance.y_coord * 16) as f32;
    let rw = w as f32;
    let rh = h as f32;
    // `Rectangle.Intersects`: strict overlap on both axes (`Player.cs:41880`).
    let hit = players.iter().any(|&(px, py, pw, ph)| {
        px < rx + rw && px + pw > rx && py < ry + rh && py + ph > ry
    });
    can_place && !hit
}

/// The no-player view of
/// [`place_thing_tiles_block_placement_if_over_players_with_players`] (the
/// legacy 2-argument entry kept for existing callers/tests): no entity roster
/// means the pass-through.
#[allow(dead_code)]
fn place_thing_tiles_block_placement_if_over_players(
    can_place: bool,
    instance: &crate::tileobject::TileObjectInstance,
) -> bool {
    place_thing_tiles_block_placement_if_over_players_with_players(can_place, instance, &[])
}

/// `Player.PlaceThing_Tiles_BlockPlacementForRepeatedPigronatas`
/// (`Player.cs:41810-41824`): tile 454 refuses when any of the four cells
/// `(x - 2 ..= x + 1, y)` already holds an active 454.
fn place_thing_tiles_block_placement_for_repeated_pigronatas(
    world: &World,
    x: i32,
    y: i32,
    kind: u16,
    can_place: bool,
) -> bool {
    if kind != 454 {
        return can_place;
    }
    for i in -2..2 {
        if world
            .tile(x + i, y)
            .is_some_and(|t| t.active() && t.kind == 454)
        {
            return false;
        }
    }
    can_place
}

/// `Player.PlaceThing_Tiles_BlockPlacementForRepeatedPumpkins`
/// (`Player.cs:41761-41777`): tile 254 refuses when `WorldGen.CanCutTile`
/// (`tileobject::can_cut_tile`, `WorldGen.cs:88424-88435`) rejects any cell of
/// the 2×2 footprint (columns `x..=x+1`, rows `y-1..=y`).
fn place_thing_tiles_block_placement_for_repeated_pumpkins(
    world: &World,
    x: i32,
    y: i32,
    kind: u16,
    can_place: bool,
) -> bool {
    if kind != 254 {
        return can_place;
    }
    for i in -1..1 {
        for j in 0..2 {
            if !crate::tileobject::can_cut_tile(world, x + j, y + i) {
                return false;
            }
        }
    }
    can_place
}

/// `Player.PlaceThing_Tiles_BlockPlacementForRepeatedCoralAndBeachPiles`
/// (`Player.cs:41798-41808`): coral 81 / beach pile 324 refuse over an active
/// cut/breakable/drip target cell.
fn place_thing_tiles_block_placement_for_repeated_coral_and_beach_piles(
    world: &World,
    x: i32,
    y: i32,
    kind: u16,
    can_place: bool,
) -> bool {
    if kind != 81 && kind != 324 {
        return can_place;
    }
    let blocked = world.tile(x, y).is_some_and(|t| {
        t.active()
            && (crate::tileobject::tile_cut(t.kind)
                || crate::tileobject::breakable_when_placing(t.kind)
                || crate::tileobject::is_drip_tile(t.kind))
    });
    can_place && !blocked
}

/// `Player.PlaceThing_Tiles_BlockPlacementForRepeatedRainbowBoulders`
/// (`Player.cs:41779-41796`): rainbow boulder 711 refuses when any cell of
/// its 2×2 footprint already holds an active 711.
fn place_thing_tiles_block_placement_for_repeated_rainbow_boulders(
    world: &World,
    x: i32,
    y: i32,
    kind: u16,
    can_place: bool,
) -> bool {
    if kind != 711 {
        return can_place;
    }
    for i in 0..2 {
        for j in 0..2 {
            if world
                .tile(x + i, y + j)
                .is_some_and(|t| t.active() && t.kind == 711)
            {
                return false;
            }
        }
    }
    can_place
}

fn place_item_tile_impl(
    world: &mut World,
    x: i32,
    y: i32,
    kind: u16,
    style: i32,
    dir: i32,
    kills: &mut Vec<super::TileKill>,
    rng: &mut UnifiedRandom,
    players: &[(f32, f32, f32, f32)],
    forced: bool,
    flattened: &mut Vec<(i32, i32)>,
) -> bool {
    // Registry route (`Player.cs:40164`): `TileObjectData.CustomPlace
    // (tileToCreate, placeStyle) && tileToCreate != 82 && tileToCreate != 227
    // && tileToCreate != 4` sends the kind through `TileObject.CanPlace`/
    // `Place`. S1-F-7: the gate is the C# `CustomPlace` flag (the style-resolved
    // `UsesCustomCanPlace`), NOT mere registration — the full registry registers
    // the natural objects too (pots 28, piles 185/186/187, plants, platforms 19,
    // torches 4, dye plants 227), and those keep the legacy `WorldGen.PlaceTile`
    // route exactly as vanilla (`CustomPlace` false, or the 82/227/4 exclusions).
    if crate::tileobject::routes_through_tile_object(kind, style) {
        if let Some(def) = crate::tileobject::def_for_tile(kind) {
            // S1-F-7b / c24344: `Main.rand` = the caller's ACTIVE stream (`rng`;
            // the live item route threads `UpdatePlayers` — the C#
            // `Main.rand.Next(RandomStyleRange)` at `TileObject.cs:787` draws
            // from Main.rand during ItemCheck), `randomCache` = the world's
            // stickiness cache (`tile_object_random_cache`).
            let instance = crate::tileobject::can_place(
                world,
                x,
                y,
                def,
                style,
                dir,
                None,
                rng,
                world.tile_object_random_cache,
            );
            let Some(instance) = instance else {
                return false;
            };
            // `Player.cs:40168-40172` — the five post-CanPlace
            // `PlaceThing_Tiles_BlockPlacement*` checks (`Player.cs:41761-41886`).
            let can_place = true;
            let can_place =
                place_thing_tiles_block_placement_if_over_players_with_players(
                    can_place, &instance, players,
                );
            let can_place = place_thing_tiles_block_placement_for_repeated_pigronatas(
                world,
                x,
                y,
                instance.kind,
                can_place,
            );
            let can_place = place_thing_tiles_block_placement_for_repeated_pumpkins(
                world,
                x,
                y,
                instance.kind,
                can_place,
            );
            let can_place = place_thing_tiles_block_placement_for_repeated_coral_and_beach_piles(
                world,
                x,
                y,
                instance.kind,
                can_place,
            );
            let can_place = place_thing_tiles_block_placement_for_repeated_rainbow_boulders(
                world,
                x,
                y,
                instance.kind,
                can_place,
            );
            if !can_place {
                return false;
            }
            // `Player.cs:40517-40518` — `TileObject.Place(data)` then
            // `WorldGen.SquareTileFrame(tileTargetX, tileTargetY)` runs
            // UNCONDITIONALLY; the Place bool only gates the hook/consume tail
            // (`if (flag) { ... CallPostPlacementPlayerHook ... }`, `:40532-40541`).
            // A06-0046 — `TileObject.Place` draws its KillTile / SlopeTile
            // records on the same active `Main.rand` stream (`rng`).
            let placed = crate::tileobject::place_collect_tracked(world, &instance, kills, flattened, rng);
            // `SquareTileFrame` is the 3×3 TILE walk only (the C# never runs
            // `SquareWallFrame` here, a18-p2-2); `reframe_tiles_area` leaves
            // `frame_important` tiles intact, so the object's stored frames
            // survive (DW-1.6 guarantee).
            square_tile_frame_into(world, x, y, kills);
            if placed {
                // `TileObjectData.CallPostPlacementPlayerHook(tileTargetX,
                // tileTargetY, tileToCreate, style, direction, data.alternate,
                // data)` (`Player.cs:40144`/`:40541`, the `if (flag)` tail;
                // W4-d114). Every generated hook body is a wave-A documented
                // callback (`hook: None`), so this is a no-op today — the seam
                // the chest/TE hook bodies wire into. The return value is
                // ignored 1:1.
                crate::tileobject::call_post_placement_player_hook(
                    world,
                    x,
                    y,
                    kind,
                    style,
                    dir,
                    instance.alternate,
                    &instance,
                );
            }
            return placed;
        } else {
            return false;
        }
    }
    place_legacy_tile(world, x, y, kind, style, kills, rng, players, forced)
}

/// The `WorldGen.PlaceTile` legacy arm chain (`WorldGen.cs:59939-60859`) shared
/// by the item-use route and the direct [`place_tile`] wrapper (style 0).
fn place_legacy_tile(
    world: &mut World,
    x: i32,
    y: i32,
    kind: u16,
    style: i32,
    kills: &mut Vec<super::TileKill>,
    rng: &mut UnifiedRandom,
    players: &[(f32, f32, f32, f32)],
    forced: bool,
) -> bool {
    // `WorldGen.cs:59970` `Collision.EmptyTile(i, j)` entity half
    // (`Collision.cs:1363-1374`): the caller's live `(x, y, width, height)`
    // hitboxes (`players` empty = legacy pass-through). The generic gate and
    // the solid early arms (19/380/137, which C# checks at the same `:59970`
    // gate before the arm dispatch) both consult it.
    let cx = (x as f32) * 16.0;
    let cy = (y as f32) * 16.0;
    let entity_free = !players.iter().any(|&(px, py, pw, ph)| {
        px < cx + 16.0 && px + pw > cx && py < cy + 16.0 && py + ph > cy
    });
    // Legacy `WorldGen.PlaceTile` dispatcher (`WorldGen.cs:59939`,
    // the case arms at `:60277-60287`/`:60347-60352`/`:60639-60642` and
    // `:60813-60843`): `Main.tileAlch` kinds go to `PlaceAlch`, tile 380 has
    // its own case, tile 4 (the torch family) its own `else if (num == 4)` arm
    // (`WorldGen.cs:60395-60438`) — the style ride and the support gate the
    // single-tile write never carried (S1-P-i42) — and 129 (crystal shard),
    // 137 (trap) and 227 (dye plant) have their own C# arms.
    if crate::tileobject::tile_alch(kind) {
        // AUDIT 3 c3010 — `:60070-60079` (`WorldGen.cs:60070-60079`, the
        // `Clear(Tile | TilePaint | Slope)` / active-cell reset ahead of the
        // arm dispatch) mutates the LIVE cell before the `Main.tileAlch`
        // dispatch (`:60774-60777` → `PlaceAlch`, `:45818-45917`): an empty
        // cell is cleared (`Tile.cs:744-790`) and an active occupant takes
        // the `ResetsHalfBrickPlacementAttempt` reset. A `PlaceAlch` refusal
        // (`:45906-45916`) keeps that mutation, exactly like the torch arm.
        if let Some(prev) = world.tile(x, y).copied() {
            let i = world.index(x, y);
            let mut tile = prev;
            let changed;
            if !prev.active() {
                let had_echo = world.invisible_block(x, y);
                clear_place_tile_cell(world, x, y, &mut tile);
                changed = had_echo || tile != prev;
            } else {
                reset_active_place_tile_cell(world, &prev, kind, &mut tile);
                changed = tile != prev;
            }
            if tile != prev {
                world.tiles[i] = tile;
            }
            if changed {
                touch(world, x, y);
            }
        }
        // `WorldGen.cs:60774-60777` ignores PlaceAlch's return and falls to the
        // common tail (`:60852-60859`): an active cell (a fresh herb OR a
        // surviving active occupant that PlaceAlch refused at `:45830`) is
        // re-framed and the call answers `true`. `PlaceAlch` itself never
        // re-frames (`:45908-45913`).
        let placed_by_alch = place_alch(world, x, y, style);
        let placed = world.tile(x, y).is_some_and(|t| t.active());
        if placed {
            if !placed_by_alch {
                touch(world, x, y);
            }
            // `:60852-60859` — the common tail on the active cell:
            // `SquareWallFrame` under `TruncatesWalls`, then the exact 3x3
            // `SquareTileFrame` (not the radius-2 `after_edit`).
            let occupant = world.tile(x, y).map_or(0, |t| t.kind);
            if td::SET_TRUNCATES_WALLS.has(occupant) {
                framing::reframe_walls_area(world, x, y, 1, true);
            }
            square_tile_frame_into(world, x, y, kills);
        }
        return placed;
    }
    if kind == 380 {
        return place_planter_box(world, x, y, style, forced, entity_free, kills);
    }
    if kind == 19 {
        return place_platform(world, x, y, style, forced, entity_free, kills);
    }
    if kind == 314 {
        return place_track(world, x, y, style, kills);
    }
    if kind == 4 {
        return place_torch_collect(world, x, y, style, kills);
    }
    if kind == 129 {
        return place_crystal_shard(world, x, y, style, kills);
    }
    if kind == 137 {
        return place_trap(world, x, y, style, forced, entity_free, kills);
    }
    if kind == 227 {
        return place_dye_item(world, x, y, style, kills);
    }
    // `WorldGen.cs:60525-60529` — the 165 stalactite arm: `PlaceTight(i, j)`
    // (`:38738-38761`) then `SquareTileFrame(i, j)`. The `genRand` draws
    // (`Next(2)` prefer-small + `Next(3)` variation and the `CheckStalactite`
    // re-rolls, `:39100`) ride the caller's active stream.
    if kind == 165 {
        let Some(prev) = legacy_pre_clear(world, x, y, 165) else {
            return false;
        };
        crate::worldgen::place_tight(world, rng, x, y, false);
        return finish_legacy_arm_tail(world, x, y, prev, kills);
    }
    // `WorldGen.cs:60601-60609` — the jungle plant arm (236/702 roll
    // `genRand.Next(3)` for `styleX`; 238 writes style 0; 236/238 inherit the
    // soil paint, 702 does not), then `SquareTileFrame(i, j)`.
    if kind == 236 || kind == 238 || kind == 702 {
        let Some(prev) = legacy_pre_clear(world, x, y, kind) else {
            return false;
        };
        if kind == 238 {
            crate::growth::place_jungle_plant_runtime(world, x, y, 238, 0, 0, true, rng);
        } else {
            let style_x = rng.next_max(3) as i32;
            crate::growth::place_jungle_plant_runtime(
                world,
                x,
                y,
                kind,
                style_x,
                0,
                kind != 702,
                rng,
            );
        }
        return finish_legacy_arm_tail(world, x, y, prev, kills);
    }
    // `WorldGen.cs:60179-60227` — the 61 jungle-vine arm (only on jungle
    // grass 60 / mushroom grass 226 below, with the full `genRand` chain).
    if kind == 61 {
        let Some(prev) = legacy_pre_clear(world, x, y, 61) else {
            return false;
        };
        let below_kind = if y + 1 < world.height {
            world.tile(x, y + 1).and_then(|t| {
                (t.active() && t.slope() == 0 && !t.half_brick()).then_some(t.kind)
            })
        } else {
            None
        };
        if let Some(below_kind) = below_kind.filter(|k| *k == 60 || *k == 226) {
            let flag = below_kind == 226;
            let mut flag2 = (y as f64) > world.rock_layer
                || world.seeds.contains(crate::seeds::SeedFlags::REMIX);
            if flag {
                flag2 = false;
            }
            // The C# `(genRand.Next(60) == 0) & flag2` is a bitwise `&`: the
            // roll is drawn even when `flag2` is false.
            if rng.next_max(16) == 0 && (y as f64) > world.world_surface && !flag {
                if let Some(cell) = world.tile_mut(x, y) {
                    cell.flags |= crate::tile::FLAG_ACTIVE;
                    cell.kind = 69;
                }
                square_tile_frame_into(world, x, y, kills);
            } else if rng.next_max(60) == 0 && flag2 {
                if let Some(cell) = world.tile_mut(x, y) {
                    cell.flags |= crate::tile::FLAG_ACTIVE;
                    cell.kind = 61;
                    cell.frame_x = 144;
                }
            } else if rng.next_max(230) == 0 && flag2 {
                if let Some(cell) = world.tile_mut(x, y) {
                    cell.flags |= crate::tile::FLAG_ACTIVE;
                    cell.kind = 61;
                    cell.frame_x = 162;
                }
            } else if rng.next_max(15) == 0 && !flag {
                let frame_x = if rng.next_max(3) != 0 {
                    (rng.next_max(2) * 18 + 108) as i16
                } else {
                    (rng.next_max(13) * 18 + 180) as i16
                };
                if let Some(cell) = world.tile_mut(x, y) {
                    cell.flags |= crate::tile::FLAG_ACTIVE;
                    cell.kind = 61;
                    cell.frame_x = frame_x;
                }
            } else {
                let frame_x = (rng.next_max(6) * 18) as i16;
                if let Some(cell) = world.tile_mut(x, y) {
                    cell.flags |= crate::tile::FLAG_ACTIVE;
                    cell.kind = 61;
                    cell.frame_x = frame_x;
                }
            }
        }
        return finish_legacy_arm_tail(world, x, y, prev, kills);
    }
    // `WorldGen.cs:60228-60231` — lily pad (518).
    if kind == 518 {
        let Some(prev) = legacy_pre_clear(world, x, y, 518) else {
            return false;
        };
        let _ = crate::worldgen::place_lily_pad(world, x, y, rng);
        return finish_legacy_arm_tail(world, x, y, prev, kills);
    }
    // `WorldGen.cs:60232-60235` — cattail (519).
    if kind == 519 {
        let Some(prev) = legacy_pre_clear(world, x, y, 519) else {
            return false;
        };
        let _ = crate::growth::place_cat_tail_runtime(world, x, y, rng);
        return finish_legacy_arm_tail(world, x, y, prev, kills);
    }
    // `WorldGen.cs:60236-60239` + `:60065` — sea oat (529; liquid refuses).
    if kind == 529 {
        let Some(prev) = world.tile(x, y).copied() else {
            return false;
        };
        // A06-0079 / `:60051` — `tile.liquid > 0 || tile.checkingLiquid()`
        // (`:60065` lists 529 among the refused kinds).
        if prev.liquid > 0 || world.is_checking_liquid(x, y) {
            return false;
        }
        let Some(prev) = legacy_pre_clear(world, x, y, 529) else {
            return false;
        };
        let _ = crate::growth::plant_sea_oat_runtime(world, x, y, rng);
        return finish_legacy_arm_tail(world, x, y, prev, kills);
    }
    // `WorldGen.cs:60240-60243` — bamboo (571).
    if kind == 571 {
        let Some(prev) = legacy_pre_clear(world, x, y, 571) else {
            return false;
        };
        let _ = crate::growth::place_bamboo(world, x, y, rng);
        return finish_legacy_arm_tail(world, x, y, prev, kills);
    }
    // `WorldGen.cs:60244-60247` — underwater plant (549).
    if kind == 549 {
        let Some(prev) = legacy_pre_clear(world, x, y, 549) else {
            return false;
        };
        crate::growth::place_underwater_plant_runtime(world, 549u16, x, y, rng);
        return finish_legacy_arm_tail(world, x, y, prev, kills);
    }
    // `WorldGen.cs:60248-60275` — the 71 mushroom-grass arm: the deep column
    // runs `PlaceCatTail` (its result in-world ends the arm at runtime); else
    // the plain 71 write with `frameX = Next(5) * 18`.
    if kind == 71 {
        let Some(prev) = legacy_pre_clear(world, x, y, 71) else {
            return false;
        };
        let below_ok = y + 1 < world.height
            && world.tile(x, y + 1).is_some_and(|t| {
                t.active() && t.slope() == 0 && !t.half_brick() && t.kind == 70
            });
        if below_ok {
            let mut point = (-1, -1);
            if (y as f64) > world.world_surface {
                point = crate::growth::place_cat_tail_runtime(world, x, y, rng);
            }
            let in_world = point.0 >= 0
                && point.1 >= 0
                && point.0 < world.width
                && point.1 < world.height;
            // `:60259-60267` is the `isGeneratingOrLoadingWorld` branch (never
            // true on the runtime edit route); the out-of-world fallback
            // writes the plain tile (`:60269-60274`).
            if !in_world {
                let frame_x = (rng.next_max(5) * 18) as i16;
                if let Some(cell) = world.tile_mut(x, y) {
                    cell.flags |= crate::tile::FLAG_ACTIVE;
                    cell.kind = 71;
                    cell.frame_x = frame_x;
                }
            }
        }
        return finish_legacy_arm_tail(world, x, y, prev, kills);
    }
    // `WorldGen.cs:60300-60318` — tile 184 on a neighbouring moss / mossy-brick
    // solid (two independent `if` blocks, each with its own `Next(3)` roll).
    if kind == 184 {
        let Some(prev) = legacy_pre_clear(world, x, y, 184) else {
            return false;
        };
        let lk = world.tile(x - 1, y).map_or(0, |t| t.kind);
        let lsolid = crate::edit::solid_tile(world, x - 1, y);
        let rk = world.tile(x + 1, y).map_or(0, |t| t.kind);
        let rsolid = crate::edit::solid_tile(world, x + 1, y);
        let ak = world.tile(x, y - 1).map_or(0, |t| t.kind);
        let asolid = crate::edit::solid_tile(world, x, y - 1);
        let bk = world.tile(x, y + 1).map_or(0, |t| t.kind);
        let bsolid = crate::edit::solid_tile(world, x, y + 1);
        let moss = td::TILE_MOSS.has(lk) && lsolid
            || td::TILE_MOSS.has(rk) && rsolid
            || td::TILE_MOSS.has(ak) && asolid
            || td::TILE_MOSS.has(bk) && bsolid;
        if moss {
            let frame_y = (rng.next_max(3) * 18) as i16;
            if let Some(cell) = world.tile_mut(x, y) {
                cell.flags |= crate::tile::FLAG_ACTIVE;
                cell.kind = 184;
                cell.frame_x = (style * 18) as i16;
                cell.frame_y = frame_y;
            }
            ensure_frame_important(world, 184); // `Main.cs:7700`
            square_tile_frame_into(world, x, y, kills);
        }
        let moss_brick = td::SET_TILE_MOSS_BRICK.has(lk) && lsolid
            || td::SET_TILE_MOSS_BRICK.has(rk) && rsolid
            || td::SET_TILE_MOSS_BRICK.has(ak) && asolid
            || td::SET_TILE_MOSS_BRICK.has(bk) && bsolid;
        if moss_brick {
            let frame_y = (rng.next_max(3) * 18) as i16;
            if let Some(cell) = world.tile_mut(x, y) {
                cell.flags |= crate::tile::FLAG_ACTIVE;
                cell.kind = 184;
                cell.frame_x = (style * 18) as i16;
                cell.frame_y = frame_y;
            }
            ensure_frame_important(world, 184);
            square_tile_frame_into(world, x, y, kills);
        }
        return finish_legacy_arm_tail(world, x, y, prev, kills);
    }
    // Legacy single-tile route (`WorldGen.PlaceTile`).
    place_tile_with_entities_collect(
        world, x, y, kind, style, entity_free, rng, kills, forced,
    )
}

/// `WorldGen.SquareTileFrame(x, y)` (`WorldGen.cs:81694-81705`, default
/// `resetFrame: true`): the nine-`TileFrame` 3×3 walk. The radius-2
/// [`super::after_edit`] superset touches 16 extra cells the C# never visits
/// (clearing paint/coating/slope on inactive cells), so the direct
/// `SquareTileFrame` callers (`Player.cs:40518`, `WorldGen.cs:51967`, the
/// legacy arms) use this exact 3×3 helper instead.
fn square_tile_frame(world: &mut World, x: i32, y: i32) -> Vec<crate::torch::TorchKill> {
    world.recompute_column_surface(x);
    framing::reframe_tiles_area(world, x, y, 1, true)
}

/// [`square_tile_frame`] with the tail `CheckTorch` removals folded into the
/// caller's kill records as `ObjectDrop`s (`WorldGen.cs:87772` `KillTile(x, y)`
/// drops the torch item; the `edit/kill.rs:604-612` contract).
fn square_tile_frame_into(
    world: &mut World,
    x: i32,
    y: i32,
    kills: &mut Vec<super::TileKill>,
) {
    for tk in square_tile_frame(world, x, y) {
        push_torch_kill(kills, tk);
    }
}

/// `WorldGen.ValidAnchorForMultiDirectionalTile` (`WorldGen.cs:60894-60909`)
/// — the 129/149 shard anchor probe (direction 0 above, 1 below, 2 left,
/// 3 right): a non-boulder, non-door neighbour that is solid against the
/// shard's face. Local copy of the `growth.rs`/`spider_gem_moss.rs` private
/// twins (that module is private, so the placement arm carries the same body).
fn valid_anchor_for_multi_directional_tile(
    world: &World,
    x: i32,
    y: i32,
    direction: i32,
) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    if crate::tiledata::SET_BOULDERS.has(t.kind) || t.kind == 10 {
        return false;
    }
    match direction {
        0 => crate::edit::solid_tile_allow_top_slope(world, x, y),
        1 => crate::edit::solid_tile_allow_bottom_slope(world, x, y),
        2 => crate::edit::solid_tile_allow_left_slope(world, x, y),
        3 => crate::edit::solid_tile_allow_right_slope(world, x, y),
        _ => false,
    }
}

/// `WorldGen.CheckAndAdjustMultiDirectionalTile` (`WorldGen.cs:60911-60963`):
/// the four anchor captures (above → `num2`, below → `num`, left → `num3`,
/// right → `num4`), then the priority below(0) → left(2) → right(3) →
/// above(1), each requiring the captured kind to be solid and NOT solid-top.
/// `None` = no anchor (the 129 arm then places NOTHING).
fn check_and_adjust_multi_directional_tile(world: &World, x: i32, y: i32) -> Option<i32> {
    // `InWorld(i, j, 2)`.
    if x < 2 || y < 2 || x >= world.width - 2 || y >= world.height - 2 {
        return None;
    }
    let capture = |ax: i32, ay: i32, dir: i32| -> i32 {
        if valid_anchor_for_multi_directional_tile(world, ax, ay, dir) {
            world.tile(ax, ay).map(|t| t.kind as i32).unwrap_or(-1)
        } else {
            -1
        }
    };
    let above = capture(x, y - 1, 0);
    let below = capture(x, y + 1, 1);
    let left = capture(x - 1, y, 2);
    let right = capture(x + 1, y, 3);
    let solid_not_top = |kind: i32| {
        kind >= 0
            && crate::tiledata::TILE_SOLID.has(kind as u16)
            && !crate::tiledata::TILE_SOLID_TOP.has(kind as u16)
    };
    if solid_not_top(below) {
        return Some(0);
    }
    if solid_not_top(left) {
        return Some(2);
    }
    if solid_not_top(right) {
        return Some(3);
    }
    if solid_not_top(above) {
        return Some(1);
    }
    None
}

/// The `WorldGen.PlaceTile` pre-arm `Clear(Tile | TilePaint | Slope)`
/// (`WorldGen.cs:60070-60073`, `Tile.cs:744-790`) on an INACTIVE cell: the
/// frames, paint, fullbright, invisible/echo coating, slope and half-brick
/// are wiped while the wall, liquid, wiring and actuator/`inActive` bits
/// survive. The caller commits the prepared copy even when its arm refuses —
/// the C# Clear mutated the live cell before the arm ran.
fn clear_place_tile_cell(world: &mut World, x: i32, y: i32, tile: &mut Tile) {
    // `Tile.Clear(TileDataType.Tile)` resets `type = 0` (`Tile.cs:744-790`).
    tile.kind = 0;
    tile.frame_x = 0;
    tile.frame_y = 0;
    tile.set_paint(0);
    tile.flags &= !(crate::tile::FLAG_FULLBRIGHT | crate::tile::FLAG_HALF_BRICK);
    tile.set_slope(0);
    world.set_invisible_block(x, y, false); // `ClearBlockPaintAndCoating`
}

/// The `WorldGen.PlaceTile` ACTIVE-cell reset (`WorldGen.cs:60074-60079`):
/// `ResetsHalfBrickPlacementAttempt[num] && !Main.tileFrameImportant[tile.type]`
/// clears half-brick + both frames (paint/coating/slope survive). `num` is the
/// placed kind (the C# reads `TileID.Sets.ResetsHalfBrickPlacementAttempt[num]`).
fn reset_active_place_tile_cell(world: &World, prev: &Tile, num: u16, tile: &mut Tile) {
    if crate::tiledata::SET_RESETS_HALF_BRICK_PLACEMENT_ATTEMPT.has(num)
        && !(crate::tileobject::frame_important(prev.kind)
            || world
                .frame_important
                .get(prev.kind as usize)
                .copied()
                .unwrap_or(false))
    {
        tile.flags &= !crate::tile::FLAG_HALF_BRICK;
        tile.frame_x = 0;
        tile.frame_y = 0;
    }
}

/// The `WorldGen.PlaceTile` `:60070-60079` pre-arm Clear / active reset on
/// the LIVE cell (the C# `tile` is a reference, so the mutation survives a
/// refused arm). Returns the pre-reset cell for the caller's tail comparison.
fn legacy_pre_clear(world: &mut World, x: i32, y: i32, num: u16) -> Option<Tile> {
    let prev = world.tile(x, y).copied()?;
    let i = world.index(x, y);
    let mut tile = prev;
    if !prev.active() {
        clear_place_tile_cell(world, x, y, &mut tile);
    } else {
        reset_active_place_tile_cell(world, &prev, num, &mut tile);
    }
    if tile != prev {
        world.tiles[i] = tile;
    }
    Some(prev)
}

/// The `WorldGen.PlaceTile` common tail (`WorldGen.cs:60852-60859`): an active
/// cell after the arm takes the 3×3 `SquareTileFrame(i, j)` and the call
/// answers `true` (an inactive cell answers `false`).
fn finish_legacy_arm_tail(
    world: &mut World,
    x: i32,
    y: i32,
    prev: Tile,
    kills: &mut Vec<super::TileKill>,
) -> bool {
    let i = world.index(x, y);
    let placed = world.tiles[i].active();
    if placed || world.tiles[i] != prev {
        touch(world, x, y);
    }
    if placed {
        square_tile_frame_into(world, x, y, kills);
    }
    placed
}

/// The remaining `WorldGen.PlaceTile` `else if` / `switch` arm dispatch
/// (`WorldGen.cs:60319-60850`) for [`place_tile_with_entities`]: the
/// multi-tile furniture families route to the shared `WorldGen.Place*`
/// wrappers (`worldgen/place_helpers.rs`, `dungeon_features`), the
/// `BasicChest` pair `{21, 467}` (`TileID.cs:315`) to [`place_chest`], `485`
/// to `PlaceObject` ([`place_object_with_landed_rng`]) and the herb seeds
/// (`Main.tileAlch` 82/83/84) to [`place_alch`]. The arms still unported
/// (`10` door, `171` Xmas tree, `139`/`35` music-box, `567` gnome, `27`
/// sunflower, `55`/`425`/`510`/`511` signs, `209` cannon) reserve the cleared
/// cell (the `:60070-60079` pre-Clear the C# mutated before the arm) rather
/// than silently falling into the single-tile default write; `85`/`376`/`457`
/// ride `Place2x2Horizontal`. `style` is the `WorldGen.PlaceTile` placement
/// style, forwarded to the arms C# passes it to (and `0` to the fixed/zero
/// arms). `true` = the kind is an arm (handled or reserved); `false` = the
/// generic default write owns it. The caller runs the `:60852-60859` common
/// tail.
#[allow(clippy::too_many_arguments)]
fn legacy_furniture_arm(
    world: &mut World,
    x: i32,
    y: i32,
    kind: u16,
    style: i32,
    rng: &mut UnifiedRandom,
    cleared: &Tile,
) -> bool {
    use crate::worldgen::place_helpers as ph;
    let i = world.index(x, y);
    world.tiles[i] = *cleared;
    match kind {
        // `:60319-60322` `PlaceObject(i, j, 485, mute, style)` (plr -1 →
        // direction -1, random -1).
        485 => {
            let _ = place_object_with_landed_rng(world, x, y, 485, style, -1, -1, rng);
        }
        // `:60327-60330` `Place2x2Style(..., 254, style)`; `:60796-60797` 96.
        254 | 96 => ph::place_2x2_style(world, x, y, kind, style),
        // `:60331-60342` `Place2x2(..., 0)` (335/564/594 and the 2x2 list).
        335 | 564 | 594 | 654 | 319 | 132 | 484 | 138 | 664 | 711 | 712 | 142 | 143 | 282
        | 288..=295 | 316..=318 | 713..=716 | 411 => ph::place_2x2(world, x, y, kind, 0),
        // `:60781-60795` default-switch list `Place2x2(..., style)`.
        94 | 95 | 97 | 98 | 99 | 100 | 125 | 126 | 172 | 173 | 287 | 751 | 752 => {
            ph::place_2x2(world, x, y, kind, style)
        }
        // `:60481-60484` `Place6x3`.
        275..=281 | 296 | 297 | 309 | 358 | 359 | 413 | 414 | 542 => {
            ph::place_6x3(world, x, y, kind)
        }
        // `:60485-60488` `Place3x2(i, j, num)` (no style).
        237 | 244 | 285 | 286 | 298 | 299 | 310 | 339 | 538 | 361..=364 | 532 | 533 | 486
        | 488 | 544 | 582 | 619 | 629 => ph::place_3x2(world, x, y, kind, 0),
        // `:60489-60498` `PlaceMan` / `PlaceWoman` (style column).
        128 => ph::place_man(world, x, y, style),
        269 => ph::place_woman(world, x, y, style),
        // `:60499-60508` `Place3x3Wall(i, j, 334, style == -1 ? 1 : 0)`.
        334 => ph::place_3x3_wall(world, x, y, 334, if style == -1 { 1 } else { 0 }),
        // `:60530-60534` `Place3x1`.
        235 => ph::place_3x1(world, x, y, 235, 0),
        // `:60535-60558` `Place3x3Wall` 240/440, `Place2x3Wall` /
        // `Place3x2Wall` / `Place4x3Wall` / `Place6x4Wall`.
        240 | 440 => ph::place_3x3_wall(world, x, y, kind, style),
        245 => ph::place_2x3_wall(world, x, y, 245, style),
        246 => ph::place_3x2_wall(world, x, y, 246, style),
        241 => ph::place_4x3_wall(world, x, y, 241, style),
        242 => ph::place_6x4_wall(world, x, y, 242, style),
        // `:60559-60563` `PlaceChand`.
        34 => crate::worldgen::dungeon_features::place_chand(world, x, y, 34, style),
        // `:60564-60568` `Place3x3`.
        106 | 212 | 219 | 220 | 228 | 231 | 243 | 247 | 283 | 300..=308 | 354 | 355 | 491
        | 642 | 733 | 753 => ph::place_3x3(world, x, y, kind, style),
        // `:60525-60529` `PlaceTight(i, j)`.
        165 => crate::worldgen::place_tight(world, rng, x, y, false),
        // `:60705-60709` `TileID.Sets.BasicChest[num]` → `PlaceChest(..., false, style)`.
        21 | 467 => {
            let _ = place_chest(world, x, y, kind, style);
        }
        // `:60713-60716` `PlaceBanner`.
        91 => crate::worldgen::dungeon_features::place_banner(world, x, y, 91, style),
        // `:60717-60725` `PlaceLogicTiles`.
        419 | 420 | 423 | 424 | 429 | 445 => {
            ph::place_logic_tiles(world, x, y, kind as i32, style)
        }
        // `:60726-60737` `Place1x1`.
        36 | 135 | 141 | 144 | 210 | 239 | 324 | 476 | 494 => {
            ph::place_1x1_runtime(world, rng, x, y, kind as i32, style)
        }
        // `:60738-60748` `Place3x4` / `Place5x4`.
        101 | 102 | 463 => ph::place_3x4(world, x, y, kind, style),
        464 | 466 => ph::place_5x4(world, x, y, kind, style),
        // `:60757-60762` `Place1x2Top`.
        42 | 270 | 271 => {
            crate::worldgen::dungeon_features::place_1x2_top(world, x, y, kind, style)
        }
        // `:60774-60777` `Main.tileAlch` → `PlaceAlch` (`:45818-45917`).
        82..=84 => {
            let _ = place_alch(world, x, y, style);
        }
        // `:60799-60809` `Place4x2` (plr -1 → direction 1).
        79 | 90 => ph::place_4x2(world, x, y, kind, 1, style),
        // `:60601-60609` `PlaceJunglePlant` (236/702 roll `Next(3)`, 238 fixed 0).
        236 | 238 | 702 => {
            if kind == 238 {
                crate::growth::place_jungle_plant_runtime(world, x, y, 238, 0, 0, true, rng);
            } else {
                let style_x = rng.next_max(3) as i32;
                crate::growth::place_jungle_plant_runtime(
                    world,
                    x,
                    y,
                    kind,
                    style_x,
                    0,
                    kind != 702,
                    rng,
                );
            }
        }
        // `:60570-60698` switch arms: `PlaceOnTable1x1` (13/33/49/50/78/174/372/646).
        13 | 33 | 49 | 50 | 78 | 174 | 372 | 646 => {
            ph::place_on_table_1x1_runtime(world, rng, x, y, kind as i32, style)
        }
        // `:60584-60600` + `:60676-60681` `Place3x2(..., style)`.
        14 | 26 | 86..=89 | 114 | 186 | 187 | 215 | 217 | 218 | 377 | 469 | 17 | 77 | 133 => {
            ph::place_3x2(world, x, y, kind, style)
        }
        // `:60610-60623` 20: `Place1x2` only over the listed soils.
        20 => {
            let below_ok = world.tile(x, y + 1).is_some_and(|b| {
                b.active()
                    && matches!(
                        b.kind,
                        2 | 109 | 147 | 60 | 23 | 199 | 661 | 662 | 53 | 234 | 116 | 112 | 633
                    )
            });
            if below_ok {
                ph::place_1x2_runtime(world, rng, x, y, 20, style);
            }
        }
        // `:60624-60638` `Place1x2`.
        15 | 216 | 338 | 390 => ph::place_1x2_runtime(world, rng, x, y, kind, style),
        // `:60647-60655` `Place2x1`.
        16 | 18 | 29 | 103 | 134 | 462 => ph::place_2x1(world, x, y, kind, style),
        // `:60656-60661` `Place1xX`.
        92 | 93 | 453 => ph::place_1x_x(world, x, y, kind, style),
        // `:60662-60675` + `:60682-60703` `Place2xX`.
        104 | 105 | 320 | 337 | 349 | 356 | 378 | 456 | 506 | 545 | 663 | 207 | 410 | 480
        | 509 | 657 | 658 | 720 | 721 | 725 | 465 | 531 | 591 | 592 => {
            ph::place_2x_x(world, x, y, kind, style)
        }
        // `:60342-60345` 457 + `:60768-60771` 85/376 `Place2x2Horizontal(i, j,
        // kind, style)`: a refusal leaves the pre-Cleared cell inactive so the
        // caller's common tail answers `false` (A06-0080).
        85 | 376 | 457 => {
            let _ = ph::place_2x2_horizontal(world, x, y, kind, style);
        }
        // Arms whose `Place*` helper is not yet ported to the runtime stream:
        // reserve the cell (no single-tile default write).
        10 | 171 | 139 | 35 | 567 | 27 | 55 | 425 | 510 | 511 | 209 => {}
        _ => return false,
    }
    true
}

/// `WorldGen.PlaceTile` case 227 (`WorldGen.cs:60639-60642`): `PlaceDye(i, j,
/// style)` then `SquareTileFrame(i, j)` (unconditionally — the case runs the
/// frame even when `PlaceDye` refuses); the common tail (`:60852-60859`) then
/// runs `SquareTileFrame` again and answers `true` when the cell ends active.
/// The `:60070-60079` pre-Clear/reset runs before the arm.
fn place_dye_item(
    world: &mut World,
    x: i32,
    y: i32,
    style: i32,
    kills: &mut Vec<super::TileKill>,
) -> bool {
    let Some(prev) = world.tile(x, y).copied() else {
        return false;
    };
    let i = world.index(x, y);
    let mut tile = prev;
    if !prev.active() {
        clear_place_tile_cell(world, x, y, &mut tile);
    } else {
        reset_active_place_tile_cell(world, &prev, 227, &mut tile);
    }
    world.tiles[i] = tile;
    ensure_frame_important(world, 227); // `Main.cs:7680`
    crate::growth::place_dye(world, x, y, style);
    let placed = world.tiles[i].active();
    if placed || world.tiles[i] != prev {
        touch(world, x, y);
    }
    // The case-227 `SquareTileFrame` runs even on a `PlaceDye` refusal.
    square_tile_frame_into(world, x, y, kills);
    placed
}

/// `WorldGen.PlaceTile` case 137 (`WorldGen.cs:60347-60352`): the trap arm —
/// active, type 137, `frameY = 18 * style` (the `:60070-60073` Clear zeroed
/// `frameX`/`frameY` on the empty cell first). Tile 137 is solid
/// (`Main.tileSolid[137]`), so the `:59970` occupancy gate refuses an active
/// occupant before the Clear.
fn place_trap(
    world: &mut World,
    x: i32,
    y: i32,
    style: i32,
    forced: bool,
    entity_free: bool,
    kills: &mut Vec<super::TileKill>,
) -> bool {
    let Some(prev) = world.tile(x, y).copied() else {
        return false;
    };
    // `WorldGen.cs:59970` + `:60347-60352`: the 137 arm has no gate of its
    // own (`active/type/frameY`). The `:59970` gate is `forced ||
    // Collision.EmptyTile(i, j) || !Main.tileSolid[num]` — tile 137 is solid
    // (unless the live generation slot is off) and has no convert case, so
    // `EmptyTile` requires both an inactive cell AND no entity overlap.
    if !(forced || (!prev.active() && entity_free) || !world.tile_solid_live(137)) {
        return false;
    }
    let i = world.index(x, y);
    let mut tile = prev;
    if !prev.active() {
        clear_place_tile_cell(world, x, y, &mut tile);
    } else {
        // `:60074-60079` — the ACTIVE-cell reset (`forced` overwrite).
        reset_active_place_tile_cell(world, &prev, 137, &mut tile);
    }
    tile.kind = 137;
    tile.flags |= crate::tile::FLAG_ACTIVE;
    tile.frame_y = (18 * style) as i16;
    world.tiles[i] = tile;
    touch(world, x, y);
    ensure_frame_important(world, 137); // `Main.cs:7717`
    square_tile_frame_into(world, x, y, kills);
    true
}

/// `WorldGen.PlaceTile` case 129 (`WorldGen.cs:60277-60287`): the crystal
/// shard arm — `CheckAndAdjustMultiDirectionalTile(i, j, num, out dir)` gates;
/// on success active, type 129, `frameX = 18 * style`, and the
/// `SquareTileFrame` → `TileFrameImportant` 129 arm (`:86571-86595`) maps the
/// anchor direction to the frame row (below 0, above 18, left 54, right 36).
/// On a gate refusal the arm writes nothing; the common tail still frames and
/// answers `true` when an active occupant survived. Tile 129 is not solid, so
/// the `:59970` gate lets an active cell reach the arm; the `:60070-60079`
/// pre-Clear/reset runs first.
fn place_crystal_shard(
    world: &mut World,
    x: i32,
    y: i32,
    style: i32,
    kills: &mut Vec<super::TileKill>,
) -> bool {
    let Some(prev) = world.tile(x, y).copied() else {
        return false;
    };
    let i = world.index(x, y);
    let mut tile = prev;
    if !prev.active() {
        clear_place_tile_cell(world, x, y, &mut tile);
    } else {
        reset_active_place_tile_cell(world, &prev, 129, &mut tile);
    }
    world.tiles[i] = tile;
    let placed = if let Some(direction) = check_and_adjust_multi_directional_tile(world, x, y) {
        {
            let cell = &mut world.tiles[i];
            cell.kind = 129;
            cell.flags |= crate::tile::FLAG_ACTIVE;
            cell.frame_x = (18 * style) as i16;
            cell.frame_y = match direction {
                0 => 0i16, // below
                1 => 18,   // above
                2 => 54,   // left
                _ => 36,   // right
            };
        }
        ensure_frame_important(world, 129); // `Main.cs:8003`
        true
    } else {
        world.tiles[i].active()
    };
    if placed || world.tiles[i] != prev {
        touch(world, x, y);
    }
    if placed {
        square_tile_frame_into(world, x, y, kills);
    }
    placed
}

/// `WorldGen.PlaceObject` (`WorldGen.cs:51954-51976`) — the net `79`
/// reader's placement seam (`MessageBuffer.cs:3209`, `mute: false`): the
/// `TileID.Count` gate, then `TileObject.CanPlace` + the forced `random`
/// (`objectData.random = random`, `:51964`) + `TileObject.Place`; a placed
/// object re-frames its square (`SquareTileFrame(x, y)`, `:51967`). The
/// `mute: false` Dig cue (`:51970`) is app-scope — the caller plays it.
/// Returns the C# result: `false` only when the gates/`CanPlace` refused,
/// `true` unconditionally once `CanPlace` passed (`:51973`). Use
/// [`place_object_with_landed`] when the `TileObject.Place` success is needed
/// for the Dig cue. W4-g49.
pub fn place_object(
    world: &mut World,
    x: i32,
    y: i32,
    kind: u16,
    style: i32,
    random: i32,
    dir: i32,
) -> bool {
    place_object_with_landed(world, x, y, kind, style, random, dir).is_some()
}

/// [`place_object`] exposing the `TileObject.Place` return (`:51967`): `None`
/// = the C# `false` (the count/`CanPlace` refusal), `Some(placed)` = the C#
/// `true` with the `Place` flag the `if (TileObject.Place(...))` body uses
/// (the `mute: false` Dig cue). W4-g49.
pub fn place_object_with_landed(
    world: &mut World,
    x: i32,
    y: i32,
    kind: u16,
    style: i32,
    random: i32,
    dir: i32,
) -> Option<bool> {
    // The `Main.rand` / randomCache seam — the `place_item_tile` precedent:
    // the stream is taken out for the read-only `can_place` and restored.
    let mut rand = std::mem::take(&mut world.place_rng);
    let landed = place_object_with_landed_rng(world, x, y, kind, style, random, dir, &mut rand);
    world.place_rng = rand;
    landed
}

/// [`place_object_with_landed`] with an explicit `Main.rand` stream: during
/// worldgen `Main.rand` IS `WorldGen.genRand`, the per-pass stream
/// (`WorldGenerator.cs:497-499`), so the `CanPlace` `RandomStyleRange` draw
/// must advance it rather than `World::place_rng`.
pub fn place_object_with_landed_rng(
    world: &mut World,
    x: i32,
    y: i32,
    kind: u16,
    style: i32,
    random: i32,
    dir: i32,
    rand: &mut crate::unified_random::UnifiedRandom,
) -> Option<bool> {
    // `:51956-51959` - `type >= TileID.Count` refuses.
    if kind as usize >= crate::tiledata::TILE_COUNT {
        return None;
    }
    let def = crate::tileobject::def_for_tile(kind)?;
    let instance = crate::tileobject::can_place(
        world,
        x,
        y,
        def,
        style,
        dir,
        None,
        rand,
        world.tile_object_random_cache,
    );
    let mut instance = instance?; // `:51959-51962` (`CanPlace`'s null-data refusal)
    instance.random = random; // `:51964` - the forced roll overrides CanPlace's
    let landed = crate::tileobject::place(world, &instance, rand);
    if landed {
        // `:51967` - `SquareTileFrame(x, y)` (resetFrame: true default) - the
        // 3×3 TILE walk only (`:81694-81705`; a18-p2-2: `reframe_area`'s wall
        // half is not in the C#). `reframe_tiles_area` leaves `frame_important`
        // tiles intact (DW-1.6).
        let _ = square_tile_frame(world, x, y);
    }
    Some(landed)
}

/// `WorldGen.PlaceTile`'s torch arm (`WorldGen.cs:60395-60438`) plus the
/// liquid gate ahead of the write (`:60051-60061`): the torch family writes
/// `frameY = 22 * style` (`WorldGen.cs:60436`) — the style column `CheckTorch` preserves
/// and `TileLightScanner` reads (`tile_light/scanner.rs`'s `fy / 22` arm) —
/// only when the cell has a wall behind it OR an attachable support below /
/// left / right (`WorldGen.cs:60432-60437`). A refused placement writes no torch and keeps the
/// item (the caller's consumption gate); the `:60070-60079` Clear/reset still
/// ran on the live cell before the refusal, exactly like the C#. `style` is
/// the item's `placeStyle`
/// (0 plain … 23 shimmer, the 24 `ItemID.Sets.Torches` rows).
///
/// The liquid gate (`:60051-60061`): a cell with liquid refuses every torch
/// style EXCEPT 8 (Cursed) / 11 (Ichor) / 17 (Coral) — the three
/// `ItemID.Sets.WaterTorches` (`ItemID.cs:1372`); those three resolve their
/// `TileObjectData` sub-tile (`D_4_S8/S11/S17`, all `WaterPlacement.Allowed`),
/// so the `WaterPlacement != Allowed` refusal never fires for them. The C#
/// also reads `tile.checkingLiquid()`; the port reads it through the
/// runtime-published `World::is_checking_liquid` snapshot (A06-0079).
pub fn place_torch(world: &mut World, x: i32, y: i32, style: i32) -> bool {
    place_torch_collect(world, x, y, style, &mut Vec::new())
}

/// [`place_torch`] with the caller's kill collector: a torch removed by
/// `CheckTorch` during the tail `SquareTileFrame` (`WorldGen.cs:87772`
/// `KillTile(x, y)` -> `KillTile_DropItems` `case 4`) is folded into `kills`
/// as an `ObjectDrop` record so its item still spawns.
fn place_torch_collect(
    world: &mut World,
    x: i32,
    y: i32,
    style: i32,
    kills: &mut Vec<super::TileKill>,
) -> bool {
    let Some(prev) = world.tile(x, y).copied() else {
        return false;
    };
    // `:59970` — the occupancy gate passes for a non-solid new kind
    // (`!Main.tileSolid[4]`), so an already-active cell is overwritten by the
    // torch arm (`:60432-60436`); B3-21 — no wall refusal either.
    // `:60070-60073` — `Clear(Tile | TilePaint | Slope)` runs on an EMPTY
    // cell; an active occupant instead takes the `:60074-60079`
    // `ResetsHalfBrickPlacementAttempt` reset (half-brick + frames, only when
    // the occupant is not frame-important); its paint/coating/slope survive.
    let was_active = prev.active();
    // `:60051-60061` — the liquid gate (module doc). `TileID.Sets.Torches[4]`
    // is true, so the arm always judges a torch cell with liquid.
    // A06-0079 — the full C# gate `tile.liquid > 0 || tile.checkingLiquid()`.
    if prev.liquid > 0 || world.is_checking_liquid(x, y) {
        // `:60055` — `num == 4 && style != 8 && style != 11 && style != 17`.
        if !matches!(style, 8 | 11 | 17) {
            return false;
        }
        // `:60059-60063` — the water-torch sub-tiles' `WaterPlacement` is
        // `Allowed` (registry `D_4_S8`/`D_4_S11`/`D_4_S17`), so the refusal
        // never fires; an unregistered style would refuse (`GetTileData`
        // null skips the check in C# — the styles 8/11/17 are the only ones
        // past the gate above, and all three are registered).
        let allowed = crate::tileobject::def_for_tile(4)
            .and_then(|def| crate::tileobject::get_tile_data(def, style, 0))
            .is_none_or(|sub| {
                sub.water_placement == crate::tileobject::LiquidPlacement::Allowed
            });
        if !allowed {
            return false;
        }
    }
    // `:60070-60079` — the pre-arm Clear/reset mutates the LIVE cell before
    // the torch arm runs, so it is committed even when the support gate below
    // refuses (a refused placement on a dirty empty cell leaves it cleared;
    // an active non-important occupant loses half-brick + frames).
    let i = world.index(x, y);
    let mut tile = prev;
    let changed;
    if !was_active {
        let had_echo = world.invisible_block(x, y);
        clear_place_tile_cell(world, x, y, &mut tile);
        changed = had_echo || tile != prev;
    } else {
        reset_active_place_tile_cell(world, &prev, 4, &mut tile);
        changed = tile != prev;
    }
    if tile != prev {
        world.tiles[i] = tile;
    }
    // `WorldGen.cs:60432-60437` — the support gate: wall behind, OR the left neighbour
    // (active, slope 0 or even, solid-non-top-non-NotReallySolid / beam /
    // tree-trunk triple), OR the right neighbour (same, odd slopes), OR the
    // below neighbour (active, solid, platform-with-top-edge OR
    // non-solid-top flat). The neighbour reads are RAW `active()` (no
    // `nactive()` — actuated tiles still hold a torch at placement time;
    // `CheckTorch`'s later re-frame may drop it, exactly like the C#).
    // The tree triples read the diagonals RAW too (`tile7.type` /
    // `tile5.type` — no active gate, `:60432`).
    let left_ok = world.tile(x - 1, y).is_some_and(|t| {
        t.active()
            && (t.slope() == 0 || t.slope() % 2 != 1)
            && (side_support(t)
                || (crate::torch::is_tree_type(t.kind as i32)
                    && crate::torch::is_tree_type(
                        world.tile(x - 1, y - 1).map_or(0, |d| d.kind as i32),
                    )
                    && crate::torch::is_tree_type(
                        world.tile(x - 1, y + 1).map_or(0, |d| d.kind as i32),
                    )))
    });
    let right_ok = world.tile(x + 1, y).is_some_and(|t| {
        t.active()
            && (t.slope() == 0 || t.slope() % 2 != 0)
            && (side_support(t)
                || (crate::torch::is_tree_type(t.kind as i32)
                    && crate::torch::is_tree_type(
                        world.tile(x + 1, y - 1).map_or(0, |d| d.kind as i32),
                    )
                    && crate::torch::is_tree_type(
                        world.tile(x + 1, y + 1).map_or(0, |d| d.kind as i32),
                    )))
    });
    let below_ok = world.tile(x, y + 1).is_some_and(|t| {
        t.active()
            && is_solid_kind(t.kind)
            && ((crate::tiledata::SET_PLATFORMS.has(t.kind)
                && crate::torch::top_edge_can_be_attached_to(world, x, y + 1))
                || ((!crate::tiledata::TILE_SOLID_TOP.has(t.kind)
                    || (t.kind == 380 && t.slope() == 0))
                    && !crate::tileobject::not_really_solid(t.kind)
                    && !t.half_brick()
                    && t.slope() == 0))
    });
    if !(prev.wall > 0 || left_ok || right_ok || below_ok) {
        if changed {
            touch(world, x, y);
        }
        // `:60852-60859` — the common PlaceTile tail tests `tile.active()`:
        // the occupancy gate (`:59970`, `!Main.tileSolid[4]`) lets an active
        // non-solid occupant through and the pre-arm reset never clears
        // `active`, so a refused torch on a live occupant still takes the
        // tail — SquareWallFrame under TruncatesWalls, SquareTileFrame and
        // `result = true`. An empty cell stays inactive and returns false.
        if world.tile(x, y).is_some_and(|t| t.active()) {
            let kind = world.tile(x, y).map_or(0, |t| t.kind);
            if td::SET_TRUNCATES_WALLS.has(kind) {
                framing::reframe_walls_area(world, x, y, 1, true);
            }
            world.recompute_column_surface(x);
            for tk in framing::reframe_tiles_area(world, x, y, 1, true) {
                push_torch_kill(kills, tk);
            }
            return true;
        }
        return false;
    }
    // `:60432-60437` — the torch arm write: active, type 4, `frameY = 22 *
    // style`. The arm never writes `frameX`: the pre-Clear/reset left it 0 on
    // an empty / non-important cell, while a frame-important occupant keeps
    // its stale `frameX` and `SquareTileFrame` → `CheckTorch` preserves the
    // `>= 66` offset (`:87711-87713`: `if (tile.frameX >= 66) num = 66`,
    // then `frameX = num / 22 + num / 44 + num`).
    let cell = &mut world.tiles[i];
    cell.flags |= crate::tile::FLAG_ACTIVE;
    cell.kind = 4;
    cell.frame_y = (22 * style) as i16;
    touch(world, x, y);
    ensure_frame_important(world, 4);
    // `:60437`/`:60261` — the arm's `SquareTileFrame` (3x3, resetFrame true):
    // `WorldGen.TileFrame` returns immediately within five tiles of any edge
    // (`WorldGen.cs:82839`), so there `CheckTorch` never runs and the torch
    // keeps the `frameY` written above (and the frameX the pre-arm state
    // left) and the item is consumed. Away from the edge the frame walk's
    // `TileFrame` -> `CheckTorch` removes an unsupported torch (the gate above
    // can pass on a wall the `CheckTorch` 3x3 scan then judges differently);
    // the common tail's `tile.active()` (`:60852`) is then false and the
    // caller keeps the item. The tail's second `SquareTileFrame` (`:60858`)
    // re-walks the same 3x3 (frame-important centre, reset=false ring), so one
    // 3x3 pass yields the same state and the `CheckTorch` kill order.
    world.recompute_column_surface(x);
    let reframe_kills = framing::reframe_tiles_area(world, x, y, 1, true);
    let kept = world.tile(x, y).is_some_and(|t| t.active());
    for tk in reframe_kills {
        push_torch_kill(kills, tk);
    }
    kept
}

/// Folds a `CheckTorch` removal into the caller's kill records: the torches
/// `CheckTorch` removes (`WorldGen.cs:87772`) ride as `ObjectDrop`s
/// (`tile_kind`, `style = frame_y / 22`) — the same shape
/// `edit/kill.rs::actuation_square_frame` and `edit/shift.rs::fold_torch_kills`
/// push so the app resolves the style torch item.
fn push_torch_kill(kills: &mut Vec<super::TileKill>, tk: crate::torch::TorchKill) {
    kills.push(super::TileKill {
        kind: tk.kind,
        object_drops: vec![super::ObjectDrop {
            prefix: None,
            tile_kind: tk.kind,
            x: tk.x,
            y: tk.y,
            item: None,
            style: i32::from(tk.frame_y) / 22,
        }],
        ..Default::default()
    });
}

/// [`place_item_tile_kills_with_rng_players`] with BOTH the placement result
/// and the kill records surfaced: `PlaceTile` can return false while still
/// spawning a drop (the torch arm's `CheckTorch` -> `KillTile(x, y)`,
/// `WorldGen.cs:87772`), so the app must resolve `kills` even when `placed`
/// is false (the item is still kept, `Player.cs:40532-40541`).
pub fn place_item_tile_kills_with_rng_players_full(
    world: &mut World,
    x: i32,
    y: i32,
    kind: u16,
    style: i32,
    dir: i32,
    rng: &mut UnifiedRandom,
    players: &[(f32, f32, f32, f32)],
) -> (bool, Vec<super::TileKill>) {
    let mut kills = Vec::new();
    let placed = place_item_tile_impl(world, x, y, kind, style, dir, &mut kills, rng, players, false, &mut Vec::new());
    (placed, kills)
}

/// [`place_item_tile_kills_with_rng_players_full`] surfacing the cells the
/// TileObject route's `FlattenAnchors` pass flattened (`TileObject.cs:112-170`)
/// so the app seam runs `WorldGen.SlopeTile`'s dust, Dig 0 cue and player lift
/// per anchor (`world_sim::editing`, c29253).
pub fn place_item_tile_kills_with_rng_players_full_tracked(
    world: &mut World,
    x: i32,
    y: i32,
    kind: u16,
    style: i32,
    dir: i32,
    rng: &mut UnifiedRandom,
    players: &[(f32, f32, f32, f32)],
) -> (bool, Vec<super::TileKill>, Vec<(i32, i32)>) {
    let mut kills = Vec::new();
    let mut flattened = Vec::new();
    let placed = place_item_tile_impl(
        world, x, y, kind, style, dir, &mut kills, rng, players, false, &mut flattened,
    );
    (placed, kills, flattened)
}

/// `WorldGen.PlaceTile` case 4's side-support conjunction (`:60432`):
/// `(tileSolid && !tileSolidTop && !NotReallySolid) || IsBeam` — the tree
/// triple is judged inline by [`place_torch`] (it needs the diagonal
/// neighbours).
fn side_support(t: &crate::tile::Tile) -> bool {
    (is_solid_kind(t.kind)
        && !crate::tiledata::TILE_SOLID_TOP.has(t.kind)
        && !crate::tileobject::not_really_solid(t.kind))
        || crate::tiledata::SET_IS_BEAM.has(t.kind)
}

fn is_solid_kind(kind: u16) -> bool {
    crate::tiledata::TILE_SOLID.has(kind)
}

/// `WorldGen.HasValidGroundForAbigailsFlowerBelowSpot`
/// (`WorldGen.cs:73846-73863`): the spot is in-world with a 2-tile margin, the
/// tile below is active with mushroom grass 70, ash grass 633 or any
/// `Conversion.Grass` member, and it holds a bottom slope. Mirrors
/// `growth/decorations.rs:548` — that module is private, so the 624/700 arm
/// (a18-p1-2) calls this copy; promote both to one re-export if the module
/// ever opens up.
fn abigail_ground_below(world: &World, x: i32, y: i32) -> bool {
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

/// `Main.onlyShimmerOceanWorlds` (`Main.cs:2873-2883`):
/// `drunkWorld && tenthAnniversaryWorld && !remixWorld && !zenithWorld &&
/// !notTheBeesWorld` — `SpecialSeedFeatures.RainbowSandAndBlackSandWalls`
/// (`SpecialSeedFeatures.cs:93`), the first sand-paint branch of the
/// `PlaceTile` default arm (`WorldGen.cs:60836-60839`).
fn only_shimmer_ocean_worlds(world: &World) -> bool {
    use crate::seeds::SeedFlags as F;
    world.seeds.contains(F::DRUNK)
        && world.seeds.contains(F::TENTH_ANNIVERSARY)
        && !world.seeds.intersects(F::REMIX | F::ZENITH | F::NOT_THE_BEES)
}

/// `WorldGen.PlaceAlch` (`WorldGen.cs:45818-45917`): the seed write — plants
/// tile 82 (`frameX = 18 * style, frameY = 0`) on the style's soil, judged
/// 1:1 with the C# soil/liquid rules. `style` is the seed's `placeStyle`
/// (0 Daybloom … 6 Shiverthorn). `false` = refused, this function leaves the
/// cell as it found it. The `WorldGen.PlaceTile` `:60070-60079` pre-arm
/// Clear/reset is the dispatcher's (`place_item_tile_impl`'s `Main.tileAlch`
/// arm); direct `PlaceAlch` callers (e.g. `PlaceSuitableHerbHere`) skip it,
/// exactly like the C#. `PlaceAlch` also performs no `SquareTileFrame`
/// (`WorldGen.cs:45908-45913`); that tail belongs to the `WorldGen.PlaceTile`
/// dispatcher only (`:60852-60859`).
pub fn place_alch(world: &mut World, x: i32, y: i32, style: i32) -> bool {
    // `WorldGen.cs:45820-45827` — the C# null-creates both cells; the port
    // requires them in-world (an out-of-world write would be lost anyway).
    let Some(herb) = world.tile(x, y).copied() else {
        return false;
    };
    let Some(soil) = world.tile(x, y + 1).copied() else {
        return false;
    };
    // `WorldGen.cs:45830` — the herb cell must be empty and the soil below must be
    // `nactive()` — active and not actuated (`Tile.nactive`, `Tile.cs:240-246`;
    // wiring actuation keeps `FLAG_ACTIVE` and sets `FLAG_INACTIVE`) — and flat
    // (`!halfBrick() && slope() == 0`).
    if herb.active() || !crate::tileobject::nactive(&soil) || soil.half_brick() || soil.slope() != 0
    {
        return false;
    }
    // `WorldGen.cs:45835-45905` — the per-style soil sets (every style also accepts the
    // clay pot 78 and the planter box 380); shared with `check_alch`.
    let soil_rejected = match style {
        s @ 0..=6 => !ALCH_SOILS[s as usize].contains(&soil.kind),
        // No case matches: the C# switch falls through with the reject flag
        // still false — an out-of-range style plants with no checks at all.
        _ => false,
    };
    // `WorldGen.cs:45840-45904` — the liquid rules: styles 0-3 refuse any liquid, 4/6
    // refuse lava only, 5 (the ash style) refuses everything but lava.
    let herb_lava = herb.liquid_kind() == crate::tile::LiquidKind::Lava;
    let liquid_rejected = match style {
        0..=3 => herb.liquid > 0,
        4 | 6 => herb.liquid > 0 && herb_lava,
        5 => herb.liquid > 0 && !herb_lava,
        _ => false,
    };
    if soil_rejected || liquid_rejected {
        return false;
    }
    // `WorldGen.cs:45908-45913` — the write: `active, type = 82, frameX = 18 *
    // style, frameY = 0` plus `CopyPaintAndCoating(tile2)` (`Tile.cs:867-872` —
    // color, the Echo/`invisibleBlock` coating and fullbright). Wall and
    // liquid of the cell stay. C# `PlaceAlch` does NOT clear half-brick or
    // slope here: only the `WorldGen.PlaceTile` pre-Clear (`:60070-60073`)
    // does, and direct callers (`PlaceSuitableHerbHere`, `:46393-46418`) skip
    // it, so a stale slope/half-brick on the empty herb cell survives.
    let soil_echo = world.invisible_block(x, y + 1);
    let i = world.index(x, y);
    let cell = &mut world.tiles[i];
    cell.flags |= crate::tile::FLAG_ACTIVE;
    cell.kind = 82;
    cell.frame_x = (18 * style) as i16;
    cell.frame_y = 0;
    cell.set_paint(soil.paint());
    cell.flags =
        (cell.flags & !crate::tile::FLAG_FULLBRIGHT) | (soil.flags & crate::tile::FLAG_FULLBRIGHT);
    world.set_invisible_block(x, y, soil_echo);
    touch(world, x, y);
    // `Main.tileFrameImportant[82..84]` are boot statics (`Main.cs:7971-7973`);
    // mirror all three so the caller's re-frame keeps the fresh herb and any
    // sibling-stage herbs in the 3x3 (their frames are hand-written). `PlaceAlch`
    // itself never re-frames (`WorldGen.cs:45908-45913`): the `PlaceTile` common
    // tail (`:60852-60859`) runs `SquareTileFrame` once, and direct callers
    // (`PlaceSuitableHerbHere`, `:46393-46423`) none (A06-0082).
    for alch_kind in crate::tileobject::TILE_ALCH {
        ensure_frame_important(world, *alch_kind);
    }
    true
}

/// `WorldGen.PlaceTile` case 380 (`WorldGen.cs:60823-60826`): the planter-box
/// legacy write — `frameY = 18 * style`, active, type 380. The C# case itself
/// touches no other field, but the `:60070-60073` `Clear(Tile | TilePaint |
/// Slope)` already zeroed the empty cell's frames (`Tile.cs:750-751`), so the
/// write below zeroes `frameX` explicitly (`frameX = 0` in the impl) to match
/// (a18-pt2-2: the old doc claimed `frameX` was "left as the cell had it").
/// Tile 380 is NOT
/// registered in `TileObjectData` (vanilla routes it through this legacy
/// branch), so it never joins [`crate::tileobject::TABLE`].
fn place_planter_box(
    world: &mut World,
    x: i32,
    y: i32,
    style: i32,
    forced: bool,
    entity_free: bool,
    kills: &mut Vec<super::TileKill>,
) -> bool {
    let Some(prev) = world.tile(x, y).copied() else {
        return false;
    };
    // B3-21 - no wall refusal (the C# `PlaceTile` head has none).
    // `WorldGen.cs:59970` — the gate is `forced || Collision.EmptyTile(i, j)
    // || !Main.tileSolid[num]` (tile 380 is solid and has no convert case), so
    // a non-forced placement refuses an active occupant OR an entity overlap.
    // The 380 arm `:60823-60826` itself has no further gate: `forced` overwrites
    // an active occupant like the C#.
    if !(forced || (!prev.active() && entity_free) || !world.tile_solid_live(380)) {
        return false;
    }
    let i = world.index(x, y);
    let was_active = prev.active();
    let mut tile = prev;
    if !was_active {
        // B3-16 - `WorldGen.cs:60070-60073`'s `Clear(Tile | TilePaint | Slope)`
        // on the empty cell: stale frames/paint/coating/half-brick/slope are
        // wiped before the write (wall + liquid survive).
        world.set_invisible_block(x, y, false); // `ClearBlockPaintAndCoating`
        tile.flags &= !(crate::tile::FLAG_HALF_BRICK | crate::tile::FLAG_FULLBRIGHT);
        tile.set_slope(0);
        tile.set_paint(0);
        tile.frame_x = 0;
        tile.frame_y = 0;
    } else {
        // `:60074-60079` — the ACTIVE-cell reset (`forced` overwrite): paint,
        // coating and slope of the occupant survive.
        reset_active_place_tile_cell(world, &prev, 380, &mut tile);
    }
    tile.flags |= crate::tile::FLAG_ACTIVE;
    tile.kind = 380;
    tile.frame_y = (18 * style) as i16;
    world.tiles[i] = tile;
    touch(world, x, y);
    ensure_frame_important(world, 380); // `Main.cs:7918`
    square_tile_frame_into(world, x, y, kills);
    true
}

/// `WorldGen.PlaceTile` case 314 (`WorldGen.cs:60828-60830`) →
/// `Minecart.PlaceTrack` (`Minecart.cs:1486-1506`): active, type 314,
/// `frameY = -1` and the style's front frame — 0 → −1 (the unframed piece,
/// the `SquareTileFrame` tail `:60261` → `TileFrameImportant` case 314
/// `:85290-85294` refits it through `FrameTrack(pound: false)`, the app's
/// `minecart::refit_tracks_around` seam), 1 → `_firstPressureFrame` 20,
/// 2 → `_firstLeftBoostFrame` 31, 3 → `_firstRightBoostFrame` 30
/// (`Minecart.cs:519-546`; the constants are the app table's
/// `FIRST_*_FRAME`, `Minecart.cs:377-387` — frame 30 boosts right, 31 left).
/// Style 3 has no placing item (the three track items 2340/2492/2739 carry
/// placeStyles 0/1/2, `Item.cs:23502-23515`/`:24197`/`:26148-26163`); an
/// unregistered style writes only the frameY −1 (the C# switch has no
/// default). Research-71 §6 census — the f11 lane never ported PlaceTrack.
fn place_track(
    world: &mut World,
    x: i32,
    y: i32,
    style: i32,
    kills: &mut Vec<super::TileKill>,
) -> bool {
    let Some(prev) = world.tile(x, y).copied() else {
        return false;
    };
    // `:59970` — `!Main.tileSolid[314]` passes the occupancy gate, so an
    // already-active cell is overwritten by the 314 arm (`:60828-60830` →
    // `Minecart.PlaceTrack`); B3-21 — no wall refusal. `:60070-60073` — the
    // `Clear` runs only on an EMPTY cell.
    let was_active = prev.active();
    let i = world.index(x, y);
    if was_active {
        // `:60074-60079` — active-cell reset: 314 is in
        // `ResetsHalfBrickPlacementAttempt` (`TileID.cs:181`) and the occupant
        // is non-frame-important, so half-brick + both frames are cleared
        // before `Minecart.PlaceTrack` writes (paint/coating/slope survive).
        let mut tile = prev;
        reset_active_place_tile_cell(world, &prev, 314, &mut tile);
        world.tiles[i] = tile;
    } else {
        // `ClearBlockPaintAndCoating` (`Tile.cs:904-908`).
        world.set_invisible_block(x, y, false);
        let cell = &mut world.tiles[i];
        // B3-16 - the `Clear(Tile | TilePaint | Slope)` before the write.
        cell.flags &= !(crate::tile::FLAG_HALF_BRICK | crate::tile::FLAG_FULLBRIGHT);
        cell.set_slope(0);
        cell.set_paint(0);
        cell.frame_x = 0;
        cell.frame_y = 0;
    }
    let cell = &mut world.tiles[i];
    cell.flags |= crate::tile::FLAG_ACTIVE;
    cell.kind = 314;
    cell.frame_y = -1;
    match style {
        0 => cell.frame_x = -1,
        1 => cell.frame_x = crate::minecart::FIRST_PRESSURE_FRAME,
        2 => cell.frame_x = crate::minecart::FIRST_LEFT_BOOST_FRAME,
        3 => cell.frame_x = crate::minecart::FIRST_RIGHT_BOOST_FRAME,
        _ => {}
    }
    touch(world, x, y);
    ensure_frame_important(world, 314); // `Main.cs:7755`
    square_tile_frame_into(world, x, y, kills);
    true
}

/// `WorldGen.PlaceTile` case 19 (`WorldGen.cs:60818-60822`): the platform
/// legacy write — `frameY = 18 * style`, active, type 19. Like the planter
/// box, the case body touches no other field, but the `:60070-60073` `Clear`
/// zeroed the empty cell's frames first (the impl writes `frameX = 0`). Tile 19 is registered in `TileObjectData` but `CustomPlace`-false
/// (`registry.rs` D_19), so vanilla routes it through this legacy branch, NOT
/// `TileObject.Place`. `Main.tileFrameImportant[19]` is a boot static
/// (`Main.cs:7940`): mirroring it keeps the style's `frameY` through the
/// re-frame (the generic block chain would otherwise clobber it with a
/// merge-frame — the pre-fix defect, the platform drew as a plain block).
fn place_platform(
    world: &mut World,
    x: i32,
    y: i32,
    style: i32,
    forced: bool,
    entity_free: bool,
    kills: &mut Vec<super::TileKill>,
) -> bool {
    let Some(prev) = world.tile(x, y).copied() else {
        return false;
    };
    // B3-21 - no wall refusal.
    // `WorldGen.cs:59970` — the gate is `forced || Collision.EmptyTile(i, j)
    // || !Main.tileSolid[num]` (tile 19 is solid and has no convert case), so
    // a non-forced placement refuses an active occupant OR an entity overlap.
    // The 19 arm `:60818-60822` has no further gate: `forced` overwrites an
    // active occupant like the C#.
    if !(forced || (!prev.active() && entity_free) || !world.tile_solid_live(19)) {
        return false;
    }
    let i = world.index(x, y);
    let was_active = prev.active();
    let mut tile = prev;
    if !was_active {
        // B3-16 - the `Clear(Tile | TilePaint | Slope)` before the write.
        world.set_invisible_block(x, y, false); // `ClearBlockPaintAndCoating`
        tile.flags &= !(crate::tile::FLAG_HALF_BRICK | crate::tile::FLAG_FULLBRIGHT);
        tile.set_slope(0);
        tile.set_paint(0);
        tile.frame_x = 0;
        tile.frame_y = 0;
    } else {
        // `:60074-60079` — the ACTIVE-cell reset (`forced` overwrite): paint,
        // coating and slope of the occupant survive.
        reset_active_place_tile_cell(world, &prev, 19, &mut tile);
    }
    tile.flags |= crate::tile::FLAG_ACTIVE;
    tile.kind = 19;
    tile.frame_y = (18 * style) as i16;
    world.tiles[i] = tile;
    touch(world, x, y);
    ensure_frame_important(world, 19); // `Main.cs:7940`
    square_tile_frame_into(world, x, y, kills);
    true
}

/// `WorldGen.PlaceChest(x, y, type, notNearOtherChests, style)`'s tile-write
/// half (`WorldGen.cs:58401-58435`): the boulder-support refusal (`:58403-58406`),
/// then `TileObject.CanPlace`/`Place` (`:58407-58416`). Returns the placed
/// object's TOP-LEFT coords — the `Chest.CreateChest(objectData.xCoord,
/// objectData.yCoord)` inputs (`:58416`) — or `None` for the C# `-1` refusal.
/// The `notNearOtherChests` flag is `false` at every `34` host call site
/// (`MessageBuffer.cs:2003/:2045/:2080`), so the `NearOtherChests` gate
/// (`:58410-58413`) never fires there; the chest-store creation and the net
/// sends are app-scope (the `34 ChestUpdates` host arm, W4-g52).
///
/// The C# return value is `Chest.CreateChest(objectData.xCoord,
/// objectData.yCoord)` (`WorldGen.cs:58433`) — a chest INDEX or `-1`. This
/// function returns the coordinates that index is created from instead; the
/// index contract is owned by the app's chest store (`netglue`), so the test
/// below witnesses the coordinate/top-left half only (a18-pt1-9).
pub fn place_chest(world: &mut World, x: i32, y: i32, kind: u16, style: i32) -> Option<(i32, i32)> {
    // `:58403-58406` — a boulder under either support column refuses. The C#
    // reads `Main.tile[…].type` directly (no `active` test); an inactive cell's
    // type is 0, which is not a boulder, so the port's kind read matches.
    let boulder_below = |w: &World, cx: i32| {
        w.tile(cx, y + 1)
            .is_some_and(|t| td::SET_BOULDERS.has(t.kind))
    };
    if boulder_below(world, x) || boulder_below(world, x + 1) {
        return None;
    }
    let def = crate::tileobject::def_for_tile(kind)?;
    // `TileObject.CanPlace(x, y, type, style, 1, out objectData)` (`:58407`) —
    // dir 1, the world's placement stream + stickiness cache (the
    // `place_item_tile` registry-route precedent, S1-F-7b).
    let mut rand = std::mem::take(&mut world.place_rng);
    let instance = crate::tileobject::can_place(
        world,
        x,
        y,
        def,
        style,
        1,
        None,
        &mut rand,
        world.tile_object_random_cache,
    );
    // A06-0046 — `TileObject.Place`'s KillTile/SlopeTile draws stay on the
    // same stream restored to `world.place_rng` after.
    let out = match instance {
        Some(instance) => {
            if crate::tileobject::place(world, &instance, &mut rand) {
                Some((instance.x_coord, instance.y_coord))
            } else {
                None
            }
        }
        None => None,
    };
    world.place_rng = rand;
    out
}

#[cfg(test)]
mod tests {
    #![allow(non_snake_case)] // DW-IDs are part of the test names (traceability)
    use super::super::kill_tile;
    use super::super::tests::{
        doorway_world, ground_world, object_world, set_active, set_liquid, soil_world,
        ALCH_SOIL_TABLE,
    };
    use super::*;
    use crate::tile::FLAG_ACTIVE;

    /// The `WorldGen.cs:60070-60073` `Clear(Tile | TilePaint | Slope)` seed:
    /// paint 5, slope 2, half-brick, fullbright and a water fill on the
    /// INACTIVE target cell (10, 19).
    fn seed_stale_cell(w: &mut World) {
        let i = w.index(10, 19);
        w.tiles[i].set_paint(5);
        w.tiles[i].set_slope(2);
        w.tiles[i].flags |= crate::tile::FLAG_HALF_BRICK | crate::tile::FLAG_FULLBRIGHT;
        set_liquid(w, 10, 19, 200, false);
    }

    /// Assert the legacy arms' `Clear` mask: paint/slope/half-brick/fullbright
    /// wiped, the liquid kept (`TileDataType.Liquid` is excluded).
    fn assert_stale_cell_cleared(t: &Tile, label: &str) {
        assert_eq!(t.paint(), 0, "{label}: paint wiped");
        assert_eq!(t.slope(), 0, "{label}: slope wiped");
        assert!(!t.half_brick(), "{label}: half brick wiped");
        assert_eq!(
            t.flags & crate::tile::FLAG_FULLBRIGHT,
            0,
            "{label}: fullbright wiped"
        );
        assert_eq!(t.liquid, 200, "{label}: liquid survives");
    }

    /// W4-g52 — `WorldGen.PlaceChest`'s tile-write half (`WorldGen.cs:
    /// 58401-58435`): the boulder-support refusal and the top-left return the
    /// `Chest.CreateChest` call reads.
    #[test]
    fn w4_g52_place_chest_returns_the_top_left_and_refuses_boulders() {
        let mut w = object_world();
        // Target (14,19), origin (0,1) → top-left (14,18), support row 20.
        assert_eq!(place_chest(&mut w, 14, 19, 21, 0), Some((14, 18)));
        assert!(w.tile(14, 18).is_some_and(|t| t.active() && t.kind == 21));
        assert!(w.tile(15, 19).is_some_and(|t| t.active() && t.kind == 21));
        // Positive control for the SAME column: on an untouched copy of the
        // world the identical placement lands at (20,18), so the refusal below
        // is attributable to the boulder arm rather than to a missing support
        // or occupancy gate (a18-pt1-4).
        let mut control = object_world();
        assert_eq!(place_chest(&mut control, 20, 19, 21, 0), Some((20, 18)));
        // A boulder under either support column refuses (`:58403-58406`).
        let bi = w.index(20, 20);
        w.tiles[bi].kind = 138; // `TileID.Sets.Boulders`
        let before = w.revision;
        assert_eq!(place_chest(&mut w, 20, 19, 21, 0), None);
        assert!(!w.tile(20, 18).is_some_and(|t| t.active() && t.kind == 21));
        assert!(!w.tile(20, 19).is_some_and(|t| t.active() && t.kind == 21));
        assert_eq!(w.revision, before, "the boulder refusal writes nothing");
    }

    #[test]
    fn break_then_place_round_trips_a_tile() {
        let mut w = ground_world();
        assert_eq!(
            kill_tile(&mut w, 10, 20, true, &mut super::super::tests::rng()).map(|k| k.kind),
            Some(1)
        );
        assert!(!w.tile(10, 20).unwrap().active());
        assert_eq!(w.surface_of(10), 21);
        let before_place = w.revision;
        assert!(place_tile(&mut w, 10, 20, 0));
        let t = *w.tile(10, 20).unwrap();
        assert!(t.active() && t.kind == 0);
        // The generic-table frame is pinned against a control world that takes
        // the exact same break-then-place sequence (a18-pt1-11: the old
        // `>= 0` only excluded the `-1` sentinel). The 18 px grid check keeps
        // the value inside the tileset's frame space.
        let mut control = ground_world();
        assert_eq!(
            kill_tile(&mut control, 10, 20, true, &mut super::super::tests::rng()).map(|k| k.kind),
            Some(1)
        );
        assert!(place_tile(&mut control, 10, 20, 0));
        let c = *control.tile(10, 20).unwrap();
        assert_eq!(
            (t.frame_x, t.frame_y),
            (c.frame_x, c.frame_y),
            "the generic frame must match the control placement"
        );
        assert!(
            t.frame_x >= 0 && t.frame_y >= 0 && t.frame_x % 18 == 0 && t.frame_y % 18 == 0,
            "a real generic-table frame, not the sentinel/off-grid: {t:?}"
        );
        assert_eq!(w.surface_of(10), 20);
        // `World::revision` is a per-MUTATION cache key, not a per-operation
        // counter: `touch` (`edit.rs:1730-1733`) bumps it once for the edit,
        // but the writes that follow are granular — the `:60072` Clear's
        // `ClearBlockPaintAndCoating` (`set_invisible_block`), every inactive
        // cell of the 3×3 `SquareTileFrame` walk (`WorldGen.cs:81694-81705` →
        // `TileFrame`'s inactive clear `:82847-82852` / `clear_inactive_tile_frame`) and the centre `TileFrame` variant roll
        // each land in `World::set_frame_number`/`set_extras_at`, which are
        // documented as bumping "the way `tile_mut` does (the caches key on
        // it)" (`world.rs:2358-2401`). The invalidation contract is that the
        // place ADVANCES the revision (`ANALYSIS`, "`place_tile`/`kill_tile`
        // bump `world.revision` so the frame cache invalidates"); the exact
        // delta is the setters' business, and the refusal tests pin the
        // zero-bump half. (HEAD asserted `w.revision >= 2`.)
        assert!(
            w.revision > before_place,
            "the place must advance the revision so the caches invalidate"
        );
    }

    #[test]
    fn torch_keeps_its_explicit_frame() {
        let mut w = ground_world();
        assert!(place_tile(&mut w, 5, 19, 4));
        let t = *w.tile(5, 19).unwrap();
        assert!(t.active());
        assert_eq!((t.frame_x, t.frame_y), (0, 0));
    }

    #[test]
    fn placing_into_an_active_cell_fails() {
        let mut w = ground_world();
        assert!(!place_tile(&mut w, 5, 25, 0));
        assert!(!place_tile(&mut w, 999, 25, 0));
    }

    /// W4-e20 research-71 §6 census — `Minecart.PlaceTrack`
    /// (`Minecart.cs:1486-1506`, `WorldGen.cs:60828-60830`): the style's
    /// front frame — 0 → −1 (the refit seam takes it), 1 → 20 (pressure),
    /// 2 → 31 (the LEFT-boosting straight), 3 → 30 (right); `frameY = -1`
    /// always. The three track items carry placeStyles 0/1/2
    /// (`Item.cs:23502`/`:24197`/`:26148`); style 3 has no item.
    #[test]
    fn dw_e20_place_track_writes_the_style_front_frame() {
        for (style, front) in [(0i32, -1i16), (1, 20), (2, 31), (3, 30)] {
            let mut w = ground_world();
            // The `:60070-60073` Clear mask has stale state to wipe.
            seed_stale_cell(&mut w);
            assert!(place_item_tile(&mut w, 10, 19, 314, style, 1));
            let t = *w.tile(10, 19).unwrap();
            assert!(t.active() && t.kind == 314);
            assert_eq!((t.frame_x, t.frame_y), (front, -1), "style {style}");
            assert_stale_cell_cleared(&t, "track");
        }
        // An unregistered style writes only the frameY −1 (the C# switch
        // has no default — the frameX stays as the cell had it, 0 here).
        let mut w = ground_world();
        assert!(place_item_tile(&mut w, 10, 19, 314, 9, 1));
        assert_eq!(w.tile(10, 19).unwrap().frame_y, -1);
    }

    #[test]
    fn test_DW_2_1_object_kinds_route_through_the_registry() {
        // The work bench (tile 18, registry def 2x1) fills both cells through
        // the TileObject route; the legacy single-tile write would leave the
        // second cell inactive.
        let mut w = object_world();
        assert!(place_item_tile(&mut w, 10, 19, 18, 0, 1));
        for x in [10, 11] {
            let t = w.tile(x, 19).unwrap();
            assert!(t.active() && t.kind == 18, "bench cell ({x}, 19)");
        }
    }

    #[test]
    fn test_DW_2_1_non_registry_kinds_keep_the_legacy_path() {
        // Dirt (tile 0) has no registry entry: the legacy single-tile write
        // runs, generic framing assigned. The cell must be in the interior —
        // `TileFrame` returns within five tiles of the edge.
        let mut w = object_world();
        assert!(place_item_tile(&mut w, 10, 19, 0, 0, 1));
        let t = *w.tile(10, 19).unwrap();
        assert!(t.active() && t.kind == 0);
        assert!(t.frame_x >= 0 && t.frame_y >= 0);
        // The torch keeps its explicit frame through the same fallback
        // (`WorldGen.PlaceTile` case 4 lives in the legacy path).
        assert!(place_item_tile(&mut w, 7, 19, 4, 0, 1));
        let torch = w.tile(7, 19).unwrap();
        assert_eq!((torch.frame_x, torch.frame_y), (0, 0));
    }

    #[test]
    fn test_DW_2_4_route_place_frames_and_frame_important() {
        // Bench frames: `coordinate_full_width` 18, style 0
        // (`TileObjectData.cs:2818-2825`) — columns (0, 0) and (18, 0).
        let mut w = object_world();
        assert!(place_item_tile(&mut w, 10, 19, 18, 0, 1));
        assert_eq!(w.tile(10, 19).unwrap().frame_x, 0);
        assert_eq!(w.tile(11, 19).unwrap().frame_x, 18);
        assert_eq!(w.tile(10, 19).unwrap().frame_y, 0);
        // `place` marks the whole object `frame_important` (Phase 1 DW-1.3
        // guarantee, exercised through the route).
        assert!(w.frame_important[18]);

        // Chest (tile 21): 2x2, origin (0,1) — targeting (14, 19) fills
        // rows 18..=19 with frames x 0/18, y 0/18.
        assert!(place_item_tile(&mut w, 14, 19, 21, 0, 1));
        assert_eq!(w.tile(14, 18).unwrap().frame_x, 0);
        assert_eq!(w.tile(15, 18).unwrap().frame_x, 18);
        assert_eq!(w.tile(14, 19).unwrap().frame_y, 18);
        assert!(w.tile(15, 19).unwrap().active() && w.tile(15, 19).unwrap().kind == 21);
    }

    #[test]
    fn the_furniture_family_places_on_their_anchors() {
        // The `TileObjectData` verbatim data (see `tileobject.rs`): each kind
        // fills its footprint with the style-0 frames.
        // Piano 87 (3x2, origin (1,1)) at (10, 19): rows 18-19, x 9-11.
        let mut w = object_world();
        assert!(place_item_tile(&mut w, 10, 19, 87, 0, 1));
        for x in 9..=11 {
            for y in 18..=19 {
                let t = w.tile(x, y).unwrap();
                assert!(t.active() && t.kind == 87, "piano {x},{y}");
            }
        }
        // Dresser 88 (3x2), sink 172 (2x2, origin (0,1)), candelabra 100
        // (2x2), bookcase 101 (3x4, origin (1,3)), lamp 93 (1x3, origin
        // (0,2)), clock 104 (2x5, origin (0,4)) — the footprints fill. The
        // origins are literals transcribed from `TileObjectData`, asserted
        // against the registry def so a wrong def cannot move the expected
        // and actual cells together.
        assert_eq!(
            {
                let d = crate::tileobject::def_for_tile(87).unwrap();
                (d.origin.x, d.origin.y)
            },
            (1, 1),
            "piano 87 origin"
        );
        // kind, click x/y, width, height, TileObjectData origin x/y.
        let cases: &[(u16, i32, i32, usize, usize, i32, i32)] = &[
            (88, 10, 19, 3, 2, 1, 1),
            (172, 10, 19, 2, 2, 0, 1),
            (100, 10, 19, 2, 2, 0, 1),
            (101, 10, 19, 3, 4, 1, 3),
            (93, 10, 19, 1, 3, 0, 2),
            (104, 10, 19, 2, 5, 0, 4),
        ];
        for &(kind, tx, ty, w_, h, ox_, oy_) in cases {
            let mut w = object_world();
            assert!(place_item_tile(&mut w, tx, ty, kind, 0, 1), "place {kind}");
            let def = crate::tileobject::def_for_tile(kind).unwrap();
            assert_eq!(
                (def.origin.x, def.origin.y),
                (ox_, oy_),
                "kind {kind} registry origin"
            );
            let ox = tx - ox_;
            let oy = ty - oy_;
            for x in ox..ox + w_ as i32 {
                for y in oy..oy + h as i32 {
                    let t = w.tile(x, y).unwrap();
                    assert!(t.active() && t.kind == kind, "kind {kind} cell {x},{y}");
                }
            }
        }
    }

    #[test]
    fn the_bed_places_with_the_facing_alternate() {
        // `Style4x2` (`TileObjectData.cs:2555-2568`): facing left = the base
        // (frames 0/18/36/54), facing right = the `PlaceRight` alternate —
        // the second style column continues at frameX 72 (`Check4x2`'s
        // `frameX >= 72` branch, `WorldGen.cs:47416-47420`).
        let mut w = object_world();
        assert!(place_item_tile(&mut w, 11, 19, 79, 0, -1));
        // The origin (1, 1): the cells span x 10-13, rows 18-19; the frames
        // are the column strides 0/18/36/54.
        assert_eq!(w.tile(10, 18).unwrap().frame_x, 0);
        assert_eq!(w.tile(13, 19).unwrap().frame_x, 54);
        let mut w2 = object_world();
        assert!(place_item_tile(&mut w2, 11, 19, 79, 0, 1));
        // The `PlaceRight` alternate = style 1: the second style column
        // starts at frameX `CoordinateFullWidth` = 72 (`Check4x2`'s
        // `frameX >= 72` branch, `WorldGen.cs:47416-47420`).
        assert_eq!(w2.tile(10, 18).unwrap().frame_x, 72);
        assert_eq!(w2.tile(13, 19).unwrap().frame_x, 72 + 54);
        // The bottom row is 18 tall (`coordinate_heights [16, 18]`).
        assert_eq!(w2.tile(10, 19).unwrap().frame_y, 18);
    }

    #[test]
    fn the_candle_places_on_a_table_only() {
        // `StyleOnTable1x1` (`TileObjectData.cs:2325-2334`): the anchor is
        // `Table` — a bare floor refuses, a placed table accepts.
        let mut w = object_world();
        assert!(!place_item_tile(&mut w, 10, 19, 33, 0, 1));
        assert!(place_item_tile(&mut w, 10, 19, 14, 0, 1)); // the table
        assert!(place_item_tile(&mut w, 11, 17, 33, 0, 1)); // on its top
        assert!(w.tile(11, 17).unwrap().active() && w.tile(11, 17).unwrap().kind == 33);
    }

    #[test]
    fn the_chandelier_hangs_from_the_ceiling() {
        // `TileObjectData.cs:3139-3160`: `AnchorTop = (SolidTile | SolidSide,
        // 1, 1)` + `AnchorBottom Empty` — the doorway world's stone ceiling
        // at y = 16 carries the middle column.
        let mut w = doorway_world();
        assert!(place_item_tile(&mut w, 11, 17, 34, 0, 1));
        for x in 10..=12 {
            for y in 17..=19 {
                let t = w.tile(x, y).unwrap();
                assert!(t.active() && t.kind == 34, "chandelier {x},{y}");
            }
        }
        // The lantern (42, `Style1x2Top`) hangs the same way, 1x2.
        let mut w2 = doorway_world();
        assert!(place_item_tile(&mut w2, 10, 17, 42, 0, 1));
        assert!(w2.tile(10, 17).unwrap().kind == 42 && w2.tile(10, 18).unwrap().kind == 42);
    }

    #[test]
    fn test_DW_2_4_chair_direction_picks_the_alternate() {
        // Facing right, the `PlaceRight` alternate wins (`TileObject.cs:209`):
        // placement style 1 → frame_x 18. Facing left keeps the base (0).
        let mut w = object_world();
        assert!(place_item_tile(&mut w, 10, 19, 15, 0, 1));
        assert!(w.tile(10, 18).unwrap().active() && w.tile(10, 19).unwrap().active());
        assert_eq!(w.tile(10, 18).unwrap().frame_x, 18);
        let mut w2 = object_world();
        assert!(place_item_tile(&mut w2, 10, 19, 15, 0, -1));
        assert_eq!(w2.tile(10, 18).unwrap().frame_x, 0);
    }

    #[test]
    fn test_DW_2_4_partial_overlap_refuses_without_world_change() {
        // A block occupies one of the bench's two cells: the route refuses and
        // nothing is written — not even the free origin cell.
        let mut w = object_world();
        set_active(&mut w, 11, 19, 1);
        let before = w.revision;
        assert!(!place_item_tile(&mut w, 10, 19, 18, 0, 1));
        assert!(!w.tile(10, 19).unwrap().active(), "origin cell untouched");
        assert_eq!(w.tile(11, 19).unwrap().kind, 1, "occupant untouched");
        assert_eq!(w.revision, before, "no world change on refusal");
    }

    #[test]
    fn test_DW_2_4_world_edge_refuses() {
        // `CanPlace`'s 5-tile margin (`TileObject.cs:215`) rejects x = 3 and
        // writes nothing — snapshot the world to tell the margin refusal apart
        // from a support/occupancy refusal (a18-pt1-7).
        let mut w = object_world();
        let before_tiles = w.tiles.clone();
        let before_rev = w.revision;
        assert!(!place_item_tile(&mut w, 3, 19, 18, 0, 1));
        assert_eq!(w.tiles, before_tiles, "the margin refusal writes nothing");
        assert_eq!(w.revision, before_rev, "the margin refusal bumps no revision");
        // Positive control just inside the margin: the same bench places.
        assert!(
            place_item_tile(&mut w, 8, 19, 18, 0, 1),
            "x = 8 is inside the margin"
        );
    }

    #[test]
    fn test_DW_2_4_out_of_world_refuses() {
        // A column past the world is a different code path (`tile()` is
        // `None`) — keep it separate from the margin test (a18-pt1-7).
        let mut w = object_world();
        let before_tiles = w.tiles.clone();
        assert!(!place_item_tile(&mut w, 200, 19, 18, 0, 1), "out of world");
        assert_eq!(w.tiles, before_tiles, "the out-of-world refusal writes nothing");
    }

    #[test]
    fn place_style_shifts_the_frame_column() {
        // The item's `placeStyle` feeds `CalculatePlacementStyle`
        // (`TileObjectData.cs:1990-1998`): style 1 shifts the horizontal
        // style column by the bench's 36 px full width (2 cells x 18).
        let mut w = object_world();
        assert!(place_item_tile(&mut w, 10, 19, 18, 1, 1));
        assert_eq!(w.tile(10, 19).unwrap().frame_x, 36);
        assert_eq!(w.tile(11, 19).unwrap().frame_x, 54);
    }

    /// W4-f22 retire — the sign-TILE placement census: every sign-family kind
    /// routes through the `TileObject` registry (`CustomPlace` true,
    /// `TileObjectData.cs:3822-3947`), NOT the legacy `WorldGen.PlaceSign`
    /// (`WorldGen.cs:43781`, reached only from the `PlaceTile` dispatcher
    /// `:60166-60171` — the item-use path never enters it). The base def is
    /// 2x2 `Style2x2` with `Origin (0,1)` + `AnchorBottom (SolidTile|
    /// SolidWithTop|Table|SolidSide, 2, 0)` (`:3451-3460`), so a floor click
    /// at (10, 19) fills rows 18-19 with frameX 0/18, frameY 0/18 — the exact
    /// frames `Sign.ReadSign`'s origin decode reads (`Sign.cs:26-29`).
    #[test]
    fn the_sign_family_places_through_the_registry_route() {
        for kind in [55u16, 85, 425, 573, 510, 511] {
            assert!(
                crate::tileobject::routes_through_tile_object(kind, 0),
                "kind {kind} rides TileObject.CanPlace/Place"
            );
            let mut w = object_world();
            assert!(place_item_tile(&mut w, 10, 19, kind, 0, 1), "place {kind}");
            for x in [10, 11] {
                for y in [18, 19] {
                    let t = w.tile(x, y).unwrap();
                    assert!(t.active() && t.kind == kind, "kind {kind} cell {x},{y}");
                    assert_eq!(t.frame_x, if x == 10 { 0 } else { 18 });
                    assert_eq!(t.frame_y, if y == 18 { 0 } else { 18 });
                }
            }
            assert!(w.frame_important[kind as usize], "kind {kind} framed");
        }
    }

    /// W4-f22 retire — the tombstone styles: items 321/1173-1177/3229-3233
    /// all place tile 85 with `placeStyle` 0-10 (`Item.cs:5186-5195`,
    /// `:14405-14459`, `:29791-29805` — the Rich Gravestones 3229-3233 are
    /// the GOLD variants, `placeStyle = 6 + type - 3229`). Tile 85 has NO
    /// alternates (`TileObjectData.cs:3942-3947` — floor-only, `LavaDeath
    /// false`, `DrawYOffset 2`), so `CalculatePlacementStyle` = the style
    /// itself and `StyleHorizontal` puts it on the frameX column: style s
    /// writes frameX 36·s (+18 per column), frameY 0/18. The death-drop
    /// projectiles pick the style the same way (`Projectile.cs:25339-25350`:
    /// 201-205 → 1-5, 527-531 → 6-10, the 43 tombstone → 0).
    #[test]
    fn the_tombstone_style_shifts_the_frame_column() {
        for style in [0i32, 1, 5, 6, 10] {
            let mut w = object_world();
            assert!(place_item_tile(&mut w, 10, 19, 85, style, 1), "style {style}");
            let t = w.tile(10, 18).unwrap();
            assert_eq!(t.frame_x, (36 * style) as i16, "style {style} column");
            assert_eq!(t.frame_y, 0);
            assert_eq!(w.tile(11, 18).unwrap().frame_x, (36 * style + 18) as i16);
            assert_eq!(w.tile(10, 19).unwrap().frame_y, 18);
        }
        // No alternates: a ceiling-only world refuses the floor-only def
        // (the 55/425/510/511/573 wall/ceiling alternates do not exist here).
        let mut w = object_world();
        for x in 0..40 {
            let i = w.index(x, 20);
            w.tiles[i] = Tile::default(); // remove the floor
        }
        assert!(!place_item_tile(&mut w, 10, 19, 85, 0, 1));
    }

    /// W4-f22 retire — the sign mounting alternates (`TileObjectData.cs:
    /// 3824-3844` for 55, the same block for 425/573/510/511): alt 1 hangs
    /// from a ceiling (`AnchorTop`, origin (0,0), style 1 → frameX 36),
    /// alt 4 mounts on a wall (`AnchorWall`, style 4 → frameX 144). The
    /// frameY stays 0/18 in EVERY alternate — the mount rides frameX, which
    /// is why `Sign.ReadSign`'s `frameY/18` origin decode (`Sign.cs:27-29`)
    /// resolves all five mounts to the same top-left row.
    #[test]
    fn the_sign_mounts_ride_the_frame_x_alternates() {
        // Ceiling mount: a stone ceiling at y = 16, no floor support.
        let mut w = object_world();
        for x in 0..40 {
            let i = w.index(x, 20);
            w.tiles[i] = Tile::default();
            set_active(&mut w, x, 16, 1);
        }
        assert!(place_item_tile(&mut w, 10, 17, 55, 0, 1));
        for x in [10, 11] {
            for y in [17, 18] {
                let t = w.tile(x, y).unwrap();
                assert!(t.active() && t.kind == 55, "ceiling cell {x},{y}");
                assert_eq!(t.frame_x, if x == 10 { 36 } else { 54 }, "alt 1 style");
                assert_eq!(t.frame_y, if y == 17 { 0 } else { 18 });
            }
        }
        // Wall mount: no floor, no ceiling — walls behind the four cells.
        // Alt 4 has origin (0,0), so the click (10,18) IS the top-left and
        // the object fills rows 18-19 (the AnchorWall cells).
        let mut w2 = object_world();
        for x in 0..40 {
            let i = w2.index(x, 20);
            w2.tiles[i] = Tile::default();
        }
        for x in [10, 11] {
            for y in [18, 19] {
                let i = w2.index(x, y);
                w2.tiles[i].wall = 1;
            }
        }
        assert!(place_item_tile(&mut w2, 10, 18, 55, 0, 1));
        for x in [10, 11] {
            for y in [18, 19] {
                let t = w2.tile(x, y).unwrap();
                assert!(t.active() && t.kind == 55, "wall cell {x},{y}");
                assert_eq!(t.frame_x, if x == 10 { 144 } else { 162 }, "alt 4 style");
                assert_eq!(t.frame_y, if y == 18 { 0 } else { 18 });
            }
        }
    }

    #[test]
    fn test_DW_1_1_seeds_plant_on_csharp_soil_sets() {
        // The per-style soil literals transcribed from the C# switch
        // (`WorldGen.cs:45835-45904`), independent of `ALCH_SOILS` so a wrong
        // implementation table cannot pass this test.
        const CSHARP_SOILS: [(i32, &[u16]); 7] = [
            (0, &[2, 477, 492, 78, 380, 109]),
            (1, &[60, 78, 380]),
            (2, &[0, 59, 78, 380]),
            (3, &[661, 662, 203, 199, 23, 25, 78, 380]),
            (4, &[53, 78, 380, 116]),
            (5, &[57, 633, 78, 380]),
            (6, &[78, 380, 147, 161, 163, 164, 200]),
        ];
        // Every seed style plants on every soil of its C# set — the tile
        // reads `82` with `frameX = 18*style, frameY = 0`
        // (`WorldGen.cs:45908-45913`).
        for (style, soils) in CSHARP_SOILS {
            for soil in soils {
                let mut w = soil_world(*soil);
                assert!(
                    place_item_tile(&mut w, 10, 19, 82, style, 1),
                    "style {style} must plant on soil {soil}"
                );
                let t = *w.tile(10, 19).unwrap();
                assert!(t.active() && t.kind == 82, "soil {soil}");
                assert_eq!(
                    (t.frame_x, t.frame_y),
                    ((18 * style) as i16, 0),
                    "soil {soil}"
                );
            }
        }
        // The implementation table must be exactly the C# set per style
        // (order-free: the C# `!=` chain is a set).
        for (style, soils) in CSHARP_SOILS {
            let impl_soils = ALCH_SOILS[style as usize];
            assert_eq!(impl_soils.len(), soils.len(), "style {style} soil count");
            for soil in soils {
                assert!(impl_soils.contains(soil), "style {style} impl soil {soil}");
            }
        }
        // Per-style negative control: stone (1) is in NO style's soil set
        // (`WorldGen.cs:45835-45904`), so every style must refuse it — the
        // membership is observed, not mirrored from the impl table.
        for (style, _) in CSHARP_SOILS {
            let mut w = soil_world(1);
            assert!(
                !place_item_tile(&mut w, 10, 19, 82, style, 1),
                "style {style} must refuse stone"
            );
            assert!(
                !w.tile(10, 19).unwrap().active(),
                "style {style} writes nothing"
            );
        }
    }

    #[test]
    fn test_DW_1_1_seed_liquid_rules_by_style() {
        // `WorldGen.cs:45840-45904` — styles 0-3 refuse ANY liquid in the herb cell, 4/6
        // refuse lava only, 5 (ash) refuses everything but lava. Each style
        // sits on the first soil of its own set so only the liquid verdict
        // differs.
        for style in 0..=6i32 {
            let soil = ALCH_SOIL_TABLE[style as usize].1[0];
            // Water.
            let mut w = soil_world(soil);
            set_liquid(&mut w, 10, 19, 200, false);
            assert_eq!(
                place_item_tile(&mut w, 10, 19, 82, style, 1),
                matches!(style, 4 | 6),
                "style {style} in water"
            );
            // Lava.
            let mut wl = soil_world(soil);
            set_liquid(&mut wl, 10, 19, 200, true);
            assert_eq!(
                place_item_tile(&mut wl, 10, 19, 82, style, 1),
                style == 5,
                "style {style} in lava"
            );
        }
        // The style-5 positive control actually wrote the herb.
        let mut w5 = soil_world(57);
        set_liquid(&mut w5, 10, 19, 200, true);
        assert!(place_item_tile(&mut w5, 10, 19, 82, 5, 1));
        let t = *w5.tile(10, 19).unwrap();
        assert!(
            t.active() && t.kind == 82 && t.liquid == 200,
            "liquid survives the write"
        );
    }

    #[test]
    fn test_DW_1_1_seed_rejected_on_slope_or_half_brick_soil() {
        // `WorldGen.cs:45830` — the soil must be flat (`!halfBrick && slope == 0`).
        let cases: [(&str, fn(&mut Tile)); 2] = [
            ("half brick", |t: &mut Tile| {
                t.flags |= crate::tile::FLAG_HALF_BRICK
            }),
            ("slope", |t: &mut Tile| t.set_slope(1)),
        ];
        for (label, mutate) in cases {
            let mut w = soil_world(2);
            let i = w.index(10, 20);
            mutate(&mut w.tiles[i]);
            assert!(
                !place_item_tile(&mut w, 10, 19, 82, 0, 1),
                "{label} soil refuses the seed"
            );
            assert!(
                !w.tile(10, 19).unwrap().active(),
                "{label} soil writes nothing"
            );
        }
    }

    #[test]
    fn test_DW_1_1_seed_rejected_on_actuated_soil() {
        // `WorldGen.cs:45830` — the soil must pass `tile2.nactive()` (`Tile.cs:240-246`:
        // active AND not inActive). `Wiring.Actuate` keeps `FLAG_ACTIVE` and sets
        // `FLAG_INACTIVE`, so an actuated soil reads `active()` but fails
        // `nactive()` — vanilla refuses the seed and nothing is written. The
        // same soil without the actuated flag accepts it.
        let mut w = soil_world(2);
        let i = w.index(10, 20);
        w.tiles[i].flags |= crate::tile::FLAG_INACTIVE;
        assert!(
            !place_item_tile(&mut w, 10, 19, 82, 0, 1),
            "actuated soil refuses the seed"
        );
        assert!(
            !w.tile(10, 19).unwrap().active(),
            "actuated soil writes nothing"
        );
        // `Wiring.ReActive` clears the actuation bit; the identical soil now plants.
        w.tiles[i].flags &= !crate::tile::FLAG_INACTIVE;
        assert!(
            place_item_tile(&mut w, 10, 19, 82, 0, 1),
            "de-actuated soil accepts the seed"
        );
        let t = *w.tile(10, 19).unwrap();
        assert!(t.active() && t.kind == 82 && t.frame_x == 0 && t.frame_y == 0);
    }

    #[test]
    fn test_DW_1_1_place_item_tile_routes_82_via_place_alch() {
        // `Player.cs:40164` excludes 82 from the TileObject route even though
        // the registry now has the def: the planter box (380) is accepted as
        // soil by `PlaceAlch` (`WorldGen.cs:45836-45840`) while the registry anchor list
        // (`AnchorAlternateTiles {78}`) would refuse it — the discriminator
        // proves the seed went through the legacy `PlaceAlch` branch.
        let mut w = soil_world(380);
        assert!(place_item_tile(&mut w, 10, 19, 82, 0, 1));
        assert_eq!(w.tile(10, 19).unwrap().kind, 82);
        // And a style-2 seed carries its own frames.
        let mut w2 = soil_world(0);
        assert!(place_item_tile(&mut w2, 10, 19, 82, 2, 1));
        assert_eq!(
            (
                w2.tile(10, 19).unwrap().frame_x,
                w2.tile(10, 19).unwrap().frame_y
            ),
            (36, 0)
        );
    }

    #[test]
    fn test_DW_1_1_alch_reframe_keeps_herb_frames() {
        // The post-placement 3x3 re-frame must leave the fresh herb — and any
        // sibling-stage herb — framed as written (`Main.tileFrameImportant
        // [82..84]` are boot statics, `Main.cs:7971-7973`).
        let mut w = soil_world(0); // dirt — a style-2 (Blinkroot) soil
        // A blooming sibling with explicit frames two cells away (outside the
        // 3x3 `SquareTileFrame`; never visited in C#).
        let i = w.index(12, 19);
        w.tiles[i] = Tile {
            kind: 84,
            frame_x: 90,
            frame_y: 0,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        // c27833 — the legacy herb tail is the 3×3 `SquareTileFrame`: a
        // distance-2 cell keeps its paint/slope while the 3×3 ring cell takes
        // `TileFrame`'s inactive clear (`WorldGen.cs:81694-81705`,
        // `:82847-82852`).
        let far = w.index(8, 18);
        w.tiles[far].set_paint(5);
        w.tiles[far].set_slope(2);
        let ring = w.index(9, 18);
        w.tiles[ring].set_paint(5);
        w.tiles[ring].set_slope(2);
        assert!(place_item_tile(&mut w, 10, 19, 82, 2, 1));
        let fresh = *w.tile(10, 19).unwrap();
        assert_eq!((fresh.kind, fresh.frame_x, fresh.frame_y), (82, 36, 0));
        let sibling = *w.tile(12, 19).unwrap();
        assert_eq!(
            (sibling.kind, sibling.frame_x, sibling.frame_y),
            (84, 90, 0),
            "the re-frame must not re-frame the sibling herb"
        );
        let far_t = *w.tile(8, 18).unwrap();
        assert_eq!(
            (far_t.paint(), far_t.slope()),
            (5, 2),
            "the 3x3 SquareTileFrame never visits the distance-2 cell"
        );
        let ring_t = *w.tile(9, 18).unwrap();
        assert_eq!(
            (ring_t.paint(), ring_t.slope()),
            (0, 0),
            "the 3x3 ring cell takes TileFrame's inactive clear"
        );
        for kind in [82u16, 83, 84] {
            assert!(w.frame_important[kind as usize], "frame_important[{kind}]");
        }
        // The paint rode over from the soil (`CopyPaintAndCoating`).
        let mut wp = soil_world(2);
        let i = wp.index(10, 20);
        wp.tiles[i].set_paint(7);
        assert!(place_item_tile(&mut wp, 10, 19, 82, 0, 1));
        assert_eq!(wp.tile(10, 19).unwrap().paint(), 7);
    }

    #[test]
    fn test_DW_1_3_planter_box_items_write_frame_y() {
        // `WorldGen.cs:60823-60826` — `frameY = 18 * style`, type 380. The
        // `:60070-60073` Clear zeroes both frames, so a stale non-zero
        // `frameX`/`frameY` must be wiped (a18-pt2-2: the old virgin-cell
        // assertion could not tell "left untouched" from "zeroed").
        for style in 0..=7i32 {
            let mut w = object_world();
            // The `:60070-60073` Clear mask has stale state to wipe.
            seed_stale_cell(&mut w);
            let i = w.index(10, 19);
            w.tiles[i].frame_x = 40;
            w.tiles[i].frame_y = 30;
            assert!(
                place_item_tile(&mut w, 10, 19, 380, style, 1),
                "style {style}"
            );
            let t = *w.tile(10, 19).unwrap();
            assert!(t.active() && t.kind == 380, "style {style}");
            assert_eq!(t.frame_y, (18 * style) as i16, "style {style}");
            assert_eq!(t.frame_x, 0, "the Clear zeroes frameX");
            assert!(w.frame_important[380], "frame_important[380]");
            assert_stale_cell_cleared(&t, "planter box");
        }
    }

    #[test]
    fn test_DW_1_3_planter_box_stays_out_of_the_registry() {
        // Tile 380 is not in `TileObjectData` (vanilla places it through the
        // legacy case): no registry def, and an occupied cell refuses.
        assert!(crate::tileobject::def_for_tile(380).is_none());
        let mut w = object_world();
        set_active(&mut w, 10, 19, 1);
        let before = w.revision;
        assert!(!place_item_tile(&mut w, 10, 19, 380, 0, 1));
        assert_eq!(w.revision, before, "a refused placement writes nothing");
        assert!(w.tile(10, 19).unwrap().active() && w.tile(10, 19).unwrap().kind == 1);
    }

    /// S1-P-i32: `WorldGen.PlaceTile` case 19 (`WorldGen.cs:60818-60822`) —
    /// the platform legacy write is `frameY = 18 * style`, type 19, with
    /// `Main.tileFrameImportant[19]` mirrored (`Main.cs:7940`). The pre-fix
    /// port fell through to the generic single-tile write, which left the
    /// frames at the `-1` sentinel and never marked the kind frame-important,
    /// so the re-frame drew the platform as a plain merged block.
    #[test]
    fn s1_p_i32_platform_items_write_the_style_frame_y() {
        // Tile 19 is registered but `CustomPlace`-false: the legacy route.
        assert!(crate::tileobject::def_for_tile(19).is_some());
        assert!(!crate::tileobject::routes_through_tile_object(19, 0));
        for style in [0i32, 1, 2, 5] {
            let mut w = object_world();
            // The `:60070-60073` Clear mask has stale state to wipe.
            seed_stale_cell(&mut w);
            assert!(
                place_item_tile(&mut w, 10, 19, 19, style, 1),
                "style {style}"
            );
            let t = *w.tile(10, 19).unwrap();
            assert!(t.active() && t.kind == 19, "style {style}");
            assert_eq!(t.frame_y, (18 * style) as i16, "style {style} frameY");
            assert!(w.frame_important[19], "frame_important[19] mirrored");
            assert_stale_cell_cleared(&t, "platform");
        }
        // c27833 — the legacy platform tail is the 3×3 `SquareTileFrame`
        // (`WorldGen.cs:81694-81705`), not the radius-2 5×5 superset: a
        // distance-2 cell keeps its paint/slope.
        let mut w = object_world();
        let far = w.index(8, 19);
        w.tiles[far].set_paint(5);
        w.tiles[far].set_slope(2);
        assert!(place_item_tile(&mut w, 10, 19, 19, 0, 1));
        let far_t = *w.tile(8, 19).unwrap();
        assert_eq!(
            (far_t.paint(), far_t.slope()),
            (5, 2),
            "the 3x3 SquareTileFrame never visits the distance-2 cell"
        );
        // An occupied cell refuses and writes nothing (the case-19 guard).
        let mut w = object_world();
        set_active(&mut w, 10, 19, 1);
        let before = w.revision;
        assert!(!place_item_tile(&mut w, 10, 19, 19, 0, 1));
        assert_eq!(w.revision, before, "a refused placement writes nothing");
    }

    #[test]
    fn seed_style_out_of_range_runs_no_checks_like_the_csharp_switch() {
        // `WorldGen.cs:45833-45905` — a style outside 0-6 matches no switch
        // case, the reject flag stays false, and the herb plants unchecked
        // with `frameX = 18 * style`. Unreachable from the seed items (their
        // placeStyle is 0-6) — pinned 1:1 with the fall-through.
        let mut w = soil_world(1);
        assert!(place_item_tile(&mut w, 10, 19, 82, 9, 1));
        let t = *w.tile(10, 19).unwrap();
        assert_eq!((t.kind, t.frame_x, t.frame_y), (82, 162, 0));
    }

    #[test]
    fn test_DW_1_5_seed_rejected_on_wrong_soil_leaves_cell_untouched() {
        // Style 0 refuses sand (53) and stone (1); style 1 refuses dirt (2).
        // The cell stays empty and the world untouched (`PlaceAlch` returns
        // before any write, `WorldGen.cs:45906-45916`).
        for (style, soil) in [(0i32, 53u16), (0, 1), (1, 2), (4, 2), (6, 2)] {
            let mut w = soil_world(soil);
            let before: Vec<Tile> = w.tiles.clone();
            assert!(
                !place_item_tile(&mut w, 10, 19, 82, style, 1),
                "style {style} must refuse soil {soil}"
            );
            assert_eq!(before, w.tiles, "soil {soil}: world unchanged");
        }
    }

    #[test]
    fn test_DW_1_5_lava_rules_refuse_by_style() {
        // Style 4 (waterleaf) in lava: refused, cell and liquid unchanged
        // (the DW-1.5 dirty case); style 5 (fireblossom) is the positive
        // control (covered in DW-1.1's liquid test).
        let mut w = soil_world(53);
        set_liquid(&mut w, 10, 19, 200, true);
        let before: Vec<Tile> = w.tiles.clone();
        assert!(!place_item_tile(&mut w, 10, 19, 82, 4, 1));
        assert_eq!(before, w.tiles, "world unchanged");
        assert!(w.tile(10, 19).unwrap().liquid == 200, "liquid untouched");
    }

    /// AUDIT 3 c3010 — `WorldGen.PlaceTile`'s pre-arm `Clear(Tile | TilePaint |
    /// Slope)` (`WorldGen.cs:60070-60073`, `Tile.cs:744-790`) runs on the
    /// empty target cell BEFORE the `Main.tileAlch` dispatch
    /// (`:60774-60777`) to `PlaceAlch` (`:45818-45917`): a seed refusal
    /// (`:45906-45916`) leaves the cleared cell behind (frames/paint/coating/
    /// slope gone, the wall and liquid kept). The active-occupant arm takes
    /// the `:60074-60079` reset instead (`ResetsHalfBrickPlacementAttempt[82]`
    /// is true, `TileID.cs:181`, and the occupant `1` is not frame-important).
    #[test]
    fn c3010_place_alch_refusal_keeps_the_place_tile_pre_clear() {
        // Style 0 refuses stone (1) (`:45836-45839`).
        let mut w = soil_world(1);
        let i = w.index(10, 19);
        w.tiles[i].set_paint(5);
        w.tiles[i].set_slope(2);
        w.tiles[i].frame_x = 36;
        w.tiles[i].frame_y = 18;
        w.tiles[i].flags |= crate::tile::FLAG_HALF_BRICK | crate::tile::FLAG_FULLBRIGHT;
        w.set_invisible_block(10, 19, true);
        w.tiles[i].wall = 4;
        assert!(
            !place_item_tile(&mut w, 10, 19, 82, 0, 1),
            "stone refuses the style-0 seed"
        );
        let t = *w.tile(10, 19).unwrap();
        assert!(!t.active(), "no herb landed");
        assert_eq!((t.frame_x, t.frame_y), (0, 0), "the Clear zeroed the frames");
        assert_eq!((t.paint(), t.slope()), (0, 0), "paint + slope wiped");
        assert!(!t.half_brick(), "half-brick wiped");
        assert_eq!(
            t.flags & crate::tile::FLAG_FULLBRIGHT,
            0,
            "fullbright wiped"
        );
        assert!(!w.invisible_block(10, 19), "Echo coating wiped");
        assert_eq!(t.wall, 4, "the wall survives the Clear");

        // Active non-frame-important occupant + refused seed: the
        // `:60074-60079` reset still runs (half-brick + frames only; the
        // paint/coating of an active cell survives). The refused seed still
        // falls to the `:60852-60859` common tail: the surviving occupant is
        // `SquareTileFrame`d and the call answers `true` (c27835/c27836).
        let mut w = soil_world(1);
        set_active(&mut w, 10, 19, 1);
        let i = w.index(10, 19);
        w.tiles[i].flags |= crate::tile::FLAG_HALF_BRICK;
        w.tiles[i].frame_x = 36;
        w.tiles[i].frame_y = 18;
        w.tiles[i].set_paint(5);
        let ring = w.index(9, 18);
        w.tiles[ring].set_paint(5);
        w.tiles[ring].set_slope(2);
        assert!(
            place_item_tile(&mut w, 10, 19, 82, 0, 1),
            "the active occupant keeps the tail's result = true"
        );
        let t = *w.tile(10, 19).unwrap();
        assert!(t.active() && t.kind == 1, "occupant stays");
        assert!(!t.half_brick(), "the active reset cleared the half-brick");
        assert_eq!(t.paint(), 5, "an active cell keeps its paint");
        let ring_t = *w.tile(9, 18).unwrap();
        assert_eq!(
            (ring_t.paint(), ring_t.slope()),
            (0, 0),
            "the refused arm's tail ran SquareTileFrame (3x3 ring clear)"
        );
    }

    /// c27820/c27821 — C# `PlaceAlch` (`WorldGen.cs:45908-45913`) never touches
    /// the herb cell's half-brick/slope; only the `WorldGen.PlaceTile`
    /// pre-Clear (`:60070-60073`) does. A direct `place_alch` call (the
    /// `PlaceSuitableHerbHere` path, `:46393-46418`) keeps a stale
    /// half-brick/slope while the dispatcher route clears them.
    #[test]
    fn c27820_place_alch_preserves_stale_slope_and_half_brick_on_the_direct_path() {
        let mut w = soil_world(2); // dirt — style 0 soil
        let i = w.index(10, 19);
        w.tiles[i].flags |= crate::tile::FLAG_HALF_BRICK;
        w.tiles[i].set_slope(2);
        assert!(place_alch(&mut w, 10, 19, 0));
        let t = *w.tile(10, 19).unwrap();
        assert!(t.active() && t.kind == 82);
        assert!(t.half_brick(), "direct PlaceAlch keeps the stale half-brick");
        assert_eq!(t.slope(), 2, "direct PlaceAlch keeps the stale slope");
        // The dispatcher route still clears both through the `:60070-60073`
        // pre-Clear before `PlaceAlch` writes.
        let mut w = soil_world(2);
        let i = w.index(10, 19);
        w.tiles[i].flags |= crate::tile::FLAG_HALF_BRICK;
        w.tiles[i].set_slope(2);
        assert!(place_item_tile(&mut w, 10, 19, 82, 0, 1));
        let t = *w.tile(10, 19).unwrap();
        assert!(!t.half_brick(), "the dispatcher pre-Clear wipes half-brick");
        assert_eq!(t.slope(), 0, "the dispatcher pre-Clear wipes slope");
    }

    /// c27824/c27825/c27826 — placing 314 over an ACTIVE non-frame-important
    /// half-brick occupant takes the `:60074-60079` reset (`314` is in
    /// `ResetsHalfBrickPlacementAttempt`, `TileID.cs:181`): half-brick and
    /// frames are cleared before `Minecart.PlaceTrack` writes.
    #[test]
    fn c27824_place_track_resets_active_half_brick_occupant() {
        let mut w = object_world();
        set_active(&mut w, 10, 19, 1);
        let i = w.index(10, 19);
        w.tiles[i].flags |= crate::tile::FLAG_HALF_BRICK;
        w.tiles[i].frame_x = 36;
        w.tiles[i].frame_y = 18;
        assert!(place_item_tile(&mut w, 10, 19, 314, 9, 1));
        let t = *w.tile(10, 19).unwrap();
        assert!(t.active() && t.kind == 314);
        assert!(!t.half_brick(), "the active reset clears the half-brick");
        assert_eq!((t.frame_x, t.frame_y), (0, -1));
    }

    /// The dials ARE registry objects: `D_356`/`D_663` are 2x3 `Style2xX`
    /// with `UsesCustomCanPlace` (`TileObjectData.cs:3802-3805`; the registry
    /// defs), so `place_item_tile` routes through `TileObject.CanPlace`/
    /// `Place` (`WorldGen.cs:60662-60673`, `Place2xX`) rather than the legacy
    /// single-tile write. The full 2x3 body lands with frameX 0/18 and
    /// frameY 0/18/36 — exactly the shape `interact_at`'s dial arm reads
    /// (`Player.cs:32636`/`:32646`).
    #[test]
    fn dial_tiles_place_through_the_registry() {
        for kind in [356u16, 663] {
            assert!(
                crate::tileobject::routes_through_tile_object(kind, 0),
                "kind {kind} rides TileObject.CanPlace/Place"
            );
            let mut w = object_world();
            // Click (11, 19): origin (1, 2) → top-left (10, 17), 2x3 body —
            // the exact `w4_g78` echo-monolith shape.
            assert!(place_item_tile(&mut w, 11, 19, kind, 0, 1), "place {kind}");
            for dx in 0..2 {
                for dy in 0..3 {
                    let t = w.tile(10 + dx, 17 + dy).unwrap();
                    assert!(
                        t.active() && t.kind == kind,
                        "kind {kind} cell ({}, {})",
                        10 + dx,
                        17 + dy
                    );
                    assert_eq!(t.frame_x, (dx * 18) as i16, "kind {kind} frameX");
                    assert_eq!(t.frame_y, (dy * 18) as i16, "kind {kind} frameY");
                }
            }
        }
    }

    // ---- S1-P-i42: the torch placement arm (WorldGen.cs:60395-60438) -------

    #[test]
    fn the_torch_style_rides_frame_y_at_22_per_style() {
        // `:60436` — `frameY = 22 * style`. Every torch style writes its own
        // row; `CheckTorch` keeps frameY (it only sets frameX).
        for style in [0i32, 1, 5, 9, 13, 16, 23] {
            let mut w = object_world();
            assert!(
                place_item_tile(&mut w, 10, 19, 4, style, 1),
                "style {style} places on the floor"
            );
            let t = *w.tile(10, 19).unwrap();
            assert!(t.active() && t.kind == 4, "style {style}");
            assert_eq!(t.frame_y, (22 * style) as i16, "style {style} frameY");
        }
    }

    #[test]
    fn the_torch_places_on_a_wall_only_cell() {
        // `:60432` — `tile.wall > 0` holds the torch with no block support.
        let mut w = object_world();
        // (10, 10): no floor (the floor is y = 20), no neighbours — wall only.
        let i = w.index(10, 10);
        w.tiles[i].wall = 2;
        assert!(place_item_tile(&mut w, 10, 10, 4, 0, 1));
        let t = *w.tile(10, 10).unwrap();
        assert!(t.active() && t.kind == 4);
        // CheckTorch's wall arm sets frameX 0 (`:87766-87768`).
        assert_eq!(t.frame_x, 0);
    }

    #[test]
    fn the_torch_refuses_a_supportless_empty_cell() {
        // `:60432` — no wall, no support: the gate refuses, nothing writes.
        let mut w = object_world();
        let before: Vec<Tile> = w.tiles.clone();
        assert!(!place_item_tile(&mut w, 10, 10, 4, 0, 1));
        assert_eq!(before, w.tiles, "the refused placement writes nothing");
    }

    #[test]
    fn the_torch_places_on_a_side_block() {
        // `:60432` — the left/right solid support (the side arm).
        let mut w = object_world();
        set_active(&mut w, 9, 10, 1); // stone left of (10, 10)
        assert!(place_item_tile(&mut w, 10, 10, 4, 0, 1));
        let t = *w.tile(10, 10).unwrap();
        assert!(t.active() && t.kind == 4);
        // CheckTorch's left arm sets frameX 22 (`:87758-87761`).
        assert_eq!(t.frame_x, 22);
    }

    #[test]
    fn the_plain_torch_refuses_liquid_but_the_water_torches_place() {
        // `:60051-60061` — a liquid cell refuses every style except 8/11/17
        // (the WaterTorches, ItemID.cs:1372).
        for style in [0i32, 1, 5, 9, 13, 16, 23] {
            let mut w = object_world();
            set_liquid(&mut w, 10, 19, 200, false);
            assert!(
                !place_item_tile(&mut w, 10, 19, 4, style, 1),
                "style {style} refuses water"
            );
            assert!(!w.tile(10, 19).unwrap().active(), "style {style} writes nothing");
        }
        for style in [8i32, 11, 17] {
            let mut w = object_world();
            set_liquid(&mut w, 10, 19, 200, false);
            assert!(
                place_item_tile(&mut w, 10, 19, 4, style, 1),
                "water torch style {style} places"
            );
            let t = *w.tile(10, 19).unwrap();
            assert!(t.active() && t.kind == 4, "style {style}");
            assert_eq!(t.frame_y, (22 * style) as i16, "style {style} frameY");
            assert_eq!(t.liquid, 200, "the liquid survives the write");
        }
    }

    #[test]
    fn the_water_torch_places_in_lava_the_csharp_gate_reads_water_placement_only() {
        // The 8/11/17 sub-tiles carry `lava_placement: Allowed` (registry
        // D_4_S8/S11/S17), so the C#'s `WaterPlacement != Allowed` gate
        // (`:60060`) — which reads WaterPlacement only — lets them into lava
        // too. The port's gate reads water_placement (Allowed), so lava is
        // accepted exactly like the C# (the lava_death flag is a separate
        // post-placement system, unported).
        let mut w = object_world();
        set_liquid(&mut w, 10, 19, 200, true);
        assert!(place_item_tile(&mut w, 10, 19, 4, 8, 1));
        assert!(w.tile(10, 19).unwrap().active());
    }

    #[test]
    fn the_torch_overwrites_an_occupied_cell() {
        // `:59970` — the gate ORs `!Main.tileSolid[4]` (tile 4 is not solid),
        // so an occupied cell passes and the torch arm (`:60432-60436`)
        // overwrites it — solid and non-solid occupants alike.
        for occupant in [1u16, 3] {
            let mut w = object_world();
            set_active(&mut w, 10, 19, occupant);
            assert!(
                place_item_tile(&mut w, 10, 19, 4, 0, 1),
                "occupant {occupant} is overwritten"
            );
            let t = *w.tile(10, 19).unwrap();
            assert!(t.active() && t.kind == 4, "occupant {occupant}");
        }
    }

    // ---- W4-d1 retire: the forced-placement route (WorldGen.cs:59939) ----

    /// B3-21 - `WorldGen.PlaceTile` (`WorldGen.cs:59939-60870`) has NO wall
    /// gate: both the plain `place_tile` and the forced route place in front
    /// of the unbreakable wall 350. The wall survives the write
    /// (`:60070-60073`'s Clear excludes walls) and the frame matches a
    /// wall-free twin cell's (a18-pt1-8: the old `>= 0` assertion held for any
    /// non-sentinel frame).
    #[test]
    fn b3_21_the_wall_350_cell_places_on_both_routes() {
        // Plain route: a walled world and a wall-free twin take the identical
        // single placement, so the wall must change neither kind nor frames.
        let mut walled = object_world();
        let i = walled.index(10, 19);
        walled.tiles[i].wall = WALL_UNBREAKABLE;
        assert!(place_tile(&mut walled, 10, 19, 53));
        let mut bare = object_world();
        assert!(place_tile(&mut bare, 10, 19, 53));
        let t = *walled.tile(10, 19).unwrap();
        let c = *bare.tile(10, 19).unwrap();
        assert!(t.active() && t.kind == 53);
        assert_eq!(t.wall, WALL_UNBREAKABLE, "the wall survives the Clear");
        assert_eq!(
            (t.frame_x, t.frame_y),
            (c.frame_x, c.frame_y),
            "the wall-350 frame must equal the wall-free twin's"
        );
        assert!(
            t.frame_x >= 0 && t.frame_y >= 0 && t.frame_x % 18 == 0 && t.frame_y % 18 == 0,
            "the SquareTileFrame tail writes a real tile frame"
        );

        // The forced route places too — the same twin comparison.
        let mut walled = object_world();
        let i = walled.index(10, 19);
        walled.tiles[i].wall = WALL_UNBREAKABLE;
        assert!(place_tile_forced(&mut walled, 10, 19, 53));
        let mut bare = object_world();
        assert!(place_tile_forced(&mut bare, 10, 19, 53));
        let t = *walled.tile(10, 19).unwrap();
        let c = *bare.tile(10, 19).unwrap();
        assert!(t.active() && t.kind == 53);
        assert_eq!(t.wall, WALL_UNBREAKABLE);
        assert_eq!((t.frame_x, t.frame_y), (c.frame_x, c.frame_y));
    }

    /// The forced route keeps the cell's liquid (the Clear is
    /// `Tile | TilePaint | Slope` — `TileDataType.Liquid` excluded,
    /// `:59475`), wipes the stale paint/slope of a broken occupant and
    /// re-frames. The served kinds are on none of the `:60051-60068`
    /// liquid-refusal lists, so a wet cell places.
    #[test]
    fn w4_d1_the_forced_place_keeps_liquid_and_clears_the_stale_state() {
        let mut w = object_world();
        let i = w.index(10, 19);
        w.tiles[i].liquid = 200;
        w.tiles[i].set_paint(5);
        w.tiles[i].set_slope(2);
        assert!(place_tile_forced(&mut w, 10, 19, 123));
        let t = *w.tile(10, 19).unwrap();
        assert!(t.active() && t.kind == 123);
        assert_eq!(t.liquid, 200, "the liquid survives");
        assert_eq!(t.paint(), 0, "the stale paint wiped");
        assert_eq!(t.slope(), 0, "the stale slope wiped");
        // The bounds + TileID.Count gates (`:59349-59354`).
        assert!(!place_tile_forced(&mut w, 999, 19, 53));
        assert!(!place_tile_forced(&mut w, 10, 19, crate::tiledata::TILE_COUNT as u16));
    }

    /// `WorldGen.cs:60074-60079` — the ACTIVE-cell
    /// `ResetsHalfBrickPlacementAttempt` reset: half brick + frames are
    /// cleared only when the occupant is NOT frame-important; a
    /// frame-important occupant keeps its stale half brick.
    #[test]
    fn w4_d1_the_forced_active_reset_needs_a_non_important_occupant() {
        // A non-frame-important occupant (kind 1): the reset fires.
        let mut w = object_world();
        set_active(&mut w, 10, 19, 1);
        let i = w.index(10, 19);
        w.tiles[i].flags |= crate::tile::FLAG_HALF_BRICK;
        w.tiles[i].frame_x = 36;
        w.tiles[i].frame_y = 18;
        assert!(place_tile_forced(&mut w, 10, 19, 123));
        let t = *w.tile(10, 19).unwrap();
        assert!(t.active() && t.kind == 123);
        assert!(!t.half_brick(), "the reset cleared the stale half brick");
        // The frame-important occupant control: the reset is skipped, so the
        // stale half brick survives the write.
        let mut w = object_world();
        set_active(&mut w, 10, 19, 1);
        w.frame_important[1] = true;
        let i = w.index(10, 19);
        w.tiles[i].flags |= crate::tile::FLAG_HALF_BRICK;
        assert!(place_tile_forced(&mut w, 10, 19, 123));
        let t = *w.tile(10, 19).unwrap();
        assert!(t.active() && t.kind == 123);
        assert!(t.half_brick(), "a frame-important occupant keeps the half brick");
    }

    /// The anniversary paint arm (`:60834-60843`: `color(7)` when
    /// `tenthAnniversaryWorld && !remixWorld && !notTheBeesWorld &&
    /// !dontStarveWorld`) covers **all three** sand kinds `53/396/397`; a
    /// classic world keeps the paint 0, and each exclusion flag folds the arm
    /// off. The three-kind set is exercised on both routes (a18-pt2-6).
    #[test]
    fn w4_d1_the_forced_sand_paint_is_the_anniversary_arm() {
        use crate::seeds::SeedFlags;
        let mut w = object_world();
        assert!(place_tile_forced(&mut w, 10, 19, 53));
        assert_eq!(w.tile(10, 19).unwrap().paint(), 0, "classic world");
        for kind in [53u16, 396, 397] {
            let mut w = object_world();
            w.seeds.insert(SeedFlags::TENTH_ANNIVERSARY);
            assert!(place_tile_forced(&mut w, 10, 19, kind));
            assert_eq!(
                w.tile(10, 19).unwrap().paint(),
                7,
                "kind {kind} takes the anniversary paint"
            );
        }
        for excl in [SeedFlags::REMIX, SeedFlags::NOT_THE_BEES, SeedFlags::DONT_STARVE] {
            let mut w = object_world();
            w.seeds.insert(SeedFlags::TENTH_ANNIVERSARY);
            w.seeds.insert(excl);
            assert!(place_tile_forced(&mut w, 10, 19, 53));
            assert_eq!(w.tile(10, 19).unwrap().paint(), 0, "the exclusion folds off");
        }
        // A non-sand kind never paints (the arm is 53/396/397 only).
        let mut w = object_world();
        w.seeds.insert(SeedFlags::TENTH_ANNIVERSARY);
        assert!(place_tile_forced(&mut w, 10, 19, 59));
        assert_eq!(w.tile(10, 19).unwrap().paint(), 0);
        // The plain route's default arm carries the same three kinds.
        for kind in [53u16, 396, 397] {
            let mut w = object_world();
            w.seeds.insert(SeedFlags::TENTH_ANNIVERSARY);
            assert!(place_tile(&mut w, 10, 19, kind));
            assert_eq!(
                w.tile(10, 19).unwrap().paint(),
                7,
                "plain route kind {kind}"
            );
        }
        // c27839 — `WorldGen.cs:60834-60843`: the rainbow branch
        // (`SpecialSeedFeatures.RainbowSandAndBlackSandWalls` =
        // `Main.onlyShimmerOceanWorlds`, DRUNK + TENTH_ANNIVERSARY without
        // REMIX/ZENITH/NOT_THE_BEES) wins over the anniversary paint on both
        // routes; `GetRainbowPaintIDForPosition(10, 19, wiggly: true)` = 13.
        for kind in [53u16, 396, 397] {
            let mut w = object_world();
            w.seeds.insert(SeedFlags::DRUNK);
            w.seeds.insert(SeedFlags::TENTH_ANNIVERSARY);
            assert!(place_tile_forced(&mut w, 10, 19, kind));
            assert_eq!(
                w.tile(10, 19).unwrap().paint(),
                13,
                "forced rainbow paint kind {kind}"
            );
        }
        let mut w = object_world();
        w.seeds.insert(SeedFlags::DRUNK);
        w.seeds.insert(SeedFlags::TENTH_ANNIVERSARY);
        assert!(place_tile(&mut w, 10, 19, 53));
        assert_eq!(
            w.tile(10, 19).unwrap().paint(),
            13,
            "plain rainbow paint"
        );
        // ZENITH disables `onlyShimmerOceanWorlds`: the anniversary arm wins.
        let mut w = object_world();
        w.seeds.insert(SeedFlags::DRUNK);
        w.seeds.insert(SeedFlags::TENTH_ANNIVERSARY);
        w.seeds.insert(SeedFlags::ZENITH);
        assert!(place_tile_forced(&mut w, 10, 19, 53));
        assert_eq!(
            w.tile(10, 19).unwrap().paint(),
            7,
            "zenith falls back to the anniversary paint"
        );
    }

    /// W4-g78 DOC-SWEEP lane 4 — the Echo Monolith (tile 657, item 5345)
    /// placement route. `Item.cs:42406-42414` `DefaultToPlaceableTile(657, 0)`
    /// + `TileObjectData.addTile(657)` (`TileObjectData.cs:2907-2912`,
    /// Style2xX height 3, origin (1,2), `UsesCustomCanPlace`) routes the
    /// place through `TileObject.CanPlace`/`Place` — NOT the legacy
    /// single-tile write. The 2x3 body lands with frameX 0/18 and frameY
    /// 0/18/36 (the unlit row the `SceneMetrics` 657 scan reads as < 54).
    #[test]
    fn w4_g78_doc_sweep_the_echo_monolith_places_through_the_registry() {
        let mut w = object_world();
        // Click the bottom-right cell (11, 19): origin (1,2) → top-left
        // (10, 17), the 2x3 body rows 17..=19, cols 10..=11.
        assert!(place_item_tile(&mut w, 11, 19, 657, 0, 1));
        for dx in 0..2 {
            for dy in 0..3 {
                let t = w.tile(10 + dx, 17 + dy).unwrap();
                assert!(t.active() && t.kind == 657, "cell ({}, {})", 10 + dx, 17 + dy);
                assert_eq!(t.frame_x, (dx * 18) as i16);
                assert_eq!(t.frame_y, (dy * 18) as i16);
            }
        }
        // The unlit row: the SceneMetrics scan grants no EchoMonolith yet.
        let mut m = crate::scene::SceneMetrics::new();
        m.scan_on_screen_tiles(&w, (0, 0, 40, 40));
        assert!(!m.echo_monolith, "frameY < 54: the placed monolith is unlit");
        // The registry def is the CustomPlace route (not the legacy write).
        assert!(crate::tileobject::routes_through_tile_object(657, 0));
    }

    /// `WorldGen.cs:60028-60046` — the tile-81 (coral) anchor gate: the cell
    /// above must be inactive and the cell below active, solid, flat and not a
    /// half brick.
    #[test]
    fn w5_the_coral_81_placement_gates_on_above_and_below() {
        // Free above, solid stone below → the coral places. The case-81 arm
        // draws `frameX = 26 * Next(6)`, so the frame is one of the six
        // variant columns (a18-pt2-3; `Main.tileFrameImportant[81]` keeps it
        // through the re-frame).
        let mut w = ground_world();
        assert!(place_tile(&mut w, 10, 19, 81));
        let t = *w.tile(10, 19).unwrap();
        assert_eq!(t.kind, 81);
        assert!(
            t.frame_x >= 0 && t.frame_x <= 130 && t.frame_x % 26 == 0,
            "the case-81 frameX must be a 26-multiple in 0..=130, got {}",
            t.frame_x
        );
        assert!(w.frame_important[81], "Main.tileFrameImportant[81]");
        // An active cell above refuses.
        let mut w = ground_world();
        set_active(&mut w, 10, 18, 1);
        assert!(!place_tile(&mut w, 10, 19, 81));
        // A half-brick floor refuses.
        let mut w = ground_world();
        w.tile_mut(10, 20).unwrap().flags |= crate::tile::FLAG_HALF_BRICK;
        assert!(!place_tile(&mut w, 10, 19, 81));
        // A sloped floor refuses.
        let mut w = ground_world();
        w.tile_mut(10, 20).unwrap().set_slope(1);
        assert!(!place_tile(&mut w, 10, 19, 81));
        // An inactive/non-solid floor refuses.
        let mut w = ground_world();
        let idx = w.index(10, 20);
        w.tiles[idx] = Tile::default();
        assert!(!place_tile(&mut w, 10, 19, 81));
    }

    /// `WorldGen.cs:60047-60050` — `TileID.Sets.IsADripTile` refuses when the
    /// cell above is null (read as a fresh inactive cell) or a bottom slope.
    /// The accepted drip still rides the PlaceTile tail `SquareTileFrame`
    /// (`:60858`) → `TileFrameImportant`'s IsADripTile arm (`:86603-86611`),
    /// which `KillTile`s it without an active solid non-solidTop ceiling.
    #[test]
    fn w5_the_drip_placement_gates_on_the_above_bottom_slope() {
        // Inactive above: the gate passes but the tail kills the fresh drip
        // (`KillTile` clears kind 0, frames -1); the call still answers true.
        let mut w = ground_world();
        assert!(place_tile(&mut w, 10, 19, 373), "an empty above passes the gate");
        let dead = *w.tile(10, 19).unwrap();
        assert!(!dead.active() && dead.kind == 0, "the tail killed the drip");
        assert_eq!((dead.frame_x, dead.frame_y), (-1, -1));
        // Active solid non-solidTop flat ceiling above: the drip survives.
        let mut w = ground_world();
        set_active(&mut w, 10, 18, 1);
        assert!(place_tile(&mut w, 10, 19, 373));
        let t = *w.tile(10, 19).unwrap();
        assert!(t.active() && t.kind == 373, "the supported drip stays");
        // A bottom-slope above is refused at the gate (`:60047`).
        let mut w = ground_world();
        set_active(&mut w, 10, 18, 1);
        w.tile_mut(10, 18).unwrap().set_slope(3); // Tile.bottomSlope
        assert!(!place_tile(&mut w, 10, 19, 373), "a bottom-slope above refuses");
    }

    /// `WorldGen.cs:60051-60068` (`:60065`) — a liquid-filled cell refuses
    /// the full 17-kind list (the torch arm routes through `place_torch`).
    /// The dry half observes the flower arm (`IsFitToPlaceFlowerIn`,
    /// `:58820`) instead of the generic write.
    #[test]
    fn w5_the_legacy_place_refuses_the_liquid_kind_list() {
        let mut w = ground_world();
        set_liquid(&mut w, 10, 19, 128, false);
        for kind in [
            3u16, 20, 24, 27, 32, 51, 69, 72, 201, 352, 529, 624, 700, 637, 656, 701, 697,
        ] {
            assert!(!place_tile(&mut w, 10, 19, kind), "liquid refuses {kind}");
        }
        // A kind outside the list still places under liquid (the eq gate).
        let mut w = ground_world();
        set_liquid(&mut w, 10, 19, 128, false);
        assert!(place_tile(&mut w, 10, 19, 0), "dirt is not in the list");
        // The dry flower arm writes its own 18-multiple frame on dirt soil; a
        // stone floor is not flower soil, so the arm refuses and writes
        // nothing (the generic write would have accepted it).
        let mut w = ground_world();
        w.tile_mut(10, 20).unwrap().kind = 2;
        assert!(place_tile(&mut w, 10, 19, 3), "a dry flower cell accepts tile 3");
        let t = *w.tile(10, 19).unwrap();
        assert!(t.active() && t.kind == 3, "the flower arm wrote tile 3");
        assert_eq!(t.frame_x % 18, 0, "the flower frame is an 18-multiple");
        let mut w = ground_world();
        assert!(!place_tile(&mut w, 10, 19, 3), "stone is not flower soil");
        assert!(
            !w.tile(10, 19).unwrap().active(),
            "a refused flower writes nothing"
        );
    }

    /// c3006 — `WorldGen.PlaceTile` case 227 (`WorldGen.cs:60639-60642`) →
    /// `PlaceDye(i, j, style)` + `SquareTileFrame`: the dye plant is written
    /// with `frameX = 34 * style`, `frameY = 0`, active on its style's seat
    /// (`:54530-54606`), and the `:60070-60073` pre-Clear still runs on a
    /// refused empty cell.
    #[test]
    fn place_item_tile_routes_227_through_place_dye() {
        for (style, fx) in [(0i32, 0i16), (3, 102), (4, 136), (8, 272), (11, 374)] {
            let mut w = object_world();
            assert!(
                place_item_tile(&mut w, 10, 19, 227, style, 1),
                "style {style} places on the stone floor"
            );
            let t = *w.tile(10, 19).unwrap();
            assert!(t.active() && t.kind == 227, "style {style}");
            assert_eq!((t.frame_x, t.frame_y), (fx, 0), "style {style}");
            assert!(w.frame_important[227], "Main.tileFrameImportant[227]");
        }
        // Style 6: mushroom grass 80 with both sides free (`:54556`).
        let mut w = object_world();
        set_active(&mut w, 10, 20, 80);
        *w.tile_mut(9, 20).unwrap() = Tile::default();
        *w.tile_mut(11, 20).unwrap() = Tile::default();
        assert!(place_item_tile(&mut w, 10, 19, 227, 6, 1));
        assert_eq!(w.tile(10, 19).unwrap().frame_x, 204);
        // Support refusal on a dirty empty cell: PlaceDye writes nothing, but
        // the `:60070-60073` Clear already ran on the live cell.
        let mut w = object_world();
        let i = w.index(10, 10);
        w.tiles[i].set_paint(5);
        w.tiles[i].set_slope(2);
        w.tiles[i].frame_x = 36;
        w.tiles[i].frame_y = 18;
        w.tiles[i].flags |= crate::tile::FLAG_HALF_BRICK | crate::tile::FLAG_FULLBRIGHT;
        assert!(!place_item_tile(&mut w, 10, 10, 227, 0, 1));
        let t = *w.tile(10, 10).unwrap();
        assert!(!t.active(), "no dye plant on a supportless cell");
        assert_eq!((t.frame_x, t.frame_y), (0, 0));
        assert_eq!((t.paint(), t.slope()), (0, 0));
        assert!(!t.half_brick());
        assert_eq!(t.flags & crate::tile::FLAG_FULLBRIGHT, 0);
    }

    /// c3007 — the legacy dispatcher's missing 137 (`WorldGen.cs:60347-60352`)
    /// and 129 (`:60277-60287`) arms.
    #[test]
    fn place_item_tile_routes_137_and_129_to_their_legacy_arms() {
        // 137 trap: `frameY = 18 * style`, active, `frame_important[137]`
        // (`Main.cs:7717`); the empty-cell Clear wipes stale frames.
        for style in [0i32, 1, 3] {
            let mut w = object_world();
            seed_stale_cell(&mut w);
            assert!(place_item_tile(&mut w, 10, 19, 137, style, 1));
            let t = *w.tile(10, 19).unwrap();
            assert!(t.active() && t.kind == 137, "style {style}");
            assert_eq!((t.frame_x, t.frame_y), (0, (18 * style) as i16));
            assert!(w.frame_important[137]);
            assert_stale_cell_cleared(&t, "trap");
        }
        // Tile 137 is solid (`Main.tileSolid[137]`): an active occupant
        // refuses at the `:59970` occupancy gate before the Clear.
        let mut w = object_world();
        set_active(&mut w, 10, 19, 1);
        assert!(!place_item_tile(&mut w, 10, 19, 137, 0, 1));
        assert!(w.tile(10, 19).is_some_and(|t| t.active() && t.kind == 1));

        // 129 crystal shard: the solid floor below picks direction 0
        // (`frameY` 0), `frameX = 18 * style`.
        for style in [0i32, 5] {
            let mut w = object_world();
            assert!(
                place_item_tile(&mut w, 10, 19, 129, style, 1),
                "style {style}"
            );
            let t = *w.tile(10, 19).unwrap();
            assert!(t.active() && t.kind == 129);
            assert_eq!((t.frame_x, t.frame_y), ((18 * style) as i16, 0));
            assert!(w.frame_important[129], "Main.cs:8003");
        }
        // Left anchor: remove the floor, hold a stone to the left → direction
        // 2 → frameY 54 (`TileFrameImportant` 129 arm, `:86571-86595`).
        let mut w = object_world();
        *w.tile_mut(10, 20).unwrap() = Tile::default();
        set_active(&mut w, 9, 19, 1);
        assert!(place_item_tile(&mut w, 10, 19, 129, 2, 1));
        assert_eq!(
            (
                w.tile(10, 19).unwrap().frame_x,
                w.tile(10, 19).unwrap().frame_y
            ),
            (36, 54),
            "left anchor frame row"
        );
        // Above anchor: direction 1 → frameY 18.
        let mut w = object_world();
        *w.tile_mut(10, 20).unwrap() = Tile::default();
        set_active(&mut w, 10, 18, 1);
        assert!(place_item_tile(&mut w, 10, 19, 129, 0, 1));
        assert_eq!(w.tile(10, 19).unwrap().frame_y, 18, "above anchor row");
        // No anchor: `CheckAndAdjustMultiDirectionalTile` fails → nothing is
        // placed.
        let mut w = object_world();
        assert!(!place_item_tile(&mut w, 10, 10, 129, 0, 1));
        assert!(!w.tile(10, 10).unwrap().active());
    }

    /// c3004 — the four tile-state `Player.PlaceThing_Tiles_BlockPlacement*`
    /// checks (`Player.cs:41761-41824`, `:41779-41808`) that run after
    /// `TileObject.CanPlace`; the fifth (`IfOverPlayers`, `:41826-41886`) is
    /// covered alongside them (a live player box overlapping the per-type
    /// placement rectangle vetoes the placement).
    #[test]
    fn registry_route_post_can_place_block_checks() {
        // Pigronatas (454): any active 454 in x-2..=x+1 at the target row
        // refuses; another kind is ignored.
        let mut w = object_world();
        assert!(place_thing_tiles_block_placement_for_repeated_pigronatas(
            &w, 10, 19, 454, true
        ));
        set_active(&mut w, 8, 19, 454);
        assert!(!place_thing_tiles_block_placement_for_repeated_pigronatas(
            &w, 10, 19, 454, true
        ));
        assert!(place_thing_tiles_block_placement_for_repeated_pigronatas(
            &w, 10, 19, 18, true
        ));

        // Pumpkins (254): `WorldGen.CanCutTile` on the 2x2 footprint (columns
        // x..=x+1, rows y-1..=y): an unripe 254 blocks, a ripe one
        // (`frameX >= 144`) or an empty cell cuts.
        let mut w = object_world();
        assert!(place_thing_tiles_block_placement_for_repeated_pumpkins(
            &w, 10, 19, 254, true
        ));
        let i = w.index(11, 18);
        w.tiles[i] = Tile {
            kind: 254,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        assert!(!place_thing_tiles_block_placement_for_repeated_pumpkins(
            &w, 10, 19, 254, true
        ));
        w.tiles[i].frame_x = 144; // grown frame (`CanCutTile`)
        assert!(place_thing_tiles_block_placement_for_repeated_pumpkins(
            &w, 10, 19, 254, true
        ));

        // Coral 81 / beach pile 324: an active cut/breakable/drip target
        // refuses (`:41800-41807`).
        let mut w = object_world();
        set_active(&mut w, 10, 19, 3); // tileCut grass
        assert!(
            !place_thing_tiles_block_placement_for_repeated_coral_and_beach_piles(
                &w, 10, 19, 81, true
            )
        );
        assert!(
            !place_thing_tiles_block_placement_for_repeated_coral_and_beach_piles(
                &w, 10, 19, 324, true
            )
        );
        assert!(
            place_thing_tiles_block_placement_for_repeated_coral_and_beach_piles(
                &w, 10, 19, 18, true
            )
        );
        let mut w = object_world();
        assert!(
            place_thing_tiles_block_placement_for_repeated_coral_and_beach_piles(
                &w, 10, 19, 81, true
            )
        );

        // Rainbow boulders (711): any active 711 in the 2x2 footprint refuses.
        let mut w = object_world();
        assert!(place_thing_tiles_block_placement_for_repeated_rainbow_boulders(
            &w, 10, 19, 711, true
        ));
        set_active(&mut w, 11, 20, 711);
        assert!(!place_thing_tiles_block_placement_for_repeated_rainbow_boulders(
            &w, 10, 19, 711, true
        ));
        assert!(place_thing_tiles_block_placement_for_repeated_rainbow_boulders(
            &w, 10, 19, 710, true
        ));

        // IfOverPlayers (`Player.cs:41826-41886`): kind 711 at (10, 18) is the
        // 32x32 rect at (160, 288); an overlapping live player hitbox vetoes
        // the placement, a box elsewhere (or another kind) passes through.
        let inst = crate::tileobject::TileObjectInstance {
            x_coord: 10,
            y_coord: 18,
            kind: 711,
            style: 0,
            alternate: 0,
            random: 0,
        };
        assert!(
            !place_thing_tiles_block_placement_if_over_players_with_players(
                true,
                &inst,
                &[(170.0, 290.0, 20.0, 42.0)],
            )
        );
        assert!(
            place_thing_tiles_block_placement_if_over_players_with_players(
                true,
                &inst,
                &[(0.0, 0.0, 20.0, 42.0)],
            )
        );
        let other = crate::tileobject::TileObjectInstance {
            kind: 18,
            ..inst
        };
        assert!(
            place_thing_tiles_block_placement_if_over_players_with_players(
                true,
                &other,
                &[(170.0, 290.0, 20.0, 42.0)],
            )
        );
    }

    /// c3005 — the registry route's `SquareTileFrame` tail is the exact 3×3
    /// (`Player.cs:40518`, `WorldGen.cs:81694-81705`), not the radius-2 5×5
    /// superset: a stale cell at distance 2 keeps its paint/slope, while the
    /// 3×3 ring cell still takes the inactive clear.
    #[test]
    fn registry_place_reframes_the_3x3_not_the_5x5() {
        let mut w = object_world();
        // Distance-2 cell (8, 18): outside the C# 3×3, inside the old 5×5.
        let far = w.index(8, 18);
        w.tiles[far].set_paint(5);
        w.tiles[far].set_slope(2);
        // Ring cell (9, 18): inside the 3×3 — `TileFrame`'s inactive clear.
        let ring = w.index(9, 18);
        w.tiles[ring].set_paint(5);
        w.tiles[ring].set_slope(2);
        assert!(place_item_tile(&mut w, 10, 19, 18, 0, 1));
        let far_t = *w.tile(8, 18).unwrap();
        assert_eq!(
            (far_t.paint(), far_t.slope()),
            (5, 2),
            "the 3×3 SquareTileFrame never visits the distance-2 cell"
        );
        let ring_t = *w.tile(9, 18).unwrap();
        assert_eq!(
            (ring_t.paint(), ring_t.slope()),
            (0, 0),
            "the 3×3 ring cell takes TileFrame's inactive clear"
        );
    }

    /// c3008 — `place_torch`'s `:60070-60079` pre-arm reset/Clear and the
    /// `CheckTorch` `>= 66` frameX offset (`WorldGen.cs:87711-87713`).
    #[test]
    fn place_torch_applies_the_pre_clear_reset_and_keeps_the_check_torch_offset() {
        // Active NON-frame-important occupant: the `:60074-60079` reset fires
        // (`ResetsHalfBrickPlacementAttempt` is default-true, `TileID.cs:181`;
        // it skips frame-important occupants only) — half-brick and stale
        // frames are cleared before the torch write.
        let mut w = object_world();
        set_active(&mut w, 10, 19, 1);
        let i = w.index(10, 19);
        w.tiles[i].flags |= crate::tile::FLAG_HALF_BRICK;
        w.tiles[i].frame_x = 36;
        w.tiles[i].frame_y = 18;
        assert!(place_item_tile(&mut w, 10, 19, 4, 0, 1));
        let t = *w.tile(10, 19).unwrap();
        assert!(t.active() && t.kind == 4);
        assert!(
            !t.half_brick(),
            "the active reset clears the occupant half-brick"
        );
        assert_eq!((t.frame_x, t.frame_y), (0, 0));

        // Frame-important occupant (kind 3, `Main.tileFrameImportant[3]`):
        // the reset is skipped and the torch arm does not write frameX, so
        // CheckTorch keeps the `>= 66` offset (`22 + 66` on the left arm).
        let mut w = object_world();
        w.frame_important[3] = true;
        set_active(&mut w, 10, 10, 3);
        let i = w.index(10, 10);
        w.tiles[i].frame_x = 88;
        w.tiles[i].flags |= crate::tile::FLAG_HALF_BRICK;
        let oi = w.index(9, 10);
        w.tiles[oi] = Tile {
            kind: 1,
            ..Default::default()
        };
        w.tiles[oi].flags |= FLAG_ACTIVE;
        assert!(place_item_tile(&mut w, 10, 10, 4, 0, 1));
        let t = *w.tile(10, 10).unwrap();
        assert!(t.active() && t.kind == 4);
        assert_eq!(t.frame_x, 88, "22 + 66: CheckTorch keeps the offset");
        assert_eq!(t.frame_y, 0);
        assert!(
            t.half_brick(),
            "a frame-important occupant keeps the half-brick"
        );

        // Support refusal on a dirty EMPTY cell still leaves the C# Clear
        // (`:60070-60073`) applied — the mutation happens before the arm.
        let mut w = object_world();
        let i = w.index(10, 10);
        w.tiles[i].set_paint(5);
        w.tiles[i].set_slope(2);
        w.tiles[i].frame_x = 36;
        w.tiles[i].frame_y = 18;
        w.tiles[i].flags |= crate::tile::FLAG_HALF_BRICK | crate::tile::FLAG_FULLBRIGHT;
        assert!(!place_item_tile(&mut w, 10, 10, 4, 0, 1));
        let t = *w.tile(10, 10).unwrap();
        assert!(!t.active(), "no torch landed");
        assert_eq!((t.frame_x, t.frame_y), (0, 0));
        assert_eq!((t.paint(), t.slope()), (0, 0));
        assert!(!t.half_brick());
        assert_eq!(t.flags & crate::tile::FLAG_FULLBRIGHT, 0);

        // Active non-important occupant + support refusal: the reset still
        // applies (half-brick cleared, occupant stays) and the C# common tail
        // (`:60852-60859`) still sees `tile.active()`, runs SquareTileFrame on
        // the surviving occupant and sets `result = true`.
        let mut w = object_world();
        set_active(&mut w, 10, 10, 1);
        let i = w.index(10, 10);
        w.tiles[i].flags |= crate::tile::FLAG_HALF_BRICK;
        w.tiles[i].frame_x = 36;
        w.tiles[i].frame_y = 18;
        assert!(place_item_tile(&mut w, 10, 10, 4, 0, 1));
        let t = *w.tile(10, 10).unwrap();
        assert!(t.active() && t.kind == 1, "occupant stays");
        assert!(!t.half_brick(), "the reset ran before the support refusal");

        // c27816/c27819 — the torch arm's tail is the 3×3 SquareTileFrame
        // (`WorldGen.cs:60437`/`:60858`, `:81694-81705`), not the radius-2
        // after_edit: a distance-2 empty cell keeps its paint/slope while a
        // 3×3 ring cell takes TileFrame's inactive clear.
        let mut w = object_world();
        let far = w.index(8, 19);
        w.tiles[far].set_paint(5);
        w.tiles[far].set_slope(2);
        let ring = w.index(9, 19);
        w.tiles[ring].set_paint(5);
        w.tiles[ring].set_slope(2);
        assert!(place_item_tile(&mut w, 10, 19, 4, 0, 1));
        let far_t = *w.tile(8, 19).unwrap();
        assert_eq!(
            (far_t.paint(), far_t.slope()),
            (5, 2),
            "the 3x3 SquareTileFrame never visits the distance-2 cell"
        );
        let ring_t = *w.tile(9, 19).unwrap();
        assert_eq!(
            (ring_t.paint(), ring_t.slope()),
            (0, 0),
            "the 3x3 ring cell takes TileFrame's inactive clear"
        );
    }

    /// c27814/c27815 — a torch that passes the support gate but is removed by
    /// `CheckTorch` in the tail `SquareTileFrame` (`WorldGen.cs:87772`
    /// `KillTile(x, y)`) returns placement false AND hands its drop record
    /// (`ObjectDrop { tile_kind: 4, style: frame_y / 22 }`) to the kill
    /// collector.
    #[test]
    fn place_torch_removed_by_check_torch_emits_the_drop_record() {
        let mut w = object_world();
        // Right-side tree-trunk triple: the PlaceTile gate reads raw types
        // (`tile8.type`/`tile6.type`), so the active trunk (11,10) with type-5
        // neighbours at (11,9) (INACTIVE) and (11,11) passes `right_ok`. The
        // CheckTorch tree arm (`WorldGen.cs:87746-87758`) only takes ACTIVE
        // neighbours (`tree4=-1` above), so the placed torch is killed; the
        // kill rides the `kills` sink as a type-4/style-5 drop record.
        set_active(&mut w, 11, 10, 5);
        set_active(&mut w, 11, 11, 5);
        let tree_cell = w.index(11, 9);
        w.tiles[tree_cell].kind = 5; // inactive raw tree kind
        let (placed, kills) = place_item_tile_kills_with_rng_players_full(
            &mut w,
            10,
            10,
            4,
            5,
            1,
            &mut UnifiedRandom::new(0),
            &[],
        );
        assert!(!placed, "the torch was removed again");
        assert!(!w.tile(10, 10).unwrap().active(), "cell inactive again");
        let drops: Vec<_> = kills.iter().flat_map(|k| k.object_drops.iter()).collect();
        assert_eq!(drops.len(), 1, "one drop record for the killed torch");
        assert_eq!(
            (drops[0].tile_kind, drops[0].style, drops[0].x, drops[0].y),
            (4, 5, 10, 10)
        );
    }

    /// A06-0081 — the solid legacy early arms 19/380/137 must go through the
    /// `WorldGen.PlaceTile` `:59970` gate BEFORE the arm dispatch:
    /// `forced || Collision.EmptyTile(i, j) || !tileSolid[num] || convert`
    /// (`Collision.EmptyTile` = inactive cell AND no player/NPC hitbox overlap,
    /// `Collision.cs:1361-1383`). A non-forced placement over an entity box is
    /// refused; `forced` or a non-overlapping box keeps the arm's write.
    #[test]
    fn a06_0081_solid_early_arms_respect_empty_tile_entity_veto() {
        // Cell (10, 19) spans pixels (160..176, 304..320); this 20x42
        // player-like box straddles it, the far box does not.
        let overlapping = [(162.0f32, 306.0f32, 20.0f32, 42.0f32)];
        let far = [(0.0f32, 0.0f32, 16.0f32, 16.0f32)];
        for kind in [19u16, 380, 137] {
            assert!(
                crate::tiledata::TILE_SOLID.has(kind),
                "kind {kind} is a solid early arm"
            );
            // Non-forced + entity overlap: refused before the pre-Clear.
            let mut w = object_world();
            let before = w.revision;
            assert!(
                place_item_tile_kills_with_rng_players_forced(
                    &mut w,
                    10,
                    19,
                    kind,
                    0,
                    1,
                    &mut UnifiedRandom::new(0),
                    &overlapping,
                    false,
                )
                .is_none(),
                "kind {kind}: entity overlap vetoes the non-forced placement"
            );
            assert!(
                !w.tile(10, 19).unwrap().active(),
                "kind {kind}: nothing written on refusal"
            );
            assert_eq!(w.revision, before, "kind {kind}: refusal writes nothing");
            // Non-forced, no entity overlap: places.
            let mut w = object_world();
            assert!(
                place_item_tile_kills_with_rng_players_forced(
                    &mut w,
                    10,
                    19,
                    kind,
                    0,
                    1,
                    &mut UnifiedRandom::new(0),
                    &far,
                    false,
                )
                .is_some(),
                "kind {kind}: a non-overlapping box does not veto"
            );
            assert!(w.tile(10, 19).is_some_and(|t| t.active() && t.kind == kind));
            // `forced` bypasses the `Collision.EmptyTile` gate.
            let mut w = object_world();
            assert!(
                place_item_tile_kills_with_rng_players_forced(
                    &mut w,
                    10,
                    19,
                    kind,
                    0,
                    1,
                    &mut UnifiedRandom::new(0),
                    &overlapping,
                    true,
                )
                .is_some(),
                "kind {kind}: forced bypasses the entity half"
            );
            assert!(w.tile(10, 19).is_some_and(|t| t.active() && t.kind == kind));
        }
    }

    /// A06-0082 — `WorldGen.PlaceAlch` (`WorldGen.cs:45818-45917`) never calls
    /// `SquareTileFrame`; the single 3x3 re-frame belongs to the
    /// `WorldGen.PlaceTile` common tail (`:60852-60859`). A direct `place_alch`
    /// call (`PlaceSuitableHerbHere`, `:46393-46423`) leaves the 3x3 ring
    /// untouched, while the `place_item_tile` dispatcher still runs the tail.
    #[test]
    fn a06_0082_place_alch_direct_skips_square_tile_frame() {
        // Direct PlaceAlch (dirt soil, style 2 Blinkroot): the ring cell keeps
        // its stale paint/slope (no 3x3 SquareTileFrame ran).
        let mut w = soil_world(0);
        let ring = w.index(9, 18);
        w.tiles[ring].set_paint(5);
        w.tiles[ring].set_slope(2);
        assert!(place_alch(&mut w, 10, 19, 2));
        let herb = *w.tile(10, 19).unwrap();
        assert!(herb.active() && herb.kind == 82 && herb.frame_x == 36);
        let ring_t = *w.tile(9, 18).unwrap();
        assert_eq!(
            (ring_t.paint(), ring_t.slope()),
            (5, 2),
            "direct PlaceAlch runs no SquareTileFrame (no 3x3 ring clear)"
        );
        // Dispatcher route (PlaceTile common tail) still runs SquareTileFrame
        // once: the identical ring cell is cleared.
        let mut w = soil_world(0);
        let ring = w.index(9, 18);
        w.tiles[ring].set_paint(5);
        w.tiles[ring].set_slope(2);
        assert!(place_item_tile(&mut w, 10, 19, 82, 2, 1));
        let herb = *w.tile(10, 19).unwrap();
        assert!(herb.active() && herb.kind == 82 && herb.frame_x == 36);
        let ring_t = *w.tile(9, 18).unwrap();
        assert_eq!(
            (ring_t.paint(), ring_t.slope()),
            (0, 0),
            "the PlaceTile common tail still runs SquareTileFrame once"
        );
    }

    /// A06-0077 — `WorldGen.PlacePot` (`WorldGen.cs:54610-54613`) refuses the
    /// Remix centre strip `0.48W < x < 0.52W` below `maxTilesY - 220` before
    /// the 2x2/floor scan and the `Next(3)` shape roll.
    #[test]
    fn a06_0077_pot_remix_centre_strip_refused() {
        use crate::seeds::SeedFlags;
        // object_world is 40x40: 0.48*40 = 19.2, 0.52*40 = 20.8 → x = 20 is in
        // the strip; y = 19 > 40 - 220 = -180.
        let mut w = object_world();
        w.seeds.insert(SeedFlags::REMIX);
        assert!(!place_tile(&mut w, 20, 19, 28), "remix strip refuses the pot");
        assert!(!w.tile(20, 19).unwrap().active(), "no pot cell written");
        assert!(!w.tile(21, 19).unwrap().active(), "no second pot column");
        assert_eq!(w.tile(21, 19).unwrap().kind, 0);
        // Outside the strip (x = 10) the Remix world still places the pot.
        let mut w = object_world();
        w.seeds.insert(SeedFlags::REMIX);
        assert!(place_tile(&mut w, 10, 19, 28), "outside the strip places");
        // `PlacePot`: frameX = Next(3)*36 (+18 per column), frameY =
        // (row+1)*18 + style*36 (`WorldGen.cs:54638-54648`).
        let top_left = *w.tile(10, 18).unwrap();
        let top_right = *w.tile(11, 18).unwrap();
        let bottom_left = *w.tile(10, 19).unwrap();
        let bottom_right = *w.tile(11, 19).unwrap();
        for (cx, cy, t) in [
            (10, 18, top_left),
            (11, 18, top_right),
            (10, 19, bottom_left),
            (11, 19, bottom_right),
        ] {
            assert!(t.active() && t.kind == 28, "pot cell ({cx},{cy})");
        }
        assert_eq!(top_left.frame_x % 36, 0, "Next(3)*36 shape row");
        assert_eq!(top_right.frame_x, top_left.frame_x + 18);
        assert_eq!(bottom_right.frame_x, top_right.frame_x);
        assert_eq!(bottom_left.frame_x, top_left.frame_x);
        assert_eq!(top_left.frame_y % 36, 0, "style*36 row");
        assert_eq!(bottom_left.frame_y, top_left.frame_y + 18);
        assert_eq!(bottom_right.frame_y, bottom_left.frame_y);
        assert_eq!(top_right.frame_y, top_left.frame_y);
        // A classic world places the same centre-strip cell.
        let mut w = object_world();
        assert!(place_tile(&mut w, 20, 19, 28), "classic centre places");
        assert!(w.tile(20, 19).is_some_and(|t| t.active() && t.kind == 28));
    }

    /// A06-0078 — the legacy 178 (exposed gems) arm runs its own
    /// `SquareTileFrame` (`WorldGen.cs:60296`) in addition to the common tail
    /// (`:60857`), like C#. Source-scan + a legacy-path placement sanity check.
    #[test]
    fn a06_0078_legacy_178_arm_runs_two_square_tile_frames() {
        let src = include_str!("place.rs").replace("\r\n", "\n");
        let start = src.find("if num == 178 {").expect("178 arm");
        let rel_end = src[start..].find("if num == 184 {").expect("184 arm follows");
        let arm = &src[start..start + rel_end];
        assert_eq!(
            arm.matches("square_tile_frame_into(world, x, y, kills);").count(),
            2,
            "178 arm: arm SquareTileFrame (:60296) + common tail (:60857)"
        );
        // Legacy wrapper path: the gem places on the solid floor anchor.
        let mut w = object_world();
        assert!(place_tile(&mut w, 10, 19, 178), "178 placed on the floor anchor");
        let t = *w.tile(10, 19).unwrap();
        assert!(t.active() && t.kind == 178);
        assert_eq!(t.frame_x, 0);
        assert_eq!(t.frame_y % 18, 0, "frameY is a Next(3)*18 row");
    }

    /// A06-0079 — the `:60051` gate is `tile.liquid > 0 ||
    /// tile.checkingLiquid()`: the 529 sea-oat early branch and the torch arm
    /// (`place_torch_collect`) must refuse a cell only flagged checking-liquids
    /// (before the pre-arm Clear, so the stale cell survives).
    #[test]
    fn a06_0079_checking_liquid_refuses_529_and_torch() {
        let seed_stale = |w: &mut World| {
            let i = w.index(10, 19);
            w.tiles[i].set_paint(5);
            w.tiles[i].set_slope(2);
            w.tiles[i].frame_x = 36;
            w.tiles[i].flags |= crate::tile::FLAG_HALF_BRICK;
        };
        // 529 sea oat: checking_liquid refuses before the pre-Clear.
        let mut w = object_world();
        seed_stale(&mut w);
        w.checking_liquid = vec![w.index(10, 19) as u32];
        assert!(!place_tile(&mut w, 10, 19, 529), "checking liquid refuses 529");
        let t = *w.tile(10, 19).unwrap();
        assert!(!t.active());
        assert_eq!((t.paint(), t.slope(), t.frame_x), (5, 2, 36), "gate before Clear");
        assert!(t.half_brick(), "gate before the half-brick clear");
        // Control: same stale cell without the flag passes the gate (and the
        // arm's pre-Clear wipes the paint before the soil probe refuses).
        let mut w = object_world();
        seed_stale(&mut w);
        assert!(!place_tile(&mut w, 10, 19, 529), "stone is not sea-oat sand");
        let t = *w.tile(10, 19).unwrap();
        assert_eq!((t.paint(), t.slope()), (0, 0), "pre-Clear ran without the flag");

        // Torch (style 0): checking_liquid refuses before its Clear/reset.
        let mut w = object_world();
        seed_stale(&mut w);
        w.checking_liquid = vec![w.index(10, 19) as u32];
        assert!(!place_item_tile(&mut w, 10, 19, 4, 0, 1), "checking liquid refuses the torch");
        let t = *w.tile(10, 19).unwrap();
        assert!(!t.active(), "no torch landed");
        assert_eq!((t.paint(), t.slope(), t.frame_x), (5, 2, 36), "gate before Clear");
        // Control: without the flag the same cell places a torch.
        let mut w = object_world();
        seed_stale(&mut w);
        assert!(place_item_tile(&mut w, 10, 19, 4, 0, 1), "dry torch places");
        assert!(w.tile(10, 19).is_some_and(|t| t.active() && t.kind == 4));
    }

    /// A06-0080 — `WorldGen.Place2x2Horizontal` (`WorldGen.cs:44300-44356`) on
    /// the legacy `PlaceTile` arms 85/376/457: 2x2 empty body over two
    /// `SolidTile2` floor columns, `frameX = 36*style + 18*k`, `frameY = 18*l`.
    #[test]
    fn a06_0080_legacy_2x2_horizontal_arm_places_85_376_457() {
        use crate::worldgen::place_helpers::place_2x2_horizontal;
        for kind in [85u16, 376, 457] {
            let mut w = object_world();
            assert!(place_tile(&mut w, 10, 19, kind), "kind {kind} places");
            for (cx, fx) in [(10i32, 0i16), (11, 18)] {
                for (cy, fy) in [(18i32, 0i16), (19, 18)] {
                    let t = *w.tile(cx, cy).unwrap();
                    assert!(t.active() && t.kind == kind, "kind {kind} cell ({cx},{cy})");
                    assert_eq!(
                        (t.frame_x, t.frame_y),
                        (fx, fy),
                        "kind {kind} frame ({cx},{cy})"
                    );
                }
            }
        }
        // Style 3 on the helper: frameX = 36*3 + 18*k.
        let mut w = object_world();
        assert!(place_2x2_horizontal(&mut w, 10, 19, 85, 3));
        assert_eq!(w.tile(10, 18).unwrap().frame_x, 108);
        assert_eq!(w.tile(11, 18).unwrap().frame_x, 126);
        assert_eq!(w.tile(10, 19).unwrap().frame_y, 18);
        // A gap under the second floor column refuses; the pre-Cleared cell
        // stays inactive and the common tail answers false.
        let mut w = object_world();
        let k1120 = w.index(11, 20);
        w.tiles[k1120] = Tile::default();
        assert!(!place_tile(&mut w, 10, 19, 85), "missing x+1 floor refuses");
        assert!(!w.tile(10, 19).unwrap().active());
        assert!(!w.tile(11, 19).unwrap().active());
        // An occupied 2x2 body cell refuses and keeps the occupant.
        let mut w = object_world();
        set_active(&mut w, 11, 18, 1);
        assert!(!place_tile(&mut w, 10, 19, 85), "occupied body refuses");
        assert!(!w.tile(10, 19).unwrap().active());
        assert!(w.tile(11, 18).is_some_and(|t| t.active() && t.kind == 1));
        // Border guard (`x - 2 < 0`, `x + 3 > maxTilesX`).
        let mut w = object_world();
        assert!(!place_2x2_horizontal(&mut w, 1, 19, 85, 0), "x < 2 border guard");
        assert!(!place_2x2_horizontal(&mut w, 38, 19, 85, 0), "x + 3 > width guard");
    }

    /// A06-0031 — the direct `WorldGen.PlaceTile` entry (`MessageBuffer.cs:1225`,
    /// net-17 action 1) bypasses the `TileObjectData.CustomPlace` registry route
    /// (`Player.cs:40164`): kind 79 (bed, `uses_custom_can_place = true`) takes
    /// `Place4x2(direction: 1)` (`WorldGen.cs:60799-60809`, `plr = -1`) instead
    /// of the registry `Place` frames (frameX 0..54).
    #[test]
    fn a06_0031_net17_place_tile_bypasses_the_tile_object_route() {
        assert!(crate::tileobject::routes_through_tile_object(79, 0));
        let mut w = object_world();
        let mut rng = super::super::tests::rng();
        let kills = place_legacy_tile_kills_with_rng_players_forced(
            &mut w,
            10,
            19,
            79,
            0,
            &mut rng,
            &[],
            false,
        );
        assert!(kills.is_some(), "the legacy Place4x2 arm placed the bed");
        for col in 9..=12 {
            for row in 18..=19 {
                let t = *w.tile(col, row).unwrap();
                assert!(t.active() && t.kind == 79, "bed cell ({col},{row})");
            }
            assert_eq!(
                w.tile(col, 18).unwrap().frame_x,
                72 + 18 * (col - 9) as i16,
                "Place4x2 direction 1 sheet half (col {col})"
            );
            assert_eq!(w.tile(col, 19).unwrap().frame_y, 18);
        }
        // The Player item route still rides the registry for the same kind.
        let mut w = object_world();
        assert!(place_item_tile(&mut w, 10, 19, 79, 0, -1));
        assert_eq!(
            w.tile(9, 18).unwrap().frame_x,
            0,
            "TileObject.Place route keeps frameX 0"
        );
    }

    /// A5-C0630 — `place_legacy_tile` threads the packet/item `style` into the
    /// 149 multi-directional arm and the `legacy_furniture_arm` helpers
    /// (`WorldGen.cs:60514` `frameX = 18 * style`; `:60329`/`:60797`
    /// `Place2x2Style(..., style)`).
    #[test]
    fn a5_c0630_legacy_style_reaches_149_and_furniture_arms() {
        // 149: frameX = 18 * style.
        let mut w = object_world();
        let mut rng = super::super::tests::rng();
        assert!(
            place_legacy_tile_kills_with_rng_players_forced(
                &mut w, 10, 19, 149, 3, &mut rng, &[], false
            )
            .is_some(),
            "149 placed on the floor anchor"
        );
        let t = *w.tile(10, 19).unwrap();
        assert!(t.active() && t.kind == 149);
        assert_eq!(t.frame_x, 54, "frameX = 18 * style (style 3)");

        // 96: Place2x2Style(..., style) -> frameX = 36 * style + col * 18.
        let mut w = object_world();
        let mut rng = super::super::tests::rng();
        assert!(
            place_legacy_tile_kills_with_rng_players_forced(
                &mut w, 10, 19, 96, 2, &mut rng, &[], false
            )
            .is_some(),
            "96 placed on the floor anchor"
        );
        for (col, row, fx, fy) in [
            (9i32, 18i32, 72i16, 0i16),
            (10, 18, 90, 0),
            (9, 19, 72, 18),
            (10, 19, 90, 18),
        ] {
            let t = *w.tile(col, row).unwrap();
            assert!(t.active() && t.kind == 96, "96 cell ({col},{row})");
            assert_eq!((t.frame_x, t.frame_y), (fx, fy), "96 frame ({col},{row})");
        }
    }

    /// A5-C0631 — the legacy furniture dispatch forwards `style` to
    /// `PlaceOnTable1x1` (`WorldGen.cs:60581`): the candle (33) writes
    /// `frameY = style * 22`, not style 0.
    #[test]
    fn a5_c0631_legacy_candle_keeps_its_style() {
        let mut w = object_world();
        set_active(&mut w, 10, 20, 14); // wooden table top (`Main.tileTable[14]`)
        let mut rng = super::super::tests::rng();
        assert!(
            place_legacy_tile_kills_with_rng_players_forced(
                &mut w, 10, 19, 33, 5, &mut rng, &[], false
            )
            .is_some(),
            "candle placed on the table"
        );
        let t = *w.tile(10, 19).unwrap();
        assert!(t.active() && t.kind == 33);
        assert_eq!(t.frame_x, 0);
        assert_eq!(t.frame_y, 5 * 22, "frameY = style * 22 (style 5)");
    }

    /// A5-C0632 — the exposed-gem (178) arm keeps `Item.placeStyle`:
    /// `frameX = style * 18` (`WorldGen.cs:60295`), `frameY = Next(3) * 18`.
    #[test]
    fn a5_c0632_legacy_gem_178_keeps_its_style() {
        let mut w = object_world();
        let mut rng = super::super::tests::rng();
        assert!(
            place_legacy_tile_kills_with_rng_players_forced(
                &mut w, 10, 19, 178, 4, &mut rng, &[], false
            )
            .is_some(),
            "exposed gem placed on the floor anchor"
        );
        let t = *w.tile(10, 19).unwrap();
        assert!(t.active() && t.kind == 178);
        assert_eq!(t.frame_x, 4 * 18, "frameX = style * 18 (style 4)");
        assert!(
            matches!(t.frame_y, 0 | 18 | 36),
            "frameY is a Next(3) * 18 row (got {})",
            t.frame_y
        );
    }
}
