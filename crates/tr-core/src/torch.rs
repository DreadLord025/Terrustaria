//! `WorldGen.CheckTorch`: the attachment frame of every torch, and its removal when
//! nothing supports it.
//!
//! Ported from `WorldGen.CheckTorch` (`WorldGen.cs`) together with the helpers it calls:
//! `WorldGen.TopEdgeCanBeAttachedTo`, `WorldGen.PlatformProperTopFrame` and
//! `WorldGen.IsTreeType`. `TileFrame` runs this for `TileID.Sets.Torches` tiles, so the
//! frame depends on the neighbours, not on the stored save frame.
//!
//! The three small tables below are literal extractions of `Main.tileNoAttach[...] = true`
//! (`Main.cs:10272-10277` loop + the literal writes), `TileID.Sets.IsBeam`
//! (`TileID.cs:239`) and `TileID.Sets.IsATreeTrunk` (`TileID.cs:161`).
//! `tools/GenTileData` already emits the `Factory.CreateBoolSet` sets as
//! `td::SET_IS_BEAM` / `td::SET_IS_A_TREE_TRUNK` (`tiledata/sets.rs`), so those two
//! tables duplicate generated data; only `Main.tileNoAttach` is still hand-extracted
//! (the generator reads it solely as the `case 51` merge exclude set,
//! `tools/GenTileData/Program.cs:403-416`, and emits no table for it).

use crate::tiledata as td;
use crate::world::World;

/// `Main.tileNoAttach`: tiles that never accept an attachment (trees, platforms, doors…).
/// `pub(crate)`: `tileobject.rs` needs the same table for `TileObject.CanPlace`
/// (`TileObject.cs:388/453/556/642`); extracted once, shared — see the module doc.
pub(crate) const NO_ATTACH: &[u16] = &[
    3, 4, 10, 13, 14, 15, 16, 17, 18, 19, 20, 21, 27, 50, 86, 87, 88, 89, 90, 91, 92, 93, 94, 95,
    96, 97, 98, 99, 101, 102, 110, 114, 134, 387, 388, 390, 427, 435, 436, 437, 438, 439, 441, 467, 468, 469, 486, 487, 488,
    489, 490, 497, 564, 565, 568, 569, 570, 572, 580, 590, 593, 594, 595, 615, 620, 704, 707,
];

/// `TileID.Sets.IsBeam`.
const BEAMS: &[u16] = &[124, 561, 574, 575, 576, 577, 578];

/// `TileID.Sets.IsATreeTrunk` (`WorldGen.IsTreeType`).
pub(crate) const TREE_TRUNKS: &[u16] = &[5, 72, 583, 584, 585, 586, 587, 588, 589, 596, 616, 634];

/// `TileObjectData.PlatformFrameWidth()`.
pub(crate) const PLATFORM_FRAME_WIDTH: i32 = 18;

fn is_solid(kind: u16) -> bool {
    td::TILE_SOLID.has(kind)
}

fn no_attach(kind: u16) -> bool {
    NO_ATTACH.contains(&kind)
}

/// `Main.tileNoAttach` membership for the placement support gates
/// (`WorldGen.SolidTileNoAttach`, `WorldGen.cs:71272-71289`;
/// `PlaceThing_Tiles_BlockPlacementForAssortedThings`, `Player.cs:41513-41537`).
pub fn no_attach_pub(kind: u16) -> bool {
    no_attach(kind)
}

fn is_beam(kind: u16) -> bool {
    BEAMS.contains(&kind)
}

/// `WorldGen.IsTreeType` (`WorldGen.cs:87887-87894`). `pub(crate)`: the torch
/// placement support gate (`WorldGen.cs:60432`) reads the same tree-trunk triple test.
pub(crate) fn is_tree_type(kind: i32) -> bool {
    kind >= 0 && TREE_TRUNKS.contains(&(kind as u16))
}

/// [`is_tree_type`] for the app-side placement pre-check
/// (`Player.cs:41589`/`:41593`).
pub fn is_tree_type_pub(kind: i32) -> bool {
    is_tree_type(kind)
}

/// `WorldGen.PlatformProperTopFrame` (`WorldGen.cs:70914-70926`). `pub(crate)`:
/// reused by `tileobject.rs` (`TileObject.cs:397`).
pub(crate) fn platform_proper_top_frame(frame_x: i16) -> bool {
    let n = frame_x as i32 / PLATFORM_FRAME_WIDTH;
    if (n < 0 || n > 7) && (n < 12 || n > 16) {
        return n >= 25 && n <= 26;
    }
    true
}

