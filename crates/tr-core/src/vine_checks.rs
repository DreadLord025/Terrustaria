//! The vine lifecycle checks that feed the draw frames (W4-g83): the C#
//! `WorldGen.TileFrame` non-solid arm runs `CheckVines` on every `IsVine`
//! cell (`WorldGen.cs:82884-82887`), and `TileFrameImportant`'s case 549 runs
//! `CheckUnderwaterPlant` (`:86483-86485`). Both decide the cell's TYPE and
//! FRAME — the inputs the vine draw passes (`render::vines`) read — so they
//! are the draw residuals' framing half.
//!
//! * [`check_vines`] (`WorldGen.cs:86369-86471`): the type-conversion ladder
//!   — a vine hanging under a foreign grass converts to that grass's vine
//!   (the glowing-mushroom 70/528 → 528 arm included), and a vine with no
//!   valid support dies. Returns `false` when the cell changed (converted or
//!   killed), exactly like the C# (`TileFrame` then skips the cosmetic
//!   framing, `:82884-82887`).
//! * [`can_underwater_plant_grow_here`] (`WorldGen.cs:59133-59168`) +
//!   [`check_underwater_plant`] (`:59170-59219`): the seaweed (549) validity
//!   + the TIP-FRAME variants — `frameX` column 0 (lone), 1-7 (a 549 above)
//!   or 7-12 (a 549 below), re-rolled with `genRand.Next(1,8)` / `Next(7,13)`
//!   when the column disagrees with the neighbours. These columns are the
//!   rising strip's per-segment source frames (`DrawRisingVineStrip`
//!   `TileDrawing.cs:9173`).
//!
//! WIRED (W4-g83 wire phase 2): both checks ride
//! `edit/kill.rs::square_tile_frame`'s dispatch — `check_underwater_plant` as
//! the case-549 arm (before the tree arms, the frame-important dispatch
//! precedes the non-solid arm) and `check_vines` as the non-solid `IsVine`
//! arm after the cactus-80 arm (`docs/research/123-vine-wire-contract.md` §2,
//! the uncontested seam — d102/d106/g42/d109/d110/g48 all carry empty
//! `edit/kill.rs` diffs). The rng is THREADED: every entry
//! (`kill_tile`/`square_tile_frame_*`) takes the caller's ACTIVE `genRand`
//! stream — the growth tick's `UpdateWorldGen` when reached via a vine write,
//! the edit stream via a player edit — never `world.frame_rng` (the
//! variant-reset stream stays separate).
//!
//! Deviations: the `Main.netMode == 2` `NetMessage.SendData`/`SendTileSquare`
//! sides are MP scope (the port's single-player growth never sends); the
//! `SquareTileFrame` re-frame rides [`crate::edit::square_tile_frame_default`]
//! (the C# `WorldGen.SquareTileFrame(i, j)` default `resetFrame: true`) on the
//! SAME threaded stream; the full-frame pass (`framing.rs::frame_world`)
//! stays cosmetic-only — the C# `FrameEverything` runs the checks per cell,
//! the port's documented approximation (ANALYSIS, contract §2).

use crate::edit::{CellKillEvent, TileKill};
use crate::tiledata as td;
use crate::unified_random::UnifiedRandom;
use crate::world::World;

/// `WorldGen.InWorld(x, y, fluff)` (`WorldGen.cs`, the `int` overload): the
/// `fluff`-tile border guard.
#[inline]
fn in_world(world: &World, x: i32, y: i32, fluff: i32) -> bool {
    x >= fluff && x < world.width - fluff && y >= fluff && y < world.height - fluff
}

/// `Framing.GetTileSafely(x, y)` (`Framing.cs:426-439`): an out-of-world or
/// null cell reads as a fresh inactive `Tile` (kind 0, no liquid). The port's
/// bounded world returns `None` for those, so the readers below default to
/// the same empty shape.
#[inline]
fn safe_kind(world: &World, x: i32, y: i32) -> u16 {
    world.tile(x, y).map(|t| t.kind).unwrap_or(0)
}

