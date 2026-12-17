//! The falling blocks — `WorldGen.SpawnFallingBlockProjectile`
//! (`WorldGen.cs:86039-86090`), `BlockBelowMakesSandFall` (`:86585-86604`),
//! `AllowsSandfall` (`:86612-86624`) and `GetSandfallProjData`
//! (`:86514-86570`). The tile-fall flight is `Projectile.AI_010`'s
//! `ai[0] == 1f` mode (`velocity.Y += 0.41f` per tick).
//!
//! The `TileID.Sets.Falling` kinds: 53 sand, 112 ebonsand, 234 crimsand,
//! 116 pearlsand, 224, 123 silt, 330-333 the snow variants, 495 — verbatim.
//!
//! The trigger runs from the tile-change path (the C# `TileFrame`'s
//! `:81380` check); the spawned projectile rides the app pool's data path
//! (`spawn_falling` → `spawn_with_data_ai`, W4-d1 retire) and the
//! `projectile_ai_falling` arm owns the flight + the landing.

use crate::tile::Tile;
use crate::world::World;

/// `TileID.Sets.Falling` — the kinds that fall when unsupported.
pub const FALLING: [u16; 11] = [53, 234, 112, 116, 224, 123, 330, 331, 332, 333, 495];

pub fn is_falling_kind(kind: u16) -> bool {
    FALLING.contains(&kind)
}

/// `GetSandfallProjData` (`WorldGen.cs:86514-86570`): the falling tile kind →
/// the projectile kind and the contact damage (the default 10; the snow
/// variants 0).
pub fn sandfall_proj_data(tile_kind: u16) -> (u16, i32) {
    match tile_kind {
        112 => (56, 10),
        59 => (39, 10),
        116 => (67, 10),
        123 => (71, 10),
        224 => (179, 10),
        234 => (241, 10),
        330 => (411, 0),
        331 => (412, 0),
        332 => (413, 0),
        333 => (414, 0),
        495 => (812, 10),
        // `default: projType = 31` — the sand ball.
        _ => (31, 10),
    }
}

/// `WorldGen.BlockBelowMakesSandFall` (`WorldGen.cs:86585-86604`): the tile
/// below is inactive; or the two below are inactive and the below is
/// non-solid; or the below is tile 165 (the hardened-sand blend). W4-d1:
/// public — `Kill_ExplodeTiles`'s aiStyle-10 death placement
/// (`Projectile.cs:77537`) reads it too.
pub fn block_below_makes_sand_fall(world: &World, x: i32, y: i32) -> bool {
    if y >= world.height - 1 {
        return false;
    }
    let Some(below) = world.tile(x, y + 1) else {
        return false;
    };
    // `tile.nactive()`: active and not actuator-hidden (`Tile.cs`).
    if !below.active() || below.flags & crate::tile::FLAG_INACTIVE != 0 {
        return true;
    }
    let two_below = world
        .tile(x, y + 2)
        .is_some_and(|t| t.active() && t.flags & crate::tile::FLAG_INACTIVE == 0);
    if !two_below && (!below.active() || !crate::tiledata::TILE_SOLID.has(below.kind)) {
        return true;
    }
    below.active() && below.kind == 165
}

/// `WorldGen.AllowsSandfall` (`WorldGen.cs:86612-86624`): the tile ABOVE the
/// falling block must not be a chest/sensor/statue-anchor (the kinds that
/// sit on sand and must not drop). An absent above cell (out of world) refuses,
/// matching the C# `if (tileTopCache == null) return false;` (`:86614-86617`).
fn allows_sandfall(world: &World, x: i32, y: i32) -> bool {
    let Some(above) = world.tile(x, y - 1) else {
        return false;
    };
    if !above.active() {
        return true;
    }
    // `:86619`: `TileID.Sets.BasicChest` {21,467} + `BasicChestFake`
    // {441,468} + the explicit 323/88/80/77/26/475/470/597. The old port
    // hard-coded 21 and wrongly included 34/72 (neither is in the C# set).
    !(matches!(above.kind, 323 | 88 | 80 | 77 | 26 | 475 | 470 | 597)
        || crate::tiledata::SET_BASIC_CHEST.has(above.kind)
        || crate::tiledata::SET_BASIC_CHEST_FAKE.has(above.kind))
}

