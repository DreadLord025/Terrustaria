//! The autoPaint + autoActuator build pass — the Actuation Accessory (3624)
//! auto-places an actuator on every newly placed solid block, the Paint
//! Sprayer (2216) / Architect Gizmo Pack (3061) / Hand Of Creation (5126)
//! auto-paint every newly placed tile. The C# pair:
//! `Player.PlaceThing_Tiles_GetAutoAccessoryCache` (`Player.cs:40857-40885`,
//! the pre-placement 11×11 snapshot) +
//! `PlaceThing_Tiles_PlaceIt_AutoPaintAndActuate` (`:40991-41066`, BOTH
//! halves), called at the tail of `PlaceThing_Tiles_PlaceIt` (`:40560`).
//! The flags are granted by `grant_mechanical_accs` (`world_sim/player.rs`,
//! `Player.cs:12896-12903` + the held-item arms `:15372-15399`). The paint
//! writes/effects ride `auto_paint.rs` (`TryPainting`, `:42346-42424`).
//!
//! The block-swap consumer (`:40286/:40305`,
//! `PlaceThing_TryReplacingTiles`) is ported in `block_swap.rs` — it calls
//! THIS pass with the same cache (`:40305`).

use tr_core::tiledata as td;
use tr_core::{World, edit};

use crate::app::App;

use super::wiring::{ACTUATOR_ITEM, wire_placed_feedback};

/// One pre-placement cell — the C# `Vector3(tile.type, tile.frameX,
/// tile.frameY)` (`Player.cs:40874`). An in-bounds INACTIVE cell snapshots
/// `(-1, -1, -1)` (`:40878`); a null (out-of-world) cell keeps the array's
/// default `(0, 0, 0)` (`:40870`'s `tile != null` guard leaves it untouched).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct CacheCell {
    kind: i32,
    frame_x: i32,
    frame_y: i32,
}

/// `Player.PlaceThing_Tiles_GetAutoAccessoryCache` (`Player.cs:40857-40885`):
/// the 11×11 snapshot centred on the placement target, taken BEFORE the
/// dispatcher writes (the C# calls it at `:40512`, ahead of
/// `TileObject.Place`/`WorldGen.PlaceTile`; the block-swap route takes its
/// own at `:40286`). The C# gates the allocation on
/// `autoPaint || autoActuator` (`:40860`); the caller gates the same way.
pub(crate) fn auto_accessory_cache(world: &World, tx: i32, ty: i32) -> [[CacheCell; 11]; 11] {
    let mut cache = [[CacheCell::default(); 11]; 11];
    for i in 0..11 {
        for j in 0..11 {
            let x = tx - 5 + i as i32;
            let y = ty - 5 + j as i32;
            // `:40869-40880`: null keeps the default; active snapshots the
            // type + frame; inactive snapshots (-1, -1, -1).
            if let Some(t) = world.tile(x, y) {
                cache[i][j] = if t.active() {
                    CacheCell {
                        kind: t.kind as i32,
                        frame_x: t.frame_x as i32,
                        frame_y: t.frame_y as i32,
                    }
                } else {
                    CacheCell {
                        kind: -1,
                        frame_x: -1,
                        frame_y: -1,
                    }
                };
            }
        }
    }
    cache
}