/// `WorldGen.TopEdgeCanBeAttachedTo` (`WorldGen.cs:71141-71159`).
/// The torch placement support gate (`WorldGen.PlaceTile`
/// torch arm, `WorldGen.cs:60432`) reads the same below-platform test
/// (`edit/place.rs::place_torch`). The C# carries `!tile.inActive()`
/// (`:71150`) — S1-P-i42 restored it (the actuated platform has no top
/// edge; `CheckTorch`'s below-platform arm now refuses it too).
/// `pub`: the reverse-vine root crawl reads it (`TileDrawing.cs:776`,
/// W4-g28 pass 1 / g30 pass 3 — identical visibility change, keep-one
/// landed by the union-exec).
/// W4-g28 pass 1 / g30 pass 3 — identical visibility change, keep-one at
/// the family merge).
pub fn top_edge_can_be_attached_to(world: &World, x: i32, y: i32) -> bool {
    // C# `Main.tile[i, j]` throws out of world and the empty `catch` falls through
    // to `return false;` (`:71155-71158`). `World::tile` is `None` only out of
    // bounds (the dense grid has no in-world null tiles), so `None` is `false`.
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    t.active()
        && (td::TILE_SOLID.has(t.kind) || td::TILE_SOLID_TOP.has(t.kind))
        && (!t.top_slope()
            || (td::SET_PLATFORMS.has(t.kind) && platform_proper_top_frame(t.frame_x)))
        && !t.half_brick()
        && !t.inactive()
}

/// `WorldGen.BottomEdgeCanBeAttachedTo` (`WorldGen.cs:71201-71219`): active,
/// solid, NOT solidTop, no bottom slope, not actuated off, not `tileNoAttach`.
/// Unlike the top edge there is NO half-brick check. An in-world null cell
/// reads as attachable (the `tile == null` arm, `:71206-71209`); an
/// out-of-world cell is `false` (the `Main.tile` throw caught at `:71215-71217`).
/// `pub`: the vine-strip root crawl reads it (`TileDrawing.cs:756`, S1-G-1).
pub fn bottom_edge_can_be_attached_to(world: &World, x: i32, y: i32) -> bool {
    // C# `Main.tile[i, j]` throws out of world and the empty `catch` falls through
    // to `return false;` (`:71215-71218`). `World::tile` is `None` only out of
    // bounds (the dense grid has no in-world null tiles), so `None` is `false`.
    let Some(t) = world.tile(x, y) else {
        return false;
    };
    t.active()
        && is_solid(t.kind)
        && !td::TILE_SOLID_TOP.has(t.kind)
        && !t.bottom_slope()
        && !t.inactive()
        && !no_attach(t.kind)
}

/// A torch removed by [`check_torch`] because nothing supports it — the C#
/// `WorldGen.KillTile(x, y)` at `WorldGen.cs:87772` runs the full kill
/// (`KillTile_DropItems` `case 4`, `:65687-65745`). The callers fold this into
/// the break's cascade record so the torch item still spawns (ED-06). The
/// frames are the pre-kill cell's: `frame_y / 22` is the style the drop
/// table reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TorchKill {
    pub x: i32,
    pub y: i32,
    pub kind: u16,
    pub frame_x: i16,
    pub frame_y: i16,
}

