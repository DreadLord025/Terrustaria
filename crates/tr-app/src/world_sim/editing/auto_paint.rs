//! The autoPaint build pass — the Paint Sprayer (2216) / Architect Gizmo
//! Pack (3061) / Hand Of Creation (5126) auto-paint every newly placed tile
//! (and wall). The C# pair: the paint half of
//! `Player.PlaceThing_Tiles_PlaceIt_AutoPaintAndActuate`
//! (`Player.cs:41029-41032`, the SAME 11×11 window + skip rules as the
//! actuator half — `auto_actuator.rs`) + `Player.TryPainting`
//! (`:42346-42360`) → `ApplyCoating` (`:42362-42392`) / `ApplyPaint`
//! (`:42394-42424`), with `FindPaintOrCoating` (`:42327-42344`)'s
//! ammo-rows-first scan. The flag is granted by `grant_mechanical_accs`
//! (`world_sim/player.rs`, `Player.cs:12896-12903` + the held-item arms
//! `:15372-15399`).
//!
//! The paint/coating world writes are `tr_core::edit::paint_*`
//! (`WorldGen.cs:44548-44690`); the dust effects (`paintEffect`
//! `:44502-44523`, `paintCoatEffect` `:44525-44546`) live here — 10 dusts
//! of type 143 per apply, the `genRand.Next(2)` scale/gravity arm on
//! `Main.rand` (`genRand => Main.rand`, `WorldGen.cs:4349`) — the
//! `UpdatePlayers` stream here, shared with the pool's own rolls
//! (placement runs under the `Main.cs:17754` swap).

use tr_core::edit;
use tr_core::particles::{Color, DUST_SENTINEL};
use tr_core::{TILE_PX, World};

use crate::app::App;
use crate::item::EMPTY_SLOT;

/// One inventory cell `FindPaintOrCoating` may return — the vanilla slot
/// index (the ammo rows 54..57 scan FIRST, `Player.cs:42329-42335`) plus
/// the item's paint/coating bytes (`Item.PaintOrCoating`, `Item.cs:346-356`:
/// paint > 0 OR paintCoating > 0).
#[derive(Clone, Copy)]
pub(super) struct PaintSource {
    /// The slot in `App::inventory` (grid), `App::equip.coins` (rows
    /// 50..53) or `App::equip.ammo` (the four ammo rows 54..57 the C#
    /// keeps in the same 58-slot array).
    pub ammo_row: Option<usize>,
    pub grid_slot: Option<usize>,
    pub coin_row: Option<usize>,
    pub paint: u8,
    pub coating: u8,
}

/// `Player.FindPaintOrCoating` (`Player.cs:42327-42344`): the ammo rows
/// 54..57 first, then the flat 0..57 walk — grid 0..49, coins 50..53,
/// ammo 54..57 (that last re-scan repeats the first pass). The FIRST slot
/// with a positive stack whose item is paint or coating wins.
pub(super) fn find_paint_or_coating(app: &App) -> Option<PaintSource> {
    let is_paint = |kind: u16| {
        crate::registry::get(kind)
            .filter(|d| d.paint > 0 || d.paint_coating > 0)
            .map(|d| (d.paint as u8, d.paint_coating as u8))
    };
    for (k, slot) in app.equip.ammo.iter().enumerate() {
        if slot.count > 0 {
            if let Some((paint, coating)) = is_paint(slot.kind) {
                return Some(PaintSource {
                    ammo_row: Some(k),
                    grid_slot: None,
                    coin_row: None,
                    paint,
                    coating,
                });
            }
        }
    }
    for (i, slot) in app.inventory.iter().enumerate() {
        if slot.count > 0 {
            if let Some((paint, coating)) = is_paint(slot.kind) {
                return Some(PaintSource {
                    ammo_row: None,
                    grid_slot: Some(i),
                    coin_row: None,
                    paint,
                    coating,
                });
            }
        }
    }
    for (k, slot) in app.equip.coins.iter().enumerate() {
        if slot.count > 0 {
            if let Some((paint, coating)) = is_paint(slot.kind) {
                return Some(PaintSource {
                    ammo_row: None,
                    grid_slot: None,
                    coin_row: Some(k),
                    paint,
                    coating,
                });
            }
        }
    }
    None
}