/// `WorldGen.CheckVines` (`WorldGen.cs:86369-86471`): the vine type-conversion
/// ladder + the support kill. `i, j` is the vine cell, `kind` its type.
/// Returns `true` when the cell is unchanged (the C# `TileFrame` then runs
/// the cosmetic framing), `false` when it converted or died (`:82884-82887`
/// skips the framing on `false`).
///
/// The ladder reads the cell ABOVE (`j - 1`): its `nactive && !bottomSlope`
/// type (`num`, `-1` when absent). The eight family flags map that type to
/// the family vine (`num6`), in the C#'s LAST-write-wins order (`:86394-86425`
/// — ash, mushroom, hallow, jungle, corrupt, crimson, plain, flower). A
/// mismatch converts the cell (`tileCache.type = num6` + `SquareTileFrame`,
/// `:86426-86431`); otherwise the per-type support gates (`:86432-86464`)
/// kill a vine whose support is wrong (`KillTile`, `:86465-86469`).
///
/// `rng` is the caller's ACTIVE `genRand` stream (contract §2): `CheckVines`
/// itself draws nothing, but its conversion `SquareTileFrame` and support
/// `KillTile` re-enter the framing dispatch, whose case-549 arm may re-roll
/// a neighbouring seaweed tip on the same stream.
///
/// This wrapper discards the nested records (a19-V1-01); [`check_vines_record`]
/// returns them for the cascade's accumulator.
pub fn check_vines(
    world: &mut World,
    i: i32,
    j: i32,
    kind: u16,
    rng: &mut UnifiedRandom,
) -> bool {
    check_vines_record(world, i, j, kind, rng).0
}

/// [`check_vines`] returning the nested `KillTile` / `SquareTileFrame` records
/// alongside the unchanged/convert-die flag so the caller can fold them into
/// its `TileKill` accumulator (a19-V1-01): the C# has no accumulator —
/// `KillTile(i, j)` (`WorldGen.cs:86467`) and `SquareTileFrame(i, j)`
/// (`:86429`) spawn their drop/dust/sound inline, so the port must surface
/// them to the app. The kill arm records the killed cell as a
/// [`CellKillEvent`] (`!survived` only), exactly like `kill_plan_cells`
/// (`edit/kill.rs`).
pub fn check_vines_record(
    world: &mut World,
    i: i32,
    j: i32,
    kind: u16,
    rng: &mut UnifiedRandom,
) -> (bool, Vec<TileKill>) {
    let mut records = Vec::new();
    // `Tile tile = Main.tile[i, j - 1]; if (tile == null) return true;`
    // (`:86371-86375`). The port's out-of-world read is `None`.
    let Some(above) = world.tile(i, j - 1) else {
        return (true, records);
    };
    // `num = -1; if (tile.nactive() && !tile.bottomSlope()) num = tile.type;`
    // (`:86376-86380`). `nactive` = active && !inactive.
    let num: i32 = if above.active() && !above.inactive() && !above.bottom_slope() {
        above.kind as i32
    } else {
        -1
    };
    // `if (type == num) return true;` (`:86381-86384`).
    if kind as i32 == num {
        return (true, records);
    }
    // The eight family flags (`:86385-86392`).
    let jungle = num == 60 || num == 226 || num == 62;
    let hallow = num == 109 || num == 115 || num == 492;
    let corrupt = num == 23 || num == 636 || num == 661;
    let crimson = num == 199 || num == 205 || num == 662;
    let plain = num == 2 || num == 52 || num == 477;
    let flower = num == 382;
    let mushroom = num == 70 || num == 528;
    let ash = num == 633 || num == 638;
    // `num6` — the LAST-write-wins ladder (`:86393-86425`), in source order.
    let mut num6: u16 = 0;
    if ash {
        num6 = 638;
    }
    if mushroom {
        num6 = 528;
    }
    if hallow {
        num6 = 115;
    }
    if jungle {
        num6 = 62;
    }
    if corrupt {
        num6 = 636;
    }
    if crimson {
        num6 = 205;
    }
    if plain && kind != 382 {
        num6 = 52;
    }
    if flower {
        num6 = 382;
    }
    // `if (num6 != 0 && num6 != type) { tileCache.type = num6;
    // SquareTileFrame(i, j); return false; }` (`:86426-86431`).
    if num6 != 0 && num6 != kind {
        if let Some(t) = world.tile_mut(i, j) {
            t.kind = num6;
        }
        records.push(crate::edit::square_tile_frame_record(world, i, j, rng));
        return (false, records);
    }
    // The support kill gates (`:86432-86464`). `flag5` starts false; each
    // arm ORs in (the C# writes `flag5 = true` unconditionally per arm).
    let mut kill = num == -1;
    if (kind == 52 || kind == 382) && num != 2 && num != 477 && num != 192 {
        kill = true;
    }
    if kind == 62 && num != 60 && num != 384 && num != 226 {
        kill = true;
    }
    if kind == 115 && num != 109 && num != 492 {
        kill = true;
    }
    if kind == 528 && num != 70 {
        kill = true;
    }
    if kind == 636 && num != 23 && num != 661 {
        kill = true;
    }
    if kind == 205 && num != 199 && num != 662 {
        kill = true;
    }
    if kind == 638 && num != 633 {
        kill = true;
    }
    // `if (flag5) { KillTile(i, j); return false; }` (`:86465-86469`).
    if kill {
        // The pre-kill cell so the app can resolve this nested `KillTile`'s
        // `KillTile_DropItems` arm (a19-V1-01, the `kill_plan_cells` shape).
        let pre = world.tile(i, j).filter(|t| t.active()).copied();
        if let Some(mut inner) = crate::edit::kill_tile(world, i, j, false, rng) {
            if !inner.survived {
                if let Some(pre) = pre {
                    inner.cell_kills.push(CellKillEvent {
                        x: i,
                        y: j,
                        kind: pre.kind,
                        frame_x: pre.frame_x,
                        frame_y: pre.frame_y,
                    });
                }
            }
            records.push(inner);
        }
        return (false, records);
    }
    (true, records)
}