/// `Player.PlaceThing_Tiles_PlaceIt_AutoPaintAndActuate`
/// (`Player.cs:40991-41066`): after a successful placement, scan the window
/// around the target and auto-paint / auto-actuate every cell that NOW holds
/// the placed kind but did NOT hold it (or its exact frame) before. The
/// paint half runs FIRST per cell (`:41029-41032`), the actuator half after
/// (`:41033-41063`) — a cell can take both.
pub(crate) fn auto_actuate_after_place(
    app: &mut App,
    tx: i32,
    ty: i32,
    tile_to_create: u16,
    cache: &[[CacheCell; 11]; 11],
) {
    // `:40993-40996` — the flag gate: the C# returns when BOTH autoPaint and
    // autoActuator are off.
    let Some(p) = app.player.as_ref() else {
        return;
    };
    if !p.auto_paint && !p.auto_actuator {
        return;
    }
    // `:41029`/:41033-41036 — the builder toggles
    // (`BuilderAccToggleIDs.AutoPaint = 3`, `AutoActuate = 2`,
    // `Player.cs:53-55`). The C# checks them per cell; nothing in the pass
    // mutates them, so the port hoists each to one gate.
    let paint_on = p.auto_paint && p.builder_acc_status[3] == 0;
    let actuate_on = p.auto_actuator && p.builder_acc_status[2] == 0;
    // `:40997-41009` — the TARGET cell (read AFTER the placement) decides the
    // scan window and the same-kind compare mode.
    let Some(target) = app.world.tile(tx, ty).copied() else {
        return;
    };
    let platform = td::SET_PLATFORMS.has(target.kind);
    // `flag2` (`:41003`) — the frame-exact same-kind families. Every member
    // (chests, dressers, campfires, torches) is non-solid, so the frame
    // compare only ever gates the autoPaint half; kept verbatim.
    let same_frame_kind = (td::SET_BASIC_CHEST.has(target.kind)
        && td::SET_BASIC_CHEST.has(tile_to_create))
        || (td::SET_BASIC_CHEST_FAKE.has(target.kind)
            && td::SET_BASIC_CHEST_FAKE.has(tile_to_create))
        || (td::SET_BASIC_DRESSER.has(target.kind)
            && td::SET_BASIC_DRESSER.has(tile_to_create))
        || (td::SET_CAMPFIRES.has(target.kind) && td::SET_CAMPFIRES.has(tile_to_create))
        || (td::SET_TORCHES.has(target.kind) && td::SET_TORCHES.has(tile_to_create));
    // `flag3` (`:41004`) — flag2 OR the platform pair. NOTE the C# quirk at
    // `:41025`: the skip reads `(!flag3 && type == cached) || (flag2 && type
    // == cached && frames == cached)` — a platform pair sets flag3 but NOT
    // flag2, so NEITHER disjunct fires and an unchanged platform cell is
    // never skipped (the auto pass re-acts it every placement).
    let platform_pair = same_frame_kind || (platform && td::SET_PLATFORMS.has(tile_to_create));
    // `:41005-41009` — a non-frame-important target (or a platform) shrinks
    // the 11×11 scan to the single target cell (i = j = 5).
    let (lo, hi) = if !tr_core::tileobject::frame_important(target.kind) || platform {
        (5, 6)
    } else {
        (0, 11)
    };
    for i in lo..hi {
        for j in lo..hi {
            let x = tx - 5 + i as i32;
            let y = ty - 5 + j as i32;
            // `:41016-41020` — only active cells of the placed kind.
            let Some(t) = app.world.tile(x, y).copied() else {
                continue;
            };
            if !t.active() || t.kind != tile_to_create {
                continue;
            }
            // `:41021-41028` — the unchanged-cell skip (the quirk above).
            let c = cache[i][j];
            if (!platform_pair && t.kind as i32 == c.kind)
                || (same_frame_kind
                    && t.kind as i32 == c.kind
                    && t.frame_x as i32 == c.frame_x
                    && t.frame_y as i32 == c.frame_y)
            {
                continue;
            }
            // `:41029-41032` — the autoPaint half: `TryPainting(num5, num6,
            // paintingAWall: false, applyItemAnimation: false)`. The paint
            // source scan runs per cell (the C# re-finds after each burn).
            if paint_on {
                super::auto_paint::try_painting(app, x, y, false);
            }
            // `:41033-41036` — the actuator gate (hoisted above).
            if !actuate_on {
                continue;
            }
            // `:41037-41049` — the `Wiring.DeActive` solid gate
            // (`Wiring.cs:3278-3297`) WITHOUT the above-cell/`CanKillTile`
            // rule (`:3297` has no twin here): active + tileSolid +
            // !NotReallySolid, minus the {314, 379, 386-389, 476} exceptions.
            // The C# RE-READS `Main.tile[num5, num6]` here (`:41037`) — the
            // coating's SquareTileFrame cascade may have changed the cell.
            let Some(t) = app.world.tile(x, y).copied() else {
                continue;
            };
            let mut solid = t.active()
                && td::TILE_SOLID.has(t.kind)
                && !td::SET_NOT_REALLY_SOLID.has(t.kind);
            if matches!(t.kind, 314 | 379 | 386 | 387 | 388 | 389 | 476) {
                solid = false;
            }
            if !solid {
                continue;
            }
            // `:41054-41063` — `FindItem(849)` (`Player.cs:56699-56709`: the
            // first of the 58 slots holding one — grid 0..49, coin rows
            // 50..53, ammo rows 54..57, since `FitsAmmoSlot` permits 849),
            // `PlaceActuator`, net 17 number 8, then burn one (empty →
            // SetDefaults(0)).
            let Some((row, slot)) = find_actuator_slot(app) else {
                continue;
            };
            if !edit::place_actuator(&mut app.world, x, y) {
                continue;
            }
            // `WorldGen.PlaceActuator`'s sound 0 (`WorldGen.cs:58600-58606`,
            // sound at `:58604`) — the
            // shared wiring feedback seam. Then the `17` kind-8 broadcast
            // (`Player.cs:41057` `NetMessage.SendData(17, -1, -1, null, 8,
            // num5, num6)`): the port's `C2s::Edit` kind 8 encodes the same
            // `17` body (`value = 0`, `style = 0`; `net.rs`), and the 17
            // reader's kind-8 arm applies `PlaceActuator` on the host/client
            // (`MessageBuffer.cs:1251-1254` → `net_apply::host_tile_edit` /
            // `client_tile_edit`). c2754.
            wire_placed_feedback(app, x, y);
            app.request_edit(x, y, 8, 0);
            let cell = match row {
                0 => &mut app.inventory[slot],
                1 => &mut app.equip.coins[slot],
                _ => &mut app.equip.ammo[slot],
            };
            cell.count -= 1;
            if cell.count == 0 {
                *cell = crate::item::EMPTY_SLOT;
            }
        }
    }
}

