//! The generated `TileObjectData` hook bodies (B2-4).
//!
//! `tools/GenTileObjectData/gen.py` emits `hook: Some(<this module's fn>)` for
//! the runtime checks whose bodies are pure world-state reads, so the
//! `CanPlace`/`Place` hook branches in [`super::can_place`] actually run:
//!
//! * [`can_place_projectile_pressure_pad`] — `WorldGen.CanPlaceProjectilePressurePad`
//!   (`WorldGen.cs:87896-87931`), the projectile pressure pad 442's direction
//!   gate (`ObjectData/TileObjectData.cs:4644`, `badReturn = -1`).
//! * [`pylon_check_if_can_place`] — `TETeleportationPylon.PlacementPreviewHook_CheckIfCanPlace`
//!   (`TETeleportationPylon.cs:154-162`), the "one pylon per type" refusal
//!   (`ObjectData/TileObjectData.cs:3421`, `badReturn = 1`).
//! * [`plant_check_can_place_hook`] — `WorldGen.PlantCheck_CanPlaceHook`
//!   (`WorldGen.cs:82024-82052`), the plant host table (3/24/61/71/73/74/110/
//!   113/201/637; audit 4 c29325/c29361).
//!
//! Every other generated hook (chests, tile entities) reads runtime state
//! outside this unit and keeps its documented `hook: None` callback seam.

use crate::tiledata as td;
use crate::world::World;

/// `WorldGen.CheckProjectilePressurePad_GetPossiblePlacementDirections`
/// (`WorldGen.cs:87814-87885`) — which sides of `(x, y)` can carry a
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

    // :87820-87836 — `num` = below, `num2` = above, `num3` = left, `num4` =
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

    // :87869-87872 — below.
    if let Some(t) = below {
        if solid(num)
            && (!no_attach(num) || is_platform(num))
            && (t.bottom_slope() || t.slope() == 0)
            && !t.half_brick()
        {
            can_down = true;
        }
    }
    // :87873-87876 — above.
    if let Some(t) = above {
        if solid(num2)
            && (!no_attach(num2) || (is_platform(num2) && t.half_brick()))
            && (t.top_slope() || t.slope() == 0 || t.half_brick())
        {
            can_up = true;
        }
    }
    // :87877-87880 — left.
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
    // :87881-87884 — right.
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
/// alternate)` (`WorldGen.cs:87896-87931`). Returns `-1` (the def's
/// `badReturn`, `ObjectData/TileObjectData.cs:4644`) when the requested alternate's side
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
    // :87899-87929 — alternate 0..3 selects down/up/left/right; any other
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
/// (`TETeleportationPylon.cs:154-162`): `1` when a pylon of the requested
/// style already exists, else `0`. `Main.PylonSystem.HasPylonOfType`
/// (`TeleportPylonsSystem.cs:41-44`) asks the pylon type->position book that
/// `UpdatePylonsListAndBroadcastChanges` (`:60-75`) builds from the
/// `TETeleportationPylon` tile-entity book, so this hook asks the same book
/// ([`crate::pylons::scan_pylons`]) rather than walking every world tile
/// (audit a18-h1-1: the previous `world.tiles` scan was an O(width*height)
/// pass — ~20M cells per 3x4-def anchor).
///
/// The requested `style` is `GetPylonTypeFromPylonTileStyle(style)` — the
/// unchecked `(TeleportPylonType)style` cast (`:177-180`) — and the network
/// entry's type is `TryGetPylonTypeFromTileCoords`' `GetPylonStyleFromTile`
/// `frameX / 54` (`:111-114`) fed through the same cast, so `HasPylonOfType`
/// is an exact enum-value match. `TeleportPylonType : byte`
/// (`TeleportPylonType.cs:3`) makes the cast truncate to the low byte
/// (c3166): `(TeleportPylonType)267 == 11` and
/// `(TeleportPylonType)256 == SurfacePurity (0)`. The previous port compared
/// the raw `i32` style, so 267 did not match an 11-style pylon.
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
    // (`:177-180`); no `is_none -> 0` gate, because the C# compare is on the
    // unchecked cast value, and `TeleportPylonType : byte` truncates both the
    // request and the tile's `frameX / 54` to the low byte (a 597 tile of
    // style 11 matches 11, 267 or -245; 256 matches style 0).
    // Iterate the tile-entity book directly (no `scan_pylons` Vec): the C#
    // `HasPylonOfType` asks the already-built `_pylons` list
    // (`TeleportPylonsSystem.cs:41-44`); the port's equivalent is the live TE
    // book. Same filter as `scan_pylons` (`pylons.rs:493-518`): only active
    // 597 tiles under a `TeleportationPylon` entity, compared by the low byte
    // of `frameX / 54`.
    let already = world.tile_entities.entities().any(|e| {
        e.kind == crate::tile_entities::TeKind::TeleportationPylon
            && world.tile(e.x as i32, e.y as i32).is_some_and(|t| {
                t.active()
                    && t.kind == 597
                    && (((t.frame_x as i32) / 54) as u8) == style as u8
            })
    });
    if already {
        1
    } else {
        0
    }
}