/// `WorldGen.CanUnderwaterPlantGrowHere` (`WorldGen.cs:59133-59168`): the
/// seaweed (549) placement validity. `ignore_self` skips the "cell already
/// active" gate (the `CheckUnderwaterPlant` re-validation passes `true`).
///
/// The gates: the 50-tile border (`InWorld(x, y, 50)`), the cell free (unless
/// `ignore_self`), three full WATER cells at/above (`y, y-1, y-2`,
/// `liquid != 0 && liquidType() == 0`), a solid-below support that is either
/// conversion sand with an attachable top edge OR the same plant type, and
/// the wall whitelist (0, 63-69, 80-81).
pub fn can_underwater_plant_grow_here(
    world: &World,
    kind: u16,
    x: i32,
    y: i32,
    ignore_self: bool,
) -> bool {
    // `if (!InWorld(x, y, 50)) return false;` (`:59135-59138`).
    if !in_world(world, x, y, 50) {
        return false;
    }
    // `if (!ignoreSelf && tileSafely.active()) return false;` (`:59140-59143`).
    if !ignore_self && world.tile(x, y).is_some_and(|t| t.active()) {
        return false;
    }
    // `for (i = 0; i < 3; i++) { tile = GetTileSafely(x, y - i);
    // if (liquid == 0 || liquidType() != 0) return false; }` (`:59144-59151`).
    // `liquidType() == 0` is water — the port's `liquid_kind() == Water`
    // (no lava/honey/shimmer flag).
    for dy in 0..3 {
        let ok = world
            .tile(x, y - dy)
            .is_some_and(|t| t.liquid > 0 && t.liquid_kind() == crate::tile::LiquidKind::Water);
        if !ok {
            return false;
        }
    }
    // `tile2 = GetTileSafely(x, y + 1); if (!tile2.nactive()) return false;`
    // (`:59152-59156`).
    let below_ok = world
        .tile(x, y + 1)
        .is_some_and(|t| t.active() && !t.inactive());
    if !below_ok {
        return false;
    }
    // `if ((!Conversion.Sand[tile2.type] || !TopEdgeCanBeAttachedTo(x, y+1))
    // && type != tile2.type) return false;` (`:59157-59160`).
    let below_kind = safe_kind(world, x, y + 1);
    let sand_attach =
        td::SET_CONVERSION_SAND.has(below_kind) && crate::torch::top_edge_can_be_attached_to(world, x, y + 1);
    if !sand_attach && kind != below_kind {
        return false;
    }
    // `wall = GetTileSafely(x, y).wall; if (wall != 0 && (uint)(wall-63) > 6
    // && (uint)(wall-80) > 1) return false;` (`:59161-59166`) — the whitelist
    // is 0, 63..=69, 80..=81.
    let wall = world.tile(x, y).map(|t| t.wall).unwrap_or(0);
    if wall != 0 && !(63..=69).contains(&wall) && !(80..=81).contains(&wall) {
        return false;
    }
    true
}