/// `Player.FindItem(849)` (`Player.cs:56699-56709`): the first slot in the
/// C# 58-slot walk — the 50-slot grid (0..49), the four coin rows (50..53),
/// then the four ammo rows (54..57) — that holds an actuator. Item 849 is
/// allowed into the ammo rows (`Item.FitsAmmoSlot`, `Item.cs:1364-1371`).
/// Returns `(row, index)` with 0 = grid, 1 = coins, 2 = ammo.
fn find_actuator_slot(app: &App) -> Option<(u8, usize)> {
    let holds = |s: &crate::item::ItemSlot| s.kind == ACTUATOR_ITEM && s.count > 0;
    app.inventory
        .iter()
        .position(holds)
        .map(|i| (0u8, i))
        .or_else(|| app.equip.coins.iter().position(holds).map(|i| (1, i)))
        .or_else(|| app.equip.ammo.iter().position(holds).map(|i| (2, i)))
}

#[cfg(test)]
mod tests {
    use super::super::tests::{object_world, slot};
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;
    use tr_core::tile::FLAG_ACTIVE;

    /// A player with the Actuation Accessory flag and `count` actuators in
    /// slot 5; the held item is a Stone Block stack (item 3 → tile 1).
    fn builder_app(actuators: u32) -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = object_world();
        let mut p = crate::player::Player::spawn(&app.world);
        p.auto_actuator = true;
        app.player = Some(p);
        app.inventory[app.selected] = slot(3, 10);
        if actuators > 0 {
            app.inventory[5] = slot(ACTUATOR_ITEM, actuators);
        }
        app
    }

    /// The build pass marks the freshly placed block and burns one actuator
    /// (`Player.cs:41054-41063`), through the real `place_tile` route.
    #[test]
    fn the_auto_actuator_pass_marks_the_placed_block_and_burns_one() {
        let mut app = builder_app(3);
        assert!(super::super::place_tile(&mut app, 10, 19, 1));
        let t = app.world.tile(10, 19).unwrap();
        assert!(t.active() && t.kind == 1);
        assert!(
            t.flags & tr_core::tile::FLAG_ACTUATOR != 0,
            "the placed block carries the actuator bit"
        );
        assert_eq!(app.inventory[5].count, 2, "one actuator burned");
        assert_eq!(app.inventory[app.selected].count, 9, "the block burned too");
    }

    /// c2755 — an unchanged same-kind neighbour inside the frame-important
    /// 11×11 scan is skipped: `Player.cs:41005-41009` (`!tileFrameImportant |
    /// flag`) keeps the full window for a frame-important target, and
    /// `:41025`'s first disjunct skips the cell when flag3 is false and the
    /// snapshot kind equals the placed kind. Kind 137 (Traps) is
    /// frame-important (`Main.cs:7717`), `tileSolid` (`Main.cs:7731`) and not
    /// `NotReallySolid`, so the cell reaches the actuator half; stone (kind 1,
    /// non-frame-important) shrank the scan to the target cell alone and never
    /// visited the neighbour. (Signs 55 is frame-important but NOT `tileSolid`
    /// — its `Main.tileSolid[55]` stays false — so the `:41037` gate would
    /// refuse the actuator.)
    #[test]
    fn the_unchanged_neighbour_is_skipped() {
        const TRAPS: u16 = 137;
        assert!(
            tr_core::tileobject::frame_important(TRAPS),
            "kind {TRAPS} must keep the 11x11 scan window"
        );
        let mut app = builder_app(3);
        // The pre-existing trap at (11, 19) is in the pre-placement snapshot;
        // the target cell is empty until it is "placed" below.
        let i = app.world.index(11, 19);
        app.world.tiles[i].kind = TRAPS;
        app.world.tiles[i].flags |= FLAG_ACTIVE;
        let cache = auto_accessory_cache(&app.world, 10, 19);
        let i = app.world.index(10, 19);
        app.world.tiles[i].kind = TRAPS;
        app.world.tiles[i].flags |= FLAG_ACTIVE;
        auto_actuate_after_place(&mut app, 10, 19, TRAPS, &cache);
        assert!(
            app.world.tile(10, 19).unwrap().flags & tr_core::tile::FLAG_ACTUATOR != 0,
            "the newly placed target is actuated"
        );
        assert!(
            app.world.tile(11, 19).unwrap().flags & tr_core::tile::FLAG_ACTUATOR == 0,
            "the pre-existing same-kind neighbour is unchanged — no actuator"
        );
        assert_eq!(app.inventory[5].count, 2, "only the target burned one");
    }

    /// The AutoActuate builder toggle off (`builderAccStatus[2] != 0`,
    /// `:41033`) skips the whole pass.
    #[test]
    fn the_toggle_off_skips_the_pass() {
        let mut app = builder_app(3);
        app.player.as_mut().unwrap().builder_acc_status[2] = 1;
        assert!(super::super::place_tile(&mut app, 10, 19, 1));
        assert!(app.world.tile(10, 19).unwrap().flags & tr_core::tile::FLAG_ACTUATOR == 0);
        assert_eq!(app.inventory[5].count, 3, "nothing burned");
    }

    /// No actuator in the inventory → the block places, the bit stays off
    /// (`FindItem(849) == -1`, `:41054-41055`).
    #[test]
    fn the_empty_inventory_places_no_actuator() {
        let mut app = builder_app(0);
        assert!(super::super::place_tile(&mut app, 10, 19, 1));
        assert!(app.world.tile(10, 19).unwrap().flags & tr_core::tile::FLAG_ACTUATOR == 0);
    }

    /// The last actuator empties the slot (`SetDefaults(0)`, `:41059-41062`).
    #[test]
    fn the_last_actuator_empties_the_slot() {
        let mut app = builder_app(1);
        assert!(super::super::place_tile(&mut app, 10, 19, 1));
        assert_eq!(app.inventory[5], crate::item::EMPTY_SLOT);
    }

    /// `FindItem(849)` walks all 58 slots (`Player.cs:56699-56709`) and item
    /// 849 fits the ammo rows (`Item.FitsAmmoSlot`, `Item.cs:1364-1371`):
    /// an actuator kept only in `equip.ammo[0]` (C# slot 54) is found and
    /// burned.
    #[test]
    fn an_actuator_in_an_ammo_row_is_found_and_burned() {
        let mut app = builder_app(0);
        app.equip.ammo[0] = slot(ACTUATOR_ITEM, 2);
        assert!(super::super::place_tile(&mut app, 10, 19, 1));
        let t = app.world.tile(10, 19).unwrap();
        assert!(
            t.flags & tr_core::tile::FLAG_ACTUATOR != 0,
            "the placed block is actuated from the ammo row"
        );
        assert_eq!(app.equip.ammo[0].count, 1, "one actuator burned from ammo[0]");
    }

    /// c2754 — the actuator placement broadcasts the C# `17` kind 8
    /// (`Player.cs:41057` `NetMessage.SendData(17, -1, -1, null, 8, num5,
    /// num6)`). The port's `C2s::Edit` kind 8 encodes the reference `17`
    /// body with `value = 0, style = 0` and decodes back as `TileEdit`
    /// kind 8, which the 17 reader applies through `WorldGen.PlaceActuator`
    /// (`MessageBuffer.cs:1251-1254` → `net_apply::host_tile_edit` /
    /// `client_tile_edit`).
    #[test]
    fn c2754_the_actuator_edit_rides_17_kind_8() {
        use crate::net::{C2s, NetReader};
        let frame = C2s::Edit { x: 10, y: 19, kind: 8, tile: 0, style: 0 }.encode();
        assert_eq!(frame[2], crate::net::id::TILE_EDIT);
        assert_eq!(
            &frame[3..],
            &[8u8, 10, 0, 19, 0, 0, 0, 0][..],
            "17 body: kind 8, (short)x, (short)y, value 0, style 0"
        );
        match C2s::decode(frame[2], &mut NetReader::new(&frame[3..])).expect("decode") {
            C2s::TileEdit(t) => {
                assert_eq!((t.kind, t.x, t.y, t.value, t.style), (8, 10, 19, 0, 0));
            }
            other => panic!("expected 17, got {}", other.msg_id()),
        }
    }

    /// The snapshot keeps the pre-placement state: active cells carry
    /// (kind, frameX, frameY), inactive cells (-1, -1, -1)
    /// (`Player.cs:40872-40879`).
    #[test]
    fn the_cache_snapshots_the_pre_placement_cell() {
        let mut app = builder_app(0);
        let i = app.world.index(10, 19);
        app.world.tiles[i].kind = 1;
        // The C# snapshot tests `Tile.active()` (`Player.cs:40872`) — the RAW
        // active flag, NOT `nactive()`: an ACTIVE|INACTIVE cell still
        // snapshots its kind. The witness's empty cell therefore carries no
        // ACTIVE bit at all.
        let cache = auto_accessory_cache(&app.world, 10, 19);
        assert_eq!(cache[5][5], CacheCell { kind: -1, frame_x: -1, frame_y: -1 });
        // The floor below is active stone.
        assert_eq!(cache[5][6].kind, 1);
        // A later write never leaks into the snapshot.
        app.world.tiles[i].flags |= FLAG_ACTIVE;
        assert_eq!(cache[5][5].kind, -1);
        // An ACTIVE|INACTIVE cell keeps its kind: `active()` is raw
        // (`Player.cs:40872`), so the framed-off flag does not blank it.
        app.world.tiles[i].flags |= tr_core::tile::FLAG_INACTIVE;
        assert_eq!(auto_accessory_cache(&app.world, 10, 19)[5][5].kind, 1);
    }

    /// The platform-pair quirk (`:41004/:41025`): an UNCHANGED platform cell
    /// is never skipped — flag3 true / flag2 false fires neither disjunct —
    /// so the auto pass re-acts it (platforms are tileSolid, not in the
    /// exception set). The platform target also shrinks the window to the
    /// single cell (`:41005-41009`).
    #[test]
    fn the_platform_pair_never_skips_the_unchanged_cell() {
        let mut app = builder_app(2);
        let i = app.world.index(10, 19);
        app.world.tiles[i].kind = 19; // a platform already there
        app.world.tiles[i].flags |= FLAG_ACTIVE;
        let cache = auto_accessory_cache(&app.world, 10, 19);
        auto_actuate_after_place(&mut app, 10, 19, 19, &cache);
        assert!(
            app.world.tile(10, 19).unwrap().flags & tr_core::tile::FLAG_ACTUATOR != 0,
            "the unchanged platform is re-acted (the flag3 quirk)"
        );
        assert_eq!(app.inventory[5].count, 1);
        // A second pass refuses: PlaceActuator returns false on the bit
        // already set (`WorldGen.cs:58602`), so nothing burns.
        auto_actuate_after_place(&mut app, 10, 19, 19, &cache);
        assert_eq!(app.inventory[5].count, 1, "the set bit blocks a second burn");
    }

    /// The DeActive exception kinds never auto-actuate (`:41038-41049`):
    /// a minecart track (314) is tileSolid but in the forced-false set.
    #[test]
    fn the_exception_kinds_stay_actuator_free() {
        let mut app = builder_app(2);
        let i = app.world.index(10, 19);
        app.world.tiles[i].kind = 314;
        app.world.tiles[i].flags |= FLAG_ACTIVE;
        // The snapshot saw air there (the track "just placed").
        let mut cache = auto_accessory_cache(&app.world, 10, 19);
        cache[5][5] = CacheCell { kind: -1, frame_x: -1, frame_y: -1 };
        auto_actuate_after_place(&mut app, 10, 19, 314, &cache);
        assert!(app.world.tile(10, 19).unwrap().flags & tr_core::tile::FLAG_ACTUATOR == 0);
        assert_eq!(app.inventory[5].count, 2, "nothing burned");
    }
}