/// `WorldGen.PlantCheck_IsBadTypeMatch` (`WorldGen.cs:82190-82207`): true when
/// `down` is not an allowed host for the plant `kind`.
fn plant_check_is_bad_type_match(down: i32, ty: i32) -> bool {
    let ok = (ty != 3 || matches!(down, 2 | 477 | 78 | 380 | 579))
        && (ty != 73 || matches!(down, 2 | 477 | 78 | 380 | 579))
        && (ty != 24 || matches!(down, 23 | 661))
        && (ty != 61 || matches!(down, 60 | 226))
        && (ty != 74 || matches!(down, 60 | 226))
        && (ty != 71 || down == 70)
        && (ty != 110 || matches!(down, 109 | 492))
        && (ty != 113 || matches!(down, 109 | 492))
        && (ty != 201 || matches!(down, 199 | 662));
    if ok {
        if ty == 637 {
            return down != 633;
        }
        return false;
    }
    true
}

/// `WorldGen.SolidTileAllowBottomSlope` (`WorldGen.cs:70928-70950`): an
/// in-world cell that is `nactive`, solid or solid-top, not half-brick, and
/// either flat or a platform with a proper top frame.
fn solid_tile_allow_bottom_slope(world: &World, x: i32, y: i32) -> bool {
    if !world.in_bounds(x, y) {
        return true;
    }
    let Some(t) = world.tile(x, y) else {
        return true;
    };
    super::nactive(t)
        && (td::TILE_SOLID.has(t.kind) || td::TILE_SOLID_TOP.has(t.kind))
        && (!t.top_slope()
            || (td::SET_PLATFORMS.has(t.kind)
                && crate::torch::platform_proper_top_frame(t.frame_x)))
        && !t.half_brick()
}