/// One falling-tile spawn request: the projectile kind, the contact damage
/// and the spawn pixel position (`i·16 + 8, j·16 + 8`) — the C# `NewProjectile`
/// argument, i.e. a box CENTRE; the app's `spawn_falling` converts it to the
/// top-left `pos` exactly as `Projectile.cs:10876-10877` does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FallSpawn {
    pub proj_kind: u16,
    pub damage: i32,
    pub x: f32,
    pub y: f32,
    pub tile_kind: u16,
}

/// `WorldGen.SpawnFallingBlockProjectile` (`WorldGen.cs:86039-86090`): the
/// checks + `tileCache.ClearTile()` (the caller clears) + the spawn data.
pub fn check_falling(world: &World, x: i32, y: i32) -> Option<FallSpawn> {
    let tile = world.tile(x, y)?;
    // `WorldGen.TileFrame` (`WorldGen.cs:82847-82860`): an inactive tile returns
    // before the `TileID.Sets.Falling` / `SpawnFallingBlockProjectile` call at
    // `:82889`. `Tile.ClearTile` keeps the stale kind, so a cleared sand cell
    // must not spawn a phantom falling block.
    if !tile.active() {
        return None;
    }
    let kind = tile.kind;
    if !is_falling_kind(kind) {
        return None;
    }
    if !block_below_makes_sand_fall(world, x, y) {
        return None;
    }
    if !allows_sandfall(world, x, y) {
        return None;
    }
    let (proj_kind, damage) = sandfall_proj_data(kind);
    Some(FallSpawn {
        proj_kind,
        damage,
        x: x as f32 * 16.0 + 8.0,
        y: y as f32 * 16.0 + 8.0,
        tile_kind: kind,
    })
}

/// `WorldGen.SpawnFallingBlockProjectile`'s client refusal (`WorldGen.cs:87635-
/// 87638`): `if (Main.netMode == 1) return false;` — a client-side break never
/// spawns a local sandfall projectile (the host's spawn is replicated). The
/// pure [`check_falling`] carries no net-mode input (the projectile probe and
/// the tests use it), so the tile-frame/edit callers go through this guard.
pub fn check_falling_for_net(world: &World, x: i32, y: i32, net_mode: u8) -> Option<FallSpawn> {
    if net_mode == 1 {
        return None;
    }
    check_falling(world, x, y)
}

// W4-d1 retired the frozen-tail flight helpers when the natural-fall
// spawner moved to the data path: `projectile_ai_falling` owns that arm's
// gravity ladder and `death_place` owns its landing (the C# placement gate
// is the plain `!Main.tile[x, y].active()` at `Projectile.cs:79255` plus the
// below-tile 314/421/422 + `BlockBelowMakesSandFall` refusals, `:79261-
// 79282`). The old `landed`/`can_place_back` predicates were dead — the
// `falling_tile` field stays `None` on every slot
// (`projectile_ai_falling.rs:20-21`) — and contradicted that gate, so they
// are removed. The two data constants below stay (`TIME_LEFT_DEFAULT` is the
// app's `SetDefaults` timeLeft).

/// The tile-fall flight: `AI_010`'s `ai[0] == 1f` mode — `velocity.Y +=
/// 0.41f` per tick, the landing when the tile below is solid.
pub const TILE_FALL_GRAVITY: f32 = 0.41;

