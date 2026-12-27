//! W4-c42 batch 2 — the wired trapdoor/tall-gate shifts:
//! `WorldGen.ShiftTrapdoor` (`WorldGen.cs:51976-52127`) and
//! `WorldGen.ShiftTallGate` (`:52254-52307`), the two `HitWireSingle`
//! device arms (`Wiring.cs:1440-1460`) call. The trailing `TileFrame` loops
//! are the exact C# rectangles (`reframe_tiles_rect` + the full single-cell
//! `TileFrame` dispatcher that runs `TileFrameImportant` → `CheckTrapDoor` /
//! `CheckTallGate`). The i34 seams are reused:
//! `validate_tile_square`, `kill_tile`, `can_kill_tile` (the wiring slice).
//!
//! Seams left open (the claim doc): the `Collision.EmptyTile(ignoreTiles:
//! true)` entity half rides a `cell_blocked` closure (tr-core carries no
//! entity store — the wiring caller passes the always-free closure, the
//! `smart_cursor.rs:312` precedent); the `Wiring.SkipWire` calls
//! (`Wiring.running`-gated) are collected into `wire_skips` — the f11 §1
//! Option shape (research/95 union-exec): the caller passes `Some` only
//! while `Wiring.running`, `None` on the NPC/interaction stages; the
//! `PlaySound(8/9)` cues queue into `cues` as `(open, px, py)` — the
//! door-family cue vocabulary (`audio::play_door_sound`, ids 8/9).

use crate::UnifiedRandom;
use crate::framing;
use crate::tile::{Tile, FLAG_ACTIVE, FLAG_FULLBRIGHT, FLAG_HALF_BRICK, FLAG_INACTIVE};
use crate::world::World;

use super::{ensure_frame_important, kill_tile, touch, validate_tile_square, ObjectDrop};

/// `WorldGen.GetTopLeftAndStyles` (`WorldGen.cs:52309-52322`): the object's
/// top-left cell (mutating `x`/`y`) plus the `(styleX, styleY)` pair — the
/// frame divided by the whole-object span. `frame_x_inc`/`frame_y_inc` of 0
/// skip that axis's adjustment. `GetTileSafely` reads a default tile out of
/// bounds (frames 0). f11's pub(crate) placement + `.max(1)` divisor guard
/// is the reusable keeper (research/95 §2 / research/133 §3, fold-133 —
/// one copy; no current caller passes inc 0, the guard keeps a future one
/// from dividing by zero).
pub(crate) fn top_left_and_styles(
    world: &World,
    x: &mut i32,
    y: &mut i32,
    w: i32,
    h: i32,
    frame_x_inc: i32,
    frame_y_inc: i32,
) -> (i32, i32) {
    let t = world.tile(*x, *y).copied().unwrap_or_default();
    let (fx, fy) = (i32::from(t.frame_x), i32::from(t.frame_y));
    let result = (fx / (w * frame_x_inc.max(1)), fy / (h * frame_y_inc.max(1)));
    if frame_x_inc != 0 {
        *x -= fx / frame_x_inc % w;
    }
    if frame_y_inc != 0 {
        *y -= fy / frame_y_inc % h;
    }
    result
}

/// `Tile.ClearTile` (`Tile.cs:123-128`): `ClearSlope` (slope 0, halfBrick
/// off) + `active(false)` + `inActive(false)` — the kind/frames survive.
fn clear_tile(t: &mut Tile) {
    t.set_slope(0);
    t.flags &= !(FLAG_HALF_BRICK | FLAG_ACTIVE | FLAG_INACTIVE);
}

/// Folds the torches `CheckTorch` removed during the trailing `TileFrame`
/// loops into the `ObjectDrop` list (`WorldGen.cs:52015-52021`,
/// `:52054-52060`, `:52116-52122`, `:52299-52305`: `TileFrame` → the
/// frame-important `CheckTorch` → `KillTile`, which drops the torch item).
/// The caller resolves `tile_kind` 4 through `registry::object_drop(4,
/// frame_y / 22)` — the same fold [`super::kill::actuation_square_frame`]
/// uses (`edit/kill.rs:566-577`).
fn fold_torch_kills(drops: &mut Vec<ObjectDrop>, kills: Vec<crate::torch::TorchKill>) {
    for tk in kills {
        drops.push(ObjectDrop { prefix: None,
            tile_kind: tk.kind,
            x: tk.x,
            y: tk.y,
            item: None,
            style: i32::from(tk.frame_y) / 22,
        });
    }
}