/// `WorldGen.CheckUnderwaterPlant` (`WorldGen.cs:59170-59219`): the seaweed
/// validity sweep + the TIP-FRAME variants. An invalid cell dies
/// (`KillTile` + `SquareTileFrame`, `:59172-59181`); a valid one gets
/// `frameY = 0` and its `frameX` column re-rolled to match the neighbours:
/// * a 549 ABOVE (`num`) → column 1-7 (`Next(1,8)*18`) when the current
///   column is outside 1..=7 (`:59189-59199`);
/// * else a 549 BELOW (`flag`) → column 7-12 (`Next(7,13)*18`) when outside
///   7..=12 (`:59200-59210`);
/// * else (lone) → column 0 when not already 0 (`:59211-59218`).
///
/// `rng` is the C# `WorldGen.genRand` (the growth stream). The frame columns
/// are the rising strip's per-segment source frames
/// (`DrawRisingVineStrip` `TileDrawing.cs:9173`).
///
/// This wrapper discards the nested records (a19-V1-01); the record variant
/// returns them for the cascade's accumulator.
pub fn check_underwater_plant(world: &mut World, kind: u16, x: i32, y: i32, rng: &mut UnifiedRandom) {
    let _ = check_underwater_plant_record(world, kind, x, y, rng);
}