/// Burn one item from the found source (`ApplyCoating`/`ApplyPaint`'s
/// `targetItem.stack--; if (stack <= 0) SetDefaults(0)`,
/// `Player.cs:42369-42373`/:42414-42418). The C# holds ONE `Item` reference
/// across both halves — an emptied slot's `SetDefaults(0)` zeroes its
/// paint/coating bytes, so the second half sees nothing; the snapshot
/// zeroes with it. (No stock item carries BOTH bytes — paints 1073-1099/
/// 1966-1968, coatings 4668/5344 — the arm is unreachable in practice.)
fn burn_one(app: &mut App, src: &mut PaintSource) {
    let slot = match (src.ammo_row, src.grid_slot, src.coin_row) {
        (Some(k), _, _) => &mut app.equip.ammo[k],
        (_, Some(i), _) => &mut app.inventory[i],
        (_, _, Some(k)) => &mut app.equip.coins[k],
        _ => return,
    };
    slot.count = slot.count.saturating_sub(1);
    if slot.count == 0 {
        *slot = EMPTY_SLOT;
        src.paint = 0;
        src.coating = 0;
    }
}

/// `WorldGen.paintEffect` (`WorldGen.cs:44502-44523`): 10 dusts of type
/// 143 in the paint's colour (a 0 colour re-uses the OLD colour, `:44505-
/// 44508`); each `genRand.Next(2) == 0` → noGravity + scale ×1.2, else
/// scale ×0.5. `genRand` aliases `Main.rand` (`:4349`), so both the dust
/// spawn and the scale roll ride the caller's `UpdatePlayers` stream (the
/// placement's `Main.rand`).
fn paint_effect(app: &mut App, x: i32, y: i32, color: u8, old_color: u8) {
    let color2 = if color == 0 { old_color } else { color };
    // The FULL `paintColor` Color, alpha included: white 255 except the
    // negative-paint 30 arm, which is `white.A = 150` (`WorldGen.cs:44464-
    // 44470`, read through `:44509`'s `paintColor(color2)`).
    let new_color = super::paint::paint_dust_color(color2);
    let ctx = app.spawn_ctx();
    for _ in 0..10 {
        let idx = app.dust.new_dust(
            app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            &ctx,
            &app.world,
            glam::Vec2::new(x as f32 * TILE_PX, y as f32 * TILE_PX),
            16,
            16,
            143,
            0.0,
            0.0,
            50,
            new_color,
            1.0,
        );
        // `WorldGen.cs:44513` / `:44536`: `genRand.Next(2)` is drawn
        // unconditionally — even when `Dust.NewDust` refused the spawn (the
        // `DUST_SENTINEL` slot 6000 has no twin on a `with_slots(n)` scratch
        // pool) — then the write is skipped (`paint.rs`'s `one_paint_dust`
        // convention).
        let roll = app
            .rngs
            .stream(crate::app::RngKey::UpdatePlayers)
            .next_max(2);
        if idx == DUST_SENTINEL {
            continue;
        }
        let d = app.dust.slot_mut(idx);
        if roll == 0 {
            d.no_gravity = true;
            d.scale *= 1.2;
        } else {
            d.scale *= 0.5;
        }
    }
}

/// `WorldGen.coatingColor` (`WorldGen.cs:44474-44482`) +
/// `coatingColors(tile, block)` (`:44484-44500`): the Glow/Echo colours of
/// the tile's CURRENT coating bits, in the C#'s add order (Glow first).
fn coating_colors(world: &World, x: i32, y: i32, block: bool) -> Vec<Color> {
    let mut out = Vec::new();
    let (glow, echo) = if block {
        (
            world.tile(x, y).is_some_and(|t| t.fullbright_block()),
            world.invisible_block(x, y),
        )
    } else {
        (world.fullbright_wall(x, y), world.invisible_wall(x, y))
    };
    if glow {
        out.push(Color::new(235, 170, 255, 255));
    }
    if echo {
        out.push(Color::new(180, 245, 255, 255));
    }
    out
}

