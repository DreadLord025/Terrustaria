//! The block-swap tile replacement — `WorldGen.ReplaceTile`
//! (`WorldGen.cs:63167-63189`; helpers `:62931-63364`) and its helper family. Two public API shapes
//! coexist: the split `replace_tile_prepare`/`replace_tile_commit` (net-17
//! relay, `net_apply::replace_tile_apply`) and the one-call
//! `replace_tile_write` (`world_sim/editing/block_swap.rs`).
//!
//! The kill-effects (dust/sound/drops/fossil shatter) are app-side; the core
//! records the anchor + the old cell so the caller runs them in C# order.

use crate::framing;
use crate::tile::Tile;
use crate::tiledata as td;
use crate::world::World;

use super::{can_pound_tile, ensure_frame_important, kill_tile, touch, ObjectDrop, TileKill, WALL_UNBREAKABLE};
use crate::unified_random::UnifiedRandom;

/// `WorldGen.ReplaceTile(x, y, targetType, targetStyle)`
/// (`WorldGen.cs:63167-63189`): the two gates, the anchor move, then the
/// dust/sound/drop/fossil tails and the actual replacement. `old` carries
/// the ORIGINAL cell for `KillTile_PlaySounds`; `drops` collects the
/// `EliminateNaturalExtras` kills' cascade records (the C# `KillTile`s
/// there drop through `Item.NewItem` - the app resolves them); `old` also
/// carries the 404 pre-clear cell so the caller can run
/// `AttemptFossilShattering` BEFORE the replacement (the C# order,
/// `:63186`). The rigged-chest probe (`:63195-63198`) rides the returned
/// anchor - the app checks `IsChestRigged` and fires the wiring + 59.
/// Returns `None` when a gate refused.
pub struct ReplaceOutcome {
    /// The moved top-left anchor (`MoveReplaceTileAnchor`).
    pub x: i32,
    pub y: i32,
    /// The ORIGINAL clicked cell (the C# `tileSafely` location): the single
    /// arm mutates THIS cell, while the chest/dresser/campfire area arms
    /// write from the moved anchor (`WorldGen.cs:63187`/`:63217-63257`).
    pub origin_x: i32,
    pub origin_y: i32,
    /// The ORIGINAL cell (the C# `tileSafely` reference — kind/frames for
    /// the dust/sound/drop tails and the campfire frameY offset).
    pub old: Tile,
    /// The `EliminateNaturalExtras` kills' object-drop records тАФ the
    /// commit phase collects them (the C# `KillTile(x, y┬▒1)` drops on the
    /// host, `:64489-64492`); the app's host arm spawns them.
    pub drops: Vec<ObjectDrop>,
    /// The `EliminateNaturalExtras` kills themselves (`(x, y, TileKill)`):
    /// the full `KillTile(x, y±1)` cascade the C# runs before the write, so
    /// the app can replay its kill sounds (`block_swap`'s
    /// `play_kill_sounds` pattern) as well as the drops above.
    pub kills: Vec<(i32, i32, TileKill)>,
}

/// `Chest.IsLocked(Tile)` (`Chest.cs:297-312`): the locked chest frames тАФ
/// 21's six frameX bands, 467's `frameX / 36 == 13`. A null tile is locked
/// (the port's `Option` reads as locked at the call site).
fn chest_is_locked(t: &Tile) -> bool {
    if t.kind == 21 {
        let fx = i32::from(t.frame_x);
        return (72..=106).contains(&fx)
            || (144..=178).contains(&fx)
            || (828..=1006).contains(&fx)
            || (1296..=1330).contains(&fx)
            || (1368..=1402).contains(&fx)
            || (1440..=1474).contains(&fx);
    }
    if t.kind == 467 {
        return i32::from(t.frame_x) / 36 == 13;
    }
    false
}

/// `WorldGen.ReplaceTile_IsValidSolid` (`WorldGen.cs:63353-63364`): a
/// solid, non-solidTop tile тАФ ropes pass, everything else must NOT be
/// frame-important (`Main.tileFrameImportant` тАФ the port's boot-truth
/// static table, `tileobject::frame_important`).
fn is_valid_solid(kind: u16) -> bool {
    if td::TILE_SOLID.has(kind) && !td::TILE_SOLID_TOP.has(kind) {
        if !td::TILE_ROPE.has(kind) {
            return !crate::tileobject::frame_important(kind);
        }
        return true;
    }
    false
}

