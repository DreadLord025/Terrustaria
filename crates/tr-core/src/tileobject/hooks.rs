//! The generated `TileObjectData` hook bodies (B2-4).
//!
//! `tools/GenTileObjectData/gen.py` emits `hook: Some(<this module's fn>)` for
//! the two runtime checks whose bodies are pure world-state reads, so the
//! `CanPlace`/`Place` hook branches in [`super::can_place`] actually run:
//!
//! * [`can_place_projectile_pressure_pad`] — `WorldGen.CanPlaceProjectilePressurePad`
//!   (`WorldGen.cs:86302-86336`), the projectile pressure pad 442's direction
//!   gate (`TileObjectData.cs:4643`, `badReturn = -1`).
//! * [`pylon_check_if_can_place`] — `TETeleportationPylon.PlacementPreviewHook_CheckIfCanPlace`
//!   (`TETeleportationPylon.cs:153-161`), the "one pylon per type" refusal
//!   (`TileObjectData.cs:3420`, `badReturn = 1`).
//!
//! Every other generated hook (chests, tile entities, plants) reads runtime
//! state outside this unit and keeps its documented `hook: None` callback seam.

use crate::tiledata as td;
use crate::world::World;

/// `WorldGen.CheckProjectilePressurePad_GetPossiblePlacementDirections`
/// (`WorldGen.cs:86220-86300`) — which sides of `(x, y)` can carry a
/// projectile pressure pad. Returns `(can_up, can_left, can_right, can_down)`
/// in the C# out-parameter order.
fn possible_pressure_pad_directions(world: &World, x: i32, y: i32) -> (bool, bool, bool, bool) {
    let above = world.tile(x, y - 1);
    let below = world.tile(x, y + 1);
    let left = world.tile(x - 1, y);
    let right = world.tile(x + 1, y);
    let below_left = world.tile(x - 1, y + 1);
    let below_right = world.tile(x + 1, y + 1);
    let above_left = world.tile(x - 1, y - 1);
    let above_right = world.tile(x + 1, y - 1);

    // :86235-86240 — `num` = below, `num2` = above, `num3` = left, `num4` =
    // right; the tree slots carry the four diagonals.
    let mut num = -1i32;
    let mut num2 = -1i32;
    let mut num3 = -1i32;
    let mut num4 = -1i32;
    let mut tree = -1i32;
    let mut tree2 = -1i32;
    let mut tree3 = -1i32;
    let mut tree4 = -1i32;
    if let Some(t) = above {
        if super::nactive(t) && !t.bottom_slope() {
            num2 = t.kind as i32;
        }
    }
    if let Some(t) = below {
        if super::nactive(t) && !t.half_brick() && !t.top_slope() {
            num = t.kind as i32;
        }
    }
    if let Some(t) = left {
        if super::nactive(t) && (t.slope() == 0 || t.slope() % 2 != 1) {
            num3 = t.kind as i32;
        }
    }
    if let Some(t) = right {
        if super::nactive(t) && (t.slope() == 0 || t.slope() % 2 != 0) {
            num4 = t.kind as i32;
        }
    }
    if let Some(t) = below_left {
        if super::nactive(t) {
            tree = t.kind as i32;
        }
    }
    if let Some(t) = below_right {
        if super::nactive(t) {
            tree2 = t.kind as i32;
        }
    }
    if let Some(t) = above_left {
        if super::nactive(t) {
            tree3 = t.kind as i32;
        }
    }
    if let Some(t) = above_right {
        if super::nactive(t) {
            tree4 = t.kind as i32;
        }
    }

    let solid = |kind: i32| kind >= 0 && td::TILE_SOLID.has(kind as u16);
    let no_attach = |kind: i32| kind >= 0 && crate::torch::no_attach_pub(kind as u16);
    let is_platform = |kind: i32| kind >= 0 && td::SET_PLATFORMS.has(kind as u16);
    let is_beam = |kind: i32| kind >= 0 && td::SET_IS_BEAM.has(kind as u16);
    let is_tree = |kind: i32| kind >= 0 && td::SET_IS_A_TREE_TRUNK.has(kind as u16);

    let mut can_up = false;
    let mut can_left = false;
    let mut can_right = false;
    let mut can_down = false;

    // :86280-86284 — below.
    if let Some(t) = below {
        if solid(num)
            && (!no_attach(num) || is_platform(num))
            && (t.bottom_slope() || t.slope() == 0)
            && !t.half_brick()
        {
            can_down = true;
        }
    }
    // :86285-86288 — above.
    if let Some(t) = above {
        if solid(num2)
            && (!no_attach(num2) || (is_platform(num2) && t.half_brick()))
            && (t.top_slope() || t.slope() == 0 || t.half_brick())
        {
            can_up = true;
        }
    }
    // :86289-86292 — left.
    if let Some(t) = left {
        if (solid(num3)
            && !no_attach(num3)
            && (t.left_slope() || t.slope() == 0)
            && !t.half_brick())
            || is_beam(num3)
            || (is_tree(num3) && is_tree(tree3) && is_tree(tree))
        {
            can_left = true;
        }
    }
    // :86293-86296 — right.
    if let Some(t) = right {
        if (solid(num4)
            && !no_attach(num4)
            && (t.right_slope() || t.slope() == 0)
            && !t.half_brick())
            || is_beam(num4)
            || (is_tree(num4) && is_tree(tree4) && is_tree(tree2))
        {
            can_right = true;
        }
    }

    (can_up, can_left, can_right, can_down)
}