/// `WorldGen.paintCoatEffect` (`WorldGen.cs:44525-44546`): 10 dusts of
/// type 143 in the coating's colour; a scraper (0) picks each dust's
/// colour from the OLD coating colours on `Main.rand`
/// (`oldColors[Main.rand.Next(oldColors.Count)]`, `:44533` — an empty list
/// keeps `coatingColor(0)` = Transparent). The `genRand.Next(2)` arm
/// matches `paint_effect`.
fn paint_coat_effect(app: &mut App, x: i32, y: i32, id: u8, old_colors: &[Color]) {
    let base = match id {
        1 => Color::new(235, 170, 255, 255),
        2 => Color::new(180, 245, 255, 255),
        _ => Color::TRANSPARENT,
    };
    let ctx = app.spawn_ctx();
    for _ in 0..10 {
        let mut new_color = base;
        if id == 0 && !old_colors.is_empty() {
            let pick = app
                .rngs
                .stream(crate::app::RngKey::UpdatePlayers)
                .next_max(old_colors.len() as i32) as usize;
            new_color = old_colors[pick];
        }
        let idx = app.dust.new_dust(
            app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            &ctx,
            &app.world,
            glam::Vec2::new(x as f32 * TILE_PX, y as f32 * TILE_PX),
            16,
            16,
            143,
            0.0,
            0.0,
            50,
            new_color,
            1.0,
        );
        // `WorldGen.cs:44513` / `:44536`: `genRand.Next(2)` is drawn
        // unconditionally — even when `Dust.NewDust` refused the spawn (the
        // `DUST_SENTINEL` slot 6000 has no twin on a `with_slots(n)` scratch
        // pool) — then the write is skipped (`paint.rs`'s `one_paint_dust`
        // convention).
        let roll = app
            .rngs
            .stream(crate::app::RngKey::UpdatePlayers)
            .next_max(2);
        if idx == DUST_SENTINEL {
            continue;
        }
        let d = app.dust.slot_mut(idx);
        if roll == 0 {
            d.no_gravity = true;
            d.scale *= 1.2;
        } else {
            d.scale *= 0.5;
        }
    }
}

/// The `request_edit` `(kind, payload)` pair for a `WorldGen.paint*`
/// broadcast (`WorldGen.cs:44565-44688`): `63`/`64` (`NetMessage.cs:1091-
/// 1096`) are the port's kinds 4/5 (paint, `number7 = 0`) and 6/7 (coating,
/// `number7 = 1f`) — tile first, then wall; the payload is the colour or
/// coating id byte. [`super::apply_edit`] replays the writes and `net.rs`
/// maps 4|6 → `TILE_PAINT` (`63`), 5|7 → `WALL_PAINT` (`64`).
fn paint_edit(painting_a_wall: bool, coating: bool, id: u8) -> (u8, u16) {
    let kind = match (coating, painting_a_wall) {
        (false, false) => 4,
        (false, true) => 5,
        (true, false) => 6,
        (true, true) => 7,
    };
    (kind, u16::from(id))
}