/// `WorldGen.WouldTileReplacementWork(attemptingToReplaceWith, x, y)`
/// (`WorldGen.cs:63315-63351`): the target-kind gates, the rope-neighbour
/// exceptions, then the five validity families' AND chain тАФ kept verbatim
/// incl. the C#'s bitwise `&` on bools (all operands side-effect free).
pub fn would_tile_replacement_work(world: &World, target: u16, x: i32, y: i32) -> bool {
    let Some(tile) = world.tile(x, y).copied() else {
        return false; // the C# null tile would throw; the reader gates InWorld
    };
    // `:63318-63321` тАФ TileID.Count = 754 (`TileID.cs:2143`).
    if usize::from(target) >= td::TILE_COUNT {
        return false;
    }
    // `:63322-63325` тАФ Conversion.Grass (2/23/199/109/477/492,
    // `TileID.cs:86`) + the ash grass 633.
    if matches!(target, 2 | 23 | 199 | 109 | 477 | 492 | 633) {
        return false;
    }
    // `:63326-63342` тАФ the rope exceptions: a track/platform/planter target
    // beside a matching neighbour converts a rope.
    if td::TILE_ROPE.has(tile.kind)
        && x >= 2
        && x < world.width - 2
        && y >= 2
        && y < world.height - 2
    {
        let left = world.tile(x - 1, y).copied();
        let right = world.tile(x + 1, y).copied();
        let beside = |pred: &dyn Fn(u16) -> bool| {
            left.is_some_and(|t| t.active() && pred(t.kind))
                || right.is_some_and(|t| t.active() && pred(t.kind))
        };
        if target == 314 && beside(&|k| k == 314) {
            return true;
        }
        if td::SET_PLATFORMS.has(target) && beside(&|k| td::SET_PLATFORMS.has(k)) {
            return true;
        }
        if target == 380 && beside(&|k| k == 380) {
            return true;
        }
    }
    // `:63343-63350` тАФ the validity chain.
    let flag = !is_valid_solid(target) || !is_valid_solid(tile.kind);
    let flag2 = !td::SET_TORCHES.has(target) || !td::SET_TORCHES.has(tile.kind);
    let flag3 = !td::SET_CAMPFIRES.has(target) || !td::SET_CAMPFIRES.has(tile.kind);
    let platform = !td::SET_PLATFORMS.has(target) || !td::SET_PLATFORMS.has(tile.kind);
    let solid_side = (!is_valid_solid(target) && !td::SET_PLATFORMS.has(target))
        || (!is_valid_solid(tile.kind) && !td::SET_PLATFORMS.has(tile.kind));
    let chest = !td::SET_BASIC_CHEST.has(target)
        || !td::SET_BASIC_CHEST.has(tile.kind)
        || chest_is_locked(&tile);
    let dresser = !td::SET_BASIC_DRESSER.has(target) || !td::SET_BASIC_DRESSER.has(tile.kind);
    !(platform & flag2 & flag3 & flag & solid_side & chest & dresser)
}

/// `WorldGen.IsTileReplaceable(x, y)` (`WorldGen.cs:62931-62978`): the
/// unbreakable-wall refusal and the tile-above gates (cactus 80 / fallen
/// log 488 / the PreventsTileReplaceIfOnTopOfIt set with the tree-trunk and
/// palm exceptions).
pub fn is_tile_replaceable(world: &World, x: i32, y: i32) -> bool {
    let Some(tile) = world.tile(x, y).copied() else {
        return false;
    };
    if y >= 1 {
        let Some(above) = world.tile(x, y - 1).copied() else {
            return false;
        };
        if tile.wall == WALL_UNBREAKABLE {
            return false; // `:62941-62944`
        }
        if above.active() {
            if above.kind == 80 || above.kind == 488 {
                return false; // `:62947-62954`
            }
            if td::SET_PREVENTS_TILE_REPLACE_IF_ON_TOP_OF_IT.has(above.kind)
                && tile.kind != above.kind
            {
                // `:62957-62964` тАФ the tree-trunk branch frames.
                if td::SET_IS_A_TREE_TRUNK.has(above.kind) {
                    let (fx, fy) = (i32::from(above.frame_x), i32::from(above.frame_y));
                    return (fx == 66 && (0..=44).contains(&fy))
                        || (fx == 88 && (66..=110).contains(&fy))
                        || fy >= 198;
                }
                // `:62965-62972` тАФ the palm's two refusal columns.
                if above.kind == 323 {
                    return !(above.frame_x == 66 || above.frame_x == 220);
                }
                return false;
            }
        }
    }
    true
}

/// `WorldGen.MoveReplaceTileAnchor(ref x, ref y, targetType, t)`
/// (`WorldGen.cs:63296-63313`): the CURRENT cell's object family moves the
/// anchor to its top-left (the `targetType` parameter is unread in the C#
/// body тАФ kept 1:1).
#[allow(unused_variables)]
fn move_replace_tile_anchor(x: &mut i32, y: &mut i32, target_type: u16, t: &Tile) {
    let (fx, fy) = (i32::from(t.frame_x), i32::from(t.frame_y));
    if td::SET_BASIC_CHEST.has(t.kind) {
        *x -= fx % 36 / 18;
        *y -= fy % 36 / 18;
    }
    if td::SET_BASIC_DRESSER.has(t.kind) {
        *x -= fx % 54 / 18;
        *y -= fy % 36 / 18;
    }
    if td::SET_CAMPFIRES.has(t.kind) {
        *x -= fx % 54 / 18;
        *y -= fy % 36 / 18;
    }
}

/// `Tile.ClearBlockPaintAndCoating` (`Tile.cs:904-909`): paint 0 + the
/// Glow bit off + the Echo bit off (the world's sparse extras byte).
fn clear_block_paint_and_coating(world: &mut World, x: i32, y: i32) {
    if let Some(t) = world.tile_mut(x, y) {
        t.set_paint(0);
        t.flags &= !crate::tile::FLAG_FULLBRIGHT;
    }
    world.set_invisible_block(x, y, false);
}

/// `WorldGen.ReplaceTile_DoActualReplacement_Area`
/// (`WorldGen.cs:63274-63294`): the chest 2x2 / dresser+campfire 3x2 grid
/// write (kind + style frames + paint clear per cell), then the
/// `SquareTileFrame` walk over every cell.
fn do_actual_replacement_area(
    world: &mut World,
    target: u16,
    style: i32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    frame_offset_x: i32,
    frame_offset_y: i32,
    rng: &mut UnifiedRandom,
) -> Vec<(i32, i32, TileKill)> {
    for i in 0..w {
        for j in 0..h {
            if let Some(t) = world.tile_mut(x + i, y + j) {
                t.kind = target;
                t.frame_x = (style * (w * 18) + i * 18 + frame_offset_x) as i16;
                t.frame_y = (j * 18 + frame_offset_y) as i16;
            }
            clear_block_paint_and_coating(world, x + i, y + j);
            touch(world, x + i, y + j);
        }
    }
    ensure_frame_important(world, target);
    let mut tail = Vec::with_capacity((w * h) as usize);
    for k in 0..w {
        for l in 0..h {
            // `SquareTileFrame(topLeftX + k, topLeftY + l)` per cell
            // (`:63291`): the full 3x3 `TileFrame` walk (the
            // `TileFrameImportant` Check* dispatch + the generic framing +
            // the `CheckTorch` kills), not the cosmetic-only helper.
            tail.push((
                x + k,
                y + l,
                crate::edit::square_tile_frame_record(world, x + k, y + l, rng),
            ));
        }
    }
    tail
}

