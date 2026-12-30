//! M5-SEED-2: the `SecretSeed.FinalizeSecretSeeds` paint/coat/trap arms —
//! the `Do*` sweeps the micro seeds run after the whole chain
//! (`WorldGen.cs:576-680`): the `actuallyNoTraps` spike sweeps, the
//! `noSpiderCaves` wall sweep and the `paintEverything*` /
//! `coatEverything*` families with their `Variations` gates.
//!
//! Seam: `pipeline.rs`'s `step_seed_finish` dispatches [`run`] after the
//! classic Finish tails, matching the C# call order (`FinalizeSecretSeeds`
//! `:576-680`, dispatched at `:22665`).
//! Every body is flag-gated and draws from its own `pass_rng` stream, so a
//! classic world's pipeline is untouched.
//!
//! The `Variations` gates (`WorldGen.cs:43-325`) are the derived
//! predicates below — none of them is a stored flag, they read the seed
//! flags plus `activeSecretSeedCount`, which the port computes with
//! [`active_secret_seed_count`] (micro objects only; the classic
//! `WorldSeedOption_*` registry never touches the C# counter — A5-1/A10-4).
//!
//! Deviations: of the chest rows the C# adds inside these passes, the echo
//! 1-in-25 item 4409 row and the rainbow 1-in-3 dye row ARE replayed
//! against `World.chests` (the record list carries the inventory when the
//! stocking hook is installed); the frozen finish's Present 1869 and the
//! portal-gun 3384 stay draw-only arms in their own modules.

use std::collections::HashSet;

use crate::edit::kill_tile;
use crate::world::World;
use super::micro_surface::{TILE_DUNGEON, solid_tile3};
use super::noise::Rng;
use super::place_helpers::place_2x2;
use super::pipeline::Streams;
use super::GenOptions;
use crate::seeds::{MicroSeedFlags, SeedFlags, active_secret_seed_count};

/// `DoActuallyNoTraps` (`WorldGen.cs:590-593`), the one secret-seed arm that
/// runs between the surface head (desert/in-space) and the mushrooms/frozen
/// block. The spider-cave wall sweep (`:17536-17538`) runs inside the spider pass.
pub(crate) fn run_no_traps(world: &mut World, rng: &mut Rng, opts: &GenOptions) {
    let micro = opts.micro_flags;
    if micro.contains(MicroSeedFlags::ACTUALLY_NO_TRAPS) {
        actually_no_traps(world, rng, micro, active_secret_seed_count(micro));
    }
}

/// The `FinalizeSecretSeeds` paint/coat arms, in the C#'s dispatch order
/// (`WorldGen.cs:626-649`: echo and illuminant first, then gray, negative,
/// `DoRandomSpawn` (`:642-645`, between negative `:638-641` and rainbow
/// `:646-649`), rainbow).
pub(crate) fn run(
    world: &mut World,
    gv: &mut super::pipeline::GenVars,
    rng: &mut Rng,
    opts: &GenOptions,
) {
    let micro = opts.micro_flags;
    let count = active_secret_seed_count(micro);
    if micro.contains(MicroSeedFlags::COAT_EVERYTHING_ECHO) {
        coat_everything_echo(world, rng, micro, count);
    }
    if micro.contains(MicroSeedFlags::COAT_EVERYTHING_ILLUMINANT) {
        coat_everything_illuminant(world, rng, micro, count);
    }
    if micro.contains(MicroSeedFlags::PAINT_EVERYTHING_GRAY) {
        paint_everything_gray(world, rng, micro, count);
    }
    if micro.contains(MicroSeedFlags::PAINT_EVERYTHING_NEGATIVE) {
        paint_everything_negative(world, rng, micro, count);
    }
    // `WorldGen.cs:642-645`: `if (randomSpawn.Enabled) DoRandomSpawn();` →
    // `DoRandomSpawn` (`:1883-1890`): `if (!GenVars.worldSpawnHasBeenRandomized)
    // { RandomizeWorldSpawn(); DoAdditionalChangesAroundSpawnIfNeeded(); }`.
    if micro.contains(MicroSeedFlags::RANDOM_SPAWN) && !gv.world_spawn_has_been_randomized {
        super::seed_tails::randomize_world_spawn(world, gv, rng, opts.flags, micro);
        super::seed_tails::do_additional_changes_around_spawn_if_needed(world, rng, opts.flags);
    }
    if micro.contains(MicroSeedFlags::RAINBOW_STUFF) {
        rainbow_stuff(world, rng, micro);
    }
}

// --- the Variations ---------------------------------------------------------

/// `Variations.paintEverythingGrayJustTheSurface` (`WorldGen.cs:45-58`).
fn gray_just_the_surface(micro: MicroSeedFlags) -> bool {
    micro.contains(MicroSeedFlags::PAINT_EVERYTHING_GRAY)
        && !gray_just_treasure(micro)
        && (micro.contains(MicroSeedFlags::PAINT_EVERYTHING_NEGATIVE)
            || micro.contains(MicroSeedFlags::COAT_EVERYTHING_ECHO)
            || micro.contains(MicroSeedFlags::COAT_EVERYTHING_ILLUMINANT))
}

/// `Variations.paintEverythingGrayJustTreasure` (`:61-71`) — the ore/gem/178
/// subset when ≥ 4 secrets are active.
fn gray_just_treasure(micro: MicroSeedFlags) -> bool {
    gray_just_treasure_count(micro, active_secret_seed_count(micro))
}

/// The same member with the caller's count (the dispatch computes it once).
fn gray_just_treasure_count(micro: MicroSeedFlags, count: u32) -> bool {
    micro.contains(MicroSeedFlags::PAINT_EVERYTHING_GRAY) && count >= 4
}

/// `Variations.paintEverythingGrayUseWhite` (`:73-83`).
fn gray_use_white(micro: MicroSeedFlags) -> bool {
    micro.contains(MicroSeedFlags::PAINT_EVERYTHING_GRAY)
        && micro.contains(MicroSeedFlags::WORLD_IS_FROZEN)
}

/// `Variations.paintEverythingNegativeJustUnderground` (`:85-98`).
fn negative_just_underground(micro: MicroSeedFlags, count: u32) -> bool {
    micro.contains(MicroSeedFlags::PAINT_EVERYTHING_NEGATIVE)
        && !(micro.contains(MicroSeedFlags::PAINT_EVERYTHING_NEGATIVE) && count >= 4)
        && (micro.contains(MicroSeedFlags::PAINT_EVERYTHING_GRAY)
            || micro.contains(MicroSeedFlags::COAT_EVERYTHING_ECHO)
            || micro.contains(MicroSeedFlags::COAT_EVERYTHING_ILLUMINANT))
}

/// `Variations.paintEverythingNegativeJustSomeThings` (`:101-111`).
fn negative_just_some_things(micro: MicroSeedFlags, count: u32) -> bool {
    micro.contains(MicroSeedFlags::PAINT_EVERYTHING_NEGATIVE) && count >= 4
}

/// `Variations.coatEverythingEchoJustSomeThings` (`:129-139`).
fn echo_just_some_things(count: u32) -> bool {
    count >= 4
}

/// `Variations.coatEverythingJustInnerBlocks` (`:113-127`).
fn coat_just_inner_blocks(micro: MicroSeedFlags, count: u32) -> bool {
    micro.contains(MicroSeedFlags::COAT_EVERYTHING_ECHO)
        && !echo_just_some_things(count)
        && (micro.contains(MicroSeedFlags::PAINT_EVERYTHING_GRAY)
            || micro.contains(MicroSeedFlags::PAINT_EVERYTHING_NEGATIVE)
            || count >= 3)
}

/// `Variations.coatEverythingIlluminantJustSomeThings` (`:153-167`).
fn illuminant_just_some_things(micro: MicroSeedFlags, count: u32) -> bool {
    micro.contains(MicroSeedFlags::COAT_EVERYTHING_ECHO)
        && if count < 3 && !micro.contains(MicroSeedFlags::PAINT_EVERYTHING_GRAY) {
            micro.contains(MicroSeedFlags::PAINT_EVERYTHING_NEGATIVE)
        } else {
            true
        }
}

/// `Variations.coatEverythingIlluminantJustRandomSpots` (`:141-151`).
fn illuminant_just_random_spots(micro: MicroSeedFlags, count: u32) -> bool {
    !illuminant_just_some_things(micro, count) && micro.contains(MicroSeedFlags::COAT_EVERYTHING_ECHO)
}

// --- small helpers ---------------------------------------------------------

fn kind_at(world: &World, x: i32, y: i32) -> u16 {
    world.tile(x, y).map_or(0, |t| t.kind)
}