/// `WorldGen.CheckTorch` (`WorldGen.cs:87689-87774`): sets `frameX` from the
/// attachment and kills the torch when nothing holds it. Returns `Some(kill)` when
/// the torch was removed (the caller can spawn its item), `None` while the torch
/// survives.
pub fn check_torch(world: &mut World, x: i32, y: i32) -> Option<TorchKill> {
    let Some(tile) = world.tile(x, y).copied() else {
        return None;
    };
    // The original returns early when any 3x3 neighbour is outside the world.
    for j in y - 1..=y + 1 {
        for i in x - 1..=x + 1 {
            if world.tile(i, j).is_none() {
                return None;
            }
        }
    }

    let below = world.tile(x, y + 1).copied().unwrap_or_default();
    let left = world.tile(x - 1, y).copied().unwrap_or_default();
    let right = world.tile(x + 1, y).copied().unwrap_or_default();
    let below_left = world.tile(x - 1, y + 1).copied().unwrap_or_default();
    let below_right = world.tile(x + 1, y + 1).copied().unwrap_or_default();
    let above_left = world.tile(x - 1, y - 1).copied().unwrap_or_default();
    let above_right = world.tile(x + 1, y - 1).copied().unwrap_or_default();

    // `short num = (tile.frameX >= 66) ? 66 : 0;` — the hanging/tall torch variants keep
    // their 66 offset when the attachment changes.
    let num: i16 = if tile.frame_x >= 66 { 66 } else { 0 };

    let mut num2: i32 = -1; // below: stands on this
    if below.active()
        && ((td::SET_PLATFORMS.has(below.kind) && top_edge_can_be_attached_to(world, x, y + 1))
            || (!below.half_brick() && !below.top_slope()))
    {
        num2 = below.kind as i32;
    }
    let mut num3: i32 = -1; // left: hangs on this
    if left.active() && (left.slope() == 0 || left.slope() % 2 != 1) {
        num3 = left.kind as i32;
    }
    let mut num4: i32 = -1; // right: hangs on this
    if right.active() && (right.slope() == 0 || right.slope() % 2 != 0) {
        num4 = right.kind as i32;
    }
    let tree = if below_left.active() {
        below_left.kind as i32
    } else {
        -1
    };
    let tree2 = if below_right.active() {
        below_right.kind as i32
    } else {
        -1
    };
    let tree3 = if above_left.active() {
        above_left.kind as i32
    } else {
        -1
    };
    let tree4 = if above_right.active() {
        above_right.kind as i32
    } else {
        -1
    };

    let frame_x = if num2 >= 0
        && is_solid(num2 as u16)
        && (!no_attach(num2 as u16) || td::SET_PLATFORMS.has(num2 as u16))
    {
        num
    } else if (num3 >= 0 && is_solid(num3 as u16) && !no_attach(num3 as u16))
        || (num3 >= 0 && is_beam(num3 as u16))
        || (is_tree_type(num3) && is_tree_type(tree3) && is_tree_type(tree))
    {
        22 + num
    } else if (num4 >= 0 && is_solid(num4 as u16) && !no_attach(num4 as u16))
        || (num4 >= 0 && is_beam(num4 as u16))
        || (is_tree_type(num4) && is_tree_type(tree4) && is_tree_type(tree2))
    {
        44 + num
    } else if tile.wall > 0 {
        num
    } else {
        // `WorldGen.KillTile(x, y)`: the torch drops and the cell keeps its wall.
        // Report the kill so the caller feeds `KillTile_DropItems`'s `case 4`
        // arm (ED-06); `remove_tile` alone lost the item.
        crate::edit::remove_tile(world, x, y);
        return Some(TorchKill {
            x,
            y,
            kind: tile.kind,
            frame_x: tile.frame_x,
            frame_y: tile.frame_y,
        });
    };

    let idx = world.index(x, y);
    let t = &mut world.tiles[idx];
    t.frame_x = frame_x;
    // S1-P-i42: the C# `CheckTorch` (`WorldGen.cs:87754-87768`) writes ONLY
    // `frameX` — `frameY` is the STYLE column (`22 * style`, the PlaceTile
    // torch arm `:60436`) and survives every re-frame. The pre-fix port
    // zeroed it here, erasing every coloured/biome torch's style on the
    // first re-frame.
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tile::FLAG_ACTIVE;

    fn world() -> World {
        let mut w = World::new("torch".into(), 32, 32);
        w.frame_important = vec![true; td::TILE_COUNT];
        w
    }

    fn put(w: &mut World, x: i32, y: i32, kind: u16) -> crate::tile::Tile {
        let i = w.index(x, y);
        let mut t = crate::tile::Tile::default();
        t.kind = kind;
        t.flags |= FLAG_ACTIVE;
        w.tiles[i] = t;
        t
    }

    fn torch(w: &mut World, x: i32, y: i32) {
        put(w, x, y, 4);
    }

    fn frame_x(w: &World, x: i32, y: i32) -> i16 {
        w.tile(x, y).unwrap().frame_x
    }

    #[test]
    fn standing_torch_uses_frame_zero() {
        let mut w = world();
        put(&mut w, 10, 11, 1); // dirt below
        torch(&mut w, 10, 10);
        assert!(check_torch(&mut w, 10, 10).is_none());
        assert_eq!(frame_x(&w, 10, 10), 0);
    }

    #[test]
    fn torch_on_left_wall_uses_22() {
        let mut w = world();
        put(&mut w, 9, 10, 1);
        torch(&mut w, 10, 10);
        assert!(check_torch(&mut w, 10, 10).is_none());
        assert_eq!(frame_x(&w, 10, 10), 22);
    }

    #[test]
    fn torch_on_right_wall_uses_44() {
        let mut w = world();
        put(&mut w, 11, 10, 1);
        torch(&mut w, 10, 10);
        assert!(check_torch(&mut w, 10, 10).is_none());
        assert_eq!(frame_x(&w, 10, 10), 44);
    }

    #[test]
    fn torch_in_a_wall_cell_uses_frame_zero() {
        let mut w = world();
        torch(&mut w, 10, 10);
        let i = w.index(10, 10);
        w.tiles[i].wall = 2;
        assert!(check_torch(&mut w, 10, 10).is_none());
        assert_eq!(frame_x(&w, 10, 10), 0);
    }

    #[test]
    fn unsupported_torch_is_removed() {
        let mut w = world();
        torch(&mut w, 10, 10);
        assert!(check_torch(&mut w, 10, 10).is_some());
        assert!(!w.tile(10, 10).unwrap().active());
    }

    #[test]
    fn no_attach_neighbour_does_not_hold_a_torch() {
        let mut w = world();
        // 4 is a torch: solid? no. Use a no-attach solid: 19 (platform-ish is solid top).
        // 387 is solid and `tileNoAttach`, so it must not hold a side torch.
        put(&mut w, 9, 10, 387);
        torch(&mut w, 10, 10);
        assert!(check_torch(&mut w, 10, 10).is_some(), "no-attach tiles never hold");
    }

    #[test]
    fn platform_below_holds_a_torch() {
        let mut w = world();
        put(&mut w, 10, 11, 19); // platform
        torch(&mut w, 10, 10);
        assert!(check_torch(&mut w, 10, 10).is_none());
        assert_eq!(frame_x(&w, 10, 10), 0);
    }

    #[test]
    fn half_brick_below_does_not_hold_a_torch() {
        let mut w = world();
        let mut brick = put(&mut w, 10, 11, 1);
        brick.flags |= crate::tile::FLAG_HALF_BRICK;
        let i = w.index(10, 11);
        w.tiles[i] = brick;
        torch(&mut w, 10, 10);
        assert!(check_torch(&mut w, 10, 10).is_some(), "half bricks have no top edge");
    }

    #[test]
    fn tall_variant_keeps_its_66_offset() {
        let mut w = world();
        put(&mut w, 10, 11, 1);
        torch(&mut w, 10, 10);
        let i = w.index(10, 10);
        w.tiles[i].frame_x = 66;
        assert!(check_torch(&mut w, 10, 10).is_none());
        assert_eq!(frame_x(&w, 10, 10), 66);
    }

    #[test]
    fn check_torch_preserves_the_style_frame_y() {
        // S1-P-i42 — `WorldGen.CheckTorch` (`WorldGen.cs:87689-87774`) writes
        // ONLY frameX (`:87754-87768`); the `22 * style` frameY column
        // (`PlaceTile` torch arm, `:60436`) survives every re-frame. The pre-fix
        // port zeroed frameY here, erasing every coloured/biome torch's style.
        let mut w = world();
        put(&mut w, 10, 11, 1);
        torch(&mut w, 10, 10);
        let i = w.index(10, 10);
        w.tiles[i].frame_y = 22 * 5; // a style-5 torch (e.g. the purple torch)
        assert!(check_torch(&mut w, 10, 10).is_none());
        assert_eq!(w.tile(10, 10).unwrap().frame_y, 22 * 5, "the style column survives");
        assert_eq!(frame_x(&w, 10, 10), 0, "the attachment frame still lands");
        // A side attachment changes frameX but keeps frameY too. The below
        // support is removed first — CheckTorch judges below BEFORE the sides
        // (`:87754`), so a stone below would keep frameX 0.
        let below = w.index(10, 11);
        w.tiles[below] = crate::tile::Tile::default();
        put(&mut w, 9, 10, 1);
        assert!(check_torch(&mut w, 10, 10).is_none());
        assert_eq!(frame_x(&w, 10, 10), 22);
        assert_eq!(w.tile(10, 10).unwrap().frame_y, 22 * 5);
    }

    #[test]
    fn unsupported_torch_reports_the_kill_and_its_style() {
        // ED-06: the removed torch's `WorldGen.KillTile(x, y)` drop reads the
        // pre-kill `frameY / 22` style (`:65687-65745`); the reporter must
        // carry it so the app can spawn the right item.
        let mut w = world();
        torch(&mut w, 10, 10);
        let i = w.index(10, 10);
        w.tiles[i].frame_y = 22 * 8; // Cursed Torch style → item 523
        let kill = check_torch(&mut w, 10, 10).expect("the torch is removed");
        assert_eq!((kill.x, kill.y), (10, 10));
        assert_eq!(kill.kind, 4);
        assert_eq!(kill.frame_y, 22 * 8);
        assert!(!w.tile(10, 10).unwrap().active());
    }

    #[test]
    fn edge_attachment_out_of_world_reads_false() {
        // C# `Main.tile[i, j]` throws out of world; the empty `catch` falls
        // through to `return false;` (`WorldGen.cs:71155-71158` / `:71215-71218`).
        let w = world();
        for (x, y) in [(-1, 5), (5, -1), (32, 5), (5, 32)] {
            assert!(!top_edge_can_be_attached_to(&w, x, y), "top ({x}, {y})");
            assert!(!bottom_edge_can_be_attached_to(&w, x, y), "bottom ({x}, {y})");
        }
    }
}