/// `Player.TryPainting(x, y, paintingAWall, applyItemAnimation: false)`
/// (`Player.cs:42346-42360`): find the paint/coating item, apply the
/// coating FIRST (`:42351-42354`), then the paint (`:42355-42358`). The
/// auto callers pass `applyItemAnimation: false`, so the
/// `ApplyItemTime(tileSpeed/wallSpeed)` arms (`:42374-42377`/:42387-42390/
/// :42406-42409/:42419-42422) never run — the placement's own cadence
/// stands.
///
/// The net 63/64 broadcasts ride `request_edit` kinds 4..7 with the
/// colour/coating byte (`paint_edit`): 4/6 = tile paint/coating (`63`),
/// 5/7 = wall paint/coating (`64`) — `WorldGen.cs:44565-44688`.
pub(super) fn try_painting(app: &mut App, x: i32, y: i32, painting_a_wall: bool) {
    let Some(mut src) = find_paint_or_coating(app) else {
        return;
    };
    // `ApplyCoating` (`:42362-42392`) — the coating half.
    if src.coating != 0 {
        let old = coating_colors(&app.world, x, y, !painting_a_wall);
        let (applied, kill) = if painting_a_wall {
            (
                edit::paint_coat_wall(&mut app.world, x, y, src.coating),
                None,
            )
        } else {
            let (applied, kill) = edit::paint_coat_tile_kill(
                &mut app.world,
                x,
                y,
                src.coating,
                app.rngs.stream(crate::app::RngKey::UpdatePlayers),
            );
            (applied, Some(kill))
        };
        if applied {
            // A06-0032 — the 0/2 arms' `SquareTileFrame` cascade: the full
            // `TileKill` record (nested `Check*` -> `KillTile` per-cell drops,
            // events, liquid wakes, CheckTorch drops; `WorldGen.cs:87772` ->
            // `:64584`) resolves on the UpdatePlayers stream.
            if let Some(kill) = kill {
                if !kill.is_blank() {
                    super::resolve_edit_kills_on_stream(
                        app,
                        vec![kill],
                        Some(crate::app::RngKey::UpdatePlayers),
                    );
                }
            }
            // `WorldGen.paintCoatTile`/`paintCoatWall` send `63`/`64` with
            // `number7 = 1f` (`WorldGen.cs:44609-44612` / `:44657-44660`) —
            // the port's kinds 6/7 carrying the coating id byte.
            let (kind, payload) = paint_edit(painting_a_wall, true, src.coating);
            app.request_edit(x, y, kind, payload);
            paint_coat_effect(app, x, y, src.coating, &old);
            burn_one(app, &mut src);
            app.world_key = None;
        }
    }
    // `ApplyPaint` (`:42394-42424`) — the paint half. The colour-equal
    // refusal (`Main.tile[x,y].color() != paint`, `:42399`/:42412) is
    // INSIDE the core write too (paintTile's own `b == color` gate); the
    // C# checks it twice, the port once — same observable.
    if src.paint != 0 {
        let applied = if painting_a_wall {
            // The wall order: write → net → effect (`WorldGen.cs:44680-
            // 44688` — `paintWall` writes the colour, broadcasts `64`, then
            // paints the dust; the tile twin below dusts BEFORE the net).
            if let Some(old) = edit::paint_wall_opt(&mut app.world, x, y, src.paint) {
                // `WorldGen.paintWall` broadcasts `64` (`WorldGen.cs:44681-
                // 44684`) — kind 5 with the colour byte.
                let (kind, payload) = paint_edit(true, false, src.paint);
                app.request_edit(x, y, kind, payload);
                paint_effect(app, x, y, src.paint, old);
                true
            } else {
                false
            }
        } else if let Some(old) = edit::paint_tile_opt(&mut app.world, x, y, src.paint) {
            paint_effect(app, x, y, src.paint, old);
            // `WorldGen.paintTile` broadcasts `63` (`WorldGen.cs:44565-
            // 44568`) — kind 4 with the colour byte.
            let (kind, payload) = paint_edit(false, false, src.paint);
            app.request_edit(x, y, kind, payload);
            true
        } else {
            false
        };
        if applied {
            burn_one(app, &mut src);
            app.world_key = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{object_world, slot};
    use super::*;
    use crate::app::flow::front_flow_tests::flow_app;

    /// A player with the autoPaint flag; `paints` Red Paint (1073) in the
    /// given grid slot, the held item a Stone Block stack.
    fn painter_app(paints: u32) -> App {
        let mut app = flow_app(None, vec![], vec![]);
        app.world = object_world();
        let mut p = crate::player::Player::spawn(&app.world);
        p.auto_paint = true;
        app.player = Some(p);
        app.inventory[app.selected] = slot(3, 10);
        if paints > 0 {
            app.inventory[7] = slot(1073, paints);
        }
        app
    }

    /// The build pass paints the freshly placed block and burns one paint
    /// (`Player.cs:41029-41032` → `ApplyPaint` `:42412-42418`), through the
    /// real `place_tile` route.
    #[test]
    fn the_auto_paint_pass_paints_the_placed_block_and_burns_one() {
        let mut app = painter_app(3);
        assert!(super::super::place_tile(&mut app, 10, 19, 1));
        assert_eq!(app.world.tile(10, 19).unwrap().paint(), 1, "Red Paint");
        assert_eq!(app.inventory[7].count, 2, "one paint burned");
        assert_eq!(app.inventory[app.selected].count, 9, "the block burned too");
    }

    /// The AutoPaint builder toggle off (`builderAccStatus[3] != 0`,
    /// `:41029`) skips the paint half.
    #[test]
    fn the_toggle_off_skips_the_paint() {
        let mut app = painter_app(3);
        app.player.as_mut().unwrap().builder_acc_status[3] = 1;
        assert!(super::super::place_tile(&mut app, 10, 19, 1));
        assert_eq!(app.world.tile(10, 19).unwrap().paint(), 0);
        assert_eq!(app.inventory[7].count, 3, "nothing burned");
    }

    /// No paint in the inventory → the block places unpainted
    /// (`FindPaintOrCoating() == null`, `:42348-42349`).
    #[test]
    fn the_empty_inventory_places_unpainted() {
        let mut app = painter_app(0);
        assert!(super::super::place_tile(&mut app, 10, 19, 1));
        assert_eq!(app.world.tile(10, 19).unwrap().paint(), 0);
    }

    /// The last paint empties the slot (`SetDefaults(0)`, `:42415-42418`).
    #[test]
    fn the_last_paint_empties_the_slot() {
        let mut app = painter_app(1);
        assert!(super::super::place_tile(&mut app, 10, 19, 1));
        assert_eq!(app.inventory[7], EMPTY_SLOT);
    }

    /// `FindPaintOrCoating` scans the ammo rows FIRST
    /// (`Player.cs:42329-42335`): a paint in ammo row 0 beats the grid copy.
    #[test]
    fn the_ammo_rows_scan_first() {
        let mut app = painter_app(3);
        app.equip.ammo[0] = slot(1081, 2); // Blue Paint (paint 9)
        let src = find_paint_or_coating(&app).unwrap();
        assert_eq!(src.ammo_row, Some(0));
        assert_eq!(src.paint, 9);
        assert!(super::super::place_tile(&mut app, 10, 19, 1));
        assert_eq!(app.world.tile(10, 19).unwrap().paint(), 9, "the ammo paint");
        assert_eq!(app.equip.ammo[0].count, 1);
        assert_eq!(app.inventory[7].count, 3, "the grid copy untouched");
    }

    /// The unchanged neighbour is skipped by the SAME window rules as the
    /// actuator half (`:41025`'s first disjunct) — no paint, no burn. Kind
    /// 137 (Traps) is frame-important, so the full 11×11 window is scanned
    /// (`:41005-41009`; a non-frame-important target shrinks it to the
    /// target cell); a changed cell inside the same window is painted.
    #[test]
    fn the_unchanged_neighbour_is_skipped() {
        const TRAPS: u16 = 137;
        assert!(tr_core::tileobject::frame_important(TRAPS));
        let mut app = painter_app(3);
        // The pre-existing trap at (11,19) is in the pre-placement snapshot;
        // the target (10,19) and (12,19) are air in it (both change).
        let i = app.world.index(11, 19);
        app.world.tiles[i].kind = TRAPS;
        app.world.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        let cache = super::super::auto_actuator::auto_accessory_cache(&app.world, 10, 19);
        for x in [10, 12] {
            let i = app.world.index(x, 19);
            app.world.tiles[i].kind = TRAPS;
            app.world.tiles[i].flags |= tr_core::tile::FLAG_ACTIVE;
        }
        super::super::auto_actuator::auto_actuate_after_place(&mut app, 10, 19, TRAPS, &cache);
        assert_eq!(app.world.tile(10, 19).unwrap().paint(), 1, "the target is painted");
        assert_eq!(app.world.tile(11, 19).unwrap().paint(), 0, "the unchanged neighbour is skipped");
        assert_eq!(app.world.tile(12, 19).unwrap().paint(), 1, "the changed neighbour is painted");
        assert_eq!(app.inventory[7].count, 1, "only the two changed cells burned one");
    }

    /// `FindPaintOrCoating`'s flat 0..57 second pass covers the coin rows
    /// 50..53 (`Player.cs:42336-42342`): a paint kept only in a coin slot
    /// is found and burned.
    #[test]
    fn the_coin_rows_are_scanned() {
        let mut app = painter_app(0);
        app.equip.coins[2] = slot(1081, 2); // Blue Paint (paint 9)
        let src = find_paint_or_coating(&app).unwrap();
        assert_eq!(src.coin_row, Some(2));
        assert_eq!(src.paint, 9);
        assert!(super::super::place_tile(&mut app, 10, 19, 1));
        assert_eq!(app.world.tile(10, 19).unwrap().paint(), 9, "the coin-row paint");
        assert_eq!(app.equip.coins[2].count, 1);
    }

    /// A coating item (Glow Paint 4668) sets the fullbright bit instead of
    /// a colour (`ApplyCoating`, `:42351-42354` → `paintCoatTile` case 1).
    #[test]
    fn the_glow_coating_sets_the_fullbright_bit() {
        let mut app = painter_app(0);
        app.inventory[7] = slot(4668, 2);
        assert!(super::super::place_tile(&mut app, 10, 19, 1));
        let t = app.world.tile(10, 19).unwrap();
        assert!(t.fullbright_block(), "the Glow bit");
        assert_eq!(t.paint(), 0, "no colour");
        assert_eq!(app.inventory[7].count, 1);
    }

    /// The wall route paints the placed wall (`PlaceThing_Walls`,
    /// `Player.cs:40019-40022`).
    #[test]
    fn the_wall_route_paints_the_placed_wall() {
        let mut app = painter_app(3);
        app.inventory[app.selected] = slot(30, 10); // Dirt Wall
        assert!(super::super::place_wall_route(&mut app, 10, 19));
        assert_eq!(app.world.wall_paint(10, 19), 1, "the wall took Red Paint");
        assert_eq!(app.inventory[7].count, 2);
    }

    /// c2757 — the auto-paint/coating net sync rides the C# `63`/`64`
    /// broadcasts (`WorldGen.cs:44565-44688`): the port's kinds 4/6 (tile
    /// paint / tile coating → `63 TilePaint`) and 5/7 (wall pair → `64
    /// WallPaint`), carrying the colour/coating id byte — NOT the place
    /// kinds 1/3 with tile 0.
    #[test]
    fn c2757_paint_edits_ride_the_4_to_7_kinds_with_the_colour_byte() {
        use crate::net::C2s;
        assert_eq!(paint_edit(false, false, 1), (4, 1), "tile paint -> 63");
        assert_eq!(paint_edit(true, false, 2), (5, 2), "wall paint -> 64");
        assert_eq!(paint_edit(false, true, 11), (6, 11), "tile coating -> 63 + 1f");
        assert_eq!(paint_edit(true, true, 2), (7, 2), "wall coating -> 64 + 1f");
        assert_eq!(
            C2s::Edit { x: 10, y: 19, kind: 4, tile: 1, style: 0 }.msg_id(),
            crate::net::id::TILE_PAINT
        );
        assert_eq!(
            C2s::Edit { x: 10, y: 19, kind: 5, tile: 2, style: 0 }.msg_id(),
            crate::net::id::WALL_PAINT
        );
        assert_eq!(
            C2s::Edit { x: 10, y: 19, kind: 6, tile: 11, style: 0 }.msg_id(),
            crate::net::id::TILE_PAINT
        );
        assert_eq!(
            C2s::Edit { x: 10, y: 19, kind: 7, tile: 2, style: 0 }.msg_id(),
            crate::net::id::WALL_PAINT
        );
    }

    /// c2756 — `paintEffect`/`paintCoatEffect` write `Main.dust[num]`
    /// (`WorldGen.cs:44512-44521` / `:44535-44544`) after `Dust.NewDust`,
    /// which may return the 6000 refusal sentinel. Both arms consume the
    /// `genRand.Next(2)` draw and skip the write for `DUST_SENTINEL` (the
    /// `paint.rs` `one_paint_dust` convention); a `with_slots(1)` scratch pool
    /// forces that refusal without indexing past its 2-slot array.
    #[test]
    fn c2756_the_dust_effects_skip_a_refused_scratch_pool_spawn() {
        let mut app = painter_app(2);
        app.dust = tr_core::particles::DustPool::with_slots(1);
        app.dust.slot_mut(0).active = true; // occupy it -> new_dust returns SENTINEL
        // Tile paint: Red Paint on the stone floor at (10, 20) -> paintEffect.
        super::try_painting(&mut app, 10, 20, false);
        assert_eq!(app.world.tile(10, 20).unwrap().paint(), 1, "Red Paint");
        assert!(app.dust.slot(0).active, "the occupied slot stays untouched");
        // Tile coating: Glow Paint on the floor -> paintCoatEffect.
        app.inventory[7] = slot(4668, 1);
        super::try_painting(&mut app, 10, 20, false);
        assert!(app.world.tile(10, 20).unwrap().fullbright_block(), "Glow bit");
    }

    /// Both flags on: the placed block takes the paint AND the actuator
    /// (the C# runs both halves per cell, `:41029` then `:41033`).
    #[test]
    fn both_halves_apply_to_the_same_cell() {
        let mut app = painter_app(3);
        app.player.as_mut().unwrap().auto_actuator = true;
        app.inventory[5] = slot(super::super::wiring::ACTUATOR_ITEM, 3);
        assert!(super::super::place_tile(&mut app, 10, 19, 1));
        let t = app.world.tile(10, 19).unwrap();
        assert_eq!(t.paint(), 1);
        assert!(t.actuator(), "the actuator bit too");
        assert_eq!(app.inventory[7].count, 2);
        assert_eq!(app.inventory[5].count, 2);
    }
}