fn wall_at(world: &World, x: i32, y: i32) -> u16 {
    world.tile(x, y).map_or(0, |t| t.wall)
}

fn active_at(world: &World, x: i32, y: i32) -> bool {
    world.tile(x, y).is_some_and(|t| t.active())
}

/// `WorldGen.InWorld(x, y, fluff)` (`WorldGen.cs:9640-9647`).
fn in_world(world: &World, x: i32, y: i32, pad: i32) -> bool {
    x >= pad && x < world.width - pad && y >= pad && y < world.height - pad
}

/// `WorldGen.SolidTile3(int i, int j)` (`WorldGen.cs:71226-71246`): the
/// `(i, j)` overload's `InWorld(i, j, 1)` gate plus `SolidTile3(Tile)`'s
/// `nactive()` — active AND not actuated-off (`Tile.cs:240-246`). The shared
/// `micro_surface::solid_tile3` carries both conjuncts since c30828/c30829;
/// this wrapper stays as the file-local alias (c3286).
fn solid_tile3_world(world: &World, x: i32, y: i32) -> bool {
    in_world(world, x, y, 1)
        && world.tile(x, y).is_some_and(|t| !t.inactive())
        && solid_tile3(world, x, y)
}

fn set_kind(world: &mut World, x: i32, y: i32, kind: u16) {
    if let Some(t) = world.tile_mut(x, y) {
        t.kind = kind;
    }
}

fn set_paint(world: &mut World, x: i32, y: i32, paint: u8) {
    if let Some(t) = world.tile_mut(x, y) {
        t.set_paint(paint);
    }
}

/// `Tile.ClearBlockPaintAndCoating` (`Tile.cs:904-909`): the tile paint, the
/// Glow coating bit and the Echo (`invisibleBlock`) coating bit.
fn clear_block_paint_and_coating(world: &mut World, x: i32, y: i32) {
    if let Some(t) = world.tile_mut(x, y) {
        t.set_paint(0);
        t.flags &= !crate::tile::FLAG_FULLBRIGHT;
    }
    world.set_invisible_block(x, y, false);
}

fn is_dungeon_brick(kind: u16) -> bool {
    TILE_DUNGEON.contains(&kind)
}

fn is_cracked_brick(kind: u16) -> bool {
    crate::tiledata::SET_CRACKED_BRICKS.has(kind)
}

fn is_dungeon_wall(wall: u16) -> bool {
    matches!(wall, 7 | 8 | 9 | 94..=99)
}

// --- arms ------------------------------------------------------------------

/// `DoActuallyNoTraps` (`WorldGen.cs:2636-2700`).
fn actually_no_traps(world: &mut World, rng: &mut super::Rng, micro: MicroSeedFlags, count: u32) {
    // The pass stream (`rng`, the C# per-pass `Main.rand`) is the single
    // `genRand` stream: C# `DoActuallyNoTraps` draws `Next(1, 10)` and every
    // `KillTile`/`PlaceTile` framing draw from the same `genRand`
    // (`WorldGen.cs:2670`, `:2688-2689`), so the kills advance `rng` in
    // source order.
    let border = 20;
    if count < 4 {
        // `Variations.actuallyNoTrapsForRealIMeanIt` (`:269-279`): every
        // Spikes (48) and WoodenSpikes (232) is killed outright.
        for x in 0..world.width {
            for y in 0..world.height {
                if matches!(kind_at(world, x, y), 48 | 232) {
                    kill_tile(world, x, y, true, &mut rng.0);
                }
            }
        }
        return;
    }
    // The count ≥ 4 arm: the treasure-tile spike rings.
    let (spawn_x, spawn_y) = (world.spawn_x, world.spawn_y);
    for k in border..(world.width - border).max(border + 1) {
        for l in border..(world.height - border).max(border + 1) {
            if (k - spawn_x).abs() + (l - spawn_y).abs() <= 100 {
                continue;
            }
            let kind = kind_at(world, k, l);
            if !active_at(world, k, l) || !is_treasure(kind) {
                continue;
            }
            let num2 = rng.range(1, 10);
            let num3 = if micro.contains(MicroSeedFlags::COAT_EVERYTHING_ECHO) {
                num2
            } else {
                1
            };
            for m in k - num2..=k + num2 {
                for n in l - num2..=l + num3 {
                    let inner = kind_at(world, m, n);
                    let can_kill = !is_treasure(inner)
                        && (!active_at(world, m, n)
                            || (!world.tile(m, n).is_some_and(|t| t.flags & crate::tile::FLAG_ACTUATOR != 0)
                                && crate::edit::can_kill_tile(world, m, n, |_, _| false)
                                && (!world.frame_important[inner as usize]
                                    || crate::tiledata::SET_BREAKABLE_WHEN_PLACING.has(inner)
                                    || crate::tileobject::tile_cut(inner))
                                && !world.tile_solid_live(inner)));
                    if !can_kill {
                        continue;
                    }
                    let spikes = if wall_at(world, m, n) == 87 { 232u16 } else { 48 };
                    kill_tile(world, m, n, true, &mut rng.0);
                    // `:2689` `PlaceTile(m, n, spikes, mute: true, forced:
                    // true)`: `PlaceTile`'s head Clear(Tile | TilePaint |
                    // Slope) on the now-inactive cell (`:60070-60073`), the
                    // default arm write (`:60832-60833`) and the active tail
                    // `SquareTileFrame(m, n)` (`:60852-60858`).
                    if !active_at(world, m, n) {
                        if let Some(t) = world.tile_mut(m, n) {
                            t.kind = 0;
                            t.frame_x = 0;
                            t.frame_y = 0;
                            t.flags &= !(crate::tile::FLAG_FULLBRIGHT
                                | crate::tile::FLAG_HALF_BRICK);
                            t.set_slope(0);
                        }
                        world.set_invisible_block(m, n, false);
                    } else if crate::tiledata::SET_RESETS_HALF_BRICK_PLACEMENT_ATTEMPT
                        .has(spikes)
                        && !world
                            .frame_important
                            .get(kind_at(world, m, n) as usize)
                            .copied()
                            .unwrap_or(false)
                    {
                        if let Some(t) = world.tile_mut(m, n) {
                            t.flags &= !crate::tile::FLAG_HALF_BRICK;
                            t.frame_x = 0;
                            t.frame_y = 0;
                        }
                    }
                    if let Some(t) = world.tile_mut(m, n) {
                        t.kind = spikes;
                        t.flags |= crate::tile::FLAG_ACTIVE;
                    }
                    crate::edit::square_tile_frame_gen_worldgen(world, m, n, &mut rng.0);
                    if micro.contains(MicroSeedFlags::COAT_EVERYTHING_ECHO) {
                        world.set_invisible_block(m, n, true);
                    }
                }
            }
        }
    }
}

/// `DoActuallyNoTraps_IsConsideredTreasure` (`WorldGen.cs:2627-2634`).
fn is_treasure(kind: u16) -> bool {
    matches!(kind, 21 | 467 | 12 | 639 | 665)
}

/// `DoPaintEverythingGray` (`WorldGen.cs:760-799`).
fn paint_everything_gray(world: &mut World, rng: &mut super::Rng, micro: MicroSeedFlags, count: u32) {
    let surface = gray_just_the_surface(micro);
    let treasure = gray_just_treasure_count(micro, count);
    let paint = if gray_use_white(micro) { 26u8 } else { 27 };
    let border = 5;
    for x in border..(world.width - border).max(border + 1) {
        // `WorldGen.cs:762-771`: the default row bound is `maxTilesY` (not
        // `maxTilesY - 5`); the surface-only arm re-bounds it per column.
        let mut rows = world.height;
        if surface {
            rows = (world.width - border).min(world.world_surface as i32 + rng.range(0, 3));
        }
        for y in border..rows {
            let kind = kind_at(world, x, y);
            if treasure {
                // `WorldGen.cs:787-793`: the ore/gem/178 subset paints only
                // the tile; the full arm (`:794-798`) also paints the wall.
                if !(crate::tiledata::SET_ORE.has(kind)
                    || crate::tiledata::SET_GEMS.has(kind)
                    || kind == 178)
                {
                    continue;
                }
                set_paint(world, x, y, paint);
            } else {
                set_paint(world, x, y, paint);
                world.set_wall_paint(x, y, paint);
            }
        }
    }
}