/// `WorldGen.PlantCheck_CanPlaceHook` (`WorldGen.cs:82024-82052`): the
/// natural-object plant host check installed on tiles 3/24/61/71/73/74/110/
/// 113/201/637 (and 703's planter-box override). Reads the cell below and
/// answers `0` (`badReturn`) unless it is an allowed host (`1` otherwise).
pub(crate) fn plant_check_can_place_hook(
    world: &World,
    x: i32,
    y: i32,
    kind: u16,
    _style: i32,
    _direction: i32,
    _alternate: i32,
) -> i32 {
    let ty = kind as i32;
    let mut down = -1i32;
    if y + 1 >= world.height {
        down = ty;
    }
    if y + 1 < world.height {
        if let Some(t) = world.tile(x, y + 1) {
            if super::nactive(t) && !t.half_brick() && t.slope() == 0 {
                down = t.kind as i32;
            }
        }
    }
    if ty == 703 {
        return if solid_tile_allow_bottom_slope(world, x, y + 1) {
            1
        } else {
            0
        };
    }
    if plant_check_is_bad_type_match(down, ty) {
        0
    } else {
        1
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

    /// B2-4 / review P2-1: `WorldGen.cs:87837-87868` reads `nactive()`, so an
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

    /// a18-h1-1: `HasPylonOfType(GetPylonTypeFromPylonTileStyle(style))`
    /// (`TeleportPylonsSystem.cs:41-44`) compares the unchecked
    /// `(TeleportPylonType)style` value, so a 597 tile of an out-of-range style
    /// (11) still matches a request for that same style; the old
    /// `from_tile_style(..).is_none() -> 0` gate answered 0 there.
    #[test]
    fn a18_h1_1_out_of_range_pylon_style_still_matches() {
        let mut world = World::new("t".into(), 16, 16);
        let i = world.index(5, 5);
        world.tiles[i] = Tile {
            kind: 597,
            frame_x: 11 * 54,
            ..Default::default()
        };
        world.tiles[i].flags |= FLAG_ACTIVE;
        world
            .tile_entities
            .place_unchecked(crate::tile_entities::TeKind::TeleportationPylon, 5, 5);
        assert_eq!(
            pylon_check_if_can_place(&world, 5, 5, 597, 11, 1, 0),
            1,
            "style 11 matches the 11-style tile (raw cast compare)"
        );
        assert_eq!(
            pylon_check_if_can_place(&world, 5, 5, 597, 12, 1, 0),
            0,
            "a different out-of-range style is still a distinct value"
        );
        assert_eq!(
            pylon_check_if_can_place(&world, 5, 5, 597, 0, 1, 0),
            0,
            "a real style does not match the 11-style tile"
        );
    }

    /// c3166: `TeleportPylonType : byte` (`TeleportPylonType.cs:3`) makes
    /// `GetPylonTypeFromPylonTileStyle`'s unchecked `(TeleportPylonType)style`
    /// cast (`TETeleportationPylon.cs:177-180`) truncate to the low byte:
    /// `(TeleportPylonType)267 == (TeleportPylonType)11` and
    /// `(TeleportPylonType)256 == SurfacePurity (0)`. Both the requested style
    /// and the tile's `frameX / 54` go through that cast.
    #[test]
    fn c3166_pylon_style_cast_truncates_to_the_enum_byte() {
        let mut world = World::new("t".into(), 16, 16);
        let i = world.index(5, 5);
        world.tiles[i] = Tile {
            kind: 597,
            frame_x: 11 * 54,
            ..Default::default()
        };
        world.tiles[i].flags |= FLAG_ACTIVE;
        world
            .tile_entities
            .place_unchecked(crate::tile_entities::TeKind::TeleportationPylon, 5, 5);
        // 267 & 0xFF == 11, so it matches the 11-style pylon.
        assert_eq!(
            pylon_check_if_can_place(&world, 5, 5, 597, 267, 1, 0),
            1,
            "(TeleportPylonType)267 == (TeleportPylonType)11"
        );
        // 256 & 0xFF == 0 (SurfacePurity), not 11.
        assert_eq!(
            pylon_check_if_can_place(&world, 5, 5, 597, 256, 1, 0),
            0,
            "(TeleportPylonType)256 == SurfacePurity, not 11"
        );
        // The unchecked byte cast also wraps negatives: -245 & 0xFF == 11.
        assert_eq!(
            pylon_check_if_can_place(&world, 5, 5, 597, -245, 1, 0),
            1,
            "(TeleportPylonType)(-245) == (TeleportPylonType)11"
        );

        // A style-0 (SurfacePurity) pylon matches a 256 request.
        let mut world0 = World::new("t".into(), 16, 16);
        let i = world0.index(5, 5);
        world0.tiles[i] = Tile {
            kind: 597,
            frame_x: 0,
            ..Default::default()
        };
        world0.tiles[i].flags |= FLAG_ACTIVE;
        world0
            .tile_entities
            .place_unchecked(crate::tile_entities::TeKind::TeleportationPylon, 5, 5);
        assert_eq!(
            pylon_check_if_can_place(&world0, 5, 5, 597, 256, 1, 0),
            1,
            "(TeleportPylonType)256 == SurfacePurity (0)"
        );
        assert_eq!(
            pylon_check_if_can_place(&world0, 5, 5, 597, 0, 1, 0),
            1,
            "style 0 matches its own pylon"
        );
    }

    /// c29325 / c29361: `WorldGen.PlantCheck_CanPlaceHook`
    /// (`WorldGen.cs:82024-82052`) — tile 201 only accepts hosts 199/662,
    /// tile 637 only accepts AshGrass 633, and 703 uses
    /// `SolidTileAllowBottomSlope`.
    #[test]
    fn plant_check_hook_enforces_host_tables() {
        let mut w = World::new("t".into(), 16, 16);
        put(&mut w, 5, 6, 1, false); // stone below
        assert_eq!(plant_check_can_place_hook(&w, 5, 5, 201, 0, 1, 0), 0);
        assert_eq!(plant_check_can_place_hook(&w, 5, 5, 637, 0, 1, 0), 0);
        put(&mut w, 5, 6, 199, false); // Corrupt grass
        assert_eq!(plant_check_can_place_hook(&w, 5, 5, 201, 0, 1, 0), 1);
        put(&mut w, 5, 6, 662, false); // Hallowed grass
        assert_eq!(plant_check_can_place_hook(&w, 5, 5, 201, 0, 1, 0), 1);
        put(&mut w, 5, 6, 633, false); // Ash grass
        assert_eq!(plant_check_can_place_hook(&w, 5, 5, 637, 0, 1, 0), 1);
        put(&mut w, 5, 6, 2, false); // dirt: 3/73 host
        assert_eq!(plant_check_can_place_hook(&w, 5, 5, 3, 0, 1, 0), 1);
        assert_eq!(plant_check_can_place_hook(&w, 5, 5, 24, 0, 1, 0), 0);
        // 703 planter box: needs SolidTileAllowBottomSlope below.
        assert_eq!(plant_check_can_place_hook(&w, 5, 5, 703, 0, 1, 0), 1);
        // Empty cell below -> not solid -> refused.
        assert_eq!(plant_check_can_place_hook(&w, 6, 5, 703, 0, 1, 0), 0);
    }

    /// C1096: the pylon placement hook reads the tile-entity book directly
    /// (no `scan_pylons` Vec) with the same filter: only an active 597 tile
    /// under a `TeleportationPylon` entity with the matching style counts.
    #[test]
    fn a5_c1096_pylon_hook_walks_tile_entities_without_vec() {
        let src = include_str!("hooks.rs").replace("\r\n", "\n");
        let prod = src.split("#[cfg(test)]").next().expect("production section");
        assert!(
            !prod.contains("scan_pylons(world)"),
            "the hook must not allocate a Vec via scan_pylons"
        );
        assert!(
            src.contains("world.tile_entities.entities().any(|e|"),
            "the hook iterates the tile-entity book directly"
        );
        let mut world = World::new("t".into(), 16, 16);
        let i = world.index(5, 5);
        world.tiles[i] = Tile {
            kind: 597,
            frame_x: 3 * 54,
            ..Default::default()
        };
        world.tiles[i].flags |= FLAG_ACTIVE;
        world
            .tile_entities
            .place_unchecked(crate::tile_entities::TeKind::TeleportationPylon, 5, 5);
        assert_eq!(pylon_check_if_can_place(&world, 5, 5, 597, 3, 1, 0), 1);
        assert_eq!(pylon_check_if_can_place(&world, 5, 5, 597, 4, 1, 0), 0);
        // An inactive pylon tile is skipped, exactly like scan_pylons.
        world.tiles[i] = Tile {
            kind: 597,
            frame_x: 3 * 54,
            ..Default::default()
        };
        assert_eq!(pylon_check_if_can_place(&world, 5, 5, 597, 3, 1, 0), 0);
        // A non-pylon tile under the entity is skipped too.
        world.tiles[i].flags |= FLAG_ACTIVE;
        world.tiles[i].kind = 1;
        assert_eq!(pylon_check_if_can_place(&world, 5, 5, 597, 3, 1, 0), 0);
    }
}