/// The trailing `WorldGen.TileFrame` loops of `ShiftTrapdoor`/`ShiftTallGate`
/// (`WorldGen.cs:52015-52021`, `:52054-52060`, `:52116-52122`,
/// `:52299-52305`): x-outer / y-inner over the exact C# rectangle, each cell
/// through the single-cell framer (inactive clear, cosmetic frame,
/// `CheckTorch`) AND the full `TileFrameImportant` dispatch (`CheckTrapDoor`
/// / `CheckTallGate` and the rest of `Check*`) on the caller's active
/// `genRand` stream. The cascade's object drops fold into `drops`; the whole
/// accumulated `TileKill` is returned (A06-0032 — the nested `Check*` →
/// `KillTile` channels `cell_kills`, check-level `events`, `liquid_wakes`,
/// ... that C# spawns/wakes inline, `WorldGen.cs:64489-64492`,
/// `:82853-82856`).
fn trailing_tile_frame(
    world: &mut World,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    rng: &mut UnifiedRandom,
    drops: &mut Vec<ObjectDrop>,
) -> super::TileKill {
    let mut destroy_object = false;
    let mut kill = super::TileKill::default();
    for cx in x0..=x1 {
        for cy in y0..=y1 {
            fold_torch_kills(drops, framing::reframe_tiles_rect(world, cx, cy, cx, cy));
            super::kill::tile_frame_at(world, cx, cy, &mut destroy_object, &mut kill, rng);
        }
    }
    kill
}

/// `WorldGen.ShiftTrapdoor(x, y, playerAbove, onlyCloseOrOpen = -1)`
/// (`WorldGen.cs:51976-52127`): the trapdoor pair 386 (closed) / 387 (open).
/// The wired caller (`Wiring.cs:1443-1446`) tries `playerAbove: true` first,
/// then `false` on refusal, both with the C# default `onlyCloseOrOpen = -1`
/// (f11's param, merged per research/95 §2: −1 = both directions, 0 =
/// open-only (the close branch gates on `!= 0`, :52064), 1 = close-only (the
/// open branch gates on `!= 1`, :51979) — a future hammer/interact caller
/// needs it).
/// `wire_skips` collects the `Wiring.running`-gated SkipWire cells (the §1
/// Option seam), `cues` the PlaySound(8) success / PlaySound(9) fallback
/// failure positions, `drops` the cut/drip sweep's KillTile cascades. `rng`
/// is the caller's active `genRand` (`Main.rand`) stream.
#[allow(clippy::too_many_arguments)]
pub fn shift_trapdoor(
    world: &mut World,
    x: i32,
    y: i32,
    player_above: bool,
    only_close_or_open: i32,
    cell_blocked: &dyn Fn(i32, i32) -> bool,
    can_kill: &dyn Fn(&World, i32, i32) -> bool,
    drops: &mut Vec<ObjectDrop>,
    cell_kills: &mut Vec<super::CellKillEvent>,
    wire_skips: Option<&mut Vec<(i32, i32)>>,
    cues: &mut Vec<(bool, i32, i32)>,
    rng: &mut UnifiedRandom,
) -> bool {
    let mut out = super::TileKill::default();
    let shifted = shift_trapdoor_kill(
        world, x, y, player_above, only_close_or_open, cell_blocked, can_kill, &mut out,
        wire_skips, cues, rng,
    );
    // A06-0032 — forward the full record's existing channels (the trailing
    // `TileFrame` loop's nested `cell_kills` included; they used to be
    // dropped); callers that can drain `events`/`liquid_wakes` use
    // [`shift_trapdoor_kill`].
    drops.extend(out.object_drops);
    cell_kills.extend(out.cell_kills);
    shifted
}

