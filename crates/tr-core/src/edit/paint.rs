//! The paint/coating tile writes — `WorldGen.paintTile` / `paintWall` /
//! `paintCoatTile` / `paintCoatWall` (`WorldGen.cs:44548-44690`), the world
//! halves only. The dust effects (`paintEffect` :44502-44524 /
//! `paintCoatEffect` :44525-44546) and the net 63/64 broadcasts are app-side
//! (`world_sim/editing/auto_paint.rs`); the core returns the OLD colour so
//! the caller can spawn the effect (`paintEffect` reads no tile state, so
//! the write-then-effect order is observation-identical to the C#'s
//! effect-then-write for tiles; walls keep the C# write→net→effect order
//! app-side).

use crate::tile::FLAG_FULLBRIGHT;
use crate::world::World;

/// `WorldGen.paintTile` (`WorldGen.cs:44548-44570`): null/inactive refuses,
/// the same colour refuses, else the paint byte is written. `Some(old)` =
/// the write landed (the caller spawns `paintEffect(x, y, color, old)` and
/// the net 63 record); `None` = refused.
pub fn paint_tile(world: &mut World, x: i32, y: i32, color: u8) -> Option<u8> {
    let t = world.tile(x, y)?;
    if !t.active() {
        return None;
    }
    let old = t.paint();
    if old == color {
        return None;
    }
    world.tile_mut(x, y)?.set_paint(color);
    Some(old)
}

/// `WorldGen.paintWall` (`WorldGen.cs:44668-44690`): a wall-less cell
/// refuses, the same colour refuses, else the wall paint byte is written.
/// The C# broadcasts BEFORE the effect here (the tile twin effects first) —
/// the caller keeps that order.
pub fn paint_wall(world: &mut World, x: i32, y: i32, color: u8) -> Option<u8> {
    let t = world.tile(x, y)?;
    if t.wall == 0 {
        return None;
    }
    let old = world.wall_paint(x, y);
    if old == color {
        return None;
    }
    world.set_wall_paint(x, y, color);
    Some(old)
}

/// `WorldGen.paintCoatTile` (`WorldGen.cs:44572-44618`): the Glow (1) /
/// Echo (2) coating bits, the scraper clear (0). The 0/2 arms re-frame
/// through `SquareTileFrame(x, y, resetFrame: false)` (`:44591`/`:44606`) —
/// exactly nine `TileFrame` calls (`WorldGen.cs:81694-81705`), so the port
/// uses [`super::actuation_square_frame_3x3`] (the 3×3 cascade tail,
/// a18-ptx1-2; the radius-2 variant cleared paint on ring cells the C#
/// never visits). The cascade's object drops (`CheckTorch` -> `KillTile`,
/// `:87772` -> `:64584`) ride back to the caller for the app item spawn
/// (c27771/c27772/c27773); [`paint_coat_tile`] is the bool-only facade.
/// `rng` is the caller's ACTIVE `genRand` stream (`Main.rand`) the
/// `SquareTileFrame` dispatch draws from.
pub fn paint_coat_tile_drops(
    world: &mut World,
    x: i32,
    y: i32,
    id: u8,
    rng: &mut crate::UnifiedRandom,
) -> (bool, Vec<super::ObjectDrop>) {
    let (applied, kill) = paint_coat_tile_kill(world, x, y, id, rng);
    (applied, kill.object_drops)
}

