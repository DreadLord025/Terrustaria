//! Shared trap-pass helpers: `WorldGen.IsTileNearby` (`:8810`, shared with
//! the Spawn Point pass) and `WorldGen.oceanDepths` (`:10989-11000`, shared
//! with the Piles pass).
//!
//! The live `Traps` pass (`WorldGen.cs:18786-18916`) is
//! `structures::pass_traps` with its own `place_trap`/`place_sand_trap`; the
//! old private duplicate here (`placeTrap`/`PlaceSandTrap` copies) was dead
//! and drifted from C#, so it was removed (A5 C1147).

use crate::world::World;

/// `WorldGen.IsTileNearby` (`WorldGen.cs:8810`). Shared with the
/// Spawn Point pass (W4-d104 pass 36).
pub(crate) fn is_tile_nearby(world: &World, x: i32, y: i32, kind: u16, distance: i32) -> bool {
    let step = if kind == 235 { 3 } else { 1 };
    let mut i = x - distance;
    while i <= x + distance {
        for j in (y - distance)..=(y + distance) {
            if world.tile(i, j).is_some_and(|t| t.active() && t.kind == kind) {
                return true;
            }
        }
        i += step;
    }
    false
}

/// `WorldGen.oceanDepths` (`WorldGen.cs:10989-11000`) - the trap
/// scatter's ocean re-roll. Shared with the Piles pass (W4-d104 pass 35).
pub(crate) fn ocean_depths_trap(world: &World, x: i32, y: i32, ocean_level: f64) -> bool {
    if y as f64 > ocean_level {
        return false;
    }
    x < 380 || x > world.width - 380
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A5 C1147: `traps.rs` owns only the two shared helpers; the dead
    /// `place_trap`/`place_sand_trap` duplicate lives in `structures.rs`
    /// (`structures::pass_traps`) and must not come back here.
    #[test]
    fn a5_c1147_traps_dead_duplicate_removed() {
        let src = include_str!("traps.rs").replace("\r\n", "\n");
        // Scan only the production half so this test's own literals do not match.
        let body = &src[..src.find("#[cfg(test)]").expect("test module marker")];
        assert!(!body.contains("fn place_trap("), "dead place_trap copy is gone");
        assert!(
            !body.contains("fn place_sand_trap("),
            "dead place_sand_trap copy is gone"
        );
        assert!(!body.contains("fn trap_dart("), "dead trap_dart copy is gone");
        assert!(!body.contains("fn trap_boulder("), "dead trap_boulder copy is gone");
        assert!(
            !body.contains("fn trap_explosive("),
            "dead trap_explosive copy is gone"
        );
        assert!(!body.contains("fn trap_geyser("), "dead trap_geyser copy is gone");
        assert!(body.contains("pub(crate) fn is_tile_nearby("), "shared helper kept");
        assert!(body.contains("pub(crate) fn ocean_depths_trap("), "shared helper kept");
        // Live owner still has the pass and both trap writers.
        let structures = include_str!("structures.rs");
        assert!(structures.contains("pub(crate) fn pass_traps("), "live pass owner");
        assert!(structures.contains("fn place_trap("), "live place_trap owner");
        assert!(structures.contains("fn place_sand_trap("), "live place_sand_trap owner");
    }

    #[test]
    fn is_tile_nearby_and_ocean_depths_still_work() {
        use crate::tile::{Tile, FLAG_ACTIVE};
        let mut w = World::new("traps-helpers".into(), 1000, 100);
        let i = w.index(500, 50);
        w.tiles[i] = Tile {
            kind: 379,
            flags: FLAG_ACTIVE,
            ..Default::default()
        };
        assert!(is_tile_nearby(&w, 490, 50, 379, 10));
        assert!(!is_tile_nearby(&w, 489, 50, 379, 10));
        assert!(ocean_depths_trap(&w, 100, 10, 50.0));
        assert!(!ocean_depths_trap(&w, 500, 10, 50.0));
        assert!(!ocean_depths_trap(&w, 100, 60, 50.0));
    }
}