/// `DoPaintEverythingNegative` (`WorldGen.cs:801-880`).
fn paint_everything_negative(world: &mut World, rng: &mut super::Rng, micro: MicroSeedFlags, count: u32) {
    let underground = negative_just_underground(micro, count);
    let some = negative_just_some_things(micro, count);
    let border = 5;
    for x in border..(world.width - border).max(border + 1) {
        let mut start = border;
        let mut rows = (world.height - border - 20).max(border);
        if underground {
            start = start.max(world.world_surface as i32 - rng.range(0, 3));
            rows = rows.max(start);
        }
        for y in start..rows {
            let kind = kind_at(world, x, y);
            let wall = wall_at(world, x, y);
            if some {
                // `WorldGen.cs:825-874`: the six independent arms, in source
                // order. `Main.tileDungeon` (41/43/44/677/678/679) and
                // `TileID.Sets.CrackedBricks` (481-483) are separate sets.
                if is_dungeon_brick(kind) {
                    set_paint(world, x, y, 30);
                }
                if is_cracked_brick(kind) {
                    set_paint(world, x, y, 30);
                }
                if is_dungeon_wall(wall) {
                    world.set_wall_paint(x, y, 30);
                    if kind == 19 {
                        set_paint(world, x, y, 30);
                    }
                }
                if crate::tiledata::SET_CLOUDS.has(kind) {
                    set_paint(world, x, y, 30);
                }
                if wall == 73 {
                    world.set_wall_paint(x, y, 30);
                }
                if matches!(kind, 192 | 384) {
                    set_paint(world, x, y, 30);
                    if matches!(kind_at(world, x, y + 1), 52 | 382 | 62) {
                        let mut i = y + 1;
                        while i < world.height
                            && active_at(world, x, i)
                            && matches!(kind_at(world, x, i), 52 | 382 | 62)
                        {
                            set_paint(world, x, i, 30);
                            i += 1;
                        }
                    }
                    if matches!(kind_at(world, x, y - 1), 186 | 187) {
                        set_paint(world, x, y - 1, 30);
                        if matches!(kind_at(world, x, y - 2), 186 | 187) {
                            set_paint(world, x, y - 2, 30);
                        }
                    }
                }
                if wall == 60 {
                    world.set_wall_paint(x, y, 30);
                }
            } else {
                set_paint(world, x, y, 30);
                world.set_wall_paint(x, y, 30);
            }
        }
    }
}

/// `DoCoatEverythingEcho` (`WorldGen.cs:882-922`).
fn coat_everything_echo(
    world: &mut World,
    rng: &mut super::Rng,
    micro: MicroSeedFlags,
    count: u32,
) {
    let some = echo_just_some_things(count);
    let inner = coat_just_inner_blocks(micro, count);
    let error = micro.contains(MicroSeedFlags::ERROR_WORLD);
    let border = 5;
    for x in border..(world.width - border).max(border + 1) {
        for y in border..(world.height - border).max(border + 1) {
            if some {
                // The C#'s list: spikes 48/232, the dart trap 137, the
                // boulder family (`TileID.Sets.Boulders` minus 665/711), 141/135/443.
                // `TileID.cs:195`: Boulders = 138, 484, 664, 665, 711,
                // 712, 713, 714, 715, 716.
                let kind = kind_at(world, x, y);
                let boulder = matches!(kind, 138 | 484 | 664 | 712 | 713 | 714 | 715 | 716);
                if matches!(kind, 48 | 232 | 137 | 141 | 135 | 443) || boulder {
                    world.set_invisible_block(x, y, true);
                }
            } else if inner {
                let mut enclosed = true;
                for i in x - 1..=x + 1 {
                    for j in y - 1..=y + 1 {
                        // `WorldGen.cs:944` — `SolidTile3(i, j)` (`nactive`
                        // and `solid && !solidTop`), not the solid-top table.
                        if !solid_tile3_world(world, i, j) {
                            enclosed = false;
                        }
                    }
                }
                if enclosed {
                    world.set_invisible_block(x, y, true);
                    world.set_invisible_wall(x, y, true);
                }
                if !error {
                    world.set_invisible_wall(x, y, true);
                }
            } else {
                world.set_invisible_block(x, y, true);
                world.set_invisible_wall(x, y, true);
            }
        }
    }
    if error {
        for x in border..(world.width - border).max(border + 1) {
            for y in border..(world.height - border).max(border + 1) {
                if world.invisible_block(x, y) {
                    if let Some(t) = world.tile_mut(x, y) {
                        t.flags &= !crate::tile::FLAG_ACTIVE;
                    }
                }
                // `WorldGen.cs:978` — the error-world wall clear also tests
                // `SolidTile3(i, j)`, not the solid-top table.
                if world.invisible_wall(x, y) || solid_tile3_world(world, x, y) {
                    if let Some(t) = world.tile_mut(x, y) {
                        t.wall = 0;
                    }
                }
            }
        }
    }
    // `:902-921` — the 8000-chest 1-in-25 SpectreGoggles row. The `Next(25)`
    // is the left operand of `||`, so it runs for EVERY chest record (before
    // the slot-1 gate); a hit with slot 1 non-empty fills the first empty
    // slot from index 1 with item 4409 (`Item.SetDefaults`, stack 1).
    let max_items = crate::wld::sections::chests::DEFAULT_MAX_ITEMS as usize;
    for chest in world.chests.iter_mut().take(8000) {
        if rng.range(0, 25) != 0 {
            continue;
        }
        if chest.slots.get(1).is_none_or(|s| s.stack == 0) {
            continue;
        }
        let empty = (1..max_items).find(|&k| chest.slots.get(k).is_none_or(|s| s.stack == 0));
        if let Some(k) = empty {
            if k >= chest.slots.len() {
                chest.slots.resize(
                    k + 1,
                    crate::save::ChestItem {
                        stack: 0,
                        kind: 0,
                        prefix: 0,
                    },
                );
            }
            chest.slots[k] = crate::save::ChestItem {
                stack: 1,
                kind: 4409,
                prefix: 0,
            };
        }
    }
}

/// `DoCoatEverythingIlluminant` (`WorldGen.cs:984-1023`).
fn coat_everything_illuminant(world: &mut World, rng: &mut super::Rng, micro: MicroSeedFlags, count: u32) {
    let some = illuminant_just_some_things(micro, count);
    let spots = illuminant_just_random_spots(micro, count);
    let border = 5;
    for x in border..(world.width - border).max(border + 1) {
        for y in border..(world.height - border).max(border + 1) {
            if some {
                let kind = kind_at(world, x, y);
                if matches!(kind, 12 | 665 | 639) {
                    if let Some(t) = world.tile_mut(x, y) {
                        t.flags |= crate::tile::FLAG_FULLBRIGHT;
                    }
                }
            } else if spots && rng.range(0, 2) == 0 {
                if let Some(t) = world.tile_mut(x, y) {
                    t.flags |= crate::tile::FLAG_FULLBRIGHT;
                }
                world.set_fullbright_wall(x, y, true);
                world.set_invisible_block(x, y, false);
                world.set_invisible_wall(x, y, false);
            } else if !spots {
                if let Some(t) = world.tile_mut(x, y) {
                    t.flags |= crate::tile::FLAG_FULLBRIGHT;
                }
                world.set_fullbright_wall(x, y, true);
            }
        }
    }
}

/// `WorldGen.SolidTile(i, j)` (`WorldGen.cs:70872-70893`) under
/// `DoRainbowStuff`'s `Main.tileSolid[379] = false` window
/// (`WorldGen.cs:2704-2837`): the port's static `TILE_SOLID` table keeps
/// Bubble 379 solid, so the pass-local predicate forces 379 non-solid. The
/// DiscoBall guard's two probes test the same cells as `Place2x2(126)`'s
/// ceiling arm (after its `y += 1`), so a 379 ceiling already fails
/// `can_place` here before the shared `place_2x2` is reached.
fn rainbow_solid_tile(world: &World, x: i32, y: i32) -> bool {
    kind_at(world, x, y) != 379 && crate::edit::solid_tile(world, x, y)
}