/// A06-0032 — [`paint_coat_tile_drops`] returning the WHOLE `TileKill` of the
/// 0/2 arm's 3×3 `SquareTileFrame` cascade (`cell_kills`, check-level
/// `events`, `liquid_wakes`, ... — the nested `Check*` → `KillTile` channels
/// C# spawns inline, `WorldGen.cs:64489-64492`, `:82853-82856`).
pub fn paint_coat_tile_kill(
    world: &mut World,
    x: i32,
    y: i32,
    id: u8,
    rng: &mut crate::UnifiedRandom,
) -> (bool, super::TileKill) {
    let Some(t) = world.tile(x, y) else {
        return (false, super::TileKill::default());
    };
    if !t.active() {
        return (false, super::TileKill::default());
    }
    let mut kill = super::TileKill::default();
    match id {
        0 => {
            if !t.fullbright_block() && !world.invisible_block(x, y) {
                return (false, kill);
            }
            let i = world.index(x, y);
            world.tiles[i].flags &= !FLAG_FULLBRIGHT;
            world.set_invisible_block(x, y, false);
            kill = super::actuation_square_frame_3x3_record(world, x, y, rng);
        }
        1 => {
            if t.fullbright_block() {
                return (false, kill);
            }
            let i = world.index(x, y);
            world.tiles[i].flags |= FLAG_FULLBRIGHT;
        }
        2 => {
            if world.invisible_block(x, y) {
                return (false, kill);
            }
            world.set_invisible_block(x, y, true);
            kill = super::actuation_square_frame_3x3_record(world, x, y, rng);
        }
        _ => return (false, kill),
    }
    (true, kill)
}

/// Bool-only [`paint_coat_tile_drops`] facade (the worldgen `paintCoatTile(0)`
/// callers own no item sink; the app paint paths must use the drops form).
pub fn paint_coat_tile(
    world: &mut World,
    x: i32,
    y: i32,
    id: u8,
    rng: &mut crate::UnifiedRandom,
) -> bool {
    paint_coat_tile_drops(world, x, y, id, rng).0
}