/// `WorldGen.GetRainbowPaintIDForPosition(x, y, wiggly)`
/// (`WorldGen.cs:24732-24744`): the rainbow micro-seed's sand paint.
pub(super) fn rainbow_paint_id(x: i32, y: i32, wiggly: bool) -> u8 {
    let mut num = x;
    let mut num2 = y;
    if wiggly {
        // The C# `(int)(Math.Sin(...) * 10.0) - 5` тАФ the cast truncates the
        // product BEFORE the тИТ5; kept verbatim.
        num = x + (((y % 50) as f32 / 50.0 * std::f32::consts::TAU).sin() * 10.0) as i32 - 5;
        num2 = 0;
    }
    (13 + (num % 44 + num2 % 44) % 11) as u8
}

/// `WorldGen.ReplaceTile_DoActualReplacement_Single`
/// (`WorldGen.cs:63217-63257`): the extras clear, the kind swap, the
/// platform/planter/torch style rows, the paint clear, the slope/half
/// flatten (`CanPoundTile` gate + the platform→platform exemption), the
/// sand seed paints and the truncates-walls / tile reframes.
///
/// AUDIT 3 c3011 — the cell split: `(ox, oy)` is the ORIGINAL clicked
/// `tileSafely` cell the arm mutates (`:63220-63251`), `(ax, ay)` is the
/// moved anchor (`topLeftX`/`topLeftY`) passed to `CanPoundTile` (`:63231`),
/// `GetRainbowPaintIDForPosition` (`:63245`) and the `SquareWallFrame` /
/// `SquareTileFrame` tails (`:63254`/`:63256`).
fn do_actual_replacement_single(
    world: &mut World,
    target: u16,
    style: i32,
    ox: i32,
    oy: i32,
    ax: i32,
    ay: i32,
    chest_holds_items: impl Fn(i32, i32) -> bool + Copy,
    rainbow_sand: bool,
    tenth_anniversary_plain: bool,
    rng: &mut UnifiedRandom,
) -> (i32, i32, TileKill) {
    // `:63219` — `EliminateNaturalExtras` runs in `replace_tile_commit`
    // ahead of this call (the records collect into the plan there).
    let Some(old) = world.tile(ox, oy).copied() else {
        return (ax, ay, TileKill::default());
    };
    let old_kind = old.kind;
    if let Some(t) = world.tile_mut(ox, oy) {
        t.kind = target;
        // `:63222-63229` — the style rows.
        if td::SET_PLATFORMS.has(target) || target == 380 {
            t.frame_y = (style * 18) as i16;
        }
        if td::SET_TORCHES.has(target) {
            t.frame_y = (style * 22) as i16;
        }
    }
    clear_block_paint_and_coating(world, ox, oy);
    // `:63231-63240` — the flatten gate (`CanPoundTile(topLeftX, topLeftY)`).
    let mut flag = !can_pound_tile(world, ax, ay, false, chest_holds_items);
    if td::SET_PLATFORMS.has(old_kind) && td::SET_PLATFORMS.has(target) {
        flag = false;
    }
    if flag {
        if let Some(t) = world.tile_mut(ox, oy) {
            t.set_slope(0);
            t.flags &= !crate::tile::FLAG_HALF_BRICK;
        }
    }
    // `:63241-63251` — the sand paints. `RainbowSandAndBlackSandWalls` =
    // `Main.onlyShimmerOceanWorlds` (`SpecialSeedFeatures.cs:93`, the
    // drunk+tenth !remix !zenith !bees combo — `Main.cs:2674-2684`) and
    // `tenthAnniversaryWorld && !remix && !notTheBees && !dontStarve` ride
    // the caller's precomputed flags (the world's seed tables). The rainbow
    // colour reads the ANCHOR position (`GetRainbowPaintIDForPosition(
    // topLeftX, topLeftY, wiggly: true)`) and paints the clicked cell.
    if matches!(target, 53 | 396 | 397) {
        if rainbow_sand {
            let paint = rainbow_paint_id(ax, ay, true);
            if let Some(t) = world.tile_mut(ox, oy) {
                t.set_paint(paint);
            }
        } else if tenth_anniversary_plain {
            if let Some(t) = world.tile_mut(ox, oy) {
                t.set_paint(7);
            }
        }
    }
    touch(world, ox, oy);
    // `:63252-63255` — the truncates-walls membership change re-frames the
    // WALL square only (`SquareWallFrame(topLeftX, topLeftY)`, `:63254`; the
    // port's `reframe_walls_area` — no tile pass).
    if td::SET_TRUNCATES_WALLS.has(target) != td::SET_TRUNCATES_WALLS.has(old_kind) {
        framing::reframe_walls_area(world, ax, ay, 1, true);
    }
    // `:63256` — `SquareTileFrame(topLeftX, topLeftY)`: the full 3x3
    // `TileFrame` walk anchored on the moved top-left (the
    // `TileFrameImportant` Check* dispatch, the generic framing and the
    // `CheckTorch` kills), returned to the caller.
    let tail = crate::edit::square_tile_frame_record(world, ax, ay, rng);
    (ax, ay, tail)
}