/// [`check_underwater_plant`] returning the nested `KillTile` /
/// `SquareTileFrame` records (the C# runs them inline, `WorldGen.cs:59174` /
/// `:59179`, and has no accumulator), for the caller to fold into its
/// `TileKill` — the invalid arm's killed cell rides a [`CellKillEvent`]
/// (`!survived` only), exactly like `kill_plan_cells` (`edit/kill.rs`).
pub fn check_underwater_plant_record(
    world: &mut World,
    kind: u16,
    x: i32,
    y: i32,
    rng: &mut UnifiedRandom,
) -> Vec<TileKill> {
    let mut records = Vec::new();
    // `if (!CanUnderwaterPlantGrowHere(type, x, y, ignoreSelf: true))
    // { KillTile(x, y); SquareTileFrame(x, y); return; }` (`:59172-59181`).
    if !can_underwater_plant_grow_here(world, kind, x, y, true) {
        let pre = world.tile(x, y).filter(|t| t.active()).copied();
        if let Some(mut inner) = crate::edit::kill_tile(world, x, y, false, rng) {
            if !inner.survived {
                if let Some(pre) = pre {
                    inner.cell_kills.push(CellKillEvent {
                        x,
                        y,
                        kind: pre.kind,
                        frame_x: pre.frame_x,
                        frame_y: pre.frame_y,
                    });
                }
            }
            records.push(inner);
        }
        records.push(crate::edit::square_tile_frame_record(world, x, y, rng));
        return records;
    }
    // `num = above.active() && above.type == type; flag = below.active() &&
    // below.type == type; num2 = frameX / 18; frameY = 0;` (`:59182-59188`).
    let above_same = world
        .tile(x, y - 1)
        .is_some_and(|t| t.active() && t.kind == kind);
    let below_same = world
        .tile(x, y + 1)
        .is_some_and(|t| t.active() && t.kind == kind);
    let col = world.tile(x, y).map(|t| t.frame_x / 18).unwrap_or(0);
    if let Some(t) = world.tile_mut(x, y) {
        t.frame_y = 0;
    }
    if above_same {
        // `if (1 > num2 || num2 > 7) frameX = Next(1,8)*18;` (`:59189-59199`).
        if !(1..=7).contains(&col) {
            let fx = (rng.next_range(1, 8) * 18) as i16;
            if let Some(t) = world.tile_mut(x, y) {
                t.frame_x = fx;
            }
        }
    } else if below_same {
        // `if (7 > num2 || num2 > 12) frameX = Next(7,13)*18;` (`:59200-59210`).
        if !(7..=12).contains(&col) {
            let fx = (rng.next_range(7, 13) * 18) as i16;
            if let Some(t) = world.tile_mut(x, y) {
                t.frame_x = fx;
            }
        }
    } else if col != 0 {
        // `else if (num2 != 0) frameX = 0;` (`:59211-59218`).
        if let Some(t) = world.tile_mut(x, y) {
            t.frame_x = 0;
        }
    }
    records
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::{Tile, FLAG_ACTIVE};

    /// A 120x120 world (the 50-tile border guard needs the interior).
    fn world() -> World {
        World::new("t".into(), 120, 120)
    }

    // W4-g83 wire phase 2: `check_vines` threads the caller's active genRand
    // stream (its inner SquareTileFrame/KillTile re-enter the dispatch). The
    // ladder witnesses pin type/frame outcomes, not streams — a fresh seed-0
    // stream per call (CheckVines itself draws nothing).
    fn rng() -> UnifiedRandom {
        UnifiedRandom::new(0)
    }

    fn put(w: &mut World, x: i32, y: i32, kind: u16) {
        let i = w.index(x, y);
        w.tiles[i] = Tile {
            kind,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
    }

    /// Plant a tile keeping the cell's liquid (the seaweed column's water
    /// must survive — `put` replaces the whole Tile and would dry it).
    fn plant(w: &mut World, x: i32, y: i32, kind: u16) {
        let i = w.index(x, y);
        let liquid = w.tiles[i].liquid;
        w.tiles[i] = Tile {
            kind,
            liquid,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
    }

    // ---- CheckVines: the type-conversion ladder ----

    // A jungle vine 62 under jungle grass 60 is unchanged (`type == num`
    // early-return, `:86381`); under dirt 2 it converts to the plain vine 52
    // (the `flag3` arm, `:86418-86421`) and returns false.
    #[test]
    fn w4_g83_check_vines_converts_to_the_support_family() {
        let mut w = world();
        put(&mut w, 60, 60, 60); // jungle grass above
        put(&mut w, 60, 61, 62); // jungle vine
        assert!(check_vines(&mut w, 60, 61, 62, &mut rng()), "same family: unchanged");
        assert_eq!(w.tile(60, 61).unwrap().kind, 62);
        // Replace the support with dirt: the vine converts to 52.
        put(&mut w, 60, 60, 2);
        assert!(!check_vines(&mut w, 60, 61, 62, &mut rng()), "foreign support: converts");
        assert_eq!(w.tile(60, 61).unwrap().kind, 52);
    }

    // The glowing-mushroom arm: a 528 vine under mushroom grass 70 is
    // unchanged; a 62 vine under 70 converts to 528 (the `num4` arm wins over
    // the jungle arm in the last-write order, `:86398-86409`).
    #[test]
    fn w4_g83_check_vines_the_glowing_mushroom_arm() {
        let mut w = world();
        put(&mut w, 60, 60, 70); // mushroom grass
        put(&mut w, 60, 61, 528);
        assert!(check_vines(&mut w, 60, 61, 528, &mut rng()), "528 under 70: unchanged");
        // A jungle vine under mushroom grass converts to 528.
        put(&mut w, 60, 61, 62);
        assert!(!check_vines(&mut w, 60, 61, 62, &mut rng()));
        assert_eq!(w.tile(60, 61).unwrap().kind, 528);
    }

    // The last-write-wins ladder: ash 633 sets 638 first, but a support that
    // is BOTH ash and (say) mushroom cannot happen — instead pin that the
    // flower arm (382) is LAST and overrides the plain arm: a 52 vine under
    // a 382 flower converts to 382, not 52.
    #[test]
    fn w4_g83_check_vines_the_flower_arm_is_last() {
        let mut w = world();
        put(&mut w, 60, 59, 2); // dirt holds the flower vine up (num 2/477/192)
        put(&mut w, 60, 60, 382); // vine flower above
        put(&mut w, 60, 61, 52);
        assert!(!check_vines(&mut w, 60, 61, 52, &mut rng()));
        assert_eq!(w.tile(60, 61).unwrap().kind, 382);
    }

    // The plain arm excludes the flower: a 382 vine under dirt 2 does NOT
    // convert to 52 (`flag3 && type != 382`, `:86418`); the 382 support gate
    // accepts num 2/477/192 (`:86437`), so dirt 2 is valid and it survives.
    // Pin: 382 under 2 stays 382.
    #[test]
    fn w4_g83_check_vines_the_flower_survives_dirt() {
        let mut w = world();
        put(&mut w, 60, 60, 2);
        put(&mut w, 60, 61, 382);
        assert!(check_vines(&mut w, 60, 61, 382, &mut rng()), "382 under dirt 2: valid support");
        assert_eq!(w.tile(60, 61).unwrap().kind, 382);
    }

    // The support kill: a 528 vine under stone 1 (no family flag → num6 = 0)
    // dies (`:86449`). NOTE: under dirt 2 it would CONVERT to 52 first (the
    // plain arm `:86418` fires before the kill gates) — the kill only fires
    // when no conversion applies.
    #[test]
    fn w4_g83_check_vines_kills_the_unsupported_mushroom_vine() {
        let mut w = world();
        put(&mut w, 60, 60, 1); // stone — no family flag
        put(&mut w, 60, 61, 528);
        assert!(!check_vines(&mut w, 60, 61, 528, &mut rng()), "528 under stone: dies");
        assert!(!w.tile(60, 61).unwrap().active(), "the cell is killed");
        // Under dirt the 528 CONVERTS to the plain vine 52 instead (the
        // ladder runs before the kill gates, `:86426-86431`).
        let mut w2 = world();
        put(&mut w2, 60, 60, 2);
        put(&mut w2, 60, 61, 528);
        assert!(!check_vines(&mut w2, 60, 61, 528, &mut rng()));
        assert_eq!(w2.tile(60, 61).unwrap().kind, 52, "dirt converts 528 → 52");
    }

    // A vine with no support above (inactive) dies (`num == -1`, `:86433`).
    #[test]
    fn w4_g83_check_vines_kills_the_floating_vine() {
        let mut w = world();
        put(&mut w, 60, 61, 62); // no cell above
        assert!(!check_vines(&mut w, 60, 61, 62, &mut rng()));
        assert!(!w.tile(60, 61).unwrap().active());
    }

    // A bottom-sloped support reads as absent (`!bottomSlope` gate, `:86377`)
    // → the vine dies.
    #[test]
    fn w4_g83_check_vines_a_bottom_slope_support_is_absent() {
        let mut w = world();
        put(&mut w, 60, 60, 60);
        let __bi = w.index(60, 60);
        w.tiles[__bi].set_slope(3); // bottom slope
        put(&mut w, 60, 61, 62);
        assert!(!check_vines(&mut w, 60, 61, 62, &mut rng()));
        assert!(!w.tile(60, 61).unwrap().active());
    }

    // An actuated (inactive) support reads as absent (`nactive`, `:86377`).
    #[test]
    fn w4_g83_check_vines_an_actuated_support_is_absent() {
        let mut w = world();
        put(&mut w, 60, 60, 60);
        let __bi = w.index(60, 60);
        w.tiles[__bi].flags |= crate::tile::FLAG_INACTIVE;
        put(&mut w, 60, 61, 62);
        assert!(!check_vines(&mut w, 60, 61, 62, &mut rng()));
    }

    // ---- CheckUnderwaterPlant: the tip-frame variants ----

    /// A valid seaweed column: water at y/y-1/y-2, sand floor at y+1, the
    /// 549 cell at (60, 60). The 50-border needs x,y in 50..70.
    fn seaweed_world() -> World {
        let mut w = world();
        for dy in 0..3 {
            let i = w.index(60, 60 - dy);
            w.tiles[i].liquid = 255; // full water
        }
        put(&mut w, 60, 61, 53); // sand floor (conversion sand)
        // The plant cell must KEEP its water: the C# validity gate reads the
        // cell itself (`liquid != 0`, `WorldGen.cs:59144-59151`), so a plain
        // `put` (which replaces the whole `Tile`, drying it) would make every
        // `seaweed_world` invalid before the test starts.
        plant(&mut w, 60, 60, 549);
        w
    }

    // The validity gate: full water above + sand floor passes; dry water
    // fails.
    #[test]
    fn w4_g83_the_seaweed_validity_gates() {
        let w = seaweed_world();
        assert!(can_underwater_plant_grow_here(&w, 549, 60, 60, true));
        let mut dry = seaweed_world();
        let __bi = dry.index(60, 59);
        dry.tiles[__bi].liquid = 0; // y-1 dry
        assert!(!can_underwater_plant_grow_here(&dry, 549, 60, 60, true));
        // ignore_self=false refuses an already-active cell.
        assert!(!can_underwater_plant_grow_here(&w, 549, 60, 60, false));
    }

    // The wall whitelist: wall 0 passes, wall 63-69 / 80-81 pass, others fail.
    #[test]
    fn w4_g83_the_seaweed_wall_whitelist() {
        let mut w = seaweed_world();
        for wall in [0u16, 63, 69, 80, 81] {
            let __bi = w.index(60, 60);
            w.tiles[__bi].wall = wall;
            assert!(
                can_underwater_plant_grow_here(&w, 549, 60, 60, true),
                "wall {wall} allowed"
            );
        }
        for wall in [1u16, 62, 70, 79, 82] {
            let __bi = w.index(60, 60);
            w.tiles[__bi].wall = wall;
            assert!(
                !can_underwater_plant_grow_here(&w, 549, 60, 60, true),
                "wall {wall} refused"
            );
        }
    }

    // A lone seaweed (no 549 above/below) frames to column 0 and frameY 0.
    #[test]
    fn w4_g83_the_lone_seaweed_frames_to_column_zero() {
        let mut w = seaweed_world();
        let __bi = w.index(60, 60);
        w.tiles[__bi].frame_x = 90; // a stale column 5
        let __bi = w.index(60, 60);
        w.tiles[__bi].frame_y = 18;
        let mut rng = UnifiedRandom::new(1);
        check_underwater_plant(&mut w, 549, 60, 60, &mut rng);
        let t = w.tile(60, 60).unwrap();
        assert_eq!(t.frame_x, 0, "lone → column 0");
        assert_eq!(t.frame_y, 0);
    }

    // A 549 ABOVE forces column 1-7; a stale column 0 re-rolls into 18..=126.
    #[test]
    fn w4_g83_a_seaweed_above_forces_columns_one_to_seven() {
        let mut w = seaweed_world();
        plant(&mut w, 60, 59, 549); // a 549 above (keeps the water)
        let __bi = w.index(60, 60);
        w.tiles[__bi].frame_x = 0; // stale lone column
        let mut rng = UnifiedRandom::new(7);
        check_underwater_plant(&mut w, 549, 60, 60, &mut rng);
        let fx = w.tile(60, 60).unwrap().frame_x;
        assert!((18..=126).contains(&fx) && fx % 18 == 0, "column 1-7, got {fx}");
        // A column already in 1-7 is kept (no re-roll).
        let __bi = w.index(60, 60);
        w.tiles[__bi].frame_x = 54; // column 3
        check_underwater_plant(&mut w, 549, 60, 60, &mut rng);
        assert_eq!(w.tile(60, 60).unwrap().frame_x, 54);
    }

    // A 549 BELOW (and none above) forces column 7-12; a stale column 0
    // re-rolls into 126..=216.
    #[test]
    fn w4_g83_a_seaweed_below_forces_columns_seven_to_twelve() {
        let mut w = seaweed_world();
        // Move the floor down and put a 549 below the cell.
        put(&mut w, 60, 61, 549);
        put(&mut w, 60, 62, 53); // new sand floor
        let __bi = w.index(60, 60);
        w.tiles[__bi].frame_x = 0;
        let mut rng = UnifiedRandom::new(11);
        check_underwater_plant(&mut w, 549, 60, 60, &mut rng);
        let fx = w.tile(60, 60).unwrap().frame_x;
        assert!((126..=216).contains(&fx) && fx % 18 == 0, "column 7-12, got {fx}");
    }

    // The above-arm wins over the below-arm (the C# else-if, `:59189/59200`):
    // with 549 both above and below, the column lands in 1-7, not 7-12.
    #[test]
    fn w4_g83_the_above_arm_wins_over_the_below_arm() {
        let mut w = seaweed_world();
        plant(&mut w, 60, 59, 549); // above (keeps the water)
        put(&mut w, 60, 61, 549); // below (replaces the sand)
        put(&mut w, 60, 62, 53);
        let __bi = w.index(60, 60);
        w.tiles[__bi].frame_x = 0;
        let mut rng = UnifiedRandom::new(3);
        check_underwater_plant(&mut w, 549, 60, 60, &mut rng);
        let fx = w.tile(60, 60).unwrap().frame_x;
        assert!((18..=126).contains(&fx), "above wins → 1-7, got {fx}");
    }

    // An invalid seaweed (dry water) dies and reframes.
    #[test]
    fn w4_g83_an_invalid_seaweed_dies() {
        let mut w = seaweed_world();
        let __bi = w.index(60, 59);
        w.tiles[__bi].liquid = 0;
        let mut rng = UnifiedRandom::new(1);
        check_underwater_plant(&mut w, 549, 60, 60, &mut rng);
        assert!(!w.tile(60, 60).unwrap().active(), "the dry seaweed is killed");
    }

    /// W4-g83 ROPE-interplay census pin: natural vines are NOT climbable —
    /// `TileID.Sets.IsVine` (`TileID.cs:531`, the 8 kinds) and
    /// `Main.tileRope` (`Main.cs:9313-9321`, the 9 rope kinds incl. the
    /// crafted VineRope 353) are DISJOINT, and so are `ReverseVineThreads`
    /// (549) and `tileRope`. `Player.cs`'s only `IsVine` read is the
    /// placement-kill gate (`:41309`); the climbing movement
    /// (`FindPulley` `:19644-19749` + `Update`'s rope block
    /// `:26116-26470`) reads `WorldGen.IsRope`/`Main.tileRope` only —
    /// see `docs/research/123-vine-wire-contract.md` §7 (NOT ported:
    /// ~430 lines entangled with `Player.Update`, not self-contained).
    #[test]
    fn w4_g83_vines_and_ropes_are_disjoint_sets() {
        for id in [52u16, 382, 62, 115, 205, 528, 636, 638, 549] {
            assert!(
                !td::TILE_ROPE.has(id),
                "vine/seaweed {id} is not a rope — no pulley attach"
            );
        }
        for id in [213u16, 214, 353, 365, 366, 504, 449, 450, 451] {
            assert!(td::TILE_ROPE.has(id), "rope {id} climbs");
            assert!(
                !crate::tileobject::is_vine(id),
                "rope {id} is not a natural vine — CheckVines never touches it"
            );
            assert!(!td::SET_REVERSE_VINE_THREADS.has(id));
        }
    }

    /// W4-g83 census pin: the frame-important asymmetry that routes the two
    /// checks — the seaweed 549 IS frame-important (`Main.cs:7659`, so
    /// `TileFrame` dispatches `TileFrameImportant` case 549 →
    /// `CheckUnderwaterPlant`, `WorldGen.cs:86483-86485`), while NONE of the
    /// 8 vine kinds is (no `tileFrameImportant[52/62/…]` write exists in
    /// `Main.cs` — they ride `TileFrame`'s non-solid `IsVine` arm,
    /// `:82884-82887`). The port-only `frame_important[vine]` write is
    /// DROPPED at wiring (contract §2, wire phase 2 —
    /// `vine_growth::plant_vine` / `growth.rs::grow_vine_arm` no longer set
    /// it; the dispatch gate admits the vine kinds explicitly).
    #[test]
    fn w4_g83_only_the_seaweed_is_frame_important() {
        // Pin the C# census against the port's generated `Main.tileFrameImportant`
        // table (`tileobject::frame_important`, Main.cs:7659).
        assert!(
            crate::tileobject::frame_important(549),
            "549 is frame-important (Main.cs:7659)"
        );
        for id in [52u16, 382, 62, 115, 205, 528, 636, 638] {
            assert!(
                !crate::tileobject::frame_important(id),
                "vine {id} is NOT frame-important — it rides the non-solid TileFrame arm"
            );
            assert!(
                crate::tileobject::is_vine(id),
                "vine {id} rides the non-solid TileFrame arm, not case dispatch"
            );
        }
    }
}