/// A06-0032 — the [`shift_trapdoor`] body accumulating the WHOLE `TileKill`
/// (`object_drops`, `cell_kills`, check-level `events`, `liquid_wakes`, ...):
/// the trailing `TileFrame` loop's nested `Check*` → `KillTile` records ride
/// out here (`WorldGen.cs:52015-52021`, `:64489-64492`, `:82853-82856`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn shift_trapdoor_kill(
    world: &mut World,
    x: i32,
    y: i32,
    player_above: bool,
    only_close_or_open: i32,
    cell_blocked: &dyn Fn(i32, i32) -> bool,
    can_kill: &dyn Fn(&World, i32, i32) -> bool,
    out: &mut super::TileKill,
    mut wire_skips: Option<&mut Vec<(i32, i32)>>,
    cues: &mut Vec<(bool, i32, i32)>,
    rng: &mut UnifiedRandom,
) -> bool {
    // `Framing.GetTileSafely(x, y)` (:51978) — the ORIGINAL cell's kind
    // drives both type tests (the C# `tileSafely` reference survives the
    // anchor adjustment below).
    let start_kind = world.tile(x, y).map_or(0, |t| t.kind);
    let (mut x, mut y) = (x, y);
    if start_kind == 386 && only_close_or_open != 1 {
        // :51979 — the open branch gates on `onlyCloseOrOpen != 1`.
        let (style_x, style_y) = top_left_and_styles(world, &mut x, &mut y, 2, 2, 18, 18);
        if style_x == 0 {
            // :51982-52022 — the top-row variant opens DOWNWARD.
            if !validate_tile_square(world, x, y, 2, 2, 386, &mut out.object_drops, rng) {
                return false;
            }
            if let Some(skips) = wire_skips.as_mut() {
                for cell in [(x, y), (x, y + 1), (x + 1, y), (x + 1, y + 1)] {
                    skips.push(cell); // `Wiring.SkipWire` (:51990-51993)
                }
            }
            if cell_blocked(x, y + 1) || cell_blocked(x + 1, y + 1) {
                return false; // `Collision.EmptyTile(ignoreTiles: true)` (:51995)
            }
            cues.push((true, x * 16 + 16, y * 16 + 16)); // PlaySound(8) (:51999)
            for i in 0..2 {
                // :52000-52007 — the top row clears (active 386 cells only).
                if let Some(t) = world.tile_mut(x + i, y) {
                    if t.active() && t.kind == 386 {
                        clear_tile(t);
                        touch(world, x + i, y);
                    }
                }
            }
            for j in 0..2 {
                // :52008-52014 — the bottom row becomes the open trapdoor.
                if let Some(t) = world.tile_mut(x + j, y + 1) {
                    t.kind = 387;
                    t.frame_x = (j * 18) as i16;
                    t.frame_y = (style_y * 18) as i16;
                    touch(world, x + j, y + 1);
                }
            }
            // The trailing TileFrame loop (:52015-52021): x-1..=x+2, y..=y+2.
            ensure_frame_important(world, 387);
            let tail = trailing_tile_frame(world, x - 1, y, x + 2, y + 2, rng, &mut out.object_drops);
            super::kill::merge_cascade_record(out, tail);
            return true;
        }
        if style_x == 1 {
            // :52024-52060 — the bottom-row variant opens UPWARD.
            if !validate_tile_square(world, x, y, 2, 2, 386, &mut out.object_drops, rng) {
                return false;
            }
            if let Some(skips) = wire_skips.as_mut() {
                for cell in [(x, y - 1), (x, y), (x + 1, y - 1), (x + 1, y)] {
                    skips.push(cell); // :52032-52035
                }
            }
            if cell_blocked(x, y) || cell_blocked(x + 1, y) {
                return false; // :52037
            }
            cues.push((true, x * 16 + 16, y * 16)); // PlaySound(8) (:52041)
            for m in 0..2 {
                // :52042-52046 — the bottom row clears UNCONDITIONALLY.
                if let Some(t) = world.tile_mut(x + m, y + 1) {
                    clear_tile(t);
                    touch(world, x + m, y + 1);
                }
            }
            for n in 0..2 {
                // :52047-52053 — the top row becomes the open trapdoor.
                if let Some(t) = world.tile_mut(x + n, y) {
                    t.kind = 387;
                    t.frame_x = (n * 18) as i16;
                    t.frame_y = (style_y * 18) as i16;
                    touch(world, x + n, y);
                }
            }
            // The trailing TileFrame loop (:52054-52060): x-1..=x+2, y-1..=y+1.
            ensure_frame_important(world, 387);
            let tail = trailing_tile_frame(world, x - 1, y - 1, x + 2, y + 1, rng, &mut out.object_drops);
            super::kill::merge_cascade_record(out, tail);
            return true;
        }
    }
    if start_kind == 387 && only_close_or_open != 0 {
        // :52064 — the close branch gates on `onlyCloseOrOpen != 0`.
        let _ = top_left_and_styles(world, &mut x, &mut y, 2, 1, 18, 18);
        // :52067-52072 — either open cell the kill rules refuse blocks the
        // close. The caller injects `WorldGen.CanKillTile` — the wiring
        // arms pass the flood's anchored-tile slice (`Wiring::can_kill_tile`,
        // the DeActive precedent), the i34 keep-one.
        let t2 = world.tile(x, y).copied();
        let t3 = world.tile(x + 1, y).copied();
        if t2.is_some_and(|t| t.active() && t.kind == 387 && !can_kill(world, x, y))
            || t3.is_some_and(|t| t.active() && t.kind == 387 && !can_kill(world, x + 1, y))
        {
            return false;
        }
        if !validate_tile_square(world, x, y, 2, 1, 387, &mut out.object_drops, rng) {
            return false; // :52073-52076
        }
        // `playerAbove.ToDirectionInt()` (`Utils.cs:2010-2017`): +1 / −1.
        let num3 = if player_above { 1 } else { -1 };
        for num4 in 0..2 {
            // :52078-52085 — the destination row must hold no real blocker.
            if let Some(t) = world.tile(x + num4, y + num3) {
                if t.active()
                    && !crate::tileobject::tile_cut(t.kind)
                    && !crate::tileobject::is_drip_tile(t.kind)
                {
                    return false;
                }
            }
        }
        if let Some(skips) = wire_skips.as_mut() {
            for cell in [(x, y), (x, y + num3), (x + 1, y), (x + 1, y + num3)] {
                skips.push(cell); // :52088-52091
            }
        }
        cues.push((true, x * 16 + 16, y * 16)); // PlaySound(8) (:52093)
        for num5 in 0..2 {
            // :52094-52101 — cut/drip tiles in the way die with a full
            // KillTile (default flags — the cascade runs).
            let cut = world.tile(x + num5, y + num3).is_some_and(|t| {
                t.active()
                    && (crate::tileobject::tile_cut(t.kind)
                        || crate::tileobject::is_drip_tile(t.kind))
            });
            if cut {
                // c27867 — `KillTile(x + num5, y + num3)` runs with default
                // `noItem: false`, so its `KillTile_DropItems`
                // (`WorldGen.cs:64489-64493`) drops the hit cell AND the
                // nested cascade cells. The hit cell's pre-kill state and the
                // nested `cell_kills` ride out to the app's `cell_drops`.
                if let Some(&t) = world.tile(x + num5, y + num3) {
                    if let Some(kill) = kill_tile(world, x + num5, y + num3, false, rng) {
                        if !kill.survived && !kill.suppress_cell_drop {
                            out.cell_kills.push(super::CellKillEvent {
                                x: x + num5,
                                y: y + num3,
                                kind: t.kind,
                                frame_x: t.frame_x,
                                frame_y: t.frame_y,
                            });
                        }
                        out.cell_kills.extend(kill.cell_kills);
                        out.object_drops.extend(kill.object_drops);
                    }
                }
            }
        }
        for num6 in 0..2 {
            // :52102-52114 — the 2×2 closed body; the `BlockColorAndCoating`
            // cache (paint + Glow + Echo, `Tile.cs:874-882`) reads the OPEN
            // row cell of the same column before any write. The Echo bit is
            // world-side (`invisible_block`, `world.rs:2316-2327`).
            let paint = world.tile(x + num6, y).map_or(0, |t| t.paint());
            let glow = world
                .tile(x + num6, y)
                .is_some_and(|t| t.fullbright_block());
            let echo = world.invisible_block(x + num6, y);
            for num7 in 0..2 {
                let cy = y + num7 - i32::from(!player_above);
                if let Some(t) = world.tile_mut(x + num6, cy) {
                    t.kind = 386;
                    t.frame_x = (num6 * 18 + i32::from(player_above) * 36) as i16;
                    t.frame_y = (num7 * 18) as i16;
                    t.set_paint(paint);
                    if glow {
                        t.flags |= FLAG_FULLBRIGHT;
                    } else {
                        t.flags &= !FLAG_FULLBRIGHT;
                    }
                    t.flags |= FLAG_ACTIVE;
                    // The `t` borrow ends above; the Echo bit lives on the world.
                    world.set_invisible_block(x + num6, cy, echo);
                    touch(world, x + num6, cy);
                }
            }
        }
        // The trailing TileFrame loop (:52116-52122): x-1..=x+2,
        // y-1..=y+2 shifted by -(!playerAbove)*2.
        ensure_frame_important(world, 386);
        let adj = i32::from(!player_above) * 2;
        let tail = trailing_tile_frame(world, x - 1, y - 1 - adj, x + 2, y + 2 - adj, rng, &mut out.object_drops);
        super::kill::merge_cascade_record(out, tail);
        return true;
    }
    // :52125-52126 — the fallback thud (the adjusted anchor, the C# locals).
    cues.push((false, x * 16, y * 16)); // PlaySound(9)
    false
}