/// `WorldGen.ReplaceTile(x, y, targetType, targetStyle)`
/// (`WorldGen.cs:63167-63189`) — the world-state half, split into the
/// gate/anchor phase ([`replace_tile_prepare`]) and the write phase
/// ([`replace_tile_commit`]) so the caller can run the C# tails (dust тЖТ
/// sound тЖТ drops тЖТ fossil тЖТ rigged-switch) between them in the source
/// order; the tails all read the pre-swap `tileSafely` the plan carries.
/// The one-call form runs both phases back-to-back (no tails тАФ the
/// worldgen/liquid callers' shape).
///
/// `chest_holds_items` is the `CanPoundTile` chest scan (the app injects
/// its store; sources without one pass `|_, _| false`), `rainbow_sand` /
/// `tenth_anniversary_plain` are the seed-flag reads (see
/// [`do_actual_replacement_single`]).
pub fn replace_tile_prepare(
    world: &World,
    x: i32,
    y: i32,
    target: u16,
) -> Option<ReplaceOutcome> {
    let old = world.tile(x, y).copied()?;
    if !would_tile_replacement_work(world, target, x, y) {
        return None; // `:63170-63173`
    }
    if !is_tile_replaceable(world, x, y) {
        return None; // `:63174-63177`
    }
    let (mut ax, mut ay) = (x, y);
    move_replace_tile_anchor(&mut ax, &mut ay, target, &old);
    Some(ReplaceOutcome {
        x: ax,
        y: ay,
        origin_x: x,
        origin_y: y,
        old,
        drops: Vec::new(),
        kills: Vec::new(),
    })
}

/// The write phase — `ReplaceTile_DoActualReplacement`
/// (`WorldGen.cs:63191-63215`) over a prepared plan. The rigged-chest
/// `HitSwitch` + `SendData(59)` (`:63195-63198`) is app-side: the caller
/// probes `IsChestRigged(plan.x, plan.y)` BEFORE this call (the frame
/// check reads the OLD tiles). The `EliminateNaturalExtras` kills'
/// object drops collect into `plan.drops` — the C# `KillTile` there drops
/// on the host (`KillTile_DropItems` under `netMode != 1`, `:64489-64492`),
/// and `net_apply`'s host arm resolves the records. The `SquareTileFrame`
/// tail's Check*/torch kills (`:63256`/`:63291`) also ride `plan.kills`
/// (complete `TileKill` records) for the caller to resolve.
pub fn replace_tile_commit(
    world: &mut World,
    plan: &mut ReplaceOutcome,
    target: u16,
    style: i32,
    chest_holds_items: impl Fn(i32, i32) -> bool + Copy,
    rainbow_sand: bool,
    tenth_anniversary_plain: bool,
    rng: &mut UnifiedRandom,
) {
    let (ax, ay) = (plan.x, plan.y);
    if td::SET_BASIC_CHEST.has(target) {
        let tail = do_actual_replacement_area(world, target, style, ax, ay, 2, 2, 0, 0, rng);
        plan.kills.extend(tail);
    } else if td::SET_BASIC_DRESSER.has(target) {
        let tail = do_actual_replacement_area(world, target, style, ax, ay, 3, 2, 0, 0, rng);
        plan.kills.extend(tail);
    } else if td::SET_CAMPFIRES.has(target) {
        let offset_y = if plan.old.frame_y >= 36 { 36 } else { 0 };
        let tail = do_actual_replacement_area(world, target, style, ax, ay, 3, 2, 0, offset_y, rng);
        plan.kills.extend(tail);
    } else {
        // The extras clear runs FIRST inside `_Single` (`:63219`). The C#
        // `KillTile(x, y-1)` / `KillTile(x, y+1)` are FULL kills: with
        // `netMode != 1` they run `KillTile_DropItems` (`:64489-64492`), so
        // the object-drop records collect into `plan.drops` for the app's
        // host-side `spawn_object_drops` resolution, and the kills themselves
        // ride `plan.kills` so the caller replays their cue tables.
        let kills = eliminate_natural_extras_kills(world, ax, ay, rng);
        for (_, _, kill) in &kills {
            plan.drops.extend(kill.object_drops.iter().copied());
        }
        plan.kills.extend(kills);
        let tail = do_actual_replacement_single(
            world,
            target,
            style,
            plan.origin_x,
            plan.origin_y,
            ax,
            ay,
            chest_holds_items,
            rainbow_sand,
            tenth_anniversary_plain,
            rng,
        );
        plan.kills.push(tail);
    }
}