/// `DoRainbowStuff` (`WorldGen.cs:2702-2838`): the whole-map re-type sweep,
/// arms in source order, then the decorative DiscoBall scatter, the chest
/// dye row and `OverGrownDungeonWithRainbowMoss`. The
/// `Main.tileSolid[379] = false` prologue (`:2704`) / restore (`:2837`) is a
/// global table mutation the generated `TILE_SOLID` cannot express: 379
/// (Bubble, `TileID.cs:1195`) is solid there (`Main.cs:9754`), so the C#
/// reads it non-solid for the whole pass — the DiscoBall guard's `SolidTile`
/// probes go through [`rainbow_solid_tile`] (c3287), and the `Place2x2(126)`
/// ceiling reads the same two cells, so a 379 ceiling is refused before the
/// placement call.
fn rainbow_stuff(world: &mut World, rng: &mut super::Rng, micro: MicroSeedFlags) {
    let extra_liquid = micro.contains(MicroSeedFlags::EXTRA_LIQUID);
    let round = micro.contains(MicroSeedFlags::ROUND_LANDMASSES);
    // `:2705`: `flag = !extraLiquid || !roundLandmasses` gates the half-brick arm.
    let flag = !extra_liquid || !round;
    let surface = world.world_surface as i32;
    // `:2706-2708` — the C# scans the full `0..maxTilesX` / `0..maxTilesY`
    // domain (no outer-frame skip); out-of-edge neighbour reads resolve to
    // `None` in the port, as the C# only touches `i±1` behind a half-brick.
    for x in 0..world.width {
        for y in 0..world.height {
            let mut kind = kind_at(world, x, y);
            if kind == 189 {
                set_kind(world, x, y, 719);
                kind = 719;
            }
            if kind == 4 {
                if let Some(t) = world.tile_mut(x, y) {
                    t.frame_y = 308;
                }
                clear_block_paint_and_coating(world, x, y);
            }
            // `:2719-2731`: the half-brick -> 160 water-conduit conversion.
            if flag && world.tile(x, y).is_some_and(|t| t.half_brick()) {
                let left = world.tile(x - 1, y);
                let right = world.tile(x + 1, y);
                let left_water = left.is_some_and(|t| {
                    t.liquid == u8::MAX && t.liquid_kind() == crate::tile::LiquidKind::Water
                });
                let right_water = right.is_some_and(|t| {
                    t.liquid == u8::MAX && t.liquid_kind() == crate::tile::LiquidKind::Water
                });
                // Read every neighbour fact before the writes: `tile()` borrows
                // the world immutably while `set_kind` needs it mutably.
                let left_active = left.is_some_and(|t| t.active());
                let right_active = right.is_some_and(|t| t.active());
                let left_half = left.is_some_and(|t| t.half_brick());
                let right_half = right.is_some_and(|t| t.half_brick());
                let left_dry = left.is_some_and(|t| t.liquid == 0);
                let right_dry = right.is_some_and(|t| t.liquid == 0);
                if left_water && (!right_active || right_half) && right_dry {
                    set_kind(world, x, y, 160);
                    clear_block_paint_and_coating(world, x, y);
                    kind = 160;
                }
                if right_water && (!left_active || left_half) && left_dry {
                    set_kind(world, x, y, 160);
                    clear_block_paint_and_coating(world, x, y);
                    kind = 160;
                }
            }
            // `:2732-2742`: the 138 -> 2x2 711 gate (frame (0,0) + Next(4)).
            let frame_ok = world
                .tile(x, y)
                .is_some_and(|t| t.frame_x == 0 && t.frame_y == 0);
            if kind == 138 && frame_ok && rng.range(0, 4) == 0 {
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    set_kind(world, x + dx, y + dy, 711);
                    clear_block_paint_and_coating(world, x + dx, y + dy);
                }
                kind = 711;
            }
            if kind == 202 {
                set_kind(world, x, y, 692);
                clear_block_paint_and_coating(world, x, y);
                kind = 692;
            }
            // `:2748-2752`: the wall 82 -> 346 arm (the C# clears the BLOCK
            // paint/coating here, not the wall's).
            if wall_at(world, x, y) == 82 {
                if let Some(t) = world.tile_mut(x, y) {
                    t.wall = 346;
                }
                clear_block_paint_and_coating(world, x, y);
            }
            // `:2753-2764`: the 91 -> three-cell frame writes. The `Next(5)`
            // is drawn first; the surface `Next(2)` only when it misses.
            let frame_y = world.tile(x, y).map_or(0, |t| t.frame_y);
            if kind == 91
                && frame_y % 54 == 0
                && (rng.range(0, 5) == 0 || (y < surface && rng.range(0, 2) == 0))
            {
                if let Some(t) = world.tile_mut(x, y) {
                    t.frame_x = 1206;
                    t.frame_y = 54;
                }
                if let Some(t) = world.tile_mut(x, y + 1) {
                    t.frame_x = 1206;
                    t.frame_y = 72;
                }
                if let Some(t) = world.tile_mut(x, y + 2) {
                    t.frame_x = 1206;
                    t.frame_y = 90;
                }
                for dy in 0..=2 {
                    clear_block_paint_and_coating(world, x, y + dy);
                }
            }
            if crate::tiledata::SET_CONVERSION_MOSS.has(kind) {
                set_kind(world, x, y, 627);
                clear_block_paint_and_coating(world, x, y);
            } else if kind == 184 {
                if let Some(t) = world.tile_mut(x, y) {
                    t.frame_x = 220;
                }
                clear_block_paint_and_coating(world, x, y);
            }
        }
    }
    // `:2777-2785` — the decorative DiscoBall count: `maxTilesX * 2`, the
    // skyblock halving, else the `!flag` doubling.
    let mut num = world.width * 2;
    if world.seeds.contains(SeedFlags::SKYBLOCK) {
        num /= 2;
    } else if !flag {
        num *= 2;
    }
    // `:2786-2811` — the DiscoBall (126) scatter: `Next(40, dim - 40)` for
    // the anchor pair, an upward scan to the first solid, then the
    // empty-right-cell / SolidTile / spike / nearby guard chain. The 2x2
    // ceiling placement is `Place2x2(126)`; the paint clears ride the
    // placement success (the C# `PlaceTile(...)` return).
    let pad = 40;
    for _ in 0..num {
        let x = rng.range(pad, world.width - pad);
        let mut y = rng.range(pad, world.height - pad);
        if active_at(world, x, y) {
            continue;
        }
        while !active_at(world, x, y) {
            y -= 1;
            if !in_world(world, x, y, pad) {
                break;
            }
        }
        y += 1;
        let can_place = !active_at(world, x + 1, y)
            && kind_at(world, x + 1, y) != 162
            && rainbow_solid_tile(world, x - 1, y - 1)
            && rainbow_solid_tile(world, x, y - 1)
            && kind_at(world, x - 1, y - 1) != 48
            && kind_at(world, x, y - 1) != 48
            && kind_at(world, x - 1, y - 1) != 232
            && kind_at(world, x, y - 1) != 232
            && !super::traps::is_tile_nearby(world, x, y, 126, 20);
        if can_place {
            // `:60070-60073` — `PlaceTile`'s head `Clear(Tile | TilePaint |
            // Slope)` on the inactive anchor before the 126 arm.
            if !active_at(world, x, y) {
                if let Some(t) = world.tile_mut(x, y) {
                    t.kind = 0;
                    t.frame_x = 0;
                    t.frame_y = 0;
                    t.flags &= !crate::tile::FLAG_ACTIVE;
                    t.set_slope(0);
                    t.flags &= !crate::tile::FLAG_HALF_BRICK;
                }
                clear_block_paint_and_coating(world, x, y);
            }
            place_2x2(world, x, y, 126, 0);
            // `:60852-60858` — `PlaceTile`'s active tail `SquareTileFrame(i,
            // j)` (3x3 `TileFrame`, `:81694-81705`; the 126 cells go through
            // `TileFrameImportant` → `Check2x2`, the inactive ring cells take
            // the `:82847-82852` clear).
            if active_at(world, x, y) && kind_at(world, x, y) == 126 {
                crate::edit::square_tile_frame_gen_worldgen(world, x, y, &mut rng.0);
            }
            // `Place2x2` has no return; the C# `PlaceTile` result is true iff
            // the (x, y) cell is active afterwards (the cell was empty above).
            // `:2806-2809` — the four DiscoBall clears ride that success.
            if active_at(world, x, y) && kind_at(world, x, y) == 126 {
                clear_block_paint_and_coating(world, x - 1, y);
                clear_block_paint_and_coating(world, x, y);
                clear_block_paint_and_coating(world, x - 1, y + 1);
                clear_block_paint_and_coating(world, x, y + 1);
            }
        }
    }
    // `:2812-2835` — the 8000-chest 1-in-3 dye row: `Next(3)` per chest
    // record (left operand of `||`), a hit with slot 1 non-empty fills the
    // first empty slot from index 1 with `NextFromList({3556, 2870, 1067,
    // 1066, 5075, 4469})`, and a dye's stack becomes 3 (`:2828-2831`).
    let dye_items: [u16; 6] = [3556, 2870, 1067, 1066, 5075, 4469];
    let max_items = crate::wld::sections::chests::DEFAULT_MAX_ITEMS as usize;
    for chest in world.chests.iter_mut().take(8000) {
        if rng.range(0, 3) != 0 {
            continue;
        }
        if chest.slots.get(1).is_none_or(|s| s.stack == 0) {
            continue;
        }
        let empty = (1..max_items).find(|&k| chest.slots.get(k).is_none_or(|s| s.stack == 0));
        if let Some(k) = empty {
            let kind = dye_items[rng.range(0, 6) as usize];
            // RainbowDye 1066, IntenseRainbowDye 1067, LivingRainbowDye 2870,
            // MidnightRainbowDye 3556 carry `dye > 0`; the Minecart 4469 and
            // the Cursor 5075 do not (`ItemID.cs`).
            let stack = if matches!(kind, 1066 | 1067 | 2870 | 3556) { 3 } else { 1 };
            if k >= chest.slots.len() {
                chest.slots.resize(
                    k + 1,
                    crate::save::ChestItem {
                        stack: 0,
                        kind: 0,
                        prefix: 0,
                    },
                );
            }
            chest.slots[k] = crate::save::ChestItem {
                stack,
                kind,
                prefix: 0,
            };
        }
    }
    // `:2836` — the rainbow-moss dungeon overgrowth tail.
    over_grown_dungeon_with_rainbow_moss(world, rng);
}