/// `WorldGen.paintCoatWall` (`WorldGen.cs:44620-44666`): the wall twin.
/// The 0/2 arms' `SquareWallFrame(x, y, resetFrame: false)`
/// (`:44639`/`:44654`) is the WALL-ONLY 3x3 walk (`:81707-81718` = nine
/// `Framing.WallFrame` calls), so the port uses `reframe_walls_area`
/// radius-1 reset-false (the `edit/wall.rs` convention): it frames no
/// tiles and runs no `CheckTorch`, matching the C# — the old combined
/// `reframe_area` re-framed the tiles and could pop a support-less torch
/// from the square (MED a18-ptx1-1).
pub fn paint_coat_wall(world: &mut World, x: i32, y: i32, id: u8) -> bool {
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    if t.wall == 0 {
        return false;
    }
    match id {
        0 => {
            if !world.fullbright_wall(x, y) && !world.invisible_wall(x, y) {
                return false;
            }
            world.set_fullbright_wall(x, y, false);
            world.set_invisible_wall(x, y, false);
            crate::framing::reframe_walls_area(world, x, y, 1, false);
        }
        1 => {
            if world.fullbright_wall(x, y) {
                return false;
            }
            world.set_fullbright_wall(x, y, true);
        }
        2 => {
            if world.invisible_wall(x, y) {
                return false;
            }
            world.set_invisible_wall(x, y, true);
            crate::framing::reframe_walls_area(world, x, y, 1, false);
        }
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::{Tile, FLAG_ACTIVE};

    fn world() -> World {
        let mut w = World::new("t".into(), 40, 40);
        let i = w.index(10, 19);
        w.tiles[i] = Tile {
            kind: 1,
            wall: 4,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
        w
    }

    /// `paintTile` refuses the same colour and the inactive cell, writes
    /// otherwise and reports the old byte (`WorldGen.cs:44551-44564`).
    #[test]
    fn w4_g80_paint_tile_writes_and_refuses_the_same_colour() {
        let mut w = world();
        assert_eq!(paint_tile(&mut w, 10, 19, 1), Some(0));
        assert_eq!(w.tile(10, 19).unwrap().paint(), 1);
        assert_eq!(paint_tile(&mut w, 10, 19, 1), None, "same colour refuses");
        assert_eq!(paint_tile(&mut w, 10, 19, 2), Some(1));
        let i = w.index(10, 19);
        w.tiles[i].flags &= !FLAG_ACTIVE;
        assert_eq!(paint_tile(&mut w, 10, 19, 3), None, "inactive refuses");
        // Every C# entry starts with `tile == null` (`WorldGen.cs:44551`);
        // the port's `world.tile(x, y)?` is the out-of-bounds refusal.
        assert_eq!(paint_tile(&mut w, -1, 19, 1), None, "out of bounds refuses");
    }

    /// `paintWall` needs a wall, refuses the same colour
    /// (`WorldGen.cs:44671-44680`).
    #[test]
    fn w4_g80_paint_wall_needs_a_wall_and_refuses_the_same_colour() {
        let mut w = world();
        assert_eq!(paint_wall(&mut w, 10, 19, 7), Some(0));
        assert_eq!(w.wall_paint(10, 19), 7);
        assert_eq!(paint_wall(&mut w, 10, 19, 7), None);
        assert_eq!(paint_wall(&mut w, 11, 19, 7), None, "wall-less refuses");
        // `tile == null` (`WorldGen.cs:44671`) — the OOB guard.
        assert_eq!(paint_wall(&mut w, 40, 19, 7), None, "out of bounds refuses");
    }

    /// A marker tile standing in for the object the re-frame walks.
    fn block(w: &mut World, x: i32, y: i32, kind: u16) {
        let i = w.index(x, y);
        w.tiles[i] = Tile {
            kind,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
    }

    fn frame_of(w: &World, x: i32, y: i32) -> (i16, i16) {
        let t = w.tile(x, y).unwrap();
        (t.frame_x, t.frame_y)
    }

    /// The coating bits: Glow sets fullbright, Echo sets invisible, the
    /// second apply refuses, the scraper (0) clears both
    /// (`WorldGen.cs:44580-44608`). Only the 0/2 arms re-frame
    /// (`SquareTileFrame(x, y, resetFrame: false)` at `:44591`/`:44606`);
    /// the Glow arm (`:44593-44599`) writes no frame — pinned with a stale
    /// frame marker and a support-less torch inside the 3x3.
    #[test]
    fn w4_g80_the_coating_bits_set_refuse_and_clear() {
        let mut w = world();
        // Support-less torch in the 3x3 (kind 4, no wall): the 0/2 arms'
        // re-frame runs `CheckTorch` and pops it, the Glow arm does not.
        block(&mut w, 9, 18, 4);
        // Frame-important-looking neighbour with a stale frame: the 0/2
        // arms re-derive it from the stored variant, the Glow arm leaves it.
        block(&mut w, 11, 19, 1);
        let mi = w.index(11, 19);
        w.tiles[mi].frame_x = 99;
        w.tiles[mi].frame_y = 99;

        let mut rng = crate::UnifiedRandom::new(0);
        assert!(paint_coat_tile(&mut w, 10, 19, 1, &mut rng));
        assert!(w.tile(10, 19).unwrap().fullbright_block());
        assert_eq!(frame_of(&w, 11, 19), (99, 99), "Glow writes no frame");
        assert!(w.tile(9, 18).unwrap().active(), "Glow keeps the torch");
        assert!(!paint_coat_tile(&mut w, 10, 19, 1, &mut rng), "already coated");
        let (echoed, echo_drops) = paint_coat_tile_drops(&mut w, 10, 19, 2, &mut rng);
        assert!(echoed);
        assert!(w.invisible_block(10, 19));
        assert_ne!(frame_of(&w, 11, 19), (99, 99), "Echo re-frames the 3x3");
        assert!(!w.tile(9, 18).unwrap().active(), "Echo pops the torch");
        assert_eq!(echo_drops.len(), 1, "the popped torch rides one ObjectDrop");
        assert_eq!(
            (echo_drops[0].tile_kind, echo_drops[0].x, echo_drops[0].y),
            (4, 9, 18)
        );
        assert!(!paint_coat_tile(&mut w, 10, 19, 2, &mut rng));
        // Re-seed the markers for the scraper arm.
        block(&mut w, 9, 18, 4);
        w.tiles[mi].frame_x = 99;
        w.tiles[mi].frame_y = 99;
        let (cleared, clear_drops) = paint_coat_tile_drops(&mut w, 10, 19, 0, &mut rng);
        assert!(cleared, "the scraper clears");
        assert!(!w.tile(10, 19).unwrap().fullbright_block());
        assert!(!w.invisible_block(10, 19));
        assert_ne!(frame_of(&w, 11, 19), (99, 99), "the scraper re-frames");
        assert!(
            !w.tile(9, 18).unwrap().active(),
            "the scraper pops the torch"
        );
        assert_eq!(clear_drops.len(), 1, "the scraper's popped torch drop rides back");
        assert_eq!(
            (clear_drops[0].tile_kind, clear_drops[0].x, clear_drops[0].y),
            (4, 9, 18)
        );
        assert!(!paint_coat_tile(&mut w, 10, 19, 0, &mut rng), "nothing left to clear");
        assert!(!paint_coat_tile(&mut w, 10, 19, 3, &mut rng), "unknown id refuses");
        // `tile == null` (`WorldGen.cs:44575`) — the OOB guard.
        assert!(!paint_coat_tile(&mut w, -1, 19, 1, &mut rng), "out of bounds refuses");
    }

    /// The wall coating twin (`WorldGen.cs:44628-44655`). `SquareWallFrame`
    /// (`:44639`/`:44654`) is the wall-only walk: it frames no tiles and
    /// runs no `CheckTorch` — a support-less torch in the square survives.
    #[test]
    fn w4_g80_the_wall_coating_bits_set_refuse_and_clear() {
        let mut w = world();
        // Tile frame marker inside the 3x3: the wall halves must not frame it.
        block(&mut w, 9, 20, 1);
        let mi = w.index(9, 20);
        w.tiles[mi].frame_x = 99;
        w.tiles[mi].frame_y = 99;
        // Support-less torch in the 3x3: `SquareWallFrame` never touches it.
        block(&mut w, 11, 20, 4);
        // Ring at distance 2: outside the radius-1 square, stays untouched.
        block(&mut w, 8, 19, 4);

        assert!(paint_coat_wall(&mut w, 10, 19, 1));
        assert!(w.fullbright_wall(10, 19));
        assert!(!paint_coat_wall(&mut w, 10, 19, 1));
        assert!(paint_coat_wall(&mut w, 10, 19, 2));
        assert!(w.invisible_wall(10, 19));
        assert_eq!(frame_of(&w, 9, 20), (99, 99), "the wall half frames no tile");
        assert!(w.tile(11, 20).unwrap().active(), "no torch check on a wall");
        assert!(paint_coat_wall(&mut w, 10, 19, 0));
        assert!(!w.fullbright_wall(10, 19) && !w.invisible_wall(10, 19));
        assert_eq!(frame_of(&w, 9, 20), (99, 99), "the scraper frames no tile");
        assert!(
            w.tile(11, 20).unwrap().active(),
            "the wall scraper keeps the torch"
        );
        assert!(
            w.tile(8, 19).unwrap().active(),
            "distance-2 ring untouched"
        );
        assert!(!paint_coat_wall(&mut w, 11, 19, 1), "wall-less refuses");
        // The wall witness's unknown-id default arm (`WorldGen.cs:44630-44631`).
        assert!(!paint_coat_wall(&mut w, 10, 19, 3), "unknown id refuses");
        // Nothing left to clear (`WorldGen.cs:44633-44636`).
        assert!(!paint_coat_wall(&mut w, 10, 19, 0), "nothing left to clear");
        // `tile == null` (`WorldGen.cs:44625`) — the OOB guard.
        assert!(!paint_coat_wall(&mut w, 40, 19, 1), "out of bounds refuses");
    }
}