/// The falling projectile's `SetDefaults` `timeLeft` (3600).
pub const TIME_LEFT_DEFAULT: i32 = 3600;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::{FLAG_ACTIVE, Tile};
    use crate::tiledata::TILE_SOLID;

    fn world() -> World {
        World::new("t".into(), 64, 64)
    }

    fn put(w: &mut World, x: i32, y: i32, kind: u16) {
        let i = w.index(x, y);
        w.tiles[i] = Tile {
            kind,
            ..Default::default()
        };
        w.tiles[i].flags |= FLAG_ACTIVE;
    }

    #[test]
    fn the_sand_with_air_below_spawns_the_sandball() {
        let mut w = world();
        put(&mut w, 10, 20, 53); // sand, air below
        let spawn = check_falling(&w, 10, 20).unwrap();
        assert_eq!(spawn.proj_kind, 31, "the default sand ball (`:86570`)");
        assert_eq!(spawn.damage, 10);
        assert_eq!(spawn.x, 10.0 * 16.0 + 8.0);
        assert_eq!(spawn.tile_kind, 53);
    }

    #[test]
    fn the_sand_on_solid_ground_does_not_fall() {
        let mut w = world();
        put(&mut w, 10, 20, 53);
        put(&mut w, 10, 21, 1); // stone below
        assert!(check_falling(&w, 10, 20).is_none());
    }

    #[test]
    fn the_hardened_sand_blend_below_makes_sand_fall() {
        let mut w = world();
        put(&mut w, 10, 20, 53);
        put(&mut w, 10, 21, 165); // the blend below
        assert!(check_falling(&w, 10, 20).is_some(), "tile 165 below");
    }

    #[test]
    fn the_sandfall_data_map_is_verbatim() {
        assert_eq!(sandfall_proj_data(112), (56, 10));
        assert_eq!(sandfall_proj_data(59), (39, 10));
        assert_eq!(sandfall_proj_data(234), (241, 10));
        assert_eq!(sandfall_proj_data(116), (67, 10), "pearlsand");
        assert_eq!(sandfall_proj_data(330), (411, 0), "the snow variants dmg 0");
        assert_eq!(sandfall_proj_data(333), (414, 0));
        assert_eq!(sandfall_proj_data(495), (812, 10));
        assert_eq!(sandfall_proj_data(53), (31, 10), "the default sand ball");
    }

    #[test]
    fn the_sand_under_a_chest_does_not_fall() {
        let mut w = world();
        put(&mut w, 10, 20, 53);
        put(&mut w, 10, 19, 21); // a chest above blocks the fall
        assert!(check_falling(&w, 10, 20).is_none(), "`AllowsSandfall`");
    }

    /// `AllowsSandfall` (`WorldGen.cs:86619`): the blocker set is
    /// `BasicChest` {21,467} + `BasicChestFake` {441,468} + the explicit
    /// 323/88/80/77/26/475/470/597. 34 and 72 are NOT in the C# set — the
    /// old hard-coded arm falsely blocked them.
    #[test]
    fn the_sandfall_blocker_set_is_the_csharp_chest_set_plus_the_explicit_kinds() {
        for kind in [21u16, 467, 441, 468, 323, 88, 80, 77, 26, 475, 470, 597] {
            let mut w = world();
            put(&mut w, 10, 20, 53);
            put(&mut w, 10, 19, kind);
            assert!(
                check_falling(&w, 10, 20).is_none(),
                "{kind} is a C# sandfall blocker"
            );
        }
        for kind in [34u16, 72] {
            let mut w = world();
            put(&mut w, 10, 20, 53);
            put(&mut w, 10, 19, kind);
            assert!(
                check_falling(&w, 10, 20).is_some(),
                "{kind} is not in the C# blocker set"
            );
        }
    }

    #[test]
    fn the_falling_set_is_verbatim() {
        for kind in FALLING {
            assert!(is_falling_kind(kind));
        }
        assert!(!is_falling_kind(1));
        assert!(TILE_SOLID.has(53), "the sand is solid");
    }

    /// `WorldGen.TileFrame` (`WorldGen.cs:82847-82860`) returns before
    /// `SpawnFallingBlockProjectile` (`:82889`) when `!tile.active()`;
    /// `Tile.ClearTile` (`Tile.cs:123-128`) keeps the stale `type`, so a
    /// cleared sand cell must not spawn a phantom falling block.
    #[test]
    fn an_inactive_tile_with_a_stale_sand_kind_does_not_fall() {
        let mut w = world();
        put(&mut w, 10, 20, 53);
        w.tiles[w.index(10, 20)].clear_tile();
        assert!(!w.tiles[w.index(10, 20)].active());
        assert_eq!(w.tiles[w.index(10, 20)].kind, 53, "the kind survives");
        assert!(check_falling(&w, 10, 20).is_none());
    }
}