/// `WorldGen.OverGrownDungeonWithRainbowMoss` (`WorldGen.cs:24302-24346`):
/// `maxTilesX / 2` attempts at a random dungeon-wall anchor (a Left draw
/// always, then the Right overwrite when the dungeon is on the right — the
/// port's layout is Right, read off `Main.dungeonX`), then a
/// `Next(4, 13)`-radius box whose dungeon bricks with an open neighbour
/// become rainbow moss brick 628 and grow moss 184 (style 10) on every open
/// side.
fn over_grown_dungeon_with_rainbow_moss(world: &mut World, rng: &mut super::Rng) {
    let (width, height) = (world.width, world.height);
    // `GenVars.CurrentDungeonGenVars.dungeonSide >= DungeonSide.Right` — the
    // same `dungeonX`-vs-half derivation `structures.rs`/`temple.rs` use.
    let dungeon_right = world.dungeon_x > width / 2;
    for _ in 0..width / 2 {
        // `:24307-24311` — the Left anchor draw, then the Right overwrite.
        let mut x = rng.range(50, width / 2);
        if dungeon_right {
            x = rng.range(width / 2, width - 50);
        }
        let y = rng.range(50, height - 50);
        if !is_dungeon_wall(wall_at(world, x, y)) {
            continue;
        }
        let radius = rng.range(4, 13);
        for j in x - radius..=x + radius {
            for k in y - radius..=y + radius {
                if !TILE_DUNGEON.contains(&kind_at(world, j, k)) {
                    continue;
                }
                // `:24322` — the open-neighbour OR (the C# lists (j+1, k-1)
                // twice and never (j+1, k+1); the duplicate is equivalent).
                let open = !active_at(world, j - 1, k - 1)
                    || !active_at(world, j, k - 1)
                    || !active_at(world, j + 1, k - 1)
                    || !active_at(world, j - 1, k)
                    || !active_at(world, j + 1, k)
                    || !active_at(world, j - 1, k + 1)
                    || !active_at(world, j, k + 1);
                if !open {
                    continue;
                }
                set_kind(world, j, k, 628);
                clear_block_paint_and_coating(world, j, k);
                // `:24326-24341` — `PlaceTile(..., 184, style: 10)` on the
                // open sides, in the C# order (the writes update the next
                // test, as in the source).
                if !active_at(world, j, k - 1) {
                    place_moss_184(world, j, k - 1, 10, rng);
                }
                if !active_at(world, j, k + 1) {
                    place_moss_184(world, j, k + 1, 10, rng);
                }
                if !active_at(world, j - 1, k) {
                    place_moss_184(world, j - 1, k, 10, rng);
                }
                if !active_at(world, j + 1, k) {
                    place_moss_184(world, j + 1, k, 10, rng);
                }
            }
        }
    }
}

/// `WorldGen.PlaceTile(..., 184, style)`'s arm (`WorldGen.cs:60300-60317`):
/// a solid neighbour carrying moss (`Main.tileMoss`) or a moss brick
/// (`TileID.Sets.tileMossBrick`) lets the cell become moss 184 with
/// `frameX = style * 18` and `frameY = Next(3) * 18`. The two support sets
/// are tested independently, so a cell supported by both writes — and
/// draws — twice (the C# shape).
///
/// `PlaceTile`'s head (`WorldGen.cs:60070-60073`, c3288): an INACTIVE target
/// first runs `tile.Clear(TileDataType.Tile | TileDataType.TilePaint |
/// TileDataType.Slope)` — type/frames zeroed, block paint + Glow/Echo coating
/// (`Tile.cs:904-909`) and slope + half-brick (`Tile.cs:773-777`) cleared —
/// before the 184 arm. The `OverGrownDungeonWithRainbowMoss` caller
/// (`:24326-24341`) passes inactive cells painted/coated by the earlier
/// `DoPaintEverything*`/`DoCoatEverything*` passes, so the clear is live.
fn place_moss_184(world: &mut World, x: i32, y: i32, style: i32, rng: &mut super::Rng) -> bool {
    // `:60070-60073` — the Clear runs on the inactive cell unconditionally at
    // PlaceTile's head, before the support tests / the arm's writes.
    if !active_at(world, x, y) {
        if let Some(t) = world.tile_mut(x, y) {
            // `TileDataType.Tile`: `type = 0; active(false); frameX/Y = 0`.
            t.kind = 0;
            t.frame_x = 0;
            t.frame_y = 0;
            t.flags &= !crate::tile::FLAG_ACTIVE;
            // `TileDataType.Slope`: `slope(0); halfBrick(false)`.
            t.set_slope(0);
            t.flags &= !crate::tile::FLAG_HALF_BRICK;
        }
        // `TileDataType.TilePaint` → `ClearBlockPaintAndCoating`
        // (`Tile.cs:904-909`): paint 0, Glow bit off, Echo bit off.
        clear_block_paint_and_coating(world, x, y);
    }
    let mut placed = false;
    for brick in [false, true] {
        let supported = [(-1, 0), (1, 0), (0, -1), (0, 1)].iter().any(|&(dx, dy)| {
            let (nx, ny) = (x + dx, y + dy);
            world.tile(nx, ny).is_some_and(|t| {
                if brick {
                    crate::tiledata::SET_TILE_MOSS_BRICK.has(t.kind)
                } else {
                    crate::tiledata::TILE_MOSS.has(t.kind)
                }
            }) && crate::edit::solid_tile(world, nx, ny)
        });
        if !supported {
            continue;
        }
        let frame_y = (rng.next_max(3) * 18) as i16;
        if let Some(t) = world.tile_mut(x, y) {
            t.flags |= crate::tile::FLAG_ACTIVE;
            t.kind = 184;
            t.frame_x = (style * 18) as i16;
            t.frame_y = frame_y;
        }
        // `:60308`/`:60316` — `SquareTileFrame(i, j)` right after each arm's
        // write (the 3x3 `TileFrame` walk, case 184 at `:86660-86724`).
        super::biome_detail::gem_square_frame(world, x, y, rng);
        placed = true;
    }
    // `:60852-60858` — `PlaceTile`'s tail: an active result runs
    // `SquareTileFrame(i, j)` once more.
    if active_at(world, x, y) {
        super::biome_detail::gem_square_frame(world, x, y, rng);
    }
    placed
}

/// `DoNoSpiderCavesILiedMoreSpiderCaves` (`WorldGen.cs:2613-2625`): the
/// ungated full-map wall retype (204/205/206/207/180/178/86/15 -> 62) that
/// the SpiderCaves pass runs when `manySpiderCaves.Enabled`
/// (`:17536-17539`), so it is exposed here for that host.
pub(crate) fn no_spider_caves_i_lied(world: &mut World) {
    let border = 5;
    for x in border..(world.width - border).max(border + 1) {
        for y in border..(world.height - border).max(border + 1) {
            if matches!(wall_at(world, x, y), 204 | 205 | 206 | 207 | 180 | 178 | 86 | 15) {
                if let Some(t) = world.tile_mut(x, y) {
                    t.wall = 62;
                }
            }
        }
    }
}

// --- Quick Cleanup (W4-d104 pass 29) -----------------------------------------

/// `WorldGen.beachDistance` = 380 (`WorldGen.cs:4058`) +
/// `WorldGen.oceanLevel` (`:4351`: `(worldSurface + rockLayer) / 2 + 40`)
/// — the `oceanDepths` probe (`:10989-10999`), the evil.rs copy's twin.
fn ocean_depths_qc(world: &World, x: i32, y: i32, ocean_level: f64) -> bool {
    if y as f64 > ocean_level {
        return false;
    }
    x < 380 || x > world.width - 380
}