/// `WorldGen.ShiftTallGate(x, y, closing, forced = false)`
/// (`WorldGen.cs:52254-52307`): the tall-gate pair 388 (closed) / 389
/// (open). The wired caller (`Wiring.cs:1454-1459`) passes
/// `closing = (type == 389)` and ignores the result. The gate's def is
/// ALWAYS `GetTileData(388, frameX / 18)` (:52264) — the closed kind's
/// registry entry, 2-arg → alternate 0, even when opening (the research/95
/// §3 canonical decode; g4's alternate-1 and f11's no-lookup both dropped).
///
/// **The NPC-bash drain re-point (research/95 §3, g4 `53063dd1`):** the
/// `wants_door_bash` gate-388 arm in `crates/tr-app/src/world_sim/npcs.rs:11065`
/// calls the 6-arg `edit::shift_tall_gate` — since a18-e3-1 / a18-e5-2 that
/// entry is only an adapter over THIS body (`edit.rs:1093-1119`; the old
/// duplicate `edit.rs:1325` was dropped), so there is one implementation.
/// The call site passes `closing: false, forced: false`, a REAL player/NPC
/// box-overlap `cell_blocked` closure (the `close_door` convention — the
/// reference implementation for the §8.1 entity-half seam), and
/// `wire_skips: None` (no flood runs on the NPC stage — the C# `Wiring.running`
/// gate is false there); the adapter drains the `cues` vec onto its
/// `ShiftResult` and the caller plays them on the UpdateNpcs stream
/// (`play_door_sound(open, px, py, …)` per cue — NOT the old hit-cell
/// `play_door_sound(true, tx*16, ty*16)` call: this body queues the cue at the
/// ADJUSTED top `(x*16+16, y*16+16)`, `:52293`), which npcs.rs:11069-11077
/// does. Refusal → `ai[3] = 60.0` + `net_update`; success → `world_key = None`;
/// drops spawn on UpdateNpcs. The trailing loop is the exact C# rectangle
/// x-1..=x+1, y-1..=y+height (`:52299-52305`). `rng` is the caller's active
/// `genRand` (`Main.rand`) stream.
#[allow(clippy::too_many_arguments)]
pub fn shift_tall_gate(
    world: &mut World,
    x: i32,
    y: i32,
    closing: bool,
    forced: bool,
    cell_blocked: &dyn Fn(i32, i32) -> bool,
    drops: &mut Vec<ObjectDrop>,
    wire_skips: Option<&mut Vec<(i32, i32)>>,
    cues: &mut Vec<(bool, i32, i32)>,
    rng: &mut UnifiedRandom,
) -> bool {
    let mut out = super::TileKill::default();
    let shifted = shift_tall_gate_kill(
        world, x, y, closing, forced, cell_blocked, &mut out, wire_skips, cues, rng,
    );
    // A06-0032 — keep the drops-only shape here; the full record (nested
    // `cell_kills`, check-level `events`, `liquid_wakes`, ...) rides out via
    // [`shift_tall_gate_kill`].
    drops.extend(out.object_drops);
    shifted
}