/// `WorldGen.CanPlaceProjectilePressurePad(x, y, type, style, direction,
/// alternate)` (`WorldGen.cs:86302-86336`). Returns `-1` (the def's
/// `badReturn`, `TileObjectData.cs:4643`) when the requested alternate's side
/// is not a valid support; otherwise `style` (the C# returns the style
/// unchanged).
pub(crate) fn can_place_projectile_pressure_pad(
    world: &World,
    x: i32,
    y: i32,
    _kind: u16,
    style: i32,
    _direction: i32,
    alternate: i32,
) -> i32 {
    let (can_up, can_left, can_right, can_down) = possible_pressure_pad_directions(world, x, y);
    if !can_up && !can_down && !can_left && !can_right {
        return -1;
    }
    // :86310-86331 — alternate 0..3 selects down/up/left/right; any other
    // value falls through both the skip and the switch (C# has no default).
    let supported = match alternate {
        0 => can_down,
        1 => can_up,
        2 => can_left,
        3 => can_right,
        _ => true,
    };
    if supported {
        style
    } else {
        -1
    }
}

/// `TETeleportationPylon.PlacementPreviewHook_CheckIfCanPlace`
/// (`TETeleportationPylon.cs:153-161`): `1` when a pylon of the requested
/// style already exists, else `0`. `Main.PylonSystem.HasPylonOfType` is a
/// tile-entity cache derived from the active pylon tiles; the port answers the
/// same question from the tiles (`IsTileValidForEntity`'s `frameY == 0 &&
/// frameX % 54 == 0`, `:135-139`), which also covers a pylon placed before its
/// entity book entry is wired.
///
/// Performance risk: this is an O(width*height) tile scan per `CanPlace` test
/// of a pylon (a 8400x2400 world is ~20M cells). Acceptable today — pylon
/// placement is a click and there is no placement preview loop — but a preview
/// consumer or a fast-path must switch to a `PylonSystem`-style type->position
/// book (the TE book already exists, this hook simply cannot rely on the
/// after-placement hook yet). See review P2-4.
pub(crate) fn pylon_check_if_can_place(
    world: &World,
    _x: i32,
    _y: i32,
    _kind: u16,
    style: i32,
    _direction: i32,
    _alternate: i32,
) -> i32 {
    // `GetPylonTypeFromPylonTileStyle(style)` is `(TeleportPylonType)style`
    // (`:170-173`); an out-of-range style cannot match a placed pylon.
    if crate::pylons::PylonType::from_tile_style(style).is_none() {
        return 0;
    }
    let already = world.tiles.iter().any(|t| {
        t.active()
            && t.kind == 597
            && t.frame_y == 0
            && (t.frame_x as i32) % 54 == 0
            && (t.frame_x as i32) / 54 == style
    });
    if already {
        1
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::{Tile, FLAG_ACTIVE, FLAG_INACTIVE};

    fn put(world: &mut World, x: i32, y: i32, kind: u16, inactive: bool) {
        let i = world.index(x, y);
        world.tiles[i] = Tile {
            kind,
            ..Default::default()
        };
        world.tiles[i].flags |= FLAG_ACTIVE;
        if inactive {
            world.tiles[i].flags |= FLAG_INACTIVE;
        }
    }

    /// B2-4 / review P2-1: `WorldGen.cs:86243-86272` reads `nactive()`, so an
    /// actuated (active but `inActive`) support must NOT enable a direction.
    #[test]
    fn b2_4_pad_directions_use_nactive_not_active() {
        let mut live = World::new("t".into(), 16, 16);
        put(&mut live, 5, 6, 1, false); // live dirt below
        assert_eq!(
            possible_pressure_pad_directions(&live, 5, 5),
            (false, false, false, true),
            "live solid below enables only can_down"
        );

        let mut actuated = World::new("t".into(), 16, 16);
        put(&mut actuated, 5, 6, 1, true); // active but inActive
        assert_eq!(
            possible_pressure_pad_directions(&actuated, 5, 5),
            (false, false, false, false),
            "actuated solid below is not a support (nactive)"
        );
    }
}