/// `WorldGen.SolidTile(i, j)` (`WorldGen.cs:70872-70893`) under the Quick
/// Cleanup window: the pass flips `tileSolid[137]` (Traps) and
/// `tileSolid[130]` (ActiveStoneBlock) false for the sweep and restores
/// them after (`:18011-18012`, `:18118-18119`). The port's table is
/// static, so the window rides the predicate (the temple `spike_solid`
/// precedent). A null tile reads solid (`:70876`).
fn solid_tile_qc(world: &World, x: i32, y: i32) -> bool {
    let Some(t) = world.tile(x, y) else {
        return true;
    };
    if t.kind == 137 || t.kind == 130 {
        return false;
    }
    // SmoothWorld clears 190/192 until Piles restores them (`:16707-16708`/
    // `:19608-19609`); Reset clears ShimmerBlock 659 for the whole pass loop
    // (`:11511`).
    if (t.kind == 190 && !world.tile_solid_190)
        || (t.kind == 192 && !world.tile_solid_192)
        || (t.kind == 659 && !world.tile_solid_659)
    {
        return false;
    }
    t.active()
        && world.tile_solid_live(t.kind)
        && !crate::tiledata::TILE_SOLID_TOP.has(t.kind)
        && !t.half_brick()
        && t.slope() == 0
        && !t.inactive()
}