/// The write phase of [`replace_tile_commit`] with
/// `ReplaceTile_EliminateNaturalExtras` already run by the caller: the net-17
/// reader replays each extra `KillTile(x, y±1)` in full `KillTile` order
/// (cue -> dust -> bait -> drops -> clear/reframe, `WorldGen.cs:63263-63270`,
/// `:64186`/`:64328-64332`/`:64489-64493`) BEFORE this target write
/// (`:63220-63221`), so the extras cannot be folded into the commit. The
/// single arm performs `do_actual_replacement_single` without the extras
/// clear; the chest/dresser/campfire area arms never kill extras (the C#
/// `_Area` branch, `:63274-63294`) and are unchanged. The `SquareTileFrame`
/// tail's Check*/torch kills ride `plan.kills` (complete `TileKill`
/// records) so the caller resolves their drops.
pub fn replace_tile_commit_write(
    world: &mut World,
    plan: &mut ReplaceOutcome,
    target: u16,
    style: i32,
    chest_holds_items: impl Fn(i32, i32) -> bool + Copy,
    rainbow_sand: bool,
    tenth_anniversary_plain: bool,
    rng: &mut UnifiedRandom,
) {
    let (ax, ay) = (plan.x, plan.y);
    if td::SET_BASIC_CHEST.has(target) {
        let tail = do_actual_replacement_area(world, target, style, ax, ay, 2, 2, 0, 0, rng);
        plan.kills.extend(tail);
    } else if td::SET_BASIC_DRESSER.has(target) {
        let tail = do_actual_replacement_area(world, target, style, ax, ay, 3, 2, 0, 0, rng);
        plan.kills.extend(tail);
    } else if td::SET_CAMPFIRES.has(target) {
        let offset_y = if plan.old.frame_y >= 36 { 36 } else { 0 };
        let tail = do_actual_replacement_area(world, target, style, ax, ay, 3, 2, 0, offset_y, rng);
        plan.kills.extend(tail);
    } else {
        let tail = do_actual_replacement_single(
            world,
            target,
            style,
            plan.origin_x,
            plan.origin_y,
            ax,
            ay,
            chest_holds_items,
            rainbow_sand,
            tenth_anniversary_plain,
            rng,
        );
        plan.kills.push(tail);
    }
}

/// The one-call form: prepare + commit, no tails (the dust/sound/drop/
/// fossil/rigged seams run only through the split phases' caller).
pub fn replace_tile(
    world: &mut World,
    x: i32,
    y: i32,
    target: u16,
    style: i32,
    chest_holds_items: impl Fn(i32, i32) -> bool + Copy,
    rainbow_sand: bool,
    tenth_anniversary_plain: bool,
    rng: &mut UnifiedRandom,
) -> Option<ReplaceOutcome> {
    let mut plan = replace_tile_prepare(world, x, y, target)?;
    replace_tile_commit(
        world,
        &mut plan,
        target,
        style,
        chest_holds_items,
        rainbow_sand,
        tenth_anniversary_plain,
        rng,
    );
    Some(plan)
}

/// The result of a successful `ReplaceTile`: the anchor the write landed
/// on, the OLD cell (the dust/drops read it тАФ the C# `tileSafely` is a
/// LIVE reference, so its dust/drops see the pre-replacement state; the
/// port snapshots), and the natural-extras kills the replacement caused.
pub struct Replaced {
    pub anchor_x: i32,
    pub anchor_y: i32,
    pub old: Tile,
    /// `ReplaceTile_EliminateNaturalExtras`' `KillTile` results (the
    /// above/below vine-adjacent cells) тАФ the app resolves their drops.
    pub extras_kills: Vec<(i32, i32, TileKill)>,
    /// `SquareTileFrame` tail's Check*/torch kills (`WorldGen.cs:63256`),
    /// in visited-cell order: complete `TileKill` records the app resolves
    /// like the extras above.
    pub tail_kills: Vec<(i32, i32, TileKill)>,
}

/// `WorldGen.MoveReplaceTileAnchor` (`WorldGen.cs:63296-63313`): the
/// chest/dresser/campfire anchor walk-back from the clicked cell.
pub fn move_replace_anchor(world: &World, x: i32, y: i32) -> (i32, i32) {
    let (mut x, mut y) = (x, y);
    if let Some(t) = world.tile(x, y) {
        // One implementation of `WorldGen.MoveReplaceTileAnchor`
        // (`WorldGen.cs:63296-63313`); `targetType` is unread there.
        move_replace_tile_anchor(&mut x, &mut y, t.kind, t);
    }
    (x, y)
}

/// `WorldGen.ReplaceTile` (`WorldGen.cs:63167-63189`) minus the
/// kill-effects: the two validity gates, the anchor move, then the
/// replacement write. The caller runs the dust (`KillTile_GetTileDustAmount`
/// + `KillTile_MakeTileDust`), the sounds (`KillTile_PlaySounds`), the drops
/// (`KillTile_DropItems(includeLargeObjectDrops: true)`) and the fossil
/// shatter BETWEEN the gates and the write — the C# order (`:63179-63187`);
/// the port splits the write out so the app can keep that order with its
/// item/dust pools. `chest_holds` feeds `CanPoundTile`'s refusal.
pub fn replace_tile_write(
    world: &mut World,
    x: i32,
    y: i32,
    target: u16,
    style: i32,
    chest_holds: impl Fn(i32, i32) -> bool + Copy,
    rng: &mut UnifiedRandom,
) -> Option<Replaced> {
    let old = world.tile(x, y).copied()?;
    if !would_tile_replacement_work(world, target, x, y) {
        return None;
    }
    if !is_tile_replaceable(world, x, y) {
        return None;
    }
    let (ax, ay) = move_replace_anchor(world, x, y);
    let tail_kills = if td::SET_BASIC_CHEST.has(target) {
        // `:63195-63198` — the rigged-chest trip is app-side (the wiring
        // pool lives there); the caller checks `is_rigged` BEFORE this
        // write (the C# trips on the OLD tile).
        replace_area(world, target, style, ax, ay, 2, 2, 0, 0, rng)
    } else if td::SET_BASIC_DRESSER.has(target) {
        replace_area(world, target, style, ax, ay, 3, 2, 0, 0, rng)
    } else if td::SET_CAMPFIRES.has(target) {
        let off_y = if old.frame_y >= 36 { 36 } else { 0 };
        replace_area(world, target, style, ax, ay, 3, 2, 0, off_y, rng)
    } else {
        // `ReplaceTile_EliminateNaturalExtras` runs at the HEAD of the
        // single arm (`WorldGen.cs:63219`), BEFORE the kind write — the
        // kills' cascades see the OLD cell still standing. The chest/
        // dresser/campfire area writes never call it.
        let extras_kills = eliminate_natural_extras_kills(world, ax, ay, rng);
        let tail = replace_single(world, target, style, x, y, ax, ay, chest_holds, rng);
        return Some(Replaced {
            anchor_x: ax,
            anchor_y: ay,
            old,
            extras_kills,
            tail_kills: vec![tail],
        });
    };
    Some(Replaced {
        anchor_x: ax,
        anchor_y: ay,
        old,
        extras_kills: Vec::new(),
        tail_kills,
    })
}