/// A06-0032 — the [`shift_tall_gate`] body accumulating the WHOLE `TileKill`
/// (`object_drops`, `cell_kills`, check-level `events`, `liquid_wakes`, ...):
/// the trailing `TileFrame` loop's nested `Check*` → `KillTile` records ride
/// out here (`WorldGen.cs:52299-52305`, `:64489-64492`, `:82853-82856`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn shift_tall_gate_kill(
    world: &mut World,
    x: i32,
    y: i32,
    closing: bool,
    forced: bool,
    cell_blocked: &dyn Fn(i32, i32) -> bool,
    out: &mut super::TileKill,
    wire_skips: Option<&mut Vec<(i32, i32)>>,
    cues: &mut Vec<(bool, i32, i32)>,
    rng: &mut UnifiedRandom,
) -> bool {
    let kind: u16 = if closing { 388 } else { 389 };
    let expected: u16 = if closing { 389 } else { 388 };
    let Some(tile) = world.tile(x, y).copied() else {
        return false;
    };
    if tile.kind != expected {
        return false; // :52259-52262
    }
    // :52263-52274 — the def decode + the row walk. The C# subtracts only
    // `CoordinateHeights[i]` (NOT the padding) in the walk — kept verbatim.
    let style = i32::from(tile.frame_x) / 18;
    let Some(def) = crate::tileobject::def_for_tile(388) else {
        return false;
    };
    let Some(def) = crate::tileobject::get_tile_data(def, style, 0) else {
        return false;
    };
    let full_height = def.coordinate_full_height();
    // The C# would divide by zero here (`:52265`); the twin body and the
    // `shift_tall_gate_would_succeed` prediction both guard (a18-e3-9).
    if full_height <= 0 {
        return false;
    }
    let (width, height) = (def.width, def.height);
    let mut rem = i32::from(tile.frame_y) % full_height;
    let mut row = 0i32;
    while row < height && rem - def.coordinate_heights[row as usize] >= 0 {
        rem -= def.coordinate_heights[row as usize];
        row += 1;
    }
    let y = y - row;
    if !validate_tile_square(world, x, y, width, height, expected, &mut out.object_drops, rng) {
        return false; // :52275-52278
    }
    if let Some(skips) = wire_skips {
        for j in 0..height {
            skips.push((x, y + j)); // `Wiring.SkipWire` (:52281-52284)
        }
    }
    for k in 0..height {
        // :52286-52292 — the entity occupancy gate (`forced` skips it; the
        // wired caller passes false).
        if !forced && cell_blocked(x, y + k) {
            return false;
        }
    }
    cues.push((true, x * 16 + 16, y * 16 + 16)); // PlaySound(8) (:52293)
    for l in 0..height {
        // :52294-52298 — the kind swaps, the frames survive.
        if let Some(t) = world.tile_mut(x, y + l) {
            t.kind = kind;
            touch(world, x, y + l);
        }
    }
    // The trailing TileFrame loop (:52299-52305): x-1..=x+1, y-1..=y+height.
    ensure_frame_important(world, kind);
    let tail = trailing_tile_frame(world, x - 1, y - 1, x + 1, y + height, rng, &mut out.object_drops);
    super::kill::merge_cascade_record(out, tail);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::FLAG_ACTIVE;

    fn test_world() -> World {
        let mut w = World::new("shift".into(), 32, 32);
        w.frame_important = vec![false; crate::tiledata::TILE_COUNT];
        w
    }

    fn set_cell(world: &mut World, x: i32, y: i32, kind: u16, frame_x: i16, frame_y: i16) {
        let i = world.index(x, y);
        world.tiles[i] = Tile {
            kind,
            frame_x,
            frame_y,
            ..Default::default()
        };
        world.tiles[i].flags |= FLAG_ACTIVE;
        if world.frame_important.len() <= kind as usize {
            world.frame_important.resize(crate::tiledata::TILE_COUNT, false);
        }
        world.frame_important[kind as usize] = true;
    }

    /// An active kind-1 solid anchor cell (the `CheckTrapDoor` /
    /// `CheckTallGate` `AnchorType.SolidTile` support).
    fn set_solid(world: &mut World, x: i32, y: i32) {
        let i = world.index(x, y);
        world.tiles[i] = Tile {
            kind: 1,
            ..Default::default()
        };
        world.tiles[i].flags |= FLAG_ACTIVE;
    }

    #[test]
    fn c3012_shift_tall_gate_folds_the_trailing_torch_kill_into_the_drops() {
        // `WorldGen.cs:52299-52305`: the trailing `TileFrame` loop runs
        // `CheckTorch`; an unsupported torch dies through `KillTile` with its
        // full drop (`:86178`). The shift must surface that `TorchKill` as an
        // `ObjectDrop` (style = `frame_y / 22`). The loop is the exact C#
        // rectangle `x-1..=x+1`, `y-1..=y+height`.
        let mut w = test_world();
        for (row, fy) in [0i16, 20, 38, 56, 74].iter().enumerate() {
            set_cell(&mut w, 10, 14 + row as i32, 388, 0, *fy);
        }
        // `CheckTallGate`'s top/bottom `SolidTile` anchors (`:52221-52242`):
        // without them the trailing `TileFrame` tears the shifted gate down.
        set_solid(&mut w, 10, 13);
        set_solid(&mut w, 10, 19);
        // In-window unsupported torch (col 11 is inside the C# loop).
        set_cell(&mut w, 11, 15, 4, 0, 22);
        // Outside-window control: col 13 is never visited by the C# loop.
        set_cell(&mut w, 13, 15, 4, 0, 22);
        let mut drops = Vec::new();
        let mut cues = Vec::new();
        let mut rng = UnifiedRandom::new(0);
        let free = |_: i32, _: i32| false;
        assert!(shift_tall_gate(
            &mut w,
            10,
            14,
            false,
            false,
            &free,
            &mut drops,
            None,
            &mut cues,
            &mut rng,
        ));
        assert!(!w.tile(11, 15).unwrap().active(), "the in-window torch popped");
        assert!(w.tile(13, 15).unwrap().active(), "the out-of-window torch survives");
        assert_eq!(
            drops,
            vec![ObjectDrop {
                prefix: None,
                tile_kind: 4,
                x: 11,
                y: 15,
                item: None,
                style: 1,
            }],
            "the trailing TileFrame torch kill rides the drops"
        );
    }

    #[test]
    fn c3012_shift_trapdoor_open_and_close_fold_the_trailing_torch_kills() {
        // Open arm (`WorldGen.cs:52015-52021`): x-1..=x+2, y..=y+2.
        let mut w = test_world();
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            set_cell(&mut w, 10 + dx, 18 + dy, 386, (dx * 18) as i16, (dy * 18) as i16);
        }
        // `CheckTrapDoor`'s side `SolidTile` anchors for the open 387.
        set_solid(&mut w, 9, 19);
        set_solid(&mut w, 12, 19);
        // In-window torch at (12, 20) (the C# rows are y..=y+2 = 18..=20).
        set_cell(&mut w, 12, 20, 4, 0, 44);
        // Outside-window control: row 17 is never visited.
        set_cell(&mut w, 12, 17, 4, 0, 44);
        let mut drops = Vec::new();
        let mut cues = Vec::new();
        let mut rng = UnifiedRandom::new(0);
        let free = |_: i32, _: i32| false;
        let can_kill = |_: &World, _: i32, _: i32| true;
        assert!(shift_trapdoor(
            &mut w,
            10,
            18,
            true,
            -1,
            &free,
            &can_kill,
            &mut drops,
            &mut Vec::new(),
            None,
            &mut cues,
            &mut rng,
        ));
        assert!(!w.tile(12, 20).unwrap().active(), "the in-window torch popped");
        assert!(w.tile(12, 17).unwrap().active(), "the out-of-window torch survives");
        assert_eq!(
            drops,
            vec![ObjectDrop {
                prefix: None,
                tile_kind: 4,
                x: 12,
                y: 20,
                item: None,
                style: 2,
            }],
            "the open arm's trailing torch kill rides the drops"
        );

        // Close arm (`WorldGen.cs:52116-52122`): closed 2×1 pair at (10, 19);
        // the tail rectangle is x-1..=x+2, y-1..=y+2 (rows 18..=21).
        let mut w = test_world();
        set_cell(&mut w, 10, 19, 387, 0, 0);
        set_cell(&mut w, 11, 19, 387, 18, 0);
        // `CheckTrapDoor`'s side `SolidTile` anchors for the closed 386.
        set_solid(&mut w, 9, 19);
        set_solid(&mut w, 12, 19);
        // In-window torch at (12, 20) (row 20 is inside the tail rectangle).
        set_cell(&mut w, 12, 20, 4, 0, 0);
        // Outside-window control: row 22 is never visited.
        set_cell(&mut w, 12, 22, 4, 0, 0);
        let mut drops = Vec::new();
        let mut cues = Vec::new();
        assert!(shift_trapdoor(
            &mut w,
            10,
            19,
            true,
            -1,
            &free,
            &can_kill,
            &mut drops,
            &mut Vec::new(),
            None,
            &mut cues,
            &mut rng,
        ));
        assert!(!w.tile(12, 20).unwrap().active(), "the in-window torch popped");
        assert!(w.tile(12, 22).unwrap().active(), "the out-of-window torch survives");
        assert_eq!(
            drops,
            vec![ObjectDrop {
                prefix: None,
                tile_kind: 4,
                x: 12,
                y: 20,
                item: None,
                style: 0,
            }],
            "the close arm's trailing torch kill rides the drops"
        );
    }

    #[test]
    fn c3012_anchorless_shift_is_destroyed_by_the_trailing_tile_frame() {
        // The trailing `TileFrame` loops run the full `TileFrameImportant`
        // dispatch: `CheckTallGate` (`WorldGen.cs:52221-52242`) tears an
        // anchorless gate down with item 3240.
        let mut w = test_world();
        for (row, fy) in [0i16, 20, 38, 56, 74].iter().enumerate() {
            set_cell(&mut w, 10, 14 + row as i32, 388, 0, *fy);
        }
        let mut drops = Vec::new();
        let mut cues = Vec::new();
        let free = |_: i32, _: i32| false;
        let mut rng = UnifiedRandom::new(0);
        assert!(shift_tall_gate(
            &mut w, 10, 14, false, false, &free, &mut drops, None, &mut cues, &mut rng,
        ));
        assert!(
            w.tile(10, 16).is_none_or(|t| !t.active()),
            "the anchorless gate is torn down"
        );
        assert!(
            drops.iter().any(|d| d.item == Some(3240)),
            "the gate drops 3240: {drops:?}"
        );

        // `CheckTrapDoor` (`WorldGen.cs:52144`): the open 387 needs its side
        // anchors; missing them tears the trapdoor down with item 3239.
        let mut w = test_world();
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            set_cell(&mut w, 10 + dx, 18 + dy, 386, (dx * 18) as i16, (dy * 18) as i16);
        }
        let mut drops = Vec::new();
        let mut cues = Vec::new();
        let can_kill = |_: &World, _: i32, _: i32| true;
        assert!(shift_trapdoor(
            &mut w, 10, 18, true, -1, &free, &can_kill, &mut drops, &mut Vec::new(), None, &mut cues,
            &mut rng,
        ));
        assert!(
            w.tile(10, 19).is_none_or(|t| !t.active()),
            "the anchorless trapdoor is torn down"
        );
        assert!(
            drops.iter().any(|d| d.item == Some(3239)),
            "the trapdoor drops 3239: {drops:?}"
        );
    }

    #[test]
    fn c27867_trapdoor_close_records_the_cut_and_drip_cell_drops() {
        // `WorldGen.cs:52094-52100`: a cut/drip tile in the closing row dies
        // through `KillTile(x + num5, y + num3)` with `noItem: false`, so its
        // `KillTile_DropItems` (`:64489-64493`) drops. The record rides
        // `cell_kills` (the app resolves it through `cell_drops`).
        let mut w = test_world();
        set_cell(&mut w, 10, 19, 387, 0, 0);
        set_cell(&mut w, 11, 19, 387, 18, 0);
        // `CheckTrapDoor`'s side `SolidTile` anchors for the closed 386.
        set_solid(&mut w, 9, 19);
        set_solid(&mut w, 12, 19);
        // A cut tile (3 = grass, frameX 0) in the destination row (row 20).
        set_cell(&mut w, 10, 20, 3, 0, 0);
        let mut drops = Vec::new();
        let mut cell_kills = Vec::new();
        let mut cues = Vec::new();
        let mut rng = UnifiedRandom::new(0);
        let free = |_: i32, _: i32| false;
        let can_kill = |_: &World, _: i32, _: i32| true;
        assert!(shift_trapdoor(
            &mut w,
            10,
            19,
            true,
            -1,
            &free,
            &can_kill,
            &mut drops,
            &mut cell_kills,
            None,
            &mut cues,
            &mut rng,
        ));
        assert!(
            cell_kills.contains(&crate::edit::CellKillEvent {
                x: 10,
                y: 20,
                kind: 3,
                frame_x: 0,
                frame_y: 0,
            }),
            "the cut cell's KillTile_DropItems source rides cell_kills: {cell_kills:?}"
        );
    }

    #[test]
    fn a06_0032_shift_tail_keeps_nested_cell_kills_and_liquid_wakes() {
        // A06-0032 / `WorldGen.cs:52015-52021`, `:52299-52305`: the trailing
        // `TileFrame` loop runs `TileFrameImportant` → `Check*` → `KillTile`
        // (per-cell `KillTile_DropItems`) and the liquid wake
        // (`:82853-82856`). The port kept only `object_drops`; the nested
        // `cell_kills` and the remaining `TileKill` channels must ride out.
        let mut w = test_world();
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            set_cell(&mut w, 10 + dx, 18 + dy, 386, (dx * 18) as i16, (dy * 18) as i16);
        }
        // `CheckTrapDoor`'s side `SolidTile` anchors for the open 387.
        set_solid(&mut w, 9, 19);
        set_solid(&mut w, 12, 19);
        // A grass tuft (3) inside the open arm's tail rect (`x-1..=x+2` =
        // 9..=12, `y..=y+2` = 18..=20) with no matching ground below:
        // `PlantCheck` kills it → nested `KillTile` records `cell_kills`.
        set_cell(&mut w, 12, 20, 3, 0, 0);
        // A liquid cell inside the same rect: `TileFrame` records its wake.
        let li = w.index(9, 20);
        w.tiles[li].liquid = 8;
        let free = |_: i32, _: i32| false;
        let mut rng = UnifiedRandom::new(7);
        let (res, _) = crate::edit::shift_trapdoor(&mut w, 10, 18, true, -1, &free, &mut rng);
        assert!(res.shifted);
        assert!(
            res.cell_kills.contains(&crate::edit::CellKillEvent {
                x: 12,
                y: 20,
                kind: 3,
                frame_x: 0,
                frame_y: 0,
            }),
            "the nested PlantCheck KillTile cell rides cell_kills: {:?}",
            res.cell_kills
        );
        assert!(
            res.tail.liquid_wakes.contains(&(9, 20)),
            "the TileFrame liquid wake rides the tail: {:?}",
            res.tail.liquid_wakes
        );
        assert!(
            res.tail.object_drops.is_empty() && res.tail.cell_kills.is_empty(),
            "the drained channels are not duplicated in tail"
        );

        // Same for `ShiftTallGate`: closed 1x5 gate, tail rect `x-1..=x+1` =
        // 9..=11, `y-1..=y+height` = 13..=19.
        let mut w = test_world();
        for (row, fy) in [0i16, 20, 38, 56, 74].iter().enumerate() {
            set_cell(&mut w, 10, 14 + row as i32, 388, 0, *fy);
        }
        set_solid(&mut w, 10, 13);
        set_solid(&mut w, 10, 19);
        set_cell(&mut w, 11, 16, 3, 0, 0);
        let li = w.index(9, 16);
        w.tiles[li].liquid = 8;
        let (res, _) = crate::edit::shift_tall_gate(&mut w, 10, 14, false, false, &free, &mut rng);
        assert!(res.shifted);
        assert!(
            res.cell_kills.contains(&crate::edit::CellKillEvent {
                x: 11,
                y: 16,
                kind: 3,
                frame_x: 0,
                frame_y: 0,
            }),
            "the tall gate's nested KillTile cell rides cell_kills: {:?}",
            res.cell_kills
        );
        assert!(
            res.tail.liquid_wakes.contains(&(9, 16)),
            "the tall gate's TileFrame liquid wake rides the tail: {:?}",
            res.tail.liquid_wakes
        );
    }
}