/// The `Quick Cleanup` pass (`WorldGen.cs:18001-18120`, W4-d104 pass 29):
/// the full-world tidy sweep — the ocean lava→water swap, the beach sand
/// drip (the per-iteration `Next(4, 7)` condition draw — the C# re-rolls
/// the loop bound on EVERY condition check), the sandstone/hardened-sand
/// wall retypes + liquid arms, the surface-sand wall inheritance, and the
/// slope/half-brick clear family. The `Skyblock.denyAllGeneration` gate
/// (`:18003`: skyblock) rides the step adapter; the `NotTheBees()` call
/// (`:18007-18010`) is the seed lane's (the whole-world hive conversion
/// is unported — biomes.rs's documented scope).
pub(crate) fn pass_quick_cleanup(
    world: &mut World,
    world_surface: f64,
    rock_layer: f64,
    rng: &mut super::Rng,
) {
    let ocean_level = (world_surface + rock_layer) / 2.0 + 40.0;
    let round_landmasses = world
        .micro_seeds
        .contains(MicroSeedFlags::ROUND_LANDMASSES);
    let dual_dungeons = world.micro_seeds.contains(MicroSeedFlags::DUAL_DUNGEONS);
    for i in 20..(world.width - 20) {
        for j in 20..(world.height - 20) {
            // `:18019-18022`: the ocean non-water liquid -> water.
            if ocean_depths_qc(world, i, j, ocean_level) {
                if let Some(t) = world.tile_mut(i, j) {
                    if t.liquid > 0 && t.liquid_kind() != crate::tile::LiquidKind::Water {
                        t.set_liquid_kind(crate::tile::LiquidKind::Water);
                    }
                }
            }
            // `:18023-18036`: the beach sand drip - the surface sand over
            // open air fills dirt downward. The C# condition draws
            // `Next(4, 7)` on EVERY check (the bound is inside the for's
            // condition), so the port re-rolls per iteration too.
            let sand_top = (j as f64) < world_surface
                && ocean_depths_qc(world, i, j, ocean_level)
                && !round_landmasses
                && world.tile(i, j).is_some_and(|t| t.kind == 53 && t.active());
            if sand_top {
                if let Some(t) = world.tile_mut(i, j) {
                    if t.bottom_slope() {
                        t.set_slope(0);
                    }
                }
                let mut k = j + 1;
                loop {
                    let limit = j + rng.range(4, 7);
                    if k >= limit {
                        break;
                    }
                    let clear_at = |world: &World, y: i32, allow_495: bool| {
                        world.tile(i, y).is_none_or(|t| {
                            !t.active()
                                || (t.kind != 397 && t.kind != 53 && (!allow_495 || t.kind != 495))
                        })
                    };
                    if !clear_at(world, k, false)
                        || !clear_at(world, k + 1, true)
                        || !clear_at(world, k + 2, true)
                    {
                        break;
                    }
                    if let Some(t) = world.tile_mut(i, k) {
                        t.kind = 0;
                        t.flags |= crate::tile::FLAG_ACTIVE;
                        t.flags &= !crate::tile::FLAG_HALF_BRICK;
                        t.set_slope(0);
                    }
                    k += 1;
                }
            }
            // `:18037-18059`: the sandstone/hardened-sand wall family.
            let wall = world.tile(i, j).map(|t| t.wall).unwrap_or(0);
            if wall == 187 || wall == 216 {
                if let Some(t) = world.tile_mut(i, j) {
                    if matches!(t.kind, 59 | 123 | 224 | 368 | 367) {
                        t.kind = 397;
                    }
                    if !dual_dungeons {
                        if (j as f64) <= rock_layer {
                            t.liquid = 0;
                        } else if t.liquid > 0 {
                            t.liquid = u8::MAX;
                            t.set_liquid_kind(crate::tile::LiquidKind::Lava);
                        }
                    }
                }
            }
            // `:18060-18083`: the surface-sand wall inheritance — the ±3
            // box's LAST walled column wins (the C# `break` exits only the
            // inner loop).
            let inherits = (j as f64) < world_surface
                && world.tile(i, j).is_some_and(|t| t.active() && t.kind == 53)
                && world.tile(i, j + 1).map(|t| t.wall).unwrap_or(0) == 0
                && !solid_tile_qc(world, i, j + 1);
            if inherits {
                let mut num = 0u16;
                for l in (i - 3)..=(i + 3) {
                    for m in (j - 3)..=(j + 3) {
                        let w = world.tile(l, m).map(|t| t.wall).unwrap_or(0);
                        if w > 0 {
                            num = w;
                            break;
                        }
                    }
                }
                if num > 0 {
                    if let Some(t) = world.tile_mut(i, j + 1) {
                        t.wall = num;
                    }
                    if let Some(t) = world.tile_mut(i, j) {
                        if t.wall == 0 {
                            t.wall = num;
                        }
                    }
                }
            }
            // `:18084-18115`: the slope/half-brick clear family.
            let (active, kind, top, half, bottom) = {
                let Some(t) = world.tile(i, j) else {
                    continue;
                };
                (t.active(), t.kind, t.top_slope(), t.half_brick(), t.bottom_slope())
            };
            if !active || !super::tile_runner::save_slopes(kind as i32) {
                // `Tile.ClearSlope` (`Tile.cs:130-134`).
                if let Some(t) = world.tile_mut(i, j) {
                    t.set_slope(0);
                    t.flags &= !crate::tile::FLAG_HALF_BRICK;
                }
            } else if !crate::tiledata::SET_PLATFORMS.has(kind)
                && crate::tiledata::SET_CAN_BE_CLEARED_DURING_GENERATION.has(kind)
            {
                let trap_neighbour = world.tile(i + 1, j).is_some_and(|t| t.kind == 137)
                    || world.tile(i - 1, j).is_some_and(|t| t.kind == 137);
                if top || half {
                    if kind != 225 || !half {
                        let clear = !solid_tile_qc(world, i, j + 1) || trap_neighbour;
                        if clear {
                            if let Some(t) = world.tile_mut(i, j) {
                                t.flags &= !crate::tile::FLAG_ACTIVE;
                            }
                        }
                    }
                } else if bottom {
                    let clear = !solid_tile_qc(world, i, j - 1) || trap_neighbour;
                    if clear {
                        if let Some(t) = world.tile_mut(i, j) {
                            t.flags &= !crate::tile::FLAG_ACTIVE;
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts(micro: MicroSeedFlags) -> GenOptions {
        GenOptions {
            micro_flags: micro,
            width: 512,
            height: 512,
            ..Default::default()
        }
    }

    fn painted(world: &World, paint: u8) -> usize {
        world
            .tiles
            .iter()
            .filter(|t| t.active() && t.paint() == paint)
            .count()
    }

    fn invisible(world: &World) -> usize {
        (0..world.width)
            .flat_map(|x| (0..world.height).map(move |y| (x, y)))
            .filter(|&(x, y)| world.invisible_block(x, y))
            .count()
    }

    fn spikes(world: &World) -> usize {
        world
            .tiles
            .iter()
            .filter(|t| t.active() && matches!(t.kind, 48 | 232))
            .count()
    }

    /// A classic world: no paint, no invisible cells, the spikes stay.
    #[test]
    fn a_classic_world_is_untouched() {
        let w = crate::worldgen::generate(&opts(MicroSeedFlags::none()));
        assert_eq!(painted(&w, 27), 0);
        assert_eq!(painted(&w, 30), 0);
        assert_eq!(invisible(&w), 0);
    }

    /// `paintEverythingGray` paints the tiles AND walls 27 (`:794-798`).
    #[test]
    fn the_gray_world_paints_everything() {
        let w = crate::worldgen::generate(&opts(MicroSeedFlags::from(
            MicroSeedFlags::PAINT_EVERYTHING_GRAY,
        )));
        assert!(painted(&w, 27) > 0, "the gray paint landed: {}", painted(&w, 27));
    }

    /// `paintEverythingNegative` paints 30 (`:875-879`).
    #[test]
    fn the_negative_world_paints_the_negative_paint() {
        let w = crate::worldgen::generate(&opts(MicroSeedFlags::from(
            MicroSeedFlags::PAINT_EVERYTHING_NEGATIVE,
        )));
        assert!(painted(&w, 30) > 0, "the negative paint landed: {}", painted(&w, 30));
    }

    /// `coatEverythingEcho` makes the world invisible (`:924-965`).
    #[test]
    fn the_echo_world_coats_everything() {
        let w = crate::worldgen::generate(&opts(MicroSeedFlags::from(
            MicroSeedFlags::COAT_EVERYTHING_ECHO,
        )));
        assert!(invisible(&w) > 0, "the echo coat landed: {}", invisible(&w));
    }

    /// `coatEverythingIlluminant` sets the fullbright flags.
    #[test]
    fn the_illuminant_world_glows() {
        let classic = crate::worldgen::generate(&opts(MicroSeedFlags::none()));
        let w = crate::worldgen::generate(&opts(MicroSeedFlags::from(
            MicroSeedFlags::COAT_EVERYTHING_ILLUMINANT,
        )));
        let glowing = |world: &World| {
            world
                .tiles
                .iter()
                .filter(|t| t.flags & crate::tile::FLAG_FULLBRIGHT != 0)
                .count()
        };
        assert!(
            glowing(&w) > glowing(&classic),
            "the fullbright grew: {} vs {}",
            glowing(&w),
            glowing(&classic)
        );
    }

    /// `actuallyNoTraps` with < 4 secrets kills every spike tile
    /// (`:2638-2654`).
    #[test]
    fn the_no_traps_world_kills_the_spikes() {
        let traps = crate::worldgen::generate(&opts(MicroSeedFlags::from(
            MicroSeedFlags::ACTUALLY_NO_TRAPS,
        )));
        assert_eq!(spikes(&traps), 0, "every spike died: {}", spikes(&traps));
    }

    /// The `JustTreasure` Variation narrows the gray sweep to the ores and
    /// the exposed gems (`:787-793`) — the count ≥ 4 gate.
    #[test]
    fn the_treasure_variation_narrows_the_gray_sweep() {
        // One seed: the full sweep. Four seeds: the ore/gem subset.
        let one = crate::worldgen::generate(&opts(MicroSeedFlags::from(
            MicroSeedFlags::PAINT_EVERYTHING_GRAY,
        )));
        // Four seeds with gray among them: the treasure subset paints fewer.
        let four = crate::worldgen::generate(&opts(MicroSeedFlags::from(
            MicroSeedFlags::PAINT_EVERYTHING_GRAY
                | MicroSeedFlags::PAINT_EVERYTHING_NEGATIVE
                | MicroSeedFlags::COAT_EVERYTHING_ECHO
                | MicroSeedFlags::COAT_EVERYTHING_ILLUMINANT,
        )));
        assert!(
            painted(&four, 27) <= painted(&one, 27),
            "the treasure subset is narrower: {} vs {}",
            painted(&four, 27),
            painted(&one, 27)
        );
    }

    /// `DoNoSpiderCavesILiedMoreSpiderCaves` — the spider-family walls
    /// become 62 (`:2619-2621`), on a hand-built world so the sweep's
    /// scope is exact.
    #[test]
    fn the_spider_lie_sweep_rewrites_the_walls() {
        use crate::tile::Tile;
        let mut w = World::new("spider".into(), 64, 64);
        // Inside the sweep's 5-tile border, where the C# scan runs.
        for i in 10..54 {
            let idx = w.index(i, 32);
            w.tiles[idx] = Tile::default();
            w.tiles[idx].wall = match i % 4 {
                0 => 204,
                1 => 15,
                2 => 180,
                _ => 1, // a plain stone wall: untouched
            };
        }
        no_spider_caves_i_lied(&mut w);
        for i in 10..54 {
            let wall = w.tile(i, 32).unwrap().wall;
            let expected = match i % 4 {
                0 | 1 | 2 => 62,
                _ => 1,
            };
            assert_eq!(wall, expected, "column {i} wall {wall} != {expected}");
        }
    }

    // --- W4-d104 pass 29: Quick Cleanup -------------------------------------

    /// A tidy-sweep world: stone ground at row 60, the surface line at 50.
    fn qc_world() -> World {
        let mut w = World::new("qc".into(), 900, 200);
        for x in 0..w.width {
            for y in 60..w.height {
                let i = w.index(x, y);
                w.tiles[i].kind = 1;
                w.tiles[i].flags |= crate::tile::FLAG_ACTIVE;
            }
        }
        w
    }

    /// W4-d104 pass 29: the sweep replays byte-equal on the same stream
    /// (the a == b witness) and retypes the sandstone-wall mud + clears
    /// the unsupported slopes.
    #[test]
    fn w4_d104_29_the_cleanup_sweep_replays_and_tidies() {
        let mut a = qc_world();
        let mut b = qc_world();
        for w in [&mut a, &mut b] {
            // A mud block under a sandstone wall (`:18039-18041`).
            let i = w.index(450, 70);
            w.tiles[i].kind = 59;
            w.tiles[i].wall = 187;
            // An unsupported top-slope stone over air (`:18090-18103`).
            let i = w.index(460, 40);
            w.tiles[i].kind = 1;
            w.tiles[i].flags |= crate::tile::FLAG_ACTIVE;
            w.tiles[i].set_slope(1);
            // A lava pocket under the sandstone wall below rockLayer
            // (`:18053-18057` — the full-lava arm).
            let i = w.index(470, 100);
            w.tiles[i].wall = 216;
            w.tiles[i].liquid = 40;
            w.tiles[i].set_liquid_kind(crate::tile::LiquidKind::Water);
        }
        pass_quick_cleanup(&mut a, 50.0, 80.0, &mut crate::worldgen::noise::Rng(42));
        pass_quick_cleanup(&mut b, 50.0, 80.0, &mut crate::worldgen::noise::Rng(42));
        assert_eq!(a.tiles, b.tiles, "a == b: the pass stream replays");
        assert_eq!(a.tile(450, 70).unwrap().kind, 397, "the mud retypes");
        assert!(!a.tile(460, 40).unwrap().active(), "the unsupported slope clears");
        let lava = a.tile(470, 100).unwrap();
        assert_eq!(lava.liquid, 255, "the deep wall pocket fills");
        assert_eq!(lava.liquid_kind(), crate::tile::LiquidKind::Lava, "as lava");
    }

    /// W4-d104 pass 29: the ocean lava→water swap (`:18019-18022`) fires
    /// inside the beach band above the ocean level only.
    #[test]
    fn w4_d104_29_the_ocean_lava_becomes_water() {
        let mut w = qc_world();
        // Inside the left beach band (x < 380), above oceanLevel
        // ((50 + 80)/2 + 40 = 105).
        let i = w.index(100, 40);
        w.tiles[i].liquid = 200;
        w.tiles[i].set_liquid_kind(crate::tile::LiquidKind::Lava);
        // The middle keeps its lava.
        let i = w.index(450, 40);
        w.tiles[i].liquid = 200;
        w.tiles[i].set_liquid_kind(crate::tile::LiquidKind::Lava);
        pass_quick_cleanup(&mut w, 50.0, 80.0, &mut crate::worldgen::noise::Rng(7));
        assert_eq!(
            w.tile(100, 40).unwrap().liquid_kind(),
            crate::tile::LiquidKind::Water,
            "the ocean lava swaps"
        );
        assert_eq!(
            w.tile(450, 40).unwrap().liquid_kind(),
            crate::tile::LiquidKind::Lava,
            "the inland lava stays"
        );
    }

    /// c3288 (`WorldGen.cs:60070-60073`, `Tile.cs:744-777`, `904-909`):
    /// `place_moss_184` mirrors `PlaceTile`'s inactive-cell
    /// `Clear(Tile | TilePaint | Slope)` — stale type/frames, paint, Glow/Echo
    /// coating, slope and half-brick are wiped before the moss 184 lands, and
    /// the inactive cell is cleared even when no moss support fires (the
    /// Clear runs at `PlaceTile`'s head, before the 184 arm at `:60300-60317`).
    #[test]
    fn place_moss_184_clears_the_inactive_target_like_place_tile() {
        use crate::tile::{Tile, FLAG_ACTIVE, FLAG_FULLBRIGHT, FLAG_HALF_BRICK};
        let mut w = World::new("moss".into(), 40, 40);
        // Solid moss neighbour at (10, 9) supporting the target below it.
        let n = w.index(10, 9);
        w.tiles[n] = Tile {
            kind: 179,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        // Inactive target with stale kind/frames, paint 7, Glow, Echo, slope 2
        // and half-brick.
        let t = w.index(10, 10);
        w.tiles[t] = Tile {
            kind: 1,
            frame_x: 36,
            frame_y: 54,
            flags: FLAG_FULLBRIGHT | FLAG_HALF_BRICK,
            ..Default::default()
        };
        w.tiles[t].set_paint(7);
        w.tiles[t].set_slope(2);
        w.set_invisible_block(10, 10, true);

        let mut rng = crate::worldgen::noise::Rng(3);
        // genRand ledger: the arm's `frameY = Next(3) * 18` (roll 1), then the
        // arm's `SquareTileFrame` and `PlaceTile`'s tail `SquareTileFrame`,
        // each running `TileFrameImportant` case 184's unconditional `Next(3)`
        // (`:86686`) on the just-placed centre (the 179 neighbour draws
        // nothing in `TileFrame`). The only moss neighbour is ABOVE (10, 9),
        // so case 184's `else if (num17 >= 0 ...)` arm (`:86695-86702`)
        // re-bands the arm's 0..=36 row to `54 + num20` (roll 2); the tail
        // frame finds `frameY` inside `54..=90` and keeps it.
        let mut probe = crate::worldgen::noise::Rng(3);
        let _ = probe.next_max(3); // arm's frameY roll (replaced by the band)
        let above_roll = (probe.next_max(3) * 18) as i16; // arm SquareTileFrame case 184
        let _ = probe.next_max(3); // tail SquareTileFrame case 184
        assert!(place_moss_184(&mut w, 10, 10, 10, &mut rng));
        let got = *w.tile(10, 10).unwrap();
        assert!(got.active() && got.kind == 184, "moss lands");
        assert_eq!(got.paint(), 0, "clear: block paint 0");
        assert_eq!(got.flags & FLAG_FULLBRIGHT, 0, "clear: Glow coating off");
        assert!(!w.invisible_block(10, 10), "clear: Echo coating off");
        assert_eq!(got.slope(), 0, "clear: slope 0");
        assert_eq!(got.flags & FLAG_HALF_BRICK, 0, "clear: half-brick off");
        assert_eq!(
            got.frame_x, 0,
            "case 184: frameX = 22 * GetTileMossColor(179) = 22 * 0"
        );
        assert_eq!(
            got.frame_y,
            54 + above_roll,
            "case 184: the above moss arm re-bands frameY to 54 + Next(3) * 18"
        );
        assert_eq!(
            rng.next(),
            probe.next(),
            "genRand: arm roll + two case-184 SquareTileFrame rolls"
        );

        // No support: the head Clear still runs (inactive cell → type/frames 0).
        let mut w2 = World::new("moss2".into(), 40, 40);
        let u = w2.index(20, 20);
        w2.tiles[u] = Tile {
            kind: 1,
            frame_x: 18,
            frame_y: 36,
            flags: FLAG_FULLBRIGHT | FLAG_HALF_BRICK,
            ..Default::default()
        };
        w2.tiles[u].set_paint(5);
        w2.tiles[u].set_slope(1);
        w2.set_invisible_block(20, 20, true);
        let mut rng2 = crate::worldgen::noise::Rng(3);
        assert!(!place_moss_184(&mut w2, 20, 20, 10, &mut rng2));
        let cleared = *w2.tile(20, 20).unwrap();
        assert_eq!(
            (cleared.kind, cleared.frame_x, cleared.frame_y, cleared.active()),
            (0, 0, 0, false),
            "Tile.Clear(Tile): type/frames/active zeroed"
        );
        assert_eq!(cleared.paint(), 0);
        assert_eq!(cleared.slope(), 0);
        assert_eq!(cleared.flags & (FLAG_FULLBRIGHT | FLAG_HALF_BRICK), 0);
        assert!(!w2.invisible_block(20, 20));
    }

    /// c3286 (`WorldGen.cs:71226-71246`, `Tile.cs:240-246`):
    /// `WorldGen.SolidTile3(i, j)` requires `InWorld(i, j, 1)` and `nactive()`
    /// (active AND not actuated-off). The shared `micro_surface::solid_tile3`
    /// carries both conjuncts since c30828/c30829; the wrapper aliases it.
    #[test]
    fn c3286_solid_tile3_world_requires_nactive_and_in_world() {
        use crate::tile::{Tile, FLAG_ACTIVE, FLAG_INACTIVE};
        let mut w = World::new("s3".into(), 20, 20);
        let ok = w.index(10, 10);
        w.tiles[ok] = Tile {
            kind: 1,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        let actuated = w.index(11, 10);
        w.tiles[actuated] = Tile {
            kind: 1,
            flags: FLAG_ACTIVE | FLAG_INACTIVE,
            ..Default::default()
        };
        assert!(solid_tile3_world(&w, 10, 10), "an active solid block");
        assert!(
            !solid_tile3(&w, 11, 10),
            "the shared helper's nactive() rejects the actuated-off tile"
        );
        assert!(
            !solid_tile3_world(&w, 11, 10),
            "nactive() rejects the actuated-off tile"
        );
        // The (i, j) overload also requires `InWorld(i, j, 1)`: column 0.
        let edge = w.index(0, 10);
        w.tiles[edge] = Tile {
            kind: 1,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        assert!(
            !solid_tile3(&w, 0, 10),
            "the shared helper's InWorld(0, 10, 1) gate refuses column 0"
        );
        assert!(
            !solid_tile3_world(&w, 0, 10),
            "InWorld(0, 10, 1) is false, so SolidTile3(i, j) is false"
        );
    }

    /// A5 C1125 (`WorldGen.cs:2676-2690`): in the `count >= 4` treasure-ring
    /// sweep `!Main.tileSolid[tile2.type]` reads the LIVE table, where 484
    /// (FinalCleanup `:22337`) is false while the boot `TILE_SOLID` keeps it
    /// solid. An active 484 in the ring around a treasure tile is converted
    /// to spikes instead of skipped as solid.
    #[test]
    fn a5_c1125_actually_no_traps_ring_reads_live_tile_solid() {
        use crate::tile::FLAG_ACTIVE;
        let mut w = World::new("traps".into(), 300, 300);
        // Default spawn (150, 75); (50, 150) is outside the 100-tile skip.
        assert_eq!((w.spawn_x, w.spawn_y), (150, 75));
        let treasure = w.index(50, 150);
        w.tiles[treasure].kind = 21; // a Container, `is_treasure`
        w.tiles[treasure].flags |= FLAG_ACTIVE;
        let ring = w.index(51, 150);
        w.tiles[ring].kind = 484;
        w.tiles[ring].flags |= FLAG_ACTIVE;
        // FinalCleanup (`WorldGen.cs:22337`) clears the live tileSolid[484] slot.
        w.tile_solid_484 = false;
        assert!(crate::tiledata::TILE_SOLID.has(484));
        assert!(!w.tile_solid_live(484));
        let mut rng = crate::worldgen::noise::Rng(0x5EED);
        actually_no_traps(
            &mut w,
            &mut rng,
            MicroSeedFlags::from(MicroSeedFlags::ACTUALLY_NO_TRAPS),
            4,
        );
        let t = w.tile(51, 150).unwrap();
        assert!(
            t.active() && matches!(t.kind, 48 | 232),
            "live-non-solid 484 in the ring becomes spike, got kind {} active {}",
            t.kind,
            t.active()
        );
    }

    /// c3287 (`WorldGen.cs:2704`/`:2837`): DoRainbowStuff's
    /// `Main.tileSolid[379] = false` window makes Bubble 379 non-solid for
    /// the DiscoBall guard; the static table still reads it solid.
    #[test]
    fn c3287_rainbow_solid_tile_forces_bubble_379_non_solid() {
        use crate::tile::{Tile, FLAG_ACTIVE};
        let mut w = World::new("rainbow".into(), 40, 40);
        let bubble = w.index(10, 10);
        w.tiles[bubble] = Tile {
            kind: 379,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        let stone = w.index(11, 10);
        w.tiles[stone] = Tile {
            kind: 1,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        assert!(
            crate::edit::solid_tile(&w, 10, 10),
            "the static TILE_SOLID keeps 379 solid outside the window"
        );
        assert!(
            !rainbow_solid_tile(&w, 10, 10),
            "Main.tileSolid[379] = false makes the Bubble non-solid in the pass"
        );
        assert!(
            rainbow_solid_tile(&w, 11, 10),
            "a plain active stone block stays solid"
        );
    }
}