/// `ReplaceTile_EliminateNaturalExtras`' per-side gate
/// (`WorldGen.cs:63263`/`:63267`): `dy` is -1 (the cell above) or 1 (the
/// cell below). True when `(x, y + dy)` is an active natural-extra tile the
/// replacement kills; reads the world only. `x < 2 || x >= width - 2 ||
/// y < 2 || y >= height - 2` is `InWorld(x, y, 2)` (`:63261`).
pub fn natural_extra_qualifies(world: &World, x: i32, y: i32, dy: i32) -> bool {
    if x < 2 || x >= world.width - 2 || y < 2 || y >= world.height - 2 {
        return false;
    }
    let Some(t) = world.tile(x, y + dy) else {
        return false;
    };
    if !t.active() {
        return false;
    }
    match dy {
        -1 => {
            td::SET_REPLACE_TILE_BREAK_UP.has(t.kind)
                || (t.kind == 165 && matches!(t.frame_y, 36 | 54 | 90))
        }
        1 => {
            td::SET_REPLACE_TILE_BREAK_DOWN.has(t.kind)
                || (t.kind == 165 && matches!(t.frame_y, 0 | 18 | 72))
        }
        _ => false,
    }
}

/// One side of `ReplaceTile_EliminateNaturalExtras`
/// (`WorldGen.cs:63263-63270`): the C# `KillTile(x, y + dy)` (`:63265` above,
/// `:63269` below). `None` when the side does not qualify (no kill ran).
pub fn eliminate_natural_extra(
    world: &mut World,
    x: i32,
    y: i32,
    dy: i32,
    rng: &mut UnifiedRandom,
) -> Option<(i32, i32, TileKill)> {
    if !natural_extra_qualifies(world, x, y, dy) {
        return None;
    }
    kill_tile(world, x, y + dy, false, rng).map(|k| (x, y + dy, k))
}

/// `WorldGen.ReplaceTile_EliminateNaturalExtras`
/// (`WorldGen.cs:63259-63272`): the vine-adjacent cells above/below die
/// when the replacement lands (the `ReplaceTileBreakUp`/`BreakDown` sets +
/// the stalactite/stalagmite 165 frame rows). The kills are plain
/// `KillTile(x, y┬▒1)` тАФ the full cascade + sounds + drops, app-resolved
/// through `Replaced::extras_kills`.
fn eliminate_natural_extras_kills(
    world: &mut World,
    x: i32,
    y: i32,
    rng: &mut UnifiedRandom,
) -> Vec<(i32, i32, TileKill)> {
    let mut kills = Vec::new();
    if let Some(k) = eliminate_natural_extra(world, x, y, -1, rng) {
        kills.push(k);
    }
    if let Some(k) = eliminate_natural_extra(world, x, y, 1, rng) {
        kills.push(k);
    }
    kills
}

/// `WorldGen.ReplaceTile_DoActualReplacement_Area`
/// (`WorldGen.cs:63274-63294`): the thin entry the `replace_tile_write` caller
/// uses; the single implementation lives in `do_actual_replacement_area`.
fn replace_area(
    world: &mut World,
    target: u16,
    style: i32,
    ax: i32,
    ay: i32,
    w: i32,
    h: i32,
    off_x: i32,
    off_y: i32,
    rng: &mut UnifiedRandom,
) -> Vec<(i32, i32, TileKill)> {
    // One implementation of `WorldGen.ReplaceTile_DoActualReplacement_Area`
    // (`WorldGen.cs:63274-63294`): the tail is the full `SquareTileFrame`
    // walk over the cells (`:63291`), never `SquareWallFrame`.
    do_actual_replacement_area(world, target, style, ax, ay, w, h, off_x, off_y, rng)
}

/// `WorldGen.ReplaceTile_DoActualReplacement_Single`
/// (`WorldGen.cs:63217-63257`). `(ox, oy)` is the original clicked cell
/// (`tileSafely`), `(ax, ay)` the moved anchor (see
/// [`do_actual_replacement_single`]).
fn replace_single(
    world: &mut World,
    target: u16,
    style: i32,
    ox: i32,
    oy: i32,
    ax: i32,
    ay: i32,
    chest_holds: impl Fn(i32, i32) -> bool + Copy,
    rng: &mut UnifiedRandom,
) -> (i32, i32, TileKill) {
    // One implementation of `WorldGen.ReplaceTile_DoActualReplacement_Single`
    // (`WorldGen.cs:63217-63257`); `ReplaceTile_EliminateNaturalExtras`
    // (`:63219`) already ran in the caller (before the write) in both API
    // shapes. The sand-paint seed flags are the same reads `net_apply.rs`
    // hands the split path, so both callers agree.
    let seeds = world.seeds;
    let rainbow_sand = seeds.contains(crate::seeds::SeedFlags::DRUNK)
        && seeds.contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY)
        && !seeds.contains(crate::seeds::SeedFlags::REMIX)
        && !seeds.contains(crate::seeds::SeedFlags::ZENITH)
        && !seeds.contains(crate::seeds::SeedFlags::NOT_THE_BEES);
    let tenth_anniversary_plain = seeds.contains(crate::seeds::SeedFlags::TENTH_ANNIVERSARY)
        && !seeds.contains(crate::seeds::SeedFlags::REMIX)
        && !seeds.contains(crate::seeds::SeedFlags::NOT_THE_BEES)
        && !seeds.contains(crate::seeds::SeedFlags::DONT_STARVE);
    do_actual_replacement_single(
        world,
        target,
        style,
        ox,
        oy,
        ax,
        ay,
        chest_holds,
        rainbow_sand,
        tenth_anniversary_plain,
        rng,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::FLAG_ACTIVE;

    fn world() -> World {
        let mut w = World::new("t".into(), 40, 40);
        w.frame_important = vec![false; td::TILE_COUNT];
        for x in 0..40 {
            let i = w.index(x, 20);
            w.tiles[i] = Tile {
                kind: 1,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
        }
        w
    }

    /// A stoneтЖТdirt swap lands: the kind writes, the paint clears, the
    /// anchor stays (`WorldGen.cs:63217-63256`).
    #[test]
    fn w4_g80_the_single_replacement_writes_the_kind_and_clears_paint() {
        let mut w = world();
        let i = w.index(10, 19);
        w.tiles[i] = Tile {
            kind: 1,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        w.tiles[i].set_paint(5);
        let mut rng = UnifiedRandom::new(0);
        let r = replace_tile_write(&mut w, 10, 19, 0, 0, |_, _| false, &mut rng).unwrap();
        assert_eq!((r.anchor_x, r.anchor_y), (10, 19));
        assert_eq!(r.old.kind, 1);
        let t = w.tile(10, 19).unwrap();
        assert_eq!(t.kind, 0);
        assert_eq!(t.paint(), 0, "the paint cleared");
    }

    /// The grass family never replaces (`WorldGen.cs:63322-63325`); the
    /// same-kind solid pair does.
    #[test]
    fn w4_g80_the_grass_target_refuses_and_the_solid_pair_works() {
        let w = world();
        assert!(!would_tile_replacement_work(&w, 2, 10, 19), "grass 2");
        assert!(!would_tile_replacement_work(&w, 633, 10, 19), "ash grass");
        assert!(would_tile_replacement_work(&w, 0, 10, 19), "dirt over stone");
        assert!(!would_tile_replacement_work(&w, 14, 10, 19), "a table");
    }

    /// The chest anchor walk-back (`WorldGen.cs:63298-63302`): the clicked
    /// bottom-right cell of a 2├Ч2 chest moves to the top-left.
    #[test]
    fn w4_g80_the_chest_anchor_walks_back() {
        let mut w = world();
        let i = w.index(11, 19);
        w.tiles[i] = Tile {
            kind: 21,
            frame_x: 18,
            frame_y: 18,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        assert_eq!(move_replace_anchor(&w, 11, 19), (10, 18));
    }

    /// The locked chest refuses the swap (`WorldGen.cs:63348`'s
    /// `Chest.IsLocked` term тАФ the gold chest frameX 72..106).
    #[test]
    fn w4_g80_the_locked_chest_refuses() {
        let mut w = world();
        for (kind, fx) in [(21u16, 72i16), (467, 13 * 36)] {
            let i = w.index(10, 19);
            w.tiles[i] = Tile {
                kind,
                frame_x: fx,
                ..Default::default()
            };
            w.tiles[i].flags |= FLAG_ACTIVE;
            assert!(
                !would_tile_replacement_work(&w, 21, 10, 19),
                "locked {kind} refuses"
            );
        }
    }

    /// The cactus above forbids the replacement; the tree-trunk window
    /// allows it (`WorldGen.cs:62947-62964`).
    #[test]
    fn w4_g80_the_above_cell_gates() {
        let mut w = world();
        let i = w.index(10, 18);
        w.tiles[i] = Tile {
            kind: 80,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        assert!(!is_tile_replaceable(&w, 10, 19), "the cactus above");
        w.tiles[i].kind = 5;
        w.tiles[i].frame_x = 66;
        w.tiles[i].frame_y = 22;
        assert!(is_tile_replaceable(&w, 10, 19), "the trunk window");
        w.tiles[i].frame_y = 132;
        assert!(!is_tile_replaceable(&w, 10, 19), "outside the window");
    }

    /// The top row skips the above-cell checks and passes
    /// (`WorldGen.cs:62931`/`:62978` тАФ the guard falls through to true).
    #[test]
    fn w4_g80_the_top_row_replacement_is_replaceable() {
        let w = world();
        assert!(is_tile_replaceable(&w, 10, 0), "y < 1 falls through");
    }

    /// The platform-pair keeps its slope (`WorldGen.cs:63232-63235`); a
    /// solidтЖТplatform swap flattens (CanPoundTile refuses the mechanism
    /// kinds only тАФ a plain platform pounds).
    #[test]
    fn w4_g80_the_platform_pair_keeps_the_slope() {
        let mut w = world();
        // `Main.tileFrameImportant[19] = true` (`Main.cs:7654`): the real
        // global table marks platforms frame-important, so the trailing
        // `SquareTileFrame` leaves their frames alone (a plain block would be
        // re-derived by the cosmetic pass). The blank fixture sets the bit.
        w.frame_important[19] = true;
        let i = w.index(10, 19);
        w.tiles[i] = Tile {
            kind: 19,
            frame_y: 0,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        w.tiles[i].set_slope(1);
        let mut rng = UnifiedRandom::new(0);
        let _ = replace_tile_write(&mut w, 10, 19, 19, 1, |_, _| false, &mut rng).unwrap();
        let t = w.tile(10, 19).unwrap();
        assert_eq!(t.slope(), 1, "the platform pair keeps the slope");
        assert_eq!(t.frame_y, 18, "the style frame wrote");
    }

    /// AUDIT 3 c3011 — `WorldGen.ReplaceTile_DoActualReplacement_Single`
    /// (`WorldGen.cs:63217-63257`): the single arm mutates the ORIGINAL
    /// clicked cell `tileSafely` (`:63169`), while `CanPoundTile(topLeftX,
    /// topLeftY)` (`:63231`), `SquareWallFrame(topLeftX, topLeftY)` (`:63254`)
    /// and `SquareTileFrame(topLeftX, topLeftY)` (`:63256`) read the moved
    /// anchor. A 3×2 dresser clicked on its bottom-right cell (12, 19)
    /// (`frameX 36, frameY 18` → anchor (10, 18), `MoveReplaceTileAnchor`
    /// `:63296-63313`): only the clicked cell takes the new kind, the anchor
    /// cell is untouched, and the framing rings centre on the anchor.
    #[test]
    fn c3011_single_replacement_mutates_the_clicked_cell_and_frames_the_anchor() {
        let mut w = world();
        // Anchor (10, 18): a planter box 380 — a mechanism kind that
        // `CanPoundTile` refuses (`WorldGen.cs:82218-82229`), so the flatten
        // gate fires; it also carries the wall whose 3×3 ring is reframed.
        let ai = w.index(10, 18);
        w.tiles[ai] = Tile {
            kind: 380,
            ..Default::default()
        };
        w.tiles[ai].flags |= FLAG_ACTIVE;
        w.tiles[ai].wall = 4;
        // The clicked cell (12, 19): the old dresser cell, with slope +
        // half-brick to observe the flatten.
        let oi = w.index(12, 19);
        w.tiles[oi] = Tile {
            kind: 88,
            frame_x: 36,
            frame_y: 18,
            ..Default::default()
        };
        w.tiles[oi].flags |= FLAG_ACTIVE | crate::tile::FLAG_HALF_BRICK;
        w.tiles[oi].set_slope(1);
        // Anchor-ring cell (9, 19): stale frames, non-frame-important; only
        // the anchor-centred SquareTileFrame visits it.
        let ri = w.index(9, 19);
        w.tiles[ri] = Tile {
            kind: 1,
            frame_x: 999,
            frame_y: 999,
            ..Default::default()
        };
        w.tiles[ri].flags |= FLAG_ACTIVE;
        // Anchor-ring cell (9, 18): wall-less painted wall; the anchor-centred
        // SquareWallFrame's Framing.WallFrame head clears it (`Framing.cs:328-342`).
        w.set_wall_paint(9, 18, 9);
        // Target 54 (`TruncatesWalls`, `TileID.cs:365`) flips the wall-frame
        // gate against the old 88.
        let mut rng = UnifiedRandom::new(0);
        do_actual_replacement_single(
            &mut w,
            54,
            0,
            12,
            19,
            10,
            18,
            |_, _| false,
            false,
            false,
            &mut rng,
        );
        // The clicked cell took the new kind; the anchor cell is untouched.
        let o = *w.tile(12, 19).unwrap();
        assert_eq!(o.kind, 54, "the clicked tileSafely cell is the mutated one");
        assert_eq!(
            w.tile(10, 18).unwrap().kind,
            380,
            "the anchor cell keeps its tile"
        );
        // CanPoundTile(anchor) refused (kind 380), so the flatten fired on
        // the clicked cell.
        assert_eq!(o.slope(), 0, "anchor CanPoundTile refusal flattens");
        assert!(!o.half_brick(), "half-brick flattened");
        // The anchor-centred tile/wall reframes ran: (9, 19) was re-framed
        // and the wall-less wall paint at (9, 18) was cleared.
        assert_ne!(
            w.tile(9, 19).unwrap().frame_x,
            999,
            "SquareTileFrame(anchor) re-framed the ring cell"
        );
        assert_eq!(w.wall_paint(9, 18), 0, "SquareWallFrame(anchor) cleared it");
    }

    /// c27853 — the `SquareTileFrame` tail (`WorldGen.cs:63256`) is the full
    /// 3x3 `TileFrame` walk, not the cosmetic-only reframe: a support-less
    /// torch in the ring is killed by `CheckTorch` (`:87772`) and its kill
    /// record rides `tail_kills` so the torch drops its item.
    #[test]
    fn c27853_the_tail_square_tile_frame_reports_the_torch_kill() {
        let mut w = world();
        // Unsupported torch at (9, 18): no wall, no solid neighbour.
        let ti = w.index(9, 18);
        w.tiles[ti] = Tile {
            kind: 4,
            ..Default::default()
        };
        w.tiles[ti].flags |= FLAG_ACTIVE;
        let i = w.index(10, 19);
        w.tiles[i] = Tile {
            kind: 1,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        let mut rng = UnifiedRandom::new(0);
        let r = replace_tile_write(&mut w, 10, 19, 0, 0, |_, _| false, &mut rng).unwrap();
        assert!(
            !w.tile(9, 18).is_some_and(|t| t.active()),
            "the unsupported torch was removed by the tail walk"
        );
        assert!(
            r.tail_kills.iter().any(|(_, _, kill)| kill
                .cell_kills
                .iter()
                .any(|c| c.x == 9 && c.y == 18 && c.kind == 4)),
            "the CheckTorch kill rides tail_kills: {:?}",
            r.tail_kills
        );
    }
}
